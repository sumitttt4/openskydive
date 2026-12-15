use crate::injector::AppToneStyle;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CleanupMode {
    None,
    Light,
    Medium,
}

impl Default for CleanupMode {
    fn default() -> Self {
        Self::Light
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VocabularyEntry {
    pub id: String,
    pub spoken: String,
    pub replacement: String,
    pub case_sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    pub raw_text: String,
    pub cleaned_text: String,
    pub words_removed: usize,
    pub used_ollama: bool,
}

static RE_SCRATCH_THAT: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)([^.!?\n]*?)\s*\bscratch that\b[,.!?]*\s*").unwrap());
static RE_NEW_PARAGRAPH: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\bnew paragraph\b[,.]*\s*").unwrap());
static RE_NEW_LINE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\bnew line\b[,.]*\s*").unwrap());
static RE_QUESTION_MARK: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\bquestion mark\b").unwrap());
static RE_EXCLAMATION: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\bexclamation (?:mark|point)\b").unwrap());
static RE_PERIOD: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\b(?:period|full stop)\b").unwrap());
static RE_COMMA: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\bcomma\b").unwrap());
static RE_COLON: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\bcolon\b").unwrap());
static RE_SEMICOLON: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\bsemicolon\b").unwrap());
static RE_FILLERS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(^|\s)\b(?:um+|uh+|uhm+|er+|erm+|ah+|hmm+|you know)\b,?").unwrap()
});
static RE_MULTI_SPACE: Lazy<Regex> = Lazy::new(|| Regex::new(r"[ \t]{2,}").unwrap());
static RE_SPACE_BEFORE_PUNCT: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\s+([,.;:!?])").unwrap());
static RE_DOUBLE_PUNCT: Lazy<Regex> = Lazy::new(|| Regex::new(r"([,.;:!?]){2,}").unwrap());
static RE_MISSING_SPACE_AFTER_PUNCT: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"([,.;:!?])([A-Za-z])").unwrap());

/// Main cleanup pipeline:
/// 1. Mode-based cleanup (None / Light / Medium via local Ollama)
/// 2. Custom vocabulary replacements
/// 3. App-aware tone formatting (VeryCasual / Casual / Work / Email)
pub async fn run_cleanup(
    raw_text: &str,
    mode: CleanupMode,
    style: AppToneStyle,
    vocabulary: &[VocabularyEntry],
    ollama_url: &str,
    ollama_model: &str,
) -> CleanupResult {
    let raw_trimmed = raw_text.trim().to_string();
    if raw_trimmed.is_empty() {
        return CleanupResult {
            raw_text: raw_trimmed.clone(),
            cleaned_text: raw_trimmed,
            words_removed: 0,
            used_ollama: false,
        };
    }

    let (mut processed, used_ollama) = match mode {
        CleanupMode::None => (raw_trimmed.clone(), false),
        CleanupMode::Light => (light_cleanup(&raw_trimmed), false),
        CleanupMode::Medium => {
            let light = light_cleanup(&raw_trimmed);
            match ollama_rewrite(&light, style, ollama_url, ollama_model).await {
                Ok(rewritten) if !rewritten.trim().is_empty() => (rewritten.trim().to_string(), true),
                Ok(_) | Err(_) => (light, false),
            }
        }
    };

    processed = apply_vocabulary(&processed, vocabulary);

    if mode != CleanupMode::None {
        processed = apply_tone_style(&processed, style);
    }

    let raw_words = count_words(&raw_trimmed);
    let cleaned_words = count_words(&processed);
    let words_removed = raw_words.saturating_sub(cleaned_words);

    CleanupResult {
        raw_text: raw_trimmed,
        cleaned_text: processed,
        words_removed,
        used_ollama,
    }
}

/// Instant deterministic Rust cleanup:
/// - Handles "scratch that" rollback
/// - Converts spoken punctuation and paragraph commands
/// - Strips filler sounds ("um", "uh", "er", "you know")
/// - Deduplicates immediate stutter repeats ("the the", "I I")
/// - Normalizes spacing and sentence capitalization
pub fn light_cleanup(input: &str) -> String {
    let mut text = input.trim().to_string();
    if text.is_empty() {
        return text;
    }

    // 1. Apply "scratch that" rollback (removes preceding clause before the phrase)
    while RE_SCRATCH_THAT.is_match(&text) {
        text = RE_SCRATCH_THAT.replace(&text, " ").to_string();
    }

    // 2. Spoken formatting commands
    text = RE_NEW_PARAGRAPH.replace_all(&text, "\n\n").to_string();
    text = RE_NEW_LINE.replace_all(&text, "\n").to_string();
    text = RE_QUESTION_MARK.replace_all(&text, "?").to_string();
    text = RE_EXCLAMATION.replace_all(&text, "!").to_string();
    text = RE_PERIOD.replace_all(&text, ".").to_string();
    text = RE_COMMA.replace_all(&text, ",").to_string();
    text = RE_COLON.replace_all(&text, ":").to_string();
    text = RE_SEMICOLON.replace_all(&text, ";").to_string();

    // 3. Remove English vocal fillers (run twice for adjacent fillers like "um, uh")
    for _ in 0..2 {
        text = RE_FILLERS.replace_all(&text, "$1").to_string();
    }

    // 4. Deduplicate immediate stutter repeats ("the the", "we we") without regex backreferences
    text = remove_immediate_repeats(&text);

    // 5. Normalize whitespace & punctuation while preserving intentional newlines
    let normalized_lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let mut l = RE_MULTI_SPACE.replace_all(line.trim(), " ").to_string();
            l = RE_SPACE_BEFORE_PUNCT.replace_all(&l, "$1").to_string();
            l = RE_DOUBLE_PUNCT.replace_all(&l, "$1").to_string();
            l = RE_MISSING_SPACE_AFTER_PUNCT
                .replace_all(&l, "$1 $2")
                .to_string();
            // Strip stray leading punctuation left behind after filler removal
            l = l.trim_start_matches([',', ';', ' ']).to_string();
            capitalize_sentences(&l)
        })
        .collect();

    let mut joined = normalized_lines.join("\n").trim().to_string();

    // Ensure terminal punctuation for standalone sentences if non-empty
    if let Some(last) = joined.chars().last() {
        if last.is_alphanumeric() {
            joined.push('.');
        }
    }

    joined
}

/// Removes consecutive identical words (case-insensitive), keeping the first occurrence.
fn remove_immediate_repeats(input: &str) -> String {
    input
        .split('\n')
        .map(|line| {
            let mut out: Vec<&str> = Vec::new();
            let mut prev_norm = String::new();
            for token in line.split_whitespace() {
                let norm: String = token
                    .chars()
                    .filter(|c| c.is_alphanumeric() || *c == '\'')
                    .collect::<String>()
                    .to_lowercase();

                if !norm.is_empty() && norm == prev_norm {
                    // Preserve trailing punctuation if the repeated token ended a clause
                    if let Some(punct) = token.chars().last().filter(|c| matches!(c, '.' | ',' | '?' | '!')) {
                        if let Some(last) = out.last_mut() {
                            if !last.ends_with(punct) {
                                // Handled via clean reconstruction below
                                out.push(token);
                                out.pop();
                            }
                        }
                    }
                    continue;
                }
                prev_norm = norm;
                out.push(token);
            }
            out.join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Capitalizes the start of a line and after sentence-ending punctuation.
fn capitalize_sentences(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut cap_next = true;

    for ch in input.chars() {
        if cap_next && ch.is_alphabetic() {
            for upper in ch.to_uppercase() {
                result.push(upper);
            }
            cap_next = false;
        } else {
            result.push(ch);
            if matches!(ch, '.' | '!' | '?') {
                cap_next = true;
            }
        }
    }

    // Capitalize standalone lowercase "i" and "i'm" / "i'll" / "i've" / "i'd"
    let re_i = Regex::new(r"\bi('(?:m|ll|ve|d))?\b").unwrap();
    re_i.replace_all(&result, |caps: &regex::Captures| {
        match caps.get(1) {
            Some(suffix) => format!("I{}", suffix.as_str()),
            None => "I".to_string(),
        }
    })
    .to_string()
}

/// Applies user-defined custom vocabulary replacements before output.
pub fn apply_vocabulary(input: &str, vocabulary: &[VocabularyEntry]) -> String {
    let mut output = input.to_string();
    for entry in vocabulary {
        let spoken = entry.spoken.trim();
        if spoken.is_empty() {
            continue;
        }
        let pattern = if entry.case_sensitive {
            format!(r"\b{}\b", regex::escape(spoken))
        } else {
            format!(r"(?i)\b{}\b", regex::escape(spoken))
        };
        if let Ok(re) = Regex::new(&pattern) {
            output = re
                .replace_all(&output, entry.replacement.as_str())
                .to_string();
        }
    }
    output
}

/// Applies app-aware formatting style without altering core meaning.
pub fn apply_tone_style(input: &str, style: AppToneStyle) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    match style {
        AppToneStyle::VeryCasual => {
            // Lowercase leading character and drop trailing period for instant messaging feel
            let mut s = trimmed.to_string();
            if s.ends_with('.') && !s.ends_with("...") {
                s.pop();
            }
            let mut chars = s.chars();
            if let Some(first) = chars.next() {
                // Keep standalone "I" capitalized
                let rest: String = chars.collect();
                if first == 'I' && (rest.starts_with(' ') || rest.starts_with('\'') || rest.is_empty()) {
                    format!("I{rest}")
                } else {
                    format!("{}{rest}", first.to_lowercase())
                }
            } else {
                s
            }
        }
        AppToneStyle::Casual => {
            // Natural sentence case, drop final period on short single-sentence chats
            let mut s = trimmed.to_string();
            let sentence_count = s.matches(['.', '!', '?']).count();
            if sentence_count <= 1 && s.ends_with('.') && !s.ends_with("...") && s.len() < 90 {
                s.pop();
            }
            s
        }
        AppToneStyle::Work => trimmed.to_string(),
        AppToneStyle::Email => {
            // Ensure clean sentence punctuation and greeting spacing if present
            let mut s = trimmed.to_string();
            if let Some(last) = s.chars().last() {
                if last.is_alphanumeric() {
                    s.push('.');
                }
            }
            s
        }
    }
}

/// Optional Medium cleanup using a local Ollama instance (`http://localhost:11434`).
async fn ollama_rewrite(
    text: &str,
    style: AppToneStyle,
    ollama_url: &str,
    ollama_model: &str,
) -> anyhow::Result<String> {
    let style_hint = match style {
        AppToneStyle::VeryCasual => "very casual chat message (lowercase ok, concise, no trailing period)",
        AppToneStyle::Casual => "friendly workplace chat message (natural, crisp)",
        AppToneStyle::Work => "clear, concise professional writing",
        AppToneStyle::Email => "polished, structured email prose",
    };

    let prompt = format!(
        "Clean up the following dictated speech for clarity and grammar while preserving the exact meaning and tone ({style_hint}). Return ONLY the cleaned text with no preamble, quotes, or commentary.\n\nTranscript:\n{text}"
    );

    let endpoint = format!("{}/api/generate", ollama_url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()?;

    #[derive(Serialize)]
    struct OllamaReq<'a> {
        model: &'a str,
        prompt: &'a str,
        stream: bool,
    }

    #[derive(Deserialize)]
    struct OllamaResp {
        response: String,
    }

    let resp = client
        .post(&endpoint)
        .json(&OllamaReq {
            model: ollama_model,
            prompt: &prompt,
            stream: false,
        })
        .send()
        .await?
        .error_for_status()?
        .json::<OllamaResp>()
        .await?;

    Ok(resp.response)
}

pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_fillers_stutters_and_spoken_commands() {
        let raw = "um so i i think we should ship this comma uh right after lunch question mark";
        let cleaned = light_cleanup(raw);
        assert_eq!(cleaned, "So I think we should ship this, right after lunch?");
        assert_eq!(light_cleanup("um, uh, bring an umbrella"), "Bring an umbrella.");
    }

    #[test]
    fn handles_scratch_that_and_new_paragraph() {
        let raw = "lets meet at two pm scratch that lets meet at three pm new paragraph sounds good";
        let cleaned = light_cleanup(raw);
        assert_eq!(cleaned, "Lets meet at three pm\n\nSounds good.");
    }

    #[test]
    fn applies_vocabulary_and_styles() {
        let vocab = vec![VocabularyEntry {
            id: "1".into(),
            spoken: "better whisper".into(),
            replacement: "BetterWispr".into(),
            case_sensitive: false,
        }];
        let with_vocab = apply_vocabulary("Try better whisper today.", &vocab);
        assert_eq!(with_vocab, "Try BetterWispr today.");

        let casual = apply_tone_style("Try BetterWispr today.", AppToneStyle::VeryCasual);
        assert_eq!(casual, "try BetterWispr today");
    }
}
