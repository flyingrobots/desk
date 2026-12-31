//! This module owns bounded microphone capture and conversion to 16 kHz mono.
use cpal::{
    SampleFormat,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use serde_json::json;
use std::sync::{
    Arc, Mutex,
    mpsc::{Receiver, RecvTimeoutError},
};
use std::time::{Duration, Instant};

const RATE: u32 = 16_000;
const LIMIT: usize = 30 * 16_000;

struct Capture {
    samples: Vec<f32>,
    sum: f32,
    weight: u32,
    peak: f32,
    failed: bool,
}

impl Capture {
    fn new() -> Self {
        Self {
            samples: Vec::with_capacity(LIMIT),
            sum: 0.0,
            weight: 0,
            peak: 0.0,
            failed: false,
        }
    }
    // Integrate each input frame over its fractional share of the output sample.
    fn append(&mut self, input: &[f32], channels: usize, rate: u32) {
        for frame in input.chunks_exact(channels) {
            let sample = frame.iter().sum::<f32>() / channels as f32;
            let mut remaining = RATE;
            while remaining > 0 {
                if self.samples.len() >= LIMIT {
                    return;
                }
                let part = remaining.min(rate - self.weight);
                self.sum += sample * part as f32;
                remaining -= part;
                self.weight += part;
                if self.weight == rate {
                    let value = (self.sum / rate as f32).clamp(-1.0, 1.0);
                    self.peak = self.peak.max(value.abs());
                    self.samples.push(value);
                    self.sum = 0.0;
                    self.weight = 0;
                }
            }
        }
    }
}

fn start(buffer: &Arc<Mutex<Capture>>) -> Result<cpal::Stream, &'static str> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No microphone found.")?;
    let config = device
        .default_input_config()
        .map_err(|_| "Cannot read microphone settings.")?;
    let channels = usize::from(config.channels());
    let rate = config.sample_rate().0;
    if config.sample_format() != SampleFormat::F32
        || channels == 0
        || !(8000..=384000).contains(&rate)
    {
        return Err("Unsupported microphone format. Choose a different input.");
    }
    let data = Arc::clone(buffer);
    let errors = Arc::clone(buffer);
    let stream = device
        .build_input_stream(
            &config.config(),
            move |input: &[f32], _| {
                if let Ok(mut capture) = data.try_lock() {
                    capture.append(input, channels, rate);
                }
            },
            move |_| {
                if let Ok(mut capture) = errors.lock() {
                    capture.failed = true;
                }
            },
            None,
        )
        .map_err(|_| "Check microphone permission for your terminal.")?;
    stream.play().map_err(|_| "Could not start microphone.")?;
    Ok(stream)
}

pub(super) fn record(
    commands: &Receiver<u8>,
    seconds: u64,
    mut endpoint: Option<crate::endpoint::Endpoint>,
) -> Result<(Vec<f32>, bool), &'static str> {
    let buffer = Arc::new(Mutex::new(Capture::new()));
    let stream = start(&buffer)?;
    let started = Instant::now();
    let mut peak = 0.0_f32;
    let mut paused = false;
    while started.elapsed() < Duration::from_secs(seconds) {
        let level = {
            let mut data = buffer.lock().map_err(|_| "Microphone unavailable.")?;
            if data.failed {
                return Err("Microphone disconnected.");
            }
            if endpoint
                .as_mut()
                .is_some_and(|detector| detector.paused(&data.samples))
            {
                paused = true;
                break;
            }
            std::mem::take(&mut data.peak)
        };
        peak = peak.max(level);
        println!("{}", json!({"phase":"listening","level":level}));
        match commands.recv_timeout(Duration::from_millis(if endpoint.is_some() {
            20
        } else {
            80
        })) {
            Ok(b's') => break,
            Err(RecvTimeoutError::Timeout) => (),
            _ => return Err("Recording cancelled."),
        }
    }
    drop(stream);
    let samples = std::mem::take(
        &mut buffer
            .lock()
            .map_err(|_| "Microphone unavailable.")?
            .samples,
    );
    if samples.len() < 3200 || (peak < 0.005 && samples.iter().all(|s| s.abs() < 0.005)) {
        return Err("No clear input. Check microphone permission and input level.");
    }
    Ok((samples, paused))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_capture_preserves_time_across_callbacks() {
        for rate in [8000, 16000, 44100, 48000, 96000] {
            let mut capture = Capture::new();
            let stereo = [0.25, 0.75].repeat(rate as usize);
            for chunk in stereo.chunks(514) {
                capture.append(chunk, 2, rate);
            }
            assert_eq!(capture.samples, vec![0.5; 16000], "rate {rate}");
        }
    }

    #[test]
    fn recording_is_capped_at_thirty_seconds() {
        let mut capture = Capture::new();
        capture.append(&vec![0.25; LIMIT + 100], 1, RATE);
        assert_eq!(capture.samples.len(), 480000);
    }
}
