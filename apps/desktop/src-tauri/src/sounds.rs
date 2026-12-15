//! Tiny synthesized chimes for start / stop / cancel, played on the default output device.
//! Generated on the fly (no audio files to ship) and played on a background thread so they
//! never delay recording or pasting. Any audio error is ignored: chimes are a nicety.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    Start,
    Stop,
    Cancel,
}

/// (frequency Hz, duration seconds) notes for each cue.
fn notes(cue: Cue) -> &'static [(f32, f32)] {
    match cue {
        Cue::Start => &[(660.0, 0.06), (990.0, 0.09)],
        Cue::Stop => &[(880.0, 0.06), (660.0, 0.09)],
        Cue::Cancel => &[(440.0, 0.07), (330.0, 0.12)],
    }
}

/// Renders a cue to mono samples at `sample_rate`, with short fades so there are no clicks.
pub fn render(cue: Cue, sample_rate: f32, volume: f32) -> Vec<f32> {
    let gain = volume.clamp(0.0, 1.0) * 0.22;
    let mut out = Vec::new();
    for &(freq, secs) in notes(cue) {
        let n = (secs * sample_rate) as usize;
        let fade = (0.008 * sample_rate).max(1.0);
        for i in 0..n {
            let t = i as f32 / sample_rate;
            let env = (i as f32 / fade).min(1.0) * ((n - i) as f32 / fade).min(1.0);
            // A touch of the octave makes it sound like a soft bell instead of a beep.
            let tone = (std::f32::consts::TAU * freq * t).sin() * 0.8
                + (std::f32::consts::TAU * freq * 2.0 * t).sin() * 0.2;
            out.push(tone * env * gain);
        }
    }
    out
}

/// Plays a cue without blocking. `volume` is 0-100.
pub fn play(cue: Cue, volume: u8) {
    if volume == 0 {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("bw-chime".into())
        .spawn(move || {
            if let Err(err) = play_blocking(cue, volume as f32 / 100.0) {
                log::debug!("chime skipped: {err}");
            }
        });
}

fn play_blocking(cue: Cue, volume: f32) -> Result<()> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| anyhow!("no output device"))?;
    let config = device.default_output_config()?;
    let sample_rate = config.sample_rate().0 as f32;
    let samples = Arc::new(render(cue, sample_rate, volume));
    let duration = std::time::Duration::from_secs_f32(samples.len() as f32 / sample_rate + 0.08);

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config.into(), samples)?,
        cpal::SampleFormat::I16 => build::<i16>(&device, &config.into(), samples)?,
        cpal::SampleFormat::U16 => build::<u16>(&device, &config.into(), samples)?,
        other => return Err(anyhow!("unsupported output format {other:?}")),
    };
    stream.play()?;
    std::thread::sleep(duration);
    Ok(())
}

fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, samples: Arc<Vec<f32>>) -> Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let pos = Arc::new(AtomicUsize::new(0));
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            for frame in data.chunks_mut(channels) {
                let i = pos.fetch_add(1, Ordering::Relaxed);
                let v = samples.get(i).copied().unwrap_or(0.0);
                for s in frame.iter_mut() {
                    *s = T::from_sample(v);
                }
            }
        },
        |err| log::debug!("chime stream error: {err}"),
        None,
    )?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_quiet_click_free_cues() {
        let s = render(Cue::Start, 48_000.0, 1.0);
        assert_eq!(s.len(), ((0.06 * 48_000.0) as usize) + ((0.09 * 48_000.0) as usize));
        assert!(s.iter().all(|v| v.abs() <= 0.23));
        // Starts and ends at (near) silence thanks to the fades.
        assert!(s[0].abs() < 1e-3 && s.last().unwrap().abs() < 0.01);
        assert!(render(Cue::Cancel, 48_000.0, 0.0).iter().all(|v| *v == 0.0));
    }
}
