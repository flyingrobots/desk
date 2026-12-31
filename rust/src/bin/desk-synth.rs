//! Native runner for `studio.synth@1` `TrackSpec` compositions.
#![forbid(unsafe_code)]

mod audio;
mod live;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use desk_core::ambient::track::{
    DelaySpec, NoteEvent, OscillatorPatch, ReverbSpec, TrackSpec, Waveform, render_track_frames,
};
use desk_core::ambient::wav::{StereoFrame, encode_stereo_wav};

const SAMPLE_RATE: u32 = 44_100;
const DEFAULT_BPM: f64 = 72.0;

fn normalize_bpm(bpm: f64) -> f64 {
    if bpm.is_finite() {
        bpm.clamp(30.0, 240.0)
    } else {
        DEFAULT_BPM
    }
}

enum Playback {
    Once,
    Loop,
}

struct CliOptions {
    out_path: Option<PathBuf>,
    play: bool,
    track_stdin: bool,
    telemetry: bool,
    playback: Playback,
}

fn parse_args() -> CliOptions {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut opts = CliOptions {
        out_path: None,
        play: true,
        track_stdin: false,
        telemetry: false,
        playback: Playback::Once,
    };
    let mut idx = 0_usize;
    while let Some(flag) = args.get(idx) {
        match flag.as_str() {
            "--out" => {
                idx += 1;
                if let Some(val) = args.get(idx) {
                    opts.out_path = Some(PathBuf::from(val));
                    opts.play = false;
                }
            }
            "--track-stdin" => opts.track_stdin = true,
            "--loop" => opts.playback = Playback::Loop,
            "--telemetry" => opts.telemetry = true,
            "--play" => opts.play = true,
            _ => {}
        }
        idx += 1;
    }
    opts
}

fn main() -> ExitCode {
    if env::args().nth(1).as_deref() == Some("--live") {
        return live::play();
    }
    let opts = parse_args();
    let mut spec = if opts.track_stdin {
        parse_track_stdin().unwrap_or_else(demo_track)
    } else {
        demo_track()
    };
    spec.bpm = normalize_bpm(spec.bpm);

    let mut frames = render_track_frames(&spec, SAMPLE_RATE);
    if matches!(opts.playback, Playback::Loop) {
        let period = loop_length(&spec);
        if period == 0 || period > frames.len() {
            eprintln!("Loop exceeds the render limit");
            return ExitCode::FAILURE;
        }
        fold_tail(&mut frames, period);
        if opts.play && opts.out_path.is_none() {
            if opts.telemetry {
                println!("{}", encode_telemetry(&frames, spec.bpm, Some(period)));
            }
            let mut position = 0;
            return audio::play(move || {
                let sample = frames.get(position).copied().unwrap_or(StereoFrame {
                    left: 0.0,
                    right: 0.0,
                });
                position = (position + 1) % period;
                sample
            });
        }
    }
    let wav = encode_stereo_wav(&frames, SAMPLE_RATE);

    if let Some(path) = opts.out_path {
        if let Err(err) = fs::write(&path, &wav) {
            eprintln!("failed to write {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
        println!("wrote {} ({} bytes)", path.display(), wav.len());
    }

    if opts.play {
        let tmp = env::temp_dir().join(format!("desk-synth-{}.wav", std::process::id()));
        if let Err(err) = fs::write(&tmp, &wav) {
            eprintln!("failed to write temp wav {}: {err}", tmp.display());
            return ExitCode::FAILURE;
        }
        let mut child = match Command::new("/usr/bin/afplay").arg(&tmp).spawn() {
            Ok(child) => child,
            Err(err) => {
                let _ = fs::remove_file(&tmp);
                eprintln!("failed to launch afplay: {err}");
                return ExitCode::FAILURE;
            }
        };
        if opts.telemetry {
            let line = encode_telemetry(&frames, spec.bpm, None);
            let mut stdout = io::stdout().lock();
            let _ = writeln!(stdout, "{line}");
            let _ = stdout.flush();
        }
        let status = child.wait();
        let _ = fs::remove_file(&tmp);
        if !matches!(status, Ok(exit) if exit.success()) {
            return ExitCode::FAILURE;
        }
    }

    ExitCode::SUCCESS
}

fn parse_track_stdin() -> Option<TrackSpec> {
    let stdin = io::stdin();
    let mut spec = TrackSpec {
        bpm: 72.0,
        ticks_per_beat: 4,
        patches: Vec::new(),
        notes: Vec::new(),
        delay: DelaySpec {
            left_ms: 351.0,
            right_ms: 468.0,
            feedback: 0.55,
            damp: 0.50,
            mix: 0.40,
        },
        reverb: ReverbSpec {
            room_size: 0.80,
            damp: 0.30,
            mix: 0.50,
        },
    };
    let mut saw_track = false;
    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed == "END" {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("TRACK ") {
            saw_track = true;
            for (k, v) in kv_pairs(rest) {
                match k {
                    "bpm" => {
                        if let Ok(parsed) = v.parse::<f64>() {
                            spec.bpm = normalize_bpm(parsed);
                        }
                    }
                    "ticks_per_beat" => spec.ticks_per_beat = v.parse().unwrap_or(4),
                    _ => {}
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("DELAY ") {
            apply_delay(&mut spec.delay, rest);
        } else if let Some(rest) = trimmed.strip_prefix("REVERB ") {
            apply_reverb(&mut spec.reverb, rest);
        } else if let Some(rest) = trimmed.strip_prefix("PATCH ") {
            spec.patches.push(parse_patch(rest));
        } else if let Some(rest) = trimmed.strip_prefix("NOTE ") {
            spec.notes.push(parse_note(rest));
        }
    }
    saw_track.then_some(spec)
}

fn kv_pairs(s: &str) -> impl Iterator<Item = (&str, &str)> {
    s.split_whitespace().filter_map(|tok| tok.split_once('='))
}

fn apply_delay(delay: &mut DelaySpec, rest: &str) {
    for (k, v) in kv_pairs(rest) {
        match k {
            "left_ms" => delay.left_ms = v.parse().unwrap_or(delay.left_ms),
            "right_ms" => delay.right_ms = v.parse().unwrap_or(delay.right_ms),
            "feedback" => delay.feedback = v.parse().unwrap_or(delay.feedback),
            "damp" => delay.damp = v.parse().unwrap_or(delay.damp),
            "mix" => delay.mix = v.parse().unwrap_or(delay.mix),
            _ => {}
        }
    }
}

fn apply_reverb(reverb: &mut ReverbSpec, rest: &str) {
    for (k, v) in kv_pairs(rest) {
        match k {
            "room_size" => reverb.room_size = v.parse().unwrap_or(reverb.room_size),
            "damp" => reverb.damp = v.parse().unwrap_or(reverb.damp),
            "mix" => reverb.mix = v.parse().unwrap_or(reverb.mix),
            _ => {}
        }
    }
}

fn parse_patch(rest: &str) -> OscillatorPatch {
    let mut patch = OscillatorPatch {
        waveform: Waveform::Triangle,
        detune_cents: 6.0,
        cutoff_hz: 1_200.0,
        resonance: 0.2,
        attack_ms: 20.0,
        decay_ms: 250.0,
        sustain: 0.7,
        release_ms: 500.0,
    };
    for (k, v) in kv_pairs(rest) {
        match k {
            "waveform" => patch.waveform = Waveform::from_id(v.parse().unwrap_or(1)),
            "detune" => patch.detune_cents = v.parse().unwrap_or(patch.detune_cents),
            "cutoff" => patch.cutoff_hz = v.parse().unwrap_or(patch.cutoff_hz),
            "resonance" => patch.resonance = v.parse().unwrap_or(patch.resonance),
            "attack" => patch.attack_ms = v.parse().unwrap_or(patch.attack_ms),
            "decay" => patch.decay_ms = v.parse().unwrap_or(patch.decay_ms),
            "sustain" => patch.sustain = v.parse().unwrap_or(patch.sustain),
            "release" => patch.release_ms = v.parse().unwrap_or(patch.release_ms),
            _ => {}
        }
    }
    patch
}

fn parse_note(rest: &str) -> NoteEvent {
    let mut note = NoteEvent {
        channel: 0,
        midi: 60,
        start_tick: 0,
        duration_ticks: 4,
        velocity: 0.75,
    };
    for (k, v) in kv_pairs(rest) {
        match k {
            "channel" => note.channel = v.parse().unwrap_or(0),
            "midi" => note.midi = v.parse().unwrap_or(60),
            "start" => note.start_tick = v.parse().unwrap_or(0),
            "dur" => note.duration_ticks = v.parse().unwrap_or(4),
            "vel" => note.velocity = v.parse().unwrap_or(0.75),
            _ => {}
        }
    }
    note
}

fn encode_telemetry(frames: &[StereoFrame], bpm: f64, loop_period: Option<usize>) -> String {
    let bpm = normalize_bpm(bpm);
    let slice_frames = (usize::try_from(SAMPLE_RATE).unwrap_or(44_100) / 20).max(1);
    let slice_count = frames.len().div_ceil(slice_frames);
    let mut hex = String::with_capacity(slice_count * 32);
    for slice_idx in 0..slice_count {
        let base = slice_idx * slice_frames;
        for tap in 0..16_usize {
            let raw_idx = base + tap * 128;
            let sample = if loop_period.is_some() {
                raw_idx
                    .checked_rem(frames.len())
                    .and_then(|idx| frames.get(idx))
            } else {
                frames.get(raw_idx)
            };
            let mono = sample.map_or(0.0, |f| f64::midpoint(f.left, f.right));
            let scaled = (mono.clamp(-1.0, 1.0) * 127.0).round();
            let byte = quantize_u8_signed(scaled);
            let _ = core::fmt::Write::write_fmt(&mut hex, format_args!("{byte:02x}"));
        }
    }
    if let Some(period) = loop_period {
        format!(
            "WAVE bpm={bpm:.1} intensity=0.80 bass=0.85 space=0.65 brightness=0.55 tension=0.35 period={period} data={hex}"
        )
    } else {
        format!(
            "WAVE bpm={bpm:.1} intensity=0.80 bass=0.85 space=0.65 brightness=0.55 tension=0.35 data={hex}"
        )
    }
}

fn quantize_u8_signed(scaled: f64) -> u8 {
    let clamped = scaled.clamp(-127.0, 127.0);
    let shifted = (clamped + 128.0).round().clamp(0.0, 255.0);
    let mut acc = 0_u8;
    for bit in (0_u8..8_u8).rev() {
        let step = f64::from(1_u8 << bit);
        if f64::from(acc) + step <= shifted {
            acc += 1_u8 << bit;
        }
    }
    acc
}

fn demo_track() -> TrackSpec {
    TrackSpec {
        bpm: 68.0,
        ticks_per_beat: 4,
        patches: demo_patches(),
        notes: demo_notes(),
        delay: DelaySpec {
            left_ms: 351.0,
            right_ms: 468.0,
            feedback: 0.58,
            damp: 0.52,
            mix: 0.42,
        },
        reverb: ReverbSpec {
            room_size: 0.82,
            damp: 0.32,
            mix: 0.54,
        },
    }
}

fn demo_patches() -> Vec<OscillatorPatch> {
    vec![
        OscillatorPatch {
            waveform: Waveform::SubReese,
            detune_cents: 8.0,
            cutoff_hz: 280.0,
            resonance: 0.32,
            attack_ms: 40.0,
            decay_ms: 320.0,
            sustain: 0.78,
            release_ms: 450.0,
        },
        OscillatorPatch {
            waveform: Waveform::Triangle,
            detune_cents: 12.0,
            cutoff_hz: 1_100.0,
            resonance: 0.18,
            attack_ms: 380.0,
            decay_ms: 600.0,
            sustain: 0.82,
            release_ms: 1_200.0,
        },
        OscillatorPatch {
            waveform: Waveform::FmBell,
            detune_cents: 4.0,
            cutoff_hz: 2_800.0,
            resonance: 0.12,
            attack_ms: 6.0,
            decay_ms: 420.0,
            sustain: 0.0,
            release_ms: 900.0,
        },
    ]
}

fn demo_notes() -> Vec<NoteEvent> {
    let entries: [(usize, u8, u64, u64, f64); 12] = [
        (0, 38, 0, 16, 0.92),
        (1, 50, 0, 16, 0.62),
        (1, 57, 0, 16, 0.58),
        (1, 60, 0, 16, 0.54),
        (2, 62, 0, 4, 0.64),
        (2, 65, 6, 4, 0.56),
        (2, 69, 10, 4, 0.60),
        (0, 41, 16, 16, 0.90),
        (1, 53, 16, 16, 0.62),
        (1, 60, 16, 16, 0.56),
        (2, 67, 22, 4, 0.58),
        (2, 64, 28, 4, 0.52),
    ];
    entries
        .into_iter()
        .map(
            |(channel, midi, start_tick, duration_ticks, velocity)| NoteEvent {
                channel,
                midi,
                start_tick,
                duration_ticks,
                velocity,
            },
        )
        .collect()
}

fn loop_length(spec: &TrackSpec) -> usize {
    let ticks = spec
        .notes
        .iter()
        .map(|note| note.start_tick.saturating_add(note.duration_ticks.max(1)))
        .max()
        .unwrap_or(0);
    let ticks = f64::from(u32::try_from(ticks).unwrap_or(u32::MAX));
    let resolution = f64::from(u32::try_from(spec.ticks_per_beat.max(1)).unwrap_or(4));
    let seconds = ticks * 60.0 / (normalize_bpm(spec.bpm) * resolution);
    std::time::Duration::try_from_secs_f64(seconds)
        .ok()
        .and_then(|time| {
            usize::try_from(
                (time.as_nanos() * u128::from(SAMPLE_RATE) + 500_000_000) / 1_000_000_000,
            )
            .ok()
        })
        .unwrap_or(0)
}

// Place the previous iteration's release and effects over the new attack.
fn fold_tail(frames: &mut Vec<StereoFrame>, period: usize) {
    let (body, tail) = frames.split_at_mut(period);
    for (index, sample) in tail.iter().enumerate() {
        if let Some(target) = body.get_mut(index % period) {
            target.left += sample.left;
            target.right += sample.right;
        }
    }
    frames.truncate(period);
    let fade_len = period.saturating_sub(1).min(128);
    if fade_len > 0
        && let (Some(&first), Some(&last)) = (frames.first(), frames.last())
    {
        let denom = f64::from(u32::try_from(fade_len).unwrap_or(128));
        for (index, frame) in frames.iter_mut().take(fade_len).enumerate() {
            let weight = f64::from(u32::try_from(fade_len - index).unwrap_or(0)) / denom;
            frame.left += (last.left - first.left) * weight;
            frame.right += (last.right - first.right) * weight;
        }
    }
    let peak = frames
        .iter()
        .fold(1.0_f64, |p, f| p.max(f.left.abs()).max(f.right.abs()));
    for frame in frames {
        frame.left /= peak;
        frame.right /= peak;
    }
}

#[test]
fn loop_preserves_tempo_and_carries_release_across_the_seam() {
    let mut track = demo_track();
    track.bpm = 120.0;
    track.ticks_per_beat = 4;
    for note in &mut track.notes {
        note.start_tick = 0;
        note.duration_ticks = 4;
    }
    let period = loop_length(&track);
    assert_eq!(period, 22_050);
    let mut frames = vec![
        StereoFrame {
            left: 0.0,
            right: 0.0
        };
        period
    ];
    let tail = StereoFrame {
        left: 0.25,
        right: -0.25,
    };
    frames.extend([tail; 256]);
    fold_tail(&mut frames, period);
    assert_eq!(frames.len(), period);
    assert_eq!(frames.first(), frames.last());
    assert_eq!(frames.get(200), Some(&tail));
}

#[test]
fn fold_tail_keeps_final_frame_fixed_for_short_period_with_distinct_endpoints() {
    let period = 86_usize;
    let first = StereoFrame {
        left: 0.25,
        right: -0.5,
    };
    let last = StereoFrame {
        left: -0.75,
        right: 0.5,
    };
    let mut frames = vec![
        StereoFrame {
            left: 0.0,
            right: 0.0,
        };
        period
    ];
    if let Some(slot) = frames.first_mut() {
        *slot = first;
    }
    if let Some(slot) = frames.last_mut() {
        *slot = last;
    }
    fold_tail(&mut frames, period);
    assert_eq!(frames.len(), period);
    assert_eq!(frames.last(), Some(&last));
    assert_eq!(frames.first(), Some(&last));
}

#[test]
fn nonfinite_bpm_normalizes_to_renderer_default_for_loop_length() {
    let mut fallback_track = demo_track();
    fallback_track.bpm = 72.0;
    let expected_period = loop_length(&fallback_track);
    assert!(expected_period > 0);

    for invalid_bpm in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!((normalize_bpm(invalid_bpm) - 72.0).abs() < f64::EPSILON);
        let mut track = demo_track();
        track.bpm = invalid_bpm;
        assert_eq!(loop_length(&track), expected_period);
    }

    let mut valid_track = demo_track();
    valid_track.bpm = 120.0;
    valid_track.ticks_per_beat = 4;
    for note in &mut valid_track.notes {
        note.start_tick = 0;
        note.duration_ticks = 4;
    }
    assert_eq!(loop_length(&valid_track), 22_050);
}

#[test]
fn encode_telemetry_handles_empty_short_and_partial_loops() {
    let empty_line = encode_telemetry(&[], 120.0, Some(0));
    assert!(empty_line.ends_with("data="));

    let short_frames = vec![
        StereoFrame {
            left: 0.5,
            right: 0.5,
        };
        689
    ];
    let short_line = encode_telemetry(&short_frames, 240.0, Some(689));
    assert!(short_line.contains("period=689 "));
    let short_hex = short_line.split("data=").nth(1).unwrap_or("");
    assert_eq!(short_hex.len(), 32);
    assert!(short_hex.chars().any(|ch| ch != '8' && ch != '0'));

    let partial_frames = vec![
        StereoFrame {
            left: -0.5,
            right: -0.5,
        };
        5_513
    ];
    let partial_line = encode_telemetry(&partial_frames, 120.0, Some(5_513));
    assert!(partial_line.contains("period=5513 "));
    let partial_hex = partial_line.split("data=").nth(1).unwrap_or("");
    assert_eq!(partial_hex.len(), 3 * 32);
}
