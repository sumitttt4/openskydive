//! Turns speech into text while the user is still talking.
//!
//! At every short pause the words so far are decoded in the background. When the recording
//! ends, that text is used at once if nothing more was said. Otherwise only the part after
//! the last long pause is decoded. The final audio is always checked for quiet speech that
//! came after the background decode, so no words are lost for speed.

use crate::audio::{resample_to_16k, AudioTap};
use crate::transcribe::{TranscriptionEngine, TranscriptionOutput};
use anyhow::Result;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

/// Silence before the words so far are decoded.
const PAUSE_MS: u64 = 200;
/// A long recording is decoded in parts of at least this length, split only at a clear pause.
const PART_SECS: usize = 8;
const SPLIT_PAUSE_MS: u64 = 500;
/// Silence that ends a recording once the command sounds finished.
pub const FINISHED_MS: u64 = 1000;
const FRAME: usize = 320; // 20 ms at 16 kHz

/// What the microphone callback knows, shared with the background decoder.
pub struct Voice {
    pub heard: AtomicBool,
    pub now_ms: AtomicU64,
    pub last_voice_ms: AtomicU64,
    /// `last_voice_ms` when the words so far sounded like a finished command.
    finished_at: AtomicU64,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            heard: AtomicBool::new(false),
            now_ms: AtomicU64::new(0),
            last_voice_ms: AtomicU64::new(0),
            finished_at: AtomicU64::new(u64::MAX),
        }
    }
}

impl Voice {
    fn quiet_ms(&self) -> u64 {
        self.now_ms.load(Ordering::Relaxed).saturating_sub(self.last_voice_ms.load(Ordering::Relaxed))
    }
    /// The command sounds finished and nothing was said since.
    pub fn sounds_finished(&self) -> bool {
        self.finished_at.load(Ordering::Relaxed) == self.last_voice_ms.load(Ordering::Relaxed)
    }
}

/// Positions are in source samples, before resampling.
#[derive(Default)]
struct Text {
    /// Everything before this is final and in `kept`.
    kept_to: usize,
    kept: String,
    /// `recent` covers `kept_to..recent_to`.
    recent_to: usize,
    recent: String,
}

pub struct Early {
    rate: u32,
    closed: AtomicBool,
    text: Mutex<Text>,
}

fn join(a: &str, b: &str) -> String {
    format!("{} {}", a.trim(), b.trim()).trim().to_string()
}

/// Whether `text` reads like a whole command rather than one the user is still saying.
fn is_finished(text: &str) -> bool {
    const OPEN_ENDS: &[&str] = &[
        "a", "about", "also", "an", "and", "at", "because", "but", "by", "called", "for", "from", "her", "his",
        "if", "in", "into", "is", "like", "my", "named", "of", "on", "or", "please", "saying", "says", "so",
        "that", "the", "their", "then", "this", "to", "uh", "um", "when", "which", "with", "your",
    ];
    // Dictated text often has thinking pauses, so it keeps the longer wait.
    const DICTATES: &[&str] = &["write", "type", "draft", "reply", "compose", "note", "email", "message", "say", "tell"];
    let lower = text.to_lowercase();
    if lower.trim_end().ends_with([',', ':', ';', '-']) || lower.trim_end().ends_with("...") {
        return false;
    }
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    words.len() >= 2
        && !words.last().is_some_and(|w| OPEN_ENDS.contains(w))
        && !words.iter().any(|w| DICTATES.contains(w))
}

fn loudness(frame: &[f32]) -> f32 {
    (frame.iter().map(|x| x * x).sum::<f32>() / frame.len().max(1) as f32).sqrt()
}

/// No speech in `samples[covered..]`, judged against the pause just before it. A click of
/// the mouse or hotkey is shorter than the 60 ms that counts as speech.
fn quiet_after(samples: &[f32], covered: usize) -> bool {
    let covered = covered.min(samples.len());
    let pause = &samples[covered.saturating_sub(16 * PAUSE_MS as usize * 3 / 4)..covered];
    let room = pause.chunks(FRAME).map(loudness).fold(0.0f32, f32::max);
    let limit = (room * 1.6).max(0.004);
    let mut run = 0;
    for frame in samples[covered..].chunks(FRAME) {
        run = if loudness(frame) > limit { run + 1 } else { 0 };
        if run >= 3 {
            return false;
        }
    }
    true
}

impl Early {
    /// Starts decoding pauses of the recording behind `tap`. `on_text` gets the words so far.
    pub fn start<F>(
        engine: Box<dyn TranscriptionEngine>,
        tap: AudioTap,
        voice: Arc<Voice>,
        language: String,
        on_text: F,
    ) -> Arc<Self>
    where
        F: Fn(String) + Send + 'static,
    {
        let early = Arc::new(Self { rate: tap.rate, closed: AtomicBool::new(false), text: Mutex::default() });
        let me = early.clone();
        tauri::async_runtime::spawn(async move {
            let mut decoded_voice = 0;
            while !me.closed.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(30)).await;
                let last_voice = voice.last_voice_ms.load(Ordering::Relaxed);
                if !voice.heard.load(Ordering::Relaxed)
                    || last_voice == decoded_voice
                    || voice.quiet_ms() < PAUSE_MS
                    || !engine.is_loaded()
                {
                    continue;
                }
                let mut text = me.text.lock().await;
                if me.closed.load(Ordering::SeqCst) {
                    break;
                }
                let part = tap.since(text.kept_to);
                let to = text.kept_to + part.len();
                let Ok(samples) = resample_to_16k(&part, me.rate) else { break };
                let Ok(out) = engine.transcribe(&samples, &language).await else { break };
                decoded_voice = last_voice;
                text.recent = out.text;
                text.recent_to = to;
                let whole = join(&text.kept, &text.recent);
                if language.starts_with("en") && is_finished(&whole) {
                    voice.finished_at.store(last_voice, Ordering::Relaxed);
                }
                // Still the same pause and long enough: this part is final.
                if samples.len() >= PART_SECS * 16_000
                    && voice.last_voice_ms.load(Ordering::Relaxed) == last_voice
                    && voice.quiet_ms() >= SPLIT_PAUSE_MS
                {
                    text.kept = whole.clone();
                    text.kept_to = to;
                    text.recent.clear();
                }
                drop(text);
                if !whole.is_empty() && !me.closed.load(Ordering::SeqCst) {
                    on_text(whole);
                }
            }
        });
        early
    }

    /// Stops background decoding.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    /// Text of the whole recording, decoding only what the background did not cover.
    pub async fn finish(
        &self,
        engine: &dyn TranscriptionEngine,
        samples_16k: &[f32],
        language: &str,
    ) -> Result<TranscriptionOutput> {
        self.close();
        let started = std::time::Instant::now();
        // Waits for a decode that is under way: it usually covers everything said.
        let text = self.text.lock().await;
        let at = |n: usize| ((n as u64 * 16_000 / self.rate.max(1) as u64) as usize).min(samples_16k.len());
        let whole = join(&text.kept, &text.recent);
        if !whole.is_empty() && quiet_after(samples_16k, at(text.recent_to)) {
            return Ok(TranscriptionOutput {
                text: whole,
                engine_used: engine.id().to_string(),
                latency_ms: started.elapsed().as_millis() as u64,
            });
        }
        let mut out = engine.transcribe(&samples_16k[at(text.kept_to)..], language).await?;
        out.text = join(&text.kept, &out.text);
        out.latency_ms = started.elapsed().as_millis() as u64;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::future::BoxFuture;
    use std::sync::Mutex as Plain;

    /// Answers with the length it was given, and remembers each call.
    struct Fake(Arc<Plain<Vec<usize>>>);
    impl TranscriptionEngine for Fake {
        fn id(&self) -> &str {
            "fake"
        }
        fn transcribe<'a>(&'a self, pcm: &'a [f32], _: &'a str) -> BoxFuture<'a, Result<TranscriptionOutput>> {
            Box::pin(async move {
                self.0.lock().unwrap().push(pcm.len());
                Ok(TranscriptionOutput { text: format!("open {}", pcm.len()), engine_used: "fake".into(), latency_ms: 0 })
            })
        }
    }

    fn speech(ms: usize) -> Vec<f32> {
        (0..ms * 16).map(|i| (i as f32 * 0.2).sin() * 0.1).collect()
    }
    fn room(ms: usize) -> Vec<f32> {
        (0..ms * 16).map(|i| (i as f32 * 0.7).sin() * 0.001).collect()
    }

    #[test]
    fn quiet_speech_after_the_pause_is_noticed_and_a_click_is_not() {
        let mut clip = [speech(800), room(250)].concat();
        let covered = clip.len();
        clip.extend(room(300));
        assert!(quiet_after(&clip, covered));
        clip.extend(speech(30));
        clip.extend(room(100));
        assert!(quiet_after(&clip, covered));
        clip.extend(speech(200).iter().map(|x| x * 0.1));
        assert!(!quiet_after(&clip, covered));
    }

    #[test]
    fn only_whole_commands_end_early() {
        for yes in ["Open Chrome.", "Search for running shoes", "Turn on dark mode."] {
            assert!(is_finished(yes), "{yes}");
        }
        for no in ["Open", "Open Chrome and", "Send this to.", "Open my,", "Write a post for X.", "Reply to Maya", ""] {
            assert!(!is_finished(no), "{no}");
        }
    }

    #[tokio::test]
    async fn uses_the_text_from_the_pause_unless_more_was_said() {
        let calls = Arc::new(Plain::new(vec![]));
        let first = [speech(800), room(250)].concat();
        let tap = AudioTap { rate: 16_000, buffer: Arc::new(Plain::new(first.clone())) };
        let run = |tap: AudioTap| {
            let voice = Arc::new(Voice::default());
            voice.heard.store(true, Ordering::Relaxed);
            voice.last_voice_ms.store(800, Ordering::Relaxed);
            voice.now_ms.store(1050, Ordering::Relaxed);
            let early = Early::start(Box::new(Fake(calls.clone())), tap, voice.clone(), "en".into(), |_| {});
            (early, voice)
        };
        let engine = Fake(calls.clone());

        let (early, voice) = run(tap.clone());
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(voice.sounds_finished());
        let out = early.finish(&engine, &[first.clone(), room(400)].concat(), "en").await.unwrap();
        assert_eq!(out.text, format!("open {}", first.len()));
        assert_eq!(calls.lock().unwrap().len(), 1);

        let (early, _) = run(tap);
        tokio::time::sleep(Duration::from_millis(200)).await;
        let longer = [first.clone(), speech(500)].concat();
        let out = early.finish(&engine, &longer, "en").await.unwrap();
        assert_eq!(out.text, format!("open {}", longer.len()));
        assert_eq!(calls.lock().unwrap().len(), 3);
    }

    /// Plays a real clip in real time. Needs the same variables as `sherpa_native`'s test.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn real_clip_is_ready_when_the_recording_ends() {
        let dir = std::path::PathBuf::from(std::env::var("SHERPA_TEST_RUNTIME").unwrap());
        let model = std::path::PathBuf::from(std::env::var("SHERPA_TEST_MODEL").unwrap());
        crate::sherpa_native::get(&dir, &model).unwrap();
        let engine = || crate::transcribe::ParakeetEngine::new(model.clone(), Some(dir.join("runner.exe")));
        let bytes = std::fs::read(model.join("test_wavs/0.wav")).unwrap();
        let mut clip: Vec<f32> = bytes[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        clip.extend(room(1200));
        let full = engine().transcribe(&clip, "en").await.unwrap();
        let tap = AudioTap { rate: 16_000, buffer: Arc::new(Plain::new(vec![])) };
        let voice = Arc::new(Voice::default());
        let early = Early::start(Box::new(engine()), tap.clone(), voice.clone(), "en".into(), |t| eprintln!("  so far: {t}"));
        let mut tick = tokio::time::interval(Duration::from_millis(33));
        let mut ended = 0;
        for (i, chunk) in clip.chunks(528).enumerate() {
            tick.tick().await;
            tap.buffer.lock().unwrap().extend_from_slice(chunk);
            let now = i as u64 * 33;
            ended = i * 528 + chunk.len();
            voice.now_ms.store(now, Ordering::Relaxed);
            if loudness(chunk) > 0.01 {
                voice.heard.store(true, Ordering::Relaxed);
                voice.last_voice_ms.store(now, Ordering::Relaxed);
            } else if voice.sounds_finished() && voice.quiet_ms() >= FINISHED_MS {
                break;
            }
        }
        let out = early.finish(&engine(), &clip[..ended], "en").await.unwrap();
        eprintln!("full decode {} ms: {}", full.latency_ms, full.text);
        eprintln!("wait after recording {} ms (ended after {} ms of silence): {}", out.latency_ms, voice.quiet_ms(), out.text);
        assert!(!out.text.is_empty());
    }
}
