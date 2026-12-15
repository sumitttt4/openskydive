use crate::audio::resample_to_16k;
use crate::storage::MeetingSegment;
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct CapturedMeetingAudio {
    pub mic_16k: Vec<f32>,
    pub loopback_16k: Vec<f32>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingStatusEvent {
    pub recording: bool,
    pub elapsed_ms: u64,
    pub loopback_available: bool,
}

/// Manages dual-stream meeting recording on a dedicated thread:
/// - Stream A ("Me"): Default WASAPI microphone input
/// - Stream B ("Them"): Default WASAPI render output opened as input (`AUDCLNT_STREAMFLAGS_LOOPBACK`)
///   so Zoom, Google Meet, and Microsoft Teams audio is captured with zero virtual cables.
pub struct MeetingCaptureHandle {
    stop_tx: Option<std::sync::mpsc::Sender<()>>,
    result_rx: Option<std::sync::mpsc::Receiver<Result<CapturedMeetingAudio>>>,
    pub loopback_available: bool,
}

impl MeetingCaptureHandle {
    pub fn start<F>(mic_device_name: Option<String>, on_tick: F) -> Result<Self>
    where
        F: Fn(MeetingStatusEvent) + Send + 'static,
    {
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<bool>>();
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let (result_tx, result_rx) = std::sync::mpsc::channel::<Result<CapturedMeetingAudio>>();

        std::thread::Builder::new()
            .name("betterwispr-meeting-capture".to_string())
            .spawn(move || {
                let session = match DualStreamSession::start(mic_device_name.as_deref()) {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(s.loopback_available));
                        s
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };

                loop {
                    match stop_rx.recv_timeout(Duration::from_millis(500)) {
                        Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            on_tick(MeetingStatusEvent {
                                recording: true,
                                elapsed_ms: session.started_at.elapsed().as_millis() as u64,
                                loopback_available: session.loopback_available,
                            });
                        }
                    }
                }

                let captured = session.stop();
                let _ = result_tx.send(captured);
            })
            .map_err(|e| anyhow!("Failed to spawn meeting capture thread: {e}"))?;

        let loopback_available = ready_rx
            .recv()
            .map_err(|e| anyhow!("Meeting capture thread exited prematurely: {e}"))??;

        Ok(Self {
            stop_tx: Some(stop_tx),
            result_rx: Some(result_rx),
            loopback_available,
        })
    }

    pub fn stop(mut self) -> Result<CapturedMeetingAudio> {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(rx) = self.result_rx.take() {
            rx.recv()
                .map_err(|e| anyhow!("Failed to receive meeting audio: {e}"))?
        } else {
            Ok(CapturedMeetingAudio {
                mic_16k: Vec::new(),
                loopback_16k: Vec::new(),
                duration_ms: 0,
            })
        }
    }
}

struct DualStreamSession {
    _mic_stream: Stream,
    _loopback_stream: Option<Stream>,
    mic_buf: Arc<Mutex<Vec<f32>>>,
    loopback_buf: Arc<Mutex<Vec<f32>>>,
    mic_rate: u32,
    loopback_rate: u32,
    is_recording: Arc<AtomicBool>,
    started_at: Instant,
    loopback_available: bool,
}

impl DualStreamSession {
    fn start(mic_device_name: Option<&str>) -> Result<Self> {
        let host = cpal::default_host();

        // 1. Microphone stream ("Me")
        let mic_device = match mic_device_name {
            Some(name) if !name.is_empty() && name != "default" => host
                .input_devices()
                .ok()
                .and_then(|mut iter| iter.find(|d| d.name().ok().as_deref() == Some(name)))
                .or_else(|| host.default_input_device()),
            _ => host.default_input_device(),
        }
        .ok_or_else(|| anyhow!("No default microphone device available for meeting recording"))?;

        let mic_supported = mic_device
            .default_input_config()
            .map_err(|e| anyhow!("Failed to read microphone config: {e}"))?;
        let mic_fmt = mic_supported.sample_format();
        let mic_cfg: StreamConfig = mic_supported.into();
        let mic_rate = mic_cfg.sample_rate.0;

        let is_recording = Arc::new(AtomicBool::new(true));
        let mic_buf = Arc::new(Mutex::new(Vec::with_capacity(mic_rate as usize * 60)));
        let mic_stream = build_capture_stream(
            &mic_device,
            &mic_cfg,
            mic_fmt,
            Arc::clone(&mic_buf),
            Arc::clone(&is_recording),
        )?;
        mic_stream.play()?;

        // 2. Windows WASAPI Loopback stream ("Them") using default render output device
        let loopback_buf = Arc::new(Mutex::new(Vec::new()));
        let mut loopback_rate = 48_000u32;
        let mut loopback_stream = None;

        if let Some(out_dev) = host.default_output_device() {
            if let Ok(out_supported) = out_dev.default_output_config() {
                let lb_fmt = out_supported.sample_format();
                let lb_cfg: StreamConfig = out_supported.into();
                loopback_rate = lb_cfg.sample_rate.0;
                if let Ok(stream) = build_capture_stream(
                    &out_dev,
                    &lb_cfg,
                    lb_fmt,
                    Arc::clone(&loopback_buf),
                    Arc::clone(&is_recording),
                ) {
                    if stream.play().is_ok() {
                        loopback_stream = Some(stream);
                    }
                }
            }
        }

        let loopback_available = loopback_stream.is_some();

        Ok(Self {
            _mic_stream: mic_stream,
            _loopback_stream: loopback_stream,
            mic_buf,
            loopback_buf,
            mic_rate,
            loopback_rate,
            is_recording,
            started_at: Instant::now(),
            loopback_available,
        })
    }

    fn stop(self) -> Result<CapturedMeetingAudio> {
        self.is_recording.store(false, Ordering::SeqCst);
        let duration_ms = self.started_at.elapsed().as_millis() as u64;
        drop(self._mic_stream);
        drop(self._loopback_stream);

        let raw_mic = self.mic_buf.lock().map(|g| g.clone()).unwrap_or_default();
        let raw_lb = self
            .loopback_buf
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();

        let mic_16k = resample_to_16k(&raw_mic, self.mic_rate)?;
        let loopback_16k = if raw_lb.is_empty() {
            Vec::new()
        } else {
            resample_to_16k(&raw_lb, self.loopback_rate)?
        };

        Ok(CapturedMeetingAudio {
            mic_16k,
            loopback_16k,
            duration_ms,
        })
    }
}

fn build_capture_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    fmt: SampleFormat,
    buf: Arc<Mutex<Vec<f32>>>,
    active: Arc<AtomicBool>,
) -> Result<Stream> {
    let channels = config.channels as usize;
    let err_fn = |err| log::error!("Meeting capture stream error: {err}");

    let stream = match fmt {
        SampleFormat::F32 => device.build_input_stream(
            config,
            move |data: &[f32], _| {
                if !active.load(Ordering::Relaxed) {
                    return;
                }
                if let Ok(mut guard) = buf.lock() {
                    if channels <= 1 {
                        guard.extend_from_slice(data);
                    } else {
                        for frame in data.chunks(channels) {
                            let avg = frame.iter().copied().sum::<f32>() / frame.len() as f32;
                            guard.push(avg);
                        }
                    }
                }
            },
            err_fn,
            None,
        )?,
        SampleFormat::I16 => device.build_input_stream(
            config,
            move |data: &[i16], _| {
                if !active.load(Ordering::Relaxed) {
                    return;
                }
                let scale = 1.0 / i16::MAX as f32;
                if let Ok(mut guard) = buf.lock() {
                    for frame in data.chunks(channels.max(1)) {
                        let avg: f32 =
                            frame.iter().map(|&s| s as f32 * scale).sum::<f32>() / frame.len() as f32;
                        guard.push(avg);
                    }
                }
            },
            err_fn,
            None,
        )?,
        other => return Err(anyhow!("Unsupported meeting capture format: {other:?}")),
    };

    Ok(stream)
}

/// Summarizes dual-stream meeting segments locally via Ollama (`http://localhost:11434`).
/// Falls back to a concise local extractive summary if Ollama is offline.
pub async fn summarize_meeting_local(
    title: &str,
    segments: &[MeetingSegment],
    ollama_url: &str,
    ollama_model: &str,
) -> String {
    if segments.is_empty() {
        return "No speech detected in this meeting recording.".to_string();
    }

    let transcript = segments
        .iter()
        .map(|s| format!("[{}] {}: {}", s.timestamp, s.speaker, s.text))
        .collect::<Vec<_>>()
        .join("\n");

    let prompt = format!(
        "Summarize the following meeting transcript ('{title}') into 2-4 crisp bullet points covering key decisions and action items. Return plain text only.\n\n{transcript}"
    );

    let endpoint = format!("{}/api/generate", ollama_url.trim_end_matches('/'));
    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
    {
        #[derive(Serialize)]
        struct Req<'a> {
            model: &'a str,
            prompt: &'a str,
            stream: bool,
        }
        #[derive(Deserialize)]
        struct Resp {
            response: String,
        }

        if let Ok(resp) = client
            .post(&endpoint)
            .json(&Req {
                model: ollama_model,
                prompt: &prompt,
                stream: false,
            })
            .send()
            .await
        {
            if let Ok(parsed) = resp.json::<Resp>().await {
                if !parsed.response.trim().is_empty() {
                    return parsed.response.trim().to_string();
                }
            }
        }
    }

    // Deterministic offline fallback when Ollama is not running
    let highlights: Vec<String> = segments
        .iter()
        .take(3)
        .map(|s| format!("{}: {}", s.speaker, s.text))
        .collect();
    format!(
        "Local transcript captured ({} segments). {}",
        segments.len(),
        highlights.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn offline_meeting_summary_fallback_works() {
        let segs = vec![
            MeetingSegment {
                speaker: "Me".into(),
                timestamp: "00:05".into(),
                text: "Let us cut the v0.1 Windows release tomorrow.".into(),
            },
            MeetingSegment {
                speaker: "Them".into(),
                timestamp: "00:18".into(),
                text: "Sounds good, I will verify the MSI bundle.".into(),
            },
        ];
        // Unreachable port triggers deterministic offline fallback immediately
        let summary = summarize_meeting_local(
            "Release Sync",
            &segs,
            "http://127.0.0.1:1",
            "llama3.2:3b",
        )
        .await;
        assert!(summary.contains("Local transcript captured (2 segments)"));
    }
}
