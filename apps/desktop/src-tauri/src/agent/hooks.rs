use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Shared global killswitch and user-interruption state driven by Win32
/// low-level keyboard and mouse hooks (`WH_KEYBOARD_LL` / `WH_MOUSE_LL`).
///
/// Hooks are installed only while an agent run or Live session is active and
/// are unhooked as soon as the session ends so idle processes hold no hooks.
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
    interrupt_source: std::sync::atomic::AtomicU8,
    live_active: AtomicBool,
    last_esc_ms: AtomicU64,
    motion_start_ms: AtomicU64,
    motion_grace_until_ms: AtomicU64,
    last_mouse_x: std::sync::atomic::AtomicI32,
    last_mouse_y: std::sync::atomic::AtomicI32,
}

impl KillswitchState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            armed: AtomicBool::new(false),
            killed: AtomicBool::new(false),
            user_interrupted: AtomicBool::new(false),
            interrupt_source: std::sync::atomic::AtomicU8::new(0),
            live_active: AtomicBool::new(false),
            last_esc_ms: AtomicU64::new(0),
            motion_start_ms: AtomicU64::new(0),
            motion_grace_until_ms: AtomicU64::new(0),
            last_mouse_x: std::sync::atomic::AtomicI32::new(i32::MIN),
            last_mouse_y: std::sync::atomic::AtomicI32::new(i32::MIN),
        })
    }

    pub fn arm_for_run(&self, watch_user_input: bool) {
        self.arm_with_target(watch_user_input, false);
    }

    pub fn arm_with_target(&self, watch_user_input: bool, waiting_for_focus: bool) {
        self.killed.store(false, Ordering::SeqCst);
        self.interrupt_source.store(0, Ordering::SeqCst);
        self.user_interrupted.store(false, Ordering::SeqCst);
        self.last_mouse_x.store(i32::MIN, Ordering::SeqCst);
        self.last_mouse_y.store(i32::MIN, Ordering::SeqCst);
        self.armed.store(watch_user_input, Ordering::SeqCst);
        // Install the mouse hook before target selection, but let the user
        // move to that window until the runner arms interruption detection.
        win_hooks::enable_hooks(watch_user_input || waiting_for_focus);
    }

    pub fn arm_for_live(&self) {
        self.live_active.store(true, Ordering::SeqCst);
        self.arm_for_run(false);
    }

    pub fn disarm(&self) {
        self.armed.store(false, Ordering::SeqCst);
        if self.live_active.load(Ordering::SeqCst) && !self.killed.load(Ordering::SeqCst) {
            win_hooks::enable_hooks(false);
        } else {
            win_hooks::disable_hooks();
        }
    }

    pub fn disarm_live(&self) {
        self.live_active.store(false, Ordering::SeqCst);
        self.disarm();
    }

    pub fn trigger_kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
        self.armed.store(false, Ordering::SeqCst);
        self.live_active.store(false, Ordering::SeqCst);
        win_hooks::disable_hooks();
    }

    /// Resume after a pause. Pointer movement is ignored for `grace_ms` so the
    /// hand that just clicked Resume can settle without pausing the run again.
    /// Clicks and key presses still pause immediately.
    pub fn resume_with_grace(&self, grace_ms: u64) {
        self.motion_grace_until_ms
            .store(now_ms().saturating_add(grace_ms), Ordering::SeqCst);
        self.clear_pause();
    }

    pub fn clear_pause(&self) {
        self.interrupt_source.store(0, Ordering::SeqCst);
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

    fn interrupt(&self, source: u8) {
        // Preserve the first cause even when the user moves to Resume.
        let _ = self.interrupt_source.compare_exchange(0, source, Ordering::SeqCst, Ordering::SeqCst);
        self.user_interrupted.store(true, Ordering::SeqCst);
    }

    /// Holds the run while the user says what to change. It replaces the pause that the
    /// shortcut's own key press may have caused, so finishing the sentence resumes the run.
    pub fn hold_for_voice(&self) {
        self.interrupt_source.store(4, Ordering::SeqCst);
        self.user_interrupted.store(true, Ordering::SeqCst);
    }

    pub fn is_held_for_voice(&self) -> bool {
        self.is_user_interrupted() && self.interrupt_source.load(Ordering::SeqCst) == 4
    }

    pub fn pause_reason(&self) -> &'static str {
        match self.interrupt_source.load(Ordering::SeqCst) {
            1 => "Paused after a click or scroll.",
            2 => "Paused after pointer movement.",
            3 => "Paused after a key press.",
            4 => "Listening for your change.",
            _ => "Paused for your input.",
        }
    }

    fn record_physical_mouse(&self, x: i32, y: i32, is_click: bool) {
        if !self.armed.load(Ordering::Relaxed) {
            return;
        }
        if is_click {
            self.interrupt(1);
            return;
        }
        self.record_motion(x, y, now_ms(), false);
    }

    // Measure physical movement over a short interval, not the whole run.
    // A synthetic move changes the origin but must never clear a real pause.
    fn record_motion(&self, x: i32, y: i32, now: u64, injected: bool) {
        let px = self.last_mouse_x.load(Ordering::Relaxed);
        let py = self.last_mouse_y.load(Ordering::Relaxed);
        let in_grace = !injected && now < self.motion_grace_until_ms.load(Ordering::Relaxed);
        if injected || in_grace || px == i32::MIN || now.saturating_sub(self.motion_start_ms.load(Ordering::Relaxed)) > 350 {
            self.motion_start_ms.store(now, Ordering::Relaxed);
            self.last_mouse_x.store(x, Ordering::Relaxed);
            self.last_mouse_y.store(y, Ordering::Relaxed);
            return;
        }
        // Keep the same takeover radius in every direction. A small nudge of the
        // mouse is not a takeover; a deliberate grab moves well past this radius.
        let dx = x.abs_diff(px);
        let dy = y.abs_diff(py);
        if dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy)) >= PAUSE_RADIUS_PX * PAUSE_RADIUS_PX {
            self.interrupt(2);
        }
    }
}

/// Physical pointer travel within 350ms that counts as the user taking over.
const PAUSE_RADIUS_PX: u32 = 80;

/// Whether a physical key press should pause Drive mode. Modifier keys on their
/// own (for example holding Alt for the Alt+Space voice shortcut), volume and
/// media keys, and Esc (handled by the double-Esc stop) do not pause.
pub fn key_pauses(vk: u32) -> bool {
    !matches!(
        vk,
        0x10..=0x12      // Shift, Ctrl, Alt
            | 0x14       // Caps Lock
            | 0x1B       // Esc
            | 0x5B | 0x5C // Left and right Windows keys
            | 0x90 | 0x91 // Num Lock, Scroll Lock
            | 0xA0..=0xA5 // Left and right Shift, Ctrl, Alt
            | 0xAD..=0xB3 // Volume and media keys
    )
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
    use std::sync::Mutex;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW,
        SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
        MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN,
        WM_MOUSEWHEEL, WM_MOUSEHWHEEL, WM_MBUTTONDOWN, WM_XBUTTONDOWN, WM_MOUSEMOVE, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
    };

    const LLMHF_INJECTED_FLAG: u32 = 0x0000_0001;
    static GLOBAL_STATE: OnceCell<Arc<KillswitchState>> = OnceCell::new();

    struct ActiveHookThread {
        thread_id: u32,
        watch_mouse: bool,
        join: std::thread::JoinHandle<()>,
    }

    static HOOK_THREAD: OnceCell<Mutex<Option<ActiveHookThread>>> = OnceCell::new();

    fn hook_slot() -> &'static Mutex<Option<ActiveHookThread>> {
        HOOK_THREAD.get_or_init(|| Mutex::new(None))
    }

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
                        } else if state.armed.load(Ordering::Relaxed) && key_pauses(info.vkCode) {
                            state.interrupt(3);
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
            if matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL) {
                let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                let injected = (info.flags & LLMHF_INJECTED_FLAG) != 0;
                if let Some(state) = GLOBAL_STATE.get() {
                    if injected && msg == WM_MOUSEMOVE {
                        state.record_motion(info.pt.x, info.pt.y, now_ms(), true);
                    } else if !injected {
                        state.record_physical_mouse(info.pt.x, info.pt.y, msg != WM_MOUSEMOVE);
                    }
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }

    /// Registers the shared killswitch state. No Win32 hooks are installed until
    /// an agent run or Live session is actively armed.
    pub fn start_global_hooks(state: Arc<KillswitchState>) {
        let _ = GLOBAL_STATE.set(state);
    }

    fn stop_locked(slot: &mut Option<ActiveHookThread>) {
        if let Some(active) = slot.take() {
            let current = unsafe { GetCurrentThreadId() };
            let _ = unsafe { PostThreadMessageW(active.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            if current != active.thread_id {
                let _ = active.join.join();
            }
        }
    }

    pub fn enable_hooks(watch_mouse: bool) {
        if GLOBAL_STATE.get().is_none() {
            return;
        }
        let Ok(mut slot) = hook_slot().lock() else {
            return;
        };
        if let Some(active) = slot.as_ref() {
            if active.watch_mouse == watch_mouse {
                return;
            }
        }
        stop_locked(&mut slot);

        let (tx, rx) = std::sync::mpsc::sync_channel::<u32>(1);
        let Ok(join) = std::thread::Builder::new()
            .name("openskydive-win32-hooks".into())
            .spawn(move || unsafe {
                let mut msg = MSG::default();
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), None, 0).ok();
                let ms = if watch_mouse {
                    SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0).ok()
                } else {
                    None
                };
                let _ = tx.send(GetCurrentThreadId());
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if let Some(h) = ms {
                    let _ = UnhookWindowsHookEx(h);
                }
                if let Some(h) = kb {
                    let _ = UnhookWindowsHookEx(h);
                }
            })
        else {
            return;
        };

        if let Ok(thread_id) = rx.recv() {
            *slot = Some(ActiveHookThread {
                thread_id,
                watch_mouse,
                join,
            });
        }
    }

    pub fn disable_hooks() {
        if let Ok(mut slot) = hook_slot().lock() {
            stop_locked(&mut slot);
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_hooks {
    use super::*;
    pub fn start_global_hooks(_state: Arc<KillswitchState>) {}
    pub fn enable_hooks(_watch_mouse: bool) {}
    pub fn disable_hooks() {}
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
    fn pause_reason_is_stable_until_resume() {
        let ks = KillswitchState::new();
        ks.armed.store(true, Ordering::SeqCst);
        ks.record_motion(0, 0, 1000, false);
        ks.record_motion(90, 0, 1020, false);
        ks.record_physical_mouse(90, 0, true);
        assert_eq!(ks.pause_reason(), "Paused after pointer movement.");
        ks.clear_pause();
        ks.record_physical_mouse(90, 0, true);
        assert_eq!(ks.pause_reason(), "Paused after a click or scroll.");
    }

    #[test]
    fn diagonal_jitter_uses_the_same_radius_as_horizontal_motion() {
        let ks = KillswitchState::new();
        ks.record_motion(0,0,1000,false);
        ks.record_motion(50,50,1010,false);
        assert!(!ks.is_user_interrupted());
        ks.record_motion(58,58,1020,false);
        assert!(ks.is_user_interrupted());
    }

    #[test]
    fn drift_and_injected_moves_do_not_accumulate() {
        let ks = KillswitchState::new();
        ks.armed.store(true, Ordering::SeqCst);
        for n in 0..10 {
            ks.record_motion(n*8, 10, n as u64*200, false);
        }
        ks.record_motion(900, 600, 1900, true);
        ks.record_motion(901, 603, 1910, false);
        assert!(!ks.is_user_interrupted());
        ks.record_motion(990, 603, 1940, false);
        ks.record_motion(300, 400, 1960, true);
        assert!(ks.is_user_interrupted());
        ks.clear_pause();
        ks.record_physical_mouse(300, 400, true);
        assert!(ks.is_user_interrupted());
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
        ks.disarm();
    }

    #[test]
    fn small_nudges_do_not_pause() {
        let ks = KillswitchState::new();
        ks.armed.store(true, Ordering::SeqCst);
        ks.record_motion(500, 500, 1000, false);
        ks.record_motion(540, 530, 1100, false);
        assert!(!ks.is_user_interrupted());
    }

    #[test]
    fn resume_grace_ignores_settling_motion_but_not_clicks() {
        let ks = KillswitchState::new();
        ks.armed.store(true, Ordering::SeqCst);
        ks.record_physical_mouse(0, 0, true);
        assert!(ks.is_user_interrupted());
        ks.resume_with_grace(60_000);
        assert!(!ks.is_user_interrupted());
        let now = now_ms();
        ks.record_motion(0, 0, now, false);
        ks.record_motion(400, 400, now + 20, false);
        assert!(!ks.is_user_interrupted());
        ks.record_physical_mouse(400, 400, true);
        assert!(ks.is_user_interrupted());
    }

    #[test]
    fn modifier_and_media_keys_do_not_pause() {
        for vk in [0x10, 0x11, 0x12, 0x1B, 0x5B, 0xA4, 0xAD, 0xB3] {
            assert!(!key_pauses(vk), "vk {vk:#x} should not pause");
        }
        for vk in [0x20, 0x41, 0x0D, 0x09, 0x2E] {
            assert!(key_pauses(vk), "vk {vk:#x} should pause");
        }
    }
}
