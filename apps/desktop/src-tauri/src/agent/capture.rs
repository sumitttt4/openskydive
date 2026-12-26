use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, RgbImage};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowTargetInfo {
    pub pid: u32,
    pub hwnd: isize,
    pub title: String,
    pub app_exe: String,
    pub rect: ScreenRect,
    #[serde(default)]
    pub process_start_time: u64,
}

/// Filters out Windows shell, desktop, overlay, and non-interactive helper classes.
pub fn is_excluded_window(class_name: &str, app_exe: &str) -> bool {
    const SHELL_CLASSES: &[&str] = &[
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "NotifyIconOverflowWindow",
        "Windows.UI.Core.CoreWindow",
        "TaskListThumbnailWnd",
        "#32769",
    ];
    const EXCLUDED_EXES: &[&str] = &[
        "openskydive.exe",
        "textinputhost.exe",
        "searchhost.exe",
        "searchapp.exe",
        "shellexperiencehost.exe",
        "startmenuexperiencehost.exe",
        "lockapp.exe",
    ];
    SHELL_CLASSES.iter().any(|c| c.eq_ignore_ascii_case(class_name))
        || EXCLUDED_EXES.iter().any(|e| e.eq_ignore_ascii_case(app_exe))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedFrame {
    /// Width of the encoded screenshot image sent to the model.
    pub width: u32,
    /// Height of the encoded screenshot image sent to the model.
    pub height: u32,
    /// Virtual desktop physical rect that was captured.
    pub capture_rect: ScreenRect,
    /// Virtual desktop total bounds (for SendInput VIRTUALDESK normalization).
    pub virtual_desktop: ScreenRect,
    /// Base64-encoded JPEG bytes (without data: prefix).
    pub jpeg_base64: String,
    /// Capture timestamp in ms since Unix epoch.
    pub timestamp_ms: u64,
    /// Normalized 0.0..=1.0 L1 diff against previous frame (1.0 on first frame).
    pub change_score: f32,
    /// Capture + encode latency in ms.
    pub capture_ms: u64,
    /// Active or target window title.
    pub window_title: String,
    /// Active or target process exe name.
    pub app_exe: String,
    /// Target HWND if scoped to a single window.
    pub target_hwnd: Option<isize>,
    /// Screen areas blacked out before upload (password boxes, visible secrets).
    #[serde(default)]
    pub masked: Vec<ScreenRect>,
    /// Full-resolution capture of a chosen window, kept in memory for zoom-ins only.
    #[serde(skip)]
    pub full: Option<std::sync::Arc<RgbImage>>,
}

impl CapturedFrame {
    /// Converts model coordinates (either screenshot pixels or 0..1000 normalized grid)
    /// into Windows virtual-desktop physical pixel coordinates.
    pub fn model_to_physical(&self, x: f64, y: f64, norm1000: bool) -> (i32, i32) {
        let (nx, ny) = if norm1000 {
            ((x / 1000.0).clamp(0.0, 1.0), (y / 1000.0).clamp(0.0, 1.0))
        } else {
            (
                (x / (self.width.max(1) as f64)).clamp(0.0, 1.0),
                (y / (self.height.max(1) as f64)).clamp(0.0, 1.0),
            )
        };
        let px = self.capture_rect.x as f64 + nx * (self.capture_rect.width.max(1) as f64);
        let py = self.capture_rect.y as f64 + ny * (self.capture_rect.height.max(1) as f64);
        (px.round() as i32, py.round() as i32)
    }

    /// Converts physical virtual-desktop coordinates into normalized 0..1000 coords
    /// relative to the captured frame (for UIA hints and overlay rendering).
    pub fn physical_to_norm1000(&self, px: i32, py: i32) -> (i32, i32) {
        let rel_x = (px - self.capture_rect.x) as f64 / (self.capture_rect.width.max(1) as f64);
        let rel_y = (py - self.capture_rect.y) as f64 / (self.capture_rect.height.max(1) as f64);
        (
            (rel_x.clamp(0.0, 1.0) * 1000.0).round() as i32,
            (rel_y.clamp(0.0, 1.0) * 1000.0).round() as i32,
        )
    }
}

/// Stateful change-gated capturer that remembers the previous downsampled luma
/// thumbnail so idle screens can be skipped or flagged without wasting tokens.
#[derive(Default)]
pub struct FrameGate {
    prev_thumb: Option<Vec<u8>>,
}

impl FrameGate {
    pub fn new() -> Self {
        Self { prev_thumb: None }
    }

    /// Computes normalized mean absolute difference (0.0..=1.0) against the
    /// previous frame and updates the stored thumbnail.
    pub fn evaluate_and_update(&mut self, img: &RgbImage) -> f32 {
        let thumb = image::imageops::resize(img, 64, 36, FilterType::Nearest);
        let luma: Vec<u8> = thumb
            .pixels()
            .map(|p| ((p[0] as u16 * 30 + p[1] as u16 * 59 + p[2] as u16 * 11) / 100) as u8)
            .collect();

        let score = match &self.prev_thumb {
            Some(prev) if prev.len() == luma.len() => {
                let sum: u64 = prev
                    .iter()
                    .zip(luma.iter())
                    .map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as u64)
                    .sum();
                (sum as f64 / (luma.len() as f64 * 255.0)) as f32
            }
            _ => 1.0,
        };
        self.prev_thumb = Some(luma);
        score
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, GetMonitorInfoW, MonitorFromPoint, ReleaseDC, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTONEAREST, SRCCOPY,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow,
        GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetWindowDisplayAffinity,
        SetWindowLongPtrW, GWL_EXSTYLE, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, WDA_EXCLUDEFROMCAPTURE, WS_EX_APPWINDOW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };

    pub fn virtual_desktop_rect() -> ScreenRect {
        unsafe {
            ScreenRect {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
            }
        }
    }

    pub fn active_monitor_rect() -> ScreenRect {
        unsafe {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut info).as_bool() {
                let r = info.rcMonitor;
                ScreenRect {
                    x: r.left,
                    y: r.top,
                    width: (r.right - r.left).max(1),
                    height: (r.bottom - r.top).max(1),
                }
            } else {
                virtual_desktop_rect()
            }
        }
    }

    pub fn window_info_for_hwnd(hwnd: HWND) -> (String, String, Option<ScreenRect>) {
        unsafe {
            let title_len = GetWindowTextLengthW(hwnd);
            let title = if title_len > 0 {
                let mut buf = vec![0u16; (title_len + 1) as usize];
                let n = GetWindowTextW(hwnd, &mut buf);
                String::from_utf16_lossy(&buf[..n as usize])
            } else {
                String::new()
            };

            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let exe = if pid != 0 {
                process_exe_name(pid).unwrap_or_default()
            } else {
                String::new()
            };

            let mut r = RECT::default();
            let rect = if GetWindowRect(hwnd, &mut r).is_ok()
                && r.right > r.left
                && r.bottom > r.top
            {
                Some(ScreenRect {
                    x: r.left,
                    y: r.top,
                    width: r.right - r.left,
                    height: r.bottom - r.top,
                })
            } else {
                None
            };

            (title, exe, rect)
        }
    }

    fn process_exe_name(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = vec![0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = windows::Win32::Foundation::CloseHandle(handle);
            if !ok || size == 0 {
                return None;
            }
            let path = OsString::from_wide(&buf[..size as usize]);
            std::path::Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
        }
    }

    pub fn exclude_window_from_capture(hwnd_raw: isize) -> Result<()> {
        unsafe {
            let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)
                .map_err(|e| anyhow!("SetWindowDisplayAffinity failed: {e}"))?;
            Ok(())
        }
    }

    pub fn set_window_click_through(hwnd_raw: isize, click_through: bool) -> Result<()> {
        unsafe {
            let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let mask = (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0 | WS_EX_NOACTIVATE.0) as isize;
            let next = if click_through {
                ex | mask
            } else {
                ex & !(WS_EX_TRANSPARENT.0 as isize)
            };
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            Ok(())
        }
    }

    fn window_class_name(hwnd: HWND) -> String {
        unsafe {
            let mut buf = [0u16; 128];
            let n = GetClassNameW(hwnd, &mut buf);
            if n > 0 {
                String::from_utf16_lossy(&buf[..n as usize])
            } else {
                String::new()
            }
        }
    }

    fn is_cloaked(hwnd: HWND) -> bool {
        unsafe {
            let mut cloaked: u32 = 0;
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut core::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
        }
    }

    /// Resolves the hosted UWP / Store app process inside an ApplicationFrameHost window.
    fn resolve_uwp_owner(frame_hwnd: HWND, frame_pid: u32) -> Option<(u32, String)> {
        struct Search {
            frame_pid: u32,
            found_pid: u32,
        }
        unsafe extern "system" fn child_proc(child: HWND, lparam: LPARAM) -> BOOL {
            let state = &mut *(lparam.0 as *mut Search);
            let mut pid = 0u32;
            GetWindowThreadProcessId(child, Some(&mut pid));
            if pid != 0 && pid != state.frame_pid {
                state.found_pid = pid;
                return BOOL(0);
            }
            BOOL(1)
        }
        let mut search = Search {
            frame_pid,
            found_pid: 0,
        };
        unsafe {
            let _ = EnumChildWindows(
                frame_hwnd,
                Some(child_proc),
                LPARAM(&mut search as *mut _ as isize),
            );
        }
        if search.found_pid != 0 {
            let exe = process_exe_name(search.found_pid)?;
            Some((search.found_pid, exe))
        } else {
            None
        }
    }

    pub fn verify_window_identity(
        hwnd_raw: isize,
        expected_pid: u32,
        expected_start_time: u64,
    ) -> bool {
        if hwnd_raw == 0 || expected_pid == 0 {
            return false;
        }
        unsafe {
            let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != expected_pid {
                return false;
            }
            if expected_start_time != 0 {
                let current_start = crate::agent::uia::process_start_time(pid);
                if current_start != 0 && current_start != expected_start_time {
                    return false;
                }
            }
            true
        }
    }

    pub fn list_visible_windows() -> Vec<WindowTargetInfo> {
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let out = &mut *(lparam.0 as *mut Vec<WindowTargetInfo>);
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || is_cloaked(hwnd) {
                return BOOL(1);
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & WS_EX_TOOLWINDOW.0) != 0 && (ex_style & WS_EX_APPWINDOW.0) == 0 {
                return BOOL(1);
            }
            let class_name = window_class_name(hwnd);
            let (title, mut app_exe, rect) = window_info_for_hwnd(hwnd);
            if title.trim().is_empty()
                || app_exe.is_empty()
                || is_excluded_window(&class_name, &app_exe)
            {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if app_exe.eq_ignore_ascii_case("applicationframehost.exe") {
                if let Some((uwp_pid, uwp_exe)) = resolve_uwp_owner(hwnd, pid) {
                    if is_excluded_window("", &uwp_exe) {
                        return BOOL(1);
                    }
                    pid = uwp_pid;
                    app_exe = uwp_exe;
                } else {
                    // Unresolved / suspended ApplicationFrameHost frame: hide from picker.
                    return BOOL(1);
                }
            }
            if let Some(rect) = rect {
                if rect.width >= 120 && rect.height >= 80 {
                    let process_start_time = crate::agent::uia::process_start_time(pid);
                    out.push(WindowTargetInfo {
                        pid,
                        hwnd: hwnd.0 as isize,
                        title,
                        app_exe,
                        rect,
                        process_start_time,
                    });
                }
            }
            BOOL(1)
        }

        let mut list: Vec<WindowTargetInfo> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut list as *mut _ as isize));
        }
        list
    }

    pub fn capture_rect_rgb(rect: ScreenRect, target: Option<isize>) -> Result<RgbImage> {
        let w = rect.width.max(1);
        let h = rect.height.max(1);
        unsafe {
            let hdc_screen = GetDC(HWND(std::ptr::null_mut()));
            if hdc_screen.is_invalid() {
                return Err(anyhow!("GetDC(NULL) failed"));
            }
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            if hdc_mem.is_invalid() {
                let _ = ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);
                return Err(anyhow!("CreateCompatibleDC failed"));
            }
            let hbm = CreateCompatibleBitmap(hdc_screen, w, h);
            if hbm.is_invalid() {
                let _ = DeleteDC(hdc_mem);
                let _ = ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);
                return Err(anyhow!("CreateCompatibleBitmap failed"));
            }
            let old = SelectObject(hdc_mem, hbm);
            // A desktop crop can expose an unrelated window covering the target.
            // Start with black pixels and never fall back to desktop capture.
            let copied = if let Some(handle) = target {
                use windows::Win32::Graphics::Gdi::{PatBlt, BLACKNESS};
                use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
                use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
                let hwnd = HWND(handle as *mut core::ffi::c_void);
                handle != 0 && IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool()
                    && PatBlt(hdc_mem, 0, 0, w, h, BLACKNESS).as_bool()
                    && PrintWindow(hwnd, hdc_mem, PRINT_WINDOW_FLAGS(2)).as_bool()
            } else {
                BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, rect.x, rect.y, SRCCOPY).is_ok()
            };
            let _ = SelectObject(hdc_mem, old);

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
            let lines = if copied {
                GetDIBits(
                    hdc_mem,
                    hbm,
                    0,
                    h as u32,
                    Some(bgra.as_mut_ptr() as *mut core::ffi::c_void),
                    &mut bmi,
                    DIB_RGB_COLORS,
                )
            } else {
                0
            };

            let _ = DeleteObject(hbm);
            let _ = DeleteDC(hdc_mem);
            let _ = ReleaseDC(HWND(std::ptr::null_mut()), hdc_screen);

            if target.is_some() && (lines != h || bgra.chunks_exact(4).all(|p| p[..3] == [0,0,0])) {
                return Err(anyhow!("Cannot capture this window privately. Restore it or select another window."));
            }
            if lines == 0 {
                return Err(anyhow!("Screen BitBlt/GetDIBits captured 0 scanlines"));
            }

            let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
            for px in bgra.chunks_exact(4) {
                rgb.push(px[2]); // R
                rgb.push(px[1]); // G
                rgb.push(px[0]); // B
            }
            RgbImage::from_raw(w as u32, h as u32, rgb)
                .ok_or_else(|| anyhow!("Failed to construct RgbImage from capture buffer"))
        }
    }

    pub fn foreground_hwnd() -> isize {
        unsafe { GetForegroundWindow().0 as isize }
    }

    /// Brings a window back to the foreground (restoring it if minimized).
    /// Windows allows this while OpenSkydive itself is in the foreground,
    /// for example right after the user clicks Resume.
    pub fn focus_window(hwnd_raw: isize) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{
            IsIconic, IsWindow, SetForegroundWindow, ShowWindow, SW_RESTORE,
        };
        if hwnd_raw == 0 {
            return false;
        }
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        unsafe {
            if !IsWindow(hwnd).as_bool() {
                return false;
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd).as_bool()
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_impl {
    use super::*;
    pub fn virtual_desktop_rect() -> ScreenRect {
        ScreenRect { x: 0, y: 0, width: 1280, height: 720 }
    }
    pub fn active_monitor_rect() -> ScreenRect {
        virtual_desktop_rect()
    }
    pub fn window_info_for_hwnd(_hwnd: isize) -> (String, String, Option<ScreenRect>) {
        ("Desktop".into(), "unknown".into(), None)
    }
    pub fn exclude_window_from_capture(_hwnd_raw: isize) -> Result<()> {
        Ok(())
    }
    pub fn set_window_click_through(_hwnd_raw: isize, _click_through: bool) -> Result<()> {
        Ok(())
    }
    pub fn list_visible_windows() -> Vec<WindowTargetInfo> {
        Vec::new()
    }
    pub fn verify_window_identity(
        _hwnd_raw: isize,
        _expected_pid: u32,
        _expected_start_time: u64,
    ) -> bool {
        true
    }
    pub fn capture_rect_rgb(rect: ScreenRect, target: Option<isize>) -> Result<RgbImage> {
        Ok(RgbImage::new(rect.width.max(1) as u32, rect.height.max(1) as u32))
    }
    pub fn foreground_hwnd() -> isize {
        0
    }
    pub fn focus_window(_hwnd_raw: isize) -> bool {
        false
    }
}

pub use win_impl::{
    active_monitor_rect, exclude_window_from_capture, focus_window, foreground_hwnd, list_visible_windows,
    set_window_click_through, verify_window_identity, virtual_desktop_rect,
};

/// Captures either a specific target window (`target_hwnd = Some(...)`) or the
/// active monitor under the cursor, downscales to `max_edge`, runs change-gating,
/// and encodes as JPEG base64 ready for multimodal models.
pub fn capture_frame(
    gate: &mut FrameGate,
    target_hwnd: Option<isize>,
    max_edge: u32,
    jpeg_quality: u8,
) -> Result<CapturedFrame> {
    capture_inner(gate,target_hwnd,max_edge,jpeg_quality,false)?.ok_or_else(||anyhow!("Missing frame"))
}

pub fn changed_window(gate:&mut FrameGate,hwnd:isize)->Result<Option<CapturedFrame>> {
    capture_inner(gate,Some(hwnd),960,68,true)
}

fn capture_inner(gate:&mut FrameGate,target_hwnd:Option<isize>,max_edge:u32,jpeg_quality:u8,
    changed_only:bool)->Result<Option<CapturedFrame>> {
    let t0 = std::time::Instant::now();
    let virtual_desktop = virtual_desktop_rect();

    #[cfg(target_os = "windows")]
    let (capture_rect, window_title, app_exe) = {
        use windows::Win32::Foundation::HWND;
        let query_hwnd = target_hwnd.unwrap_or_else(foreground_hwnd);
        let (title, exe, win_rect) =
            win_impl::window_info_for_hwnd(HWND(query_hwnd as *mut core::ffi::c_void));
        let rect = if target_hwnd.is_some() {
            win_rect.ok_or_else(|| anyhow!("Target window is unavailable. Select it again."))?
        } else {
            active_monitor_rect()
        };
        (rect, title, exe)
    };

    #[cfg(not(target_os = "windows"))]
    let (capture_rect, window_title, app_exe) = (active_monitor_rect(), String::from("Desktop"), String::from("unknown"));

    let raw = win_impl::capture_rect_rgb(capture_rect, target_hwnd)?;
    let max_dim = raw.width().max(raw.height()).max(1);
    let scaled = if max_dim > max_edge {
        let ratio = max_edge as f64 / max_dim as f64;
        let nw = ((raw.width() as f64 * ratio).round() as u32).max(1);
        let nh = ((raw.height() as f64 * ratio).round() as u32).max(1);
        image::imageops::resize(&raw, nw, nh, FilterType::Triangle)
    } else {
        raw.clone()
    };

    let change_score = gate.evaluate_and_update(&scaled);
    if changed_only && change_score <= 0.0001 {return Ok(None)}

    let mut jpeg_buf = Cursor::new(Vec::new());
    let mut enc = JpegEncoder::new_with_quality(&mut jpeg_buf, jpeg_quality.clamp(40, 95));
    enc.encode_image(&scaled)
        .map_err(|e| anyhow!("JPEG encode failed: {e}"))?;

    let jpeg_base64 = BASE64.encode(jpeg_buf.into_inner());
    let capture_ms = t0.elapsed().as_millis() as u64;

    Ok(Some(CapturedFrame {
        width: scaled.width(),
        height: scaled.height(),
        capture_rect,
        virtual_desktop,
        jpeg_base64,
        timestamp_ms: now_ms(),
        change_score,
        capture_ms,
        window_title,
        app_exe,
        target_hwnd,
        masked: Vec::new(),
        full: target_hwnd.map(|_| std::sync::Arc::new(raw)),
    }))
}

/// Blacks out `masks` (physical screen rects) in an image that shows `area` of the screen.
fn paint_masks(image: &mut RgbImage, area: ScreenRect, masks: &[ScreenRect]) -> bool {
    let sx = image.width() as f64 / area.width.max(1) as f64;
    let sy = image.height() as f64 / area.height.max(1) as f64;
    let mut painted = false;
    for m in masks {
        let left = (((m.x - area.x) as f64 - 4.0) * sx).floor().max(0.0) as u32;
        let top = (((m.y - area.y) as f64 - 4.0) * sy).floor().max(0.0) as u32;
        let right = ((((m.x + m.width - area.x) as f64) + 4.0) * sx).ceil().min(image.width() as f64);
        let bottom = ((((m.y + m.height - area.y) as f64) + 4.0) * sy).ceil().min(image.height() as f64);
        if right <= left as f64 || bottom <= top as f64 { continue; }
        for y in top..bottom as u32 {
            for x in left..right as u32 {
                image.put_pixel(x, y, image::Rgb([0, 0, 0]));
            }
        }
        painted = true;
    }
    painted
}

/// Blacks out password boxes and visible secrets in the screenshot before it is uploaded.
pub fn mask_frame(frame: &mut CapturedFrame, masks: Vec<ScreenRect>) -> Result<()> {
    if masks.is_empty() { return Ok(()); }
    let bytes = BASE64.decode(&frame.jpeg_base64)?;
    let mut image = image::load_from_memory(&bytes)?.to_rgb8();
    if paint_masks(&mut image, frame.capture_rect, &masks) {
        let mut jpeg_buf = Cursor::new(Vec::new());
        JpegEncoder::new_with_quality(&mut jpeg_buf, 78).encode_image(&image)?;
        frame.jpeg_base64 = BASE64.encode(jpeg_buf.into_inner());
    }
    frame.masked = masks;
    Ok(())
}

/// Captures a zoomed-in crop around `(x, y, w, h)` in model coordinates (for `inspect X Y W H`).
pub fn capture_zoom_crop(
    base_frame: &CapturedFrame,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    norm1000: bool,
) -> Result<String> {
    let (px1, py1) = base_frame.model_to_physical(x, y, norm1000);
    let (px2, py2) = base_frame.model_to_physical(x + w, y + h, norm1000);
    let mut rect = ScreenRect {
        x: px1.min(px2),
        y: py1.min(py2),
        width: (px2 - px1).abs().max(64),
        height: (py2 - py1).abs().max(64),
    };
    let raw = if base_frame.target_hwnd.is_some() {
        // Zoom only into the already approved window image.
        let image = match &base_frame.full {
            Some(full) => full.clone(),
            None => std::sync::Arc::new(image::load_from_memory(&BASE64.decode(&base_frame.jpeg_base64)?)?.to_rgb8()),
        };
        let bounds = base_frame.capture_rect;
        let sx = image.width() as f64 / bounds.width.max(1) as f64;
        let sy = image.height() as f64 / bounds.height.max(1) as f64;
        let left = ((rect.x - bounds.x) as f64 * sx) as u32;
        let top = ((rect.y - bounds.y) as f64 * sy) as u32;
        if left >= image.width() || top >= image.height() {
            return Err(anyhow!("Zoom is outside the selected window"));
        }
        let width = ((rect.width as f64 * sx).ceil() as u32).clamp(1, image.width() - left);
        let height = ((rect.height as f64 * sy).ceil() as u32).clamp(1, image.height() - top);
        // The part of the screen the crop really shows, so masks land in the right place.
        rect = ScreenRect {
            x: bounds.x + (left as f64 / sx) as i32,
            y: bounds.y + (top as f64 / sy) as i32,
            width: (width as f64 / sx).round() as i32,
            height: (height as f64 / sy).round() as i32,
        };
        image::imageops::crop_imm(&*image, left, top, width, height).to_image()
    } else {
        win_impl::capture_rect_rgb(rect, None)?
    };
    let mut raw = raw;
    paint_masks(&mut raw, rect, &base_frame.masked);
    let longest = raw.width().max(raw.height());
    if longest > 1280 {
        let ratio = 1280.0 / longest as f64;
        let (w, h) = ((raw.width() as f64 * ratio) as u32, (raw.height() as f64 * ratio) as u32);
        raw = image::imageops::resize(&raw, w.max(1), h.max(1), FilterType::Triangle);
    }
    let mut jpeg_buf = Cursor::new(Vec::new());
    let mut enc = JpegEncoder::new_with_quality(&mut jpeg_buf, 85);
    enc.encode_image(&raw)?;
    Ok(BASE64.encode(jpeg_buf.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> CapturedFrame {
        let frame = CapturedFrame {
            width: 1280,
            height: 720,
            capture_rect: ScreenRect {
                x: -1920,
                y: 0,
                width: 1920,
                height: 1080,
            },
            virtual_desktop: ScreenRect {
                x: -1920,
                y: 0,
                width: 3840,
                height: 1080,
            },
            jpeg_base64: String::new(),
            timestamp_ms: 0,
            change_score: 1.0,
            capture_ms: 5,
            window_title: "Browser".into(),
            app_exe: "msedge.exe".into(),
            target_hwnd: None,
            masked: Vec::new(),
            full: None,
        };

        frame
    }

    #[test]
    fn masks_password_areas_before_upload() {
        let mut frame = fixture();
        let image = RgbImage::from_pixel(192, 108, image::Rgb([255, 255, 255]));
        let mut bytes = Vec::new();
        JpegEncoder::new(&mut bytes).encode_image(&image).unwrap();
        frame.jpeg_base64 = BASE64.encode(bytes);
        // A box in the middle of the captured monitor (which starts at x = -1920).
        mask_frame(&mut frame, vec![ScreenRect { x: -1920 + 900, y: 500, width: 200, height: 60 }]).unwrap();
        let out = image::load_from_memory(&BASE64.decode(&frame.jpeg_base64).unwrap()).unwrap().to_rgb8();
        assert!(out.get_pixel(100, 53)[0] < 40, "inside the box is black");
        assert!(out.get_pixel(10, 10)[0] > 200, "the rest is untouched");
        assert_eq!(frame.masked.len(), 1);
    }

    #[test]
    fn window_zoom_is_sharp_and_still_masked() {
        let mut frame = fixture();
        frame.target_hwnd = Some(42);
        frame.full = Some(std::sync::Arc::new(RgbImage::from_pixel(1920, 1080, image::Rgb([255, 255, 255]))));
        frame.masked = vec![ScreenRect { x: -1920 + 900, y: 500, width: 100, height: 40 }];
        let crop = capture_zoom_crop(&frame, 400., 400., 200., 200., true).unwrap();
        let out = image::load_from_memory(&BASE64.decode(crop).unwrap()).unwrap().to_rgb8();
        assert!(out.width() >= 380, "full resolution, not the small upload");
        // Crop starts near (768, 432) on the monitor, so the box is about (132, 68) inside it.
        assert!(out.get_pixel(180, 88)[0] < 40);
        assert!(out.get_pixel(20, 20)[0] > 200);
    }

    #[test]
    fn private_zoom_uses_only_the_supplied_frame() {
        let mut frame = fixture();
        frame.target_hwnd = Some(42);
        assert!(capture_zoom_crop(&frame, 0., 0., 500., 500., true).is_err());
        let image = RgbImage::from_pixel(128, 72, image::Rgb([0, 200, 0]));
        let mut bytes = Vec::new();
        JpegEncoder::new(&mut bytes).encode_image(&image).unwrap();
        frame.jpeg_base64 = BASE64.encode(bytes);
        let crop = capture_zoom_crop(&frame, 0., 0., 500., 500., true).unwrap();
        let decoded = image::load_from_memory(&BASE64.decode(crop).unwrap()).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (64, 36));
    }

    #[test]
    fn maps_norm1000_and_pixels_to_multi_monitor_physical_coords() {
        let frame = fixture();
        assert_eq!(frame.model_to_physical(500.0, 500.0, true), (-960, 540));
        assert_eq!(frame.model_to_physical(640.0, 360.0, false), (-960, 540));
        assert_eq!(frame.physical_to_norm1000(-960, 540), (500, 500));
    }

    #[test]
    fn frame_gate_detects_identical_vs_changed_frames() {
        let mut gate = FrameGate::new();
        let a = RgbImage::from_pixel(128, 72, image::Rgb([20, 20, 20]));
        let b = RgbImage::from_pixel(128, 72, image::Rgb([240, 240, 240]));

        assert_eq!(gate.evaluate_and_update(&a), 1.0);
        assert!(gate.evaluate_and_update(&a) < 0.001);
        assert!(gate.evaluate_and_update(&b) > 0.7);
    }

    #[test]
    fn excludes_shell_and_helper_windows() {
        assert!(is_excluded_window("Progman", "explorer.exe"));
        assert!(is_excluded_window("WorkerW", "explorer.exe"));
        assert!(is_excluded_window("Shell_TrayWnd", "explorer.exe"));
        assert!(is_excluded_window("Chrome_WidgetWin_1", "openskydive.exe"));
        assert!(is_excluded_window("AnyClass", "TextInputHost.exe"));
        assert!(!is_excluded_window("Chrome_WidgetWin_1", "chrome.exe"));
        assert!(!is_excluded_window("CabinetWClass", "explorer.exe"));
    }
}
