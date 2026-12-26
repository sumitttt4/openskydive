use crate::agent::capture::{CapturedFrame, ScreenRect};
use crate::agent::safety::is_risky_control_label;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiElementSummary {
    pub name: String,
    pub control_type: String,
    pub automation_id: String,
    pub rect: ScreenRect,
    pub center_norm1000: (i32, i32),
    pub enabled: bool,
    pub is_password: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInspection {
    pub hwnd: isize,
    pub app_exe: String,
    pub title: String,
    pub is_elevated: bool,
    pub elements: Vec<UiElementSummary>,
    pub inspect_ms: u64,
}

#[derive(Debug, Clone)]
pub enum NearbyInvokeResult {
    Invoked {
        label: String,
        control_type: String,
        pattern: &'static str,
    },
    RequiresConfirmation {
        label: String,
        reason: String,
    },
    NotFound,
    Ambiguous(Vec<String>),
}

#[cfg(target_os = "windows")]
mod win_uia {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationExpandCollapsePattern,
        IUIAutomationInvokePattern, IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern,
        TreeScope_Subtree, UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId,
        UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId,
        UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_ExpandCollapsePatternId,
        UIA_HyperlinkControlTypeId, UIA_InvokePatternId, UIA_IsEnabledPropertyId,
        UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId, UIA_ListItemControlTypeId,
        UIA_MenuItemControlTypeId, UIA_NamePropertyId, UIA_RadioButtonControlTypeId,
        UIA_SelectionItemPatternId, UIA_TabItemControlTypeId, UIA_TogglePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

    const MAX_CACHE_NODES: usize = 1200;
    const MAX_CACHE_DEPTH: usize = 14;

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    fn control_type_label(id: i32) -> Option<&'static str> {
        match id {
            x if x == UIA_ButtonControlTypeId.0 => Some("Button"),
            x if x == UIA_EditControlTypeId.0 => Some("Edit"),
            x if x == UIA_HyperlinkControlTypeId.0 => Some("Link"),
            x if x == UIA_MenuItemControlTypeId.0 => Some("MenuItem"),
            x if x == UIA_TabItemControlTypeId.0 => Some("Tab"),
            x if x == UIA_CheckBoxControlTypeId.0 => Some("CheckBox"),
            x if x == UIA_RadioButtonControlTypeId.0 => Some("Radio"),
            x if x == UIA_ComboBoxControlTypeId.0 => Some("ComboBox"),
            x if x == UIA_ListItemControlTypeId.0 => Some("ListItem"),
            _ => None,
        }
    }

    /// Returns the Windows process creation timestamp (100ns ticks since 1601)
    /// to pin a PID to one process instance and guard against HWND/PID reuse.
    pub fn process_start_time(pid: u32) -> u64 {
        if pid == 0 {
            return 0;
        }
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return 0;
            };
            let mut created = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            let ok = GetProcessTimes(h, &mut created, &mut exit, &mut kernel, &mut user).is_ok();
            let _ = CloseHandle(h);
            if ok {
                ((created.dwHighDateTime as u64) << 32) | (created.dwLowDateTime as u64)
            } else {
                0
            }
        }
    }

    pub fn is_process_elevated(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        unsafe {
            let Ok(proc_handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                // Access denied on an elevated process when running un-elevated is a strong UIPI signal.
                return true;
            };
            let mut token = windows::Win32::Foundation::HANDLE::default();
            let elevated = if OpenProcessToken(proc_handle, TOKEN_QUERY, &mut token).is_ok() {
                let mut elev = TOKEN_ELEVATION::default();
                let mut ret_len = 0u32;
                let ok = GetTokenInformation(
                    token,
                    TokenElevation,
                    Some(&mut elev as *mut _ as *mut core::ffi::c_void),
                    std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                    &mut ret_len,
                )
                .is_ok();
                let _ = CloseHandle(token);
                ok && elev.TokenIsElevated != 0
            } else {
                true
            };
            let _ = CloseHandle(proc_handle);
            elevated
        }
    }

    fn process_exe(pid: u32) -> String {
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return String::new();
            };
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(h);
            if !ok || len == 0 {
                return String::new();
            }
            let os = OsString::from_wide(&buf[..len as usize]);
            std::path::Path::new(&os)
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        }
    }

    unsafe fn build_cache_request(
        uia: &IUIAutomation,
    ) -> windows::core::Result<windows::Win32::UI::Accessibility::IUIAutomationCacheRequest> {
        let cache = uia.CreateCacheRequest()?;
        for prop in [
            UIA_ControlTypePropertyId,
            UIA_NamePropertyId,
            UIA_AutomationIdPropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsEnabledPropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsPasswordPropertyId,
        ] {
            let _ = cache.AddProperty(prop);
        }
        cache.SetTreeScope(TreeScope_Subtree)?;
        cache.SetTreeFilter(&uia.ControlViewCondition()?)?;
        Ok(cache)
    }

    pub fn inspect_window(target_hwnd: Option<isize>, frame: &CapturedFrame) -> WindowInspection {
        let t0 = Instant::now();
        let deadline = t0 + Duration::from_millis(120);

        unsafe {
            let hwnd = match target_hwnd {
                Some(h) if h != 0 => HWND(h as *mut core::ffi::c_void),
                _ => GetForegroundWindow(),
            };

            let title_len = GetWindowTextLengthW(hwnd);
            let title = if title_len > 0 {
                let mut buf = vec![0u16; (title_len + 1) as usize];
                let n = GetWindowTextW(hwnd, &mut buf);
                String::from_utf16_lossy(&buf[..n as usize])
            } else {
                frame.window_title.clone()
            };

            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let app_exe = if pid != 0 {
                let e = process_exe(pid);
                if e.is_empty() { frame.app_exe.clone() } else { e }
            } else {
                frame.app_exe.clone()
            };
            let is_elevated = is_process_elevated(pid);

            let mut elements = Vec::new();
            let _com = ComGuard(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());

            if let Ok(uia) =
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            {
                // Prefer single-IPC cached subtree fetch (Freefall / OpenSky pattern).
                let cached_ok = if let Ok(cache) = build_cache_request(&uia) {
                    if let Ok(root) = uia.ElementFromHandleBuildCache(hwnd, &cache) {
                        let mut visited = 0usize;
                        collect_cached(
                            &root,
                            frame,
                            deadline,
                            65,
                            false,
                            0,
                            &mut visited,
                            &mut elements,
                        );
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };

                // Fallback to bounded live ControlViewWalker BFS if cached fetch failed.
                if !cached_ok {
                    if let Ok(root) = uia.ElementFromHandle(hwnd) {
                        if let Ok(walker) = uia.ControlViewWalker() {
                            collect_bfs(&walker, root, frame, deadline, 55, &mut elements);
                        }
                    }
                }
            }

            WindowInspection {
                hwnd: hwnd.0 as isize,
                app_exe,
                title,
                is_elevated,
                elements,
                inspect_ms: t0.elapsed().as_millis() as u64,
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn collect_cached(
        el: &IUIAutomationElement,
        frame: &CapturedFrame,
        deadline: Instant,
        max_elements: usize,
        under_password: bool,
        depth: usize,
        visited: &mut usize,
        out: &mut Vec<UiElementSummary>,
    ) {
        if out.len() >= max_elements
            || *visited >= MAX_CACHE_NODES
            || depth > MAX_CACHE_DEPTH
            || Instant::now() >= deadline
        {
            return;
        }
        *visited += 1;

        let is_password =
            under_password || el.CachedIsPassword().map(|b| b.as_bool()).unwrap_or(false);

        if let Ok(ct) = el.CachedControlType() {
            if let Some(label) = control_type_label(ct.0) {
                let enabled = el.CachedIsEnabled().map(|b| b.as_bool()).unwrap_or(true);
                let offscreen = el.CachedIsOffscreen().map(|b| b.as_bool()).unwrap_or(false);
                if !offscreen {
                    if let Ok(r) = el.CachedBoundingRectangle() {
                        let w = r.right - r.left;
                        let h = r.bottom - r.top;
                        if w >= 6 && h >= 6 && w <= 2500 && h <= 1400 {
                            let name = if is_password {
                                "Password field".to_string()
                            } else {
                                el.CachedName()
                                    .map(|s| s.to_string())
                                    .unwrap_or_default()
                                    .trim()
                                    .chars()
                                    .take(64)
                                    .collect()
                            };
                            let automation_id = if is_password {
                                String::new()
                            } else {
                                el.CachedAutomationId()
                                    .map(|s| s.to_string())
                                    .unwrap_or_default()
                                    .trim()
                                    .chars()
                                    .take(40)
                                    .collect()
                            };
                            if !name.is_empty() || !automation_id.is_empty() {
                                let cx = r.left + w / 2;
                                let cy = r.top + h / 2;
                                let center_norm1000 = frame.physical_to_norm1000(cx, cy);
                                out.push(UiElementSummary {
                                    name,
                                    control_type: label.to_string(),
                                    automation_id,
                                    rect: ScreenRect {
                                        x: r.left,
                                        y: r.top,
                                        width: w,
                                        height: h,
                                    },
                                    center_norm1000,
                                    enabled,
                                    is_password,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Privacy guard: never traverse descendants inside a password control.
        if is_password {
            return;
        }

        if let Ok(children) = el.GetCachedChildren() {
            let count = children.Length().unwrap_or(0);
            for i in 0..count {
                if out.len() >= max_elements
                    || *visited >= MAX_CACHE_NODES
                    || Instant::now() >= deadline
                {
                    break;
                }
                if let Ok(child) = children.GetElement(i) {
                    collect_cached(
                        &child,
                        frame,
                        deadline,
                        max_elements,
                        false,
                        depth + 1,
                        visited,
                        out,
                    );
                }
            }
        }
    }

    unsafe fn collect_bfs(
        walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
        root: IUIAutomationElement,
        frame: &CapturedFrame,
        deadline: Instant,
        max_elements: usize,
        out: &mut Vec<UiElementSummary>,
    ) {
        let mut queue = std::collections::VecDeque::new();
        queue.push_back((root, 0u8));

        while let Some((el, depth)) = queue.pop_front() {
            if out.len() >= max_elements || Instant::now() >= deadline {
                break;
            }
            if depth > 7 {
                continue;
            }

            let is_password = el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false);
            if let Ok(ct) = el.CurrentControlType() {
                if let Some(label) = control_type_label(ct.0) {
                    let enabled = el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true);
                    let offscreen = el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(false);
                    if !offscreen {
                        if let Ok(r) = el.CurrentBoundingRectangle() {
                            let w = r.right - r.left;
                            let h = r.bottom - r.top;
                            if w >= 6 && h >= 6 && w <= 2500 && h <= 1400 {
                                let name = if is_password {
                                    "Password field".to_string()
                                } else {
                                    el.CurrentName()
                                        .map(|s| s.to_string())
                                        .unwrap_or_default()
                                        .trim()
                                        .chars()
                                        .take(64)
                                        .collect()
                                };
                                let automation_id = if is_password {
                                    String::new()
                                } else {
                                    el.CurrentAutomationId()
                                        .map(|s| s.to_string())
                                        .unwrap_or_default()
                                        .trim()
                                        .chars()
                                        .take(40)
                                        .collect()
                                };

                                if !name.is_empty() || !automation_id.is_empty() {
                                    let cx = r.left + w / 2;
                                    let cy = r.top + h / 2;
                                    let center_norm1000 = frame.physical_to_norm1000(cx, cy);
                                    out.push(UiElementSummary {
                                        name,
                                        control_type: label.to_string(),
                                        automation_id,
                                        rect: ScreenRect {
                                            x: r.left,
                                            y: r.top,
                                            width: w,
                                            height: h,
                                        },
                                        center_norm1000,
                                        enabled,
                                        is_password,
                                    });
                                }
                            }
                        }
                    }
                }
            }

            if is_password {
                continue;
            }

            if let Ok(mut child) = walker.GetFirstChildElement(&el) {
                let mut siblings = 0usize;
                loop {
                    queue.push_back((child.clone(), depth + 1));
                    siblings += 1;
                    if siblings >= 40 || Instant::now() >= deadline {
                        break;
                    }
                    match walker.GetNextSiblingElement(&child) {
                        Ok(next) => child = next,
                        Err(_) => break,
                    }
                }
            }
        }
    }

    /// Deterministically invokes an unambiguous UI Automation control in the active or
    /// targeted window using native UIA patterns (Invoke, Toggle, SelectionItem, ExpandCollapse,
    /// or SetFocus) without moving the pointer. Refuses password fields and risky labels.
    pub fn invoke_nearby_control(
        target_hwnd: Option<isize>,
        control_name: &str,
        sensitive_apps: &[String],
    ) -> Result<NearbyInvokeResult> {
        let wanted = control_name.trim().to_lowercase();
        if wanted.is_empty() {
            return Ok(NearbyInvokeResult::NotFound);
        }

        unsafe {
            let hwnd = match target_hwnd {
                Some(h) if h != 0 => HWND(h as *mut core::ffi::c_void),
                _ => GetForegroundWindow(),
            };
            if hwnd.0.is_null() {
                return Ok(NearbyInvokeResult::NotFound);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let exe = process_exe(pid);
            if sensitive_apps.iter().any(|s| s.eq_ignore_ascii_case(&exe)) {
                return Ok(NearbyInvokeResult::RequiresConfirmation {
                    label: control_name.to_string(),
                    reason: format!("Target window ({exe}) is marked as a sensitive app."),
                });
            }

            let _com = ComGuard(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
            let uia: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| anyhow!("UIA init failed: {e}"))?;
            let cache = build_cache_request(&uia)
                .map_err(|e| anyhow!("UIA cache request failed: {e}"))?;
            let root = uia
                .ElementFromHandleBuildCache(hwnd, &cache)
                .map_err(|e| anyhow!("UIA root lookup failed: {e}"))?;

            let mut exact: Vec<(IUIAutomationElement, String, &'static str)> = Vec::new();
            let mut partial: Vec<(IUIAutomationElement, String, &'static str)> = Vec::new();
            let deadline = Instant::now() + Duration::from_millis(160);
            let mut visited = 0usize;

            find_matching_controls(
                &root,
                &wanted,
                deadline,
                0,
                &mut visited,
                &mut exact,
                &mut partial,
            );

            let mut candidates = if !exact.is_empty() { exact } else { partial };
            if candidates.is_empty() {
                return Ok(NearbyInvokeResult::NotFound);
            }
            if candidates.len() > 1 {
                let labels: Vec<String> = candidates
                    .iter()
                    .take(4)
                    .map(|(_, name, ct)| format!("{name} ({ct})"))
                    .collect();
                return Ok(NearbyInvokeResult::Ambiguous(labels));
            }

            let (el, label, ct) = candidates.remove(0);
            if is_risky_control_label(&label) {
                return Ok(NearbyInvokeResult::RequiresConfirmation {
                    label: label.clone(),
                    reason: format!(
                        "Control \"{label}\" looks consequential and requires confirmation."
                    ),
                });
            }

            if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                p.Invoke().map_err(|e| anyhow!("Invoke failed: {e}"))?;
                return Ok(NearbyInvokeResult::Invoked {
                    label,
                    control_type: ct.to_string(),
                    pattern: "Invoke",
                });
            }
            if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                p.Toggle().map_err(|e| anyhow!("Toggle failed: {e}"))?;
                return Ok(NearbyInvokeResult::Invoked {
                    label,
                    control_type: ct.to_string(),
                    pattern: "Toggle",
                });
            }
            if let Ok(p) = el
                .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
            {
                p.Select().map_err(|e| anyhow!("Select failed: {e}"))?;
                return Ok(NearbyInvokeResult::Invoked {
                    label,
                    control_type: ct.to_string(),
                    pattern: "SelectionItem",
                });
            }
            if let Ok(p) = el
                .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
            {
                let _ = p.Expand();
                return Ok(NearbyInvokeResult::Invoked {
                    label,
                    control_type: ct.to_string(),
                    pattern: "ExpandCollapse",
                });
            }
            if el.SetFocus().is_ok() {
                return Ok(NearbyInvokeResult::Invoked {
                    label,
                    control_type: ct.to_string(),
                    pattern: "SetFocus",
                });
            }

            Ok(NearbyInvokeResult::NotFound)
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn find_matching_controls(
        el: &IUIAutomationElement,
        wanted: &str,
        deadline: Instant,
        depth: usize,
        visited: &mut usize,
        exact: &mut Vec<(IUIAutomationElement, String, &'static str)>,
        partial: &mut Vec<(IUIAutomationElement, String, &'static str)>,
    ) {
        if *visited >= MAX_CACHE_NODES || depth > MAX_CACHE_DEPTH || Instant::now() >= deadline {
            return;
        }
        *visited += 1;

        let is_password = el.CachedIsPassword().map(|b| b.as_bool()).unwrap_or(false);
        if is_password {
            return;
        }

        if let Ok(ct) = el.CachedControlType() {
            if let Some(label_ct) = control_type_label(ct.0) {
                let enabled = el.CachedIsEnabled().map(|b| b.as_bool()).unwrap_or(false);
                let offscreen = el.CachedIsOffscreen().map(|b| b.as_bool()).unwrap_or(false);
                if enabled && !offscreen {
                    let name = el
                        .CachedName()
                        .map(|s| s.to_string())
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    let name_lc = name.to_lowercase();
                    if !name_lc.is_empty() {
                        if name_lc == wanted {
                            exact.push((el.clone(), name, label_ct));
                        } else if name_lc.contains(wanted) && wanted.len() >= 3 {
                            partial.push((el.clone(), name, label_ct));
                        }
                    }
                }
            }
        }

        if let Ok(children) = el.GetCachedChildren() {
            let count = children.Length().unwrap_or(0);
            for i in 0..count {
                if *visited >= MAX_CACHE_NODES || Instant::now() >= deadline {
                    break;
                }
                if let Ok(child) = children.GetElement(i) {
                    find_matching_controls(&child, wanted, deadline, depth + 1, visited, exact, partial);
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_uia {
    use super::*;
    pub fn inspect_window(target_hwnd: Option<isize>, frame: &CapturedFrame) -> WindowInspection {
        WindowInspection {
            hwnd: target_hwnd.unwrap_or(0),
            app_exe: frame.app_exe.clone(),
            title: frame.window_title.clone(),
            is_elevated: false,
            elements: Vec::new(),
            inspect_ms: 0,
        }
    }
    pub fn process_start_time(_pid: u32) -> u64 {
        0
    }
    pub fn invoke_nearby_control(
        _target_hwnd: Option<isize>,
        _control_name: &str,
        _sensitive_apps: &[String],
    ) -> Result<NearbyInvokeResult> {
        Ok(NearbyInvokeResult::NotFound)
    }
}

pub use win_uia::{inspect_window, invoke_nearby_control, process_start_time};

/// Formats a compact, token-efficient Windows UI Automation summary to ground
/// the planner's clicks on a 0..1000 grid.
pub fn format_uia_hints(inspection: &WindowInspection, max_items: usize) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Active window: \"{}\" ({}){}",
        crate::agent::privacy::redact(&inspection.title),
        inspection.app_exe,
        if inspection.is_elevated {
            " [ELEVATED / ADMIN - SendInput may be blocked by Windows UIPI]"
        } else {
            ""
        }
    ));
    if !inspection.elements.is_empty() {
        let items: Vec<String> = inspection
            .elements
            .iter()
            .filter(|element| !element.is_password)
            .take(max_items)
            .map(|e| {
                let label = if !e.name.is_empty() {
                    e.name.as_str()
                } else {
                    e.automation_id.as_str()
                };
                format!(
                    "[{} \"{}\" @({}, {})]",
                    e.control_type, crate::agent::privacy::redact(label), e.center_norm1000.0, e.center_norm1000.1
                )
            })
            .collect();
        lines.push(format!("UI controls (0..1000 grid): {}", items.join(" ")));
    }
    lines.join("\n")
}

#[cfg(target_os = "windows")]
pub(crate) use win_uia::is_process_elevated;
