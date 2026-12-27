use crate::agent::capture::CapturedFrame;
use crate::agent::commands::{AgentCommand, MouseBtn};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode {
    /// Plans and draws annotations/companion pointer on screen, executes nothing.
    DryRun,
    /// One read-only instruction for a selected window.
    Guide,
    /// Full live desktop control on Windows with safety gate + killswitch.
    Drive,
    /// Scoped to a specific Windows HWND (capture & UIA locked to target app).
    TargetApp,
}

impl AgentMode {
    pub fn needs_window(self) -> bool {
        matches!(self, Self::Guide | Self::TargetApp)
    }

    pub fn read_only(self) -> bool {
        matches!(self, Self::Guide | Self::DryRun)
    }
}

impl Default for AgentMode {
    fn default() -> Self {
        Self::DryRun
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionOutcome {
    pub executed: bool,
    pub dry_run: bool,
    pub dispatch_ms: u64,
    pub physical_point: Option<(i32, i32)>,
    pub norm_point: Option<(i32, i32)>,
    pub detail: String,
}

/// Apps where Enter sends the message, so typed line breaks must be Shift+Enter.
/// Mail, documents and editors keep a plain Enter. Adapted from Benson (MIT).
pub fn sends_on_enter(app_exe: &str, title: &str) -> bool {
    let exe = app_exe.to_ascii_lowercase();
    let exe = exe.trim_end_matches(".exe");
    if matches!(exe, "slack" | "discord" | "whatsapp" | "whatsapp.root" | "telegram" | "ms-teams" | "teams"
        | "msteams" | "chatgpt" | "claude" | "signal" | "messenger" | "wechat" | "weixin" | "line" | "beeper"
        | "element" | "zoom" | "skype" | "viber") {
        return true;
    }
    let browser = matches!(exe, "chrome" | "msedge" | "firefox" | "brave" | "opera" | "vivaldi" | "arc" | "comet");
    let title = title.to_ascii_lowercase();
    browser && [
        "chatgpt", "claude", "gemini", "perplexity", "copilot", "deepseek", "grok",
        "whatsapp", "slack", "discord", "messenger", "telegram", "microsoft teams", "google chat",
        "instagram", "linkedin messag", "| messages", "messages for web",
    ].iter().any(|cue| title.contains(cue))
}

/// Executes one validated `AgentCommand` on Windows (or simulates it in Dry-Run).
pub fn execute_command(
    cmd: &AgentCommand,
    frame: &CapturedFrame,
    mode: AgentMode,
    norm1000: bool,
    allowed: &dyn Fn() -> bool,
) -> Result<ExecutionOutcome> {
    let t0 = std::time::Instant::now();
    let dry_run = mode.read_only();

    let (physical_point, norm_point) = if let Some((x, y)) = cmd.target_point() {
        let (px, py) = frame.model_to_physical(x, y, norm1000);
        let (nx, ny) = frame.physical_to_norm1000(px, py);
        (Some((px, py)), Some((nx, ny)))
    } else {
        (None, None)
    };

    if dry_run {
        // Small visual beat so the user can see the companion glide in Dry-Run.
        std::thread::sleep(Duration::from_millis(160));
        return Ok(ExecutionOutcome {
            executed: false,
            dry_run: true,
            dispatch_ms: t0.elapsed().as_millis() as u64,
            physical_point,
            norm_point,
            detail: format!("Dry-run preview: {}", cmd.short_label()),
        });
    }

    let check = || -> Result<()> {
        anyhow::ensure!(allowed(), "Interrupted by user input or a focus change");
        Ok(())
    };
    check()?;
    match cmd {
        AgentCommand::Move { x, y } => {
            let (px, py) = frame.model_to_physical(*x, *y, norm1000);
            win_input::smooth_move_to(px, py, frame, allowed)?;
        }
        AgentCommand::Click { x, y, button, clicks } => {
            let (px, py) = frame.model_to_physical(*x, *y, norm1000);
            win_input::smooth_move_to(px, py, frame, allowed)?;
            for i in 0..(*clicks).max(1) {
                check()?;
                win_input::mouse_click(*button)?;
                if i + 1 < *clicks {
                    std::thread::sleep(Duration::from_millis(65));
                }
            }
        }
        AgentCommand::DoubleClick { x, y } => {
            let (px, py) = frame.model_to_physical(*x, *y, norm1000);
            win_input::smooth_move_to(px, py, frame, allowed)?;
            check()?;
            win_input::mouse_click(MouseBtn::Left)?;
            std::thread::sleep(Duration::from_millis(60));
            check()?;
            win_input::mouse_click(MouseBtn::Left)?;
        }
        AgentCommand::Drag { x1, y1, x2, y2 } => {
            let (sx, sy) = frame.model_to_physical(*x1, *y1, norm1000);
            let (ex, ey) = frame.model_to_physical(*x2, *y2, norm1000);
            win_input::smooth_move_to(sx, sy, frame, allowed)?;
            check()?;
            win_input::mouse_down(MouseBtn::Left)?;
            std::thread::sleep(Duration::from_millis(40));
            let moved = win_input::smooth_move_to(ex, ey, frame, allowed);
            std::thread::sleep(Duration::from_millis(40));
            win_input::mouse_up(MouseBtn::Left)?;
            moved?;
        }
        AgentCommand::Scroll { x, y, dx, dy } => {
            let (px, py) = frame.model_to_physical(*x, *y, norm1000);
            win_input::smooth_move_to(px, py, frame, allowed)?;
            check()?;
            win_input::mouse_scroll(*dx, *dy)?;
        }
        AgentCommand::TypeText { text } => {
            win_input::type_unicode(text, sends_on_enter(&frame.app_exe, &frame.window_title), allowed)?;
        }
        AgentCommand::Press { keys } => {
            win_input::press_combo(keys)?;
        }
        AgentCommand::Wait { ms } => {
            std::thread::sleep(Duration::from_millis((*ms).min(10_000)));
        }
        // The run loop watches the screen for this one.
        AgentCommand::WaitFor { .. }
        | AgentCommand::Part { .. }
        | AgentCommand::Inspect { .. }
        | AgentCommand::Say { .. }
        | AgentCommand::Note { .. }
        | AgentCommand::Done { .. } => {}
    }

    Ok(ExecutionOutcome {
        executed: true,
        dry_run: false,
        dispatch_ms: t0.elapsed().as_millis() as u64,
        physical_point,
        norm_point,
        detail: format!("Executed: {}", cmd.short_label()),
    })
}

// SendInput success only means Windows queued the move. A clipped cursor,
// display gap or physical takeover can leave the pointer elsewhere.
fn at_target(x:i32,y:i32,tx:i32,ty:i32)->bool {
    x.abs_diff(tx)<=1 && y.abs_diff(ty)<=1
}

/// Converts Windows physical virtual-desktop coordinates `(px, py)` into
/// `SendInput` `MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK` 0..65535 units.
pub fn physical_to_sendinput_abs(
    px: i32,
    py: i32,
    v_x: i32,
    v_y: i32,
    v_w: i32,
    v_h: i32,
) -> (i32, i32) {
    let w = (v_w - 1).max(1) as f64;
    let h = (v_h - 1).max(1) as f64;
    let nx = (((px - v_x) as f64 / w).clamp(0.0, 1.0) * 65535.0).round() as i32;
    let ny = (((py - v_y) as f64 / h).clamp(0.0, 1.0) * 65535.0).round() as i32;
    (nx, ny)
}

/// Windows Search and browser controls sometimes have no keyboard focus
/// immediately after opening. Wait only for the initial field, never switch
/// fields or replay text. The foreground and cancellation guards stay live.
#[cfg(any(target_os = "windows", test))]
fn initial_focus<T>(
    allowed: &dyn Fn() -> bool,
    mut read: impl FnMut() -> Option<T>,
    mut pause: impl FnMut(),
) -> Result<T> {
    for attempt in 0..=6 {
        anyhow::ensure!(allowed(), "Typing stopped before input. Check the active window.");
        if let Some(field) = read() {
            return Ok(field);
        }
        if attempt < 6 {
            pause();
        }
    }
    Err(anyhow!("No text field has focus. Click the intended field and try again. Nothing was typed."))
}

#[cfg(target_os = "windows")]
mod win_input {
    use super::*;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE,
        KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
        MAPVK_VK_TO_VSC, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
        MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
        MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL,
        MOUSEINPUT, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE,
        VK_F1, VK_F10, VK_F11, VK_F12, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9,
        VK_HOME, VK_INSERT, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_NEXT,
        VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
        VK_SPACE, VK_TAB, VK_UP,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    const OUR_INPUT_TAG: usize = 0x534B_5944; // "SKYD"

    fn is_extended_vk(vk: VIRTUAL_KEY) -> bool {
        matches!(
            vk,
            VK_LWIN
                | VK_RWIN
                | VK_UP
                | VK_DOWN
                | VK_LEFT
                | VK_RIGHT
                | VK_HOME
                | VK_END
                | VK_PRIOR
                | VK_NEXT
                | VK_DELETE
                | VK_INSERT
                | VK_RCONTROL
                | VK_RMENU
        )
    }

    fn key_input(vk: VIRTUAL_KEY, key_up: bool) -> INPUT {
        let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if is_extended_vk(vk) {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if key_up {
            flags |= KEYEVENTF_KEYUP;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: OUR_INPUT_TAG,
                },
            },
        }
    }

    fn send_inputs(inputs: &[INPUT]) -> Result<()> {
        if inputs.is_empty() {
            return Ok(());
        }
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent == 0 {
            return Err(anyhow!(
                "SendInput was blocked (target window may be Administrator-elevated / UIPI)"
            ));
        }
        Ok(())
    }

    fn move_abs(px: i32, py: i32, frame: &CapturedFrame) -> Result<()> {
        let vd = frame.virtual_desktop;
        let (ax, ay) = physical_to_sendinput_abs(px, py, vd.x, vd.y, vd.width, vd.height);
        let inp = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: ax,
                    dy: ay,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    time: 0,
                    dwExtraInfo: OUR_INPUT_TAG,
                },
            },
        };
        send_inputs(&[inp])
    }

    pub fn smooth_move_to(tx: i32, ty: i32, frame: &CapturedFrame, allowed: &dyn Fn()->bool) -> Result<()> {
        let mut cur = POINT::default();
        unsafe { GetCursorPos(&mut cur) }.map_err(|_|anyhow::anyhow!("Cannot locate the Windows pointer"))?;
        if cur.x == tx && cur.y == ty {return Ok(())}
        let distance=cur.x.abs_diff(tx).max(cur.y.abs_diff(ty));
        let steps=distance.div_ceil(80).clamp(1,8);
        for i in 1..=steps {
            anyhow::ensure!(allowed(), "Pointer movement interrupted");
            let t = i as f64 / steps as f64;
            // Ease-out cubic for natural companion glide.
            let ease = 1.0 - (1.0 - t).powi(3);
            let nx = cur.x as f64 + (tx - cur.x) as f64 * ease;
            let ny = cur.y as f64 + (ty - cur.y) as f64 * ease;
            move_abs(nx.round() as i32, ny.round() as i32, frame)?;
            std::thread::sleep(Duration::from_millis(12));
        }
        let mut actual = POINT::default();
        unsafe { GetCursorPos(&mut actual) }.map_err(|_|anyhow::anyhow!("Cannot verify the Windows pointer"))?;
        anyhow::ensure!(allowed() && at_target(actual.x,actual.y,tx,ty),
            "Pointer did not reach the target. Check the window before retrying.");
        Ok(())
    }

    pub fn mouse_down(btn: MouseBtn) -> Result<()> {
        let flag = match btn {
            MouseBtn::Left => MOUSEEVENTF_LEFTDOWN,
            MouseBtn::Right => MOUSEEVENTF_RIGHTDOWN,
            MouseBtn::Middle => MOUSEEVENTF_MIDDLEDOWN,
        };
        send_inputs(&[INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flag,
                    dwExtraInfo: OUR_INPUT_TAG,
                    ..Default::default()
                },
            },
        }])
    }

    pub fn mouse_up(btn: MouseBtn) -> Result<()> {
        let flag = match btn {
            MouseBtn::Left => MOUSEEVENTF_LEFTUP,
            MouseBtn::Right => MOUSEEVENTF_RIGHTUP,
            MouseBtn::Middle => MOUSEEVENTF_MIDDLEUP,
        };
        send_inputs(&[INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flag,
                    dwExtraInfo: OUR_INPUT_TAG,
                    ..Default::default()
                },
            },
        }])
    }

    pub fn mouse_click(btn: MouseBtn) -> Result<()> {
        mouse_down(btn)?;
        std::thread::sleep(Duration::from_millis(20));
        mouse_up(btn)
    }

    pub fn mouse_scroll(dx: i32, dy: i32) -> Result<()> {
        // Freefall convention: dy > 0 scrolls down; Win32 WHEEL_DELTA negative scrolls down.
        if dy != 0 {
            let notches = ((dy as f64 / 120.0).round() as i32).clamp(-15, 15);
            let delta = if notches == 0 {
                if dy > 0 { -120 } else { 120 }
            } else {
                -notches * 120
            };
            send_inputs(&[INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        mouseData: delta as u32,
                        dwFlags: MOUSEEVENTF_WHEEL,
                        ..Default::default()
                    },
                },
            }])?;
        }
        if dx != 0 {
            let delta = (dx.clamp(-1200, 1200)) as u32;
            send_inputs(&[INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        mouseData: delta,
                        dwFlags: MOUSEEVENTF_HWHEEL,
                        ..Default::default()
                    },
                },
            }])?;
        }
        Ok(())
    }

    /// Characters per SendInput batch while typing, and the pause after each batch.
    const TYPE_BATCH_CHARS: usize = 6;
    const TYPE_BATCH_PAUSE_MS: u64 = 12;

    fn unicode_key(unit: u16, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE },
                    time: 0,
                    dwExtraInfo: OUR_INPUT_TAG,
                },
            },
        }
    }

    pub fn type_unicode(text: &str, shift_enter: bool, allowed: &dyn Fn() -> bool) -> Result<()> {
        use windows::Win32::UI::WindowsAndMessaging::{GetGUIThreadInfo, GUITHREADINFO};
        let focus = || {
            let mut info = GUITHREADINFO::default();
            info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            unsafe { GetGUIThreadInfo(0, &mut info) }.ok()?;
            (!info.hwndFocus.0.is_null()).then_some(info.hwndFocus)
        };
        // Browsers may keep the same HWND across two different text fields.
        // Compare UI Automation identities without reading field values.
        use windows::Win32::{System::Com::{CoInitializeEx,CoUninitialize,CoCreateInstance,CLSCTX_INPROC_SERVER,COINIT_MULTITHREADED},
            UI::Accessibility::{CUIAutomation,IUIAutomation}};
        struct ComScope(bool);
        impl Drop for ComScope {
            fn drop(&mut self) { if self.0 { unsafe { CoUninitialize() } } }
        }
        let _com=ComScope(unsafe { CoInitializeEx(None,COINIT_MULTITHREADED) }.is_ok());
        let initial = initial_focus(allowed, focus, || std::thread::sleep(Duration::from_millis(25)))?;
        let uia:IUIAutomation=unsafe { CoCreateInstance(&CUIAutomation,None,CLSCTX_INPROC_SERVER) }?;
        let original = unsafe { uia.GetFocusedElement() }
            .map_err(|_| anyhow!("Windows could not identify the focused field. Nothing was typed."))?;
        let check_field = || -> Result<()> {
            let current = unsafe { uia.GetFocusedElement() }
                .map_err(|_| anyhow!("Windows lost track of the focused field."))?;
            let password = unsafe { current.CurrentIsPassword() }
                .map_err(|_| anyhow!("Windows could not verify the field type."))?;
            anyhow::ensure!(!password.as_bool(), "Password fields are protected.");
            let same = unsafe { uia.CompareElements(&original, &current) }
                .map_err(|_| anyhow!("Windows could not verify the original field."))?;
            anyhow::ensure!(same.as_bool() && focus() == Some(initial), "The focused field changed.");
            anyhow::ensure!(allowed(), "Input stopped or the active window changed.");
            Ok(())
        };
        // Characters go out in small batches. The focus and field checks run before
        // every batch instead of every character: those are cross-process UI Automation
        // calls and made long text crawl in browsers. A short pause between batches
        // still keeps Notepad and RichEdit from dropping characters.
        let chars: Vec<char> = text.chars().collect();
        let mut sent = 0usize;
        while sent < chars.len() {
            if let Err(reason) = check_field() {
                if sent == 0 {
                    return Err(anyhow!("{reason} Nothing was typed. Check the intended field."));
                }
                return Err(anyhow!("{reason} {sent} characters sent. Review the text before continuing."));
            }
            let ch = chars[sent];
            if ch == '\n' && shift_enter && sent + 1 < chars.len() {
                // Chat apps send on Enter: a line break inside a message is Shift+Enter,
                // so a message is never sent half-written. A final newline still sends.
                send_inputs(&[key_input(VK_SHIFT, false), key_input(VK_RETURN, false),
                    key_input(VK_RETURN, true), key_input(VK_SHIFT, true)])?;
                sent += 1;
                std::thread::sleep(Duration::from_millis(TYPE_BATCH_PAUSE_MS));
                continue;
            }
            if ch == '\n' || ch == '\t' {
                press_vk(if ch == '\n' { VK_RETURN } else { VK_TAB })?;
                sent += 1;
                std::thread::sleep(Duration::from_millis(TYPE_BATCH_PAUSE_MS));
                continue;
            }
            let mut batch: Vec<INPUT> = Vec::with_capacity(TYPE_BATCH_CHARS * 4);
            let mut taken = 0usize;
            while taken < TYPE_BATCH_CHARS && sent + taken < chars.len() {
                let c = chars[sent + taken];
                if c == '\n' || c == '\t' { break; }
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf).iter().copied() {
                    batch.push(unicode_key(unit, false));
                    batch.push(unicode_key(unit, true));
                }
                taken += 1;
            }
            send_inputs(&batch)?;
            sent += taken;
            std::thread::sleep(Duration::from_millis(TYPE_BATCH_PAUSE_MS));
        }
        Ok(())
    }

    fn press_vk(vk: VIRTUAL_KEY) -> Result<()> {
        send_inputs(&[key_input(vk, false), key_input(vk, true)])
    }

    pub fn press_combo(keys: &[String]) -> Result<()> {
        let mut vks = Vec::with_capacity(keys.len());
        for k in keys {
            vks.push(
                key_name_to_vk(k).ok_or_else(|| anyhow!("Unsupported Windows key '{k}'"))?,
            );
        }
        let mut seq = Vec::with_capacity(vks.len() * 2);
        for &vk in &vks {
            seq.push(key_input(vk, false));
        }
        for &vk in vks.iter().rev() {
            seq.push(key_input(vk, true));
        }
        send_inputs(&seq)
    }

    /// Safely releases any stuck keyboard modifiers or mouse buttons on emergency stop.
    pub fn release_all_modifiers_and_buttons() {
        let modifiers = [
            VK_LSHIFT,
            VK_RSHIFT,
            VK_SHIFT,
            VK_LCONTROL,
            VK_RCONTROL,
            VK_CONTROL,
            VK_LMENU,
            VK_RMENU,
            VK_MENU,
            VK_LWIN,
            VK_RWIN,
        ];
        let mut release = Vec::new();
        for vk in modifiers {
            if unsafe { GetAsyncKeyState(vk.0 as i32) } < 0 {
                release.push(key_input(vk, true));
            }
        }
        for flag in [MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_MIDDLEUP] {
            release.push(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: flag,
                        dwExtraInfo: OUR_INPUT_TAG,
                        ..Default::default()
                    },
                },
            });
        }
        if !release.is_empty() {
            let _ = send_inputs(&release);
        }
    }

    fn key_name_to_vk(k: &str) -> Option<VIRTUAL_KEY> {
        let vk = match k {
            "ctrl" => VK_CONTROL,
            "alt" => VK_MENU,
            "shift" => VK_SHIFT,
            "win" => VK_LWIN,
            "enter" => VK_RETURN,
            "tab" => VK_TAB,
            "escape" => VK_ESCAPE,
            "backspace" => VK_BACK,
            "delete" => VK_DELETE,
            "space" => VK_SPACE,
            "up" => VK_UP,
            "down" => VK_DOWN,
            "left" => VK_LEFT,
            "right" => VK_RIGHT,
            "home" => VK_HOME,
            "end" => VK_END,
            "pageup" => VK_PRIOR,
            "pagedown" => VK_NEXT,
            "f1" => VK_F1,
            "f2" => VK_F2,
            "f3" => VK_F3,
            "f4" => VK_F4,
            "f5" => VK_F5,
            "f6" => VK_F6,
            "f7" => VK_F7,
            "f8" => VK_F8,
            "f9" => VK_F9,
            "f10" => VK_F10,
            "f11" => VK_F11,
            "f12" => VK_F12,
            s if s.len() == 1 => {
                let b = s.as_bytes()[0].to_ascii_uppercase();
                if b.is_ascii_alphanumeric() {
                    VIRTUAL_KEY(b as u16)
                } else {
                    match b {
                        b'/' => VIRTUAL_KEY(0xBF),
                        b'.' => VIRTUAL_KEY(0xBE),
                        b',' => VIRTUAL_KEY(0xBC),
                        b'-' => VIRTUAL_KEY(0xBD),
                        b'=' => VIRTUAL_KEY(0xBB),
                        b'[' => VIRTUAL_KEY(0xDB),
                        b']' => VIRTUAL_KEY(0xDD),
                        b';' => VIRTUAL_KEY(0xBA),
                        _ => return None,
                    }
                }
            }
            _ => return None,
        };
        Some(vk)
    }
}

#[cfg(not(target_os = "windows"))]
mod win_input {
    use super::*;
    pub fn smooth_move_to(_tx: i32, _ty: i32, _frame: &CapturedFrame, _: &dyn Fn()->bool) -> Result<()> { Ok(()) }
    pub fn mouse_down(_btn: MouseBtn) -> Result<()> { Ok(()) }
    pub fn mouse_up(_btn: MouseBtn) -> Result<()> { Ok(()) }
    pub fn mouse_click(_btn: MouseBtn) -> Result<()> { Ok(()) }
    pub fn mouse_scroll(_dx: i32, _dy: i32) -> Result<()> { Ok(()) }
    pub fn type_unicode(_text: &str, _shift_enter: bool, _allowed: &dyn Fn() -> bool) -> Result<()> { Ok(()) }
    pub fn press_combo(_keys: &[String]) -> Result<()> { Ok(()) }
    pub fn release_all_modifiers_and_buttons() {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn focus_wait_is_bounded_and_never_follows_an_interruption() {
        use std::cell::Cell;
        let waits = Cell::new(0);
        let pause = || waits.set(waits.get() + 1);
        assert_eq!(initial_focus(&|| true, || Some(1), pause).unwrap(), 1);
        assert_eq!(waits.get(), 0);
        assert_eq!(initial_focus(&|| true, || (waits.get() == 2).then_some(7), pause).unwrap(), 7);
        assert!(initial_focus(&|| waits.get() == 2, || None::<i32>, pause).is_err());
        assert_eq!(waits.get(), 3);
        waits.set(0);
        assert!(initial_focus(&|| true, || None::<i32>, pause).is_err());
        assert_eq!(waits.get(), 6);
    }

    #[test]
    fn chat_apps_get_shift_enter_newlines() {
        use super::sends_on_enter;
        assert!(sends_on_enter("slack.exe", "general - Slack"));
        assert!(sends_on_enter("Discord.exe", "Discord"));
        assert!(sends_on_enter("chrome.exe", "ChatGPT - Google Chrome"));
        assert!(sends_on_enter("msedge.exe", "(3) WhatsApp - Microsoft Edge"));
        assert!(!sends_on_enter("notepad.exe", "notes.txt - Notepad"));
        assert!(!sends_on_enter("outlook.exe", "Inbox - Outlook"));
        assert!(!sends_on_enter("chrome.exe", "Inbox (3) - Gmail - Google Chrome"));
        assert!(!sends_on_enter("winword.exe", "Document1 - Word"));
    }

    use super::*;

    #[test]
    fn reject_clipped_or_displaced_cursor() {
        assert!(at_target(-1920,200,-1919,201));
        assert!(!at_target(0,200,-1920,200));
        assert!(!at_target(400,300,400,302));
    }

    #[test]
    fn maps_negative_virtual_desktop_coords_to_sendinput_range() {
        let (x, y) = physical_to_sendinput_abs(-1920, 0, -1920, 0, 3840, 1080);
        assert_eq!((x, y), (0, 0));

        let (mx, my) = physical_to_sendinput_abs(0, 540, -1920, 0, 3840, 1080);
        assert!((mx - 32776).abs() <= 20);
        assert!((my - 32798).abs() <= 40);
    }
}

pub fn release_all_modifiers_and_buttons() {
    win_input::release_all_modifiers_and_buttons();
}

pub(crate) fn scroll_active(dy: i32) -> Result<()> {
    win_input::mouse_scroll(0, dy)
}

pub(crate) fn press_local_combo(keys: &[String]) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        };
        for modifier in [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN] {
            if unsafe { GetAsyncKeyState(modifier.0 as i32) } < 0 {
                anyhow::bail!("Release modifier keys before running shortcut");
            }
        }
    }
    win_input::press_combo(keys)
}

// Navigation is already validated and has no coordinates. Avoid a screen grab and UIA walk.
pub(crate) fn navigate(key: &str) -> Result<()> {
    if !matches!(key, "ctrl+tab" | "ctrl+shift+tab" | "ctrl+l" | "ctrl+f" | "ctrl+=" | "ctrl+-" | "ctrl+0" | "left" | "right" | "up" | "down" | "pageup" | "pagedown" | "home" | "end") {
        anyhow::bail!("Unsupported navigation key");
    }
    let keys: Vec<String> = key.split('+').map(str::to_owned).collect();
    press_local_combo(&keys)
}

#[test]
fn guide_requires_a_window_and_never_dispatches_input() {
    let mode: AgentMode = serde_json::from_str("\"guide\"").unwrap();
    assert!(mode.needs_window() && mode.read_only());
    assert!(!AgentMode::Drive.read_only());
    assert!(!AgentMode::TargetApp.read_only());
}
