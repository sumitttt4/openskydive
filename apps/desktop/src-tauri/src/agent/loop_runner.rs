use crate::agent::capture::{
    capture_frame, capture_zoom_crop, foreground_hwnd, exclude_window_from_capture, set_window_click_through,
    FrameGate, ScreenRect,
};
use crate::agent::commands::{AgentCommand, ParsedLine, StreamingLineParser};
use crate::agent::executor::{execute_command, AgentMode};
use crate::agent::hooks::KillswitchState;
use crate::agent::providers::{build_turn_context, parse_model_spec, stream_plan_turn, ProviderConfig, ProviderVendor};
use crate::agent::safety::{evaluate_command, SafetyAction, SafetyConfig, SafetyVerdict};
use crate::agent::uia::inspect_window;
use crate::storage::{AgentRunRecord, Storage};
use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRunRequest {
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
}

impl AgentRuntime {
    pub fn new() -> Self {
        Self {
            killswitch: KillswitchState::new(),
            running: AtomicBool::new(false),
            superseded: AtomicBool::new(false),
            pending_confirm: Mutex::new(None),
            active_run_id: Mutex::new(None),
        }
    }

    fn cancelled(&self) -> bool {
        self.superseded.load(Ordering::SeqCst) || self.killswitch.is_killed()
    }

    pub fn stop_active(&self) {
        self.killswitch.trigger_kill();
        if let Ok(mut slot) = self.pending_confirm.lock() {
            if let Some((_, _, tx)) = slot.take() {
                let _ = tx.send(false);
            }
        }
    }

    pub fn resolve_confirm(&self, approved: bool) -> bool {
        !approved && self.answer_step("", 0, false)
    }

    pub fn answer_step(&self, run: &str, step: u32, approved: bool) -> bool {
        if approved && run.is_empty() { return false; }
        if let Ok(mut slot) = self.pending_confirm.lock() {
            if !run.is_empty() && !matches!(slot.as_ref(), Some((r,s,_)) if r==run && *s==step) { return false; }
            if let Some((_, _, tx)) = slot.take() {
                if !tx.is_closed() { return tx.send(approved).is_ok(); }
                return false;
            }
        }
        false
    }

    pub fn resume_from_pause(&self) {
        self.killswitch.clear_pause();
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
    if runtime
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        anyhow::bail!("An OpenSkydive task is already running. Press Esc twice or Stop first.");
    }

    // Arm before handing off so a prompt Stop cannot be lost during startup.
    runtime.superseded.store(false, Ordering::SeqCst);
    runtime.killswitch.arm_with_target(req.mode == AgentMode::Drive, req.mode.needs_window());
    let run_id = Uuid::new_v4().to_string();
    if let Ok(mut id) = runtime.active_run_id.lock() {
        *id = Some(run_id.clone());
    }

    let run_id_clone = run_id.clone();
    tauri::async_runtime::spawn(async move {
        run_loop(app, runtime, storage, run_id_clone, req, team).await;
    });

    Ok(run_id)
}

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

async fn run_loop(
    app: AppHandle,
    runtime: Arc<AgentRuntime>,
    storage: Arc<Storage>,
    run_id: String,
    req: AgentRunRequest,
    team: bool,
) {
    let started = std::time::Instant::now();
    let max_turns = req.max_turns.unwrap_or(8).clamp(1, 24);
    let safety_cfg = req.safety.clone().unwrap_or_default();
    let launch = if req.mode == AgentMode::Drive && !team && !req.provider.model_spec.starts_with("demo:") {
        launch_goal(&req.task)
    } else { None };
    let dry_run = req.mode.read_only();
    let guide = req.mode == AgentMode::Guide;
    let background = guide && req.background.is_some();
    let goal = if background {
        format!("Explain one next step in this window. Reply only with done and the instruction as its summary. The user performs all actions. Request: {}", req.task)
    } else if guide {
        format!("Guide the user through this request: {}. Give ONE next step. First say a short instruction with the visible control name, then move to that control or use done for a text-only answer. The user performs every action. Never claim an action was performed.", req.task)
    } else {
        req.task.clone()
    };

    exclude_own_overlays(&app);

    let mut gate = FrameGate::new();
    let mut confirmed: Vec<String> = Vec::new();
    let mut feedback: Vec<String> = Vec::new();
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

    'turns: for turn in 1..=max_turns {
        last_turn = turn;
        if runtime.cancelled() {
            final_status = "killed".into();
            final_summary = "Stopped by killswitch (double-Esc or Stop)".into();
            break;
        }

        // Wait if paused by physical mouse/keyboard touch.
        while runtime.killswitch.is_user_interrupted() && !runtime.cancelled() {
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
                    message: "Paused because you moved the mouse or typed. Click Resume or press Esc twice to stop.".into(),
                    app_exe: last_app_exe.clone(),
                    is_elevated: false,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                    confirm: None,
                },
            );
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        if runtime.cancelled() {
            final_status = "killed".into();
            final_summary = "Stopped while paused".into();
            break;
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
        let mut captured = capture_frame(&mut gate, target_hwnd, 1280, 78);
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
            captured = capture_frame(&mut gate, target_hwnd, 1280, 78);
        }
        let frame = match captured {
            Ok(f) => f,
            Err(e) => {
                final_status = "error".into();
                final_summary = format!("Screen capture failed: {e}");
                break;
            }
        };

        sync_stage_window(&app, frame.capture_rect, !background);
        let inspection = inspect_window(target_hwnd, &frame);
        if let Some(target) = &req.background {
            if frame.target_hwnd != Some(target.hwnd) || frame.window_title != target.title
                || !frame.app_exe.eq_ignore_ascii_case(&target.app_exe)
                || crate::live::process(target.hwnd).ok() != Some(target.pid) {
                final_summary = "Window changed. Refresh the list and select it again.".into();
                break;
            }
        }
        // An action approval comes too late to protect an outbound screenshot.
        if !req.provider.model_spec.starts_with("demo:") {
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
                highlight_label: Some(format!("Planning turn {turn}/{max_turns}...")),
                status_text: format!("{} - {}", req.provider.model_spec, req.task),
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
            feedback.push(if unchanged_after_input {
                "No visible change after input. Inspect the target. Never replay uncertain input.".into()
            } else {
                "Check the latest screen or accessible controls against the goal. State visible evidence before finishing. Never repeat an action from the prior screen.".into()
            });
            verify_next=false;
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

        loop {
            let chunk = match tokio::time::timeout(std::time::Duration::from_millis(150), rx.recv()).await {
                Ok(value) => value,
                Err(_) if !runtime.cancelled() => continue,
                Err(_) => {
                    stream_handle.abort();
                    final_status = "killed".into();
                    final_summary = "Stopped while waiting for the model.".into();
                    break 'turns;
                }
            };
            if first_response.is_none() && chunk.as_ref().is_some_and(|c| !c.trim().is_empty()) {
                first_response = Some(inference_start.elapsed().as_millis() as u64);
            }
            let parsed_lines = match chunk {
                Some(ref c) => parser.push_chunk(c),
                None if guide => parser.finish(),
                None => Vec::new(),
            };

            for item in parsed_lines {
                if runtime.cancelled() {
                    final_status = "killed".into();
                    final_summary = "Stopped by killswitch".into();
                    turn_done = true;
                    break;
                }

                match item {
                    ParsedLine::Prose(_) => continue,
                    ParsedLine::Rejected { raw, reason } => {
                        feedback.push(format!("Rejected '{raw}': {reason}"));
                        continue;
                    }
                    ParsedLine::Command { cmd, raw } => {
                        step_index += 1;
                        commands_this_turn += 1;

                        // Guide consumes the first suggestion here, before approval or dispatch.
                        if guide {
                            if let AgentCommand::Say { text } = &cmd {
                                notes.push(text.clone());
                                continue;
                            }
                            if matches!(&cmd, AgentCommand::Note { .. } | AgentCommand::Wait { .. }) {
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
                        if matches!(req.provider.model_spec.trim().to_ascii_lowercase().split(':').next(),Some("opencode"|"claude-cli"|"acp"))
                            && (cmd.is_mutating() || matches!(&cmd,AgentCommand::Move{..})) && verdict.action == SafetyAction::Allow {
                            verdict.action = SafetyAction::Confirm;
                            verdict.reason = "Text-only plan. Verify the target and action.".into();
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
                            if let Ok(mut slot) = runtime.pending_confirm.lock() {
                                *slot = Some((run_id.clone(), step_index, c_tx));
                            }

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
                            // Approval takes focus. Require the original foreground window
                            // and a fresh, matching capture before using the old plan.
                            let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
                            let mut unchanged = false;
                            while !runtime.cancelled() && std::time::Instant::now() < until {
                                if inspection.hwnd != 0 && foreground_hwnd() == inspection.hwnd {
                                    runtime.killswitch.clear_pause();
                                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                                    if runtime.cancelled() || runtime.killswitch.is_user_interrupted()
                                        || foreground_hwnd() != inspection.hwnd { break; }
                                    unchanged = capture_frame(&mut FrameGate::new(), target_hwnd, 1280, 78)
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
                                    highlight_label: Some(cmd.short_label()),
                                    status_text: req.task.clone(),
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

                        if runtime.cancelled() || target_hwnd.is_some_and(|hwnd| foreground_hwnd() != hwnd)
                            || (!dry_run && (runtime.killswitch.is_user_interrupted() || foreground_hwnd() != inspection.hwnd)) {
                            stream_handle.abort();
                            final_status = "killed".into();
                            final_summary = "Run stopped or target lost focus before dispatch.".into();
                            break 'turns;
                        }
                        // The planner can repeat a line in one stream or on the next turn.
                        // Stop before dispatch. Never replay an ambiguous desktop action.
                        if !dry_run && cmd.is_mutating() {
                            if repeated_dispatch(last_dispatch.as_ref(), &cmd, &frame.jpeg_base64) {
                                stream_handle.abort();
                                final_status = "error".into();
                                final_summary = "Stopped before repeating the same action on an unchanged screen. Check the target and preview again.".into();
                                break 'turns;
                            }
                            last_dispatch = Some((cmd.clone(), frame.jpeg_base64.clone()));
                        }
                        let exec = execute_command(&cmd, &frame, req.mode, true, &|| !runtime.cancelled() && !runtime.killswitch.is_user_interrupted() && foreground_hwnd()==inspection.hwnd);
                        match exec {
                            Ok(outcome) => {
                                if first_action && cmd.is_mutating() && !dry_run && !outcome.dry_run {
                                    first_action = false;
                                    let _ = app.emit_to("main", "agent://first-action", serde_json::json!({
                                        "runId": &run_id, "capture": frame.capture_ms,
                                        "response": first_response, "input": outcome.dispatch_ms,
                                        "elapsed": started.elapsed().as_millis() as u64
                                    }));
                                }
                                confirmed.push(raw.clone());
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
                            Err(e) => {
                                final_status = "error".into();
                                final_summary = format!("Step {step_index} failed. Check the app before retrying. {e}");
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

                        // Discard remaining streamed commands, including a premature Done.
                        if !team && !dry_run && cmd.is_mutating() {
                            stream_handle.abort();
                            verify_next=true;
                            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                            continue 'turns;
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

        // Small settle time for Windows UI animations before next screenshot.
        tokio::time::sleep(std::time::Duration::from_millis(320)).await;
    }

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
        final_status="error".into();
        final_summary="Input dispatched at the turn limit. Check the window before retrying.".into();
    }
    if final_summary.is_empty() {
        final_summary = format!("Turn limit reached after {step_index} step(s) without completion.");
    }

    runtime.killswitch.disarm();
    if let Ok(mut id) = runtime.active_run_id.lock() {
        *id = None;
    }

    runtime.running.store(false, Ordering::SeqCst);
    let elapsed_ms = started.elapsed().as_millis() as u64;

    // Persist run history in SQLite.
    let _ = storage.insert_agent_run(&AgentRunRecord {
        id: run_id.clone(),
        created_at: Utc::now().to_rfc3339(),
        task: req.task.clone(),
        mode: req.mode,
        model_spec: req.provider.model_spec.clone(),
        status: final_status.clone(),
        summary: final_summary.clone(),
        steps_count: step_index,
        duration_ms: elapsed_ms,
        app_exe: last_app_exe.clone(),
    });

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
    tokio::time::sleep(std::time::Duration::from_millis(if guide { 6500 } else { 1200 })).await;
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

fn can_retry(transient: bool, commands: u32, retries: u32, turn: u32, limit: u32) -> bool {
    transient && commands == 0 && retries < 2 && turn < limit
}

#[cfg(test)]
mod recovery_tests {
    use super::{can_retry, repeated_dispatch, AgentCommand};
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
