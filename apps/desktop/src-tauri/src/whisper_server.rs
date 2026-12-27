//! Keeps a Whisper model loaded between phrases.
//!
//! `whisper-cli.exe` reloads the model for every phrase. This module starts the bundled
//! `whisper-server.exe` once per model, bound to 127.0.0.1 on a free port, and sends each
//! phrase to it over HTTP. The server is stopped after 2 idle hours, when the model
//! changes and when the app exits. Errors are returned so the caller can fall back to
//! the CLI.

use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio::process::Child;
use tokio::sync::Mutex;

const IDLE_STOP: Duration = Duration::from_secs(2 * 60 * 60);
const LOAD_TIMEOUT: Duration = Duration::from_secs(90);
pub const SERVER_EXE: &str = if cfg!(windows) { "whisper-server.exe" } else { "whisper-server" };

struct Server {
    child: Child,
    port: u16,
    model: PathBuf,
    last_used: Instant,
}

fn slot() -> &'static Mutex<Option<Server>> {
    static SLOT: OnceLock<Mutex<Option<Server>>> = OnceLock::new();
    let s = SLOT.get_or_init(|| {
        tokio::spawn(async {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                let mut s = slot().lock().await;
                if s.as_ref().is_some_and(|srv| srv.last_used.elapsed() > IDLE_STOP) {
                    *s = None;
                    log::info!("Stopped the idle Whisper server");
                }
            }
        });
        Mutex::new(None)
    });
    let _ = SLOT_REF.set(s);
    s
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(120))
            .build()
            .expect("http client")
    })
}

fn free_port() -> Result<u16> {
    Ok(std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

fn threads() -> usize {
    // Real cores only: extra threads per core slow it down.
    num_cpus::get_physical().clamp(2, 6)
}

/// Encoder context for a clip: Whisper pads every clip to 30 s (1500 frames, 50 per
/// second). Encoding only what the phrase needs, plus a second of margin, is several
/// times faster for short commands.
pub fn audio_ctx(samples_16k: usize) -> u32 {
    let secs = samples_16k as f64 / 16_000.0;
    let frames = ((secs + 1.0) * 50.0).ceil() as u32;
    (frames.div_ceil(64) * 64).clamp(320, 1500)
}

async fn start(exe: &Path, model: &Path) -> Result<Server> {
    let port = free_port()?;
    let mut cmd = tokio::process::Command::new(exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.arg("-m")
        .arg(model)
        .args(["--host", "127.0.0.1", "--port", &port.to_string(), "-t", &threads().to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| anyhow!("could not start whisper-server: {e}"))?;
    let started = Instant::now();
    let health = format!("http://127.0.0.1:{port}/health");
    loop {
        if let Some(status) = child.try_wait()? {
            return Err(anyhow!("whisper-server exited while loading ({status})"));
        }
        if let Ok(r) = client().get(&health).timeout(Duration::from_secs(2)).send().await {
            if r.status().is_success() {
                break;
            }
        }
        if started.elapsed() > LOAD_TIMEOUT {
            return Err(anyhow!("whisper-server did not load the model in time"));
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    log::info!("Whisper server loaded {} in {} ms", model.display(), started.elapsed().as_millis());
    Ok(Server { child, port, model: model.to_path_buf(), last_used: Instant::now() })
}

/// Whether the server already has `model` in memory. False while it is still loading.
pub fn is_loaded(model: &Path) -> bool {
    slot().try_lock().is_ok_and(|s| s.as_ref().is_some_and(|srv| srv.model == model))
}

/// Returns the port of a running server for `model`, starting one if needed.
async fn ensure(exe: &Path, model: &Path) -> Result<u16> {
    let mut s = slot().lock().await;
    if let Some(srv) = s.as_mut() {
        if srv.model == model && srv.child.try_wait()?.is_none() {
            srv.last_used = Instant::now();
            return Ok(srv.port);
        }
    }
    *s = None;
    let srv = start(exe, model).await?;
    let port = srv.port;
    *s = Some(srv);
    Ok(port)
}

/// Transcribes a 16 kHz mono WAV clip with the server for `model`.
pub async fn transcribe(
    exe: &Path,
    model: &Path,
    wav: Vec<u8>,
    samples: usize,
    language: &str,
    translate: bool,
) -> Result<String> {
    let port = ensure(exe, model).await?;
    // The server keeps request parameters between calls, so send every one each time.
    let form = reqwest::multipart::Form::new()
        .part("file", reqwest::multipart::Part::bytes(wav).file_name("clip.wav").mime_str("audio/wav")?)
        .text("response_format", "text")
        .text("language", language.to_string())
        .text("translate", translate.to_string())
        .text("audio_ctx", audio_ctx(samples).to_string())
        .text("best_of", "1")
        .text("beam_size", "-1")
        .text("temperature", "0")
        // No temperature-fallback retries (each retry is another full decode),
        // no text carried over from the previous phrase, no timestamps.
        .text("temperature_inc", "0")
        .text("no_context", "true")
        .text("no_timestamps", "true");
    let res = client()
        .post(format!("http://127.0.0.1:{port}/inference"))
        .multipart(form)
        .send()
        .await?;
    if !res.status().is_success() {
        let status = res.status();
        *slot().lock().await = None;
        return Err(anyhow!("whisper-server answered {status}"));
    }
    Ok(res.text().await?.trim().to_string())
}

/// Starts the server in the background so the model is ready when the phrase ends.
pub fn prewarm(exe: PathBuf, model: PathBuf) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = ensure(&exe, &model).await {
            log::warn!("Whisper server prewarm failed: {e:#}");
        }
    });
}

/// Stops the server at app exit.
pub fn shutdown_sync() {
    if let Some(m) = SLOT_REF.get() {
        if let Ok(mut s) = m.try_lock() {
            *s = None;
        }
    }
}

// Lets shutdown_sync reach the slot without starting the idle task.
static SLOT_REF: OnceLock<&'static Mutex<Option<Server>>> = OnceLock::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_ctx_fits_the_phrase() {
        assert_eq!(audio_ctx(0), 320);
        assert_eq!(audio_ctx(16_000 * 4), 320);
        assert_eq!(audio_ctx(16_000 * 10), 576);
        assert_eq!(audio_ctx(16_000 * 60), 1500);
    }

    /// Runs a real clip when WHISPER_TEST_SERVER, WHISPER_TEST_MODEL and WHISPER_TEST_WAV
    /// point at whisper-server, a ggml model and a 16 kHz mono 16-bit WAV.
    #[tokio::test]
    #[ignore]
    async fn transcribes_with_a_real_server() {
        let exe = PathBuf::from(std::env::var("WHISPER_TEST_SERVER").unwrap());
        let model = PathBuf::from(std::env::var("WHISPER_TEST_MODEL").unwrap());
        let wav = std::fs::read(std::env::var("WHISPER_TEST_WAV").unwrap()).unwrap();
        let samples = (wav.len() - 44) / 2;
        for _ in 0..3 {
            let t = Instant::now();
            let text = transcribe(&exe, &model, wav.clone(), samples, "en", false).await.unwrap();
            eprintln!("{} ms: {text}", t.elapsed().as_millis());
            assert!(text.contains("posted"));
        }
        shutdown_sync();
    }
}
