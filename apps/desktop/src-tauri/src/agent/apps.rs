//! Cached Windows application discovery, safe launch, focus, and verification.
//!
//! Uses only documented Windows locations (App Paths registry, Start Menu `.lnk`
//! shortcuts, running top-level windows, and known PATH executables). Never runs
//! arbitrary shell commands and never auto-launches sensitive/blocked apps.

use anyhow::{anyhow, Result};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CACHE_TTL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationSource {
    AppPaths,
    StartMenu,
    PathExecutable,
    RunningWindow,
    SystemAlias,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApplication {
    pub id: String,
    pub display_name: String,
    pub executable_name: Option<String>,
    pub launch_target: String,
    pub aliases: Vec<String>,
    pub source: ApplicationSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppLookup {
    Found(InstalledApplication),
    Ambiguous(Vec<InstalledApplication>),
    NotFound,
}

#[derive(Debug, Clone)]
pub struct LaunchOutcome {
    pub app_exe: String,
    pub display_name: String,
    pub hwnd: isize,
    pub window_title: String,
    pub already_running: bool,
    pub verified: bool,
    pub elapsed_ms: u64,
}

struct AliasSpec {
    spoken: &'static str,
    display_name: &'static str,
    exe_name: &'static str,
}

const KNOWN_ALIASES: &[AliasSpec] = &[
    AliasSpec { spoken: "chrome", display_name: "Google Chrome", exe_name: "chrome.exe" },
    AliasSpec { spoken: "google chrome", display_name: "Google Chrome", exe_name: "chrome.exe" },
    AliasSpec { spoken: "edge", display_name: "Microsoft Edge", exe_name: "msedge.exe" },
    AliasSpec { spoken: "microsoft edge", display_name: "Microsoft Edge", exe_name: "msedge.exe" },
    AliasSpec { spoken: "firefox", display_name: "Mozilla Firefox", exe_name: "firefox.exe" },
    AliasSpec { spoken: "mozilla firefox", display_name: "Mozilla Firefox", exe_name: "firefox.exe" },
    AliasSpec { spoken: "brave", display_name: "Brave", exe_name: "brave.exe" },
    AliasSpec { spoken: "opera", display_name: "Opera", exe_name: "opera.exe" },
    AliasSpec { spoken: "vivaldi", display_name: "Vivaldi", exe_name: "vivaldi.exe" },
    AliasSpec { spoken: "notepad", display_name: "Notepad", exe_name: "notepad.exe" },
    AliasSpec { spoken: "calculator", display_name: "Calculator", exe_name: "calc.exe" },
    AliasSpec { spoken: "calc", display_name: "Calculator", exe_name: "calc.exe" },
    AliasSpec { spoken: "paint", display_name: "Paint", exe_name: "mspaint.exe" },
    AliasSpec { spoken: "file explorer", display_name: "File Explorer", exe_name: "explorer.exe" },
    AliasSpec { spoken: "explorer", display_name: "File Explorer", exe_name: "explorer.exe" },
    AliasSpec { spoken: "files", display_name: "File Explorer", exe_name: "explorer.exe" },
    AliasSpec { spoken: "vs code", display_name: "Visual Studio Code", exe_name: "code.exe" },
    AliasSpec { spoken: "vscode", display_name: "Visual Studio Code", exe_name: "code.exe" },
    AliasSpec { spoken: "visual studio code", display_name: "Visual Studio Code", exe_name: "code.exe" },
    AliasSpec { spoken: "word", display_name: "Microsoft Word", exe_name: "winword.exe" },
    AliasSpec { spoken: "microsoft word", display_name: "Microsoft Word", exe_name: "winword.exe" },
    AliasSpec { spoken: "excel", display_name: "Microsoft Excel", exe_name: "excel.exe" },
    AliasSpec { spoken: "microsoft excel", display_name: "Microsoft Excel", exe_name: "excel.exe" },
    AliasSpec { spoken: "powerpoint", display_name: "Microsoft PowerPoint", exe_name: "powerpnt.exe" },
    AliasSpec { spoken: "microsoft powerpoint", display_name: "Microsoft PowerPoint", exe_name: "powerpnt.exe" },
    AliasSpec { spoken: "outlook", display_name: "Outlook", exe_name: "olk.exe" },
    AliasSpec { spoken: "teams", display_name: "Microsoft Teams", exe_name: "ms-teams.exe" },
    AliasSpec { spoken: "snipping tool", display_name: "Snipping Tool", exe_name: "snippingtool.exe" },
    AliasSpec { spoken: "spotify", display_name: "Spotify", exe_name: "spotify.exe" },
    AliasSpec { spoken: "discord", display_name: "Discord", exe_name: "discord.exe" },
    AliasSpec { spoken: "slack", display_name: "Slack", exe_name: "slack.exe" },
    AliasSpec { spoken: "zoom", display_name: "Zoom", exe_name: "zoom.exe" },
    AliasSpec { spoken: "notion", display_name: "Notion", exe_name: "notion.exe" },
    AliasSpec { spoken: "whatsapp", display_name: "WhatsApp", exe_name: "whatsapp.exe" },
    AliasSpec { spoken: "telegram", display_name: "Telegram", exe_name: "telegram.exe" },
    AliasSpec { spoken: "vlc", display_name: "VLC", exe_name: "vlc.exe" },
    AliasSpec { spoken: "obs", display_name: "OBS Studio", exe_name: "obs64.exe" },
    AliasSpec { spoken: "obs studio", display_name: "OBS Studio", exe_name: "obs64.exe" },
];

pub const BROWSER_EXES: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
];

struct AppCache {
    refreshed_at: Option<Instant>,
    entries: Vec<InstalledApplication>,
}

static APP_CACHE: Lazy<Mutex<AppCache>> = Lazy::new(|| {
    Mutex::new(AppCache {
        refreshed_at: None,
        entries: Vec::new(),
    })
});

/// Normalizes a spoken or typed application name into clean lowercase tokens.
pub fn normalize_spoken_app(raw: &str) -> String {
    let cleaned: String = raw
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '+' | '.' | '-') {
                c
            } else {
                ' '
            }
        })
        .collect();
    let words: Vec<&str> = cleaned
        .split_whitespace()
        .map(|w| w.trim_matches('.'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut words = words;
    while matches!(words.first().copied(), Some("the" | "my" | "a" | "an")) {
        words.remove(0);
    }
    while matches!(
        words.last().copied(),
        Some("app" | "application" | "program" | "browser" | "window")
    ) {
        words.pop();
    }
    words.join(" ")
}

/// Returns known `(display_name, exe_name)` for a normalized spoken alias.
pub fn known_alias(spoken: &str) -> Option<(&'static str, &'static str)> {
    let norm = normalize_spoken_app(spoken);
    KNOWN_ALIASES
        .iter()
        .find(|a| a.spoken == norm || a.exe_name.strip_suffix(".exe") == Some(norm.as_str()))
        .map(|a| (a.display_name, a.exe_name))
}

/// Returns true if an executable name is a supported web browser.
pub fn is_browser_exe(exe: &str) -> bool {
    BROWSER_EXES.iter().any(|b| b.eq_ignore_ascii_case(exe))
}

/// Refreshes the cached installed-application index if older than 60s (or when forced).
pub fn discover_installed_apps(force_refresh: bool) -> Vec<InstalledApplication> {
    if !force_refresh {
        if let Ok(cache) = APP_CACHE.lock() {
            if cache
                .refreshed_at
                .is_some_and(|at| at.elapsed() < CACHE_TTL && !cache.entries.is_empty())
            {
                return cache.entries.clone();
            }
        }
    }

    let entries = scan_system_apps();
    if let Ok(mut cache) = APP_CACHE.lock() {
        cache.refreshed_at = Some(Instant::now());
        cache.entries = entries.clone();
    }
    entries
}

/// Invalidates the discovery cache (e.g., after an installation or user refresh).
pub fn invalidate_app_cache() {
    if let Ok(mut cache) = APP_CACHE.lock() {
        cache.refreshed_at = None;
    }
}

/// Resolves a spoken application name against a list of discovered applications.
pub fn resolve_in_list(spoken: &str, apps: &[InstalledApplication]) -> AppLookup {
    let norm = normalize_spoken_app(spoken);
    if norm.is_empty() {
        return AppLookup::NotFound;
    }
    let alias_exe = known_alias(&norm).map(|(_, exe)| exe);
    let wanted_words: Vec<&str> = norm.split_whitespace().collect();

    let mut best_score = 0i32;
    let mut best: Vec<InstalledApplication> = Vec::new();

    for app in apps {
        let mut score = 0i32;
        if let Some(exe) = alias_exe {
            if app
                .executable_name
                .as_deref()
                .is_some_and(|e| e.eq_ignore_ascii_case(exe))
            {
                score = score.max(100);
            }
        }
        let disp_norm = normalize_spoken_app(&app.display_name);
        if disp_norm == norm {
            score = score.max(95);
        }
        if app.aliases.iter().any(|a| normalize_spoken_app(a) == norm) {
            score = score.max(90);
        }
        if let Some(exe) = &app.executable_name {
            let stem = exe.strip_suffix(".exe").unwrap_or(exe).to_lowercase();
            if stem == norm || stem == norm.replace(' ', "") {
                score = score.max(92);
            }
        }
        if score == 0 {
            let disp_words: Vec<&str> = disp_norm.split_whitespace().collect();
            if !wanted_words.is_empty() && disp_words.len() >= wanted_words.len() {
                if disp_words.starts_with(&wanted_words) || disp_words.ends_with(&wanted_words) {
                    score = 70;
                } else if wanted_words.iter().all(|w| disp_words.contains(w)) {
                    score = 50;
                }
            }
        }
        if score == 0 {
            continue;
        }
        if score > best_score {
            best_score = score;
            best.clear();
            best.push(app.clone());
        } else if score == best_score {
            // Deduplicate entries pointing to the same executable or launch target.
            let dup = best.iter().any(|existing| {
                existing.launch_target.eq_ignore_ascii_case(&app.launch_target)
                    || (existing.executable_name.is_some()
                        && existing
                            .executable_name
                            .as_deref()
                            .zip(app.executable_name.as_deref())
                            .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)))
            });
            if !dup {
                best.push(app.clone());
            }
        }
    }

    match best.len() {
        0 => AppLookup::NotFound,
        1 => AppLookup::Found(best.remove(0)),
        _ => {
            // Prefer AppPaths / SystemAlias over StartMenu duplicates when display names match.
            best.sort_by_key(|a| match a.source {
                ApplicationSource::AppPaths => 0,
                ApplicationSource::RunningWindow => 1,
                ApplicationSource::StartMenu => 2,
                ApplicationSource::PathExecutable => 3,
                ApplicationSource::SystemAlias => 4,
            });
            let first_name = normalize_spoken_app(&best[0].display_name);
            if best
                .iter()
                .all(|a| normalize_spoken_app(&a.display_name) == first_name)
            {
                AppLookup::Found(best.remove(0))
            } else {
                AppLookup::Ambiguous(best)
            }
        }
    }
}

/// Resolves a spoken application name using the cached Windows discovery index.
pub fn resolve_app(spoken: &str) -> AppLookup {
    // A cold lookup has already scanned the machine. Only refresh an older cache miss.
    let cached = APP_CACHE.lock().is_ok_and(|cache| cache.refreshed_at
        .is_some_and(|at| at.elapsed() < CACHE_TTL && !cache.entries.is_empty()));
    let apps = discover_installed_apps(false);
    match resolve_in_list(spoken, &apps) {
        AppLookup::NotFound if cached => {
            // Retry once with a fresh scan in case the app was just installed.
            let fresh = discover_installed_apps(true);
            resolve_in_list(spoken, &fresh)
        }
        other => other,
    }
}

/// Validates that a launch target is safe (never launches shells, script hosts, or system admin binaries).
pub fn is_safe_launch_target(target: &str) -> bool {
    const HARD_BLOCKED_EXES: &[&str] = &[
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        "wscript.exe",
        "cscript.exe",
        "mshta.exe",
        "rundll32.exe",
        "regsvr32.exe",
        "regedit.exe",
        "bcdedit.exe",
        "diskpart.exe",
        "shutdown.exe",
        "schtasks.exe",
        "certutil.exe",
        "bitsadmin.exe",
        "msiexec.exe",
    ];
    const HARD_BLOCKED_LNK_NAMES: &[&str] = &[
        "command prompt",
        "powershell",
        "registry editor",
        "windows terminal",
    ];
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.len() > 512 || trimmed.chars().any(char::is_control) {
        return false;
    }
    // Apply Windows basename rules even in portable routing tests.
    let path = Path::new(trimmed.rsplit(['/', '\\']).next().unwrap_or_default());
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_deref() {
        Some("exe") => !HARD_BLOCKED_EXES.iter().any(|b| *b == file_name),
        Some("lnk") => !HARD_BLOCKED_LNK_NAMES.iter().any(|b| file_name.contains(b)),
        _ => false,
    }
}

/// Validates an outbound browser URL (strictly `https://` or `http://`, no credentials).
pub fn validate_browser_url(url: &str) -> Result<String> {
    let parsed = reqwest::Url::parse(url.trim())
        .map_err(|_| anyhow!("Invalid web address."))?;
    if !matches!(parsed.scheme(), "https" | "http")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        anyhow::bail!("Only standard HTTP(S) web addresses can be opened.");
    }
    Ok(parsed.to_string())
}

fn scan_system_apps() -> Vec<InstalledApplication> {
    let mut by_key: HashMap<String, InstalledApplication> = HashMap::new();

    // 1. Known aliases via App Paths registry and PATH
    for spec in KNOWN_ALIASES {
        let exe = spec.exe_name;
        if let Some(target) = lookup_app_path_or_which(exe) {
            let key = exe.to_lowercase();
            let entry = by_key.entry(key.clone()).or_insert_with(|| InstalledApplication {
                id: key.clone(),
                display_name: spec.display_name.to_string(),
                executable_name: Some(exe.to_string()),
                launch_target: target,
                aliases: vec![spec.display_name.to_lowercase()],
                source: ApplicationSource::AppPaths,
            });
            if !entry.aliases.iter().any(|a| a == spec.spoken) {
                entry.aliases.push(spec.spoken.to_string());
            }
        }
    }

    // 2. Start Menu .lnk shortcuts
    for lnk in scan_start_menu_shortcuts() {
        let Some(stem) = lnk.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = stem.to_lowercase();
        if lower.contains("uninstall")
            || lower.contains("readme")
            || lower.contains("manual")
            || lower.contains("release notes")
            || lower.contains("documentation")
        {
            continue;
        }
        let target = lnk.to_string_lossy().to_string();
        if !is_safe_launch_target(&target) {
            continue;
        }
        let alias_exe = known_alias(stem).map(|(_, exe)| exe.to_string());
        let id = alias_exe
            .as_deref()
            .map(|e| e.to_lowercase())
            .unwrap_or_else(|| format!("lnk:{lower}"));
        by_key.entry(id.clone()).or_insert_with(|| InstalledApplication {
            id,
            display_name: stem.to_string(),
            executable_name: alias_exe,
            launch_target: target,
            aliases: vec![lower],
            source: ApplicationSource::StartMenu,
        });
    }

    // 3. Currently visible windows (catches portable / Store apps already open)
    for win in crate::agent::capture::list_visible_windows() {
        if win.app_exe.is_empty() {
            continue;
        }
        let key = win.app_exe.to_lowercase();
        by_key.entry(key.clone()).or_insert_with(|| {
            let stem = win
                .app_exe
                .strip_suffix(".exe")
                .unwrap_or(&win.app_exe)
                .to_string();
            InstalledApplication {
                id: key,
                display_name: stem.clone(),
                executable_name: Some(win.app_exe.clone()),
                launch_target: win.app_exe.clone(),
                aliases: vec![stem.to_lowercase()],
                source: ApplicationSource::RunningWindow,
            }
        });
    }

    let mut list: Vec<InstalledApplication> = by_key.into_values().collect();
    list.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    list
}

fn scan_start_menu_shortcuts() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for var in ["APPDATA", "PROGRAMDATA"] {
        if let Some(val) = std::env::var_os(var) {
            let p = PathBuf::from(val)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs");
            if p.is_dir() {
                roots.push(p);
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        collect_lnk_recursive(&root, 0, &mut out);
    }
    out
}

fn collect_lnk_recursive(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 || out.len() >= 400 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_lnk_recursive(&path, depth + 1, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        {
            out.push(path);
        }
    }
}

fn lookup_app_path_or_which(exe: &str) -> Option<String> {
    #[cfg(target_os = "windows")]
    if let Some(path) = win_apps::reg_app_path(exe) {
        if Path::new(&path).is_file() {
            return Some(path);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(sys) = std::env::var_os("SystemRoot") {
            let candidate = PathBuf::from(sys).join("System32").join(exe);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}

/// Checks whether a browser or app exe is blocked by the user's sensitive-app list.
pub fn is_sensitive_app(exe: &str, sensitive_apps: &[String]) -> bool {
    sensitive_apps
        .iter()
        .any(|s| s.trim().eq_ignore_ascii_case(exe.trim()))
}

/// Focuses an existing window of `app` or launches it, then waits until its window
/// is confirmed visible and in the foreground (cancelling promptly if `cancelled()` fires).
pub async fn launch_or_focus_app(
    app: &InstalledApplication,
    focus_only: bool,
    cancelled: &(dyn Fn() -> bool + Send + Sync),
) -> Result<LaunchOutcome> {
    let started = Instant::now();
    let expected_exe = app.executable_name.as_deref().unwrap_or("");

    if cancelled() { anyhow::bail!("Stopped before opening the application."); }
    // 1. Check if an instance is already running (visible or minimized).
    if !expected_exe.is_empty() {
        #[cfg(target_os = "windows")]
        if let Some((hwnd, title)) = win_apps::focus_existing_window(expected_exe) {
            // Windows can finish restoring a minimized window after the focus call returns.
            for _ in 0..15 {
                if cancelled() { anyhow::bail!("Stopped while restoring the window."); }
                if crate::agent::capture::foreground_hwnd() == hwnd { break; }
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
            let verified = crate::agent::capture::foreground_hwnd() == hwnd;
            return Ok(LaunchOutcome {
                app_exe: expected_exe.to_string(),
                display_name: app.display_name.clone(),
                hwnd,
                window_title: title,
                already_running: true,
                verified,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }
    }

    if focus_only {
        return Err(anyhow!(
            "{} is not currently open.",
            app.display_name
        ));
    }

    if !is_safe_launch_target(&app.launch_target) {
        return Err(anyhow!(
            "Refused to launch unverified target for {}.",
            app.display_name
        ));
    }

    // 2. Launch the validated executable or shortcut without a shell.
    #[cfg(target_os = "windows")]
    win_apps::shell_open_target(&app.launch_target, None)?;

    // Only URL opens may treat an unspecified executable as the default browser.
    if expected_exe.is_empty() {
        return Ok(LaunchOutcome {
            app_exe: String::new(), display_name: app.display_name.clone(), hwnd: 0,
            window_title: String::new(), already_running: false, verified: false,
            elapsed_ms: started.elapsed().as_millis() as u64,
        });
    }

    // 3. Poll until the launched window appears and reaches foreground (bounded 4.5s).
    let outcome = wait_for_app_window(
        expected_exe,
        &app.display_name,
        None,
        Duration::from_millis(4500),
        cancelled,
        started,
    )
    .await?;

    Ok(outcome)
}

/// Opens a validated HTTPS URL in a specific browser (if requested and installed) or
/// the user's default Windows browser, then verifies the foreground browser and its address bar.
pub async fn open_url_in_browser(
    browser_spoken: Option<&str>,
    url: &str,
    verify_keywords: &[String],
    cancelled: &(dyn Fn() -> bool + Send + Sync),
) -> Result<LaunchOutcome> {
    let started = Instant::now();
    let valid_url = validate_browser_url(url)?;
    if cancelled() { anyhow::bail!("Stopped before opening the browser."); }

    let browser_app = match browser_spoken {
        Some(name) => match resolve_app(name) {
            AppLookup::Found(app) => Some(app),
            AppLookup::Ambiguous(list) => {
                let names: Vec<String> = list.into_iter().map(|a| a.display_name).collect();
                return Err(anyhow!(
                    "Multiple browsers matched ({}). Specify which one to open.",
                    names.join(", ")
                ));
            }
            AppLookup::NotFound => {
                return Err(anyhow!(
                    "Could not find {name} installed on this PC."
                ));
            }
        },
        None => None,
    };

    // A site that is already open is faster to switch to, and keeps its drafts and place.
    if let Some(host) = site_root(&valid_url) {
        let exe = browser_app.as_ref().and_then(|a| a.executable_name.clone()).unwrap_or_default();
        let words = verify_keywords.to_vec();
        let found = tokio::task::spawn_blocking(move || crate::agent::uia::switch_to_tab(&exe, &words, &host)).await.ok().flatten();
        if let Some((hwnd, app_exe, window_title)) = found {
            return Ok(LaunchOutcome {
                app_exe, display_name: "Browser".into(), hwnd, window_title, already_running: true, verified: true,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }
        if cancelled() { return Err(anyhow!("Stopped before the site opened.")); }
    }

    if cancelled() { anyhow::bail!("Stopped before opening the browser."); }
    #[cfg(target_os = "windows")]
    {
        if let Some(app) = &browser_app {
            if !is_safe_launch_target(&app.launch_target) {
                return Err(anyhow!("Refused unverified browser path."));
            }
            win_apps::shell_open_target(&app.launch_target, Some(&valid_url))?;
        } else {
            win_apps::shell_open_url(&valid_url)?;
        }
    }

    let expected_exe = browser_app
        .as_ref()
        .and_then(|a| a.executable_name.as_deref())
        .unwrap_or("");
    let display = browser_app
        .as_ref()
        .map(|a| a.display_name.as_str())
        .unwrap_or("Browser");

    wait_for_app_window(
        expected_exe,
        display,
        Some(&valid_url),
        Duration::from_millis(5500),
        cancelled,
        started,
    )
    .await
}

/// The host of a site's front page. A longer address must open as asked, so it gives None.
pub fn site_root(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    (path.is_empty() && !host.is_empty() && !host.contains(['?', '#', '@']))
        .then(|| host.trim_start_matches("www.").to_lowercase())
}

/// Whether an address bar shows a page on this host. Browsers may hide "https://" and "www.".
pub fn address_on_host(address: &str, host: &str) -> bool {
    let a = address.trim().to_lowercase();
    let a = a.split_once("://").map_or(a.as_str(), |(_, rest)| rest);
    let shown = a.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && shown.trim_start_matches("www.") == host
}

/// Check the requested destination, including a search query or explicit path.
pub fn address_matches(shown: &str, requested: &str) -> bool {
    let shown = shown.trim();
    let address = if shown.contains("://") { shown.to_owned() } else { format!("https://{shown}") };
    let (Ok(got), Ok(want)) = (reqwest::Url::parse(&address), reqwest::Url::parse(requested)) else {
        return false;
    };
    let host = |url: &reqwest::Url| url.host_str().unwrap_or("").trim_start_matches("www.").to_owned();
    matches!(got.scheme(), "http" | "https") && !host(&want).is_empty() && host(&got) == host(&want)
        && got.port() == want.port() && got.username().is_empty() && got.password().is_none()
        && (want.path() == "/" || got.path().trim_end_matches('/') == want.path().trim_end_matches('/'))
        && want.query_pairs().all(|pair| got.query_pairs().any(|actual| actual == pair))
        && (want.fragment().is_none() || want.fragment() == got.fragment())
}

#[test]
fn verifies_browser_address_including_the_query() {
    let search = "https://www.google.com/search?q=red+fox";
    assert!(address_matches("google.com/search?q=red%20fox&source=chrome", search));
    assert!(!address_matches("google.com/search?q=other", search));
    assert!(!address_matches("google.com.example.com/search?q=red+fox", search));
    assert!(!address_matches("github.com/other", "https://github.com/project"));
    assert!(address_matches("github.com/project/", "https://github.com/project"));
}

/// Whether a tab title names the site: "Inbox (3) - Gmail" does, "gmail tips - Google Search" doesn't.
pub fn tab_names_site(title: &str, words: &[String]) -> bool {
    let t = title.to_lowercase();
    if t.contains("google search") || t.contains(" - bing") { return false; }
    t.split([ '|', '·', '-', '–', '—' ]).map(str::trim).any(|part| words.iter().any(|w| {
        let w = w.trim().to_lowercase();
        !w.is_empty() && (part == w || part.ends_with(&format!(" {w}")))
    }))
}

async fn wait_for_app_window(
    expected_exe: &str,
    display_name: &str,
    destination: Option<&str>,
    budget: Duration,
    cancelled: &(dyn Fn() -> bool + Send + Sync),
    started: Instant,
) -> Result<LaunchOutcome> {
    let deadline = Instant::now() + budget;
    let mut best_match: Option<(isize, String, String)> = None;

    while Instant::now() < deadline {
        if cancelled() {
            return Err(anyhow!("Stopped before {} finished opening.", display_name));
        }
        let fg = crate::agent::capture::foreground_hwnd();
        let windows = crate::agent::capture::list_visible_windows();
        let matching = windows.iter().filter(|w| {
            let exe_ok = if !expected_exe.is_empty() {
                w.app_exe.eq_ignore_ascii_case(expected_exe)
            } else {
                is_browser_exe(&w.app_exe)
            };
            exe_ok
        }).min_by_key(|w| w.hwnd != fg);

        if let Some(w) = matching {
            let is_fg = w.hwnd == fg;
            best_match = Some((w.hwnd, w.app_exe.clone(), w.title.clone()));
            let destination_ok = match destination {
                None => true,
                Some(url) if is_fg && is_browser_exe(&w.app_exe) => {
                    let (hwnd, url) = (w.hwnd, url.to_owned());
                    let check = tokio::task::spawn_blocking(move || crate::agent::uia::browser_at(hwnd, &url));
                    match tokio::time::timeout(Duration::from_millis(750), check).await {
                        Ok(Ok(found)) => found,
                        _ => break, // Never pile up UIA calls against a hung window.
                    }
                }
                _ => false,
            };
            if is_fg && destination_ok && !cancelled() && crate::agent::capture::foreground_hwnd()==w.hwnd {
                return Ok(LaunchOutcome {
                    app_exe: w.app_exe.clone(),
                    display_name: display_name.to_string(),
                    hwnd: w.hwnd,
                    window_title: w.title.clone(),
                    already_running: false,
                    verified: true,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                });
            }
        }
        tokio::time::sleep(Duration::from_millis(90)).await;
    }

    if let Some((hwnd, exe, title)) = best_match {
        // Window opened, though destination title may still be loading or not foreground.
        return Ok(LaunchOutcome {
            app_exe: exe,
            display_name: display_name.to_string(),
            hwnd,
            window_title: title,
            already_running: false,
            verified: false,
            elapsed_ms: started.elapsed().as_millis() as u64,
        });
    }

    Ok(LaunchOutcome {
        app_exe: expected_exe.to_string(),
        display_name: display_name.to_string(),
        hwnd: 0,
        window_title: String::new(),
        already_running: false,
        verified: false,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// Safe, strictly read-only speculative preparation while the user is speaking.
/// Never launches processes, clicks, types, or shares screen content.
pub async fn prewarm_speculative(app_name: Option<&str>, host: Option<&str>) {
    if let Some(name) = app_name {
        let name = name.to_string();
        let _ = tokio::task::spawn_blocking(move || {
            let _ = resolve_app(&name);
        })
        .await;
    }
    if let Some(h) = host {
        if !h.is_empty() && h.len() <= 253 && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
            let _ = tokio::time::timeout(
                Duration::from_millis(800),
                tokio::net::lookup_host((h, 443)),
            )
            .await;
        }
    }
}

#[cfg(target_os = "windows")]
mod win_apps {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOWNORMAL,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    pub fn reg_app_path(exe: &str) -> Option<String> {
        let subkey = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe}"
        );
        let wide_sub = to_wide(&subkey);
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            let mut key = HKEY::default();
            let opened = unsafe {
                RegOpenKeyExW(hive, PCWSTR(wide_sub.as_ptr()), 0, KEY_READ, &mut key)
            };
            if opened.is_err() {
                continue;
            }
            let mut value_type = REG_VALUE_TYPE::default();
            let mut size = 0u32;
            let q1 = unsafe {
                RegQueryValueExW(key, PCWSTR::null(), None, Some(&mut value_type), None, Some(&mut size))
            };
            let result = if q1.is_ok()
                && size > 2
                && (value_type == REG_SZ || value_type == REG_EXPAND_SZ)
            {
                let mut buf = vec![0u8; size as usize];
                let q2 = unsafe {
                    RegQueryValueExW(
                        key,
                        PCWSTR::null(),
                        None,
                        Some(&mut value_type),
                        Some(buf.as_mut_ptr()),
                        Some(&mut size),
                    )
                };
                if q2.is_ok() {
                    let u16s: Vec<u16> = buf[..(size as usize)]
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .take_while(|&c| c != 0)
                        .collect();
                    let raw = String::from_utf16_lossy(&u16s).trim().trim_matches('"').to_string();
                    if !raw.is_empty() { Some(raw) } else { None }
                } else {
                    None
                }
            } else {
                None
            };
            let _ = unsafe { RegCloseKey(key) };
            if result.is_some() {
                return result;
            }
        }
        None
    }

    pub fn shell_open_target(target: &str, args: Option<&str>) -> Result<()> {
        let wide_target = to_wide(target);
        let wide_args = args.map(to_wide);
        let params = wide_args
            .as_ref()
            .map(|v| PCWSTR(v.as_ptr()))
            .unwrap_or(PCWSTR::null());
        let res = unsafe {
            ShellExecuteW(
                HWND(std::ptr::null_mut()),
                w!("open"),
                PCWSTR(wide_target.as_ptr()),
                params,
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            return Err(anyhow!(
                "Windows could not start this application (code {}).",
                res.0 as isize
            ));
        }
        Ok(())
    }

    pub fn shell_open_url(url: &str) -> Result<()> {
        let wide = to_wide(url);
        let res = unsafe {
            ShellExecuteW(
                HWND(std::ptr::null_mut()),
                w!("open"),
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            return Err(anyhow!(
                "Windows could not open the web address in your default browser."
            ));
        }
        Ok(())
    }

    struct FindState {
        want_exe: String,
        found: Option<(HWND, String, bool)>,
    }

    fn exe_for_pid(pid: u32) -> Option<String> {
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
            Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
        }
    }

    pub fn focus_existing_window(want_exe: &str) -> Option<(isize, String)> {
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let state = &mut *(lparam.0 as *mut FindState);
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == std::process::id() {
                return BOOL(1);
            }
            let Some(exe) = exe_for_pid(pid) else {
                return BOOL(1);
            };
            if !exe.eq_ignore_ascii_case(&state.want_exe) {
                return BOOL(1);
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return BOOL(1);
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let n = GetWindowTextW(hwnd, &mut buf);
            let title = String::from_utf16_lossy(&buf[..n as usize]);
            if title.trim().is_empty() {
                return BOOL(1);
            }
            let iconic = IsIconic(hwnd).as_bool();
            state.found = Some((hwnd, title, iconic));
            BOOL(0) // Stop at topmost matching window
        }

        let mut state = FindState {
            want_exe: want_exe.to_lowercase(),
            found: None,
        };
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut state as *mut _ as isize));
            if let Some((hwnd, title, iconic)) = state.found {
                if iconic {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
                return Some((hwnd.0 as isize, title));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_apps() -> Vec<InstalledApplication> {
        vec![
            InstalledApplication {
                id: "chrome.exe".into(),
                display_name: "Google Chrome".into(),
                executable_name: Some("chrome.exe".into()),
                launch_target: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe".into(),
                aliases: vec!["chrome".into(), "google chrome".into()],
                source: ApplicationSource::AppPaths,
            },
            InstalledApplication {
                id: "msedge.exe".into(),
                display_name: "Microsoft Edge".into(),
                executable_name: Some("msedge.exe".into()),
                launch_target: "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe".into(),
                aliases: vec!["edge".into(), "microsoft edge".into()],
                source: ApplicationSource::AppPaths,
            },
            InstalledApplication {
                id: "notepad.exe".into(),
                display_name: "Notepad".into(),
                executable_name: Some("notepad.exe".into()),
                launch_target: "C:\\Windows\\System32\\notepad.exe".into(),
                aliases: vec!["notepad".into()],
                source: ApplicationSource::AppPaths,
            },
            InstalledApplication {
                id: "lnk:zoom workplace".into(),
                display_name: "Zoom Workplace".into(),
                executable_name: None,
                launch_target: "C:\\Users\\Test\\Start Menu\\Zoom Workplace.lnk".into(),
                aliases: vec!["zoom workplace".into()],
                source: ApplicationSource::StartMenu,
            },
        ]
    }

    #[test]
    fn normalizes_spoken_names_and_strips_filler_words() {
        assert_eq!(normalize_spoken_app("the Google Chrome browser"), "google chrome");
        assert_eq!(normalize_spoken_app("my Notepad app!"), "notepad");
        assert_eq!(normalize_spoken_app("VS Code."), "vs code");
    }

    #[test]
    fn resolves_installed_apps_and_rejects_missing() {
        let apps = sample_apps();
        match resolve_in_list("Chrome", &apps) {
            AppLookup::Found(a) => assert_eq!(a.executable_name.as_deref(), Some("chrome.exe")),
            other => panic!("expected chrome, got {other:?}"),
        }
        match resolve_in_list("Zoom", &apps) {
            AppLookup::Found(a) => assert_eq!(a.display_name, "Zoom Workplace"),
            other => panic!("expected zoom, got {other:?}"),
        }
        assert_eq!(resolve_in_list("Photoshop", &apps), AppLookup::NotFound);
    }

    #[test]
    fn reuses_a_tab_only_for_the_same_site() {
        assert_eq!(site_root("https://www.youtube.com").as_deref(), Some("youtube.com"));
        assert_eq!(site_root("https://github.com/").as_deref(), Some("github.com"));
        assert_eq!(site_root("https://www.google.com/search?q=x"), None);
        assert!(address_on_host("mail.google.com/mail/u/0/#inbox", "mail.google.com"));
        assert!(address_on_host("https://www.youtube.com/watch?v=1", "youtube.com"));
        assert!(!address_on_host("google.com/search?q=youtube.com", "youtube.com"));
        assert!(!address_on_host("notgithub.com", "github.com"));
        let gmail = ["gmail".to_string()];
        assert!(tab_names_site("Inbox (3) - me@example.com - Gmail", &gmail));
        assert!(!tab_names_site("gmail tips - Google Search", &gmail));
        assert!(tab_names_site("Google Calendar - Week of May 4", &["calendar".to_string()]));
    }

    #[test]
    fn validates_launch_targets_and_browser_urls() {
        assert!(is_safe_launch_target("C:\\Program Files\\Google\\Chrome\\chrome.exe"));
        assert!(is_safe_launch_target("C:\\Users\\Me\\Chrome.lnk"));
        assert!(!is_safe_launch_target("cmd.exe /c dir"));
        assert!(!is_safe_launch_target("C:\\Windows\\System32\\cmd.exe"));
        assert!(!is_safe_launch_target("C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"));
        assert!(!is_safe_launch_target("C:\\Users\\Me\\Start Menu\\Command Prompt.lnk"));
        assert!(!is_safe_launch_target("C:\\Users\\Me\\Start Menu\\Windows PowerShell.lnk"));
        assert!(!is_safe_launch_target("C:\\temp\\script.ps1"));
        assert!(!is_safe_launch_target("C:\\temp\\run.bat"));

        assert!(validate_browser_url("https://github.com").is_ok());
        assert!(validate_browser_url("file:///C:/Windows/System32").is_err());
        assert!(validate_browser_url("javascript:alert(1)").is_err());
        assert!(validate_browser_url("https://user:pass@github.com").is_err());
    }
}
