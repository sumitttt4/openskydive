use crate::agent::capture::{CapturedFrame, ScreenRect};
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

#[cfg(target_os = "windows")]
mod win_uia {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{CloseHandle, HWND};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, UIA_ButtonControlTypeId,
        UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId, UIA_EditControlTypeId,
        UIA_HyperlinkControlTypeId, UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId,
        UIA_RadioButtonControlTypeId, UIA_TabItemControlTypeId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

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

    pub fn inspect_window(target_hwnd: Option<isize>, frame: &CapturedFrame) -> WindowInspection {
        let t0 = Instant::now();
        let deadline = t0 + Duration::from_millis(90);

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
            let com_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let should_uninit = com_hr.is_ok();

            if let Ok(uia) =
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            {
                if let Ok(root) = uia.ElementFromHandle(hwnd) {
                    if let Ok(walker) = uia.ControlViewWalker() {
                        collect_bfs(
                            &walker,
                            root,
                            frame,
                            deadline,
                            55,
                            &mut elements,
                        );
                    }
                }
            }

            if should_uninit {
                CoUninitialize();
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

            if let Ok(ct) = el.CurrentControlType() {
                if let Some(label) = control_type_label(ct.0) {
                    let is_password = el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false);
                    let enabled = el.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true);
                    let offscreen = el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(false);
                    if !offscreen {
                        if let Ok(r) = el.CurrentBoundingRectangle() {
                            let w = r.right - r.left;
                            let h = r.bottom - r.top;
                            if w >= 6 && h >= 6 && w <= 2500 && h <= 1400 {
                                // Privacy guard: never leak password contents; label only as "Password field".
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
                                let automation_id = el
                                    .CurrentAutomationId()
                                    .map(|s| s.to_string())
                                    .unwrap_or_default()
                                    .trim()
                                    .chars()
                                    .take(40)
                                    .collect::<String>();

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
}

pub use win_uia::inspect_window;

/// Formats a compact, token-efficient Windows UI Automation summary to ground
/// the planner's clicks on a 0..1000 grid.
pub fn format_uia_hints(inspection: &WindowInspection, max_items: usize) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Active window: \"{}\" ({}){}",
        inspection.title,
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
                    e.control_type, label, e.center_norm1000.0, e.center_norm1000.1
                )
            })
            .collect();
        lines.push(format!("UI controls (0..1000 grid): {}", items.join(" ")));
    }
    lines.join("\n")
}

#[cfg(target_os = "windows")]
pub(crate) use win_uia::is_process_elevated;
