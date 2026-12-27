use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use rubato::{FftFixedInOut, Resampler};
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Instant;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
const WAVEFORM_BARS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RmsPayload {
    pub rms: f32,
    pub peak: f32,
    pub bars: Vec<f32>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone)]
pub struct CapturedAudio {
    pub samples_16k: Vec<f32>,
    pub duration_ms: u64,
}

/// Lists available WASAPI / OS audio input devices.
pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();

    let mut devices = Vec::new();
    if let Ok(iter) = host.input_devices() {
        for dev in iter {
            if let Ok(name) = dev.name() {
                devices.push(AudioDeviceInfo {
                    is_default: !default_name.is_empty() && name == default_name,
                    name,
                });
            }
        }
    }
    devices
}

/// Active microphone capture session using cpal (WASAPI on Windows).
pub struct AudioRecorder {
    _stream: Stream,
    buffer: Arc<Mutex<Vec<f32>>>,
    is_recording: Arc<AtomicBool>,
    source_sample_rate: u32,
    started_at: Instant,
}

/// Reads a recording while it is still running.
#[derive(Clone)]
pub struct AudioTap {
    pub rate: u32,
    pub buffer: Arc<Mutex<Vec<f32>>>,
}

impl AudioTap {
    /// Samples recorded from position `from` until now.
    pub fn since(&self, from: usize) -> Vec<f32> {
        self.buffer.lock().map(|b| b.get(from..).unwrap_or_default().to_vec()).unwrap_or_default()
    }
}

// Stream is created and dropped on a dedicated worker or under Mutex guard;
// wrap usage safely behind Send wrapper via dedicated capture thread when needed.
// Here we manage AudioCaptureHandle on a dedicated audio thread so AppState stays Send + Sync.
pub struct AudioCaptureHandle {
    stop_tx: Option<std::sync::mpsc::Sender<()>>,
    result_rx: Option<std::sync::mpsc::Receiver<Result<CapturedAudio>>>,
    tap: AudioTap,
}

impl AudioCaptureHandle {
    pub fn start<F>(device_name: Option<String>, on_rms: F) -> Result<Self>
    where
        F: Fn(RmsPayload) + Send + 'static,
    {
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<AudioTap>>();
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let (result_tx, result_rx) = std::sync::mpsc::channel::<Result<CapturedAudio>>();

        std::thread::Builder::new()
            .name("openskydive-audio-capture".to_string())
            .spawn(move || {
                let recorder = match AudioRecorder::start(device_name.as_deref(), on_rms) {
                    Ok(rec) => {
                        let _ = ready_tx.send(Ok(AudioTap { rate: rec.source_sample_rate, buffer: rec.buffer.clone() }));
                        rec
                    }
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };

                // Block until caller requests stop.
                let _ = stop_rx.recv();
                let captured = recorder.stop();
                let _ = result_tx.send(captured);
            })
            .map_err(|e| anyhow!("Failed to spawn audio thread: {e}"))?;

        let tap = ready_rx
            .recv_timeout(std::time::Duration::from_secs(8))
            .map_err(|e| anyhow!("Microphone did not start ({e}). Check the device in Voice & Hotkey."))??;

        Ok(Self {
            stop_tx: Some(stop_tx),
            result_rx: Some(result_rx),
            tap,
        })
    }

    pub fn tap(&self) -> AudioTap {
        self.tap.clone()
    }

    pub fn stop(mut self) -> Result<CapturedAudio> {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(rx) = self.result_rx.take() {
            rx.recv()
                .map_err(|e| anyhow!("Failed to receive captured audio: {e}"))?
        } else {
            Ok(CapturedAudio {
                samples_16k: Vec::new(),
                duration_ms: 0,
            })
        }
    }
}

impl AudioRecorder {
    fn select_device(device_name: Option<&str>) -> Result<Device> {
        let host = cpal::default_host();
        if let Some(target) = device_name {
            if !target.is_empty() && target != "default" {
                // Respect the selected input just as standby does. A disconnected
                // headset must not silently start recording the built-in mic.
                let mut matches = host.input_devices()?.filter(|dev| dev.name().ok().as_deref() == Some(target));
                if let (Some(device), None) = (matches.next(), matches.next()) {
                    return Ok(device);
                }
                return Err(anyhow!("Selected microphone missing or ambiguous. Choose a device in Voice & Hotkey."));
            }
        }
        host.default_input_device().ok_or_else(|| {
            anyhow!(
                "No microphone input device detected. Connect a microphone or allow microphone access in Windows Settings -> Privacy & security -> Microphone."
            )
        })
    }

    pub fn start<F>(device_name: Option<&str>, on_rms: F) -> Result<Self>
    where
        F: Fn(RmsPayload) + Send + 'static,
    {
        let device = Self::select_device(device_name)?;
        let supported = device
            .default_input_config()
            .map_err(|e| anyhow!("Failed to read default input config: {e}"))?;

        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let channels = config.channels as usize;
        let source_sample_rate = config.sample_rate.0;

        let buffer: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::with_capacity(
            source_sample_rate as usize * 30,
        )));
        let is_recording = Arc::new(AtomicBool::new(true));
        let started_at = Instant::now();

        let buf_clone = Arc::clone(&buffer);
        let rec_clone = Arc::clone(&is_recording);
        let callback = Arc::new(Mutex::new(on_rms));
        let mut last_emit = Instant::now();
        let mut metered = 0;

        let err_fn = |err| {
            log::error!("Audio input stream error: {err}");
        };

        let process_mono = move |mono: &[f32]| {
            if !rec_clone.load(Ordering::Relaxed) || mono.is_empty() {
                return;
            }
            // WASAPI can deliver several buffers per UI tick. Measure all
            // of them so short syllables between two ticks are not skipped.
            let Ok(mut guard) = buf_clone.lock() else { return };
            guard.extend_from_slice(mono);
            if last_emit.elapsed().as_millis() >= 33 {
                let payload = compute_rms_payload(&guard[metered..], started_at.elapsed().as_millis() as u64);
                metered = guard.len();
                last_emit = Instant::now();
                drop(guard);
                if let Ok(cb) = callback.lock() {
                    cb(payload);
                }
            }
        };

        let stream = match sample_format {
            SampleFormat::F32 => {
                let mut handler = process_mono;
                device.build_input_stream(
                    &config,
                    move |data: &[f32], _| {
                        let mono = downmix_to_mono_f32(data, channels);
                        handler(&mono);
                    },
                    err_fn,
                    None,
                )?
            }
            SampleFormat::I16 => {
                let mut handler = process_mono;
                device.build_input_stream(
                    &config,
                    move |data: &[i16], _| {
                        let mono = downmix_to_mono_i16(data, channels);
                        handler(&mono);
                    },
                    err_fn,
                    None,
                )?
            }
            SampleFormat::U16 => {
                let mut handler = process_mono;
                device.build_input_stream(
                    &config,
                    move |data: &[u16], _| {
                        let mono = downmix_to_mono_u16(data, channels);
                        handler(&mono);
                    },
                    err_fn,
                    None,
                )?
            }
            other => return Err(anyhow!("Unsupported audio sample format: {other:?}")),
        };

        stream.play()?;

        Ok(Self {
            _stream: stream,
            buffer,
            is_recording,
            source_sample_rate,
            started_at,
        })
    }

    pub fn stop(self) -> Result<CapturedAudio> {
        self.is_recording.store(false, Ordering::SeqCst);
        let duration_ms = self.started_at.elapsed().as_millis() as u64;
        drop(self._stream);

        let raw_samples = self
            .buffer
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default();

        let samples_16k = resample_to_16k(&raw_samples, self.source_sample_rate)?;
        Ok(CapturedAudio {
            samples_16k,
            duration_ms,
        })
    }
}

fn downmix_to_mono_f32(samples: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }
    samples
        .chunks(channels)
        .map(|frame| frame.iter().copied().sum::<f32>() / frame.len() as f32)
        .collect()
}

fn downmix_to_mono_i16(samples: &[i16], channels: usize) -> Vec<f32> {
    let scale = 1.0 / i16::MAX as f32;
    if channels <= 1 {
        return samples.iter().map(|&s| s as f32 * scale).collect();
    }
    samples
        .chunks(channels)
        .map(|frame| {
            let sum: f32 = frame.iter().map(|&s| s as f32 * scale).sum();
            sum / frame.len() as f32
        })
        .collect()
}

fn downmix_to_mono_u16(samples: &[u16], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return samples
            .iter()
            .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
            .collect();
    }
    samples
        .chunks(channels)
        .map(|frame| {
            let sum: f32 = frame
                .iter()
                .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                .sum();
            sum / frame.len() as f32
        })
        .collect()
}

/// Computes overall RMS, peak, and 12 normalized bar heights for the floating capsule UI.
pub fn compute_rms_payload(samples: &[f32], elapsed_ms: u64) -> RmsPayload {
    if samples.is_empty() {
        return RmsPayload {
            rms: 0.0,
            peak: 0.0,
            bars: vec![0.08; WAVEFORM_BARS],
            elapsed_ms,
        };
    }

    let mut sum_sq = 0.0f32;
    let mut peak = 0.0f32;
    for &s in samples {
        let a = s.abs();
        sum_sq += s * s;
        if a > peak {
            peak = a;
        }
    }
    let rms = (sum_sq / samples.len() as f32).sqrt();

    let chunk_size = (samples.len() / WAVEFORM_BARS).max(1);
    let mut bars = Vec::with_capacity(WAVEFORM_BARS);
    for idx in 0..WAVEFORM_BARS {
        let start = (idx * chunk_size).min(samples.len().saturating_sub(1));
        let end = ((idx + 1) * chunk_size).min(samples.len()).max(start + 1);
        let slice = &samples[start..end];
        let local_rms = (slice.iter().map(|&s| s * s).sum::<f32>() / slice.len() as f32).sqrt();
        // Shape curve symmetrically toward center for natural voice meter motion
        let center_bias = 1.0 - ((idx as f32 - 5.5).abs() / 7.5) * 0.25;
        let normalized = (local_rms * 7.5 * center_bias).clamp(0.08, 1.0);
        bars.push(normalized);
    }

    RmsPayload {
        rms: (rms * 5.0).clamp(0.0, 1.0),
        peak: peak.clamp(0.0, 1.0),
        bars,
        elapsed_ms,
    }
}

/// Resamples mono f32 audio from `source_rate` to 16kHz using Rubato FFT resampling.
pub fn resample_to_16k(samples: &[f32], source_rate: u32) -> Result<Vec<f32>> {
    if samples.is_empty() || source_rate == TARGET_SAMPLE_RATE {
        return Ok(samples.to_vec());
    }

    let chunk_size = 1024usize;
    let mut resampler = FftFixedInOut::<f32>::new(
        source_rate as usize,
        TARGET_SAMPLE_RATE as usize,
        chunk_size,
        1,
    )
    .map_err(|e| anyhow!("Failed to initialize rubato resampler: {e}"))?;

    let expected_len =
        (samples.len() as f64 * TARGET_SAMPLE_RATE as f64 / source_rate as f64).ceil() as usize;
    let mut output = Vec::with_capacity(expected_len + chunk_size);

    let mut pos = 0usize;
    while pos < samples.len() {
        let frames_needed = resampler.input_frames_next();
        let end = (pos + frames_needed).min(samples.len());
        let mut block = Vec::with_capacity(frames_needed);
        block.extend_from_slice(&samples[pos..end]);
        if block.len() < frames_needed {
            block.resize(frames_needed, 0.0);
        }

        let resampled = resampler
            .process(&[block], None)
            .map_err(|e| anyhow!("Audio resampling failed: {e}"))?;
        if let Some(ch0) = resampled.first() {
            output.extend_from_slice(ch0);
        }
        pos += frames_needed;
    }

    output.truncate(expected_len);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_48k_sine_to_16k_length() {
        let samples = vec![0.1f32; 48_000];
        let out = resample_to_16k(&samples, 48_000).expect("resample should succeed");
        assert!((out.len() as isize - 16_000).abs() <= 32);
    }

    #[test]
    fn resamples_44100_to_16k_length() {
        let samples = vec![0.1f32; 44_100];
        let out = resample_to_16k(&samples, 44_100).expect("44.1k resample should succeed");
        assert!((out.len() as isize - 16_000).abs() <= 48);
    }

    #[test]
    fn computes_12_bars_in_bounds() {
        let samples: Vec<f32> = (0..1200).map(|i| ((i as f32) * 0.1).sin() * 0.2).collect();
        let payload = compute_rms_payload(&samples, 500);
        assert_eq!(payload.bars.len(), 12);
        assert!(payload.bars.iter().all(|&b| (0.08..=1.0).contains(&b)));
    }
}
