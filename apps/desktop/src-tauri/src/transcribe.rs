use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::path::{Path, PathBuf};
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
                    "Parakeet TDT v3 weights are not downloaded yet. Open Dashboard -> Models to download them locally."
                ));
            }

            // Native sherpa-onnx feature gate hook.
            // When compiled with `--features sherpa-native` and ONNX Runtime libs, invoke
            // sherpa_rs::transducer::TransducerRecognizer directly on `pcm_16k_mono`.
            // Otherwise, check for a local sherpa-onnx-offline sidecar binary in the model dir.
            let wav_bytes = encode_wav_pcm16(pcm_16k_mono, 16_000);
            let tmp_wav = std::env::temp_dir().join(format!(
                "betterwispr-parakeet-{}.wav",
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
                    .await?;
                let _ = tokio::fs::remove_file(&tmp_wav).await;
                if !output.status.success() {
                    return Err(anyhow!(
                        "Parakeet local runner failed: {}",
                        String::from_utf8_lossy(&output.stderr)
                    ));
                }
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                parse_sherpa_output(&stdout, &stderr)
                    .ok_or_else(|| anyhow!("Parakeet runner returned no transcript"))?
            } else {
                let _ = tokio::fs::remove_file(&tmp_wav).await;
                return Err(anyhow!(
                    "Speech runtime (sherpa-onnx) is missing. Reinstall BetterWispr, or place sherpa-onnx-offline.exe and its DLLs in {}.",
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

impl TranscriptionEngine for WhisperEngine {
    fn id(&self) -> &str {
        &self.id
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
                    "Whisper weights are not downloaded yet. Open Dashboard -> Models to download them locally."
                ));
            }

            let wav_bytes = encode_wav_pcm16(pcm_16k_mono, 16_000);
            let tmp_wav = std::env::temp_dir().join(format!(
                "betterwispr-whisper-{}.wav",
                uuid::Uuid::new_v4()
            ));
            tokio::fs::write(&tmp_wav, &wav_bytes).await?;

            let text = if let Some(sidecar) = self.runner.as_ref() {
                let mut cmd = runner_command(sidecar);
                cmd.args(["-m", &self.model_path.to_string_lossy(), "-l", language, "-nt", "-np"]);
                if self.translate {
                    cmd.arg("-tr");
                }
                let output = cmd
                    .arg("-f")
                    .arg(&tmp_wav)
                    .output()
                    .await?;
                let _ = tokio::fs::remove_file(&tmp_wav).await;
                if !output.status.success() {
                    return Err(anyhow!(
                        "Whisper local runner failed: {}",
                        String::from_utf8_lossy(&output.stderr)
                    ));
                }
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            } else {
                let _ = tokio::fs::remove_file(&tmp_wav).await;
                return Err(anyhow!(
                    "Speech runtime (whisper.cpp) is missing. Reinstall BetterWispr, or place whisper-cli.exe and its DLLs in {}.",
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
        },
        ModelDescriptor {
            id: "whisper-large-v3-turbo".into(),
            name: "Whisper Large v3 Turbo (Q5_0)".into(),
            engine: "whisper-rs".into(),
            description: "High-accuracy multilingual dictation with CUDA, Vulkan, and DirectML GPU acceleration.".into(),
            disk_size_mb: 574,
            ram_usage_mb: 1100,
            languages: "99 languages".into(),
            streaming_partials: false,
            recommended: false,
            download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin".into(),
            file_name: "whisper-large-v3-turbo.bin".into(),
            installed: false,
            runtime_ready: false,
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
    if model_id == "parakeet-tdt-v3" {
        RuntimeKind::Sherpa
    } else {
        RuntimeKind::Whisper
    }
}

const PARAKEET_V3_BASE: &str =
    "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/main";

/// Every file a model needs on disk, as `(path relative to models dir, download URL)`.
/// Parakeet is a 4-file transducer (encoder/decoder/joiner/tokens); previously only the encoder
/// was downloaded (and from the v2 repo), so the model could never actually load.
pub fn model_artifacts(descriptor: &ModelDescriptor) -> Vec<(String, String)> {
    if descriptor.id == "parakeet-tdt-v3" {
        ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"]
            .iter()
            .map(|f| (format!("parakeet-tdt-v3/{f}"), format!("{PARAKEET_V3_BASE}/{f}")))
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

/// Streams every artifact of a model to disk while emitting aggregated progress callbacks.
/// Files already present are skipped, and partial downloads go to `.part` files so an
/// interrupted download never looks "installed".
fn valid_model_file(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
}

pub async fn download_model_file<F>(
    models_dir: &Path,
    descriptor: &ModelDescriptor,
    on_progress: F,
) -> Result<PathBuf>
where
    F: Fn(DownloadProgressEvent) + Send + Sync,
{
    let estimated_total = descriptor.disk_size_mb * 1024 * 1024;
    on_progress(DownloadProgressEvent {
        model_id: descriptor.id.clone(),
        downloaded_bytes: 0,
        total_bytes: estimated_total,
        percent: 0.0,
        status: "connecting".into(),
    });

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()?;

    let artifacts = model_artifacts(descriptor);
    let mut downloaded: u64 = 0;
    let mut last_dest = models_dir.join(&descriptor.file_name);

    use tokio::io::AsyncWriteExt;
    for (rel, url) in &artifacts {
        let dest = models_dir.join(rel);
        last_dest = dest.clone();
        if valid_model_file(&dest) {
            continue;
        }
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let response = client
            .get(url)
            .send()
            .await?
            .error_for_status()
            .map_err(|e| anyhow!("Download failed for {rel}: {e}"))?;

        let expected = response.content_length();
        let parent = dest.parent().context("Missing model directory")?;
        let (handle, staged) = tempfile::Builder::new()
            .prefix("speech-").suffix(".part").tempfile_in(parent)
            .context("Could not create a temporary speech file")?.into_parts();
        let mut file = tokio::fs::File::from_std(handle);
        let before = downloaded;
        let mut stream = response.bytes_stream();

        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            file.write_all(&bytes).await?;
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
        drop(file);
        let received = downloaded - before;
        if received == 0 || expected.is_some_and(|len| len != received) {
            return Err(anyhow!("Incomplete speech file. Retry the download."));
        }
        staged.persist(&dest).map_err(|e| e.error)
            .with_context(|| format!("Could not save {rel}. Retry the download."))?;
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

#[cfg(test)]
mod tests {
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
}
