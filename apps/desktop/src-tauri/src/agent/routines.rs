//! Saved phrases that run several steps: "good morning" opens Mail, then Calendar.
//! The Android app follows the same rules in Routines.kt.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

pub const MAX_ROUTINES: usize = 30;
const MAX_STEPS: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Routine {
    pub phrase: String,
    pub steps: Vec<String>,
}

const VERBS: &str = "open|launch|start|go to|turn|play|pause|search|find|send|post|type|write|call|text|set|show|check|read|tell|take|click|press|close|scroll|reply|message|add|create|make|switch";

fn re(pattern: &str) -> Regex {
    Regex::new(&pattern.replace("VERBS", VERBS)).unwrap()
}

static VERB: Lazy<Regex> = Lazy::new(|| re(r"(?i)^(?:VERBS)\b"));
static OPENS: Lazy<Regex> = Lazy::new(|| re(r"(?i)^(?:open|launch)\s+(?:the\s+|my\s+)?(.{1,40})$"));
static TEACH_PUNCTUATED: Lazy<Regex> = Lazy::new(|| re(r#"(?is)^when(?:ever)? i say\s+["“]?([^"”,:]{2,60}?)["”]?\s*[,:]\s*(.+)$"#));
static TEACH_SPOKEN: Lazy<Regex> = Lazy::new(|| re(r#"(?is)^when(?:ever)? i say\s+["“]?(.{2,60}?)["”]?\s+(?:then\s+)?((?:VERBS)\b.+)$"#));
static THEN: Lazy<Regex> = Lazy::new(|| re(r"(?i)\s*(?:\n|;|,?\s+(?:and\s+)?then\s+)\s*"));
static JOINER: Lazy<Regex> = Lazy::new(|| re(r"(?i)\s*,\s*(?:and\s+)?|\s+and\s+"));
static LEAD: Lazy<Regex> = Lazy::new(|| re(r"^(?:(?:hey sky ?dive|please|ok|okay)\s+)+"));

/// Lower case, no punctuation, no "please": what two ways of saying a phrase share.
pub fn normalize(raw: &str) -> String {
    let words = raw
        .to_lowercase()
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let bare = LEAD.replace(&words, "");
    bare.strip_suffix(" please").unwrap_or(&bare).trim().to_string()
}

fn short(text: &str) -> bool {
    text.split_whitespace().count() <= 3
}

/// Splits on commas and "and" only where the next part is clearly its own step,
/// so "send hi to Bob and Alice" stays whole.
fn split_joined(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut at = 0;
    for m in JOINER.find_iter(text) {
        let before = format!("{current}{}", &text[at..m.start()]);
        let after = &text[m.end()..];
        let next = JOINER.splitn(after, 2).next().unwrap_or("");
        // "open Mail, Maps and Calendar": Maps still belongs to the open that started the list.
        let opening = OPENS.is_match(before.trim())
            || (out.first().is_some_and(|f| OPENS.is_match(f)) && !VERB.is_match(before.trim()));
        if VERB.is_match(after) || (opening && short(next)) {
            out.push(before.trim().to_string());
            current.clear();
        } else {
            current = format!("{before}{}", m.as_str());
        }
        at = m.end();
    }
    out.push(format!("{current}{}", &text[at..]).trim().to_string());
    out
}

pub fn steps(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in THEN.split(raw.trim()) {
        for piece in split_joined(part.trim().trim_end_matches(['.', ','])) {
            if piece.is_empty() {
                continue;
            }
            let bare_app = !VERB.is_match(&piece) && short(&piece) && out.last().is_some_and(|p| OPENS.is_match(p));
            let step = if bare_app { format!("open {piece}") } else { piece };
            out.push(step.chars().take(300).collect());
        }
    }
    out.truncate(MAX_STEPS);
    out
}

/// "When I say good morning, open Mail then Calendar" becomes a routine.
pub fn teach(raw: &str) -> Option<Routine> {
    let text = raw.trim();
    let caps = TEACH_PUNCTUATED.captures(text).or_else(|| TEACH_SPOKEN.captures(text))?;
    let phrase = caps[1].trim().to_string();
    let what = caps[2].trim();
    let steps = steps(what.strip_prefix("do ").unwrap_or(what));
    (!normalize(&phrase).is_empty() && !steps.is_empty()).then_some(Routine { phrase, steps })
}

pub fn find<'a>(said: &str, saved: &'a [Routine]) -> Option<&'a Routine> {
    let want = normalize(said);
    if want.is_empty() {
        return None;
    }
    saved.iter().find(|r| normalize(&r.phrase) == want)
}

/// Adds a routine, replacing one with the same phrase.
pub fn put(saved: &mut Vec<Routine>, routine: Routine) {
    saved.retain(|r| normalize(&r.phrase) != normalize(&routine.phrase));
    saved.insert(0, routine);
    saved.truncate(MAX_ROUTINES);
}

/// Drops empty or oversized routines, so a damaged settings file can't stop the app.
pub fn sanitized(list: Vec<Routine>) -> Vec<Routine> {
    list.into_iter()
        .filter_map(|r| {
            let phrase: String = r.phrase.trim().chars().take(60).collect();
            let steps: Vec<String> = r
                .steps
                .iter()
                .map(|s| s.trim().chars().take(300).collect::<String>())
                .filter(|s| !s.is_empty())
                .take(MAX_STEPS)
                .collect();
            (!normalize(&phrase).is_empty() && !steps.is_empty()).then_some(Routine { phrase, steps })
        })
        .take(MAX_ROUTINES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn morning() -> Routine {
        Routine { phrase: "good morning".into(), steps: vec!["open Mail".into(), "open Calendar".into()] }
    }

    #[test]
    fn teaches_from_speech_and_typing() {
        assert_eq!(teach("When I say good morning, open Mail then Calendar"), Some(morning()));
        assert_eq!(teach("when I say \"good morning\": open Mail and open Calendar."), Some(morning()));
        assert_eq!(teach("when I say good morning open Mail and Calendar"), Some(morning()));
        assert_eq!(teach("open Mail when I say so"), None);
        assert_eq!(teach("when I say good morning,"), None);
    }

    #[test]
    fn splits_only_real_steps() {
        assert_eq!(steps("open Chrome and post hello on X"), ["open Chrome", "post hello on X"]);
        assert_eq!(steps("send hi to Bob and Alice"), ["send hi to Bob and Alice"]);
        assert_eq!(steps("open Mail, Maps and Calendar"), ["open Mail", "open Maps", "open Calendar"]);
        assert_eq!(steps("Open Mail\n\nread the newest one, slowly\n"), ["Open Mail", "read the newest one, slowly"]);
        assert!(steps("  ,").is_empty());
    }

    #[test]
    fn matches_the_phrase_only() {
        let saved = [morning()];
        assert!(find("Hey Skydive, good morning!", &saved).is_some());
        assert!(find("Good morning please", &saved).is_some());
        assert!(find("say good morning to Bob", &saved).is_none());
        assert!(find("", &saved).is_none());
    }

    #[test]
    fn replaces_the_same_phrase() {
        let mut saved = vec![morning()];
        let changed = Routine { phrase: "Good morning!".into(), steps: vec!["open Maps".into()] };
        put(&mut saved, changed.clone());
        assert_eq!(saved, [changed]);
    }

    #[test]
    fn drops_damaged_routines() {
        let bad = Routine { phrase: "!!".into(), steps: vec!["open Mail".into()] };
        let empty = Routine { phrase: "hi".into(), steps: vec![" ".into()] };
        assert_eq!(sanitized(vec![bad, empty, morning()]), [morning()]);
    }
}
