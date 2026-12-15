//! Optional output formatting applied after cleanup: spoken numbers to digits and
//! spoken emoji names to emoji. Both are off by default (see Settings → Output).

use once_cell::sync::Lazy;
use regex::Regex;

/// Applies the enabled formatting passes in a fixed order.
pub fn apply_formatting(text: &str, numbers_as_digits: bool, spoken_emoji: bool) -> String {
    let mut out = text.to_string();
    if numbers_as_digits {
        out = numbers_to_digits(&out);
    }
    if spoken_emoji {
        out = replace_spoken_emoji(&out);
    }
    out
}

fn unit_value(word: &str) -> Option<u64> {
    Some(match word {
        "zero" => 0,
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        _ => return None,
    })
}

fn tens_value(word: &str) -> Option<u64> {
    Some(match word {
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}

fn is_number_word(w: &str) -> bool {
    unit_value(w).is_some()
        || tens_value(w).is_some()
        || matches!(w, "hundred" | "thousand" | "million")
        || w.split('-').count() == 2 && w.split('-').all(|p| unit_value(p).is_some() || tens_value(p).is_some())
}

/// Parses a run of number words ("two hundred forty-five") into a value.
fn parse_number(words: &[String]) -> Option<u64> {
    let mut total: u64 = 0;
    let mut current: u64 = 0;
    let mut saw_any = false;
    for w in words {
        for part in w.split('-') {
            if let Some(v) = unit_value(part) {
                current += v;
            } else if let Some(v) = tens_value(part) {
                current += v;
            } else if part == "hundred" {
                current = current.max(1) * 100;
            } else if part == "thousand" {
                total += current.max(1) * 1_000;
                current = 0;
            } else if part == "million" {
                total += current.max(1) * 1_000_000;
                current = 0;
            } else {
                return None;
            }
            saw_any = true;
        }
    }
    saw_any.then_some(total + current)
}

/// Splits a token into (leading punctuation, word, trailing punctuation).
fn split_punct(token: &str) -> (&str, &str, &str) {
    let start = token.find(|c: char| c.is_alphanumeric()).unwrap_or(token.len());
    let end = token
        .rfind(|c: char| c.is_alphanumeric())
        .map(|i| i + token[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1))
        .unwrap_or(start);
    (&token[..start], &token[start..end.max(start)], &token[end.max(start)..])
}

/// "twenty five people" -> "25 people", "two hundred and ten" -> "210",
/// "fifty percent" -> "50%". Following common style guides, a lone one to nine stays a
/// word ("one of them"), so only multi-word numbers or values of ten and up change.
pub fn numbers_to_digits(text: &str) -> String {
    let tokens: Vec<&str> = text.split(' ').collect();
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let (lead, word, _) = split_punct(tokens[i]);
        if !is_number_word(&word.to_lowercase()) {
            out.push(tokens[i].to_string());
            i += 1;
            continue;
        }

        // Collect a run of number words (allowing "and" between them); stop at punctuation.
        let mut run: Vec<String> = Vec::new();
        let mut j = i;
        let mut trail = "";
        while j < tokens.len() {
            let (l, w, t) = split_punct(tokens[j]);
            let lw = w.to_lowercase();
            if j > i && !l.is_empty() {
                break;
            }
            if is_number_word(&lw) {
                run.push(lw);
                trail = t;
                j += 1;
                if !t.is_empty() {
                    break;
                }
            } else if lw == "and"
                && !run.is_empty()
                && t.is_empty()
                && j + 1 < tokens.len()
                && is_number_word(&split_punct(tokens[j + 1]).1.to_lowercase())
            {
                j += 1;
            } else {
                break;
            }
        }

        let value = parse_number(&run);
        let single_small = run.len() == 1 && !run[0].contains('-') && value.is_some_and(|v| v < 10);
        match value {
            Some(v) if !single_small => {
                // "fifty percent" -> "50%"
                let mut s = format!("{lead}{v}");
                let mut t = trail.to_string();
                if trail.is_empty() && j < tokens.len() {
                    let (_, next, next_t) = split_punct(tokens[j]);
                    if next.eq_ignore_ascii_case("percent") {
                        s.push('%');
                        t = next_t.to_string();
                        j += 1;
                    }
                }
                s.push_str(&t);
                out.push(s);
                i = j;
            }
            _ => {
                out.push(tokens[i].to_string());
                i += 1;
            }
        }
    }
    out.join(" ")
}

static EMOJI_RULES: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    let pairs: &[(&str, &str)] = &[
        (r"(?:crying laughing|laughing|lol|joy) emoji", "😂"),
        (r"(?:smiley face|smiley) emoji|smiley face", "🙂"),
        (r"(?:smile|smiling|happy) emoji", "😊"),
        (r"(?:heart eyes) emoji", "😍"),
        (r"(?:red heart|heart|love) emoji", "❤️"),
        (r"thumbs up emoji", "👍"),
        (r"thumbs down emoji", "👎"),
        (r"(?:fire|lit) emoji", "🔥"),
        (r"(?:party|tada|celebration) emoji", "🎉"),
        (r"(?:clap|clapping) emoji", "👏"),
        (r"(?:thinking|hmm) emoji", "🤔"),
        (r"(?:wink|winking) emoji", "😉"),
        (r"(?:sad|crying) emoji", "😢"),
        (r"rocket emoji", "🚀"),
        (r"(?:check ?mark|check|tick) emoji", "✅"),
        (r"eyes emoji", "👀"),
        (r"(?:pray|praying|please) emoji", "🙏"),
        (r"(?:hundred|one hundred|100) emoji", "💯"),
        (r"(?:wave|waving) emoji", "👋"),
        (r"(?:sparkles?|sparkle) emoji", "✨"),
        (r"(?:shrug|shrugging) emoji", "🤷"),
        (r"(?:cat) emoji", "🐱"),
        (r"(?:dog) emoji", "🐶"),
    ];
    pairs
        .iter()
        .map(|(p, e)| (Regex::new(&format!(r"(?i)\b(?:{p})\b")).expect("emoji regex"), *e))
        .collect()
});

static SPACE_BEFORE_PUNCT: Lazy<Regex> = Lazy::new(|| Regex::new(r" +([.,!?])").unwrap());

/// "great job thumbs up emoji" -> "great job 👍". Most names need the word "emoji" after
/// them so normal sentences ("I love my dog") are never touched.
pub fn replace_spoken_emoji(text: &str) -> String {
    let mut out = text.to_string();
    for (re, emoji) in EMOJI_RULES.iter() {
        out = re.replace_all(&out, *emoji).into_owned();
    }
    SPACE_BEFORE_PUNCT.replace_all(&out, "$1").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_multiword_and_large_numbers() {
        assert_eq!(numbers_to_digits("we need twenty five chairs"), "we need 25 chairs");
        assert_eq!(numbers_to_digits("about two hundred and ten people"), "about 210 people");
        assert_eq!(numbers_to_digits("Twelve thousand five hundred"), "12500");
        assert_eq!(numbers_to_digits("it costs forty-two dollars."), "it costs 42 dollars.");
        assert_eq!(numbers_to_digits("fifty percent done"), "50% done");
        assert_eq!(numbers_to_digits("ten, eleven, twelve"), "10, 11, 12");
    }

    #[test]
    fn keeps_small_lone_numbers_and_normal_words() {
        assert_eq!(numbers_to_digits("one of them said two things"), "one of them said two things");
        assert_eq!(numbers_to_digits("you and me"), "you and me");
        assert_eq!(numbers_to_digits("bread and butter"), "bread and butter");
        assert_eq!(numbers_to_digits(""), "");
    }

    #[test]
    fn replaces_spoken_emoji_only_when_named() {
        assert_eq!(replace_spoken_emoji("great job thumbs up emoji"), "great job 👍");
        assert_eq!(replace_spoken_emoji("See you soon smiley face."), "See you soon 🙂.");
        assert_eq!(replace_spoken_emoji("Shipped it! Rocket emoji Party emoji"), "Shipped it! 🚀 🎉");
        assert_eq!(replace_spoken_emoji("I love my dog and the fire was warm"), "I love my dog and the fire was warm");
    }

    #[test]
    fn apply_formatting_respects_toggles() {
        let t = "twenty five likes thumbs up emoji";
        assert_eq!(apply_formatting(t, false, false), t);
        assert_eq!(apply_formatting(t, true, true), "25 likes 👍");
    }
}
