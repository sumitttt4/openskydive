use anyhow::{anyhow, Result};
use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppToneStyle {
    VeryCasual,
    Casual,
    Work,
    Email,
}

impl Default for AppToneStyle {
    fn default() -> Self {
        Self::Work
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStyleRule {
    pub app_exe: String,
    pub display_name: String,
    pub style: AppToneStyle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundContext {
    pub exe_name: String,
    pub style: AppToneStyle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InjectionOutcome {
    Pasted,
    CopiedFallback { reason: String },
}

/// Default Windows app-to-tone mapping rules.
pub fn default_app_style_rules() -> Vec<AppStyleRule> {
    vec![
        AppStyleRule {
            app_exe: "whatsapp.exe".into(),
            display_name: "WhatsApp".into(),
            style: AppToneStyle::VeryCasual,
        },
        AppStyleRule {
            app_exe: "discord.exe".into(),
            display_name: "Discord".into(),
            style: AppToneStyle::VeryCasual,
        },
        AppStyleRule {
            app_exe: "telegram.exe".into(),
            display_name: "Telegram".into(),
            style: AppToneStyle::VeryCasual,
        },
        AppStyleRule {
            app_exe: "slack.exe".into(),
            display_name: "Slack".into(),
            style: AppToneStyle::Casual,
        },
        AppStyleRule {
            app_exe: "ms-teams.exe".into(),
            display_name: "Microsoft Teams".into(),
            style: AppToneStyle::Casual,
        },
        AppStyleRule {
            app_exe: "code.exe".into(),
            display_name: "VS Code".into(),
            style: AppToneStyle::Work,
        },
        AppStyleRule {
            app_exe: "cursor.exe".into(),
            display_name: "Cursor".into(),
            style: AppToneStyle::Work,
        },
        AppStyleRule {
            app_exe: "notion.exe".into(),
            display_name: "Notion".into(),
            style: AppToneStyle::Work,
        },
        AppStyleRule {
            app_exe: "outlook.exe".into(),
            display_name: "Outlook".into(),
            style: AppToneStyle::Email,
        },
        AppStyleRule {
            app_exe: "olk.exe".into(),
            display_name: "Outlook (New)".into(),
            style: AppToneStyle::Email,
        },
        AppStyleRule {
            app_exe: "thunderbird.exe".into(),
            display_name: "Thunderbird".into(),
            style: AppToneStyle::Email,
        },
    ]
}

/// Detects the active foreground process `.exe` name on Windows using
/// Win32 `GetForegroundWindow` + `QueryFullProcessImageNameW`.
pub fn detect_foreground_exe() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::path::Path;
        use windows::core::PWSTR;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };

        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return None;
            }

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return None;
            }

            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = vec![0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(handle);

            if !ok || len == 0 {
                return None;
            }

            let full_path = String::from_utf16_lossy(&buf[..len as usize]);
            let file_name = Path::new(&full_path)
                .file_name()?
                .to_string_lossy()
                .to_lowercase();
            Some(file_name)
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Resolves the tone style for the active foreground `.exe` against user rules.
pub fn resolve_foreground_context(rules: &[AppStyleRule]) -> ForegroundContext {
    let exe_name = detect_foreground_exe().unwrap_or_else(|| "unknown.exe".to_string());
    let map: HashMap<String, AppToneStyle> = rules
        .iter()
        .map(|r| (r.app_exe.to_lowercase(), r.style))
        .collect();

    let style = map
        .get(&exe_name.to_lowercase())
        .copied()
        .unwrap_or(AppToneStyle::Work);

    ForegroundContext { exe_name, style }
}

/// Writes text to the system clipboard directly (used by "Use Original" restore button).
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut clipboard = Clipboard::new().map_err(|e| anyhow!("Clipboard unavailable: {e}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| anyhow!("Failed to write clipboard: {e}"))?;
    Ok(())
}

/// How long to wait after Ctrl+V before restoring the user's previous clipboard.
/// Electron/Chromium apps (Slack, Teams, VS Code, Discord) read the clipboard asynchronously;
/// restoring after only 150ms regularly made them paste the *old* clipboard instead.
const CLIPBOARD_RESTORE_DELAY_MS: u64 = 450;

/// Maximum time to wait for the user to let go of hotkey modifiers before pasting.
const MODIFIER_RELEASE_TIMEOUT_MS: u64 = 1200;

/// Backs up existing clipboard text via `arboard`, writes the cleaned transcript, waits until
/// hotkey modifiers (Alt/Ctrl/Shift/Win) are physically released, simulates `Ctrl + V` via
/// `enigo`, and restores the original clipboard afterwards.
/// If input injection fails or is blocked (e.g. elevated admin window), keeps transcript in
/// the clipboard and returns `InjectionOutcome::CopiedFallback`.
/// How text gets into the focused app.
#[derive(Debug, Clone, Copy, Default)]
pub struct InjectOptions {
    pub restore_clipboard: bool,
    /// Type key by key instead of pasting (for apps that block Ctrl+V).
    pub type_text: bool,
    /// Press Enter afterwards (send the message in chat apps).
    pub press_enter: bool,
}

pub fn inject_text(text: &str, restore_clipboard: bool) -> InjectionOutcome {
    inject_text_with(
        text,
        InjectOptions {
            restore_clipboard,
            ..Default::default()
        },
    )
}

/// Pastes (or types) `text` into the foreground app according to `opts`.
pub fn inject_text_with(text: &str, opts: InjectOptions) -> InjectionOutcome {
    // Windows blocks simulated input from a normal app into an elevated one (UIPI), so the
    // paste would vanish silently. Say so instead and leave the text on the clipboard.
    if foreground_blocks_input() {
        let _ = copy_to_clipboard(text);
        return InjectionOutcome::CopiedFallback {
            reason: "This app runs as administrator, so Windows blocks pasting into it. Your text is copied: press Ctrl+V.".into(),
        };
    }
    if opts.type_text {
        wait_for_modifiers_released(Duration::from_millis(MODIFIER_RELEASE_TIMEOUT_MS));
        std::thread::sleep(Duration::from_millis(30));
        let typed = Enigo::new(&Settings::default())
            .map_err(|e| anyhow!("Enigo input driver unavailable: {e}"))
            .and_then(|mut enigo| enigo.text(text).map_err(|e| anyhow!("Typing failed: {e}")));
        if let Err(err) = typed {
            let _ = copy_to_clipboard(text);
            return InjectionOutcome::CopiedFallback {
                reason: format!("Couldn't type the text ({err}). It's in your clipboard."),
            };
        }
        if opts.press_enter {
            press_enter();
        }
        return InjectionOutcome::Pasted;
    }

    let outcome = paste_via_clipboard(text, opts.restore_clipboard);
    if opts.press_enter && matches!(outcome, InjectionOutcome::Pasted) {
        press_enter();
    }
    outcome
}

/// Number of Backspace presses that remove `text` in a typical editor: one per character,
/// except emoji variation selectors and ZWJ-joined parts, which delete with their base.
pub fn backspaces_for(text: &str) -> usize {
    let mut count = 0;
    let mut joined = false;
    for c in text.chars() {
        match c {
            '\u{FE0F}' | '\u{FE0E}' => {}
            '\u{200D}' => joined = true,
            '\r' => {}
            _ if joined => joined = false,
            _ => count += 1,
        }
    }
    count
}

/// Presses Backspace `n` times (used by "scratch that").
pub fn delete_backwards(n: usize) -> Result<()> {
    wait_for_modifiers_released(Duration::from_millis(MODIFIER_RELEASE_TIMEOUT_MS));
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| anyhow!("Enigo input driver unavailable: {e}"))?;
    for _ in 0..n.min(4000) {
        enigo.key(Key::Backspace, Direction::Click).map_err(|e| anyhow!("Backspace failed: {e}"))?;
    }
    Ok(())
}

/// True when the foreground window belongs to an elevated process and we are not elevated.
pub fn foreground_blocks_input() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
        use windows::Win32::System::Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

        unsafe fn elevated(process: HANDLE) -> Option<bool> {
            let mut token = HANDLE::default();
            OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
            let mut info = TOKEN_ELEVATION::default();
            let mut len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut info as *mut _ as *mut core::ffi::c_void),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(token);
            ok.then_some(info.TokenIsElevated != 0)
        }

        unsafe {
            if elevated(GetCurrentProcess()).unwrap_or(false) {
                return false; // we're elevated too: input goes through
            }
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return false;
            }
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let result = elevated(process);
            let _ = CloseHandle(process);
            // Unknown: don't block the paste on a guess.
            result.unwrap_or(false)
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

fn press_enter() {
    // Let the app finish handling the paste before sending.
    std::thread::sleep(Duration::from_millis(60));
    if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
        let _ = enigo.key(Key::Return, Direction::Click);
    }
}

fn paste_via_clipboard(text: &str, restore_clipboard: bool) -> InjectionOutcome {
    let mut clipboard = match Clipboard::new() {
        Ok(c) => c,
        Err(err) => {
            return InjectionOutcome::CopiedFallback {
                reason: format!("Clipboard unavailable: {err}"),
            };
        }
    };

    let previous_text = clipboard.get_text().ok();

    if let Err(err) = clipboard.set_text(text.to_string()) {
        return InjectionOutcome::CopiedFallback {
            reason: format!("Failed to write transcript to clipboard: {err}"),
        };
    }

    // In Hold-to-Talk mode the user usually releases Space before Alt. Pasting while Alt is
    // still down sends Ctrl+Alt+V (AltGr / "paste special") instead of Ctrl+V.
    wait_for_modifiers_released(Duration::from_millis(MODIFIER_RELEASE_TIMEOUT_MS));

    // Give clipboard listeners and the target app a moment to observe the new contents
    std::thread::sleep(Duration::from_millis(30));

    let paste_res = simulate_ctrl_v();
    if let Err(err) = paste_res {
        // Leave transcript in clipboard so the user can manually Ctrl+V
        return InjectionOutcome::CopiedFallback {
            reason: format!("Auto-paste blocked or failed ({err}). Transcript kept in clipboard."),
        };
    }

    if restore_clipboard {
        std::thread::sleep(Duration::from_millis(CLIPBOARD_RESTORE_DELAY_MS));
        if let Some(prev) = previous_text {
            // Only restore if nothing else replaced the clipboard in the meantime
            if clipboard.get_text().ok().as_deref() == Some(text) {
                let _ = clipboard.set_text(prev);
            }
        }
    }

    InjectionOutcome::Pasted
}

/// Polls the physical keyboard state until Alt, Ctrl, Shift and both Win keys are up
/// (or the timeout elapses). No-op on non-Windows targets.
pub fn wait_for_modifiers_released(timeout: Duration) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        };
        let started = std::time::Instant::now();
        loop {
            let any_down = [VK_MENU, VK_CONTROL, VK_SHIFT, VK_LWIN, VK_RWIN]
                .iter()
                .any(|vk| unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 });
            if !any_down || started.elapsed() >= timeout {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = timeout;
    }
}

/// When a global hotkey containing Alt fires, Windows swallows the non-modifier key, so the
/// foreground app later sees a lone Alt press/release and activates its menu bar (which then
/// eats the simulated Ctrl+V). Tapping an unassigned virtual key (0xE8, the same "menu mask"
/// trick AutoHotkey uses) while Alt is held cancels that menu activation.
pub fn suppress_alt_menu_activation() {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};
        let alt_down = unsafe { (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
        if !alt_down {
            return;
        }
        if let Ok(mut enigo) = Enigo::new(&Settings::default()) {
            let _ = enigo.key(Key::Other(0xE8), Direction::Click);
        }
    }
}

fn simulate_ctrl_v() -> Result<()> {
    let mut enigo = Enigo::new(&Settings::default())
        .map_err(|e| anyhow!("Enigo input driver unavailable: {e}"))?;

    enigo
        .key(Key::Control, Direction::Press)
        .map_err(|e| anyhow!("Ctrl press failed: {e}"))?;
    // Use the virtual-key code for V (0x56) on Windows so non-QWERTY layouts still paste.
    #[cfg(target_os = "windows")]
    let v_key = Key::Other(0x56);
    #[cfg(not(target_os = "windows"))]
    let v_key = Key::Unicode('v');
    let click = enigo.key(v_key, Direction::Click);
    // Always release Ctrl, even if the V click failed, so the key never gets stuck down.
    let release = enigo.key(Key::Control, Direction::Release);
    click.map_err(|e| anyhow!("V click failed: {e}"))?;
    release.map_err(|e| anyhow!("Ctrl release failed: {e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn backspace_counts_follow_what_editors_delete() {
        assert_eq!(super::backspaces_for("Hi there "), 9);
        assert_eq!(super::backspaces_for("Love it ❤️"), 9);
        assert_eq!(super::backspaces_for("a\r\nb"), 3);
        assert_eq!(super::backspaces_for("👩‍💻 ok"), 4);
    }

    use super::*;

    #[test]
    fn default_rules_cover_major_apps() {
        let rules = default_app_style_rules();
        assert!(rules
            .iter()
            .any(|r| r.app_exe == "whatsapp.exe" && r.style == AppToneStyle::VeryCasual));
        assert!(rules
            .iter()
            .any(|r| r.app_exe == "slack.exe" && r.style == AppToneStyle::Casual));
        assert!(rules
            .iter()
            .any(|r| r.app_exe == "outlook.exe" && r.style == AppToneStyle::Email));
    }
}
