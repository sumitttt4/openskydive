use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Shared global killswitch and user-interruption state driven by Win32
/// low-level keyboard and mouse hooks (`WH_KEYBOARD_LL` / `WH_MOUSE_LL`).
///
/// - Pressing `Esc` twice within 850ms triggers `killed = true` immediately.
/// - Moving the physical mouse or pressing a physical key while `armed == true`
///   (Drive mode running) sets `user_interrupted = true` so the agent pauses.
/// - OpenSkydive's own injected events are tagged with `LLKHF_INJECTED` /
///   `LLMHF_INJECTED` by Windows and are ignored by these hooks.
#[derive(Debug)]
pub struct KillswitchState {
    pub armed: AtomicBool,
    pub killed: AtomicBool,
    pub user_interrupted: AtomicBool,
    last_esc_ms: AtomicU64,
    last_mouse_x: std::sync::atomic::AtomicI32,
    last_mouse_y: std::sync::atomic::AtomicI32,
}

impl KillswitchState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            armed: AtomicBool::new(false),
            killed: AtomicBool::new(false),
            user_interrupted: AtomicBool::new(false),
            last_esc_ms: AtomicU64::new(0),
            last_mouse_x: std::sync::atomic::AtomicI32::new(i32::MIN),
            last_mouse_y: std::sync::atomic::AtomicI32::new(i32::MIN),
        })
    }

    pub fn arm_for_run(&self, watch_user_input: bool) {
        self.killed.store(false, Ordering::SeqCst);
        self.user_interrupted.store(false, Ordering::SeqCst);
        self.last_mouse_x.store(i32::MIN, Ordering::SeqCst);
        self.last_mouse_y.store(i32::MIN, Ordering::SeqCst);
        self.armed.store(watch_user_input, Ordering::SeqCst);
    }

    pub fn disarm(&self) {
        self.armed.store(false, Ordering::SeqCst);
    }

    pub fn trigger_kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
        self.armed.store(false, Ordering::SeqCst);
    }

    pub fn clear_pause(&self) {
        self.user_interrupted.store(false, Ordering::SeqCst);
        self.last_mouse_x.store(i32::MIN, Ordering::SeqCst);
        self.last_mouse_y.store(i32::MIN, Ordering::SeqCst);
    }

    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }

    pub fn is_user_interrupted(&self) -> bool {
        self.user_interrupted.load(Ordering::SeqCst)
    }

    fn record_escape_press(&self, now: u64) -> bool {
        let prev = self.last_esc_ms.swap(now, Ordering::SeqCst);
        if prev > 0 && now.saturating_sub(prev) <= 850 {
            self.trigger_kill();
            true
        } else {
            false
        }
    }

    fn record_physical_mouse(&self, x: i32, y: i32, is_click: bool) {
        if !self.armed.load(Ordering::Relaxed) {
            return;
        }
        if is_click {
            self.user_interrupted.store(true, Ordering::SeqCst);
            return;
        }
        let px = self.last_mouse_x.load(Ordering::Relaxed);
        let py = self.last_mouse_y.load(Ordering::Relaxed);
        if px == i32::MIN {
            self.last_mouse_x.store(x, Ordering::Relaxed);
            self.last_mouse_y.store(y, Ordering::Relaxed);
            return;
        }
        let dist = (x - px).abs() + (y - py).abs();
        if dist >= 36 {
            self.user_interrupted.store(true, Ordering::SeqCst);
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(target_os = "windows")]
mod win_hooks {
    use super::*;
    use once_cell::sync::OnceCell;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
        KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL,
        WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
    };

    const LLMHF_INJECTED_FLAG: u32 = 0x0000_0001;
    static GLOBAL_STATE: OnceCell<Arc<KillswitchState>> = OnceCell::new();

    unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let msg = wparam.0 as u32;
            if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
                let injected = (info.flags.0 & LLKHF_INJECTED.0) != 0;
                if !injected {
                    if let Some(state) = GLOBAL_STATE.get() {
                        if info.vkCode == VK_ESCAPE.0 as u32 {
                            state.record_escape_press(now_ms());
                        } else if state.armed.load(Ordering::Relaxed) {
                            state.user_interrupted.store(true, Ordering::SeqCst);
                        }
                    }
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let msg = wparam.0 as u32;
            if msg == WM_MOUSEMOVE || msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN {
                let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                let injected = (info.flags & LLMHF_INJECTED_FLAG) != 0;
                if !injected {
                    if let Some(state) = GLOBAL_STATE.get() {
                        let is_click = msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN;
                        state.record_physical_mouse(info.pt.x, info.pt.y, is_click);
                    }
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    /// Starts the dedicated Win32 hook message-loop thread once for the lifetime
    /// of the application.
    pub fn start_global_hooks(state: Arc<KillswitchState>) {
        if GLOBAL_STATE.set(state).is_err() {
            return;
        }
        std::thread::Builder::new()
            .name("openskydive-win32-hooks".into())
            .spawn(|| unsafe {
                let _kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), None, 0);
                let _ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0);
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            })
            .ok();
    }
}

#[cfg(not(target_os = "windows"))]
mod win_hooks {
    use super::*;
    pub fn start_global_hooks(_state: Arc<KillswitchState>) {}
}

pub use win_hooks::start_global_hooks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_escape_triggers_killswitch() {
        let ks = KillswitchState::new();
        assert!(!ks.record_escape_press(1000));
        assert!(!ks.is_killed());
        // Too slow (> 850ms)
        assert!(!ks.record_escape_press(2000));
        assert!(!ks.is_killed());
        // Within 850ms -> kill!
        assert!(ks.record_escape_press(2400));
        assert!(ks.is_killed());
    }

    #[test]
    fn physical_mouse_movement_pauses_only_when_armed() {
        let ks = KillswitchState::new();
        ks.record_physical_mouse(100, 100, false);
        ks.record_physical_mouse(300, 300, false);
        assert!(!ks.is_user_interrupted());

        ks.arm_for_run(true);
        ks.record_physical_mouse(100, 100, false);
        ks.record_physical_mouse(110, 110, false);
        assert!(!ks.is_user_interrupted());
        ks.record_physical_mouse(200, 200, false);
        assert!(ks.is_user_interrupted());
    }
}
