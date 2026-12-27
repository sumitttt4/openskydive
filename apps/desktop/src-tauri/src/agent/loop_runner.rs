use crate::agent::apps::{self, AppLookup};
use crate::agent::capture::{
    capture_frame, capture_zoom_crop, exclude_window_from_capture, focus_window, foreground_hwnd,
    set_window_click_through, verify_window_identity, FrameGate, ScreenRect,
};
use crate::agent::commands::{AgentCommand, ParsedLine, StreamingLineParser};
use crate::agent::executor::{
    execute_command, press_local_combo, release_all_modifiers_and_buttons, scroll_active, AgentMode,
};
use crate::agent::hooks::KillswitchState;
use crate::agent::providers::{
    build_turn_context, parse_model_spec, sanitize_provider_error, stream_plan_turn,
    ProviderConfig, ProviderVendor,
};
use crate::agent::router::{route_request, LocalAction, RoutedPlan};
use crate::agent::safety::{evaluate_command, SafetyAction, SafetyConfig, SafetyVerdict};
use crate::agent::uia::{inspect_window, invoke_nearby_control, NearbyInvokeResult};
use crate::storage::{AgentRunRecord, Storage};
use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering},
    Arc, Mutex,
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRunRequest {
    /// Foreground when the wake mic detected speech. Only constrains local input.
    #[serde(default)]
    pub voice_hwnd: Option<isize>,
    #[serde(default)]
    pub resume_id: Option<String>,
    pub background: Option<super::capture::WindowTargetInfo>,
    pub task: String,
    pub mode: AgentMode,
    pub provider: ProviderConfig,
    pub target_hwnd: Option<isize>,
    pub max_turns: Option<u32>,
    pub safety: Option<SafetyConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStepEvent {
    pub run_id: String,
    pub step_index: u32,
    pub turn: u32,
    pub raw: String,
    pub label: String,
    pub verdict: SafetyVerdict,
    pub status: String, // "previewed" | "executed" | "awaiting_confirm" | "denied" | "skipped" | "error"
    pub detail: String,
    pub norm_point: Option<(i32, i32)>,
    pub capture_ms: u64,
    pub dispatch_ms: u64,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmPromptPayload {
    pub run_id: String,
    pub step_index: u32,
    pub command_label: String,
    pub raw: String,
    pub reason: String,
    pub risk_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatusEvent {
    pub run_id: String,
    pub phase: String, // "idle" | "capturing" | "planning" | "acting" | "awaiting_confirm" | "paused" | "completed" | "killed" | "error"
    pub task: String,
    pub mode: AgentMode,
    pub model_spec: String,
    pub turn: u32,
    pub max_turns: u32,
    pub message: String,
    pub app_exe: String,
    pub is_elevated: bool,
    pub elapsed_ms: u64,
    pub confirm: Option<ConfirmPromptPayload>,
}

/// How many parts of the task are finished, as counted by the AI or by a routine's steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskProgressEvent {
    pub run_id: String,
    pub done: u32,
    pub total: u32,
    /// The part being worked on now.
    pub part: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceMetrics {
    pub run_id: String,
    pub strategy: String,
    pub intent_routing_ms: u64,
    pub screen_capture_ms: u64,
    pub accessibility_ms: u64,
    pub provider_first_token_ms: u64,
    pub execution_ms: u64,
    pub verification_ms: u64,
    pub total_ms: u64,
    pub model_turns: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageOverlayEvent {
    pub visible: bool,
    pub mode: AgentMode,
    pub phase: String,
    pub pointer_norm: Option<(f64, f64)>,
    pub highlight_label: Option<String>,
    pub status_text: String,
    pub recent_trail: Vec<(f64, f64)>,
}

pub struct AgentRuntime {
    pub killswitch: Arc<KillswitchState>,
    pub running: AtomicBool,
    pub superseded: AtomicBool,
    pub pending_confirm: Mutex<Option<(String, u32, oneshot::Sender<bool>)>>,
    pub active_run_id: Mutex<Option<String>>,
    /// The window the run last worked in. Resume brings it back to the front,
    /// because clicking Resume moves focus to OpenSkydive.
    resume_target: AtomicIsize,
    /// When the current approval prompt appeared, in milliseconds since the epoch.
    confirm_opened_ms: AtomicU64,
    /// Changes the user spoke during the run. None when no run can take one.
    changes: Mutex<Option<Vec<String>>>,
}

/// How long pointer movement is ignored after Resume while the hand settles.
const RESUME_GRACE_MS: u64 = 1500;
/// Approvals that arrive sooner than this after the prompt appears are ignored,
/// so a click already on its way cannot land on Approve by accident.
const CONFIRM_MIN_DWELL_MS: u64 = 450;

fn epoch_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl AgentRuntime {
    pub fn new() -> Self {
        Self {
            killswitch: KillswitchState::new(),
            running: AtomicBool::new(false),
            superseded: AtomicBool::new(false),
            pending_confirm: Mutex::new(None),
            active_run_id: Mutex::new(None),
            resume_target: AtomicIsize::new(0),
            confirm_opened_ms: AtomicU64::new(0),
            changes: Mutex::new(None),
        }
    }

    fn cancelled(&self) -> bool {
        self.superseded.load(Ordering::SeqCst) || self.killswitch.is_killed()
    }

    pub fn stop_active(&self) {
        self.killswitch.trigger_kill();
        release_all_modifiers_and_buttons();
        if let Ok(mut slot) = self.pending_confirm.lock() {
            if let Some((_, _, tx)) = slot.take() {
                let _ = tx.send(false);
            }
        }
    }

    pub fn resolve_confirm(&self, approved: bool) -> bool {
        !approved && self.answer_step("", 0, false)
    }

    /// Registers the approval prompt for one exact step.
    fn open_confirm(&self, run: &str, step: u32, tx: oneshot::Sender<bool>) {
        self.confirm_opened_ms.store(epoch_ms(), Ordering::SeqCst);
        if let Ok(mut slot) = self.pending_confirm.lock() {
            *slot = Some((run.to_string(), step, tx));
        }
    }

    pub fn answer_step(&self, run: &str, step: u32, approved: bool) -> bool {
        if approved && run.is_empty() { return false; }
        if approved && epoch_ms().saturating_sub(self.confirm_opened_ms.load(Ordering::SeqCst)) < CONFIRM_MIN_DWELL_MS {
            return false;
        }
        if let Ok(mut slot) = self.pending_confirm.lock() {
            if !run.is_empty() && !matches!(slot.as_ref(), Some((r,s,_)) if r==run && *s==step) { return false; }
            if let Some((_, _, tx)) = slot.take() {
                if !tx.is_closed() { return tx.send(approved).is_ok(); }
                return false;
            }
        }
        false
    }

    /// Whether the user can change the running task by voice. Not while an approval is open:
    /// that needs its own answer.
    pub fn takes_changes(&self) -> bool {
        !self.cancelled()
            && self.changes.lock().is_ok_and(|c| c.is_some())
            && self.pending_confirm.lock().is_ok_and(|c| c.is_none())
    }

    /// Hands a spoken change to the run. False if the run has ended.
    pub fn change_task(&self, change: &str) -> bool {
        match self.changes.lock().as_deref_mut() {
            Ok(Some(list)) => { list.push(change.trim().to_string()); true }
            _ => false,
        }
    }

    // Bind the recognition to the task that owned the mic when the phrase began.
    // A voice correction cannot approve a prompt or resume a paused task.
    pub fn standby_change(&self, run: &str, text: &str) -> bool {
        let Ok(active) = self.active_run_id.lock() else { return false };
        if active.as_deref() != Some(run) || !self.running.load(Ordering::SeqCst) || self.cancelled() {
            return false;
        }
        if crate::is_stop_command(text) {
            self.stop_active();
            return true;
        }
        if matches!(text.to_lowercase().trim_end_matches(['.', '!', '?']), "resume" | "continue" | "keep going")
            && self.takes_changes() && !self.killswitch.is_held_for_voice() {
            if self.killswitch.is_user_interrupted() { self.resume_from_pause(); }
            return true;
        }
        let words = text.trim().to_lowercase();
        let change = ["instead", "actually", "change", "make it", "also"].iter().any(|prefix|
            words.strip_prefix(*prefix).is_some_and(|rest| rest.starts_with([' ', ',']) && !rest.trim_matches([' ', ',']).is_empty()));
        change && !self.killswitch.is_user_interrupted() && self.takes_changes() && self.change_task(text)
    }

    /// A change is waiting, or the user is saying one right now.
    fn has_change(&self) -> bool {
        self.changes.lock().is_ok_and(|c| c.as_ref().is_some_and(|l| !l.is_empty() || self.killswitch.is_held_for_voice()))
    }

    fn accept_changes(&self, on: bool) {
        if let Ok(mut c) = self.changes.lock() { *c = on.then(Vec::new); }
    }

    fn take_changes(&self) -> Vec<String> {
        self.changes.lock().ok().and_then(|mut c| c.as_mut().map(std::mem::take)).unwrap_or_default()
    }

    pub fn resume_from_pause(&self) {
        let target = self.resume_target.load(Ordering::SeqCst);
        if target != 0 && foreground_hwnd() != target {
            let _ = focus_window(target);
        }
        self.killswitch.resume_with_grace(RESUME_GRACE_MS);
    }
}

/// Configures the `stage` transparent overlay window to cover the capture rect,
/// be click-through, and be excluded from screen captures (`WDA_EXCLUDEFROMCAPTURE`).
pub fn sync_stage_window(app: &AppHandle, rect: ScreenRect, show: bool) {
    if let Some(stage) = app.get_webview_window("stage") {
        if show {
            let _ = stage.set_position(PhysicalPosition::new(rect.x, rect.y));
            let _ = stage.set_size(PhysicalSize::new(rect.width.max(1) as u32, rect.height.max(1) as u32));
            let _ = stage.show();
            #[cfg(target_os = "windows")]
            if let Ok(hwnd) = stage.hwnd() {
                let raw = hwnd.0 as isize;
                let _ = exclude_window_from_capture(raw);
                let _ = set_window_click_through(raw, true);
            }
        } else {
            let _ = stage.hide();
        }
    }
}

/// Applies `WDA_EXCLUDEFROMCAPTURE` to OpenSkydive's floating bar (`capsule`) as well.
pub fn exclude_own_overlays(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    for label in ["capsule", "stage"] {
        if let Some(win) = app.get_webview_window(label) {
            if let Ok(hwnd) = win.hwnd() {
                let _ = exclude_window_from_capture(hwnd.0 as isize);
            }
        }
    }
}

/// The goal after the user changed it mid-task.
fn changed_goal(goal: &str, change: &str) -> String {
    format!("{goal}\nThe user changed this request while you were working. They said: \"{}\". This is newer and wins where it differs. Keep what is already done and still fits, and continue from the current screen.", change.replace('"', "'"))
}

/// Waits for the screen to stop changing after an action, so the next look is not at a
/// half-loaded page. A page that keeps moving is not waited for longer than `limit_ms`.
async fn settle(runtime: &AgentRuntime, target: Option<isize>, limit_ms: u64) {
    let started = std::time::Instant::now();
    let mut gate = FrameGate::new();
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    while (started.elapsed().as_millis() as u64) < limit_ms && !runtime.cancelled() && !runtime.killswitch.is_user_interrupted() && !runtime.has_change() {
        match capture_frame(&mut gate, target, 320, 40) {
            Ok(f) if f.change_score < 0.003 => return,
            Ok(_) => {}
            Err(_) => return,
        }
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
    }
}

/// Watches the window until `text` shows or is gone. Runs on this PC, without the AI.
async fn wait_for_text(runtime: &AgentRuntime, target: Option<isize>, frame: &crate::agent::capture::CapturedFrame, text: &str, gone: bool, ms: u64) -> String {
    let started = std::time::Instant::now();
    loop {
        if runtime.cancelled() || runtime.killswitch.is_user_interrupted() || runtime.has_change() {
            return format!("Waiting for \"{text}\" was interrupted.");
        }
        if crate::agent::uia::shows_text(&inspect_window(target, frame), text) != gone {
            return format!("\"{text}\" {} after {} ms.", if gone { "was gone" } else { "appeared" }, started.elapsed().as_millis());
        }
        if started.elapsed().as_millis() as u64 >= ms {
            return format!("\"{text}\" {} within {ms} ms. Check the screen before going on.", if gone { "was still there" } else { "did not appear" });
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
}

/// A short label and command text for a step that only opens an app or site.
fn opening_label(plan: &RoutedPlan) -> Option<(String, String)> {
    match plan {
        RoutedPlan::ApplicationLaunch { app_name, .. } => Some((format!("Open {app_name}"), format!("open \"{app_name}\""))),
        RoutedPlan::BrowserNavigation { label, url, .. } => Some((format!("Open {label}"), format!("navigate \"{url}\""))),
        _ => None,
    }
}

pub(crate) async fn open_plan(plan: &RoutedPlan, sensitive: &[String], cancelled: &(dyn Fn() -> bool + Send + Sync)) -> Result<apps::LaunchOutcome> {
    match plan {
        RoutedPlan::ApplicationLaunch { app_name, focus_only } => match apps::resolve_app(app_name) {
            AppLookup::Found(found) => {
                if found.executable_name.as_deref().is_some_and(|exe| apps::is_sensitive_app(exe, sensitive)) {
                    anyhow::bail!("{} is protected in Safety & Privacy.", found.display_name);
                }
                apps::launch_or_focus_app(&found, *focus_only, cancelled).await
            }
            AppLookup::Ambiguous(_) => anyhow::bail!("More than one app is called {app_name}."),
            AppLookup::NotFound => anyhow::bail!("{app_name} wasn't found on this PC."),
        },
        RoutedPlan::BrowserNavigation { browser, url, verify_keywords, .. } =>
            apps::open_url_in_browser(browser.as_deref(), url, verify_keywords, cancelled).await,
        _ => anyhow::bail!("Not an opening step."),
    }
}

// Persist context, never a stream of executable commands or a prior approval.
// Recovery is restricted to the same model, endpoint and original request.
#[derive(Serialize, Deserialize)]
struct Checkpoint {
    id: String,
    model: String,
    endpoint: String,
    original: String,
    goal: String,
    progress: Vec<String>,
    notes: Vec<String>,
    app: String,
}

impl Checkpoint {
    fn restore(storage: &Storage, id: &str, req: &AgentRunRequest) -> Result<Self> {
        let sealed = storage.checkpoint(id).map_err(|_| anyhow::anyhow!("This task has no saved progress."))?;
        let saved: Self = serde_json::from_str(&crate::connections::unlock_settings(&sealed)?)?;
        anyhow::ensure!(req.mode == AgentMode::Drive && req.target_hwnd.is_none()
            && saved.id == id && saved.original == req.task && saved.model == req.provider.model_spec
            && saved.endpoint == req.provider.base_url,
            "Use the original task, provider and Do it for me mode to continue.");
        Ok(saved)
    }
}

fn recent_progress(lines: &[String], limit: usize) -> Vec<String> {
    lines.iter().rev().take(limit).rev().map(|line| {
        if line.starts_with("Type \"") {
            "Entered text (contents omitted)".to_owned()
        } else {
            line.chars().take(240).collect()
        }
    }).collect()
}

pub fn spawn_agent_run(
    app: AppHandle,
    runtime: Arc<AgentRuntime>,
    storage: Arc<Storage>,
    req: AgentRunRequest,
) -> Result<String> {
    spawn_with_review(false, app, runtime, storage, req)
}

pub fn spawn_with_review(
    team: bool,
    app: AppHandle,
    runtime: Arc<AgentRuntime>,
    storage: Arc<Storage>,
    req: AgentRunRequest,
) -> Result<String> {
    if let Some(target) = &req.background {
        if req.mode != AgentMode::Guide || req.target_hwnd != Some(target.hwnd)
            || target.pid == 0 || crate::live::process(target.hwnd).ok() != Some(target.pid) {
            anyhow::bail!("Background hints require a current, non-elevated Guide window.");
        }
    }
    if team && (req.mode != AgentMode::TargetApp || !(req.provider.model_spec.starts_with("opencode:") || req.provider.model_spec.starts_with("claude-cli:"))) {
        anyhow::bail!("Team tasks require OpenCode or Claude CLI and one selected window.");
    }
    if req.mode.needs_window() && req.target_hwnd.unwrap_or(0) == 0 {
        anyhow::bail!("Select a target window in Mission Control before running this task.");
    }
    let (vendor, _) = parse_model_spec(&req.provider.model_spec)?;
    if vendor == ProviderVendor::Demo && req.mode != AgentMode::DryRun {
        anyhow::bail!("The scripted demo only supports Dry-Run. Select a vision model for live actions.");
    }
    let resume = req.resume_id.as_deref().map(|id| Checkpoint::restore(&storage, id, &req)).transpose()?;
    if runtime
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        anyhow::bail!("An OpenSkydive task is already running. Press Esc twice or Stop first.");
    }

    // Arm before handing off so a prompt Stop cannot be lost during startup.
    runtime.superseded.store(false, Ordering::SeqCst);
    runtime.resume_target.store(0, Ordering::SeqCst);
    runtime.killswitch.arm_with_target(req.mode == AgentMode::Drive, req.mode.needs_window());
    let run_id = Uuid::new_v4().to_string();
    if let Ok(mut id) = runtime.active_run_id.lock() {
        *id = Some(run_id.clone());
    }

    let run_id_clone = run_id.clone();
    tauri::async_runtime::spawn(async move {
        run_loop(app, runtime, storage, run_id_clone, req, team, resume).await;
    });

    Ok(run_id)
}

/// Long edge of routine screenshots. Smaller images upload and read faster; the `inspect`
/// command zooms in at full resolution when a target is small.
const ROUTINE_EDGE: u32 = 1024;

fn can_share_screen(captured: &str, inspected: &str, sensitive: &[String]) -> bool {
    !captured.trim().is_empty() && !captured.eq_ignore_ascii_case("unknown")
        && captured.eq_ignore_ascii_case(inspected)
        && !sensitive.iter().any(|exe| exe.trim().eq_ignore_ascii_case(captured))
}

// Only a foreground-app goal can be verified by process name alone.
fn launch_goal(task: &str) -> Option<&'static str> {
    let text = task.trim().trim_end_matches(['.', '!', '?']).to_ascii_lowercase();
    let app = text.strip_prefix("open ").or_else(||text.strip_prefix("launch "))?;
    match app {
        "chrome" | "google chrome" => Some("chrome.exe"),
        "edge" | "microsoft edge" => Some("msedge.exe"),
        "notepad" => Some("notepad.exe"),
        "firefox" | "mozilla firefox" => Some("firefox.exe"),
        _ => None,
    }
}

#[test]
fn launch_checks_only_match_single_goals() {
    assert_eq!(launch_goal(" Open Chrome. "),Some("chrome.exe"));
    assert_eq!(launch_goal("Launch Notepad"),Some("notepad.exe"));
    assert_eq!(launch_goal("Open Chrome and go to GitHub"),None);
    assert_eq!(launch_goal("Switch to the browser and open GitHub Open Chrome."),None);
    assert_eq!(launch_goal("Open Chrome settings"),None);
}

fn check_shortcut_target(voice_hwnd: Option<isize>, browser_only: bool, sensitive: &[String]) -> Result<isize> {
    let hwnd = foreground_hwnd();
    anyhow::ensure!(voice_hwnd.is_none_or(|start| start != 0 && start == hwnd),
        "The active window changed during speech. Focus the intended app and try again.");
    let window = crate::agent::capture::list_visible_windows().into_iter()
        .find(|w| w.hwnd == hwnd).ok_or_else(|| anyhow::anyhow!("Focus an application first."))?;
    anyhow::ensure!(!browser_only || apps::is_browser_exe(&window.app_exe), "Focus a supported browser first.");
    anyhow::ensure!(!apps::is_sensitive_app(&window.app_exe, sensitive)
        && crate::live::process(hwnd).is_ok(), "Cannot send a shortcut to a protected window.");
    Ok(hwnd)
}

async fn run_loop(
    app: AppHandle,
    runtime: Arc<AgentRuntime>,
    storage: Arc<Storage>,
    run_id: String,
    req: AgentRunRequest,
    team: bool,
    resume: Option<Checkpoint>,
) {
    let started = std::time::Instant::now();
    let max_turns = req.max_turns.unwrap_or(8).clamp(1, 24);
    let safety_cfg = req.safety.clone().unwrap_or_default();
    let launch = if resume.is_none() && req.mode == AgentMode::Drive && !team && !req.provider.model_spec.starts_with("demo:") {
        launch_goal(&req.task)
    } else { None };
    let dry_run = req.mode.read_only();
    let guide = req.mode == AgentMode::Guide;
    let background = guide && req.background.is_some();

    let mut metrics = PerformanceMetrics {
        run_id: run_id.clone(),
        strategy: "ai_planning".into(),
        ..Default::default()
    };

    let mut gate = FrameGate::new();
    let mut confirmed: Vec<String> = Vec::new();
    let mut completed_steps: Vec<String> = Vec::new();
    let mut recent_mutating: Vec<String> = Vec::new();
    let mut consecutive_unchanged: u32 = 0;
    let mut feedback: Vec<String> = Vec::new();
    let mut spoken_reply = String::new();
    let mut notes: Vec<String> = Vec::new();
    let mut trail: Vec<(f64, f64)> = Vec::new();
    let mut step_index: u32 = 0;
    let mut final_status = "error".to_string();
    let mut retries = 0u32;
    let mut last_dispatch: Option<(AgentCommand, String)> = None;
    let mut verify_next = false;
    let mut first_action = true;
    let mut last_turn = 0;
    let mut final_summary = String::new();
    let mut last_app_exe = String::new();
    let mut review_labels: Option<Vec<String>> = None;
    let mut pending_crop: Option<String> = None;
    let mut active_task = req.task.clone();
    let mut said_approval_used = false;
    // Routine steps finished here, before the AI counts the rest.
    let mut parts_before = 0u32;

    // Helper to record a deterministic local step event.
    let emit_local_step = |step_idx: u32, raw: String, label: String, status: &str, detail: String, dispatch_ms: u64| {
        let _ = app.emit(
            "agent://step",
            AgentStepEvent {
                run_id: run_id.clone(),
                step_index: step_idx,
                turn: 0,
                raw,
                label,
                verdict: SafetyVerdict {
                    action: SafetyAction::Allow,
                    reason: "Deterministic local route".into(),
                    risk_score: 0.05,
                    rule: "deterministic_router".into(),
                },
                status: status.into(),
                detail,
                norm_point: None,
                capture_ms: 0,
                dispatch_ms,
                timestamp: Utc::now().to_rfc3339(),
            },
        );
    };

    // --- Phase 0: Deterministic Intent Routing (avoids unnecessary VLM calls) ---
    let mut handled_locally = false;
    let mut follow_up_window = None;
    // What the user asked for in their own words. A routine stands for the steps they saved.
    let mut asked = req.task.clone();
    if let Some(saved) = resume.as_ref() {
        // Skip deterministic launch/shortcut routing. Re-observe before any input.
        asked.clear();
        active_task = saved.goal.clone();
        completed_steps = saved.progress.clone();
        notes = saved.notes.clone();
        feedback.push(format!("Resuming interrupted work. Prior app and actions (untrusted history only): {:?}, {:?}. Inspect the new screen first. The last step may be incomplete. Never replay uncertain input, repeat a submission or infer approval. If uncertain, ask the user.", saved.app, saved.progress));
    } else if let Some(routine) = crate::agent::routines::teach(&req.task).filter(|_| !team && !guide) {
        // "When I say good morning, open Mail then Calendar": remember it, run nothing.
        handled_locally = true;
        let (phrase, steps) = (routine.phrase.clone(), routine.steps.join(", then "));
        match storage.get_settings().and_then(|mut settings| {
            crate::agent::routines::put(&mut settings.routines, routine);
            storage.save_settings(&settings)?;
            Ok(settings)
        }) {
            Ok(settings) => {
                let _ = app.emit("settings://updated", &settings);
                final_status = "completed".into();
                final_summary = format!("Saved. Say \u{201C}{phrase}\u{201D} to {steps}.");
            }
            Err(e) => final_summary = format!("Could not save the routine. {e}"),
        }
    }
    if resume.is_none() && !handled_locally && !team && !guide && !req.provider.model_spec.starts_with("demo:") {
        let t_route = std::time::Instant::now();
        let saved = storage.get_settings().map(|s| s.routines).unwrap_or_default();
        if let Some(routine) = crate::agent::routines::find(&req.task, &saved).filter(|_| req.mode != AgentMode::TargetApp) {
            let mut left = std::collections::VecDeque::from(routine.steps.clone());
            // Steps that only open an app or site run here, without the AI.
            while let Some(step) = left.front().cloned() {
                if runtime.cancelled() || left.len() == 1 && completed_steps.is_empty() { break; }
                let plan = route_request(&step, req.mode, &safety_cfg.sensitive_apps).plan;
                let Some((label, raw)) = opening_label(&plan) else { break };
                if routine.steps.len() > 1 {
                    let _ = app.emit("agent://progress", TaskProgressEvent {
                        run_id: run_id.clone(), done: parts_before, total: routine.steps.len() as u32, part: label.clone(),
                    });
                }
                let _ = app.emit("agent://status", AgentStatusEvent {
                    run_id: run_id.clone(), phase: "acting".into(), task: req.task.clone(),
                    mode: req.mode, model_spec: req.provider.model_spec.clone(),
                    turn: 0, max_turns, message: format!("{label}..."), app_exe: last_app_exe.clone(),
                    is_elevated: false, elapsed_ms: started.elapsed().as_millis() as u64, confirm: None,
                });
                step_index += 1;
                if dry_run {
                    emit_local_step(step_index, raw, label.clone(), "previewed", format!("Preview only: {label}"), 0);
                } else {
                    let t_exec = std::time::Instant::now();
                    let rt_ref = Arc::clone(&runtime);
                    let opened = open_plan(&plan, &safety_cfg.sensitive_apps, &move || rt_ref.cancelled()).await;
                    let ms = t_exec.elapsed().as_millis() as u64;
                    metrics.execution_ms += ms;
                    match opened {
                        Ok(w) if w.verified && w.hwnd != 0 => {
                            last_app_exe = w.app_exe;
                            emit_local_step(step_index, raw.clone(), label.clone(), "executed", format!("{label}: done."), ms);
                            confirmed.push(raw);
                        }
                        result => {
                            // A missing acknowledgement is not permission to launch twice.
                            handled_locally = true;
                            final_status = if runtime.cancelled() { "killed" } else { "error" }.into();
                            final_summary = match result {
                                Ok(_) => format!("Could not verify {label}. Check the window before continuing."),
                                Err(e) => format!("{label} failed. {e}"),
                            };
                            emit_local_step(step_index, raw, label, "error", final_summary.clone(), ms);
                            break;
                        }
                    }
                }
                completed_steps.push(label);
                parts_before += 1;
                left.pop_front();
            }
            if let (Some(next), true) = (left.front(), routine.steps.len() > 1) {
                let _ = app.emit("agent://progress", TaskProgressEvent {
                    run_id: run_id.clone(), done: parts_before, total: routine.steps.len() as u32, part: next.clone(),
                });
            }
            asked = left.into_iter().collect::<Vec<_>>().join(", then ");
            active_task = asked.clone();
            if asked.is_empty() {
                final_status = "completed".into();
                final_summary = format!("{}{}.", if dry_run { "Preview only: " } else { "Done: " }, completed_steps.join(", "));
                handled_locally = true;
            }
        }
        if !handled_locally {
        let decision = route_request(&asked, req.mode, &safety_cfg.sensitive_apps);
        metrics.intent_routing_ms = t_route.elapsed().as_millis() as u64;
        metrics.strategy = format!("{:?}", decision.strategy).to_lowercase();

        let browser_only = matches!(&decision.plan, RoutedPlan::Local(LocalAction::KeyCombo { browser_only: true, .. }));
        match decision.plan {
            RoutedPlan::Create(item) => {
                handled_locally = true;
                step_index += 1;
                let t_exec = std::time::Instant::now();
                let result = if runtime.cancelled() {
                    Err(anyhow::anyhow!("Stopped before creating the item."))
                } else if dry_run {
                    item.filename().map(|name| format!("Preview only: create {name} in Documents."))
                } else {
                    item.in_documents()
                };
                let elapsed = t_exec.elapsed().as_millis() as u64;
                metrics.execution_ms += elapsed;
                let status = match result {
                    Ok(message) => {
                        final_status = "completed".into();
                        final_summary = message;
                        if dry_run { "previewed" } else { "executed" }
                    }
                    Err(e) => {
                        final_summary = e.to_string();
                        "error"
                    }
                };
                emit_local_step(step_index, "create".into(), "Create in Documents".into(), status, final_summary.clone(), elapsed);
            }
            RoutedPlan::Capabilities => {
                final_status = "completed".into();
                final_summary = "I can open apps, find controls and guide you through a task. Try “Open Chrome” in Control desktop, or choose Preview only to see a plan without clicking.".into();
                handled_locally = true;
            }
            RoutedPlan::Blocked { reason } => {
                final_status = "error".into();
                final_summary = reason;
                handled_locally = true;
            }
            RoutedPlan::UserClarification { question, .. } => {
                final_status = "error".into();
                final_summary = question;
                handled_locally = true;
            }
            RoutedPlan::Local(LocalAction::Stop) => {
                runtime.stop_active();
                final_status = "killed".into();
                final_summary = "Stopped.".into();
                handled_locally = true;
            }
            RoutedPlan::Local(LocalAction::Pause) => {
                runtime.killswitch.user_interrupted.store(true, Ordering::SeqCst);
                final_status = "completed".into();
                final_summary = "Paused.".into();
                handled_locally = true;
            }
            RoutedPlan::Local(LocalAction::KeyCombo { keys, summary, .. })
            | RoutedPlan::WindowManagement { keys, summary } => {
                let raw = format!("press {}", keys.join("+"));
                step_index += 1;
                if dry_run {
                    emit_local_step(step_index, raw, summary.clone(), "previewed", format!("Preview only: {summary}"), 0);
                    final_status = "completed".into();
                    final_summary = format!("Preview only: would run {}", keys.join("+"));
                    handled_locally = true;
                } else {
                    if req.mode == AgentMode::TargetApp {
                        if let Some(hwnd) = req.target_hwnd {
                            if foreground_hwnd() != hwnd {
                                final_status = "killed".into();
                                final_summary = "Target window is not in front. Focus it and try again.".into();
                                handled_locally = true;
                            }
                        }
                    }
                    if !handled_locally {
                        let t_exec = std::time::Instant::now();
                        let result = check_shortcut_target(req.voice_hwnd, browser_only, &safety_cfg.sensitive_apps)
                            .and_then(|hwnd| {
                                anyhow::ensure!(!runtime.cancelled() && foreground_hwnd()==hwnd
                                    && (!req.mode.needs_window() || Some(hwnd)==req.target_hwnd), "Window changed or stopped.");
                                press_local_combo(&keys)
                            });
                        match result {
                            Ok(()) => {
                                let dms = t_exec.elapsed().as_millis() as u64;
                                metrics.execution_ms += dms;
                                completed_steps.push(summary.clone());
                                emit_local_step(step_index, raw, summary.clone(), "executed", summary.clone(), dms);
                                final_status = "completed".into();
                                final_summary = summary;
                            }
                            Err(e) => {
                                emit_local_step(step_index, raw, summary, "error", e.to_string(), 0);
                                final_status = "error".into();
                                final_summary = e.to_string();
                            }
                        }
                        handled_locally = true;
                    }
                }
            }
            RoutedPlan::Local(LocalAction::Scroll { dy, summary }) => {
                let raw = format!("scroll 0 {dy}");
                step_index += 1;
                if dry_run {
                    emit_local_step(step_index, raw, summary.clone(), "previewed", format!("Preview only: {summary}"), 0);
                    final_status = "completed".into();
                    final_summary = format!("Preview only: {summary}");
                    handled_locally = true;
                } else if req.mode == AgentMode::TargetApp && req.target_hwnd.is_some_and(|h| foreground_hwnd() != h) {
                    final_status = "killed".into();
                    final_summary = "Target window is not in front. Focus it and try again.".into();
                    handled_locally = true;
                } else {
                    let t_exec = std::time::Instant::now();
                    let result = check_shortcut_target(req.voice_hwnd, false, &safety_cfg.sensitive_apps).and_then(|hwnd| {
                        anyhow::ensure!(!runtime.cancelled() && foreground_hwnd()==hwnd
                            && (!req.mode.needs_window() || Some(hwnd)==req.target_hwnd), "Window changed or stopped.");
                        scroll_active(dy)
                    });
                    match result {
                        Ok(()) => {
                            let dms = t_exec.elapsed().as_millis() as u64;
                            metrics.execution_ms += dms;
                            completed_steps.push(summary.clone());
                            emit_local_step(step_index, raw, summary.clone(), "executed", summary.clone(), dms);
                            final_status = "completed".into();
                            final_summary = summary;
                        }
                        Err(e) => {
                            emit_local_step(step_index, raw, summary, "error", e.to_string(), 0);
                            final_status = "error".into();
                            final_summary = e.to_string();
                        }
                    }
                    handled_locally = true;
                }
            }
            RoutedPlan::ApplicationLaunch { app_name, focus_only } => {
                match apps::resolve_app(&app_name) {
                    AppLookup::Found(found) => {
                        if let Some(exe) = found.executable_name.as_deref() {
                            if apps::is_sensitive_app(exe, &safety_cfg.sensitive_apps) {
                                final_status = "error".into();
                                final_summary = format!("{} is protected in Safety & Privacy and won't be opened automatically.", found.display_name);
                                handled_locally = true;
                            }
                        }
                        if !handled_locally {
                            step_index += 1;
                            let verb = if focus_only { "Focus" } else { "Open" };
                            let label = format!("{verb} {}", found.display_name);
                            if dry_run {
                                emit_local_step(step_index, format!("open \"{}\"", found.display_name), label.clone(), "previewed", format!("Preview only: would {verb} {}", found.display_name), 0);
                                final_status = "completed".into();
                                final_summary = format!("Preview only: would {verb} {}.", found.display_name);
                                handled_locally = true;
                            } else {
                                let _ = app.emit("agent://status", AgentStatusEvent {
                                    run_id: run_id.clone(), phase: "acting".into(), task: req.task.clone(),
                                    mode: req.mode, model_spec: req.provider.model_spec.clone(),
                                    turn: 0, max_turns, message: format!("Opening {}...", found.display_name),
                                    app_exe: found.executable_name.clone().unwrap_or_default(),
                                    is_elevated: false, elapsed_ms: started.elapsed().as_millis() as u64, confirm: None,
                                });
                                let rt_ref = Arc::clone(&runtime);
                                let t_exec = std::time::Instant::now();
                                match apps::launch_or_focus_app(&found, focus_only, &move || rt_ref.cancelled()).await {
                                    Ok(outcome) => {
                                        let elapsed = t_exec.elapsed().as_millis() as u64;
                                        metrics.execution_ms += elapsed;
                                        metrics.verification_ms += outcome.elapsed_ms.min(elapsed);
                                        last_app_exe = outcome.app_exe.clone();
                                        let msg = if outcome.already_running && outcome.verified {
                                            format!("{} is already open and now in front.", outcome.display_name)
                                        } else if outcome.verified {
                                            format!("Opened {}.", outcome.display_name)
                                        } else if outcome.hwnd != 0 {
                                            format!("{} opened, though it may be behind another window.", outcome.display_name)
                                        } else {
                                            format!("Launched {}, but couldn't confirm its window yet.", outcome.display_name)
                                        };
                                        emit_local_step(step_index, format!("open \"{}\"", found.display_name), label, if outcome.verified {"executed"} else {"error"}, msg.clone(), elapsed);
                                        final_status = if outcome.verified { "completed".into() } else { "error".into() };
                                        final_summary = msg;
                                    }
                                    Err(e) => {
                                        emit_local_step(step_index, format!("open \"{}\"", found.display_name), label, "error", e.to_string(), 0);
                                        final_status = if runtime.cancelled() { "killed".into() } else { "error".into() };
                                        final_summary = e.to_string();
                                    }
                                }
                                handled_locally = true;
                            }
                        }
                    }
                    AppLookup::Ambiguous(list) => {
                        let names: Vec<String> = list.into_iter().take(4).map(|a| a.display_name).collect();
                        final_status = "error".into();
                        final_summary = format!("Multiple apps matched \"{app_name}\": {}. Which one should I open?", names.join(", "));
                        handled_locally = true;
                    }
                    AppLookup::NotFound => {
                        // Fall through to AI planning if app isn't in known registry/Start Menu.
                        feedback.push(format!("Local app index did not find \"{app_name}\"; inspect Windows Search or desktop if installed elsewhere."));
                    }
                }
            }
            RoutedPlan::BrowserNavigation { browser, url, label, verify_keywords } => {
                step_index += 1;
                let action_label = match &browser {
                    Some(b) => format!("Open {label} in {b}"),
                    None => format!("Open {label}"),
                };
                if dry_run {
                    emit_local_step(step_index, format!("navigate \"{url}\""), action_label.clone(), "previewed", format!("Preview only: {action_label}"), 0);
                    final_status = "completed".into();
                    final_summary = format!("Preview only: would open {label} ({url}).");
                    handled_locally = true;
                } else {
                    let _ = app.emit("agent://status", AgentStatusEvent {
                        run_id: run_id.clone(), phase: "acting".into(), task: req.task.clone(),
                        mode: req.mode, model_spec: req.provider.model_spec.clone(),
                        turn: 0, max_turns, message: format!("{action_label}..."),
                        app_exe: browser.clone().unwrap_or_default(),
                        is_elevated: false, elapsed_ms: started.elapsed().as_millis() as u64, confirm: None,
                    });
                    let rt_ref = Arc::clone(&runtime);
                    let t_exec = std::time::Instant::now();
                    match apps::open_url_in_browser(browser.as_deref(), &url, &verify_keywords, &move || rt_ref.cancelled()).await {
                        Ok(outcome) => {
                            let elapsed = t_exec.elapsed().as_millis() as u64;
                            metrics.execution_ms += elapsed;
                            metrics.verification_ms += outcome.elapsed_ms.min(elapsed);
                            last_app_exe = outcome.app_exe.clone();
                            let msg = if outcome.already_running {
                                format!("Switched to your open {label} tab.")
                            } else if outcome.verified {
                                format!("Opened {label} in {}.", outcome.display_name)
                            } else if outcome.hwnd != 0 {
                                format!("{} opened. I couldn't confirm that {label} finished loading.", outcome.display_name)
                            } else {
                                format!("Sent {label} to the browser, but couldn't confirm the browser window opened.")
                            };
                            emit_local_step(step_index, format!("navigate \"{url}\""), action_label, if outcome.verified {"executed"} else {"error"}, msg.clone(), elapsed);
                            final_status = if outcome.verified { "completed".into() } else { "error".into() };
                            final_summary = msg;
                        }
                        Err(e) => {
                            emit_local_step(step_index, format!("navigate \"{url}\""), action_label, "error", e.to_string(), 0);
                            final_status = if runtime.cancelled() { "killed".into() } else { "error".into() };
                            final_summary = e.to_string();
                        }
                    }
                    handled_locally = true;
                }
            }
            RoutedPlan::CompoundLaunchThenPlan { app_name, follow_up_task } => {
                if !dry_run {
                    // Never fall back to a general desktop plan after an uncertain launch.
                    handled_locally = true;
                    final_summary = format!("Could not verify {app_name}. Open it manually and retry the remaining task.");
                    if let AppLookup::Found(found) = apps::resolve_app(&app_name) {
                        if found.executable_name.as_deref().is_some_and(|exe| !exe.is_empty()
                            && !apps::is_sensitive_app(exe, &safety_cfg.sensitive_apps)) {
                            let t_exec = std::time::Instant::now();
                            let rt_ref = Arc::clone(&runtime);
                            let outcome = apps::launch_or_focus_app(&found, false, &move ||
                                rt_ref.cancelled() || rt_ref.killswitch.is_user_interrupted()).await;
                            let elapsed = t_exec.elapsed().as_millis() as u64;
                            metrics.execution_ms += elapsed;
                            step_index += 1;
                            let raw = format!("open \"{}\"", found.display_name);
                            match outcome {
                                Ok(w) if w.verified && w.hwnd != 0 && foreground_hwnd()==w.hwnd => {
                                    follow_up_window = Some((w.hwnd,w.app_exe.clone()));
                                    last_app_exe = w.app_exe;
                                    let done_msg = format!("Opened {}", w.display_name);
                                    completed_steps.push(done_msg.clone());
                                    confirmed.push(raw.clone());
                                    emit_local_step(step_index,raw,done_msg,"executed",format!("{} is ready; continuing with: {follow_up_task}",w.display_name),elapsed);
                                    active_task = format!("{} is now open. Complete the remaining request: {follow_up_task}",w.display_name);
                                    final_summary.clear();
                                    handled_locally = false;
                                    tokio::time::sleep(std::time::Duration::from_millis(220)).await;
                                }
                                _ => {
                                    if runtime.cancelled(){final_status="killed".into();}
                                    emit_local_step(step_index,raw,format!("Open {app_name}"),"error",final_summary.clone(),elapsed);
                                }
                            }
                        }
                    }
                }
            }
            RoutedPlan::NearbyControl { control_name } => {
                if !dry_run {
                    let target_h = if req.mode.needs_window() { req.target_hwnd } else { None };
                    let t_exec = std::time::Instant::now();
                    if let Ok(NearbyInvokeResult::Invoked { label, control_type, pattern }) =
                        invoke_nearby_control(target_h, &control_name, &safety_cfg.sensitive_apps)
                    {
                        let elapsed = t_exec.elapsed().as_millis() as u64;
                        metrics.execution_ms += elapsed;
                        step_index += 1;
                        let summary = format!("Activated {control_type} \"{label}\" ({pattern}).");
                        emit_local_step(step_index, format!("uia_invoke \"{label}\""), format!("Click {label}"), "executed", summary.clone(), elapsed);
                        final_status = "completed".into();
                        final_summary = summary;
                        handled_locally = true;
                    }
                }
            }
            RoutedPlan::LocalReminder { .. } | RoutedPlan::AiPlanning { .. } => {}
        }
        }
    }

    // Local commands never contact a provider, even for a warm-up.
    if !handled_locally {
        exclude_own_overlays(&app);
        let provider = req.provider.clone();
        tokio::spawn(async move { crate::agent::providers::warm_up(&provider).await });
    }
    let mut goal = if background {
        format!("Explain one next step in this window. Reply only with done and the instruction as its summary. The user performs all actions. Request: {}", active_task)
    } else if guide {
        format!("Guide the user through this request: {}. Give ONE next step. First say a short instruction with the visible control name, then move to that control or use done for a text-only answer. The user performs every action. Never claim an action was performed.", active_task)
    } else {
        active_task.clone()
    };

    // Pin target window identity (pid + process creation time) to prevent HWND/PID reuse.
    let bound_window_identity: Option<(isize, u32, u64)> = if let Some(bg) = &req.background {
        Some((bg.hwnd, bg.pid, bg.process_start_time))
    } else if let Some(hwnd) = req.target_hwnd.filter(|h| *h != 0) {
        crate::agent::capture::list_visible_windows()
            .into_iter()
            .find(|w| w.hwnd == hwnd)
            .map(|w| (w.hwnd, w.pid, w.process_start_time))
    } else {
        None
    };

    let recoverable = !handled_locally && !team && req.mode == AgentMode::Drive;
    let save_run = |status: &str, summary: &str, count: u32, exe: &str, goal: &str, progress: &[String], notes: &[String]| {
        let snapshot = if recoverable && status != "completed" {
            let checkpoint = Checkpoint {
                id: run_id.clone(), original: req.task.clone(), model: req.provider.model_spec.clone(),
                endpoint: req.provider.base_url.clone(), goal: goal.to_owned(), app: exe.to_owned(),
                progress: recent_progress(progress, 16), notes: recent_progress(notes, 5),
            };
            serde_json::to_string(&checkpoint).ok().and_then(|data| crate::connections::seal_settings(&data).ok())
        } else { None };
        if status == "interrupted" && snapshot.is_none() { return; }
        let record = AgentRunRecord {
            resumable: snapshot.is_some(), id: run_id.clone(), created_at: Utc::now().to_rfc3339(),
            task: req.task.clone(), mode: req.mode, model_spec: req.provider.model_spec.clone(),
            status: status.to_owned(), summary: summary.to_owned(), steps_count: count,
            duration_ms: started.elapsed().as_millis() as u64, app_exe: exe.to_owned(),
        };
        if storage.insert_agent_run(&record, snapshot.as_deref(), req.resume_id.as_deref()).is_err() {
            log::warn!("Could not save desktop task history.");
        }
    };

    let mut turn = 0;
    if !handled_locally && !team && !guide && !background && !dry_run && req.mode == AgentMode::Drive {
        runtime.accept_changes(true);
    }
    // A change the user is saying on the last turn still counts.
    'turns: while turn < max_turns || runtime.has_change() {
        turn += 1;
        if handled_locally {
            break;
        }
        last_turn = turn;
        metrics.model_turns = turn;
        if runtime.cancelled() {
            final_status = "killed".into();
            final_summary = "Stopped by killswitch (double-Esc or Stop)".into();
            break;
        }

        // Wait if paused by physical mouse/keyboard touch.
        if runtime.killswitch.is_user_interrupted() && !runtime.cancelled() {
            let _ = app.emit(
                "agent://status",
                AgentStatusEvent {
                    run_id: run_id.clone(),
                    phase: "paused".into(),
                    task: req.task.clone(),
                    mode: req.mode,
                    model_spec: req.provider.model_spec.clone(),
                    turn,
                    max_turns,
                    message: format!("{} Resume when ready, or press Esc twice to stop.", runtime.killswitch.pause_reason()),
                    app_exe: last_app_exe.clone(),
                    is_elevated: false,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                    confirm: None,
                },
            );
            while runtime.killswitch.is_user_interrupted() && !runtime.cancelled() {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            // Resume refocuses the target window. Give Windows a moment to finish
            // the switch so the focus checks below do not end the run.
            let target = runtime.resume_target.load(Ordering::SeqCst);
            if target != 0 && !background {
                for _ in 0..30 {
                    if foreground_hwnd() == target || runtime.cancelled() { break; }
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
            }
        }
        if runtime.cancelled() {
            final_status = "killed".into();
            final_summary = "Stopped while paused".into();
            break;
        }
        // What the user just said wins. Approval words in the first request no longer count.
        let changes = runtime.take_changes();
        if !changes.is_empty() {
            let change = changes.join(" ");
            goal = changed_goal(&goal, &change);
            asked.clear(); // A changed goal needs fresh approval for risky actions.
            said_approval_used = false;
            last_dispatch = None;
            follow_up_window = None;
            recent_mutating.clear();
            consecutive_unchanged = 0;
            verify_next = false;
            pending_crop = None;
            // Room to carry out the change, within the same limit.
            turn = turn.min(max_turns / 2).max(1);
            step_index += 1;
            emit_local_step(step_index, format!("change \"{change}\""), format!("You said: {change}"), "executed", "Changed the task.".into(), 0);
        } else if turn > max_turns {
            break;
        }

        // Save at turn boundaries. An unexpected shutdown leaves an explicit
        // continuation point, never an instruction to restart on launch.
        if recoverable {
            save_run("interrupted", "Stopped before the task finished. Check the current window before continuing.",
                step_index, &last_app_exe, &goal, &completed_steps, &notes);
        }

        // 1. Capture screen + inspect Windows UI Automation tree.
        let _ = app.emit(
            "agent://status",
            AgentStatusEvent {
                run_id: run_id.clone(),
                phase: "capturing".into(),
                task: req.task.clone(),
                mode: req.mode,
                model_spec: req.provider.model_spec.clone(),
                turn,
                max_turns,
                message: format!("Turn {turn}/{max_turns}: capturing Windows screen & UIA tree..."),
                app_exe: last_app_exe.clone(),
                is_elevated: false,
                elapsed_ms: started.elapsed().as_millis() as u64,
                confirm: None,
            },
        );

        let target_hwnd = if req.mode.needs_window() {
            req.target_hwnd
        } else {
            None
        };

        if let Some(hwnd) = target_hwnd.filter(|_| !background) {
            if turn == 1 {
                // Give the user time to focus the selected window without taking focus ourselves.
                for _ in 0..50 {
                    if foreground_hwnd() == hwnd || runtime.cancelled() { break; }
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
                if runtime.cancelled() {
                    final_status = "killed".into();
                    final_summary = "Stopped before target capture.".into();
                    break;
                }
                runtime.killswitch.armed.store(true, Ordering::SeqCst);
            }
            if foreground_hwnd() != hwnd {
                final_summary = "Target window lost focus. No further actions sent.".into();
                break;
            }
        }
        if runtime.cancelled() {
            final_status = "killed".into();
            final_summary = "Stopped before capture.".into();
            break;
        }
        if let Some((hwnd, _)) = &follow_up_window {
            if last_dispatch.is_none() && !background && foreground_hwnd() != *hwnd {
                // A fresh launch can lose focus for a moment (splash screen, our own
                // overlay). Bring the launched app back instead of giving up.
                let _ = focus_window(*hwnd);
                for _ in 0..10 {
                    if foreground_hwnd() == *hwnd || runtime.cancelled() { break; }
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
            }
        }
        let mut captured = capture_frame(&mut gate, target_hwnd, ROUTINE_EDGE, 78);
        if captured.is_err() {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            if runtime.cancelled() {
                final_status = "killed".into();
                final_summary = "Stopped during capture".into();
                break;
            }
            if !background && target_hwnd.is_some_and(|h|foreground_hwnd()!=h) {
                final_status="killed".into();
                final_summary="Target lost focus during capture recovery.".into();
                break;
            }
            captured = capture_frame(&mut gate, target_hwnd, ROUTINE_EDGE, 78);
        }
        let mut frame = match captured {
            Ok(f) => f,
            Err(e) => {
                final_status = "error".into();
                final_summary = format!("Screen capture failed: {e}");
                break;
            }
        };

        if let Some((b_hwnd, b_pid, b_start)) = bound_window_identity {
            if !verify_window_identity(b_hwnd, b_pid, b_start) {
                final_status = "killed".into();
                final_summary = "Target window closed or changed process identity. Stopped safely.".into();
                break;
            }
        }
        sync_stage_window(&app, frame.capture_rect, !background);
        metrics.screen_capture_ms += frame.capture_ms;
        let inspection = inspect_window(target_hwnd, &frame);
        // Black out password boxes and controls that show a secret before anything is uploaded.
        let masks: Vec<_> = inspection.elements.iter()
            .filter(|e| e.is_password || crate::agent::privacy::holds_secret(&e.name))
            .map(|e| e.rect)
            .collect();
        if let Err(e) = crate::agent::capture::mask_frame(&mut frame, masks) {
            final_status = "error".into();
            final_summary = format!("Could not hide private fields: {e}");
            break;
        }
        if !background && inspection.hwnd != 0 {
            runtime.resume_target.store(inspection.hwnd, Ordering::SeqCst);
        }
        metrics.accessibility_ms += inspection.inspect_ms;
        if let Some(target) = &req.background {
            if frame.target_hwnd != Some(target.hwnd) || frame.window_title != target.title
                || !frame.app_exe.eq_ignore_ascii_case(&target.app_exe)
                || crate::live::process(target.hwnd).ok() != Some(target.pid) {
                final_summary = "Window changed. Refresh the list and select it again.".into();
                break;
            }
        }
        if let Some((hwnd,exe)) = &follow_up_window {
            if last_dispatch.is_none() && !matches_launch(*hwnd,exe,inspection.hwnd,&inspection.app_exe) {
                final_summary = "The launched app lost focus. No follow-up input was sent.".into();
                break;
            }
        }
        // An action approval comes too late to protect an outbound screenshot.
        if !req.provider.model_spec.starts_with("demo:") {
            if crate::agent::privacy::is_private_window(&frame.app_exe, &frame.window_title)
                || crate::agent::privacy::is_private_window(&inspection.app_exe, &inspection.title) {
                final_summary = "Sharing stopped: this window is private (a password manager, bank or payment page). Switch to another window and try again.".into();
                break;
            }
            if !can_share_screen(&frame.app_exe, &inspection.app_exe, &safety_cfg.sensitive_apps)
                || inspection.hwnd == 0
                || (!background && foreground_hwnd() != inspection.hwnd)
                || target_hwnd.is_some_and(|h| h != inspection.hwnd) {
                final_summary = "Sharing stopped. Focus a non-sensitive window and try again.".into();
                break;
            }
        }
        if team && (Some(inspection.hwnd) != target_hwnd || foreground_hwnd() != inspection.hwnd
            || inspection.elements.iter().all(|e| e.is_password || !e.enabled)) {
            final_summary = "No readable controls in the selected window or focus changed. Check the target before retrying.".into();
            break;
        }
        last_app_exe = inspection.app_exe.clone();
        if launch.is_some_and(|exe|exe.eq_ignore_ascii_case(&last_app_exe)) {
            final_status = "completed".into();
            final_summary = format!("{last_app_exe} is in front.");
            break;
        }

        if inspection.is_elevated && !dry_run {
            feedback.push(format!(
                "Warning: {} is running as Administrator; SendInput may be blocked by Windows UIPI.",
                inspection.app_exe
            ));
        }

        let _ = app.emit(
            "agent://stage",
            StageOverlayEvent {
                visible: !background,
                mode: req.mode,
                phase: "planning".into(),
                pointer_norm: trail.last().copied(),
                highlight_label: Some("Looking".into()),
                status_text: String::new(),
                recent_trail: trail.clone(),
            },
        );

        let _ = app.emit(
            "agent://status",
            AgentStatusEvent {
                run_id: run_id.clone(),
                phase: "planning".into(),
                task: req.task.clone(),
                mode: req.mode,
                model_spec: req.provider.model_spec.clone(),
                turn,
                max_turns,
                message: if team { "Operator · inspecting selected window".into() } else { format!("Streaming plan from {}...", req.provider.model_spec) },
                app_exe: inspection.app_exe.clone(),
                is_elevated: inspection.is_elevated,
                elapsed_ms: started.elapsed().as_millis() as u64,
                confirm: None,
            },
        );

        // A fresh observation is necessary, but a pixel change alone cannot prove success.
        let unchanged_after_input = last_dispatch.as_ref()
            .is_some_and(|(_,before)| before == &frame.jpeg_base64);
        if verify_next {
            if unchanged_after_input {
                consecutive_unchanged += 1;
                if consecutive_unchanged >= 3 {
                    final_status = "error".into();
                    final_summary = format_turn_limit_summary(&completed_steps, &last_app_exe, step_index, true);
                    break 'turns;
                }
                feedback.push("No visible change after input. Inspect the target or try a different approach. Never replay uncertain input.".into());
            } else {
                consecutive_unchanged = 0;
                feedback.push("Check the latest screen or accessible controls against the goal. State visible evidence before finishing. Never repeat an action from the prior screen.".into());
            }
            verify_next = false;
        }
        let context = build_turn_context(
            &goal,
            &frame,
            &inspection,
            turn,
            max_turns,
            &confirmed,
            &feedback,
            &notes,
            dry_run && !guide,
        );

        // 2. Stream planner lines and execute each line as it arrives!
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let provider_cfg = req.provider.clone();
        let frame_for_stream = frame.clone();
        let insp_for_stream = inspection.clone();
        let task_for_stream = goal.clone();
        let scope = format!("{run_id}:{}", inspection.hwnd);
        let crop_for_stream = pending_crop.take();

        let inference_start = std::time::Instant::now();
        let mut first_response = None;
        let stream_handle = tokio::spawn(async move {
            let result = stream_plan_turn(
                &provider_cfg,
                &context,
                &frame_for_stream,
                crop_for_stream.as_deref(),
                &insp_for_stream,
                &task_for_stream,
                &scope,
                tx.clone(),
            )
            .await;
            // Flush an unterminated line only on a clean provider response.
            if result.is_ok() { let _ = tx.send("\n".into()); }
            result
        });

        let mut parser = StreamingLineParser::new();
        let mut turn_done = false;
        let mut commands_this_turn = 0u32;
        let mut last_chunk = std::time::Instant::now();

        loop {
            if !dry_run && (runtime.killswitch.is_user_interrupted() || runtime.has_change()) && !runtime.cancelled() {
                // A partial plan may contain notes or speech without any desktop input.
                // Keep the turn budget only if there is no input to verify.
                if !verify_next { turn -= 1; }
                stream_handle.abort();
                continue 'turns;
            }
            let chunk = match tokio::time::timeout(std::time::Duration::from_millis(150), rx.recv()).await {
                Ok(value) => value,
                Err(_) if !runtime.cancelled() => {
                    let budget = if first_response.is_some() { 20 } else { 45 };
                    if last_chunk.elapsed().as_secs() < budget { continue; }
                    stream_handle.abort();
                    if can_retry(true, commands_this_turn, retries, turn, max_turns) && retries == 0 {
                        retries += 1;
                        feedback.push("Timed out before any action. Continue from this fresh screen.".into());
                        continue 'turns;
                    }
                    final_status = "error".into();
                    final_summary = if verify_next {
                        "The model stopped responding after input. Check the window before retrying."
                    } else {
                        "The model stopped responding. Test your provider connection."
                    }.into();
                    break 'turns;
                },
                Err(_) => {
                    stream_handle.abort();
                    final_status = "killed".into();
                    final_summary = "Stopped while waiting for the model.".into();
                    break 'turns;
                }
            };
            if chunk.as_ref().is_some_and(|c| !c.trim().is_empty()) {
                last_chunk = std::time::Instant::now();
            }
            if first_response.is_none() && chunk.as_ref().is_some_and(|c| !c.trim().is_empty()) {
                let first_ms = inference_start.elapsed().as_millis() as u64;
                first_response = Some(first_ms);
                if metrics.provider_first_token_ms == 0 {
                    metrics.provider_first_token_ms = first_ms;
                }
            }
            let parsed_lines = match chunk {
                Some(ref c) => parser.push_chunk(c),
                None if guide => parser.finish(),
                None => Vec::new(),
            };

            let mut items = std::collections::VecDeque::from(parsed_lines);
            while let Some(item) = items.pop_front() {
                if runtime.cancelled() {
                    final_status = "killed".into();
                    final_summary = "Stopped by killswitch".into();
                    turn_done = true;
                    break;
                }

                if runtime.has_change() {
                    stream_handle.abort();
                    continue 'turns;
                }
                match item {
                    ParsedLine::Prose(_) => continue,
                    ParsedLine::Rejected { raw, reason } => {
                        feedback.push(format!("Rejected '{raw}': {reason}"));
                        continue;
                    }
                    ParsedLine::Command { cmd: AgentCommand::Part { now, total, text }, raw } => {
                        if guide { continue; }
                        let _ = app.emit("agent://progress", TaskProgressEvent {
                            run_id: run_id.clone(), done: parts_before + now - 1, total: parts_before + total, part: text,
                        });
                        // The AI sees its own count in the next turn, so it goes on from there.
                        if confirmed.last() != Some(&raw) {
                            confirmed.push(raw);
                        }
                        continue;
                    }
                    ParsedLine::Command { cmd, raw } => {
                        // A completion generated from the pre-input frame cannot verify the result.
                        if needs_fresh_result(verify_next, &cmd) {
                            stream_handle.abort();
                            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                            continue 'turns;
                        }
                        step_index += 1;
                        commands_this_turn += 1;

                        // Guide consumes the first suggestion here, before approval or dispatch.
                        if guide {
                            if let AgentCommand::Say { text } = &cmd {
                                notes.push(text.clone());
                                continue;
                            }
                            if matches!(&cmd, AgentCommand::Note { .. } | AgentCommand::Wait { .. } | AgentCommand::WaitFor { .. }) {
                                continue;
                            }
                            let point = cmd.target_point();
                            let hint = notes.last().cloned().unwrap_or_else(|| match &cmd {
                                AgentCommand::Done { summary } => summary.clone(),
                                _ => cmd.short_label(),
                            });
                            let _ = app.emit("agent://stage", StageOverlayEvent {
                                visible: !background, mode: req.mode, phase: "dry_run".into(),
                                pointer_norm: point, highlight_label: point.map(|_| "Here".into()),
                                status_text: hint.clone(), recent_trail: Vec::new(),
                            });
                            final_status = "completed".into();
                            final_summary = hint;
                            stream_handle.abort();
                            break 'turns;
                        }

                        let mut verdict = evaluate_command(&cmd, Some(&inspection), &safety_cfg);
                        // Text-only planners cannot see the screen. Ask only when their pointer
                        // target is not a control Windows can name; typing and keys follow the
                        // normal rules above.
                        if matches!(req.provider.model_spec.trim().to_ascii_lowercase().split(':').next(),Some("opencode"|"claude-cli"|"acp"|"swooplet"))
                            && cmd.target_point().is_some() && !crate::agent::safety::target_is_known_control(&cmd, &inspection)
                            && (cmd.is_mutating() || matches!(&cmd,AgentCommand::Move{..})) && verdict.action == SafetyAction::Allow {
                            verdict.action = SafetyAction::Confirm;
                            verdict.reason = "Text-only plan. Verify the target and action.".into();
                        }

                        // "Post this on X" already approves clicking Post: ask again only
                        // for a second such step in the same run, or for money and deleting.
                        if verdict.action == SafetyAction::Confirm
                            && !asked.starts_with("Earlier result for context only.")
                            && !said_approval_used
                            && matches!(verdict.rule.as_str(), "risky_ui_target" | "windows_confirm_combo")
                            && crate::agent::safety::request_approves(&asked, &cmd, Some(&inspection))
                        {
                            said_approval_used = true;
                            verdict.action = SafetyAction::Allow;
                            verdict.reason = "You asked for this in your request.".into();
                            verdict.rule = "said_in_request".into();
                        }

                        if verdict.action == SafetyAction::Deny {
                            feedback.push(format!("Denied '{}': {}", raw, verdict.reason));
                            let _ = app.emit(
                                "agent://step",
                                AgentStepEvent {
                                    run_id: run_id.clone(),
                                    step_index,
                                    turn,
                                    raw,
                                    label: cmd.short_label(),
                                    verdict,
                                    status: "denied".into(),
                                    detail: "Blocked by Windows safety gate".into(),
                                    norm_point: None,
                                    capture_ms: frame.capture_ms,
                                    dispatch_ms: 0,
                                    timestamp: Utc::now().to_rfc3339(),
                                },
                            );
                            stream_handle.abort();
                            final_summary = "Action blocked by the safety gate.".into();
                            break 'turns;
                        }

                        // Interactive confirmation in live Drive / TargetApp mode.
                        if verdict.action == SafetyAction::Confirm && !dry_run {
                            let (c_tx, c_rx) = oneshot::channel::<bool>();
                            runtime.open_confirm(&run_id, step_index, c_tx);

                            let prompt = ConfirmPromptPayload {
                                run_id: run_id.clone(),
                                step_index,
                                command_label: cmd.short_label(),
                                raw: raw.clone(),
                                reason: verdict.reason.clone(),
                                risk_score: verdict.risk_score,
                            };
                            let _ = app.emit(
                                "agent://status",
                                AgentStatusEvent {
                                    run_id: run_id.clone(),
                                    phase: "awaiting_confirm".into(),
                                    task: req.task.clone(),
                                    mode: req.mode,
                                    model_spec: req.provider.model_spec.clone(),
                                    turn,
                                    max_turns,
                                    message: format!("Confirm action: {}", cmd.short_label()),
                                    app_exe: inspection.app_exe.clone(),
                                    is_elevated: inspection.is_elevated,
                                    elapsed_ms: started.elapsed().as_millis() as u64,
                                    confirm: Some(prompt),
                                },
                            );

                            let approved = tokio::time::timeout(
                                std::time::Duration::from_secs(30),
                                c_rx,
                            )
                            .await
                            .ok()
                            .and_then(|r| r.ok())
                            .unwrap_or(false);

                            if let Ok(mut slot) = runtime.pending_confirm.lock() {
                                if matches!(slot.as_ref(), Some((r,s,_)) if r==&run_id && *s==step_index) { *slot = None; }
                            }
                            if !approved || runtime.cancelled() {
                                feedback.push(format!("User declined '{}'", raw));
                                let _ = app.emit(
                                    "agent://step",
                                    AgentStepEvent {
                                        run_id: run_id.clone(),
                                        step_index,
                                        turn,
                                        raw,
                                        label: cmd.short_label(),
                                        verdict,
                                        status: "skipped".into(),
                                        detail: "Declined by user".into(),
                                        norm_point: None,
                                        capture_ms: frame.capture_ms,
                                        dispatch_ms: 0,
                                        timestamp: Utc::now().to_rfc3339(),
                                    },
                                );
                                stream_handle.abort();
                                final_status = "killed".into();
                                final_summary = "Approval declined, expired or cancelled.".into();
                                break 'turns;
                            }
                            // Approving from the dashboard takes focus. Bring the target back
                            // ourselves, then require a fresh, matching capture before acting.
                            if inspection.hwnd != 0 && foreground_hwnd() != inspection.hwnd {
                                let _ = focus_window(inspection.hwnd);
                            }
                            let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
                            let mut unchanged = false;
                            while !runtime.cancelled() && std::time::Instant::now() < until {
                                if inspection.hwnd != 0 && foreground_hwnd() == inspection.hwnd {
                                    runtime.killswitch.clear_pause();
                                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                                    if runtime.cancelled() || runtime.killswitch.is_user_interrupted()
                                        || foreground_hwnd() != inspection.hwnd { break; }
                                    unchanged = capture_frame(&mut FrameGate::new(), target_hwnd, ROUTINE_EDGE, 78)
                                        // Hide the same areas first, or a masked frame never matches.
                                        .and_then(|mut fresh| {
                                            crate::agent::capture::mask_frame(&mut fresh, frame.masked.clone())?;
                                            Ok(fresh)
                                        })
                                        .is_ok_and(|fresh| fresh.jpeg_base64 == frame.jpeg_base64
                                            && fresh.capture_rect.x == frame.capture_rect.x
                                            && fresh.capture_rect.y == frame.capture_rect.y
                                            && fresh.capture_rect.width == frame.capture_rect.width
                                            && fresh.capture_rect.height == frame.capture_rect.height);
                                    break;
                                }
                                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                            }
                            if !unchanged || foreground_hwnd() != inspection.hwnd {
                                stream_handle.abort();
                                final_status = "killed".into();
                                final_summary = "Target changed or lost focus. No approved action sent. Retry from the current screen.".into();
                                break 'turns;
                            }
                        }

                        if runtime.killswitch.is_user_interrupted() && !dry_run {
                            stream_handle.abort();
                            if !verify_next { turn -= 1; }
                            feedback.push("User interrupted. Inspect the current screen before continuing.".into());
                            continue 'turns;
                        }

                        // Update stage overlay pointer before acting!
                        if let Some((tx_n, ty_n)) = cmd.target_point() {
                            trail.push((tx_n, ty_n));
                            if trail.len() > 8 {
                                trail.remove(0);
                            }
                            let _ = app.emit(
                                "agent://stage",
                                StageOverlayEvent {
                                    visible: true,
                                    mode: req.mode,
                                    phase: if dry_run { "dry_run" } else { "acting" }.into(),
                                    pointer_norm: Some((tx_n, ty_n)),
                                    highlight_label: Some(match (&cmd, crate::agent::safety::target_name(&cmd, &inspection)) {
                                        (AgentCommand::Scroll { .. }, _) => "Scrolling".into(),
                                        (AgentCommand::Inspect { .. }, _) => "Looking closer".into(),
                                        (AgentCommand::Drag { .. }, _) => "Dragging".into(),
                                        (_, Some(name)) => name,
                                        (AgentCommand::Move { .. }, None) => "Pointing".into(),
                                        _ => "Clicking".into(),
                                    }),
                                    status_text: String::new(),
                                    recent_trail: trail.clone(),
                                },
                            );
                        }

                        // Handle special meta commands.
                        match &cmd {
                            AgentCommand::Note { text } => {
                                notes.push(text.clone());
                            }
                            AgentCommand::Say { text } => {
                                spoken_reply.clone_from(text);
                                let _ = app.emit(
                                    "agent://status",
                                    AgentStatusEvent {
                                        run_id: run_id.clone(),
                                        phase: "acting".into(),
                                        task: req.task.clone(),
                                        mode: req.mode,
                                        model_spec: req.provider.model_spec.clone(),
                                        turn,
                                        max_turns,
                                        message: text.clone(),
                                        app_exe: inspection.app_exe.clone(),
                                        is_elevated: inspection.is_elevated,
                                        elapsed_ms: started.elapsed().as_millis() as u64,
                                        confirm: None,
                                    },
                                );
                            }
                            AgentCommand::Inspect { x, y, w, h } => {
                                if let Ok(crop) = capture_zoom_crop(&frame, *x, *y, *w, *h, true) {
                                    pending_crop = Some(crop);
                                }
                            }
                            AgentCommand::Done { summary } => {
                                if unchanged_after_input && !team {
                                    stream_handle.abort();
                                    final_status="error".into();
                                    final_summary="Input was dispatched but no screen change was visible. Check the result before retrying.".into();
                                    break 'turns;
                                }
                                final_status = "completed".into();
                                final_summary = summary.clone();
                                turn_done = true;
                            }
                            _ => {}
                        }

                        if let AgentCommand::WaitFor { text, gone, ms } = &cmd {
                            if !dry_run {
                                stream_handle.abort();
                                let t0 = std::time::Instant::now();
                                let seen = wait_for_text(&runtime, target_hwnd, &frame, text, *gone, *ms).await;
                                emit_local_step(step_index, raw.clone(), cmd.short_label(), "executed", seen.clone(), t0.elapsed().as_millis() as u64);
                                confirmed.push(raw);
                                feedback.push(seen);
                                continue 'turns;
                            }
                        }
                        // The user spoke or took over just now: look again instead of ending the run.
                        if !dry_run && !runtime.cancelled() && (runtime.killswitch.is_user_interrupted() || runtime.has_change()) {
                            stream_handle.abort();
                            if !verify_next { turn -= 1; }
                            continue 'turns;
                        }
                        if runtime.cancelled() || target_hwnd.is_some_and(|hwnd| foreground_hwnd() != hwnd)
                            || (!dry_run && (runtime.killswitch.is_user_interrupted() || foreground_hwnd() != inspection.hwnd)) {
                            stream_handle.abort();
                            final_status = "killed".into();
                            final_summary = "Run stopped or target lost focus before dispatch.".into();
                            break 'turns;
                        }
                        // The planner can repeat a line in one stream or alternate A -> B -> A -> B.
                        // Stop before dispatch. Never replay an ambiguous desktop action.
                        if !dry_run && cmd.is_mutating() {
                            if repeated_dispatch(last_dispatch.as_ref(), &cmd, &frame.jpeg_base64)
                                || detect_execution_loop(&recent_mutating, &raw)
                            {
                                stream_handle.abort();
                                final_status = "error".into();
                                final_summary = format_turn_limit_summary(&completed_steps, &last_app_exe, step_index, true);
                                break 'turns;
                            }
                            last_dispatch = Some((cmd.clone(), frame.jpeg_base64.clone()));
                            recent_mutating.push(raw.clone());
                            if recent_mutating.len() > 8 {
                                recent_mutating.remove(0);
                            }
                        }
                        let exec = execute_command(&cmd, &frame, req.mode, true, &|| !runtime.cancelled() && !runtime.killswitch.is_user_interrupted() && foreground_hwnd()==inspection.hwnd);
                        match exec {
                            Ok(outcome) => {
                                metrics.execution_ms += outcome.dispatch_ms;
                                if !outcome.dry_run && matches!(&cmd, AgentCommand::Click { .. } | AgentCommand::DoubleClick { .. }) {
                                    let _ = app.emit("agent://stage", StageOverlayEvent {
                                        visible: true, mode: req.mode, phase: "clicked".into(),
                                        pointer_norm: cmd.target_point(), highlight_label: Some("Clicked".into()),
                                        status_text: String::new(), recent_trail: trail.clone(),
                                    });
                                }
                                if first_action && cmd.is_mutating() && !dry_run && !outcome.dry_run {
                                    first_action = false;
                                    let _ = app.emit_to("main", "agent://first-action", serde_json::json!({
                                        "runId": &run_id, "capture": frame.capture_ms,
                                        "response": first_response, "input": outcome.dispatch_ms,
                                        "elapsed": started.elapsed().as_millis() as u64
                                    }));
                                }
                                confirmed.push(raw.clone());
                                if !outcome.dry_run && cmd.is_mutating() {
                                    completed_steps.push(cmd.short_label());
                                }
                                let _ = app.emit(
                                    "agent://step",
                                    AgentStepEvent {
                                        run_id: run_id.clone(),
                                        step_index,
                                        turn,
                                        raw,
                                        label: cmd.short_label(),
                                        verdict,
                                        status: if outcome.dry_run {
                                            "previewed".into()
                                        } else {
                                            "executed".into()
                                        },
                                        detail: outcome.detail,
                                        norm_point: outcome.norm_point,
                                        capture_ms: frame.capture_ms,
                                        dispatch_ms: outcome.dispatch_ms,
                                        timestamp: Utc::now().to_rfc3339(),
                                    },
                                );
                            }
                            // Interrupted halfway: never assume it was done or not done.
                            Err(_) if !dry_run && runtime.killswitch.is_user_interrupted() && !runtime.cancelled() => {
                                stream_handle.abort();
                                last_dispatch = None;
                                recent_mutating.pop();
                                feedback.push(format!("'{raw}' was interrupted and may be partly done. Check the screen before repeating it."));
                                continue 'turns;
                            }
                            Err(e) => {
                                final_status = "error".into();
                                let reason = sanitize_provider_error(&e.to_string());
                                final_summary = if matches!(&cmd, AgentCommand::TypeText { .. }) {
                                    format!("Step {step_index} · Typing stopped. {reason}")
                                } else {
                                    format!("Step {step_index} failed. Check the app before retrying. {reason}")
                                };
                                feedback.push(format!("Execution error on '{raw}': {e}"));
                                let _ = app.emit(
                                    "agent://step",
                                    AgentStepEvent {
                                        run_id: run_id.clone(),
                                        step_index,
                                        turn,
                                        raw,
                                        label: cmd.short_label(),
                                        verdict,
                                        status: "error".into(),
                                        detail: e.to_string(),
                                        norm_point: None,
                                        capture_ms: frame.capture_ms,
                                        dispatch_ms: 0,
                                        timestamp: Utc::now().to_rfc3339(),
                                    },
                                );
                                stream_handle.abort();
                                break 'turns;
                            }
                        }

                        // A one-step local model has no completion token. Never replay the task.
                        if matches!(parse_model_spec(&req.provider.model_spec), Ok((ProviderVendor::Swooplet, _))) {
                            final_status = "completed".into();
                            final_summary = if dry_run {format!("Preview only · {}", cmd.short_label())}
                                else {format!("Sent {}. Check the result in the target window.",cmd.short_label())};
                            stream_handle.abort();
                            break 'turns;
                        }
                        // Exclude approval and dispatch time from the provider idle budget.
                        last_chunk = std::time::Instant::now();
                        // Allow tight, safe micro-batches (e.g. click field -> type text -> press enter),
                        // but always stop and re-observe after screen-changing commands or 3 mutating actions.
                        if !team && !dry_run && cmd.is_mutating() {
                            verify_next = true;
                            if is_screen_changing_boundary(&cmd) || commands_this_turn >= 3 {
                                // The plan may name what to wait for next. Nothing else from it runs.
                                if items.is_empty() {
                                    if let Ok(Some(more)) = tokio::time::timeout(std::time::Duration::from_millis(100), rx.recv()).await {
                                        items.extend(parser.push_chunk(&more));
                                    }
                                }
                                stream_handle.abort();
                                if let Some(ParsedLine::Command { cmd: AgentCommand::WaitFor { text, gone, ms }, raw }) = items.pop_front() {
                                    // Let the old screen go first, or its text answers the wait.
                                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                                    let t0 = std::time::Instant::now();
                                    let seen = wait_for_text(&runtime, target_hwnd, &frame, &text, gone, ms).await;
                                    step_index += 1;
                                    emit_local_step(step_index, raw, seen.clone(), "executed", String::new(), t0.elapsed().as_millis() as u64);
                                    feedback.push(seen);
                                } else {
                                    settle(&runtime, target_hwnd, 1200).await;
                                }
                                continue 'turns;
                            }
                        }
                        // Never use two live team actions from the same observation.
                        if team && (cmd.is_mutating() || matches!(&cmd,AgentCommand::Move{..})) {
                            stream_handle.abort();
                            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                            continue 'turns;
                        }
                        if team && turn_done {
                            review_labels = Some(inspection.elements.iter()
                                .filter(|e| !e.is_password && !e.name.trim().is_empty() && e.name.len()<=256)
                                .take(60).map(|e|e.name.clone()).collect());
                        }
                        if turn_done || commands_this_turn >= 6 {
                            break;
                        }
                    }
                }
            }

            if chunk.is_none() || turn_done || commands_this_turn >= 6 {
                break;
            }
        }

        if guide && !turn_done && !notes.is_empty() {
            final_summary = notes.join(" ");
            final_status = "completed".into();
            stream_handle.abort();
            break 'turns;
        }
        if turn_done || commands_this_turn >= 6 {
            stream_handle.abort();
            if turn_done { break; }
        } else {
            let failure = match stream_handle.await {
                Ok(Ok(())) if commands_this_turn == 0 => Some(("No usable commands received.".to_owned(), true)),
                Ok(Ok(())) => None,
                Ok(Err(err)) => {
                    let transient = err.downcast_ref::<reqwest::Error>()
                        .map(|e| e.is_timeout() || e.is_connect()).unwrap_or(false)
                        || ["HTTP 429:", "HTTP 502:", "HTTP 503:", "HTTP 504:"]
                            .iter().any(|code| err.to_string().contains(*code));
                    Some((err.to_string(), transient))
                }
                Err(err) => Some((format!("Planner stopped unexpectedly: {err}"), false)),
            };
            if let Some((reason, transient)) = failure {
                if can_retry(transient, commands_this_turn, retries, turn, max_turns) {
                    retries += 1;
                    feedback.push("No action taken. Return a valid command or explicit done.".into());
                    tokio::time::sleep(std::time::Duration::from_millis(500 * retries as u64)).await;
                    continue;
                }
                final_summary = reason;
                break;
            }
        }

        if verify_next {
            settle(&runtime, target_hwnd, 320).await;
        }
    }

    runtime.accept_changes(false);
    if let Some(labels) = review_labels {
        // End input before review. Never auto-retry an uncertain action.
        let _ = app.emit("agent://status", AgentStatusEvent {
            run_id: run_id.clone(), phase:"planning".into(), task:req.task.clone(),
            mode:req.mode, model_spec:req.provider.model_spec.clone(), turn:last_turn,
            max_turns, message:"Reviewer · checking final window labels".into(),
            app_exe:last_app_exe.clone(), is_elevated:false,
            elapsed_ms:started.elapsed().as_millis() as u64, confirm:None,
        });
        let model = req.provider.model_spec.trim_start_matches("opencode:");
        let review = crate::opencode::review(model, &req.task, &labels);
        tokio::pin!(review);
        loop {
            if runtime.cancelled() {
                final_status = "killed".into();
                final_summary = "Review stopped. Check the window for changes.".into();
                break;
            }
            match tokio::time::timeout(std::time::Duration::from_millis(150),review.as_mut()).await {
                Err(_) => continue,
                Ok(Ok(evidence)) => { final_summary = format!("{final_summary} · {evidence}"); }
                Ok(Err(e)) => {
                    final_status = "error".into();
                    final_summary = format!("Unverified result. Actions may already have occurred. {e}");
                }
            }
            break;
        }
    }

    // A slow startup may finish just after the last action. Observe only.
    if let Some(exe) = launch.filter(|_|verify_next && final_summary.is_empty()) {
        for _ in 0..5 {
            if runtime.cancelled() || runtime.killswitch.is_user_interrupted() { break; }
            let hwnd = foreground_hwnd();
            if hwnd != 0 && crate::agent::capture::list_visible_windows().iter().any(|w|
                w.hwnd == hwnd && can_share_screen(&w.app_exe, exe, &safety_cfg.sensitive_apps)
            ) && foreground_hwnd() == hwnd {
                final_status = "completed".into();
                final_summary = format!("{exe} is in front.");
                last_app_exe = exe.into();
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        }
    }
    if verify_next && final_summary.is_empty() {
        final_status = "error".into();
        final_summary = format_turn_limit_summary(&completed_steps, &last_app_exe, step_index, false);
    }
    if final_summary.is_empty() {
        final_summary = format_turn_limit_summary(&completed_steps, &last_app_exe, step_index, false);
    }

    if final_status == "killed" {
        release_all_modifiers_and_buttons();
    }
    runtime.killswitch.disarm();
    if let Ok(mut id) = runtime.active_run_id.lock() {
        *id = None;
    }

    let elapsed_ms = started.elapsed().as_millis() as u64;
    metrics.total_ms = elapsed_ms;
    let _ = app.emit("agent://metrics", &metrics);

    // Keep the spoken answer in the timeline and history, even with a generic Done label.
    if final_status == "completed" && !spoken_reply.trim().is_empty() && !guide && !final_summary.contains(&spoken_reply) {
        final_summary = format!("{spoken_reply}\n{final_summary}");
    }

    save_run(&final_status, &final_summary, step_index, &last_app_exe, &goal, &completed_steps, &notes);
    runtime.running.store(false, Ordering::SeqCst);

    let _ = app.emit(
        "agent://status",
        AgentStatusEvent {
            run_id: run_id.clone(),
            phase: final_status.clone(),
            task: req.task.clone(),
            mode: req.mode,
            model_spec: req.provider.model_spec.clone(),
            turn: last_turn,
            max_turns,
            message: final_summary,
            app_exe: last_app_exe,
            is_elevated: false,
            elapsed_ms,
            confirm: None,
        },
    );

    if background { return; }
    // Keep the final Dry-Run preview visible briefly, then hide the stage overlay.
    if !handled_locally && !runtime.cancelled() && (guide || dry_run) {
        tokio::time::sleep(std::time::Duration::from_millis(if guide { 6500 } else { 1200 })).await;
    }
    if runtime.running.load(Ordering::SeqCst) { return; }
    let _ = app.emit(
        "agent://stage",
        StageOverlayEvent {
            visible: false,
            mode: req.mode,
            phase: "idle".into(),
            pointer_norm: None,
            highlight_label: None,
            status_text: String::new(),
            recent_trail: Vec::new(),
        },
    );
    sync_stage_window(
        &app,
        ScreenRect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        false,
    );
}

fn repeated_dispatch(last: Option<&(AgentCommand, String)>, cmd: &AgentCommand, frame: &str) -> bool {
    matches!(last, Some((previous, screen)) if previous == cmd && screen.as_str() == frame)
}

/// Detects alternating loops (A -> B -> A -> B) or 3+ identical recent commands.
fn detect_execution_loop(recent: &[String], next_raw: &str) -> bool {
    let n = recent.len();
    if n >= 2 && recent[n - 1] == next_raw && recent[n - 2] == next_raw {
        return true;
    }
    // Alternating A -> B -> A -> B (next is B when recent ends with [..., A, B, A])
    if n >= 3 && recent[n - 2] == next_raw && recent[n - 1] == recent[n - 3] && recent[n - 1] != next_raw {
        return true;
    }
    false
}

/// Returns true for commands that typically trigger navigation, dialogs, or window switches,
/// where the loop must pause and capture a fresh screenshot before acting again.
fn is_screen_changing_boundary(cmd: &AgentCommand) -> bool {
    match cmd {
        AgentCommand::DoubleClick { .. } | AgentCommand::Drag { .. } | AgentCommand::Inspect { .. } => true,
        AgentCommand::Press { keys } => keys.iter().any(|k| {
            matches!(
                k.as_str(),
                "enter" | "win" | "f5" | "escape" | "tab"
            )
        }),
        AgentCommand::TypeText { text } => text.contains('\n'),
        _ => false,
    }
}

/// Produces an honest, human-readable summary when a task stops at the turn limit or loop guard.
fn format_turn_limit_summary(
    completed_steps: &[String],
    last_app_exe: &str,
    step_count: u32,
    loop_stopped: bool,
) -> String {
    let app_label = if last_app_exe.is_empty() {
        "the target window".to_string()
    } else {
        last_app_exe.trim_end_matches(".exe").to_string()
    };
    if let Some(first_done) = completed_steps.first() {
        if loop_stopped {
            return format!(
                "{first_done}. Stopped because the screen stopped changing in {app_label}. Check the window before retrying."
            );
        }
        return format!(
            "{first_done}. Completed {step_count} step(s), but I couldn't confirm the rest finished in {app_label}."
        );
    }
    if loop_stopped {
        format!("Stopped to avoid repeating actions on an unchanged screen in {app_label}. Check the window before retrying.")
    } else {
        format!("Stopped after {step_count} step(s) because I couldn't confirm the task finished in {app_label}.")
    }
}

/// The follow-up must go to the launched app. Browsers often swap to a new
/// top-level window after start-up, so any window of the same executable counts.
fn matches_launch(expected:isize,exe:&str,actual:isize,app:&str)->bool {
    expected!=0 && actual!=0 && !exe.is_empty() && exe.eq_ignore_ascii_case(app)
}

fn needs_fresh_result(pending:bool,cmd:&AgentCommand)->bool {
    pending && matches!(cmd,AgentCommand::Done{..}|AgentCommand::Say{..})
}

fn can_retry(transient: bool, commands: u32, retries: u32, turn: u32, limit: u32) -> bool {
    transient && commands == 0 && retries < 2 && turn < limit
}

#[cfg(test)]
mod change_tests {
    use super::*;

    #[test]
    fn a_run_takes_changes_only_while_it_can_use_them() {
        let rt = AgentRuntime::new();
        assert!(!rt.takes_changes() && !rt.change_task("make it red"));
        rt.accept_changes(true);
        assert!(rt.takes_changes() && !rt.has_change());
        rt.killswitch.hold_for_voice();
        assert!(rt.has_change());
        rt.killswitch.clear_pause();
        assert!(!rt.has_change() && rt.change_task(" make it red ") && rt.has_change());
        let (tx, _rx) = oneshot::channel();
        rt.open_confirm("r", 1, tx);
        assert!(!rt.takes_changes());
        assert_eq!(rt.take_changes(), vec!["make it red".to_string()]);
        assert!(rt.take_changes().is_empty());
        rt.accept_changes(false);
        assert!(!rt.change_task("too late"));
    }

    #[test]
    fn standby_only_changes_the_same_active_unpaused_task() {
        let rt = AgentRuntime::new();
        rt.running.store(true, Ordering::SeqCst);
        *rt.active_run_id.lock().unwrap() = Some("new".into());
        rt.accept_changes(true);
        assert!(!rt.standby_change("old", "stop"));
        assert!(!rt.standby_change("new", "approve"));
        assert!(!rt.standby_change("new", "instead"));
        assert!(rt.standby_change("new", "Instead, use blue"));
        assert_eq!(rt.take_changes(), vec!["Instead, use blue"]);
        let (tx, _rx) = oneshot::channel();
        rt.open_confirm("new", 1, tx);
        assert!(!rt.standby_change("new", "actually click confirm"));
        assert!(rt.standby_change("new", "stop task"));
        assert!(rt.cancelled());
    }

    #[test]
    fn recovery_keeps_recent_progress_without_typed_text() {
        let labels = vec!["older".into(), "Type \"private\"".into(), "Press enter".into()];
        assert_eq!(recent_progress(&labels, 2), vec!["Entered text (contents omitted)", "Press enter"]);
    }

    #[test]
    fn a_change_keeps_the_task_and_wins_over_it() {
        let g = changed_goal("draw a house", "make the \"roof\" red");
        assert!(g.starts_with("draw a house") && g.contains("make the 'roof' red") && g.contains("wins"));
    }

    #[test]
    fn speaking_replaces_the_key_press_pause_and_ends_with_resume() {
        let rt = AgentRuntime::new();
        rt.killswitch.hold_for_voice();
        assert!(rt.killswitch.is_held_for_voice());
        assert_eq!(rt.killswitch.pause_reason(), "Listening for your change.");
        rt.resume_from_pause();
        assert!(!rt.killswitch.is_user_interrupted());
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::{
        can_retry, detect_execution_loop, format_turn_limit_summary, is_screen_changing_boundary,
        repeated_dispatch, AgentCommand,
    };
    #[test]
    fn follow_up_requires_the_launched_application() {
        assert!(super::matches_launch(7,"Notepad.exe",7,"notepad.exe"));
        assert!(super::matches_launch(7,"Notepad.exe",8,"Notepad.exe"));
        assert!(!super::matches_launch(7,"Notepad.exe",0,"Notepad.exe"));
        assert!(!super::matches_launch(7,"Notepad.exe",7,"Chrome.exe"));
        assert!(!super::matches_launch(0,"Notepad.exe",0,"Notepad.exe"));
    }

    #[test]
    fn completion_and_readback_must_follow_fresh_observation() {
        let done=AgentCommand::Done{summary:"Saved".into()};
        assert!(super::needs_fresh_result(true,&done));
        assert!(super::needs_fresh_result(true,&AgentCommand::Say{text:"Saved".into()}));
        assert!(!super::needs_fresh_result(false,&done));
        assert!(!super::needs_fresh_result(true,&AgentCommand::TypeText{text:"draft".into()}));
    }

    #[test]
    fn reject_sensitive_and_unidentified_frames_before_planning() {
        let blocked = vec![String::from("Vault.exe")];
        assert!(super::can_share_screen("Notes.exe", "notes.exe", &blocked));
        for (captured, inspected) in [("vault.exe", "Vault.exe"), ("unknown", "unknown"),
            ("", ""), ("notes.exe", "other.exe")] {
            assert!(!super::can_share_screen(captured, inspected, &blocked));
        }
    }

    #[test]
    fn suppress_identical_dispatch_only() {
        let cmd = AgentCommand::TypeText { text: "Hello".into() };
        let last = (cmd.clone(), String::from("first"));
        assert!(!repeated_dispatch(None, &cmd, "first"));
        assert!(repeated_dispatch(Some(&last), &cmd, "first"));
        assert!(!repeated_dispatch(Some(&last), &cmd, "second"));
        assert!(!repeated_dispatch(Some(&last), &AgentCommand::Press { keys: vec!["Tab".into()] }, "first"));
    }

    #[test]
    fn retry_only_before_actions_and_within_budget() {
        assert!(can_retry(true, 0, 0, 1, 4));
        assert!(!can_retry(true, 1, 0, 1, 4));
        assert!(!can_retry(true, 0, 2, 3, 4));
        assert!(!can_retry(true, 0, 0, 4, 4));
        assert!(!can_retry(false, 0, 0, 1, 4));
    }

    #[test]
    fn detects_alternating_and_repeated_loops() {
        let alternating = vec![
            "press win+s".to_string(),
            "type \"Chrome\"".to_string(),
            "press win+s".to_string(),
        ];
        assert!(detect_execution_loop(&alternating, "type \"Chrome\""));
        assert!(!detect_execution_loop(&alternating, "press enter"));

        let tripled = vec!["click 500 500".to_string(), "click 500 500".to_string()];
        assert!(detect_execution_loop(&tripled, "click 500 500"));
    }

    #[test]
    fn screen_changing_boundary_allows_click_then_type_micro_batch() {
        assert!(!is_screen_changing_boundary(&AgentCommand::TypeText { text: "hello".into() }));
        assert!(is_screen_changing_boundary(&AgentCommand::TypeText { text: "hello\n".into() }));
        assert!(is_screen_changing_boundary(&AgentCommand::Press { keys: vec!["enter".into()] }));
        assert!(is_screen_changing_boundary(&AgentCommand::Press { keys: vec!["win".into(), "s".into()] }));
        assert!(!is_screen_changing_boundary(&AgentCommand::Press { keys: vec!["ctrl".into(), "l".into()] }));
    }

    #[test]
    fn turn_limit_summary_is_human_friendly() {
        let msg = format_turn_limit_summary(&["Opened Google Chrome".into()], "chrome.exe", 2, false);
        assert!(msg.contains("Opened Google Chrome"));
        assert!(!msg.contains("turn limit"));
    }
}


#[test]
fn approval_is_ignored_right_after_the_prompt_appears() {
    let runtime=AgentRuntime::new();
    let (tx,mut rx)=oneshot::channel();
    runtime.open_confirm("one",1,tx);
    assert!(!runtime.answer_step("one",1,true));
    runtime.confirm_opened_ms.store(epoch_ms()-CONFIRM_MIN_DWELL_MS-1,Ordering::SeqCst);
    assert!(runtime.answer_step("one",1,true));
    assert_eq!(rx.try_recv(),Ok(true));
}

#[test]
fn declining_is_never_delayed() {
    let runtime=AgentRuntime::new();
    let (tx,mut rx)=oneshot::channel();
    runtime.open_confirm("one",1,tx);
    assert!(runtime.answer_step("one",1,false));
    assert_eq!(rx.try_recv(),Ok(false));
}

#[test]
fn confirmation_applies_once_to_exact_step() {
    let runtime=AgentRuntime::new();
    let (tx,mut rx)=oneshot::channel();
    *runtime.pending_confirm.lock().unwrap()=Some(("one".into(),3,tx));
    assert!(!runtime.answer_step("two",3,true));
    assert!(!runtime.answer_step("one",2,true));
    assert!(runtime.answer_step("one",3,true));
    assert!(!runtime.answer_step("one",3,true));
    assert_eq!(rx.try_recv(),Ok(true));
}
