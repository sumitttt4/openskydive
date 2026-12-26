//! Local privacy shield: masks secrets in screen text before it leaves the computer, and
//! recognises bank, payment and password-manager pages so they are never shared.
//! Patterns adapted from Benson (MIT, Copyright (c) 2026 Kenvero).

use once_cell::sync::Lazy;
use regex::Regex;

static SECRET: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&[
        r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----.*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|$)",
        r"(?i:postgres|postgresql|mysql|mongodb(?:\+srv)?|redis|rediss|amqps?|https?|ftps?|sftp|ssh|wss?)://[^:\s/@]+:[^@\s/]+@",
        r"sk-(?:ant-|proj-|live-|test-|or-v1-)[A-Za-z0-9_\-]{16,}",
        r"\bsk-[A-Za-z0-9_\-]{16,}",
        r"(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{16,}",
        r"whsec_[A-Za-z0-9]{16,}",
        r"gh[pousr]_[A-Za-z0-9]{20,}",
        r"github_pat_[A-Za-z0-9_]{22,}",
        r"glpat-[A-Za-z0-9_\-]{20,}",
        r"hf_[A-Za-z0-9]{20,}",
        r"npm_[A-Za-z0-9]{20,}",
        r"pypi-[A-Za-z0-9_\-]{20,}",
        r"AIza[0-9A-Za-z\-_]{25,}",
        r"AWS_SECRET_ACCESS_KEY\s*[:=]\s*['\x22]?[A-Za-z0-9/+=]{32,}['\x22]?",
        r"(?:AKIA|ASIA)[0-9A-Z]{16}",
        r"xox[baprs]-[0-9A-Za-z\-]{12,}",
        r"gsk_[A-Za-z0-9]{20,}",
        r"xai-[A-Za-z0-9]{20,}",
        r"(?i:bearer|basic)\s+[A-Za-z0-9\-_\.\+/=]{16,}",
        r"eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}",
        r"\b\d{3}-\d{2}-\d{4}\b",
    ]
    .join("|"))
    .expect("secret patterns")
});

/// 13 to 19 digits, in one run or in groups split by spaces or dashes.
static CARD: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b\d(?:[ \-]?\d){12,18}\b").unwrap());

fn luhn(digits: &[u8]) -> bool {
    let mut sum = 0u32;
    for (i, d) in digits.iter().rev().enumerate() {
        let mut v = (*d - b'0') as u32;
        if i % 2 == 1 {
            v *= 2;
            if v > 9 { v -= 9; }
        }
        sum += v;
    }
    sum % 10 == 0
}

fn is_card(candidate: &str) -> bool {
    let digits: Vec<u8> = candidate.bytes().filter(u8::is_ascii_digit).collect();
    // Cards start 2-6; most other long numbers (order ids, phone lists) fail Luhn anyway.
    (13..=19).contains(&digits.len()) && (b'2'..=b'6').contains(&digits[0]) && luhn(&digits)
}

/// Cheap check that skips the regexes for ordinary UI text.
fn may_hold_secret(text: &str) -> bool {
    if text.len() < 11 { return false; }
    let digits = text.bytes().filter(u8::is_ascii_digit).count();
    digits >= 9 || text.contains('_') || text.contains('-') || text.contains("://")
        || text.contains("eyJ") || text.contains("AKIA") || text.contains("ASIA") || text.contains("AIza")
        || text.to_ascii_lowercase().contains("bearer ") || text.to_ascii_lowercase().contains("basic ")
}

/// Text with API keys, tokens, private keys, credentialed URLs, SSNs and card numbers masked.
pub fn redact(text: &str) -> String {
    if !may_hold_secret(text) { return text.to_string(); }
    let masked = SECRET.replace_all(text, "[hidden secret]");
    CARD.replace_all(&masked, |c: &regex::Captures| {
        if is_card(&c[0]) { "[hidden card]".to_string() } else { c[0].to_string() }
    })
    .into_owned()
}

pub fn holds_secret(text: &str) -> bool {
    redact(text) != text
}

const PRIVATE_SITES: &[&str] = &[
    // Password managers
    "1password", "bitwarden", "lastpass", "dashlane", "keeper security", "nordpass", "proton pass",
    "passwords.google", "password manager", "keepass",
    // Payments and banking
    "paypal", "stripe dashboard", "dashboard.stripe", "wise.com", "venmo", "cash app", "revolut", "payoneer",
    "netbanking", "net banking", "online banking", "internet banking", "bank of america", "chase.com",
    "wells fargo", "citibank", "capital one", "hsbc", "barclays", "santander", "hdfc bank", "icici bank",
    "sbi online", "onlinesbi", "axis bank", "kotak", "paytm", "phonepe", "razorpay dashboard",
    // Money apps and identity
    "coinbase", "binance", "kraken", "robinhood", "zerodha", "groww", "upstox",
    "account recovery", "two-factor", "2-step verification", "authenticator",
];

/// A window that must never be shared: password managers, banks and payment pages.
/// Browsers put the page title (and often the site) in the window title.
pub fn is_private_window(app_exe: &str, title: &str) -> bool {
    let exe = app_exe.to_ascii_lowercase();
    let exe = exe.trim_end_matches(".exe");
    if matches!(exe, "1password" | "bitwarden" | "keepass" | "keepassxc" | "dashlane" | "lastpass"
        | "protonpass" | "proton pass" | "enpass" | "nordpass" | "authy desktop" | "securityhealthui") {
        return true;
    }
    let title = title.to_ascii_lowercase();
    PRIVATE_SITES.iter().any(|site| title.contains(site))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_keys_tokens_and_cards() {
        let key = format!("key: sk-proj-{}", "a".repeat(24));
        assert_eq!(redact(&key), "key: [hidden secret]");
        assert_eq!(redact("token ghp_abcdefghijklmnopqrstuvwxyz12"), "token [hidden secret]");
        assert_eq!(redact("Authorization: Bearer abcdefghijklmnop1234"), "Authorization: [hidden secret]");
        assert_eq!(redact("db postgres://admin:hunter2@db.local/app"), "db [hidden secret]db.local/app");
        assert_eq!(redact("card 4111 1111 1111 1111 exp"), "card [hidden card] exp");
        assert_eq!(redact("card 4111-1111-1111-1111"), "card [hidden card]");
        assert_eq!(redact("SSN 123-45-6789"), "SSN [hidden secret]");
        assert!(holds_secret("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcdefghijklmnop"));
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        for text in ["task-management-overview", "Order 1234567890123 shipped", "Call +1 415 555 0100",
            "Inbox (12) - Gmail", "Total 4,250.00 INR", "skills-and-tools-overview-page"] {
            assert_eq!(redact(text), text, "{text}");
        }
    }

    #[test]
    fn spots_private_windows() {
        assert!(is_private_window("chrome.exe", "Log in to your PayPal account - Google Chrome"));
        assert!(is_private_window("msedge.exe", "HDFC Bank NetBanking - Microsoft Edge"));
        assert!(is_private_window("1Password.exe", "1Password"));
        assert!(is_private_window("chrome.exe", "Bitwarden Web vault"));
        assert!(!is_private_window("chrome.exe", "YouTube - Google Chrome"));
        assert!(!is_private_window("slack.exe", "general - Slack"));
    }
}
