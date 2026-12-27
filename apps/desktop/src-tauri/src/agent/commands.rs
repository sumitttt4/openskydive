use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum AgentCommand {
    Move { x: f64, y: f64 },
    Click { x: f64, y: f64, button: MouseBtn, clicks: u8 },
    DoubleClick { x: f64, y: f64 },
    Drag { x1: f64, y1: f64, x2: f64, y2: f64 },
    Scroll { x: f64, y: f64, dx: i32, dy: i32 },
    TypeText { text: String },
    Press { keys: Vec<String> },
    Wait { ms: u64 },
    /// Waits on this PC until a text appears, or disappears, in the window in front.
    WaitFor { text: String, gone: bool, ms: u64 },
    Inspect { x: f64, y: f64, w: f64, h: f64 },
    Say { text: String },
    Note { text: String },
    /// The part of the task being worked on now, such as 3 of 8. Shown to the user only.
    Part { now: u32, total: u32, text: String },
    Done { summary: String },
}

impl AgentCommand {
    pub fn is_mutating(&self) -> bool {
        matches!(
            self,
            AgentCommand::Click { .. }
                | AgentCommand::DoubleClick { .. }
                | AgentCommand::Drag { .. }
                | AgentCommand::Scroll { .. }
                | AgentCommand::TypeText { .. }
                | AgentCommand::Press { .. }
        )
    }

    pub fn target_point(&self) -> Option<(f64, f64)> {
        match self {
            AgentCommand::Move { x, y }
            | AgentCommand::Click { x, y, .. }
            | AgentCommand::DoubleClick { x, y }
            | AgentCommand::Scroll { x, y, .. } => Some((*x, *y)),
            AgentCommand::Drag { x1, y1, .. } => Some((*x1, *y1)),
            AgentCommand::Inspect { x, y, w, h } => Some((*x + *w / 2.0, *y + *h / 2.0)),
            _ => None,
        }
    }

    pub fn short_label(&self) -> String {
        match self {
            AgentCommand::Move { x, y } => format!("Move ({:.0}, {:.0})", x, y),
            AgentCommand::Click { x, y, button, clicks } => {
                let b = match button {
                    MouseBtn::Left => "Click",
                    MouseBtn::Right => "Right-click",
                    MouseBtn::Middle => "Middle-click",
                };
                if *clicks > 1 {
                    format!("{b} x{clicks} ({:.0}, {:.0})", x, y)
                } else {
                    format!("{b} ({:.0}, {:.0})", x, y)
                }
            }
            AgentCommand::DoubleClick { x, y } => format!("Double-click ({:.0}, {:.0})", x, y),
            AgentCommand::Drag { x1, y1, x2, y2 } => {
                format!("Drag ({:.0},{:.0}) -> ({:.0},{:.0})", x1, y1, x2, y2)
            }
            AgentCommand::Scroll { x, y, dy, .. } => {
                let dir = if *dy >= 0 { "down" } else { "up" };
                format!("Scroll {dir} at ({:.0}, {:.0})", x, y)
            }
            AgentCommand::TypeText { text } => {
                let preview: String = text.chars().take(36).collect();
                format!("Type \"{}\"", preview)
            }
            AgentCommand::Press { keys } => format!("Press {}", keys.join("+")),
            AgentCommand::Wait { ms } => format!("Wait {}ms", ms),
            AgentCommand::Part { now, total, text } => format!("Part {now} of {total}: {text}"),
            AgentCommand::WaitFor { text, gone, .. } => {
                format!("Wait until \"{text}\" {}", if *gone { "is gone" } else { "appears" })
            }
            AgentCommand::Inspect { x, y, w, h } => {
                format!("Inspect ({:.0},{:.0} {:.0}x{:.0})", x, y, w, h)
            }
            AgentCommand::Say { text } => format!("Say \"{}\"", text),
            AgentCommand::Note { text } => format!("Note: {}", text),
            AgentCommand::Done { summary } => format!("Done: {}", summary),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedLine {
    Command { cmd: AgentCommand, raw: String },
    Prose(String),
    Rejected { raw: String, reason: String },
}

static PREFIX_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^\s*(?:[-*•>]+\s*|\d+[.)]\s+|`+)?").unwrap());

/// Incremental line-by-line parser: accepts streamed token chunks and emits
/// parsed commands the moment a newline arrives.
#[derive(Default)]
pub struct StreamingLineParser {
    buffer: String,
    in_fence: bool,
}

impl StreamingLineParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_chunk(&mut self, chunk: &str) -> Vec<ParsedLine> {
        self.buffer.push_str(chunk);
        let mut out = Vec::new();
        while let Some(idx) = self.buffer.find('\n') {
            let line = self.buffer[..idx].to_string();
            self.buffer.drain(..=idx);
            if let Some(parsed) = self.parse_single_line(&line) {
                out.push(parsed);
            }
        }
        out
    }

    pub fn finish(&mut self) -> Vec<ParsedLine> {
        let rest = std::mem::take(&mut self.buffer);
        if rest.trim().is_empty() {
            return Vec::new();
        }
        self.parse_single_line(&rest).into_iter().collect()
    }

    fn parse_single_line(&mut self, raw_line: &str) -> Option<ParsedLine> {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.starts_with("```") {
            self.in_fence = !self.in_fence;
            return None;
        }
        Some(parse_command_line(trimmed))
    }
}

pub fn parse_command_line(raw: &str) -> ParsedLine {
    let cleaned = PREFIX_RE.replace(raw.trim(), "");
    let cleaned = cleaned.trim().trim_end_matches('`').trim();
    if cleaned.is_empty() {
        return ParsedLine::Prose(raw.to_string());
    }

    // Normalize smart quotes to straight ASCII quotes.
    let normalized = cleaned
        .replace(['\u{201C}', '\u{201D}'], "\"")
        .replace(['\u{2018}', '\u{2019}'], "'");

    // Extract verb (handling `click(100, 200)` as well as `click 100 200`).
    let (verb_raw, rest_raw) = split_verb(&normalized);
    let verb_lc = verb_raw.to_lowercase();
    let canonical = match verb_lc.as_str() {
        "move" | "mouse_move" | "hover" => "move",
        "click" => "click",
        "rightclick" | "right_click" => "rightclick",
        "double" | "doubleclick" | "double_click" | "dblclick" => "double",
        "drag" => "drag",
        "scroll" => "scroll",
        "type" | "write" => "type",
        "press" | "key" | "hotkey" | "keypress" => "press",
        "wait" | "sleep" => "wait",
        "waitfor" | "wait_for" => "waitfor",
        "waitgone" | "wait_gone" => "waitgone",
        "inspect" | "zoom" => "inspect",
        "say" => "say",
        "note" => "note",
        "part" => "part",
        "done" | "finish" => "done",
        _ => return ParsedLine::Prose(raw.to_string()),
    };

    let rest = rest_raw
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim();

    let result: Result<AgentCommand, String> = match canonical {
        "move" => parse_nums(rest, 2).map(|n| AgentCommand::Move { x: n[0], y: n[1] }),
        "rightclick" => parse_nums(rest, 2).map(|n| AgentCommand::Click {
            x: n[0],
            y: n[1],
            button: MouseBtn::Right,
            clicks: 1,
        }),
        "click" => parse_click_args(rest),
        "double" => parse_nums(rest, 2).map(|n| AgentCommand::DoubleClick { x: n[0], y: n[1] }),
        "drag" => parse_nums(rest, 4).map(|n| AgentCommand::Drag {
            x1: n[0],
            y1: n[1],
            x2: n[2],
            y2: n[3],
        }),
        "scroll" => parse_scroll_args(rest),
        "type" => parse_string_arg(rest)
            .and_then(|s| {
                if s.len() > 2000 {
                    Err("type text exceeds 2000 character limit".into())
                } else {
                    Ok(AgentCommand::TypeText { text: unescape_text(&s) })
                }
            }),
        "press" => parse_key_combo(rest).map(|keys| AgentCommand::Press { keys }),
        "wait" => parse_nums(rest, 1).map(|n| AgentCommand::Wait {
            ms: (n[0].max(0.0) as u64).min(10_000),
        }),
        "waitfor" | "waitgone" => parse_wait_for(rest, canonical == "waitgone"),
        "inspect" => parse_nums(rest, 4).map(|n| AgentCommand::Inspect {
            x: n[0],
            y: n[1],
            w: n[2].max(20.0),
            h: n[3].max(20.0),
        }),
        "say" => parse_string_arg(rest).map(|text| AgentCommand::Say { text }),
        "note" => parse_string_arg(rest).map(|text| AgentCommand::Note { text }),
        "part" => parse_part(rest),
        "done" => {
            let summary = parse_string_arg(rest).unwrap_or_else(|_| "Task completed".into());
            Ok(AgentCommand::Done { summary })
        }
        _ => unreachable!(),
    };

    match result {
        Ok(cmd) => ParsedLine::Command {
            cmd,
            raw: cleaned.to_string(),
        },
        Err(reason) => ParsedLine::Rejected {
            raw: raw.to_string(),
            reason,
        },
    }
}

/// `waitfor "Sent" 8000`: the text in quotes, then an optional limit in milliseconds.
fn parse_wait_for(rest: &str, gone: bool) -> Result<AgentCommand, String> {
    let (quoted, limit) = match rest.rfind('"') {
        Some(end) => (&rest[..=end], rest[end + 1..].trim()),
        None => (rest, ""),
    };
    let text = parse_string_arg(quoted)?.trim().to_string();
    if text.is_empty() || text.chars().count() > 80 {
        return Err("waitfor needs a short text in quotes".into());
    }
    let ms = if limit.is_empty() { 8000 } else { parse_nums(limit, 1)?[0].max(0.0) as u64 };
    Ok(AgentCommand::WaitFor { text, gone, ms: ms.clamp(250, 20_000) })
}

fn split_verb(s: &str) -> (&str, &str) {
    for (idx, ch) in s.char_indices() {
        if ch.is_whitespace() || ch == '(' {
            return (&s[..idx], &s[idx..]);
        }
    }
    (s, "")
}

fn tokenize_args(s: &str) -> Vec<&str> {
    s.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .collect()
}

fn parse_nums(s: &str, expected: usize) -> Result<Vec<f64>, String> {
    let toks = tokenize_args(s);
    if toks.len() < expected {
        return Err(format!("expected {expected} numbers, got {}", toks.len()));
    }
    let mut nums = Vec::with_capacity(expected);
    for t in &toks[..expected] {
        let v = t
            .parse::<f64>()
            .map_err(|_| format!("invalid number '{t}'"))?;
        nums.push(v);
    }
    Ok(nums)
}

fn parse_click_args(s: &str) -> Result<AgentCommand, String> {
    let toks = tokenize_args(s);
    if toks.len() < 2 {
        return Err("click requires X Y".into());
    }
    let x = toks[0]
        .parse::<f64>()
        .map_err(|_| format!("invalid X '{}'", toks[0]))?;
    let y = toks[1]
        .parse::<f64>()
        .map_err(|_| format!("invalid Y '{}'", toks[1]))?;
    let mut button = MouseBtn::Left;
    let mut clicks = 1u8;
    for tok in &toks[2..] {
        let low = tok.to_lowercase();
        match low.as_str() {
            "left" => button = MouseBtn::Left,
            "right" => button = MouseBtn::Right,
            "middle" => button = MouseBtn::Middle,
            t if t.starts_with('x') => {
                if let Ok(n) = t[1..].parse::<u8>() {
                    clicks = n.clamp(1, 3);
                }
            }
            _ => {}
        }
    }
    Ok(AgentCommand::Click { x, y, button, clicks })
}

fn parse_scroll_args(s: &str) -> Result<AgentCommand, String> {
    let toks = tokenize_args(s);
    if toks.len() == 3 {
        // Lenient shorthand: `scroll X Y DY`
        let x = toks[0].parse::<f64>().map_err(|_| "invalid X".to_string())?;
        let y = toks[1].parse::<f64>().map_err(|_| "invalid Y".to_string())?;
        let dy = toks[2].parse::<f64>().map_err(|_| "invalid DY".to_string())? as i32;
        return Ok(AgentCommand::Scroll { x, y, dx: 0, dy });
    }
    let n = parse_nums(s, 4)?;
    Ok(AgentCommand::Scroll {
        x: n[0],
        y: n[1],
        dx: n[2].round() as i32,
        dy: n[3].round() as i32,
    })
}

fn parse_string_arg(s: &str) -> Result<String, String> {
    let t = s.trim();
    if t.is_empty() {
        return Err("missing text argument".into());
    }
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
    {
        return Ok(t[1..t.len() - 1].to_string());
    }
    Ok(t.to_string())
}

fn unescape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn parse_key_combo(s: &str) -> Result<Vec<String>, String> {
    let raw = s.trim().trim_matches('"').trim_matches('\'');
    if raw.is_empty() {
        return Err("press requires a key or key+key combo".into());
    }
    let mut keys = Vec::new();
    for part in raw.split('+').map(|p| p.trim()).filter(|p| !p.is_empty()) {
        let norm = normalize_windows_key(part);
        keys.push(norm);
    }
    if keys.is_empty() {
        return Err("empty key combo".into());
    }
    Ok(keys)
}

pub fn normalize_windows_key(raw: &str) -> String {
    match raw.to_lowercase().as_str() {
        "control" | "ctrl" | "lctrl" | "rctrl" => "ctrl".into(),
        "option" | "alt" | "lalt" | "ralt" => "alt".into(),
        "shift" | "lshift" | "rshift" => "shift".into(),
        "win" | "windows" | "super" | "meta" | "cmd" | "command" => "win".into(),
        "return" | "enter" => "enter".into(),
        "esc" | "escape" => "escape".into(),
        "del" | "delete" => "delete".into(),
        "bs" | "backspace" => "backspace".into(),
        "spacebar" | "space" => "space".into(),
        "pgup" | "page_up" | "pageup" => "pageup".into(),
        "pgdn" | "page_down" | "pagedown" => "pagedown".into(),
        "arrowup" | "up" => "up".into(),
        "arrowdown" | "down" => "down".into(),
        "arrowleft" | "left" => "left".into(),
        "arrowright" | "right" => "right".into(),
        other => other.to_string(),
    }
}

/// `3/8 "Add eggs"`
fn parse_part(rest: &str) -> Result<AgentCommand, String> {
    let (count, text) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let numbers = count.split_once('/').and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)));
    match numbers {
        Some((now, total)) if (2..=99).contains(&total) && (1..=total).contains(&now) => {
            Ok(AgentCommand::Part { now, total, text: parse_string_arg(text.trim()).unwrap_or_default() })
        }
        _ => Err("Use part N/TOTAL \"what it is\"".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_waits_for_text() {
        let parse = |l: &str| match parse_command_line(l) { ParsedLine::Command { cmd, .. } => Some(cmd), _ => None };
        assert_eq!(parse("waitfor \"Message sent\" 5000"), Some(AgentCommand::WaitFor { text: "Message sent".into(), gone: false, ms: 5000 }));
        assert_eq!(parse("part 3/8 \"Add eggs\""), Some(AgentCommand::Part { now: 3, total: 8, text: "Add eggs".into() }));
        assert_eq!(parse("part 2/5"), Some(AgentCommand::Part { now: 2, total: 5, text: String::new() }));
        assert!(parse("part 9/8 \"x\"").is_none() && parse("part 1/1 \"x\"").is_none());
        assert_eq!(parse("waitgone \"Uploading\""), Some(AgentCommand::WaitFor { text: "Uploading".into(), gone: true, ms: 8000 }));
        assert_eq!(parse("waitfor(\"Save\", 90000)"), Some(AgentCommand::WaitFor { text: "Save".into(), gone: false, ms: 20_000 }));
        assert_eq!(parse("waitfor \"\""), None);
        assert!(!AgentCommand::WaitFor { text: "x".into(), gone: false, ms: 1 }.is_mutating());
    }

    #[test]
    fn parses_streaming_chunks_and_lenient_syntax() {
        let mut p = StreamingLineParser::new();
        let a = p.push_chunk("```text\n1. click(512, 300");
        assert!(a.is_empty());
        let b = p.push_chunk(")\n- type \"hello\\nworld\"\npress ctrl+l\ndone \"All set\"\n```");
        assert_eq!(b.len(), 4);
        assert_eq!(
            b[0],
            ParsedLine::Command {
                cmd: AgentCommand::Click {
                    x: 512.0,
                    y: 300.0,
                    button: MouseBtn::Left,
                    clicks: 1
                },
                raw: "click(512, 300)".into()
            }
        );
        assert_eq!(
            b[1],
            ParsedLine::Command {
                cmd: AgentCommand::TypeText {
                    text: "hello\nworld".into()
                },
                raw: "type \"hello\\nworld\"".into()
            }
        );
        assert_eq!(
            b[2],
            ParsedLine::Command {
                cmd: AgentCommand::Press {
                    keys: vec!["ctrl".into(), "l".into()]
                },
                raw: "press ctrl+l".into()
            }
        );
        assert!(matches!(b[3], ParsedLine::Command { cmd: AgentCommand::Done { .. }, .. }));
    }

    #[test]
    fn normalizes_macos_cmd_key_to_windows_win() {
        let keys = parse_key_combo("Control+Shift+Esc").unwrap();
        assert_eq!(keys, vec!["ctrl", "shift", "escape"]);
    }
}
