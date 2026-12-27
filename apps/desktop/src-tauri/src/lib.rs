mod claude_cli;
mod opencode;
mod agent_bridge;
mod live;
mod connections;
mod early;
pub mod agent;
pub mod audio;
pub mod cleanup;
pub mod formatting;
pub mod injector;
pub mod meeting;
pub mod sounds;
mod local_reply;
mod sherpa_ffi;
mod sherpa_native;
#[cfg_attr(not(windows), allow(dead_code))]
mod sherpa_tts;
mod talk_voices;
mod whisper_server;
pub mod storage;
pub mod transcribe;

use agent::apps::{discover_installed_apps, prewarm_speculative, InstalledApplication};
use agent::capture::{capture_frame, list_visible_windows, CapturedFrame, FrameGate, WindowTargetInfo};
use agent::hooks::start_global_hooks;
use agent::loop_runner::{exclude_own_overlays, spawn_agent_run, AgentRunRequest, AgentRuntime};
use agent::providers::{capabilities_for, test_provider_connection, ProviderCapabilities, ProviderConfig};
use agent::router::predict_speculative;
use agent::safety::SafetyConfig;
use agent::uia::{inspect_window, WindowInspection};
use audio::{AudioCaptureHandle, AudioDeviceInfo};
use chrono::Utc;
use cleanup::{count_words, run_cleanup, CleanupMode, CleanupResult, VocabularyEntry};
use directories::ProjectDirs;
use injector::{
    backspaces_for, copy_to_clipboard, delete_backwards, inject_text_with, resolve_foreground_context, suppress_alt_menu_activation,
    AppStyleRule, AppToneStyle, ForegroundContext, InjectOptions, InjectionOutcome,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use meeting::{summarize_meeting_local, MeetingCaptureHandle, MeetingStatusEvent};
use storage::{
    AgentRunRecord, AppSettings, InsightsSummary, MeetingNoteRecord, MeetingSegment,
    OverlayMonitor, OverlayStyle, ShortcutTriggerMode, Storage, TranscriptRecord,
};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WindowEvent, Wry,
};
use sounds::Cue;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use transcribe::{
    delete_model_files, download_model_file, find_runtime, list_model_catalog, runtime_kind_for,
    is_slow, self_test_engine, ByokHttpEngine, ModelDescriptor, ParakeetEngine, QuickEngine, TranscriptionEngine,
    TranscriptionOutput, WhisperEngine, QUICK_ID,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictationStatusPayload {
    pub phase: String, // "idle" | "listening" | "transcribing" | "pasted" | "copied" | "error"
    pub partial_text: String,
    pub message: Option<String>,
    pub app_exe: Option<String>,
    pub style: Option<AppToneStyle>,
}

struct Opening {
    cancelled: Arc<AtomicBool>,
    task: tauri::async_runtime::JoinHandle<()>,
}

/// Opens the app or site a spoken sentence starts with. Only in Do it for me, where the
/// finished sentence would open it without asking as well.
fn open_early(app: &AppHandle, plan: agent::router::RoutedPlan, sensitive: Vec<String>) {
    let cancelled = Arc::new(AtomicBool::new(false));
    let stop = cancelled.clone();
    let task = tauri::async_runtime::spawn(async move {
        if let Err(e) = agent::loop_runner::open_plan(&plan, &sensitive, &move || stop.load(Ordering::SeqCst)).await {
            // The full sentence runs next and reports anything that is really wrong.
            log::info!("Could not open early: {e:#}");
        }
    });
    if let Ok(mut guard) = app.state::<AppState>().opening.lock() {
        *guard = Some(Opening { cancelled, task });
    }
}

pub struct AppState {
    pub storage: Arc<Storage>,
    pub models_dir: PathBuf,
    /// `<install dir>/runtimes`, holding the bundled sherpa-onnx and whisper.cpp runners.
    pub runtimes_dir: std::sync::OnceLock<PathBuf>,
    pub recorder: Mutex<Option<AudioCaptureHandle>>,
    /// Decodes the running recording at each pause.
    early: Mutex<Option<Arc<early::Early>>>,
    /// The app or site that is opening while the user still talks.
    opening: Mutex<Option<Opening>>,
    pub meeting_recorder: Mutex<Option<MeetingCaptureHandle>>,
    pub mic_test: Mutex<Option<AudioCaptureHandle>>,
    pub active_context: Mutex<Option<(ForegroundContext, bool)>>,
    pub shortcuts_paused: AtomicBool,
    standby_meter: AtomicBool,
    pub is_listening: AtomicBool,
    finishing_voice: AtomicBool,
    /// When the recording ended, and the signal that throws away what is being worked out.
    finishing_since: Mutex<Option<std::time::Instant>>,
    stop_voice: tokio::sync::Notify,
    /// How long the last few phrases took, for Diagnostics. Never what was said.
    voice_timings: Mutex<std::collections::VecDeque<String>>,
    /// The recording is a change to the task that is running.
    changing_task: AtomicBool,
    /// Last text we pasted, for the "paste last dictation" shortcut.
    pub last_text: Mutex<Option<String>>,
    /// What we last typed or pasted, where, and when: lets "scratch that" remove it.
    pub last_injected: Mutex<Option<(String, String, std::time::Instant)>>,
    /// Last few errors and fallbacks shown in the overlay, for "Copy diagnostics".
    pub recent_issues: Mutex<std::collections::VecDeque<String>>,
    /// Increments per recording so a stale auto-stop timer can't end a newer one.
    pub capture_seq: AtomicU64,
    /// Cancels an active speech model download safely.
    pub model_download_cancel: Arc<AtomicBool>,
    /// OpenSkydive Windows screen/voice agent runtime & killswitch controller.
    pub agent_runtime: Arc<AgentRuntime>,
}

impl AppState {
    fn new() -> Self {
        let proj_dirs = ProjectDirs::from("com", "openskydive", "OpenSkydive")
            .expect("Unable to determine Windows AppData directory");
        let data_dir = proj_dirs.data_local_dir().to_path_buf();
        let db_path = data_dir.join("openskydive.db");
        let models_dir = data_dir.join("models");
        let _ = std::fs::create_dir_all(&models_dir);

        let storage = Storage::open(&db_path).expect("Failed to open local SQLite storage");

        Self {
            storage: Arc::new(storage),
            models_dir,
            runtimes_dir: std::sync::OnceLock::new(),
            recorder: Mutex::new(None),
            early: Mutex::new(None),
            opening: Mutex::new(None),
            meeting_recorder: Mutex::new(None),
            mic_test: Mutex::new(None),
            active_context: Mutex::new(None),
            shortcuts_paused: AtomicBool::new(false),
            standby_meter: AtomicBool::new(false),
            is_listening: AtomicBool::new(false),
            finishing_voice: AtomicBool::new(false),
            finishing_since: Mutex::new(None),
            stop_voice: tokio::sync::Notify::new(),
            voice_timings: Mutex::default(),
            changing_task: AtomicBool::new(false),
            last_text: Mutex::new(None),
            last_injected: Mutex::new(None),
            recent_issues: Mutex::new(std::collections::VecDeque::new()),
            capture_seq: AtomicU64::new(0),
            model_download_cancel: Arc::new(AtomicBool::new(false)),
            agent_runtime: Arc::new(AgentRuntime::new()),
        }
    }
}

/// Holds the tray "Pause Shortcuts" item so its label can follow the paused state.
pub struct TrayHandles {
    pub pause_item: Mutex<Option<MenuItem<Wry>>>,
}

/// Logical window size for each overlay style. The window is a little larger than the visible
/// pill so the shadow and expand animation are never clipped.
fn overlay_window_size(style: OverlayStyle) -> (f64, f64) {
    match style {
        OverlayStyle::Capsule => (260.0, 56.0),
        OverlayStyle::Notch => (400.0, 84.0),
    }
}

/// Sizes and positions the overlay on the monitor that currently contains the mouse cursor
/// (falling back to the overlay's current / primary monitor):
/// - Capsule: bottom-center of the monitor's work area (above the taskbar)
/// - Notch: flush against the top edge, horizontally centered
fn position_overlay(app: &AppHandle, settings: &AppSettings) {
    let style = settings.overlay_style;
    let Some(overlay) = app.get_webview_window("capsule") else {
        return;
    };

    let under_cursor = || {
        app.cursor_position()
            .ok()
            .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
    };
    let monitor = match settings.overlay_monitor {
        OverlayMonitor::Cursor => under_cursor(),
        OverlayMonitor::Primary => app.primary_monitor().ok().flatten(),
    }
    .or_else(|| overlay.current_monitor().ok().flatten())
    .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };

    let (w, h) = overlay_window_size(style);
    let _ = overlay.set_size(LogicalSize::new(w, h));

    let scale = monitor.scale_factor();
    let phys_w = (w * scale).round() as i32;
    let phys_h = (h * scale).round() as i32;
    let area = monitor.work_area();
    let mon_pos = monitor.position();
    let mon_size = monitor.size();

    // User offset moves the overlay away from its edge (capsule up, notch down).
    let offset = (settings.overlay_offset as f64 * scale).round() as i32;
    let (x, y) = match style {
        OverlayStyle::Capsule => {
            let margin_bottom = (28.0 * scale) as i32 + offset;
            (
                area.position.x + (area.size.width as i32 - phys_w) / 2,
                area.position.y + area.size.height as i32 - phys_h - margin_bottom,
            )
        }
        OverlayStyle::Notch => (
            mon_pos.x + (mon_size.width as i32 - phys_w) / 2,
            mon_pos.y + offset.max(0),
        ),
    };
    let _ = overlay.set_position(PhysicalPosition::new(x, y));
}

fn show_capsule_no_focus(app: &AppHandle, settings: &AppSettings) {
    position_overlay(app, settings);
    if let Some(capsule) = app.get_webview_window("capsule") {
        let _ = capsule.set_focusable(false);
        let _ = capsule.set_always_on_top(true);
        let _ = capsule.show();
    }
}

/// Registers / removes OpenSkydive from Windows startup (HKCU Run key via the autostart plugin).
fn apply_launch_at_login(app: &AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let launcher = app.autolaunch();
    let res = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    if let Err(err) = res {
        log::warn!("Failed to update launch-at-login: {err}");
    }
}

fn set_shortcuts_paused_internal(app: &AppHandle, paused: bool) {
    let state = app.state::<AppState>();
    state.shortcuts_paused.store(paused, Ordering::SeqCst);
    if let Some(handles) = app.try_state::<TrayHandles>() {
        if let Ok(guard) = handles.pause_item.lock() {
            if let Some(item) = guard.as_ref() {
                let _ = item.set_text(if paused {
                    "Resume Shortcuts"
                } else {
                    "Pause Shortcuts"
                });
            }
        }
    }
    let _ = app.emit("dictation://shortcuts-paused", paused);
}

fn hide_capsule_delayed(app: AppHandle, delay_ms: u64) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
        // A new dictation may have started while we were waiting; keep the overlay visible.
        if app.state::<AppState>().is_listening.load(Ordering::SeqCst)
            || app.state::<AppState>().standby_meter.load(Ordering::SeqCst)
            || app.state::<AppState>().finishing_voice.load(Ordering::SeqCst)
            || app.state::<live::Live>().0.lock().unwrap().is_some()
            || app.state::<AppState>().agent_runtime.running.load(Ordering::SeqCst) {
            return;
        }
        if let Some(capsule) = app.get_webview_window("capsule") {
            let _ = capsule.hide();
        }
    });
}

fn locate_runtime(state: &AppState, model_id: &str) -> Option<PathBuf> {
    find_runtime(
        runtime_kind_for(model_id),
        state.runtimes_dir.get().map(|p| p.as_path()),
        &state.models_dir,
    )
}

/// Picks the transcription engine for the current settings (BYOK, Parakeet or Whisper).
/// If the selected local model isn't installed yet, transparently falls back to another
/// installed local model with a ready runtime (never silently uploading audio to the cloud).
fn build_engine(state: &AppState, settings: &AppSettings) -> Box<dyn TranscriptionEngine> {
    if settings.byok.enabled {
        return Box::new(ByokHttpEngine::new(settings.byok.clone()));
    }
    let build_local = |id: &str| -> Box<dyn TranscriptionEngine> {
        let runner = locate_runtime(state, id);
        match id {
            "parakeet-tdt-v3" => Box::new(ParakeetEngine::new(
                state.models_dir.join("parakeet-tdt-v3"),
                runner,
            )),
            QUICK_ID if quick_engine(state).is_some() => Box::new(quick_engine(state).unwrap()),
            "whisper-small-en" => Box::new(WhisperEngine::new(
                id,
                state.models_dir.join("whisper-small-en.bin"),
                runner,
            )),
            _ => Box::new(
                WhisperEngine::new(
                    "whisper-large-v3-turbo",
                    state.models_dir.join("whisper-large-v3-turbo.bin"),
                    runner,
                )
                .with_translate(settings.translate_to_english),
            ),
        }
    };

    let catalog = catalog_with_runtimes(state);
    if matches!(settings.language.as_str(), "hi" | "auto") &&
        catalog.iter().any(|m| m.id=="whisper-large-v3-turbo" && m.installed && m.runtime_ready) {
        return build_local("whisper-large-v3-turbo");
    }
    let selected_ready = catalog
        .iter()
        .any(|m| m.id == settings.active_model_id && m.installed && m.runtime_ready);
    if selected_ready {
        return build_local(&settings.active_model_id);
    }
    if let Some(fallback) = catalog.iter().find(|m| m.installed && m.runtime_ready && (m.id != QUICK_ID || settings.language.starts_with("en"))) {
        log::info!(
            "Selected speech model '{}' not ready; using installed local fallback '{}'",
            settings.active_model_id,
            fallback.id
        );
        return build_local(&fallback.id);
    }
    build_local(&settings.active_model_id)
}

fn quick_engine(state: &AppState) -> Option<QuickEngine> {
    QuickEngine::find(locate_runtime(state, QUICK_ID), state.runtimes_dir.get().map(|p| p.as_path()), &state.models_dir)
}

/// The engine for a phrase, and the one to turn to when it does not answer in time.
/// English goes to the small bundled model while the chosen one is slow or still loading.
fn voice_engines(
    state: &AppState, settings: &AppSettings, language: &str,
) -> (Box<dyn TranscriptionEngine>, Option<Box<dyn TranscriptionEngine>>) {
    let chosen = build_engine(state, settings);
    if settings.byok.enabled || settings.translate_to_english || !language.starts_with("en") || chosen.id() == QUICK_ID {
        return (chosen, None);
    }
    match quick_engine(state) {
        None => (chosen, None),
        Some(quick) if is_slow(chosen.id()) || !chosen.is_loaded() => (Box::new(quick), Some(chosen)),
        Some(quick) => (chosen, Some(Box::new(quick))),
    }
}

/// Loads what the next phrase needs. A chosen model that is slow here stays out of memory.
fn warm_voice(state: &AppState, settings: &AppSettings, language: &str) {
    let (first, second) = voice_engines(state, settings, language);
    first.prewarm();
    if let Some(second) = second.filter(|e| e.id() != QUICK_ID && !is_slow(e.id())) {
        second.prewarm();
    }
}

/// At start: loads the small model first, so voice works at once. Then loads the chosen
/// model, times it on this PC, and keeps whichever will answer in memory.
fn warm_voice_at_start(app: AppHandle, settings: AppSettings) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let (first, second) = voice_engines(&state, &settings, &settings.language);
        let Some(second) = second else { return first.prewarm() };
        let (quick, chosen) = if first.id() == QUICK_ID { (first, second) } else { (second, first) };
        // Quiet noise, two seconds long.
        let noise: Vec<f32> = (0..32_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 16) as f32 / 65_536.0 * 0.004 - 0.002).collect();
        if quick.transcribe(&noise, "en").await.is_err() || is_slow(chosen.id()) {
            return;
        }
        // The first run loads it, the next two are timed.
        for _ in 0..3 {
            if chosen.transcribe(&noise, "en").await.is_err() || is_slow(chosen.id()) {
                break;
            }
        }
        if is_slow(chosen.id()) {
            log::info!("{} is slow on this PC, so English uses {QUICK_ID}", chosen.id());
            chosen.release();
        } else if chosen.is_loaded() {
            quick.release();
        }
    });
}

/// Turns the recording into text. When the first engine is late or fails, the other takes over.
async fn hear(
    first: &dyn TranscriptionEngine, backup: Option<&dyn TranscriptionEngine>,
    early: Option<&early::Early>, samples: &[f32], language: &str,
) -> anyhow::Result<TranscriptionOutput> {
    // Without another engine, a first load from a slow disk may need all of this.
    let limit = if backup.is_some() && first.id() != QUICK_ID { 4 } else { 30 };
    let answer = async {
        match early {
            Some(e) => e.finish(first, samples, language).await,
            None => first.transcribe(samples, language).await,
        }
    };
    let problem = match tokio::time::timeout(std::time::Duration::from_secs(limit), answer).await {
        Ok(Ok(out)) => return Ok(out),
        Ok(Err(e)) => e,
        Err(_) => {
            transcribe::note_speed(first.id(), 60_000, 0);
            anyhow::anyhow!("Speech took too long on this PC. Choose Parakeet or Quick English in Voice & Hotkey.")
        }
    };
    let Some(backup) = backup else { return Err(problem) };
    // It may still be busy with the phrase and would slow the other one down.
    first.release();
    log::warn!("{} did not answer ({problem:#}), so {} takes over", first.id(), backup.id());
    match tokio::time::timeout(std::time::Duration::from_secs(20), backup.transcribe(samples, language)).await {
        Ok(Ok(out)) => Ok(out),
        _ => Err(problem),
    }
}

fn catalog_with_runtimes(state: &AppState) -> Vec<ModelDescriptor> {
    let mut catalog = list_model_catalog(&state.models_dir);
    for m in &mut catalog {
        m.runtime_ready = locate_runtime(state, &m.id).is_some();
        if m.id == QUICK_ID {
            m.installed = quick_engine(state).is_some();
        }
    }
    catalog
}

fn emit_status(app: &AppHandle, payload: DictationStatusPayload) {
    if matches!(payload.phase.as_str(), "error" | "copied") {
        if let (Some(msg), Some(state)) = (payload.message.as_ref(), app.try_state::<AppState>()) {
            if let Ok(mut q) = state.recent_issues.lock() {
                let app_exe = payload.app_exe.clone().unwrap_or_default();
                q.push_back(format!("{} [{}] {} {}", Utc::now().format("%Y-%m-%d %H:%M:%S"), payload.phase, app_exe, msg));
                while q.len() > 20 {
                    q.pop_front();
                }
            }
        }
    }
    let _ = app.emit("dictation://status", payload);
}

// Runner-only handshake after React mounted the dashboard and loaded native state.
#[tauri::command]
fn dashboard_ready() {
    let Ok(value) = std::env::var("OPENSKYDIVE_SMOKE") else { return };
    let Ok(nonce) = uuid::Uuid::parse_str(&value) else { return };
    let path = std::env::temp_dir().join(format!("openskydive-{nonce}.ready"));
    if let Ok(mut file) = std::fs::OpenOptions::new().create_new(true).write(true).open(path) {
        use std::io::Write;
        let _ = write!(file, "{}", std::process::id());
    }
}

/// Plain-text report for bug reports. Secrets and personal content are left out.
#[tauri::command]
fn diagnostics_report(state: State<'_, AppState>) -> String {
    let settings = state.storage.get_settings().unwrap_or_default();
    let mut out = format!("OpenSkydive {}\nOS: {} {}\nMode: {:?}\nProvider: {}\n", env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,std::env::consts::ARCH,settings.agent.mode,
        match settings.agent.model_spec.split_once(':').map(|p|p.0) {
            Some(v @ ("openai"|"gemini"|"codex"|"acp"|"chatgpt"|"opencode"|"claude-cli"|"anthropic"|"ollama"|"openrouter"|"lmstudio"|"demo")) => v,
            _ => "custom"
        });
    out.push_str("\nModels:\n");
    for m in catalog_with_runtimes(&state) {
        out.push_str(&format!(
            "  {:<24} installed={:<5} runtime={}\n",
            m.id, m.installed, m.runtime_ready
        ));
    }
    // Never serialize settings, account credentials, raw provider errors or task text.
    out.push_str(&format!("Speech API enabled: {}\n", settings.byok.enabled));
    let (first, backup) = voice_engines(&state, &settings, &settings.language);
    out.push_str(&format!("\nSpeech: chosen={} using={} loaded={} backup={} cores={}\n", settings.active_model_id,
        first.id(), first.is_loaded(), backup.map_or("none".into(), |b| b.id().to_string()), num_cpus::get_physical()));
    if let Ok(timings) = state.voice_timings.lock() {
        for line in timings.iter() {
            out.push_str(&format!("  {line}\n"));
        }
    }
    out
}

fn status(phase: &str) -> DictationStatusPayload {
    DictationStatusPayload {
        phase: phase.into(),
        partial_text: String::new(),
        message: None,
        app_exe: None,
        style: None,
    }
}

fn error_status(message: impl Into<String>) -> DictationStatusPayload {
    DictationStatusPayload {
        message: Some(message.into()),
        ..status("error")
    }
}

fn pretty_app_name(exe: &str) -> String {
    let base = exe.trim_end_matches(".exe").trim_end_matches(".EXE");
    let mut chars = base.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => exe.to_string(),
    }
}

const CANCEL_KEY: &str = "Escape";

/// While recording, Esc cancels. Registered only for the duration of a recording so Esc
/// works normally in every other app the rest of the time.
fn arm_cancel_key(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let _ = handle
            .global_shortcut()
            .on_shortcut(CANCEL_KEY, |app_handle, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    cancel_capture(app_handle.clone());
                }
            });
    });
}

fn disarm_cancel_key(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let _ = handle.global_shortcut().unregister(CANCEL_KEY);
    });
}

// The dashboard's Speak button promises a draft even when shortcuts run tasks.
// Apply the same decision before speculative launches and final dispatch.
fn review_voice(draft: bool, voice_to_agent: bool, mode: agent::executor::AgentMode) -> bool {
    draft || (voice_to_agent && mode.needs_window())
}

fn begin_capture(app: &AppHandle, state: &AppState, draft: bool) -> Result<(), String> {
    // During a task, the shortcut listens for a change to it: "actually, make it red".
    let running = state.agent_runtime.running.load(Ordering::SeqCst);
    let changing = running && !draft && state.agent_runtime.takes_changes();
    if state.finishing_voice.load(Ordering::SeqCst) || (running && !changing) {
        return Err("Finish or stop the current task before recording.".into());
    }
    if app.state::<live::Live>().0.lock().map_err(|_|"Live session busy")?.is_some() {
        return Err("End Live before starting another recording.".into());
    }
    if state.is_listening.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let settings = state
        .storage
        .get_settings()
        .unwrap_or_else(|_| AppSettings::default());
    if changing && !settings.agent.voice_to_agent {
        state.is_listening.store(false, Ordering::SeqCst);
        return Err("Finish or stop the current task before recording.".into());
    }
    let rules = state.storage.list_app_styles().unwrap_or_default();
    let fg_ctx = resolve_foreground_context(&rules);

    // Must run while the hotkey's Alt is still held down (see injector docs).
    suppress_alt_menu_activation();

    // Per-app switch: dictation turned off for this app.
    if settings.behavior_for(&fg_ctx.exe_name).disabled {
        state.is_listening.store(false, Ordering::SeqCst);
        show_capsule_no_focus(app, &settings);
        emit_status(
            app,
            error_status(format!(
                "Dictation is off in {}",
                pretty_app_name(&fg_ctx.exe_name)
            )),
        );
        hide_capsule_delayed(app.clone(), 1400);
        return Ok(());
    }

    if let Ok(mut guard) = state.active_context.lock() {
        *guard = Some((fg_ctx.clone(), draft));
    }
    let seq = state.capture_seq.fetch_add(1, Ordering::SeqCst) + 1;

    state.changing_task.store(changing, Ordering::SeqCst);
    if changing {
        state.agent_runtime.killswitch.hold_for_voice();
    }

    show_capsule_no_focus(app, &settings);
    // Load the speech model while the user talks, so the phrase decodes right away.
    let language = settings.language_for(&fg_ctx.exe_name);
    warm_voice(state, &settings, &language);

    // Auto-stop: adaptive ambient noise floor so quiet mics aren't missed and fan noise doesn't stall auto-stop.
    // For HoldToTalk via global shortcut, also watch for a missed key-up event (e.g. swallowed by an elevated window).
    let app_for_rms = app.clone();
    let tap_agent = !draft && settings.agent.voice_to_agent && settings.trigger_mode==ShortcutTriggerMode::PressToToggle;
    // When you stop talking, finish on your own: the in-app mic and a tapped hotkey
    // both end after 2.5 s of silence, long enough for a pause mid-sentence, or after
    // sooner when the words so far are a whole command (see early.rs).
    let silence_ms = match settings.silence_auto_stop_ms {
        0 if draft || tap_agent => 2500,
        ms => ms as u64,
    };
    let max_ms = settings.max_recording_secs as u64 * 1000;
    let watch_release_vk = (!draft && settings.trigger_mode == ShortcutTriggerMode::HoldToTalk)
        .then(|| shortcut_primary_vk(&settings.shortcut))
        .flatten();
    // Without a wait chosen by the user, a command that sounds finished ends sooner.
    let end_sooner = settings.silence_auto_stop_ms == 0;
    let voice = Arc::new(early::Voice::default());
    let heard = voice.clone();
    let voiced_frames = AtomicU64::new(0);
    let noise_floor_bits = Arc::new(AtomicU64::new((0.012f32).to_bits() as u64));
    let fired = Arc::new(AtomicBool::new(false));
    let device = if settings.input_device == "default" {
        None
    } else {
        Some(settings.input_device.clone())
    };

    match AudioCaptureHandle::start(device, move |rms_payload| {
        let elapsed = rms_payload.elapsed_ms;
        voice.now_ms.store(elapsed, Ordering::Relaxed);
        let floor = f32::from_bits(noise_floor_bits.load(Ordering::Relaxed) as u32);
        // Low enough for soft speech on laptop mics; the adaptive floor still ignores fans.
        let speech_threshold = (floor * 2.2).clamp(0.010, 0.12);
        if rms_payload.rms >= speech_threshold {
            if voiced_frames.fetch_add(1,Ordering::Relaxed)>=2 {
                voice.heard.store(true, Ordering::Relaxed);
            }
            voice.last_voice_ms.store(elapsed, Ordering::Relaxed);
        } else {
            voiced_frames.store(0, Ordering::Relaxed);
            // Smoothly adapt ambient floor on quiet frames (handles fans & mic gain differences).
            let updated = floor * 0.92 + rms_payload.rms * 0.08;
            noise_floor_bits.store(updated.to_bits() as u64, Ordering::Relaxed);
        }
        let released_missed = watch_release_vk
            .is_some_and(|vk| elapsed >= 600 && !is_vk_physically_down(vk));
        let too_long = (max_ms > 0 && elapsed >= max_ms) || ((tap_agent || draft) && elapsed>=60000);
        let wait_ms = match (end_sooner, voice.finished_after()) {
            // Drafts can be edited before running. Keep the longer pause for
            // dictation, incomplete sentences and explicit user preferences.
            (true, Some(ms)) if draft => ms.min(700),
            (true, Some(ms)) => ms.min(silence_ms),
            _ => silence_ms,
        };
        let quiet = silence_ms > 0
            && voice.heard.load(Ordering::Relaxed)
            && elapsed.saturating_sub(voice.last_voice_ms.load(Ordering::Relaxed)) >= wait_ms;
        let _ = app_for_rms.emit("dictation://rms", rms_payload);
        if (too_long || quiet || released_missed) && !fired.swap(true, Ordering::SeqCst) {
            let still_current =
                app_for_rms.state::<AppState>().capture_seq.load(Ordering::SeqCst) == seq;
            if still_current && too_long && tap_agent {
                // A forgotten toggle must not dispatch an unfinished command.
                cancel_capture(app_for_rms.clone());
            } else if still_current {
                finish_capture_and_transcribe_with(app_for_rms.clone(), false);
            }
        }
    }) {
        Ok(handle) => {
            let hint = if changing { "Change" } else if draft { "Review" } else if settings.trigger_mode == ShortcutTriggerMode::PressToToggle {
                "Tap again"
            } else { "Release" };
            // Never with a cloud speech key: every pause would send the recording again.
            let opens = (!changing && settings.agent.voice_to_agent
                && !review_voice(draft, settings.agent.voice_to_agent, settings.agent.mode)
                && settings.agent.mode == agent::executor::AgentMode::Drive).then(|| {
                let (app, sensitive) = (app.clone(), settings.agent.sensitive_apps.clone());
                Box::new(move |text: &str| {
                    let found = agent::router::early_open(text, &sensitive);
                    let state = app.state::<AppState>();
                    if let agent::router::EarlyOpen::Open(plan) = &found {
                        if state.is_listening.load(Ordering::SeqCst) && state.capture_seq.load(Ordering::SeqCst) == seq {
                            open_early(&app, plan.clone(), sensitive.clone());
                        }
                    }
                    found
                }) as Box<dyn Fn(&str) -> agent::router::EarlyOpen + Send + Sync>
            });
            let (engine, _) = voice_engines(state, &settings, &language);
            // A slow engine would still be busy with these when the recording ends.
            let early = (!settings.byok.enabled && !is_slow(engine.id())).then(|| {
                let (app, exe, style) = (app.clone(), fg_ctx.exe_name.clone(), fg_ctx.style);
                early::Early::start(
                    engine, handle.tap(), heard, language, opens,
                    move |partial_text| {
                        let state = app.state::<AppState>();
                        if state.is_listening.load(Ordering::SeqCst) && state.capture_seq.load(Ordering::SeqCst) == seq {
                            emit_status(&app, DictationStatusPayload {
                                phase: "listening".into(),
                                partial_text,
                                message: Some(hint.into()),
                                app_exe: Some(exe.clone()),
                                style: Some(style),
                            });
                        }
                    },
                )
            });
            if let Ok(mut guard) = state.early.lock() {
                if let Some(old) = std::mem::replace(&mut *guard, early) {
                    old.close();
                }
            }
            if let Ok(mut rec_guard) = state.recorder.lock() {
                *rec_guard = Some(handle);
            }
            // Say "listening" only once the microphone is running, so first words are kept.
            emit_status(
                app,
                DictationStatusPayload {
                    phase: "listening".into(),
                    partial_text: String::new(),
                    message: Some(hint.into()),
                    app_exe: Some(fg_ctx.exe_name.clone()),
                    style: Some(fg_ctx.style),
                },
            );
            if settings.sound_cues {
                sounds::play(Cue::Start, settings.sound_volume);
            }

            if settings.cancel_with_escape {
                arm_cancel_key(app);
            }
            Ok(())
        }
        Err(err) => {
            state.is_listening.store(false, Ordering::SeqCst);
            drop(ChangingTask(state));
            let msg = format!("Microphone error: {err}");
            emit_status(app, error_status(msg.clone()));
            hide_capsule_delayed(app.clone(), 2200);
            Err(msg)
        }
    }
}

/// Forgets the recording and anything it started. Returns the microphone to close.
fn discard_recording(state: &AppState) -> Option<AudioCaptureHandle> {
    state.is_listening.store(false, Ordering::SeqCst);
    if let Some(early) = state.early.lock().ok().and_then(|mut g| g.take()) {
        early.close();
    }
    if let Some(opening) = state.opening.lock().ok().and_then(|mut g| g.take()) {
        opening.cancelled.store(true, Ordering::SeqCst);
    }
    if let Ok(mut g) = state.active_context.lock() {
        *g = None;
    }
    state.recorder.lock().ok().and_then(|mut g| g.take())
}

/// Throws the current recording away: Esc or Stop, while recording or while it is worked out.
fn cancel_capture(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if state.finishing_voice.swap(true, Ordering::SeqCst) {
            state.stop_voice.notify_waiters();
            return;
        }
        let _finishing = FinishingVoice(&state.finishing_voice);
        if !state.is_listening.load(Ordering::SeqCst) {
            return;
        }
        let _resume = ChangingTask(state.inner());
        disarm_cancel_key(&app);
        if let Some(h) = discard_recording(&state) {
            let _ = tokio::task::spawn_blocking(move || h.stop()).await;
        }
        let settings = state.storage.get_settings().unwrap_or_default();
        if settings.sound_cues {
            sounds::play(Cue::Cancel, settings.sound_volume);
        }
        emit_status(&app, status("idle"));
        hide_capsule_delayed(app.clone(), 150);
    });
}

/// "scratch that", "delete that" or "undo that", said on its own.
fn is_scratch_command(raw: &str) -> bool {
    let norm: String = raw
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    matches!(
        norm.split_whitespace().collect::<Vec<_>>().join(" ").as_str(),
        "scratch that" | "delete that" | "undo that" | "scratch that please" | "delete that please"
    )
}

/// While the user says a change, the task waits. However that ends, let it go on.
struct ChangingTask<'a>(&'a AppState);
impl Drop for ChangingTask<'_> {
    fn drop(&mut self) {
        if self.0.changing_task.swap(false, Ordering::SeqCst) && self.0.agent_runtime.running.load(Ordering::SeqCst) {
            self.0.agent_runtime.resume_from_pause();
        }
    }
}

/// "Stop", "cancel" and similar, said on their own during a task.
fn is_stop_command(raw: &str) -> bool {
    let words: String = raw.to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    matches!(
        words.split_whitespace().collect::<Vec<_>>().join(" ").as_str(),
        "stop" | "stop it" | "stop that" | "stop the task" | "stop task" | "cancel" | "cancel it" | "cancel that"
            | "cancel the task" | "cancel task" | "never mind" | "nevermind" | "forget it" | "scratch that"
    )
}

/// "Continue" said on its own: nothing to change.
fn is_continue_command(raw: &str) -> bool {
    let words: String = raw.to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    matches!(words.trim(), "continue" | "go on" | "carry on" | "resume" | "keep going" | "ok" | "okay")
}

struct FinishingVoice<'a>(&'a AtomicBool);
impl Drop for FinishingVoice<'_> {
    fn drop(&mut self) { self.0.store(false, Ordering::SeqCst); }
}

fn finish_capture_and_transcribe(app: AppHandle) {
    finish_capture_and_transcribe_with(app, true)
}

/// `tail`: keep recording a moment after a key release or Stop, so the last word is not cut.
fn finish_capture_and_transcribe_with(app: AppHandle, tail: bool) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if state.finishing_voice.swap(true, Ordering::SeqCst) { return; }
        let _finishing = FinishingVoice(&state.finishing_voice);
        if let Ok(mut since) = state.finishing_since.lock() {
            *since = Some(std::time::Instant::now());
        }
        // Esc stays armed until this ends, so there is always a way out.
        tokio::select! {
            biased;
            _ = state.stop_voice.notified() => {
                drop(ChangingTask(state.inner()));
                if let Some(h) = discard_recording(&state) {
                    let _ = tokio::task::spawn_blocking(move || h.stop()).await;
                }
                emit_status(&app, status("idle"));
                hide_capsule_delayed(app.clone(), 150);
            }
            _ = finish_voice(app.clone(), tail) => {}
        }
        disarm_cancel_key(&app);
    });
}

/// Every await in here can be the last: the caller drops this when the user presses Stop.
async fn finish_voice(app: AppHandle, tail: bool) {
    let state = app.state::<AppState>();
    if tail && state.is_listening.load(Ordering::SeqCst) {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    if !state.is_listening.swap(false, Ordering::SeqCst) {
        return;
    }
    let changing = state.changing_task.load(Ordering::SeqCst);
    let _resume = ChangingTask(state.inner());
    let ended = std::time::Instant::now();

    let settings = state
        .storage
        .get_settings()
        .unwrap_or_else(|_| AppSettings::default());

    // No new background decode from here on. One under way is still used below.
    let early = state.early.lock().ok().and_then(|mut g| g.take());
    if let Some(early) = &early {
        early.close();
    }
    let handle = state
        .recorder
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());

    let (fg_ctx, draft) = state
        .active_context
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
        .unwrap_or((ForegroundContext {
            exe_name: "unknown.exe".into(),
            style: AppToneStyle::Work,
        }, true));
    let behavior = settings.behavior_for(&fg_ctx.exe_name);

    if settings.sound_cues && handle.is_some() {
        sounds::play(Cue::Stop, settings.sound_volume);
    }
    emit_status(
        &app,
        DictationStatusPayload {
            phase: "transcribing".into(),
            partial_text: early.as_ref().map(|e| e.shown()).unwrap_or_default(),
            message: None,
            app_exe: Some(fg_ctx.exe_name.clone()),
            style: Some(fg_ctx.style),
        },
    );

    let captured = match handle {
        Some(h) => match tokio::task::spawn_blocking(move || h.stop()).await {
            Ok(Ok(c)) => c,
            Ok(Err(err)) => {
                emit_status(&app, error_status(format!("Audio stop error: {err}")));
                hide_capsule_delayed(app.clone(), 2000);
                return;
            }
            Err(err) => {
                emit_status(&app, error_status(format!("Audio stop error: {err}")));
                hide_capsule_delayed(app.clone(), 2000);
                return;
            }
        },
        None => {
            emit_status(&app,error_status("Recording did not start. Try the microphone again."));
            hide_capsule_delayed(app.clone(), 1500);
            return;
        }
    };

    // Ignore ultra-short accidental taps (< 180ms)
    if captured.duration_ms < 180 || captured.samples_16k.len() < 1600 {
        emit_status(&app, status("idle"));
        hide_capsule_delayed(app.clone(), 150);
        return;
    }

    // Dispatch to active local engine or BYOK fallback
    let language = settings.language_for(&fg_ctx.exe_name);
    let (engine, backup) = voice_engines(&state, &settings, &language);
    if !engine.is_loaded() {
        emit_status(
            &app,
            DictationStatusPayload {
                phase: "transcribing".into(),
                partial_text: early.as_ref().map(|e| e.shown()).unwrap_or_default(),
                message: Some("Loading speech model".into()),
                app_exe: Some(fg_ctx.exe_name.clone()),
                style: Some(fg_ctx.style),
            },
        );
    }

    let heard = hear(engine.as_ref(), backup.as_deref(), early.as_deref(), &captured.samples_16k, &language).await;
    // The whole wait since the recording ended, not only the last decode.
    let waited = ended.elapsed().as_millis() as u64;
    let line = format!(
        "{} ms of speech, text after {waited} ms, tried {}, answered by {}",
        captured.duration_ms, engine.id(), heard.as_ref().map_or("none", |o| o.engine_used.as_str())
    );
    log::info!("{line}");
    if let Ok(mut timings) = state.voice_timings.lock() {
        timings.push_back(line);
        if timings.len() > 10 {
            timings.pop_front();
        }
    }
    let raw_output = match heard {
        Ok(out) => out,
        Err(err) => {
            emit_status(&app, error_status(err.to_string()));
            hide_capsule_delayed(app.clone(), 3000);
            return;
        }
    };
    let _ = app.emit(
        "dictation://timing",
        serde_json::json!({"engine": raw_output.engine_used, "ms": waited}),
    );

    if raw_output.text.trim().is_empty() {
        emit_status(&app, error_status("No words detected. Check the microphone in Voice & Hotkey."));
        hide_capsule_delayed(app.clone(), 1800);
        return;
    }

    if changing {
        let said = raw_output.text.trim().to_string();
        if is_stop_command(&said) {
            state.agent_runtime.stop_active();
            emit_status(&app, status("idle"));
            hide_capsule_delayed(app.clone(), 1600);
            return;
        }
        // Back to the task's own pill. The run goes on when this function ends.
        if is_continue_command(&said) || state.agent_runtime.change_task(&said) {
            emit_status(&app, status("idle"));
            return;
        }
        // Never turn a late correction into an unrelated second task.
        emit_status(&app, error_status("The task ended before the change arrived."));
        hide_capsule_delayed(app.clone(), 1600);
        return;
    }

    if review_voice(draft, settings.agent.voice_to_agent, settings.agent.mode) {
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.show();
            let _ = main.set_focus();
        }
        if app.emit_to("main", "dictation://draft", raw_output.text.trim()).is_err() {
            emit_status(&app, error_status("Could not deliver voice draft."));
        } else {
            emit_status(&app, status("idle"));
        }
        hide_capsule_delayed(app.clone(), 200);
        return;
    }

    // "Scratch that": remove the previous dictation instead of typing anything.
    if is_scratch_command(&raw_output.text) {
        let target = state.last_injected.lock().ok().and_then(|mut g| g.take());
        let message = match target {
            Some((text, exe, at))
                if exe == fg_ctx.exe_name && at.elapsed() < std::time::Duration::from_secs(120) =>
            {
                let n = backspaces_for(&text);
                match tokio::task::spawn_blocking(move || delete_backwards(n)).await {
                    Ok(Ok(())) => "Removed your last dictation".to_string(),
                    _ => "Couldn't remove the last dictation".to_string(),
                }
            }
            Some(_) => "Nothing to scratch here: the last dictation went to another app or is too old".to_string(),
            None => "Nothing to scratch yet".to_string(),
        };
        emit_status(
            &app,
            DictationStatusPayload {
                phase: "pasted".into(),
                partial_text: String::new(),
                message: Some(message),
                app_exe: Some(fg_ctx.exe_name),
                style: Some(fg_ctx.style),
            },
        );
        hide_capsule_delayed(app.clone(), settings.overlay_hold_ms as u64);
        return;
    }

    let vocab = state.storage.list_vocabulary().unwrap_or_default();
    let cleanup_res = run_cleanup(
        &raw_output.text,
        settings.cleanup_mode,
        fg_ctx.style,
        &vocab,
        &settings.ollama_url,
        &settings.ollama_model,
    )
    .await;

    let mut final_text = formatting::apply_formatting(
        &cleanup_res.cleaned_text,
        settings.numbers_as_digits,
        settings.spoken_emoji,
    );

    // OpenSkydive Voice-to-Agent routing: when enabled, spoken commands launch the
    // Windows screen agent directly instead of pasting text into the foreground app.
    if settings.agent.voice_to_agent {
        let task_text = final_text.trim().to_string();
        let _ = app.emit_to("main", "dictation://draft", task_text.as_str());
        emit_status(
            &app,
            DictationStatusPayload {
                phase: "pasted".into(),
                partial_text: task_text.clone(),
                message: Some("Launching OpenSkydive task...".into()),
                app_exe: Some(fg_ctx.exe_name.clone()),
                style: Some(fg_ctx.style),
            },
        );
        let req = AgentRunRequest {
            voice_hwnd: None,
            resume_id: None,
            background: None,
            task: task_text,
            mode: settings.agent.mode,
            provider: ProviderConfig {
                model_spec: settings.agent.model_spec.clone(),
                api_key: settings.agent.api_key.clone(),
                base_url: settings.agent.base_url.clone(),
            },
            target_hwnd: None,
            max_turns: Some(settings.agent.max_turns),
            safety: Some(SafetyConfig {
                confirm_threshold: settings.agent.confirm_threshold,
                sensitive_apps: settings.agent.sensitive_apps.clone(),
            }),
        };
        // Let what is already opening come up, so the task sees it and does not open it twice.
        if let Some(opening) = state.opening.lock().ok().and_then(|mut g| g.take()) {
            if tokio::time::timeout(std::time::Duration::from_secs(3), opening.task).await.is_err() {
                opening.cancelled.store(true, Ordering::SeqCst);
            }
        }
        if let Err(err) = spawn_agent_run(
            app.clone(),
            state.agent_runtime.clone(),
            state.storage.clone(),
            req,
        ) {
            emit_status(&app, error_status(err.to_string()));
        }
        let companion = app.clone();
        tauri::async_runtime::spawn(async move {
            while companion.state::<AppState>().agent_runtime.running.load(Ordering::SeqCst) {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            hide_capsule_delayed(companion, 1600);
        });
        return;
    }

    let word_count = count_words(&final_text);
    let minutes = (captured.duration_ms as f64 / 60_000.0).max(0.01);
    let wpm = ((word_count as f64 / minutes).round() as u32).clamp(1, 400);

    if settings.save_history && !behavior.skip_history {
        let record = TranscriptRecord {
            id: uuid::Uuid::new_v4().to_string(),
            created_at: Utc::now().to_rfc3339(),
            raw_text: cleanup_res.raw_text.clone(),
            cleaned_text: final_text.clone(),
            app_exe: fg_ctx.exe_name.clone(),
            style: fg_ctx.style,
            model_id: raw_output.engine_used,
            cleanup_mode: settings.cleanup_mode,
            duration_ms: captured.duration_ms,
            word_count,
            words_cleaned: cleanup_res.words_removed,
            wpm,
        };
        let _ = state.storage.insert_transcript(&record);
        let _ = state.storage.prune_history(settings.history_retention_days);
        let _ = app.emit("dictation://transcript-saved", &record);
    }

    if let Ok(mut last) = state.last_text.lock() {
        *last = Some(final_text.clone());
    }

    if settings.add_trailing_space && !final_text.ends_with(char::is_whitespace) {
        final_text.push(' ');
    }

    let injection_text = final_text.clone();
    let sent_enter = behavior.press_enter;
    let opts = InjectOptions {
        restore_clipboard: settings.restore_clipboard,
        type_text: behavior.type_text,
        press_enter: behavior.press_enter,
    };
    let outcome = tokio::task::spawn_blocking(move || inject_text_with(&injection_text, opts))
        .await
        .unwrap_or(InjectionOutcome::CopiedFallback {
            reason: "Paste task interrupted".into(),
        });

    match outcome {
        InjectionOutcome::Pasted => {
            if let Ok(mut g) = state.last_injected.lock() {
                // After Enter the message is already sent; there's nothing safe to delete.
                *g = (!sent_enter).then(|| (final_text.clone(), fg_ctx.exe_name.clone(), std::time::Instant::now()));
            }
            emit_status(
                &app,
                DictationStatusPayload {
                    phase: "pasted".into(),
                    partial_text: final_text,
                    message: None,
                    app_exe: Some(fg_ctx.exe_name),
                    style: Some(fg_ctx.style),
                },
            );
            hide_capsule_delayed(app.clone(), settings.overlay_hold_ms as u64);
        }
        InjectionOutcome::CopiedFallback { reason } => {
            let _ = app.emit("dictation://copied-fallback", &reason);
            emit_status(
                &app,
                DictationStatusPayload {
                    phase: "copied".into(),
                    partial_text: final_text,
                    message: Some(reason),
                    app_exe: Some(fg_ctx.exe_name),
                    style: Some(fg_ctx.style),
                },
            );
            hide_capsule_delayed(app.clone(), (settings.overlay_hold_ms as u64).max(2200));
        }
    }
}

/// Pastes the most recent dictation again (from this session, else the newest saved one).
fn paste_last_dictation(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if state.is_listening.load(Ordering::SeqCst) {
            return;
        }
        let text = state
            .last_text
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .or_else(|| {
                state
                    .storage
                    .list_transcripts(None, 1)
                    .ok()
                    .and_then(|v| v.into_iter().next())
                    .map(|r| r.cleaned_text)
            });
        let settings = state.storage.get_settings().unwrap_or_default();
        let Some(text) = text else {
            show_capsule_no_focus(&app, &settings);
            emit_status(&app, error_status("Nothing to paste yet"));
            hide_capsule_delayed(app.clone(), 1400);
            return;
        };
        let opts = InjectOptions {
            restore_clipboard: settings.restore_clipboard,
            ..Default::default()
        };
        let _ = tokio::task::spawn_blocking(move || inject_text_with(&text, opts)).await;
    });
}

fn shortcut_edge(down: &AtomicBool, pressed: bool) -> bool {
    down.swap(pressed, Ordering::SeqCst) != pressed
}

/// Registers the dictation shortcut and, if set, the "paste last dictation" shortcut.
fn register_shortcuts(app: &AppHandle, shortcut_str: &str, paste_last: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let down = AtomicBool::new(false);
    gs.on_shortcut(shortcut_str, move |app_handle, _shortcut, event| {
        // Ignore auto-repeat while the same physical press is held.
        let pressed=event.state()==ShortcutState::Pressed;
        if !shortcut_edge(&down, pressed) { return; }
        let state = app_handle.state::<AppState>();
        if state.shortcuts_paused.load(Ordering::SeqCst) {
            return;
        }

        let settings = state
            .storage
            .get_settings()
            .unwrap_or_else(|_| AppSettings::default());

        // Pressed again while the last phrase is worked out: stop that. A second tap right
        // after an automatic finish was meant to finish, so it changes nothing.
        if pressed && state.finishing_voice.load(Ordering::SeqCst) {
            let long = state.finishing_since.lock().ok().and_then(|g| *g).is_some_and(|t| t.elapsed().as_millis() > 1200);
            if long {
                cancel_capture(app_handle.clone());
            }
            return;
        }

        match settings.trigger_mode {
            ShortcutTriggerMode::HoldToTalk => match event.state() {
                ShortcutState::Pressed => {
                    if let Err(message)=begin_capture(app_handle,&state,false){emit_status(app_handle,error_status(message));}
                }
                ShortcutState::Released => {
                    finish_capture_and_transcribe(app_handle.clone());
                }
            },
            ShortcutTriggerMode::PressToToggle => {
                if event.state() == ShortcutState::Pressed {
                    if state.is_listening.load(Ordering::SeqCst) {
                        finish_capture_and_transcribe(app_handle.clone());
                    } else {
                        if let Err(message)=begin_capture(app_handle,&state,false){emit_status(app_handle,error_status(message));}
                    }
                }
            }
        }
    })
    .map_err(|e| format!(
        "Shortcut '{shortcut_str}' is already in use by another Windows app (such as PowerToys Run). Try Ctrl+Shift+Space or Alt+Shift+Space instead. ({e})"
    ))?;

    if !paste_last.is_empty() && !paste_last.eq_ignore_ascii_case(shortcut_str) {
        gs.on_shortcut(paste_last, |app_handle, _shortcut, event| {
            let state = app_handle.state::<AppState>();
            if event.state() == ShortcutState::Pressed && !state.shortcuts_paused.load(Ordering::SeqCst) {
                paste_last_dictation(app_handle.clone());
            }
        })
        .map_err(|e| format!("Couldn't use '{paste_last}' for paste-last (is another app using it?): {e}"))?;
    }

    Ok(())
}

// ---------- Tauri IPC Commands ----------

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.storage.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let settings = settings.sanitized();
    let prev = state
        .storage
        .get_settings()
        .unwrap_or_else(|_| AppSettings::default());
    state
        .storage
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;

    if prev.shortcut != settings.shortcut || prev.paste_last_shortcut != settings.paste_last_shortcut {
        if let Err(err) = register_shortcuts(&app, &settings.shortcut, &settings.paste_last_shortcut) {
            // Keep the previous, working shortcuts instead of leaving the user with none.
            let _ = register_shortcuts(&app, &prev.shortcut, &prev.paste_last_shortcut);
            let _ = state.storage.save_settings(&prev);
            return Err(err);
        }
    }
    if prev.history_retention_days != settings.history_retention_days {
        let _ = state.storage.prune_history(settings.history_retention_days);
    }

    if prev.launch_at_login != settings.launch_at_login {
        apply_launch_at_login(&app, settings.launch_at_login);
    }

    let _ = app.emit("settings://updated", &settings);
    Ok(settings)
}

#[tauri::command]
fn list_history(
    state: State<'_, AppState>,
    query: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<TranscriptRecord>, String> {
    state
        .storage
        .list_transcripts(query.as_deref(), limit.unwrap_or(100))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_history_item(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .storage
        .delete_transcript(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn copy_text(text: String) -> Result<(), String> {
    copy_to_clipboard(&text).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_vocabulary(state: State<'_, AppState>) -> Result<Vec<VocabularyEntry>, String> {
    state.storage.list_vocabulary().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_vocabulary(
    state: State<'_, AppState>,
    entry: VocabularyEntry,
) -> Result<Vec<VocabularyEntry>, String> {
    let mut item = entry;
    if item.id.trim().is_empty() {
        item.id = uuid::Uuid::new_v4().to_string();
    }
    state
        .storage
        .upsert_vocabulary(&item)
        .map_err(|e| e.to_string())?;
    state.storage.list_vocabulary().map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_vocabulary(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<VocabularyEntry>, String> {
    state
        .storage
        .delete_vocabulary(&id)
        .map_err(|e| e.to_string())?;
    state.storage.list_vocabulary().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_app_styles(state: State<'_, AppState>) -> Result<Vec<AppStyleRule>, String> {
    state.storage.list_app_styles().map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_app_style(
    state: State<'_, AppState>,
    rule: AppStyleRule,
) -> Result<Vec<AppStyleRule>, String> {
    state
        .storage
        .upsert_app_style(&rule)
        .map_err(|e| e.to_string())?;
    state.storage.list_app_styles().map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_app_style(
    state: State<'_, AppState>,
    app_exe: String,
) -> Result<Vec<AppStyleRule>, String> {
    state
        .storage
        .delete_app_style(&app_exe)
        .map_err(|e| e.to_string())?;
    state.storage.list_app_styles().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_insights(state: State<'_, AppState>) -> Result<InsightsSummary, String> {
    state.storage.compute_insights().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_models(app: AppHandle, state: State<'_, AppState>) -> Vec<ModelDescriptor> {
    // The dashboard may request its initial catalog while Tauri is still
    // creating the other webviews, before the setup callback has run.
    if state.runtimes_dir.get().is_none() {
        if let Ok(res) = app.path().resource_dir() {
            let _ = state.runtimes_dir.set(res.join("runtimes"));
        }
    }
    let models = catalog_with_runtimes(&state);
    if let Ok(value) = std::env::var("OPENSKYDIVE_SMOKE") {
        if let Ok(nonce) = uuid::Uuid::parse_str(&value) {
            let path = std::env::temp_dir().join(format!("openskydive-{nonce}.catalog"));
            let count = models.iter().filter(|model| model.runtime_ready).count();
            if let Ok(mut file) = std::fs::OpenOptions::new().create_new(true).write(true).open(path) {
                use std::io::Write;
                let _ = write!(file, "{count}");
            }
        }
    }
    models
}

// Diagnostics and Voice settings can both modify the same files.
static MODEL_WRITE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tauri::command]
async fn download_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
) -> Result<ModelDescriptor, String> {
    let _guard = MODEL_WRITE.try_lock().map_err(|_| "Another speech model operation is in progress. Try again shortly.")?;
    state.model_download_cancel.store(false, Ordering::SeqCst);
    let catalog = list_model_catalog(&state.models_dir);
    let descriptor = catalog
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;

    let app_emit = app.clone();
    download_model_file(
        &state.models_dir,
        &descriptor,
        &state.model_download_cancel,
        move |ev| {
            let _ = app_emit.emit("models://download-progress", ev);
        },
    )
    .await
    .map_err(|e| e.to_string())?;

    let updated = catalog_with_runtimes(&state)
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| "Model missing after download".to_string())?;

    Ok(updated)
}

#[tauri::command]
fn cancel_model_download(state: State<'_, AppState>) {
    state.model_download_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn repair_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: String,
) -> Result<ModelDescriptor, String> {
    let _guard = MODEL_WRITE
        .try_lock()
        .map_err(|_| "Another speech model operation is in progress. Try again shortly.")?;
    state.model_download_cancel.store(false, Ordering::SeqCst);
    let catalog = list_model_catalog(&state.models_dir);
    let descriptor = catalog
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Unknown model id: {model_id}"))?;
    delete_model_files(&state.models_dir, &descriptor);

    let app_emit = app.clone();
    download_model_file(
        &state.models_dir,
        &descriptor,
        &state.model_download_cancel,
        move |ev| {
            let _ = app_emit.emit("models://download-progress", ev);
        },
    )
    .await
    .map_err(|e| e.to_string())?;

    catalog_with_runtimes(&state)
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| "Model missing after repair".to_string())
}

#[tauri::command]
async fn test_speech_model(state: State<'_, AppState>, model_id: String) -> Result<u64, String> {
    let mut settings = state.storage.get_settings().unwrap_or_default();
    settings.byok.enabled = false;
    settings.active_model_id = model_id;
    let engine = build_engine(&state, &settings);
    self_test_engine(engine.as_ref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_model(state: State<'_, AppState>, model_id: String) -> Result<Vec<ModelDescriptor>, String> {
    let _guard = MODEL_WRITE.try_lock().map_err(|_| "Another speech model operation is in progress. Try again shortly.")?;
    let catalog = list_model_catalog(&state.models_dir);
    if let Some(item) = catalog.into_iter().find(|m| m.id == model_id) {
        delete_model_files(&state.models_dir, &item);
    }
    Ok(catalog_with_runtimes(&state))
}

#[tauri::command]
fn list_input_devices() -> Vec<AudioDeviceInfo> {
    audio::list_input_devices()
}

#[tauri::command]
fn start_manual_recording(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    begin_capture(&app, &state, true)
}

#[tauri::command]
fn stop_manual_recording(app: AppHandle) -> Result<(), String> {
    finish_capture_and_transcribe(app);
    Ok(())
}

/// Stop, while recording or while the words are worked out.
#[tauri::command]
fn cancel_voice(app: AppHandle) {
    cancel_capture(app);
}

#[tauri::command]
async fn test_cleanup(
    state: State<'_, AppState>,
    raw_text: String,
    mode: CleanupMode,
    style: AppToneStyle,
) -> Result<CleanupResult, String> {
    let settings = state
        .storage
        .get_settings()
        .unwrap_or_else(|_| AppSettings::default());
    let vocab = state.storage.list_vocabulary().unwrap_or_default();
    let mut res = run_cleanup(
        &raw_text,
        mode,
        style,
        &vocab,
        &settings.ollama_url,
        &settings.ollama_model,
    )
    .await;
    res.cleaned_text = formatting::apply_formatting(
        &res.cleaned_text,
        settings.numbers_as_digits,
        settings.spoken_emoji,
    );
    Ok(res)
}

#[tauri::command]
fn list_meeting_notes(state: State<'_, AppState>) -> Result<Vec<MeetingNoteRecord>, String> {
    state
        .storage
        .list_meeting_notes()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_meeting_note(
    state: State<'_, AppState>,
    note: MeetingNoteRecord,
) -> Result<Vec<MeetingNoteRecord>, String> {
    state
        .storage
        .save_meeting_note(&note)
        .map_err(|e| e.to_string())?;
    state
        .storage
        .list_meeting_notes()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn start_meeting_recording(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MeetingStatusEvent, String> {
    let settings = state
        .storage
        .get_settings()
        .unwrap_or_else(|_| AppSettings::default());
    let device = if settings.input_device == "default" {
        None
    } else {
        Some(settings.input_device)
    };

    let app_tick = app.clone();
    let handle = MeetingCaptureHandle::start(device, move |ev| {
        let _ = app_tick.emit("meeting://status", ev);
    })
    .map_err(|e| e.to_string())?;

    let status = MeetingStatusEvent {
        recording: true,
        elapsed_ms: 0,
        loopback_available: handle.loopback_available,
    };

    if let Ok(mut guard) = state.meeting_recorder.lock() {
        *guard = Some(handle);
    }

    let _ = app.emit("meeting://status", &status);
    Ok(status)
}

#[tauri::command]
async fn stop_meeting_recording(
    app: AppHandle,
    state: State<'_, AppState>,
    title: Option<String>,
) -> Result<MeetingNoteRecord, String> {
    let handle = state
        .meeting_recorder
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
        .ok_or_else(|| "No active meeting recording".to_string())?;

    let captured = tokio::task::spawn_blocking(move || handle.stop())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

    let _ = app.emit(
        "meeting://status",
        MeetingStatusEvent {
            recording: false,
            elapsed_ms: captured.duration_ms,
            loopback_available: !captured.loopback_16k.is_empty(),
        },
    );

    let settings = state
        .storage
        .get_settings()
        .unwrap_or_else(|_| AppSettings::default());
    let vocab = state.storage.list_vocabulary().unwrap_or_default();

    let engine = build_engine(&state, &settings);

    let mut segments = Vec::new();
    if !captured.mic_16k.is_empty() {
        if let Ok(out) = engine.transcribe(&captured.mic_16k, &settings.language).await {
            if !out.text.trim().is_empty() {
                let cleaned = run_cleanup(
                    &out.text,
                    CleanupMode::Light,
                    AppToneStyle::Work,
                    &vocab,
                    &settings.ollama_url,
                    &settings.ollama_model,
                )
                .await;
                segments.push(MeetingSegment {
                    speaker: "Me".into(),
                    timestamp: "00:00".into(),
                    text: cleaned.cleaned_text,
                });
            }
        }
    }
    if !captured.loopback_16k.is_empty() {
        if let Ok(out) = engine
            .transcribe(&captured.loopback_16k, &settings.language)
            .await
        {
            if !out.text.trim().is_empty() {
                let cleaned = run_cleanup(
                    &out.text,
                    CleanupMode::Light,
                    AppToneStyle::Work,
                    &vocab,
                    &settings.ollama_url,
                    &settings.ollama_model,
                )
                .await;
                segments.push(MeetingSegment {
                    speaker: "Them".into(),
                    timestamp: "00:00".into(),
                    text: cleaned.cleaned_text,
                });
            }
        }
    }

    let note_title = title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| format!("Meeting {}", Utc::now().format("%b %d, %H:%M")));

    let summary = summarize_meeting_local(
        &note_title,
        &segments,
        &settings.ollama_url,
        &settings.ollama_model,
    )
    .await;

    let note = MeetingNoteRecord {
        id: uuid::Uuid::new_v4().to_string(),
        created_at: Utc::now().to_rfc3339(),
        title: note_title,
        duration_ms: captured.duration_ms,
        segments,
        summary,
    };

    state
        .storage
        .save_meeting_note(&note)
        .map_err(|e| e.to_string())?;
    Ok(note)
}

#[tauri::command]
fn set_shortcuts_paused(app: AppHandle, paused: bool) -> bool {
    set_shortcuts_paused_internal(&app, paused);
    paused
}

/// Starts a real microphone level test (used by onboarding) that emits `mictest://rms`.
#[tauri::command]
fn start_mic_test(
    app: AppHandle,
    state: State<'_, AppState>,
    device: Option<String>,
) -> Result<(), String> {
    if let Ok(mut guard) = state.mic_test.lock() {
        if let Some(prev) = guard.take() {
            let _ = prev.stop();
        }
        let device = device.filter(|d| !d.is_empty() && d != "default");
        let emitter = app.clone();
        let handle = AudioCaptureHandle::start(device, move |payload| {
            let _ = emitter.emit("mictest://rms", payload);
        })
        .map_err(|e| format!("Microphone error: {e}"))?;
        *guard = Some(handle);
    }
    Ok(())
}

#[tauri::command]
fn stop_mic_test(state: State<'_, AppState>) {
    let handle = state.mic_test.lock().ok().and_then(|mut g| g.take());
    if let Some(h) = handle {
        let _ = h.stop();
    }
}

/// Briefly shows the overlay in its current style so users can preview Capsule vs Notch.
#[tauri::command]
fn preview_overlay(app: AppHandle, state: State<'_, AppState>) {
    if state.is_listening.load(Ordering::SeqCst) {
        return;
    }
    let settings = state
        .storage
        .get_settings()
        .unwrap_or_else(|_| AppSettings::default());
    show_capsule_no_focus(&app, &settings);
    emit_status(&app, status("idle"));
    hide_capsule_delayed(app, 2400);
}

/// Everything a user would want to move to another PC. API keys are never exported.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupData {
    pub format: String,
    pub version: u32,
    pub exported_at: String,
    pub settings: AppSettings,
    #[serde(default)]
    pub vocabulary: Vec<VocabularyEntry>,
    #[serde(default)]
    pub app_styles: Vec<AppStyleRule>,
}

const BACKUP_FORMAT: &str = "openskydive-backup";

fn build_backup(state: &AppState) -> Result<BackupData, String> {
    let mut settings = state.storage.get_settings().map_err(|e| e.to_string())?;
    settings.byok.api_key = String::new();
    settings.agent.api_key = String::new();
    Ok(BackupData {
        format: BACKUP_FORMAT.into(),
        version: 1,
        exported_at: Utc::now().to_rfc3339(),
        settings,
        vocabulary: state.storage.list_vocabulary().map_err(|e| e.to_string())?,
        app_styles: state.storage.list_app_styles().map_err(|e| e.to_string())?,
    })
}

/// Writes a backup JSON into the user's Documents folder and returns its path.
#[tauri::command]
fn export_backup(state: State<'_, AppState>) -> Result<String, String> {
    let backup = build_backup(&state)?;
    let dir = directories::UserDirs::new()
        .and_then(|u| u.document_dir().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| state.models_dir.parent().unwrap_or(&state.models_dir).to_path_buf());
    let path = dir.join(format!(
        "OpenSkydive-backup-{}.json",
        Utc::now().format("%Y-%m-%d-%H%M")
    ));
    let json = serde_json::to_string_pretty(&backup).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
    Ok(path.to_string_lossy().into_owned())
}

/// Restores vocabulary and app styles from a backup and returns its settings, merged so the
/// current API key and onboarding state are kept. The UI then saves them via update_settings
/// (which re-registers shortcuts and validates everything).
#[tauri::command]
fn import_backup(state: State<'_, AppState>, json: String) -> Result<AppSettings, String> {
    let backup: BackupData =
        serde_json::from_str(&json).map_err(|_| "That file isn't an OpenSkydive backup.".to_string())?;
    if backup.format != BACKUP_FORMAT {
        return Err("That file isn't an OpenSkydive backup.".into());
    }
    for entry in &backup.vocabulary {
        state.storage.upsert_vocabulary(entry).map_err(|e| e.to_string())?;
    }
    for rule in &backup.app_styles {
        state.storage.upsert_app_style(rule).map_err(|e| e.to_string())?;
    }
    let current = state.storage.get_settings().map_err(|e| e.to_string())?;
    let mut settings = backup.settings;
    // Never import credentials or forward an existing key to another endpoint.
    settings.byok.api_key = if settings.byok.endpoint == current.byok.endpoint
        && settings.byok.provider == current.byok.provider {
        current.byok.api_key
    } else { String::new() };
    settings.agent.api_key = if settings.agent.base_url == current.agent.base_url
        && settings.agent.model_spec == current.agent.model_spec {
        current.agent.api_key
    } else { String::new() };
    settings.onboarding_completed = current.onboarding_completed || settings.onboarding_completed;
    Ok(settings.sanitized())
}

#[tauri::command]
fn play_chime(volume: u8) {
    sounds::play(Cue::Start, volume.min(100));
}

const REPO: &str = "sumitttt4/openskydive";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    installable: bool,
    current: String,
    latest: String,
    url: String,
    notes: String,
}

/// Parses "v1.2.3" / "1.2.3-beta" into comparable numbers (pre-release suffix ignored).
fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

fn newer_release(current: &str, tag: &str) -> bool {
    match (parse_version(current), parse_version(tag)) {
        (Some(c), Some(t)) => t > c,
        _ => false,
    }
}

/// Checks the latest GitHub release. Returns None when up to date.
#[tauri::command]
async fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("OpenSkydive/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None); // no releases yet
    }
    let json: serde_json::Value = resp.error_for_status().map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let tag = json["tag_name"].as_str().unwrap_or_default();
    let current = env!("CARGO_PKG_VERSION");
    let marked = json["assets"].as_array().is_some_and(|assets|
        ["WINDOWS-SIGNED.txt", "SHA256SUMS.txt"].iter().all(|name|
            assets.iter().any(|asset| asset["name"].as_str() == Some(*name)
                && asset["state"] == "uploaded" && asset["size"].as_u64().unwrap_or(0)>0)));
    if !marked || !newer_release(current, tag) {
        return Ok(None);
    }
    let url = json["html_url"]
        .as_str()
        .filter(|u| u.starts_with(&format!("https://github.com/{REPO}/")))
        .map(str::to_string)
        .unwrap_or_else(|| format!("https://github.com/{REPO}/releases/latest"));
    let notes: String = json["body"].as_str().unwrap_or_default().chars().take(600).collect();
    let installable = cfg!(windows) && option_env!("OPENSKYDIVE_UPDATE_KEY").is_some_and(|v|!v.is_empty())
        && json["assets"].as_array().is_some_and(|assets|assets.iter().any(|a|
            a["name"]=="latest.json" && a["state"]=="uploaded"));
    Ok(Some(UpdateInfo { installable, current: current.into(), latest: tag.trim_start_matches('v').into(), url, notes }))
}

#[cfg(windows)]
fn ensure_idle(app:&AppHandle) -> Result<(),String> {
    let state = app.state::<AppState>();
    if state.agent_runtime.running.load(Ordering::SeqCst)
        || state.is_listening.load(Ordering::SeqCst)
        || state.meeting_recorder.lock().map_err(|_|"Meeting busy")?.is_some()
        || state.mic_test.lock().map_err(|_|"Mic busy")?.is_some()
        || app.state::<live::Live>().0.lock().map_err(|_|"Session busy")?.is_some() {
        return Err("Finish your task and stop recording before updating.".into());
    }
    Ok(())
}

#[tauri::command]
async fn install_update(app:AppHandle, version:String) -> Result<(),String> {
    #[cfg(not(windows))]
    { let _=(app,version); Err("Windows required".into()) }
    #[cfg(windows)]
    {
        use tauri_plugin_updater::UpdaterExt;
        if !option_env!("OPENSKYDIVE_UPDATE_KEY").is_some_and(|v|!v.is_empty()) {
            return Err("Signed updates are unavailable for this build.".into());
        }
        ensure_idle(&app)?;
        let release=check_for_update().await?.ok_or("No newer release")?;
        if !release.installable || version!=release.latest {return Err("Release changed. Check again.".into());}
        let updater=app.updater_builder().timeout(std::time::Duration::from_secs(120))
            .build().map_err(|_|"Updater configuration failed")?;
        let update=updater.check().await.map_err(|_|"Update manifest unavailable")?
            .ok_or("No compatible release")?;
        if update.version!=version || !update.download_url.as_str().starts_with(
            &format!("https://github.com/{REPO}/releases/download/v{version}/")) {
            return Err("Release metadata mismatch.".into());
        }
        let bytes=update.download(|_,_|{},||{}).await
            .map_err(|_|"Download or signature verification failed. Nothing was installed.")?;
        ensure_idle(&app)?;
        update.install(bytes).map_err(|e|e.to_string())
    }
}

/// Opens one of this project's GitHub pages in the default browser (nothing else is allowed).
#[tauri::command]
fn open_project_url(url: String) -> Result<(), String> {
    if !url.starts_with(&format!("https://github.com/{REPO}/")) && url != format!("https://github.com/{REPO}") {
        return Err("Only OpenSkydive's GitHub pages can be opened.".into());
    }
    #[cfg(windows)]
    {
        connections::launch_project(&url).map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open").arg(&url).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn paste_last(app: AppHandle) {
    paste_last_dictation(app);
}

#[tauri::command]
fn get_shortcuts_paused(state: State<'_, AppState>) -> bool {
    state.shortcuts_paused.load(Ordering::SeqCst)
}

// ---------- OpenSkydive Windows Agent IPC Commands ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturePreviewPayload {
    pub frame: CapturedFrame,
    pub inspection: WindowInspection,
}

fn shortcut_primary_vk(shortcut: &str) -> Option<i32> {
    let key = shortcut
        .split('+')
        .map(str::trim)
        .filter(|part| {
            !matches!(
                part.to_ascii_lowercase().as_str(),
                "alt" | "ctrl" | "control" | "shift" | "super" | "win" | "meta" | "commandorcontrol"
            )
        })
        .last()?;
    let lower = key.to_ascii_lowercase();
    match lower.as_str() {
        "space" => Some(0x20),
        "enter" | "return" => Some(0x0D),
        "tab" => Some(0x09),
        "f1" => Some(0x70),
        "f2" => Some(0x71),
        "f3" => Some(0x72),
        "f4" => Some(0x73),
        "f5" => Some(0x74),
        "f6" => Some(0x75),
        "f7" => Some(0x76),
        "f8" => Some(0x77),
        "f9" => Some(0x78),
        "f10" => Some(0x79),
        "f11" => Some(0x7A),
        "f12" => Some(0x7B),
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => {
            Some(s.as_bytes()[0].to_ascii_uppercase() as i32)
        }
        _ => None,
    }
}

fn is_vk_physically_down(vk: i32) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        unsafe { GetAsyncKeyState(vk) < 0 }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = vk;
        true
    }
}

fn validate_agent_request(request: &AgentRunRequest) -> Result<(), String> {
    let task = request.task.trim();
    if task.is_empty() {
        return Err("Enter or speak a task first.".into());
    }
    if task.len() > 4000 {
        return Err("Task is too long (maximum 4,000 characters). Shorten the prompt and try again.".into());
    }
    if request.max_turns.is_some_and(|t| t == 0 || t > 24) {
        return Err("Max turns must be between 1 and 24.".into());
    }
    Ok(())
}

#[tauri::command]
fn agent_start_run(
    app: AppHandle,
    state: State<'_, AppState>,
    request: AgentRunRequest,
    team: Option<bool>,
) -> Result<String, String> {
    if app.state::<live::Live>().0.lock().unwrap().is_some() { return Err("End Live before starting a manual task".into()); }
    validate_agent_request(&request)?;
    let id = agent::loop_runner::spawn_with_review(
        team.unwrap_or(false),
        app.clone(),
        state.agent_runtime.clone(),
        state.storage.clone(),
        request,
    ).map_err(|e| e.to_string())?;
    let settings = state.storage.get_settings().unwrap_or_default();
    show_capsule_no_focus(&app, &settings);
    tauri::async_runtime::spawn(async move {
        while app.state::<AppState>().agent_runtime.running.load(Ordering::SeqCst) {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        hide_capsule_delayed(app, 1600);
    });
    Ok(id)
}

#[tauri::command]
fn agent_stop_run(state: State<'_, AppState>) {
    state.agent_runtime.stop_active();
}

#[tauri::command]
fn agent_resume_run(state: State<'_, AppState>) {
    state.agent_runtime.resume_from_pause();
}

#[tauri::command]
async fn agent_confirm_step(window: tauri::WebviewWindow, state: State<'_, AppState>, approved: bool, run_id:String, step_index:u32, hello:bool) -> Result<bool,String> {
    // The floating pill may answer too, so an approval does not pull focus away
    // from the app being automated. Windows Hello approvals stay in the dashboard.
    let from_pill = window.label()=="capsule";
    if (window.label()!="main" && !from_pill) || run_id.is_empty() { return Ok(false); }
    if from_pill && approved && hello { return Ok(false); }
    if approved && hello {
        #[cfg(not(windows))]
        return Err("Windows Hello unavailable".into());
        #[cfg(windows)]
        {
            let hwnd = window.hwnd().map_err(|e|e.to_string())?.0 as isize;
            let ok=tauri::async_runtime::spawn_blocking(move || verify_user(hwnd))
                .await.map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
            if !ok { return Err("Windows verification cancelled or unavailable. Action not approved.".into()); }
        }
    }
    Ok(state.agent_runtime.answer_step(&run_id,step_index,approved))
}

#[cfg(windows)]
fn verify_user(hwnd:isize)->windows::core::Result<bool>{
    use windows::{core::{factory,HSTRING},Foundation::IAsyncOperation,
        Security::Credentials::UI::{UserConsentVerifier,UserConsentVerificationResult},
        Win32::{Foundation::HWND,System::WinRT::IUserConsentVerifierInterop}};
    let verifier=factory::<UserConsentVerifier,IUserConsentVerifierInterop>()?;
    let op:IAsyncOperation<UserConsentVerificationResult>=unsafe {
        verifier.RequestVerificationForWindowAsync(HWND(hwnd as _), &HSTRING::from("Approve the reviewed OpenSkydive action once"))?
    };
    Ok(op.get()? == UserConsentVerificationResult::Verified)
}

// The capsule receives amplitude only. Never relay background transcripts.
#[tauri::command]
fn standby_meter(window: tauri::WebviewWindow, app: AppHandle, state: State<'_, AppState>, level: Option<f32>) -> isize {
    if window.label() != "main" { return 0; }
    let busy = state.is_listening.load(Ordering::SeqCst) || state.finishing_voice.load(Ordering::SeqCst)
        || state.agent_runtime.running.load(Ordering::SeqCst) || app.state::<live::Live>().0.lock().unwrap().is_some();
    let level = level.filter(|v| !busy && v.is_finite()).map(|v| v.clamp(0., 1.));
    let foreground = agent::capture::foreground_hwnd();
    let was_on = state.standby_meter.swap(level.is_some(), Ordering::SeqCst);
    if level.is_some() && !was_on {
        let settings = state.storage.get_settings().unwrap_or_default();
        if !settings.wake_word {
            state.standby_meter.store(false, Ordering::SeqCst);
            return 0;
        }
        show_capsule_no_focus(&app, &settings);
    }
    let _ = app.emit_to("capsule", "standby://level", level);
    if level.is_none() && was_on && !busy { hide_capsule_delayed(app, 300); }
    foreground
}

// Recording a routine observes only known foreground app names.
#[tauri::command]
fn demonstrated_app(window: tauri::WebviewWindow, state: State<'_, AppState>) -> Option<String> {
    if window.label() != "main" { return None; }
    let hwnd = agent::capture::foreground_hwnd();
    live::process(hwnd).ok()?;
    let current = list_visible_windows().into_iter().find(|w| w.hwnd == hwnd)?;
    let settings = state.storage.get_settings().ok()?;
    if agent::apps::is_sensitive_app(&current.app_exe, &settings.agent.sensitive_apps)
        || agent::privacy::is_private_window(&current.app_exe, &current.title) { return None; }
    let exe = current.app_exe.to_ascii_lowercase();
    agent::apps::known_alias(exe.strip_suffix(".exe")?).map(|(name,_)| name.to_owned())
}

// Scheduled work cannot call a planner, supply a path, or inject desktop input.
#[tauri::command]
fn daily_note(window: tauri::WebviewWindow, state: State<'_, AppState>) -> Result<String, String> {
    if window.label() != "main" { return Err("Dashboard only".into()); }
    let settings = state.storage.get_settings().map_err(|e| e.to_string())?;
    if settings.agent.mode != agent::executor::AgentMode::Drive || settings.agent.model_spec.starts_with("demo:") {
        return Err("Daily notes require Do it for me mode.".into());
    }
    let name = chrono::Local::now().format("Daily notes %Y-%m-%d").to_string();
    agent::files::Creation::Note(name).in_documents().map_err(|e| e.to_string())
}

#[tauri::command]
fn assistant_store(window:tauri::WebviewWindow, state:State<'_,AppState>, data:Option<String>)->Result<String,String>{
    if window.label()!="main" {return Err("Dashboard only".into());}
    let path=state.models_dir.with_file_name("assistant-v1.enc");
    if let Some(value)=data {
        if value.len()>524288 {return Err("Clear older activity before saving.".into());}
        let sealed=connections::seal_settings(&value).map_err(|e|e.to_string())?;
        let temp=path.with_extension("tmp");
        std::fs::write(&temp,sealed).and_then(|_|std::fs::rename(temp,path)).map_err(|e|e.to_string())?;
        return Ok(String::new());
    }
    match std::fs::read_to_string(path) {
        Ok(blob)=>connections::unlock_settings(&blob).map_err(|e|e.to_string()),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(String::new()),
        Err(e)=>Err(e.to_string())
    }
}

#[tauri::command]
fn agent_list_windows() -> Vec<WindowTargetInfo> {
    list_visible_windows()
}

#[tauri::command]
fn agent_list_installed_apps(refresh: Option<bool>) -> Vec<InstalledApplication> {
    discover_installed_apps(refresh.unwrap_or(false))
}

#[tauri::command]
async fn agent_prewarm_speculative(partial: String) {
    if let Some(hint) = predict_speculative(&partial) {
        prewarm_speculative(hint.app_name.as_deref(), hint.host.as_deref()).await;
    }
}

#[tauri::command]
fn agent_provider_capabilities(model_spec: String) -> ProviderCapabilities {
    capabilities_for(&model_spec)
}

#[tauri::command]
fn agent_capture_preview(
    app: AppHandle,
    target_hwnd: Option<isize>,
) -> Result<CapturePreviewPayload, String> {
    exclude_own_overlays(&app);
    let mut gate = FrameGate::new();
    let frame = capture_frame(&mut gate, target_hwnd, 1280, 72).map_err(|e| e.to_string())?;
    let inspection = inspect_window(target_hwnd, &frame);
    Ok(CapturePreviewPayload { frame, inspection })
}

#[tauri::command]
async fn provider_sign_in(window: tauri::WebviewWindow, provider: String, previous: Option<String>, manual: bool, link: tauri::ipc::Channel<String>) -> Result<String, String> {
    if window.label() != "main" { return Err("Sign in from Mission Control.".into()); }
    connections::sign_in(provider, previous, manual, link).await.map_err(|e| e.to_string())
}
#[tauri::command]
fn provider_cancel() { connections::cancel(); }
#[tauri::command]
async fn provider_forget(id: String) -> Result<(), String> {
    connections::forget(id).await.map_err(|e| e.to_string())
}
#[tauri::command]
async fn provider_catalog(provider: String, id: String) -> Result<Vec<connections::Model>, String> {
    connections::catalog(&provider, &id).await.map_err(|e| e.to_string())
}
#[tauri::command]
fn speak_local_reply(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    text: String,
    voice: Option<String>,
) -> Result<(), String> {
    if window.label() != "main" || text.len() > 2048 || text.contains('\0') {
        return Err("Invalid speech request".into());
    }
    #[cfg(windows)]
    {
        // Stop whichever voice is talking, then speak with the chosen one. A natural
        // voice that cannot start falls back to the Windows voice.
        let _ = local_reply::speak("");
        talk_voices::stop_playback();
        if let Some(id) = voice.filter(|id| talk_voices::is_voice_id(id)) {
            if talk_voices::speak(&state.models_dir, state.runtimes_dir.get().map(|p| p.as_path()), &id, &text).is_ok() {
                return Ok(());
            }
        }
        local_reply::speak(&text)
    }
    #[cfg(not(windows))]
    {
        let _ = (state, voice);
        Err("Windows speech unavailable".into())
    }
}

#[tauri::command]
fn list_voices(app: AppHandle, state: State<'_, AppState>) -> Vec<talk_voices::VoiceInfo> {
    if state.runtimes_dir.get().is_none() {
        if let Ok(res) = app.path().resource_dir() {
            let _ = state.runtimes_dir.set(res.join("runtimes"));
        }
    }
    talk_voices::catalog(&state.models_dir, state.runtimes_dir.get().map(|p| p.as_path()))
}

#[tauri::command]
async fn download_voice(app: AppHandle, state: State<'_, AppState>, voice_id: String) -> Result<Vec<talk_voices::VoiceInfo>, String> {
    let _guard = MODEL_WRITE.try_lock().map_err(|_| "Another download is in progress. Try again shortly.")?;
    let descriptor = talk_voices::descriptor(&voice_id).ok_or_else(|| format!("Unknown voice: {voice_id}"))?;
    state.model_download_cancel.store(false, Ordering::SeqCst);
    let app_emit = app.clone();
    download_model_file(&state.models_dir, &descriptor, &state.model_download_cancel, move |ev| {
        let _ = app_emit.emit("models://download-progress", ev);
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(talk_voices::catalog(&state.models_dir, state.runtimes_dir.get().map(|p| p.as_path())))
}

#[tauri::command]
fn delete_voice(state: State<'_, AppState>, voice_id: String) -> Result<Vec<talk_voices::VoiceInfo>, String> {
    let _guard = MODEL_WRITE.try_lock().map_err(|_| "Another download is in progress. Try again shortly.")?;
    #[cfg(windows)]
    talk_voices::stop_playback();
    talk_voices::delete(&state.models_dir, &voice_id);
    Ok(talk_voices::catalog(&state.models_dir, state.runtimes_dir.get().map(|p| p.as_path())))
}

#[tauri::command]
fn gemini_key_page() -> Result<(), String> {
    connections::gemini_key_page().map_err(|e| e.to_string())
}
#[tauri::command]
fn chatgpt_usage() -> Result<(), String> {
    connections::launch("https://chatgpt.com/settings/usage").map_err(|e| e.to_string())
}
#[tauri::command]
async fn agent_test_provider(config: ProviderConfig) -> Result<String, String> {
    test_provider_connection(&config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn agent_list_runs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<AgentRunRecord>, String> {
    state
        .storage
        .list_agent_runs(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn agent_clear_runs(state: State<'_, AppState>) -> Result<(), String> {
    state.storage.clear_agent_runs().map_err(|e| e.to_string())
}

// Links carry a template slug only. Never pass external text to the planner.
static TEMPLATE: Mutex<Option<String>> = Mutex::new(None);
fn template_slug(arg: &str) -> Option<&str> {
    let id = arg.strip_prefix("openskydive://workflows/")?;
    (!id.is_empty() && id.len() <= 64 && id.bytes().all(|c| c.is_ascii_lowercase() || c == b'-')).then_some(id)
}
fn queue_template(args: &[String]) -> bool {
    if args.len()!=2 {return false;}
    let Some(id)=template_slug(&args[1]) else {return false};
    if let Ok(mut slot)=TEMPLATE.lock(){*slot=Some(id.to_owned());return true;}
    false
}
#[tauri::command]
fn take_template(window: tauri::WebviewWindow) -> Option<String> {
    if window.label()!="main" {return None;}
    TEMPLATE.lock().ok()?.take()
}
#[test]
fn template_links_are_ids_only(){
    assert_eq!(template_slug("openskydive://workflows/read-a-chart"),Some("read-a-chart"));
    for bad in ["file:///tmp","openskydive://workflows/a?run=1","openskydive://workflows/%20","openskydive://workflows/../"] {
        assert!(template_slug(bad).is_none());
    }
}

#[cfg(test)]
mod voice_tests {
    use super::*;
    use transcribe::BoxFuture;

    struct Fake(&'static str, u64, bool);
    impl TranscriptionEngine for Fake {
        fn id(&self) -> &str {
            self.0
        }
        fn transcribe<'a>(&'a self, _: &'a [f32], _: &'a str) -> BoxFuture<'a, anyhow::Result<TranscriptionOutput>> {
            Box::pin(async move {
                tokio::time::sleep(std::time::Duration::from_secs(self.1)).await;
                if !self.2 {
                    anyhow::bail!("broken");
                }
                Ok(TranscriptionOutput { text: "open chrome".into(), engine_used: self.0.into(), latency_ms: 0 })
            })
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_or_broken_engine_is_replaced_and_remembered() {
        let quick = Fake("t-quick", 0, true);
        let begin = tokio::time::Instant::now();
        let out = hear(&Fake("t-slow", 90, true), Some(&quick), None, &[0.0; 100], "en").await.unwrap();
        assert_eq!((out.engine_used.as_str(), begin.elapsed().as_secs()), ("t-quick", 4));
        assert!(is_slow("t-slow") && !is_slow("t-quick"));

        let out = hear(&Fake("t-broken", 0, false), Some(&quick), None, &[0.0; 100], "en").await.unwrap();
        assert_eq!(out.engine_used, "t-quick");
        assert!(hear(&Fake("t-broken", 0, false), None, None, &[0.0; 100], "en").await.is_err());

        // Nothing to turn to: it still ends, with a reason.
        let begin = tokio::time::Instant::now();
        let error = hear(&Fake("t-alone", 90, true), None, None, &[0.0; 100], "hi").await.unwrap_err();
        assert!(error.to_string().contains("too long") && begin.elapsed().as_secs() == 30);
    }

    #[test]
    fn whisper_large_counts_as_slow_until_measured_and_one_slow_moment_is_not_enough() {
        assert!(is_slow("whisper-large-v3-turbo") && !is_slow("parakeet-tdt-v3"));
        transcribe::note_speed("t-ok", 300, 32_000);
        transcribe::note_speed("t-ok", 1_800, 32_000);
        assert!(!is_slow("t-ok"));
        transcribe::note_speed("t-ok", 2_500, 32_000);
        assert!(is_slow("t-ok"));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    queue_template(&std::env::args().collect::<Vec<_>>());
    env_logger::init();

    tauri::Builder::default()
        // Must be first: a second launch just focuses the running app instead of
        // starting another copy that would fight over the same global shortcut.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if queue_template(&args) { let _=app.emit_to("main","workflow://pending",()); }
            else { let _=app.emit_to("main","dashboard://reopen",()); }
            if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.show();
                let _ = main_win.unminimize();
                let _ = main_win.set_focus();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .manage(AppState::new())
        .manage(live::Live::default())
        .manage(TrayHandles {
            pause_item: Mutex::new(None),
        })
        .on_window_event(|window, event| {
            // Closing the dashboard hides it to the tray instead of destroying it; otherwise
            // "Open Dashboard" in the tray silently stops working.
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    // Only end one-shot draft capture here. An explicitly enabled wake
                    // listener spans tray hides. The tray Stop item still ends both.
                    let _=window.emit("standby://hidden",());
                    live::close(window.app_handle(), None);
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            #[cfg(windows)]
            if option_env!("OPENSKYDIVE_UPDATE_KEY").is_some_and(|key|!key.is_empty()) {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            #[cfg(feature = "voice-soak")]
            {
                use std::io::Write;
                use tauri::Listener;
                if let Ok(id) = std::env::var("OPENSKYDIVE_SOAK_ID") {
                    let nonce = uuid::Uuid::parse_str(&id)?;
                    let path = std::env::temp_dir().join(format!("openskydive-{nonce}.jsonl"));
                    let report = std::sync::Mutex::new(std::fs::OpenOptions::new().create_new(true).write(true).open(path)?);
                    app.listen("voice-soak", move |event| {
                        // Test-only numeric counters. Never log audio or dashboard content.
                        if let Ok(data) = serde_json::from_str::<std::collections::BTreeMap<String, u64>>(event.payload()) {
                            if let Ok(mut file) = report.lock() {
                                let _ = writeln!(file, "{}", serde_json::json!(data));
                            }
                        }
                    });
                }
            }
            let handle = app.handle();
            let state = app.state::<AppState>();
            if let Ok(res) = app.path().resource_dir() {
                let _ = state.runtimes_dir.set(res.join("runtimes"));
            }
            let settings = state
                .storage
                .get_settings()
                .unwrap_or_else(|_| AppSettings::default());
            // Load the local speech model now, so the first phrase does not wait for it
            // (a cold first load can take 10 s or more).
            warm_voice_at_start(handle.clone(), settings.clone());

            // Overlay must never take focus, and must be excluded from AI screenshots.
            if let Some(overlay) = app.get_webview_window("capsule") {
                let _ = overlay.set_focusable(false);
            }
            if let Some(stage) = app.get_webview_window("stage") {
                let _ = stage.set_focusable(false);
            }
            exclude_own_overlays(handle);
            start_global_hooks(state.agent_runtime.killswitch.clone());
            position_overlay(handle, &settings);

            // Started by Windows at login, or configured to start minimized: stay in the tray
            let autostarted = std::env::args().any(|a| a == "--autostart");
            if (settings.launch_minimized || autostarted) && settings.onboarding_completed
                && !std::env::args().any(|a|template_slug(&a).is_some()) {
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.hide();
                }
            }

            // Register global shortcut (default: Alt+Space)
            if let Err(err) = register_shortcuts(handle, &settings.shortcut, &settings.paste_last_shortcut) {
                log::warn!("{err}");
                // Paste-last may clash with another app; keep at least dictation working.
                let _ = register_shortcuts(handle, &settings.shortcut, "");
            }
            let _ = app.state::<AppState>().storage.prune_history(settings.history_retention_days);

            // Build system tray menu: Open Dashboard, Pause Shortcuts, Quit
            let open_item =
                MenuItem::with_id(app, "open_dashboard", "Open Dashboard", true, None::<&str>)?;
            let pause_item =
                MenuItem::with_id(app, "pause_shortcuts", "Pause Shortcuts", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let assistant_item=MenuItem::with_id(app,"assistant","Assistant and reminders",true,None::<&str>)?;
            let stop_item=MenuItem::with_id(app,"stop_live","Stop standby, Live and desktop task",true,None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &assistant_item, &stop_item, &pause_item, &quit_item])?;
            if let Ok(mut guard) = app.state::<TrayHandles>().pause_item.lock() {
                *guard = Some(pause_item.clone());
            }

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip(format!(
                    "OpenSkydive - Hold {} to speak a Windows command",
                    settings.shortcut.replace('+', " + ")
                ))
                .on_menu_event(|app_handle, event| match event.id.as_ref() {
                    "stop_live" => {
                        let _=app_handle.emit_to("main","standby://stop",());
                        live::close(app_handle,None);
                        app_handle.state::<AppState>().agent_runtime.stop_active();
                    }
                    "open_dashboard" | "assistant" => {
                        if event.id.as_ref()=="assistant" {
                            let _=app_handle.emit_to("main","assistant://open",());
                        } else if app_handle.get_webview_window("main").is_some_and(|w|matches!(w.is_visible(),Ok(false))) {
                            let _=app_handle.emit_to("main","dashboard://reopen",());
                        }
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                    "pause_shortcuts" => {
                        let now_paused = !app_handle
                            .state::<AppState>()
                            .shortcuts_paused
                            .load(Ordering::SeqCst);
                        set_shortcuts_paused_internal(app_handle, now_paused);
                    }
                    "quit" => {
                        live::close(app_handle, None);
                        app_handle.state::<AppState>().agent_runtime.stop_active();
                        agent_bridge::shutdown_sync();
                        whisper_server::shutdown_sync();
                        agent::executor::release_all_modifiers_and_buttons();
                        app_handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app_handle = tray.app_handle();
                        if let Some(win) = app_handle.get_webview_window("main") {
                            if matches!(win.is_visible(),Ok(false)) {
                                let _=app_handle.emit_to("main","dashboard://reopen",());
                            }
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            agent_bridge::installed_agents,
            agent_bridge::codex_login,
            agent_bridge::antigravity_login,
            opencode::opencode_models,
            opencode::team_plan,
            opencode::parallel_plan,
            opencode::cancel_plan,
            claude_cli::open_claude_terminal,
            get_settings,
            update_settings,
            list_history,
            delete_history_item,
            copy_text,
            list_vocabulary,
            upsert_vocabulary,
            delete_vocabulary,
            list_app_styles,
            upsert_app_style,
            delete_app_style,
            get_insights,
            list_models,
            download_model,
            cancel_model_download,
            repair_model,
            test_speech_model,
            delete_model,
            list_input_devices,
            start_manual_recording,
            stop_manual_recording,
            cancel_voice,
            test_cleanup,
            list_meeting_notes,
            save_meeting_note,
            start_meeting_recording,
            stop_meeting_recording,
            set_shortcuts_paused,
            get_shortcuts_paused,
            preview_overlay,
            export_backup,
            import_backup,
            paste_last,
            play_chime,
            check_for_update,
            install_update,
            diagnostics_report,
            dashboard_ready,
            take_template,
            open_project_url,
            start_mic_test,
            stop_mic_test,
            standby_meter, demonstrated_app, daily_note,
            live::live_prepare, live::live_offer, live::live_signal, live::live_begin, live::live_end, live::live_focus, live::live_interrupt, live::live_frame, live::standby_transcribe, live::standby_open, live::standby_change, live::live_transcribe, live::live_dispatch,
            agent_start_run,
            agent_stop_run,
            agent_resume_run,
            agent_confirm_step,
            assistant_store,
            agent_list_windows,
            agent_list_installed_apps,
            agent_prewarm_speculative,
            agent_provider_capabilities,
            agent_capture_preview,
            provider_sign_in,
            provider_cancel,
            provider_forget,
            provider_catalog,
            gemini_key_page,
            speak_local_reply,
            list_voices,
            download_voice,
            delete_voice,
            chatgpt_usage,
            agent_test_provider,
            agent_list_runs,
            agent_clear_runs,
        ])
        .build(tauri::generate_context!())
        .expect("error while running OpenSkydive for Windows")
        .run(|_, event| {
            // However the app ends, stop helper processes that keep models loaded.
            if let tauri::RunEvent::Exit = event {
                agent_bridge::shutdown_sync();
                whisper_server::shutdown_sync();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speak_always_waits_for_review_and_shortcuts_keep_their_scope() {
        use agent::executor::AgentMode::*;
        for mode in [Drive, DryRun, Guide, TargetApp] {
            assert!(review_voice(true, true, mode));
            assert!(review_voice(true, false, mode));
            assert!(!review_voice(false, false, mode));
            assert_eq!(review_voice(false, true, mode), mode.needs_window());
        }
    }

    #[test]
    fn only_a_bare_stop_or_continue_is_not_a_change() {
        for t in ["Stop.", "Cancel that", "Never mind!"] { assert!(is_stop_command(t), "{t}"); }
        for t in ["Continue.", "Go on"] { assert!(is_continue_command(t), "{t}"); }
        for t in ["Stop at the second result", "Cancel the order and pick blue", "Continue with the red one"] {
            assert!(!is_stop_command(t) && !is_continue_command(t), "{t}");
        }
    }

    #[test]
    fn backup_roundtrips_without_api_key() {
        let mut settings = AppSettings::default();
        settings.byok.api_key = "sk-secret".into();
        settings.pet = "🐱".into();
        let mut backup = BackupData {
            format: BACKUP_FORMAT.into(),
            version: 1,
            exported_at: Utc::now().to_rfc3339(),
            settings,
            vocabulary: vec![],
            app_styles: vec![],
        };
        backup.settings.byok.api_key = String::new();
        let json = serde_json::to_string(&backup).unwrap();
        assert!(!json.contains("sk-secret"));
        let parsed: BackupData = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.format, BACKUP_FORMAT);
        assert_eq!(parsed.settings.pet, "🐱");
        // Older backups without lists still load.
        let minimal = format!(r#"{{"format":"{BACKUP_FORMAT}","version":1,"exportedAt":"x","settings":{{}}}}"#);
        assert!(serde_json::from_str::<BackupData>(&minimal).is_ok());
    }

    #[test]
    fn scratch_commands() {
        assert!(is_scratch_command("Scratch that."));
        assert!(is_scratch_command("  delete that! "));
        assert!(!is_scratch_command("please scratch that idea from the doc"));
    }

    #[test]
    fn release_versions_compare() {
        assert!(newer_release("0.1.0", "v0.2.0"));
        assert!(newer_release("0.1.0", "v0.1.1"));
        assert!(!newer_release("0.1.0", "v0.1.0"));
        assert!(!newer_release("0.2.0", "v0.1.9"));
        assert!(newer_release("0.9.0", "1.0.0-beta"));
        assert!(!newer_release("0.1.0", "nightly"));
    }

    #[test]
    fn pretty_app_names() {
        assert_eq!(pretty_app_name("slack.exe"), "Slack");
        assert_eq!(pretty_app_name("1password.exe"), "1password");
    }

    #[test]
    fn validates_agent_ipc_boundaries() {
        let mut req = AgentRunRequest {
            voice_hwnd: None,
            resume_id: None,
            background: None,
            task: "Open Chrome".into(),
            mode: agent::executor::AgentMode::DryRun,
            provider: ProviderConfig::default(),
            target_hwnd: None,
            max_turns: Some(8),
            safety: None,
        };
        assert!(validate_agent_request(&req).is_ok());

        req.task = "   ".into();
        assert!(validate_agent_request(&req).is_err());

        req.task = "a".repeat(4001);
        assert!(validate_agent_request(&req).is_err());

        req.task = "Open Chrome".into();
        req.max_turns = Some(0);
        assert!(validate_agent_request(&req).is_err());
        req.max_turns = Some(25);
        assert!(validate_agent_request(&req).is_err());
    }

    #[test]
    fn held_shortcut_only_fires_once_per_press() {
        let down = AtomicBool::new(false);
        assert!(shortcut_edge(&down, true));
        assert!(!shortcut_edge(&down, true));
        assert!(shortcut_edge(&down, false));
        assert!(!shortcut_edge(&down, false));
        assert!(shortcut_edge(&down, true));
    }

    #[test]
    fn extracts_primary_vk_from_shortcuts() {
        assert_eq!(shortcut_primary_vk("Alt+Space"), Some(0x20));
        assert_eq!(shortcut_primary_vk("Ctrl+Shift+K"), Some(b'K' as i32));
        assert_eq!(shortcut_primary_vk("Alt+F8"), Some(0x77));
        assert_eq!(shortcut_primary_vk("Ctrl+Alt"), None);
    }
}

