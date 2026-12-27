use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::pin::Pin;
use std::time::Duration;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDescriptor {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub description: String,
    pub disk_size_mb: u64,
    pub ram_usage_mb: u64,
    pub languages: String,
    pub streaming_partials: bool,
    pub recommended: bool,
    pub download_url: String,
    pub file_name: String,
    pub installed: bool,
    /// Whether the speech runtime this model needs was found (bundled or user-provided).
    #[serde(default)]
    pub runtime_ready: bool,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub model_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f32,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionOutput {
    pub text: String,
    pub engine_used: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ByokConfig {
    pub enabled: bool,
    pub provider: String, // "openai" | "sarvam" | "smallest"
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
    pub language: String,
}

impl Default for ByokConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: "openai".into(),
            endpoint: "https://api.openai.com/v1/audio/transcriptions".into(),
            api_key: String::new(),
            model: "whisper-1".into(),
            language: "en".into(),
        }
    }
}

/// Core abstraction implemented by local ONNX/Whisper engines and BYOK HTTP fallback.
pub trait TranscriptionEngine: Send + Sync {
    fn id(&self) -> &str;
    fn supports_live_partials(&self) -> bool {
        false
    }
    /// Starts loading the model in the background, if the engine keeps one in memory.
    fn prewarm(&self) {}
    /// Frees the model's memory, if the engine keeps one.
    fn release(&self) {}
    /// Whether a phrase can be decoded now, without loading the model first.
    fn is_loaded(&self) -> bool {
        true
    }
    fn transcribe<'a>(
        &'a self,
        pcm_16k_mono: &'a [f32],
        language: &'a str,
    ) -> BoxFuture<'a, Result<TranscriptionOutput>>;
}

/// Local Sherpa-ONNX Parakeet TDT v3 engine (fast CPU/DirectML + live partial captions).
/// Which bundled speech runtime an engine needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeKind {
    Sherpa,
    Whisper,
}

impl RuntimeKind {
    fn folder(self) -> &'static str {
        match self {
            RuntimeKind::Sherpa => "sherpa-onnx",
            RuntimeKind::Whisper => "whisper",
        }
    }
    fn exe(self) -> &'static str {
        match self {
            RuntimeKind::Sherpa => "sherpa-onnx-offline.exe",
            RuntimeKind::Whisper => "whisper-cli.exe",
        }
    }
}

/// Locates a speech runtime executable. Looks first in the runtimes bundled with the installer
/// (`<install dir>/runtimes/<kind>/`), then in the user's models folder as a manual override.
pub fn find_runtime(kind: RuntimeKind, bundled_dir: Option<&Path>, models_dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = bundled_dir {
        candidates.push(dir.join(kind.folder()).join(kind.exe()));
    }
    candidates.push(models_dir.join(kind.folder()).join(kind.exe()));
    candidates.push(models_dir.join("parakeet-tdt-v3").join(kind.exe()));
    candidates.push(models_dir.join(kind.exe()));
    candidates.into_iter().find(|p| p.is_file())
}

/// Builds a runner command with its folder as working directory (so its DLLs load) and,
/// on Windows, without flashing a console window.
fn runner_command(exe: &Path) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.kill_on_drop(true);
    cmd
}

/// Longest a kept-loaded engine may take before the app falls back to the one-shot runner.
/// A loaded engine that misses it is switched off for the session. One that is still loading
/// (a cold disk or an antivirus scan) gets longer and stays on: the one-shot runner would
/// read the same files from disk again for every phrase.
const FAST_PATH_LIMIT: std::time::Duration = std::time::Duration::from_secs(20);
const LOADING_LIMIT: std::time::Duration = std::time::Duration::from_secs(45);
static FAST_PARAKEET_OFF: AtomicBool = AtomicBool::new(false);
static FAST_WHISPER_OFF: AtomicBool = AtomicBool::new(false);

pub const QUICK_ID: &str = "moonshine-base-en";
pub const QUICK_DIR: &str = "quick-english";
const LARGE_ID: &str = "whisper-large-v3-turbo";

/// How slow each model is on this PC: 100 means as long as a command may take.
static SLOWNESS: std::sync::Mutex<Vec<(String, u64)>> = std::sync::Mutex::new(Vec::new());

/// Remembers how long a loaded model took for a clip. One slow moment alone counts half.
pub fn note_speed(id: &str, took_ms: u64, samples: usize) {
    let allowed = 1200 + samples as u64 / 16 / 10;
    let now = (took_ms * 100 / allowed).min(1000);
    if let Ok(mut all) = SLOWNESS.lock() {
        match all.iter_mut().find(|(known, _)| known == id) {
            Some((_, old)) => *old = (*old + now) / 2,
            None => all.push((id.to_string(), now)),
        }
    }
}

/// Whether this model makes the user wait. Whisper Large does on any processor, so it counts
/// as slow until measured.
pub fn is_slow(id: &str) -> bool {
    SLOWNESS.lock().ok()
        .and_then(|all| all.iter().find(|(known, _)| known == id).map(|(_, s)| *s > 100))
        .unwrap_or(id == LARGE_ID)
}

/// The small English model that ships with the app (Moonshine Base). It answers when the
/// chosen model is slow on this PC or still loading.
pub struct QuickEngine {
    pub model_dir: PathBuf,
    pub runtime_dir: PathBuf,
}

impl QuickEngine {
    /// Finds the model that came with the installer, or one downloaded into the models folder.
    pub fn find(runner: Option<PathBuf>, bundled_dir: Option<&Path>, models_dir: &Path) -> Option<Self> {
        let runtime_dir = runner?.parent()?.to_path_buf();
        let model_dir = [bundled_dir, Some(models_dir)].into_iter().flatten().map(|d| d.join(QUICK_DIR))
            .find(|d| crate::sherpa_native::QUICK_FILES.iter().all(|f| valid_model_file(&d.join(f))))?;
        Some(Self { model_dir, runtime_dir })
    }
}

impl TranscriptionEngine for QuickEngine {
    fn id(&self) -> &str {
        QUICK_ID
    }
    fn is_loaded(&self) -> bool {
        crate::sherpa_native::is_loaded(&self.model_dir)
    }
    fn release(&self) {
        crate::sherpa_native::release(&self.model_dir);
    }
    fn prewarm(&self) {
        crate::sherpa_native::prewarm(self.runtime_dir.clone(), self.model_dir.clone());
    }
    fn transcribe<'a>(&'a self, pcm: &'a [f32], _language: &'a str) -> BoxFuture<'a, Result<TranscriptionOutput>> {
        Box::pin(async move {
            let started = std::time::Instant::now();
            let loaded = self.is_loaded();
            let samples = pcm.len();
            let (runtime, model, pcm) = (self.runtime_dir.clone(), self.model_dir.clone(), pcm.to_vec());
            let task = tokio::task::spawn_blocking(move || crate::sherpa_native::get(&runtime, &model)?.transcribe(&pcm));
            let text = tokio::time::timeout(FAST_PATH_LIMIT, task).await
                .map_err(|_| anyhow!("Speech took too long. Close other heavy apps and try again."))???;
            if loaded {
                note_speed(QUICK_ID, started.elapsed().as_millis() as u64, samples);
            }
            Ok(TranscriptionOutput { text, engine_used: QUICK_ID.into(), latency_ms: started.elapsed().as_millis() as u64 })
        })
    }
}

pub struct ParakeetEngine {
    pub model_dir: PathBuf,
    pub runner: Option<PathBuf>,
}

impl ParakeetEngine {
    pub fn new(model_dir: PathBuf, runner: Option<PathBuf>) -> Self {
        Self { model_dir, runner }
    }

    pub fn is_ready(&self) -> bool {
        ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"]
            .iter()
            .all(|f| self.model_dir.join(f).exists())
    }
}

impl TranscriptionEngine for ParakeetEngine {
    fn id(&self) -> &str {
        "parakeet-tdt-v3"
    }

    fn supports_live_partials(&self) -> bool {
        true
    }

    fn is_loaded(&self) -> bool {
        crate::sherpa_native::is_loaded(&self.model_dir)
    }

    fn release(&self) {
        crate::sherpa_native::release(&self.model_dir);
    }

    fn prewarm(&self) {
        if let (Some(runner), true) = (self.runner.as_ref(), self.is_ready()) {
            if let Some(dir) = runner.parent() {
                crate::sherpa_native::prewarm(dir.to_path_buf(), self.model_dir.clone());
            }
        }
    }

    fn transcribe<'a>(
        &'a self,
        pcm_16k_mono: &'a [f32],
        _language: &'a str,
    ) -> BoxFuture<'a, Result<TranscriptionOutput>> {
        Box::pin(async move {
            let started = std::time::Instant::now();
            if pcm_16k_mono.is_empty() {
                return Ok(TranscriptionOutput {
                    text: String::new(),
                    engine_used: self.id().to_string(),
                    latency_ms: 0,
                });
            }

            if !self.is_ready() {
                return Err(anyhow!(
                    "Parakeet TDT v3 weights are not downloaded yet. Download them in Voice & Hotkey."
                ));
            }

            // Fast path: decode with the model kept in memory (see sherpa_native).
            // If it cannot load, fall back to the one-shot runner below.
            let fast_dir = self.runner.as_ref().and_then(|r| r.parent()).map(Path::to_path_buf)
                .filter(|_| !FAST_PARAKEET_OFF.load(Ordering::Relaxed));
            if let Some(dir) = fast_dir {
                let loaded = self.is_loaded();
                let limit = if loaded { FAST_PATH_LIMIT } else { LOADING_LIMIT };
                let model_dir = self.model_dir.clone();
                let pcm = pcm_16k_mono.to_vec();
                let task = tokio::task::spawn_blocking(move || {
                    crate::sherpa_native::get(&dir, &model_dir)?.transcribe(&pcm)
                });
                let native = match tokio::time::timeout(limit, task).await {
                    Ok(joined) => joined,
                    Err(_) => {
                        // Too slow on this PC: use the runner for the rest of the session.
                        FAST_PARAKEET_OFF.store(loaded, Ordering::Relaxed);
                        note_speed(self.id(), 60_000, 0);
                        Ok(Err(anyhow!("timed out after {} s", limit.as_secs())))
                    }
                };
                match native {
                    Ok(Ok(text)) => {
                        if loaded {
                            note_speed(self.id(), started.elapsed().as_millis() as u64, pcm_16k_mono.len());
                        }
                        return Ok(TranscriptionOutput {
                            text,
                            engine_used: self.id().to_string(),
                            latency_ms: started.elapsed().as_millis() as u64,
                        });
                    }
                    Ok(Err(e)) => log::debug!("In-memory Parakeet skipped: {e:#}"),
                    Err(e) => log::warn!("In-memory Parakeet task failed: {e}"),
                }
            }

            let wav_bytes = encode_wav_pcm16(pcm_16k_mono, 16_000);
            let tmp_wav = std::env::temp_dir().join(format!(
                "openskydive-parakeet-{}.wav",
                uuid::Uuid::new_v4()
            ));
            tokio::fs::write(&tmp_wav, &wav_bytes).await?;

            let text = if let Some(sidecar) = self.runner.as_ref() {
                let output = runner_command(sidecar)
                    .arg(format!("--tokens={}", self.model_dir.join("tokens.txt").display()))
                    .arg(format!("--encoder={}", self.model_dir.join("encoder.int8.onnx").display()))
                    .arg(format!("--decoder={}", self.model_dir.join("decoder.int8.onnx").display()))
                    .arg(format!("--joiner={}", self.model_dir.join("joiner.int8.onnx").display()))
                    .arg("--model-type=nemo_transducer")
                    .arg("--num-threads=4")
                    .arg(&tmp_wav)
                    .output()
                    .await
                    .map_err(|e| anyhow!(
                        "Could not start Parakeet speech runtime ({}): {e}. Check antivirus quarantine or reinstall OpenSkydive.",
                        sidecar.display()
                    ))?;
                let _ = tokio::fs::remove_file(&tmp_wav).await;
                if !output.status.success() {
                    return Err(anyhow!(
                        "Parakeet local runner failed: {}",
                        runner_error_tail(&output.stderr)
                    ));
                }
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                parse_sherpa_output(&stdout, &stderr)
                    .ok_or_else(|| anyhow!("Parakeet runner returned no transcript"))?
            } else {
                let _ = tokio::fs::remove_file(&tmp_wav).await;
                return Err(anyhow!(
                    "Speech runtime (sherpa-onnx) is missing. Reinstall OpenSkydive, or place sherpa-onnx-offline.exe and its DLLs in {}.",
                    self.model_dir.parent().unwrap_or(&self.model_dir).join("sherpa-onnx").display()
                ));
            };

            Ok(TranscriptionOutput {
                text,
                engine_used: self.id().to_string(),
                latency_ms: started.elapsed().as_millis() as u64,
            })
        })
    }
}

/// Local Whisper Large v3 Turbo engine (whisper-rs / whisper.cpp with CUDA/Vulkan/DirectML).
pub struct WhisperEngine {
    pub id: String,
    pub model_path: PathBuf,
    pub runner: Option<PathBuf>,
    /// Translate speech in any language into English text (whisper.cpp `-tr`).
    pub translate: bool,
}

impl WhisperEngine {
    pub fn new(id: &str, model_path: PathBuf, runner: Option<PathBuf>) -> Self {
        Self {
            id: id.to_string(),
            model_path,
            runner,
            translate: false,
        }
    }

    pub fn with_translate(mut self, translate: bool) -> Self {
        self.translate = translate;
        self
    }

    pub fn is_ready(&self) -> bool {
        self.model_path.exists()
    }
}

impl WhisperEngine {
    fn server_exe(&self) -> Option<PathBuf> {
        let exe = self.runner.as_ref()?.parent()?.join(crate::whisper_server::SERVER_EXE);
        exe.exists().then_some(exe)
    }
}

impl TranscriptionEngine for WhisperEngine {
    fn id(&self) -> &str {
        &self.id
    }

    fn is_loaded(&self) -> bool {
        crate::whisper_server::is_loaded(&self.model_path)
    }

    fn release(&self) {
        crate::whisper_server::shutdown_sync();
    }

    fn prewarm(&self) {
        if let (Some(exe), true) = (self.server_exe(), self.is_ready()) {
            crate::whisper_server::prewarm(exe, self.model_path.clone());
        }
    }

    fn transcribe<'a>(
        &'a self,
        pcm_16k_mono: &'a [f32],
        language: &'a str,
    ) -> BoxFuture<'a, Result<TranscriptionOutput>> {
        Box::pin(async move {
            let started = std::time::Instant::now();
            if pcm_16k_mono.is_empty() {
                return Ok(TranscriptionOutput {
                    text: String::new(),
                    engine_used: self.id().to_string(),
                    latency_ms: 0,
                });
            }

            if !self.is_ready() {
                return Err(anyhow!(
                    "Whisper weights are not downloaded yet. Download them in Voice & Hotkey."
                ));
            }

            let wav_bytes = encode_wav_pcm16(pcm_16k_mono, 16_000);

            // Fast path: the model stays loaded in whisper-server (see whisper_server).
            if let Some(exe) = self.server_exe().filter(|_| !FAST_WHISPER_OFF.load(Ordering::Relaxed)) {
                let loaded = self.is_loaded();
                let limit = if loaded { FAST_PATH_LIMIT } else { LOADING_LIMIT };
                let fast = crate::whisper_server::transcribe(
                    &exe, &self.model_path, wav_bytes.clone(), pcm_16k_mono.len(), language, self.translate,
                );
                match tokio::time::timeout(limit, fast)
                    .await
                    .unwrap_or_else(|_| {
                        // Too slow on this PC: use the CLI for the rest of the session.
                        FAST_WHISPER_OFF.store(loaded, Ordering::Relaxed);
                        if loaded {
                            crate::whisper_server::shutdown_sync();
                        }
                        Err(anyhow!("timed out after {} s", limit.as_secs()))
                    })
                {
                    Ok(text) => {
                        if loaded {
                            note_speed(self.id(), started.elapsed().as_millis() as u64, pcm_16k_mono.len());
                        }
                        return Ok(TranscriptionOutput {
                            text,
                            engine_used: self.id().to_string(),
                            latency_ms: started.elapsed().as_millis() as u64,
                        });
                    }
                    Err(e) => log::warn!("Whisper server skipped: {e:#}"),
                }
            }

            let tmp_wav = std::env::temp_dir().join(format!(
                "openskydive-whisper-{}.wav",
                uuid::Uuid::new_v4()
            ));
            tokio::fs::write(&tmp_wav, &wav_bytes).await?;

            let text = if let Some(sidecar) = self.runner.as_ref() {
                let mut cmd = runner_command(sidecar);
                let ctx = crate::whisper_server::audio_ctx(pcm_16k_mono.len()).to_string();
                cmd.args(["-m", &self.model_path.to_string_lossy(), "-l", language, "-nt", "-np", "-bo", "1", "-nf", "-ac", &ctx]);
                if self.translate {
                    cmd.arg("-tr");
                }
                let output = cmd
                    .arg("-f")
                    .arg(&tmp_wav)
                    .output()
                    .await
                    .map_err(|e| anyhow!(
                        "Could not start Whisper speech runtime ({}): {e}. Check antivirus quarantine or reinstall OpenSkydive.",
                        sidecar.display()
                    ))?;
                let _ = tokio::fs::remove_file(&tmp_wav).await;
                if !output.status.success() {
                    return Err(anyhow!(
                        "Whisper local runner failed: {}",
                        runner_error_tail(&output.stderr)
                    ));
                }
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            } else {
                let _ = tokio::fs::remove_file(&tmp_wav).await;
                return Err(anyhow!(
                    "Speech runtime (whisper.cpp) is missing. Reinstall OpenSkydive, or place whisper-cli.exe and its DLLs in {}.",
                    self.model_path.parent().unwrap_or_else(|| Path::new(".")).join("whisper").display()
                ));
            };

            Ok(TranscriptionOutput {
                text,
                engine_used: self.id().to_string(),
                latency_ms: started.elapsed().as_millis() as u64,
            })
        })
    }
}

/// Optional Bring-Your-Own-Key (BYOK) HTTP transcription client supporting:
/// - OpenAI-compatible `/v1/audio/transcriptions`
/// - Sarvam AI `/speech-to-text`
/// - Smallest AI compatible endpoints
pub struct ByokHttpEngine {
    pub config: ByokConfig,
}

impl ByokHttpEngine {
    pub fn new(config: ByokConfig) -> Self {
        Self { config }
    }
}

impl TranscriptionEngine for ByokHttpEngine {
    fn id(&self) -> &str {
        "byok-http"
    }

    fn transcribe<'a>(
        &'a self,
        pcm_16k_mono: &'a [f32],
        language: &'a str,
    ) -> BoxFuture<'a, Result<TranscriptionOutput>> {
        Box::pin(async move {
            let started = std::time::Instant::now();
            if self.config.api_key.trim().is_empty() {
                return Err(anyhow!("BYOK API key is empty. Configure it in Settings."));
            }

            let wav = encode_wav_pcm16(pcm_16k_mono, 16_000);
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()?;

            let file_part = reqwest::multipart::Part::bytes(wav)
                .file_name("dictation.wav")
                .mime_str("audio/wav")?;

            let mut form = reqwest::multipart::Form::new()
                .part("file", file_part)
                .text("model", self.config.model.clone());

            let lang = if self.config.language.is_empty() {
                language.to_string()
            } else {
                self.config.language.clone()
            };
            if !lang.is_empty() && lang != "auto" {
                form = form.text("language", lang);
            }

            let mut req = client.post(&self.config.endpoint).multipart(form);
            if self.config.provider == "sarvam" {
                req = req.header("api-subscription-key", self.config.api_key.trim());
            } else {
                req = req.bearer_auth(self.config.api_key.trim());
            }

            let body: serde_json::Value = req.send().await?.error_for_status()?.json().await?;
            let text = body
                .get("text")
                .or_else(|| body.get("transcript"))
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim()
                .to_string();

            Ok(TranscriptionOutput {
                text,
                engine_used: format!("byok:{}", self.config.provider),
                latency_ms: started.elapsed().as_millis() as u64,
            })
        })
    }
}

/// Encodes 16kHz mono f32 samples into a standard RIFF WAV (PCM 16-bit) byte buffer.
/// The last meaningful line of a speech runner's stderr, at most 200 characters.
/// The full output is a long configuration dump that must not reach the overlay.
fn runner_error_tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let line = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .last()
        .unwrap_or("no error output");
    line.chars().take(200).collect()
}

pub fn encode_wav_pcm16(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let file_size = 36 + data_bytes;
    let mut buf = Vec::with_capacity((44 + data_bytes) as usize);

    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&file_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // Byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // Block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let i16_val = (clamped * i16::MAX as f32) as i16;
        buf.extend_from_slice(&i16_val.to_le_bytes());
    }

    buf
}

/// Returns the catalog of supported local speech models and checks local installation status.
pub fn list_model_catalog(models_dir: &Path) -> Vec<ModelDescriptor> {
    let mut catalog = vec![
        ModelDescriptor {
            id: "parakeet-tdt-v3".into(),
            name: "Parakeet TDT v3 (INT8)".into(),
            engine: "sherpa-onnx".into(),
            description: "Ultra-fast local speech model with live partial captions and 25 European languages.".into(),
            disk_size_mb: 640,
            ram_usage_mb: 850,
            languages: "25 languages".into(),
            streaming_partials: true,
            recommended: true,
            download_url: format!("{PARAKEET_V3_BASE}/encoder.int8.onnx"),
            file_name: "parakeet-tdt-v3/encoder.int8.onnx".into(),
            installed: false,
            runtime_ready: false,
            version: "0.6b-v3-int8".into(),
            expected_sha256: None,
        },
        ModelDescriptor {
            id: "whisper-large-v3-turbo".into(),
            name: "Whisper Large v3 Turbo (Q5_0)".into(),
            engine: "whisper-rs".into(),
            description: "Best for Hindi and other languages. Much slower than Parakeet, because it runs on the processor.".into(),
            disk_size_mb: 574,
            ram_usage_mb: 1100,
            languages: "99 languages".into(),
            streaming_partials: false,
            recommended: false,
            download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin".into(),
            file_name: "whisper-large-v3-turbo.bin".into(),
            installed: false,
            runtime_ready: false,
            version: "large-v3-turbo-q5_0".into(),
            expected_sha256: None,
        },
        ModelDescriptor {
            id: "whisper-small-en".into(),
            name: "Whisper Small English (Q5_1)".into(),
            engine: "whisper-rs".into(),
            description: "Lightweight fallback for low-RAM laptops without a discrete GPU.".into(),
            disk_size_mb: 190,
            ram_usage_mb: 420,
            languages: "English".into(),
            streaming_partials: false,
            recommended: false,
            download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en-q5_1.bin".into(),
            file_name: "whisper-small-en.bin".into(),
            installed: false,
            runtime_ready: false,
            version: "small.en-q5_1".into(),
            expected_sha256: None,
        },
        ModelDescriptor {
            id: QUICK_ID.into(),
            name: "Quick English".into(),
            engine: "sherpa-onnx".into(),
            description: "Comes with OpenSkydive. Small and fast, and steps in for English when your chosen model is slow on this PC.".into(),
            disk_size_mb: 274,
            ram_usage_mb: 410,
            languages: "English".into(),
            streaming_partials: true,
            recommended: false,
            download_url: format!("{QUICK_BASE}/encode.int8.onnx"),
            file_name: format!("{QUICK_DIR}/encode.int8.onnx"),
            installed: false,
            runtime_ready: false,
            version: "moonshine-base-en-int8".into(),
            expected_sha256: None,
        },
    ];

    for item in &mut catalog {
        item.installed = model_artifacts(item)
            .iter()
            .all(|(rel, _)| valid_model_file(&models_dir.join(rel)));
    }

    catalog
}

/// Runtime an engine/model needs.
pub fn runtime_kind_for(model_id: &str) -> RuntimeKind {
    if matches!(model_id, "parakeet-tdt-v3" | QUICK_ID) {
        RuntimeKind::Sherpa
    } else {
        RuntimeKind::Whisper
    }
}

const QUICK_BASE: &str =
    "https://huggingface.co/csukuangfj/sherpa-onnx-moonshine-base-en-int8/resolve/main";
const PARAKEET_V3_BASE: &str =
    "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/main";

/// Every file a model needs on disk, as `(path relative to models dir, download URL)`.
/// Parakeet is a 4-file transducer (encoder/decoder/joiner/tokens); previously only the encoder
/// was downloaded (and from the v2 repo), so the model could never actually load.
pub fn model_artifacts(descriptor: &ModelDescriptor) -> Vec<(String, String)> {
    if crate::talk_voices::is_voice_id(&descriptor.id) {
        crate::talk_voices::artifacts(&descriptor.id)
    } else if descriptor.id == "parakeet-tdt-v3" {
        ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"]
            .iter()
            .map(|f| (format!("parakeet-tdt-v3/{f}"), format!("{PARAKEET_V3_BASE}/{f}")))
            .collect()
    } else if descriptor.id == QUICK_ID {
        crate::sherpa_native::QUICK_FILES
            .iter()
            .map(|f| (format!("{QUICK_DIR}/{f}"), format!("{QUICK_BASE}/{f}")))
            .collect()
    } else {
        vec![(descriptor.file_name.clone(), descriptor.download_url.clone())]
    }
}

/// Removes every downloaded artifact of a model (and its folder, for multi-file models).
pub fn delete_model_files(models_dir: &Path, descriptor: &ModelDescriptor) {
    for (rel, _) in model_artifacts(descriptor) {
        let _ = std::fs::remove_file(models_dir.join(&rel));
        let _ = std::fs::remove_file(models_dir.join(&rel).with_extension("part"));
    }
    if descriptor.id == "parakeet-tdt-v3" {
        let dir = models_dir.join("parakeet-tdt-v3");
        // Only removes the folder when it is empty (user-provided runtimes are kept)
        let _ = std::fs::remove_dir(&dir);
    }
}

/// Extracts recognized text from sherpa-onnx-offline output. The runner prints its result
/// (a JSON object with a "text" field) together with logs, usually on stderr.
pub fn parse_sherpa_output(stdout: &str, stderr: &str) -> Option<String> {
    for stream in [stdout, stderr] {
        for line in stream.lines().rev() {
            let line = line.trim();
            if line.starts_with('{') && line.contains("\"text\"") {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
                        return Some(t.trim().to_string());
                    }
                }
            }
        }
    }
    None
}

/// Removes stale temporary `.part` files left behind by interrupted downloads.
pub fn cleanup_stale_parts(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file()
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("speech-") && n.ends_with(".part"))
        {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Validates that downloaded bytes are not an HTML/XML error page and meet a sane minimum size.
pub fn validate_artifact_header(rel: &str, head: &[u8], total_bytes: u64) -> Result<()> {
    if total_bytes == 0 {
        anyhow::bail!("Downloaded file {rel} was empty.");
    }
    let prefix = String::from_utf8_lossy(&head[..head.len().min(64)])
        .trim_start()
        .to_ascii_lowercase();
    if prefix.starts_with("<!doctype html")
        || prefix.starts_with("<html")
        || prefix.starts_with("<?xml")
    {
        anyhow::bail!(
            "Download server returned a web error page instead of speech model {rel}. Check your connection or firewall and retry."
        );
    }
    if rel.ends_with(".bin") && total_bytes < 1024 * 1024 {
        anyhow::bail!("Downloaded Whisper model {rel} is too small ({total_bytes} bytes). Retry the download.");
    }
    if rel.ends_with("encoder.int8.onnx") && total_bytes < 1024 * 1024 {
        anyhow::bail!("Downloaded Parakeet encoder {rel} is incomplete ({total_bytes} bytes). Retry the download.");
    }
    Ok(())
}

/// Verifies that a download URL points to a trusted model host (Hugging Face CDN).
pub fn is_trusted_model_host(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let h = host.to_ascii_lowercase();
    h == "huggingface.co"
        || h.ends_with(".huggingface.co")
        || h == "hf.co"
        || h.ends_with(".hf.co")
        || h.ends_with(".xethub.hf.co")
        || h.ends_with(".cloudfront.net")
        || h.ends_with(".amazonaws.com")
}

/// Verifies available disk space on the target drive before starting a large download.
pub fn check_free_disk_space(dir: &Path, required_bytes: u64) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

        let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
        let mut free_caller = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        if unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_caller),
                Some(&mut total),
                Some(&mut total_free),
            )
        }
        .is_ok()
        {
            // Keep 128 MB safety headroom in addition to model size.
            let needed = required_bytes.saturating_add(128 * 1024 * 1024);
            if free_caller < needed {
                let need_mb = needed / (1024 * 1024);
                let avail_mb = free_caller / (1024 * 1024);
                anyhow::bail!(
                    "Not enough free disk space in {}. Need about {need_mb} MB free, but only {avail_mb} MB is available.",
                    dir.display()
                );
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (dir, required_bytes);
    Ok(())
}

/// Verifies a computed SHA-256 hex digest against an optional pinned expected digest.
pub fn verify_sha256(computed_hex: &str, expected: Option<&str>) -> Result<()> {
    if let Some(exp) = expected.map(str::trim).filter(|s| !s.is_empty()) {
        if !computed_hex.eq_ignore_ascii_case(exp) {
            anyhow::bail!(
                "Downloaded speech model failed checksum verification (corrupted or tampered file). Retry the download."
            );
        }
    }
    Ok(())
}

/// Persists a staged download file with retry backoff for Windows antivirus scanners
/// and falls back to explicit copy+remove if rename hits a transient OS error.
async fn activate_staged_file(staged_path: &Path, dest: &Path, rel: &str) -> Result<()> {
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await.with_context(|| {
            format!("Could not create speech model folder {}", parent.display())
        })?;
    }
    if !staged_path.is_file() {
        anyhow::bail!(
            "Temporary download file for {rel} disappeared before activation (check antivirus quarantine or disk space)."
        );
    }
    let mut last_err: Option<std::io::Error> = None;
    for attempt in 0..5 {
        if dest.exists() {
            let _ = tokio::fs::remove_file(dest).await;
        }
        match tokio::fs::rename(staged_path, dest).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                tokio::time::sleep(Duration::from_millis(120 * (attempt + 1) as u64)).await;
            }
        }
    }
    // Fallback: copy then remove staged file (handles Windows Defender handle locks / cross-volume moves).
    match tokio::fs::copy(staged_path, dest).await {
        Ok(bytes) if bytes > 0 => {
            let _ = tokio::fs::remove_file(staged_path).await;
            Ok(())
        }
        Ok(_) => Err(anyhow!("Activated file for {rel} was empty. Retry the download.")),
        Err(copy_err) => Err(anyhow!(
            "Could not save {rel} to {} ({}; rename failed: {:?}). Check disk space and folder permissions.",
            dest.display(),
            copy_err,
            last_err
        )),
    }
}

/// Streams every artifact of a model to disk while emitting aggregated progress callbacks.
/// Files already present are skipped, and partial downloads go to `.part` files so an
/// interrupted download never looks "installed".
fn valid_model_file(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

pub async fn download_model_file<F>(
    models_dir: &Path,
    descriptor: &ModelDescriptor,
    cancel: &std::sync::atomic::AtomicBool,
    on_progress: F,
) -> Result<PathBuf>
where
    F: Fn(DownloadProgressEvent) + Send + Sync,
{
    use std::sync::atomic::Ordering;

    let estimated_total = descriptor.disk_size_mb * 1024 * 1024;
    on_progress(DownloadProgressEvent {
        model_id: descriptor.id.clone(),
        downloaded_bytes: 0,
        total_bytes: estimated_total,
        percent: 0.0,
        status: "checking".into(),
    });

    // Ensure root models directory exists and is writable before starting network transfer.
    tokio::fs::create_dir_all(models_dir).await.with_context(|| {
        format!(
            "Could not create speech models folder {}. Check Windows folder permissions.",
            models_dir.display()
        )
    })?;
    check_free_disk_space(models_dir, estimated_total)?;
    cleanup_stale_parts(models_dir);

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .user_agent(concat!("OpenSkydive/", env!("CARGO_PKG_VERSION")))
        .build()?;

    let artifacts = model_artifacts(descriptor);
    let mut downloaded: u64 = 0;
    let mut last_dest = models_dir.join(&descriptor.file_name);

    use tokio::io::AsyncWriteExt;
    for (rel, url) in &artifacts {
        if cancel.load(Ordering::SeqCst) {
            on_progress(DownloadProgressEvent {
                model_id: descriptor.id.clone(),
                downloaded_bytes: downloaded,
                total_bytes: estimated_total.max(1),
                percent: 0.0,
                status: "cancelled".into(),
            });
            anyhow::bail!("Speech model download cancelled.");
        }

        let dest = models_dir.join(rel);
        last_dest = dest.clone();
        if valid_model_file(&dest) {
            if let Ok(meta) = std::fs::metadata(&dest) {
                downloaded += meta.len();
            }
            continue;
        }
        let parent = dest
            .parent()
            .ok_or_else(|| anyhow!("Invalid model destination path for {rel}"))?;
        tokio::fs::create_dir_all(parent).await.with_context(|| {
            format!(
                "Could not create speech model subfolder {}. Check permissions.",
                parent.display()
            )
        })?;
        cleanup_stale_parts(parent);

        on_progress(DownloadProgressEvent {
            model_id: descriptor.id.clone(),
            downloaded_bytes: downloaded,
            total_bytes: estimated_total.max(downloaded).max(1),
            percent: ((downloaded as f64 / estimated_total.max(1) as f64) * 100.0).min(99.0) as f32,
            status: "connecting".into(),
        });

        let response = client
            .get(url)
            .send()
            .await
            .with_context(|| format!("Could not reach download server for {rel}. Check your internet connection."))?
            .error_for_status()
            .map_err(|e| anyhow!("Download server returned an error for {rel}: {e}"))?;

        if !is_trusted_model_host(response.url().as_str()) {
            anyhow::bail!(
                "Download redirected to an unexpected host ({}). Stopped for safety.",
                response.url().host_str().unwrap_or("unknown")
            );
        }
        if let Some(ct) = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
        {
            if ct.to_ascii_lowercase().contains("text/html") {
                anyhow::bail!(
                    "Download server returned an HTML page instead of {rel}. Check network or proxy settings and retry."
                );
            }
        }

        let expected = response.content_length();
        let staged_path = parent.join(format!("speech-{}.part", uuid::Uuid::new_v4()));
        let mut file = tokio::fs::File::create(&staged_path).await.with_context(|| {
            format!(
                "Could not create staging file in {}. Check free disk space and folder permissions.",
                parent.display()
            )
        })?;

        let before = downloaded;
        let mut head_sample: Vec<u8> = Vec::with_capacity(64);
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        let mut stream = response.bytes_stream();

        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::SeqCst) {
                drop(file);
                let _ = tokio::fs::remove_file(&staged_path).await;
                on_progress(DownloadProgressEvent {
                    model_id: descriptor.id.clone(),
                    downloaded_bytes: downloaded,
                    total_bytes: estimated_total.max(1),
                    percent: 0.0,
                    status: "cancelled".into(),
                });
                anyhow::bail!("Speech model download cancelled.");
            }
            let bytes = match chunk {
                Ok(b) => b,
                Err(e) => {
                    drop(file);
                    let _ = tokio::fs::remove_file(&staged_path).await;
                    return Err(anyhow!("Connection interrupted while downloading {rel}: {e}"));
                }
            };
            if head_sample.len() < 64 {
                let take = (64 - head_sample.len()).min(bytes.len());
                head_sample.extend_from_slice(&bytes[..take]);
            }
            hasher.update(&bytes);
            if let Err(e) = file.write_all(&bytes).await {
                drop(file);
                let _ = tokio::fs::remove_file(&staged_path).await;
                return Err(anyhow!(
                    "Failed writing {rel} to disk ({e}). Check available disk space."
                ));
            }
            downloaded += bytes.len() as u64;
            let total = estimated_total.max(downloaded);
            on_progress(DownloadProgressEvent {
                model_id: descriptor.id.clone(),
                downloaded_bytes: downloaded,
                total_bytes: total,
                percent: ((downloaded as f64 / total as f64) * 100.0).min(99.0) as f32,
                status: "downloading".into(),
            });
        }

        file.flush().await?;
        let _ = file.sync_all().await;
        drop(file);

        let received = downloaded - before;
        if received == 0 || expected.is_some_and(|len| len != received) {
            let _ = tokio::fs::remove_file(&staged_path).await;
            return Err(anyhow!(
                "Incomplete download for {rel} ({received} bytes received). Retry the download."
            ));
        }

        on_progress(DownloadProgressEvent {
            model_id: descriptor.id.clone(),
            downloaded_bytes: downloaded,
            total_bytes: estimated_total.max(downloaded).max(1),
            percent: 99.0,
            status: "validating".into(),
        });
        let digest = format!("{:x}", hasher.finalize());
        // The descriptor's hash belongs to its one model file: the only file, or the
        // only .onnx among a voice's model and tokens.
        let onnx_count = artifacts.iter().filter(|(r, _)| r.ends_with(".onnx")).count();
        let expected_hash = if artifacts.len() == 1 || (onnx_count == 1 && rel.ends_with(".onnx")) {
            descriptor.expected_sha256.as_deref()
        } else {
            None
        };
        if let Err(e) = validate_artifact_header(rel, &head_sample, received)
            .and_then(|()| verify_sha256(&digest, expected_hash))
        {
            let _ = tokio::fs::remove_file(&staged_path).await;
            return Err(e);
        }

        activate_staged_file(&staged_path, &dest, rel).await?;
    }

    on_progress(DownloadProgressEvent {
        model_id: descriptor.id.clone(),
        downloaded_bytes: downloaded,
        total_bytes: downloaded.max(1),
        percent: 100.0,
        status: "completed".into(),
    });

    Ok(last_dest)
}

/// Runs a quick local self-test on an installed speech engine using 0.5s of quiet PCM audio
/// to confirm the runtime executable, DLLs, and model files load without OS errors.
pub async fn self_test_engine(engine: &dyn TranscriptionEngine) -> Result<u64> {
    let silence = vec![0.0f32; 8_000];
    let started = std::time::Instant::now();
    let _ = engine.transcribe(&silence, "en").await?;
    Ok(started.elapsed().as_millis() as u64)
}

#[cfg(test)]
mod tests {

    #[test]
    fn runner_errors_keep_only_the_last_line() {
        let dump = b"OfflineRecognizerConfig(feat_config=FeatureExtractorConfig(sampling_rate=16000))\n\n  /csrc/offline-stream.cc:Run:42 Failed to load encoder.int8.onnx  \n";
        assert_eq!(runner_error_tail(dump), "/csrc/offline-stream.cc:Run:42 Failed to load encoder.int8.onnx");
        assert_eq!(runner_error_tail(b""), "no error output");
        assert_eq!(runner_error_tail(&[b'x'; 500]).len(), 200);
    }

    use super::*;

    #[test]
    fn empty_or_partial_speech_files_are_not_installed() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let model = list_model_catalog(dir).into_iter().find(|m| m.id != "parakeet-tdt-v3").unwrap();
        let dest = dir.join(&model.file_name);
        std::fs::write(&dest, b"").unwrap();
        std::fs::write(dest.with_extension("part"), b"unfinished").unwrap();
        assert!(!list_model_catalog(dir).iter().find(|m| m.id == model.id).unwrap().installed);
    }

    #[test]
    fn parakeet_requires_all_transducer_files() {
        let dir = std::env::temp_dir().join(format!("bw-models-{}", uuid::Uuid::new_v4()));
        let catalog = list_model_catalog(&dir);
        let parakeet = catalog.iter().find(|m| m.id == "parakeet-tdt-v3").unwrap();
        let files = model_artifacts(parakeet);
        assert_eq!(files.len(), 4);
        assert!(files.iter().all(|(_, url)| url.contains("parakeet-tdt-0.6b-v3")));

        // Only the encoder present -> not installed
        std::fs::create_dir_all(dir.join("parakeet-tdt-v3")).unwrap();
        std::fs::write(dir.join("parakeet-tdt-v3/encoder.int8.onnx"), b"x").unwrap();
        assert!(!list_model_catalog(&dir).iter().find(|m| m.id == "parakeet-tdt-v3").unwrap().installed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_bundled_runtime_before_models_folder() {
        let root = std::env::temp_dir().join(format!("bw-rt-{}", uuid::Uuid::new_v4()));
        let bundled = root.join("runtimes");
        let models = root.join("models");
        std::fs::create_dir_all(bundled.join("whisper")).unwrap();
        std::fs::create_dir_all(models.join("whisper")).unwrap();
        assert_eq!(find_runtime(RuntimeKind::Whisper, Some(&bundled), &models), None);
        std::fs::write(models.join("whisper/whisper-cli.exe"), b"x").unwrap();
        assert_eq!(
            find_runtime(RuntimeKind::Whisper, Some(&bundled), &models),
            Some(models.join("whisper/whisper-cli.exe"))
        );
        std::fs::write(bundled.join("whisper/whisper-cli.exe"), b"x").unwrap();
        assert_eq!(
            find_runtime(RuntimeKind::Whisper, Some(&bundled), &models),
            Some(bundled.join("whisper/whisper-cli.exe"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_sherpa_json_from_stderr() {
        let stderr = "Started\n/tmp/a.wav\n{\"lang\": \"\", \"text\": \" hello world\", \"tokens\": []}\n----\n";
        assert_eq!(parse_sherpa_output("", stderr).as_deref(), Some("hello world"));
        assert_eq!(parse_sherpa_output("no json", ""), None);
    }

    #[test]
    fn rejects_html_error_pages_and_truncated_models() {
        assert!(validate_artifact_header("whisper-small-en.bin", b"<!DOCTYPE html><html>404</html>", 5_000_000).is_err());
        assert!(validate_artifact_header("whisper-small-en.bin", b"ggml-binary-data", 1024).is_err());
        assert!(validate_artifact_header("whisper-small-en.bin", b"ggml-binary-data", 50_000_000).is_ok());
        assert!(validate_artifact_header("parakeet-tdt-v3/tokens.txt", b"<blk> 0\n", 4096).is_ok());
    }

    #[test]
    fn validates_trusted_model_hosts() {
        assert!(is_trusted_model_host("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en-q5_1.bin"));
        assert!(is_trusted_model_host("https://cdn-lfs.hf.co/repos/foo"));
        assert!(!is_trusted_model_host("http://huggingface.co/foo"));
        assert!(!is_trusted_model_host("https://evil.example.com/model.bin"));
    }

    #[test]
    fn rejects_mismatched_sha256_checksum() {
        assert!(verify_sha256("abcdef1234", Some("ABCDEF1234")).is_ok());
        assert!(verify_sha256("abcdef1234", None).is_ok());
        assert!(verify_sha256("abcdef1234", Some("0000000000")).is_err());
    }
}
