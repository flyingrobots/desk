//! Continuous bar-quantized multi-agent jam runner (`desk-jam`).
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::process::{Command, ExitCode};
use std::sync::mpsc;
use std::thread;

use desk_core::ambient::jam::{JamCommand, JamSession};
use desk_core::ambient::track::{NoteEvent, OscillatorPatch, Waveform};
use desk_core::ambient::wav::{StereoFrame, encode_stereo_wav};

const SAMPLE_RATE: u32 = 44_100;

fn main() -> ExitCode {
    let telemetry = env::args().any(|a| a == "--telemetry");
    let mut session = JamSession::default();
    let (tx, rx) = mpsc::channel::<JamCommand>();

    thread::spawn(move || {
        let stdin = io::stdin();
        let mut pending_notes: [Vec<NoteEvent>; 8] = core::array::from_fn(|_| Vec::new());
        for line in stdin.lock().lines().map_while(Result::ok) {
            for cmd in parse_jam_line(&line, &mut pending_notes) {
                if tx.send(cmd).is_err() {
                    return;
                }
            }
        }
    });

    let pid = std::process::id();
    let path_a = env::temp_dir().join(format!("desk-jam-{pid}-a.wav"));
    let path_b = env::temp_dir().join(format!("desk-jam-{pid}-b.wav"));
    let mut use_a = true;

    let initial_frames = session.render_next_bar(SAMPLE_RATE);
    let initial_wav = encode_stereo_wav(&initial_frames, SAMPLE_RATE);
    if fs::write(&path_a, &initial_wav).is_err() {
        return ExitCode::FAILURE;
    }

    let mut current_path = &path_a;
    let mut current_tel = telemetry.then(|| encode_telemetry(&initial_frames, session.bpm));

    loop {
        while let Ok(cmd) = rx.try_recv() {
            session.queue(cmd);
        }

        let mut child = match Command::new("/usr/bin/afplay").arg(current_path).spawn() {
            Ok(child) => child,
            Err(err) => {
                eprintln!("failed to spawn afplay: {err}");
                let _ = fs::remove_file(&path_a);
                let _ = fs::remove_file(&path_b);
                return ExitCode::FAILURE;
            }
        };

        if let Some(ref line) = current_tel {
            let mut stdout = io::stdout().lock();
            let _ = writeln!(stdout, "{line}");
            let _ = stdout.flush();
        }

        let next_path = if use_a { &path_b } else { &path_a };
        let next_frames = session.render_next_bar(SAMPLE_RATE);
        let next_wav = encode_stereo_wav(&next_frames, SAMPLE_RATE);
        if fs::write(next_path, &next_wav).is_err() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&path_a);
            let _ = fs::remove_file(&path_b);
            return ExitCode::FAILURE;
        }
        let next_tel = telemetry.then(|| encode_telemetry(&next_frames, session.bpm));

        match child.wait() {
            Ok(status) if status.success() => {}
            _ => {
                let _ = fs::remove_file(&path_a);
                let _ = fs::remove_file(&path_b);
                return ExitCode::FAILURE;
            }
        }

        use_a = !use_a;
        current_path = next_path;
        current_tel = next_tel;
    }
}

fn kv_pairs(s: &str) -> impl Iterator<Item = (&str, &str)> {
    s.split_whitespace().filter_map(|tok| tok.split_once('='))
}

fn parse_jam_line(line: &str, staging: &mut [Vec<NoteEvent>; 8]) -> Vec<JamCommand> {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("BPM ")
        && let Ok(bpm) = rest.trim().parse::<f64>()
    {
        return vec![JamCommand::SetBpm(bpm)];
    }
    if let Some(rest) = trimmed.strip_prefix("CLAIM ") {
        let mut ch = 0_usize;
        let mut owner = String::new();
        for (k, v) in kv_pairs(rest) {
            if k == "channel" {
                ch = v.parse().unwrap_or(0);
            } else if k == "owner" {
                v.clone_into(&mut owner);
            }
        }
        return vec![JamCommand::Claim { channel: ch, owner }];
    }
    if let Some(rest) = trimmed.strip_prefix("MUTE ") {
        let mut ch = 0_usize;
        let mut muted = false;
        for (k, v) in kv_pairs(rest) {
            if k == "channel" {
                ch = v.parse().unwrap_or(0);
            } else if k == "muted" {
                muted = v == "true" || v == "1";
            }
        }
        return vec![JamCommand::Mute { channel: ch, muted }];
    }
    if let Some(rest) = trimmed.strip_prefix("PATCH ") {
        return vec![parse_patch_cmd(rest)];
    }
    if let Some(rest) = trimmed.strip_prefix("NOTE ") {
        let note = parse_note(rest);
        if let Some(buf) = staging.get_mut(note.channel) {
            buf.push(note);
        }
        return Vec::new();
    }
    if let Some(rest) = trimmed.strip_prefix("COMMIT_NOTES ")
        && let Ok(ch) = rest.trim().parse::<usize>()
        && let Some(buf) = staging.get_mut(ch)
    {
        let notes = core::mem::take(buf);
        return vec![JamCommand::SetNotes { channel: ch, notes }];
    }
    if let Some(rest) = trimmed.strip_prefix("CLEAR_NOTES ")
        && let Ok(ch) = rest.trim().parse::<usize>()
    {
        if let Some(buf) = staging.get_mut(ch) {
            buf.clear();
        }
        return vec![JamCommand::SetNotes {
            channel: ch,
            notes: Vec::new(),
        }];
    }
    Vec::new()
}

fn parse_patch_cmd(rest: &str) -> JamCommand {
    let mut channel = 0_usize;
    let mut patch = OscillatorPatch {
        waveform: Waveform::Triangle,
        detune_cents: 8.0,
        cutoff_hz: 1_200.0,
        resonance: 0.2,
        attack_ms: 20.0,
        decay_ms: 250.0,
        sustain: 0.7,
        release_ms: 350.0,
    };
    for (k, v) in kv_pairs(rest) {
        match k {
            "channel" => channel = v.parse().unwrap_or(0),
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
    JamCommand::SetPatch { channel, patch }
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

fn encode_telemetry(frames: &[StereoFrame], bpm: f64) -> String {
    let slice_frames = usize::try_from(SAMPLE_RATE).unwrap_or(44_100) / 20;
    let slice_count = frames.len() / slice_frames.max(1);
    let mut hex = String::with_capacity(slice_count * 32);
    for slice_idx in 0..slice_count {
        let base = slice_idx * slice_frames;
        for tap in 0..16_usize {
            let sample_idx = base + tap * 128;
            let mono = frames
                .get(sample_idx)
                .map_or(0.0, |f| f64::midpoint(f.left, f.right));
            let scaled = (mono.clamp(-1.0, 1.0) * 127.0).round();
            let byte = quantize_u8_signed(scaled);
            let _ = core::fmt::Write::write_fmt(&mut hex, format_args!("{byte:02x}"));
        }
    }
    format!(
        "WAVE bpm={bpm:.1} intensity=0.80 bass=0.85 space=0.65 brightness=0.55 tension=0.35 data={hex}"
    )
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
