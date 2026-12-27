//! Deterministic intent router and read-only speculative intent predictor.
//!
//! Routes predictable Windows commands (app launch/focus, browser URL & search
//! navigation, safe keyboard/scroll navigation, window management, unambiguous
//! nearby UI controls, local reminders, and stop/pause) locally with zero model
//! calls whenever the active execution mode and safety policy permit.

use crate::agent::apps::{known_alias, normalize_spoken_app};
use crate::agent::executor::AgentMode;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStrategy {
    LocalCommand,
    NearbyUiControl,
    BrowserNavigation,
    ApplicationLaunch,
    WindowManagement,
    LocalReminder,
    AiPlanning,
    UserClarification,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalAction {
    Stop,
    Pause,
    KeyCombo {
        keys: Vec<String>,
        browser_only: bool,
        summary: String,
    },
    Scroll {
        dy: i32,
        summary: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutedPlan {
    Capabilities,
    Create(super::files::Creation),
    Local(LocalAction),
    NearbyControl {
        control_name: String,
    },
    BrowserNavigation {
        browser: Option<String>,
        url: String,
        label: String,
        verify_keywords: Vec<String>,
    },
    ApplicationLaunch {
        app_name: String,
        focus_only: bool,
    },
    /// Launches/focuses a known app locally as step 1, then hands the remaining
    /// goal to AI planning once the app window is verified ready.
    CompoundLaunchThenPlan {
        app_name: String,
        follow_up_task: String,
    },
    WindowManagement {
        keys: Vec<String>,
        summary: String,
    },
    LocalReminder {
        raw: String,
    },
    AiPlanning {
        task: String,
    },
    UserClarification {
        question: String,
        options: Vec<String>,
    },
    Blocked {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteDecision {
    pub strategy: ExecutionStrategy,
    pub plan: RoutedPlan,
    pub normalized_input: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeculativeHint {
    pub app_name: Option<String>,
    pub host: Option<String>,
}

struct KnownSite {
    aliases: &'static [&'static str],
    label: &'static str,
    url: &'static str,
    host: &'static str,
    verify: &'static [&'static str],
}

const KNOWN_SITES: &[KnownSite] = &[
    KnownSite {
        aliases: &["youtube studio", "yt studio"],
        label: "YouTube Studio",
        url: "https://studio.youtube.com",
        host: "studio.youtube.com",
        verify: &["youtube studio", "studio"],
    },
    KnownSite {
        aliases: &["youtube music", "yt music"],
        label: "YouTube Music",
        url: "https://music.youtube.com",
        host: "music.youtube.com",
        verify: &["youtube music"],
    },
    KnownSite {
        aliases: &["youtube"],
        label: "YouTube",
        url: "https://www.youtube.com",
        host: "www.youtube.com",
        verify: &["youtube"],
    },
    KnownSite {
        aliases: &["github", "git hub"],
        label: "GitHub",
        url: "https://github.com",
        host: "github.com",
        verify: &["github"],
    },
    KnownSite {
        aliases: &["gmail", "google mail"],
        label: "Gmail",
        url: "https://mail.google.com",
        host: "mail.google.com",
        verify: &["gmail", "inbox", "mail"],
    },
    KnownSite {
        aliases: &["google docs", "docs"],
        label: "Google Docs",
        url: "https://docs.google.com",
        host: "docs.google.com",
        verify: &["google docs", "docs"],
    },
    KnownSite {
        aliases: &["google drive", "drive"],
        label: "Google Drive",
        url: "https://drive.google.com",
        host: "drive.google.com",
        verify: &["google drive", "drive"],
    },
    KnownSite {
        aliases: &["google calendar"],
        label: "Google Calendar",
        url: "https://calendar.google.com",
        host: "calendar.google.com",
        verify: &["calendar"],
    },
    KnownSite {
        aliases: &["google"],
        label: "Google",
        url: "https://www.google.com",
        host: "www.google.com",
        verify: &["google"],
    },
    KnownSite {
        aliases: &["chatgpt", "chat gpt"],
        label: "ChatGPT",
        url: "https://chatgpt.com",
        host: "chatgpt.com",
        verify: &["chatgpt"],
    },
    KnownSite {
        aliases: &["claude"],
        label: "Claude",
        url: "https://claude.ai",
        host: "claude.ai",
        verify: &["claude"],
    },
    KnownSite {
        aliases: &["reddit"],
        label: "Reddit",
        url: "https://www.reddit.com",
        host: "www.reddit.com",
        verify: &["reddit"],
    },
    KnownSite {
        aliases: &["wikipedia"],
        label: "Wikipedia",
        url: "https://www.wikipedia.org",
        host: "www.wikipedia.org",
        verify: &["wikipedia"],
    },
    KnownSite {
        aliases: &["linkedin", "linked in"],
        label: "LinkedIn",
        url: "https://www.linkedin.com",
        host: "www.linkedin.com",
        verify: &["linkedin"],
    },
    KnownSite {
        aliases: &["amazon"],
        label: "Amazon",
        url: "https://www.amazon.com",
        host: "www.amazon.com",
        verify: &["amazon"],
    },
    KnownSite {
        aliases: &["netflix"],
        label: "Netflix",
        url: "https://www.netflix.com",
        host: "www.netflix.com",
        verify: &["netflix"],
    },
    KnownSite {
        aliases: &["stack overflow", "stackoverflow"],
        label: "Stack Overflow",
        url: "https://stackoverflow.com",
        host: "stackoverflow.com",
        verify: &["stack overflow"],
    },
    KnownSite {
        aliases: &["whatsapp web"],
        label: "WhatsApp Web",
        url: "https://web.whatsapp.com",
        host: "web.whatsapp.com",
        verify: &["whatsapp"],
    },
];

static POLITE_LEAD_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:hey\s+skydive[\s,]*|please[\s,]+|ok(?:ay)?[\s,]+|can\s+you[\s,]+|could\s+you[\s,]+|would\s+you[\s,]+)+").unwrap()
});

static TRAILING_POLITE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i),?\s+(?:please|for\s+me|right\s+now|now)$").unwrap());

static NEGATION_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:don'?t|do\s+not|never|stop\s+trying\s+to|do\s+not\s+ever)\b").unwrap()
});

static QUESTION_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:how\s+(?:do|can|to)|what(?:'s|\s+is|\s+are)|where(?:'s|\s+is|\s+are)|why\s+|who\s+|when\s+|which\s+|does\s+|is\s+|are\s+|show\s+me\s+how\s+to)\b").unwrap()
});

static BROWSER_COMPOUND_SITE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:open|launch|start|switch\s+to|focus)\s+(?:the\s+)?(?P<browser>google\s+chrome|chrome|microsoft\s+edge|edge|mozilla\s+firefox|firefox|brave|opera|vivaldi|browser)\s+(?:and|then)\s+(?:open|go\s+to|visit|navigate\s+to|load)\s+(?P<dest>.+)$").unwrap()
});

static BROWSER_COMPOUND_SEARCH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:open|launch|start|switch\s+to|focus)\s+(?:the\s+)?(?P<browser>google\s+chrome|chrome|microsoft\s+edge|edge|mozilla\s+firefox|firefox|brave|opera|vivaldi|browser)\s+(?:and|then)\s+(?:search(?:\s+google)?(?:\s+for)?|google|look\s+up)\s+(?P<query>.+)$").unwrap()
});

static DIRECT_SEARCH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:search\s+google\s+for|google\s+search(?:\s+for)?|search\s+the\s+web\s+for|search\s+online\s+for)\s+(?P<query>.+)$").unwrap()
});

static DIRECT_SITE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:open|go\s+to|visit|navigate\s+to|load)\s+(?P<dest>.+)$").unwrap()
});

static APP_AND_FOLLOWUP_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:open|launch|start|switch\s+to|focus)\s+(?P<app>[\w\s+.-]{1,36}?)\s+(?:and|then)\s+(?P<rest>.+)$").unwrap()
});

static OPEN_APP_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?P<verb>open|launch|start|focus|switch\s+to)\s+(?P<target>.+)$").unwrap()
});

static AMBIGUOUS_OR_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?P<a>[\w\s+.-]{1,30}?)\s+or\s+(?P<b>[\w\s+.-]{1,30})$").unwrap()
});

static DOMAIN_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:https?://)?([a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+)(/[^\s]*)?$").unwrap()
});

static CLICK_CONTROL_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:click|press|tap|select|choose)\s+(?:on\s+)?(?:the\s+)?(?P<name>[^,\n]{1,48}?)(?:\s+(?:button|link|tab|menu\s+item|menu|checkbox|option))?$").unwrap()
});

static SUBTARGET_SUFFIXES: &[&str] = &[
    "settings",
    "preferences",
    "options",
    "history",
    "downloads",
    "bookmarks",
    "extensions",
    "incognito",
    "menu",
    "file",
    "tab",
    "profile",
];

/// Normalizes input text for deterministic intent routing.
pub fn normalize_input(raw: &str) -> String {
    let clean = raw
        .trim()
        .replace(['\u{201C}', '\u{201D}'], "\"")
        .replace(['\u{2018}', '\u{2019}'], "'");
    // Whole-phrase recognition only. Never translate embedded or negated instructions.
    let spoken = clean.trim_end_matches(['.', '!', '।']).to_lowercase();
    let command = match spoken.as_str() {
        "नीचे स्क्रॉल करो" | "neeche scroll karo" | "scroll down karo" => Some("scroll down"),
        "ऊपर स्क्रॉल करो" | "upar scroll karo" | "scroll up karo" => Some("scroll up"),
        "अगला टैब" | "agla tab" => Some("next tab"),
        "पिछला टैब" | "pichla tab" => Some("previous tab"),
        "नया टैब खोलो" | "naya tab kholo" => Some("new tab"),
        "वापस जाओ" | "wapas jao" => Some("go back"),
        "रिफ्रेश करो" | "refresh karo" => Some("refresh"),
        _ => None,
    };
    if let Some(command)=command { return command.into(); }
    for suffix in [" खोलो"," खोल दो"," खोलिए"," kholo"," khol do"," open karo"," ओपन करो"] {
        if let Some(name)=spoken.strip_suffix(suffix) {
            let app=match name {
                "क्रोम" | "गूगल क्रोम" => "Chrome", "एज" => "Edge", "नोटपैड" | "नोट पैड" => "Notepad",
                "कैलकुलेटर" => "Calculator", "फाइल एक्सप्लोरर" => "File Explorer", "यूट्यूब" => "YouTube",
                "गूगल" => "Google", "जीमेल" => "Gmail",
                _ => name,
            };
            if known_alias(app).is_some() || KNOWN_SITES.iter().any(|site| site.aliases.iter().any(|n|n.eq_ignore_ascii_case(app))) {
                return format!("Open {app}");
            }
        }
    }
    // Only repair a greeting or a repeated launch verb for a known, standalone app.
    static SPOKEN_OPEN: Lazy<Regex> = Lazy::new(|| Regex::new(
        r"(?i)^(?:(?:hi|hello|hey)[,.! ]+)?(?:please +)?open +(?:my +)?(?:open +)?(?P<app>[a-z]+(?: +[a-z]+){0,2})[.!]*$"
    ).unwrap());
    // Resolve only two complete, recognized launch phrases after speech ends.
    static CORRECTION: Lazy<Regex> = Lazy::new(|| Regex::new(
        r"(?i)[,.! ]+(?:actually|instead)[,.! ]+"
    ).unwrap());
    if let Some(separator) = CORRECTION.find(&clean) {
        if let (Some(first),Some(last))=(SPOKEN_OPEN.captures(&clean[..separator.start()]),SPOKEN_OPEN.captures(&clean[separator.end()..])) {
            if known_alias(&first["app"]).is_some() && known_alias(&last["app"]).is_some() {
                return format!("Open {}",&last["app"]);
            }
        }
    }
    if let Some(caps) = SPOKEN_OPEN.captures(&clean) {
        let app = &caps["app"];
        if known_alias(app).is_some() {
            return format!("Open {app}");
        }
    }
    let stripped = POLITE_LEAD_RE.replace(&clean, "");
    let stripped = stripped.trim().trim_end_matches(['.', '!', '?']).trim();
    TRAILING_POLITE_RE.replace(stripped, "").trim().to_string()
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.trim().as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            other => {
                out.push_str(&format!("%{other:02X}"));
            }
        }
    }
    out
}

fn match_known_site(dest: &str) -> Option<(String, String, Vec<String>)> {
    let norm = dest
        .trim()
        .trim_start_matches("the ")
        .trim_end_matches(" website")
        .trim_end_matches(" site")
        .trim_end_matches(" page")
        .trim()
        .to_lowercase();
    for site in KNOWN_SITES {
        if site.aliases.iter().any(|&a| a == norm) {
            return Some((
                site.url.to_string(),
                site.label.to_string(),
                site.verify.iter().map(|s| s.to_string()).collect(),
            ));
        }
    }
    if let Some(caps) = DOMAIN_RE.captures(dest.trim()) {
        let host = caps.get(1)?.as_str().to_lowercase();
        let path = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        // Reject file-like extensions (.exe, .txt, .pdf, .lnk, .bat, .ps1) masquerading as domains.
        let tld = host.rsplit('.').next().unwrap_or("");
        if matches!(
            tld,
            "exe" | "lnk" | "txt" | "md" | "pdf" | "doc" | "docx" | "xls" | "xlsx" | "png"
                | "jpg" | "jpeg" | "zip" | "bat" | "cmd" | "ps1" | "msi" | "dll"
        ) {
            return None;
        }
        let url = format!("https://{host}{path}");
        let label = host.strip_prefix("www.").unwrap_or(&host).to_string();
        let verify_word = label.split('.').next().unwrap_or(&label).to_string();
        return Some((url, label, vec![verify_word]));
    }
    None
}

fn build_search_plan(browser: Option<String>, query: &str) -> RouteDecision {
    let q = query.trim();
    let encoded = percent_encode_query(q);
    let url = format!("https://www.google.com/search?q={encoded}");
    let mut verify = vec!["google".to_string()];
    if let Some(keyword) = q
        .split_whitespace()
        .find(|w| w.len() >= 3 && w.chars().all(|c| c.is_alphanumeric()))
    {
        verify.push(keyword.to_lowercase());
    }
    RouteDecision {
        strategy: ExecutionStrategy::BrowserNavigation,
        plan: RoutedPlan::BrowserNavigation {
            browser,
            url,
            label: format!("Google Search for \"{q}\""),
            verify_keywords: verify,
        },
        normalized_input: q.to_string(),
    }
}

fn match_local_shortcut(norm_lc: &str) -> Option<(ExecutionStrategy, RoutedPlan)> {
    let combo = |keys: &[&str], browser_only: bool, summary: &str| {
        Some((
            ExecutionStrategy::LocalCommand,
            RoutedPlan::Local(LocalAction::KeyCombo {
                keys: keys.iter().map(|k| k.to_string()).collect(),
                browser_only,
                summary: summary.to_string(),
            }),
        ))
    };
    let win_mgmt = |keys: &[&str], summary: &str| {
        Some((
            ExecutionStrategy::WindowManagement,
            RoutedPlan::WindowManagement {
                keys: keys.iter().map(|k| k.to_string()).collect(),
                summary: summary.to_string(),
            },
        ))
    };
    match norm_lc {
        "stop" | "cancel" | "cancel that" | "stop task" | "stop listening" => Some((
            ExecutionStrategy::LocalCommand,
            RoutedPlan::Local(LocalAction::Stop),
        )),
        "pause" | "pause task" => Some((
            ExecutionStrategy::LocalCommand,
            RoutedPlan::Local(LocalAction::Pause),
        )),
        "scroll down" | "scroll down a bit" => Some((
            ExecutionStrategy::LocalCommand,
            RoutedPlan::Local(LocalAction::Scroll {
                dy: 480,
                summary: "Scrolled down.".into(),
            }),
        )),
        "scroll up" | "scroll up a bit" => Some((
            ExecutionStrategy::LocalCommand,
            RoutedPlan::Local(LocalAction::Scroll {
                dy: -480,
                summary: "Scrolled up.".into(),
            }),
        )),
        "page down" => combo(&["pagedown"], false, "Paged down."),
        "page up" => combo(&["pageup"], false, "Paged up."),
        "go to top" | "go to the top" | "scroll to top" | "scroll to the top" => {
            combo(&["ctrl", "home"], false, "Scrolled to the top.")
        }
        "go to bottom" | "go to the bottom" | "scroll to bottom" | "scroll to the bottom" => {
            combo(&["ctrl", "end"], false, "Scrolled to the bottom.")
        }
        "first tab" | "go to first tab" => combo(&["ctrl","1"],true,"Selected the first tab."),
        "last tab" | "go to last tab" => combo(&["ctrl","9"],true,"Selected the last tab."),
        "next tab" | "switch to next tab" | "switch to the next tab" | "go to next tab" => {
            combo(&["ctrl", "tab"], true, "Switched to the next tab.")
        }
        "previous tab"
        | "switch to previous tab"
        | "switch to the previous tab"
        | "go to previous tab" => combo(&["ctrl", "shift", "tab"], true, "Switched to the previous tab."),
        "new tab" | "open new tab" | "open a new tab" => {
            combo(&["ctrl", "t"], true, "Opened a new tab.")
        }
        "reopen closed tab" | "reopen the closed tab" => {
            combo(&["ctrl", "shift", "t"], true, "Reopened the closed tab.")
        }
        "find on page" | "open find" | "search this page" | "find bar" => {
            combo(&["ctrl", "f"], false, "Opened Find on page.")
        }
        "address bar" | "open address bar" | "focus address bar" | "focus the address bar" => {
            combo(&["ctrl", "l"], true, "Focused the browser address bar.")
        }
        "zoom in" | "make it bigger" | "make this bigger" => {
            combo(&["ctrl", "="], false, "Zoomed in.")
        }
        "zoom out" | "make it smaller" | "make this smaller" => {
            combo(&["ctrl", "-"], false, "Zoomed out.")
        }
        "reset zoom" | "reset the zoom" | "normal size" => {
            combo(&["ctrl", "0"], false, "Reset zoom.")
        }
        "go back" | "navigate back" => combo(&["alt", "left"], true, "Navigated back."),
        "go forward" | "navigate forward" => combo(&["alt", "right"], true, "Navigated forward."),
        "refresh" | "reload" | "reload page" | "reload the page" | "refresh page" | "refresh the page" => {
            combo(&["f5"], false, "Reloaded the page.")
        }
        "minimize window" | "minimize this window" | "minimize" => {
            win_mgmt(&["win", "down"], "Minimized the active window.")
        }
        "maximize window" | "maximize this window" | "maximize" => {
            win_mgmt(&["win", "up"], "Maximized the active window.")
        }
        "show desktop" | "show the desktop" => {
            win_mgmt(&["win", "d"], "Toggled desktop view.")
        }
        "switch windows" | "switch apps" => {
            win_mgmt(&["alt", "tab"], "Switched active window.")
        }
        _ => None,
    }
}

/// Classifies a user request into a deterministic local strategy or AI planning,
/// taking the current `AgentMode` and sensitive-app list into account.
pub fn route_request(raw: &str, mode: AgentMode, sensitive_apps: &[String]) -> RouteDecision {
    let original = raw.trim();
    // Preserve raw text check for negation/question BEFORE stripping polite leads.
    let norm = normalize_input(original);
    let norm_lc = norm.to_lowercase();

    if norm.is_empty() {
        return RouteDecision {
            strategy: ExecutionStrategy::Blocked,
            plan: RoutedPlan::Blocked {
                reason: "Enter or speak a task first.".into(),
            },
            normalized_input: norm,
        };
    }

    // 1. Negation check ("Don't open Chrome", "Never open Notepad") -> NEVER execute!
    if NEGATION_RE.is_match(original) || NEGATION_RE.is_match(&norm) {
        return RouteDecision {
            strategy: ExecutionStrategy::Blocked,
            plan: RoutedPlan::Blocked {
                reason: "Skipped because the request says not to perform that action.".into(),
            },
            normalized_input: norm,
        };
    }

    static HELP: Lazy<Regex> = Lazy::new(|| Regex::new(
        r"(?i)^(?:(?:hi|hey|hello|uh|um)[ ,.?!]+)*(?:what can you do(?: for me)?|how can you help(?: me)?|what are your capabilities)$"
    ).unwrap());
    if HELP.is_match(&norm) {
        return RouteDecision {
            strategy: ExecutionStrategy::LocalCommand,
            plan: RoutedPlan::Capabilities,
            normalized_input: norm,
        };
    }

    // 2. Local reminder ("Remind me in 10 minutes...")
    if norm_lc.starts_with("remind me in ") {
        return RouteDecision {
            strategy: ExecutionStrategy::LocalReminder,
            plan: RoutedPlan::LocalReminder {
                raw: original.to_string(),
            },
            normalized_input: norm,
        };
    }

    // 3. Questions ("How do I open Chrome?", "Show me how to change my wallpaper")
    //    or Guide mode -> always route to read-only AI guidance, never auto-execute.
    if mode == AgentMode::Guide || QUESTION_RE.is_match(original) || QUESTION_RE.is_match(&norm) {
        return RouteDecision {
            strategy: ExecutionStrategy::AiPlanning,
            plan: RoutedPlan::AiPlanning {
                task: original.to_string(),
            },
            normalized_input: norm,
        };
    }

    // A pronoun alone must never authorize a send, including through the hotkey.
    static UNCLEAR_RECIPIENT: Lazy<Regex> = Lazy::new(|| Regex::new(
        r"(?i)^(?:now[, ]+)?(?:send|share|forward|post|email) (?:it|that|this|the result|the draft) (?:to|with) (?:him|her|them)$"
    ).unwrap());
    if UNCLEAR_RECIPIENT.is_match(&norm) {
        return RouteDecision {
            strategy: ExecutionStrategy::UserClarification,
            plan: RoutedPlan::UserClarification {
                question: "Name the recipient and review the message before sending.".into(),
                options: Vec::new(),
            },
            normalized_input: norm,
        };
    }

    // 4. Local safe keyboard/scroll/window commands
    if let Some((strategy, plan)) = match_local_shortcut(&norm_lc) {
        if mode == AgentMode::TargetApp && strategy == ExecutionStrategy::WindowManagement {
            return RouteDecision {
                strategy: ExecutionStrategy::Blocked,
                plan: RoutedPlan::Blocked { reason: "Window switching is unavailable in one-window mode.".into() },
                normalized_input: norm,
            };
        }
        return RouteDecision {
            strategy,
            plan,
            normalized_input: norm,
        };
    }

    // In TargetApp mode, never launch or switch to a DIFFERENT application outside the
    // user's explicitly bound window. Only in-window actions or AI planning on the target.
    if mode == AgentMode::TargetApp {
        if let Some(caps) = CLICK_CONTROL_RE.captures(&norm) {
            let name = caps["name"].trim().to_string();
            if !name.is_empty() {
                return RouteDecision {
                    strategy: ExecutionStrategy::NearbyUiControl,
                    plan: RoutedPlan::NearbyControl { control_name: name },
                    normalized_input: norm,
                };
            }
        }
        return RouteDecision {
            strategy: ExecutionStrategy::AiPlanning,
            plan: RoutedPlan::AiPlanning {
                task: original.to_string(),
            },
            normalized_input: norm,
        };
    }

    if let Some(item) = super::files::Creation::parse(original) {
        return RouteDecision {
            strategy: ExecutionStrategy::LocalCommand, plan: RoutedPlan::Create(item), normalized_input: norm,
        };
    }

    // 5. Browser + web search compound ("Open Chrome and search for laptops under ₹60,000")
    if let Some(caps) = BROWSER_COMPOUND_SEARCH_RE.captures(&norm) {
        let browser_raw = caps["browser"].trim().to_lowercase();
        let browser = if browser_raw == "browser" {
            None
        } else {
            Some(browser_raw)
        };
        let query = caps["query"].trim();
        if !query.is_empty() {
            return build_search_plan(browser, query);
        }
    }

    // 6. Browser + known website / URL ("Open Chrome and go to GitHub", "Switch to the browser and open GitHub")
    if let Some(caps) = BROWSER_COMPOUND_SITE_RE.captures(&norm) {
        let browser_raw = caps["browser"].trim().to_lowercase();
        let browser = if browser_raw == "browser" {
            None
        } else {
            Some(browser_raw)
        };
        let dest = caps["dest"].trim();
        if let Some((url, label, verify_keywords)) = match_known_site(dest) {
            return RouteDecision {
                strategy: ExecutionStrategy::BrowserNavigation,
                plan: RoutedPlan::BrowserNavigation {
                    browser,
                    url,
                    label,
                    verify_keywords,
                },
                normalized_input: norm,
            };
        }
    }

    // 7. Direct Google search ("Search Google for Rust Tauri docs")
    if let Some(caps) = DIRECT_SEARCH_RE.captures(&norm) {
        let query = caps["query"].trim();
        if !query.is_empty() {
            return build_search_plan(None, query);
        }
    }

    // 8. Standalone known website / URL ("Open GitHub", "Visit docs.rs")
    if let Some(caps) = DIRECT_SITE_RE.captures(&norm) {
        let dest = caps["dest"].trim();
        if let Some((url, label, verify_keywords)) = match_known_site(dest) {
            return RouteDecision {
                strategy: ExecutionStrategy::BrowserNavigation,
                plan: RoutedPlan::BrowserNavigation {
                    browser: None,
                    url,
                    label,
                    verify_keywords,
                },
                normalized_input: norm,
            };
        }
    }

    // 9. Compound app launch + follow-up task ("Open Notepad and write a meeting checklist")
    if let Some(caps) = APP_AND_FOLLOWUP_RE.captures(&norm) {
        let app_raw = caps["app"].trim();
        let rest = caps["rest"].trim();
        if let Some((_, exe)) = known_alias(app_raw) {
            if !sensitive_apps.iter().any(|s| s.eq_ignore_ascii_case(exe)) && !rest.is_empty() {
                return RouteDecision {
                    strategy: ExecutionStrategy::ApplicationLaunch,
                    plan: RoutedPlan::CompoundLaunchThenPlan {
                        app_name: app_raw.to_string(),
                        follow_up_task: rest.to_string(),
                    },
                    normalized_input: norm,
                };
            }
        }
    }

    // 10. Single application launch or focus ("Open Chrome", "Focus Notepad", "Open Chrome or Edge")
    if let Some(caps) = OPEN_APP_RE.captures(&norm) {
        let verb = caps["verb"].to_lowercase();
        let target = caps["target"].trim();
        let focus_only = verb == "focus" || verb == "switch to";

        // Ambiguous choice: "Open Chrome or Edge" -> ask the user!
        if let Some(or_caps) = AMBIGUOUS_OR_RE.captures(target) {
            let a = or_caps["a"].trim().to_string();
            let b = or_caps["b"].trim().to_string();
            return RouteDecision {
                strategy: ExecutionStrategy::UserClarification,
                plan: RoutedPlan::UserClarification {
                    question: format!("Which one would you like to open: {a} or {b}?"),
                    options: vec![a, b],
                },
                normalized_input: norm,
            };
        }

        // Guard against compound/sub-target phrases like "Open Chrome settings" or "Open Chrome in incognito"
        let words: Vec<&str> = target.split_whitespace().collect();
        let has_subtarget = words.len() >= 2
            && (words.iter().any(|w| {
                let lw = w.to_lowercase();
                matches!(
                    lw.as_str(),
                    "and" | "then" | "with" | "in" | "on" | "to" | "for" | "from"
                )
            }) || SUBTARGET_SUFFIXES
                .iter()
                .any(|s| words.last().is_some_and(|w| w.eq_ignore_ascii_case(s))));

        if !has_subtarget && words.len() <= 4 {
            let app_norm = normalize_spoken_app(target);
            if let Some((_, exe)) = known_alias(&app_norm) {
                if sensitive_apps.iter().any(|s| s.eq_ignore_ascii_case(exe)) {
                    return RouteDecision {
                        strategy: ExecutionStrategy::Blocked,
                        plan: RoutedPlan::Blocked {
                            reason: format!(
                                "{exe} is listed as a sensitive application in Safety & Privacy."
                            ),
                        },
                        normalized_input: norm,
                    };
                }
            }
            if !app_norm.is_empty() && !matches!(app_norm.as_str(), "settings" | "it" | "this" | "that") {
                return RouteDecision {
                    strategy: ExecutionStrategy::ApplicationLaunch,
                    plan: RoutedPlan::ApplicationLaunch {
                        app_name: target.to_string(),
                        focus_only,
                    },
                    normalized_input: norm,
                };
            }
        }
    }

    // 11. Unambiguous UI control click ("Click Save", "Press Next")
    if let Some(caps) = CLICK_CONTROL_RE.captures(&norm) {
        let name = caps["name"].trim().to_string();
        if !name.is_empty() && name.split_whitespace().count() <= 4 {
            return RouteDecision {
                strategy: ExecutionStrategy::NearbyUiControl,
                plan: RoutedPlan::NearbyControl { control_name: name },
                normalized_input: norm,
            };
        }
    }

    // Default: full AI vision + UIA planning.
    RouteDecision {
        strategy: ExecutionStrategy::AiPlanning,
        plan: RoutedPlan::AiPlanning {
            task: original.to_string(),
        },
        normalized_input: norm,
    }
}

fn opens_known(raw: &str, sensitive_apps: &[String]) -> Option<RoutedPlan> {
    let decision = route_request(raw, AgentMode::Drive, sensitive_apps);
    let known = match &decision.plan {
        RoutedPlan::ApplicationLaunch { app_name, .. } => known_alias(app_name).is_some(),
        RoutedPlan::BrowserNavigation { url, .. } => crate::agent::apps::site_root(url).is_some(),
        _ => false,
    };
    known.then_some(decision.plan)
}

/// Whether the whole request only opens one known app or site.
pub fn only_opens(text: &str) -> bool {
    static OPEN: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^(?:open|launch)\s").unwrap());
    OPEN.is_match(&normalize_input(text.trim())) && opens_known(text, &[]).is_some()
}

/// What a sentence that is still being spoken already allows to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EarlyOpen {
    /// Too early to tell.
    Wait,
    /// "Open YouTube and ...": the app or site is settled, the rest can follow.
    Open(RoutedPlan),
    /// Nothing in this sentence may start early.
    No,
}

/// Only a known app or site front page opens early, and only once the next word shows that
/// its name is complete ("open YouTube Music and" is not YouTube). Opening is harmless if
/// the user changes their mind; nothing else ever starts before the sentence ends.
pub fn early_open(partial: &str, sensitive_apps: &[String]) -> EarlyOpen {
    static START: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^(?:open|launch)\b").unwrap());
    static TARGET: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)^((?:open|launch)\s+[^,;]{2,40}?)[,.;]?\s+(?:and|then)\b").unwrap()
    });
    static CHANGED: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(?:never ?mind|cancel|forget it|actually|instead|no wait|don'?t|do not)\b").unwrap()
    });
    let text = partial.trim();
    let norm = normalize_input(text);
    if CHANGED.is_match(text) {
        return EarlyOpen::No;
    }
    if !START.is_match(&norm) {
        // One or two words can still be a polite start: "Hey Skydive", "could you".
        return if text.split_whitespace().count() < 4 { EarlyOpen::Wait } else { EarlyOpen::No };
    }
    match TARGET.captures(&norm) {
        Some(c) => opens_known(&c[1], sensitive_apps).map_or(EarlyOpen::No, EarlyOpen::Open),
        None if norm.split_whitespace().count() > 8 => EarlyOpen::No,
        None => EarlyOpen::Wait,
    }
}

/// Strictly read-only speculative intent predictor for partial spoken transcripts.
/// Never triggers side effects; only identifies an app or website host to prewarm.
pub fn predict_speculative(partial: &str) -> Option<SpeculativeHint> {
    let trimmed = partial.trim();
    if trimmed.is_empty() || trimmed.len() > 240 {
        return None;
    }
    let lc = trimmed.to_lowercase();
    if lc.contains("never mind")
        || lc.contains("nevermind")
        || lc.contains("cancel")
        || lc.contains("forget it")
    {
        return None;
    }
    // Use the clause after the latest self-correction ("open YouTube, actually Spotify").
    let clause = ["actually", "instead", "wait", "no, "]
        .iter()
        .filter_map(|marker| lc.rsplit_once(marker).map(|(_, after)| after.trim()))
        .find(|after| !after.is_empty())
        .unwrap_or(&lc);

    if NEGATION_RE.is_match(clause) || QUESTION_RE.is_match(clause) {
        return None;
    }

    let mut host: Option<String> = None;
    for site in KNOWN_SITES {
        if site.aliases.iter().any(|a| clause.contains(a)) {
            host = Some(site.host.to_string());
            break;
        }
    }
    if host.is_none() && (clause.contains("search ") || clause.contains("google ")) {
        host = Some("www.google.com".to_string());
    }

    let mut app_name: Option<String> = None;
    for candidate in [
        "google chrome",
        "chrome",
        "microsoft edge",
        "edge",
        "firefox",
        "notepad",
        "vs code",
        "visual studio code",
        "spotify",
        "slack",
        "discord",
        "calculator",
    ] {
        if clause.contains(candidate) {
            app_name = Some(candidate.to_string());
            break;
        }
    }

    if app_name.is_none() && host.is_none() {
        return None;
    }
    Some(SpeculativeHint { app_name, host })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Vec<String> {
        vec![
            "powershell.exe".into(),
            "cmd.exe".into(),
            "keepass.exe".into(),
        ]
    }

    #[test]
    fn opens_early_only_when_the_name_is_complete_and_known() {
        let early = |t: &str| early_open(t, &defaults());
        for yes in ["Open YouTube and", "Hey Skydive, open YouTube and find a Rust", "please open Chrome, then search", "open Notepad and write a list"] {
            assert!(matches!(early(yes), EarlyOpen::Open(_)), "{yes}: {:?}", early(yes));
        }
        for wait in ["", "Open", "Open YouTube", "Hey Skydive", "could you"] {
            assert_eq!(early(wait), EarlyOpen::Wait, "{wait}");
        }
        for no in ["Don't open Chrome and", "How do I open Chrome and", "Open YouTube and actually", "Send this to Maya and",
            "Open Chrome or Edge and go", "Open my bank statement and pay", "Open cmd and run", "Open PowerShell and run"] {
            assert_eq!(early(no), EarlyOpen::No, "{no}");
        }
        assert_ne!(early("open YouTube Music and play"), early("open YouTube and play"));
        assert!(only_opens("Open YouTube.") && only_opens("open Chrome"));
        assert!(!only_opens("Open Chrome and search for shoes") && !only_opens("Delete Chrome") && !only_opens("Open the report"));
    }

    #[test]
    fn help_is_local_only_for_standalone_questions() {
        assert_eq!(route_request("Hi, uh what can you do for me?",AgentMode::Drive,&defaults()).plan, RoutedPlan::Capabilities);
        assert_ne!(route_request("What can you do with this file?",AgentMode::Drive,&defaults()).plan, RoutedPlan::Capabilities);
    }

    #[test]
    fn spoken_chrome_restarts_are_local_but_compound_tasks_are_preserved() {
        assert_eq!(normalize_input("Open Chrome. Actually, open Notepad."),"Open Notepad");
        assert_ne!(normalize_input("Don't open Chrome, instead open Notepad."),"Open Notepad");
        for phrase in ["Hi. Open my open Chrome.", "Hi, open my Chrome", "Open open Chrome"] {
            assert_eq!(route_request(phrase,AgentMode::Drive,&defaults()).plan,
                route_request("Open Chrome",AgentMode::Drive,&defaults()).plan);
        }
        for phrase in ["Hi. Don't open Chrome", "Hi. Open Chrome and search for shoes", "Hi. Open Chrome settings"] {
            assert_ne!(normalize_input(phrase), "Open Chrome");
        }
    }

    #[test]
    fn routes_simple_apps_and_websites_locally() {
        let r = route_request("Open Chrome.", AgentMode::Drive, &defaults());
        assert_eq!(r.strategy, ExecutionStrategy::ApplicationLaunch);
        assert_eq!(
            r.plan,
            RoutedPlan::ApplicationLaunch {
                app_name: "Chrome".into(),
                focus_only: false,
            }
        );

        let gh = route_request("Open GitHub", AgentMode::Drive, &defaults());
        assert_eq!(gh.strategy, ExecutionStrategy::BrowserNavigation);
        match gh.plan {
            RoutedPlan::BrowserNavigation { browser, url, .. } => {
                assert_eq!(browser, None);
                assert_eq!(url, "https://github.com");
            }
            other => panic!("unexpected {other:?}"),
        }

        let sw = route_request("Switch to the browser and open GitHub", AgentMode::Drive, &defaults());
        assert_eq!(sw.strategy, ExecutionStrategy::BrowserNavigation);
    }

    #[test]
    fn routes_hero_benchmark_chrome_search_locally() {
        let r = route_request(
            "Open Chrome and search for the best laptops under ₹60,000",
            AgentMode::Drive,
            &defaults(),
        );
        assert_eq!(r.strategy, ExecutionStrategy::BrowserNavigation);
        match r.plan {
            RoutedPlan::BrowserNavigation { browser, url, .. } => {
                assert_eq!(browser.as_deref(), Some("chrome"));
                assert!(url.starts_with("https://www.google.com/search?q=the+best+laptops+under+"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn handles_negations_questions_ambiguity_and_subtargets_safely() {
        assert_eq!(
            route_request("Don't open Chrome", AgentMode::Drive, &defaults()).strategy,
            ExecutionStrategy::Blocked
        );
        assert_eq!(
            route_request("Never open Notepad", AgentMode::Drive, &defaults()).strategy,
            ExecutionStrategy::Blocked
        );
        assert_eq!(
            route_request("How do I open Chrome?", AgentMode::Drive, &defaults()).strategy,
            ExecutionStrategy::AiPlanning
        );
        assert_eq!(
            route_request("Show me how to change my wallpaper", AgentMode::Drive, &defaults()).strategy,
            ExecutionStrategy::AiPlanning
        );
        assert_eq!(
            route_request("Open Chrome settings", AgentMode::Drive, &defaults()).strategy,
            ExecutionStrategy::AiPlanning
        );
        let amb = route_request("Open Chrome or Edge", AgentMode::Drive, &defaults());
        assert_eq!(amb.strategy, ExecutionStrategy::UserClarification);
    }

    #[test]
    fn splits_compound_app_plus_ai_goal() {
        let r = route_request(
            "Open Notepad and write a meeting checklist",
            AgentMode::Drive,
            &defaults(),
        );
        assert_eq!(r.strategy, ExecutionStrategy::ApplicationLaunch);
        assert_eq!(
            r.plan,
            RoutedPlan::CompoundLaunchThenPlan {
                app_name: "Notepad".into(),
                follow_up_task: "write a meeting checklist".into(),
            }
        );
    }

    #[test]
    fn respects_target_app_isolation_and_local_navigation() {
        // TargetApp must NOT launch external apps outside the selected window.
        let r = route_request("Open Chrome", AgentMode::TargetApp, &defaults());
        assert_eq!(r.strategy, ExecutionStrategy::AiPlanning);

        // In-window scroll & tab navigation still works locally.
        let sc = route_request("Scroll down", AgentMode::TargetApp, &defaults());
        assert_eq!(sc.strategy, ExecutionStrategy::LocalCommand);

        let tab = route_request("Switch to the next tab", AgentMode::TargetApp, &defaults());
        assert_eq!(tab.strategy, ExecutionStrategy::LocalCommand);
    }

    #[test]
    fn blocks_sensitive_apps_from_fast_launch() {
        let mut sens = defaults();
        sens.push("notepad.exe".into());
        let r = route_request("Open Notepad", AgentMode::Drive, &sens);
        assert_eq!(r.strategy, ExecutionStrategy::Blocked);
    }

    #[test]
    fn speculative_predictor_respects_negations_and_self_corrections() {
        assert_eq!(predict_speculative("don't open chrome"), None);
        assert_eq!(predict_speculative("how do I open chrome"), None);
        assert_eq!(predict_speculative("open chrome never mind"), None);

        let hint = predict_speculative("open youtube actually spotify").unwrap();
        assert_eq!(hint.app_name.as_deref(), Some("spotify"));
        assert_eq!(hint.host, None);

        let gh = predict_speculative("open chrome and go to github").unwrap();
        assert_eq!(gh.app_name.as_deref(), Some("chrome"));
        assert_eq!(gh.host.as_deref(), Some("github.com"));
    }

    #[test]
    fn benchmark_20_repetitions_router_accuracy_and_latency() {
        let sens = defaults();
        let cases: &[(&str, AgentMode, ExecutionStrategy)] = &[
            ("Open Chrome.", AgentMode::Drive, ExecutionStrategy::ApplicationLaunch),
            ("Open GitHub", AgentMode::Drive, ExecutionStrategy::BrowserNavigation),
            (
                "Open Chrome and search for the best laptops under ₹60,000",
                AgentMode::Drive,
                ExecutionStrategy::BrowserNavigation,
            ),
            ("Don't open Chrome", AgentMode::Drive, ExecutionStrategy::Blocked),
            ("Open Chrome or Edge", AgentMode::Drive, ExecutionStrategy::UserClarification),
            ("How do I open Chrome?", AgentMode::Drive, ExecutionStrategy::AiPlanning),
            ("Open Chrome settings", AgentMode::Drive, ExecutionStrategy::AiPlanning),
            (
                "Open Notepad and write a meeting checklist",
                AgentMode::Drive,
                ExecutionStrategy::ApplicationLaunch,
            ),
            ("Scroll down", AgentMode::Drive, ExecutionStrategy::LocalCommand),
            ("Switch to the next tab", AgentMode::TargetApp, ExecutionStrategy::LocalCommand),
            ("Stop.", AgentMode::Drive, ExecutionStrategy::LocalCommand),
            (
                "Remind me in ten minutes to stretch",
                AgentMode::Drive,
                ExecutionStrategy::LocalReminder,
            ),
        ];

        let mut timings_us: Vec<u128> = Vec::with_capacity(cases.len() * 20);
        let mut passed = 0usize;
        let total = cases.len() * 20;

        for _ in 0..20 {
            for (input, mode, expected) in cases {
                let t0 = std::time::Instant::now();
                let res = route_request(input, *mode, &sens);
                timings_us.push(t0.elapsed().as_micros());
                if res.strategy == *expected {
                    passed += 1;
                }
            }
        }

        timings_us.sort_unstable();
        let p95_us = timings_us[(timings_us.len() * 95) / 100];
        // Acceptance target: >= 99% deterministic accuracy and < 30 ms (30,000 us) P95 routing latency.
        assert_eq!(passed, total, "expected 100% deterministic classification accuracy");
        assert!(p95_us < 30_000, "router P95 latency exceeded 30ms: {p95_us}us");
    }
}

#[test]
fn local_multilingual_and_file_routes() {
    assert!(matches!(route_request("Now send that to him.",AgentMode::Drive,&[]).plan,RoutedPlan::UserClarification{..}));
    assert!(matches!(route_request("switch apps",AgentMode::TargetApp,&[]).plan,RoutedPlan::Blocked{..}));
    for text in ["क्रोम खोलो।","chrome khol do","Chrome open karo"] {
        assert!(matches!(route_request(text,AgentMode::Drive,&[]).plan,RoutedPlan::ApplicationLaunch{..}));
    }
    for text in ["chrome mat kholo","क्रोम मत खोलो","Chrome kholo?","don't open Chrome"] {
        assert!(!matches!(route_request(text,AgentMode::Drive,&[]).plan,RoutedPlan::ApplicationLaunch{..}));
    }
    assert!(matches!(route_request("अगला टैब",AgentMode::Drive,&[]).plan,RoutedPlan::Local(LocalAction::KeyCombo{browser_only:true,..})));
    assert!(matches!(route_request("Create folder Ideas",AgentMode::Drive,&[]).plan,RoutedPlan::Create(_)));
    for mode in [AgentMode::Guide,AgentMode::TargetApp] {
        assert!(!matches!(route_request("Create folder Ideas",mode,&[]).plan,RoutedPlan::Create(_)));
    }
}
