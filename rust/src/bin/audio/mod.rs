//! Continuous 44.1 kHz source, sampled at the output device's native rate.
use desk_core::ambient::wav::StereoFrame;
use std::process::ExitCode;

#[cfg(target_os = "macos")]
pub(super) fn play(mut next: impl FnMut() -> StereoFrame + Send + 'static) -> ExitCode {
    use cpal::Sample;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let Some(device) = cpal::default_host().default_output_device() else {
        eprintln!("No audio output device");
        return ExitCode::FAILURE;
    };
    let Ok(output) = device.default_output_config() else {
        eprintln!("Cannot read audio output configuration");
        return ExitCode::FAILURE;
    };
    let channels = usize::from(output.channels());
    let step = f64::from(super::SAMPLE_RATE) / f64::from(output.sample_rate().0);
    let mut phase = 0.0;
    let mut a = next();
    let mut b = next();
    let (failed, errors) = std::sync::mpsc::sync_channel(1);
    let stream = device.build_output_stream(
        &output.config(),
        move |data: &mut [f32], _| {
            for frame in data.chunks_exact_mut(channels) {
                let left = a.left + phase * (b.left - a.left);
                let right = a.right + phase * (b.right - a.right);
                for (channel, sample) in frame.iter_mut().enumerate() {
                    let value = match channel {
                        0 if channels == 1 => f64::midpoint(left, right),
                        0 => left,
                        1 => right,
                        _ => 0.0,
                    };
                    *sample = f32::from_sample(value.clamp(-1.0, 1.0));
                }
                phase += step;
                while phase >= 1.0 {
                    a = b;
                    b = next();
                    phase -= 1.0;
                }
            }
        },
        move |error| {
            let _ = failed.try_send(error);
        },
        None,
    );
    match stream {
        Ok(stream) => match stream.play() {
            Ok(()) => {
                if let Ok(error) = errors.recv() {
                    eprintln!("Audio stream stopped: {error}");
                }
            }
            Err(error) => eprintln!("Cannot start audio: {error}"),
        },
        Err(error) => eprintln!("Cannot open audio: {error}"),
    }
    ExitCode::FAILURE
}

#[cfg(not(target_os = "macos"))]
pub(super) fn play(_: impl FnMut() -> StereoFrame + Send + 'static) -> ExitCode {
    eprintln!("Live audio requires macOS");
    ExitCode::FAILURE
}
