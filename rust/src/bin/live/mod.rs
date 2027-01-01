//! This module owns live typing voices and their bounded stereo mix.
use super::{SAMPLE_RATE, StereoFrame, audio};
use std::f64::consts::TAU;
use std::io::{self, Read};
use std::process::ExitCode;
use std::sync::mpsc;

const QUIET: StereoFrame = StereoFrame {
    left: 0.0,
    right: 0.0,
};

pub(super) fn play() -> ExitCode {
    let (send, receive) = mpsc::sync_channel(16);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        let mut packet = [0; 5];
        while input.read_exact(&mut packet).is_ok() {
            let _ = send.try_send(Voice::new(packet));
        }
        // The parent owns this dedicated process. EOF covers terminal crashes.
        std::process::exit(0);
    });
    let mut mix = Mix::new();
    let mut countdown = 0_u8;
    audio::play(move || {
        if countdown == 0 {
            for voice in receive.try_iter().take(16) {
                mix.strike(voice);
            }
            countdown = 63;
        } else {
            countdown -= 1;
        }
        mix.next()
    })
}

struct Voice {
    age: f64,
    duration: f64,
    frequency: f64,
    patch: u8,
    level: StereoFrame,
}

impl Voice {
    // Fixed-size stdin packet from node-typing.ts. Only musical parameters cross the pipe.
    fn new([midi, patch, pan, gain, millis]: [u8; 5]) -> Self {
        let hz = 440.0 * ((f64::from(midi.min(108)) - 69.0) / 12.0).exp2();
        let volume = f64::from(gain.min(100)) * 0.0036;
        let right = f64::from(pan.min(200)) / 200.0;
        Self {
            age: 0.0,
            duration: f64::from(millis.max(25)) / 1000.0,
            frequency: hz,
            patch,
            level: StereoFrame {
                left: volume * (1.0 - right).sqrt(),
                right: volume * right.sqrt(),
            },
        }
    }

    fn next(&mut self) -> StereoFrame {
        let t = self.age;
        let phase = TAU * self.frequency * t;
        let u = t / self.duration;
        self.age += 1.0 / f64::from(SAMPLE_RATE);
        let attack = (t * 600.0).min(1.0);
        let decay = (1.0 - u).powi(3);
        let wave = match self.patch {
            1 => phase.sin() + 0.36 * (2.71 * phase).sin(),
            2 => (phase.sin() + 0.45 * (3.0 * phase).sin()) * decay,
            3 => (phase + 1.4 * (2.0 * phase).sin() * decay).sin(),
            4 => 1.3 * (phase * (1.0 - u * 0.4)).sin() * decay.powi(2),
            5 => phase.sin() * u.powi(3),
            _ => phase.sin() + 0.28 * (2.01 * phase).sin() * decay,
        };
        let envelope = if self.patch == 5 {
            ((1.0 - u) * 14.0).min(1.0)
        } else {
            decay
        };
        let value = attack * wave * envelope;
        StereoFrame {
            left: self.level.left * value,
            right: self.level.right * value,
        }
    }
}

struct Mix {
    voices: Vec<Voice>,
    reflections: [std::collections::VecDeque<StereoFrame>; 3],
}

impl Mix {
    fn new() -> Self {
        Self {
            voices: Vec::with_capacity(12),
            reflections: [1103, 1789, 2683].map(|length| vec![QUIET; length].into()),
        }
    }

    fn strike(&mut self, voice: Voice) {
        if self.voices.len() == 12 {
            self.voices.remove(0);
        }
        self.voices.push(voice);
    }

    fn next(&mut self) -> StereoFrame {
        let mut frame = QUIET;
        self.voices.retain_mut(|voice| {
            let sample = voice.next();
            frame.left += sample.left;
            frame.right += sample.right;
            voice.age < voice.duration
        });
        for line in &mut self.reflections {
            if let Some(old) = line.pop_front() {
                frame.left += old.right * 0.06;
                frame.right += old.left * 0.06;
            }
        }
        // Link the channels to preserve panning. Leave ordinary notes untouched
        // and compress peaks above half scale before feeding the reflections.
        let peak = frame.left.abs().max(frame.right.abs());
        if peak > 0.5 {
            let scale = (0.5 + 0.5 * (2.0 * peak - 1.0).tanh()) / peak;
            frame.left *= scale;
            frame.right *= scale;
        }
        for line in &mut self.reflections {
            line.push_back(frame);
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_typing_has_an_audible_attack_even_during_fast_input() {
        // Fast typing at the 40% default sends 18% gain and an 80 ms envelope.
        for patch in 0..=5 {
            let mut mix = Mix::new();
            mix.strike(Voice::new([
                if patch == 4 { 50 } else { 62 },
                patch,
                100,
                18,
                80,
            ]));
            let peak = (0..3528).map(|_| mix.next().left.abs()).fold(0.0, f64::max);
            assert!(peak >= 0.035, "patch {patch} peak {peak}");
        }
    }

    #[test]
    fn saturated_input_stays_below_full_scale() {
        for patch in 0..=5 {
            let mut mix = Mix::new();
            for _ in 0..32 {
                mix.strike(Voice::new([74, patch, 0, 255, 255]));
            }
            for _ in 0..16000 {
                let frame = mix.next();
                assert!(frame.left.abs() < 1.0 && frame.right.abs() < 1.0);
            }
        }
    }

    #[test]
    fn live_notes_pan_then_decay() {
        for patch in 0..=5 {
            let mut mix = Mix::new();
            mix.strike(Voice::new([62, patch, 30, 40, 120]));
            let mut energy = QUIET;
            for _ in 0..2600 {
                let frame = mix.next();
                energy.left += frame.left.powi(2);
                energy.right += frame.right.powi(2);
            }
            assert!(
                energy.left > 4.0 * energy.right && energy.right > 0.0,
                "patch {patch}"
            );
            for _ in 0..44100 {
                mix.next();
            }
            let tail = mix.next();
            assert!(tail.left.abs() + tail.right.abs() < 1e-10);
        }
    }
}
