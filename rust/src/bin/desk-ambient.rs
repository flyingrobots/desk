//! Native runner for Desk's programmatic ambient synthesizer.
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::mpsc;
use std::thread;

use desk_core::ambient::{AmbientEngine, AmbientParams};

const SAMPLE_RATE: u32 = 44_100;

struct CliOptions {
    out_path: Option<PathBuf>,
    seconds: u32,
    play: bool,
    loop_mode: bool,
    telemetry: bool,
    params: AmbientParams,
}

fn parse_args() -> CliOptions {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut opts = CliOptions {
        out_path: None,
        seconds: 15,
        play: true,
        loop_mode: false,
        telemetry: false,
        params: AmbientParams::default(),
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
            "--seconds" => {
                idx += 1;
                if let Some(val) = args.get(idx)
                    && let Ok(parsed) = val.parse::<u32>()
                {
                    opts.seconds = parsed.clamp(1, 600);
                }
            }
            "--bpm" => {
                idx += 1;
                if let Some(val) = args.get(idx)
                    && let Ok(parsed) = val.parse::<f64>()
                {
                    opts.params.bpm = parsed;
                }
            }
            "--intensity" => {
                idx += 1;
                if let Some(val) = args.get(idx)
                    && let Ok(parsed) = val.parse::<f64>()
                {
                    opts.params.intensity = parsed;
                }
            }
            "--tension" => {
                idx += 1;
                if let Some(val) = args.get(idx)
                    && let Ok(parsed) = val.parse::<f64>()
                {
                    opts.params.tension = parsed;
                }
            }
            "--space" => {
                idx += 1;
                if let Some(val) = args.get(idx)
                    && let Ok(parsed) = val.parse::<f64>()
                {
                    opts.params.space = parsed;
                }
            }
            "--bass" => {
                idx += 1;
                if let Some(val) = args.get(idx)
                    && let Ok(parsed) = val.parse::<f64>()
                {
                    opts.params.bass_weight = parsed;
                }
            }
            "--loop" => {
                opts.loop_mode = true;
                opts.play = true;
            }
            "--telemetry" => {
                opts.telemetry = true;
            }
            "--play" => {
                opts.play = true;
            }
            _ => {}
        }
        idx += 1;
    }
    opts
}

fn main() -> ExitCode {
    let opts = parse_args();
    let mut engine = AmbientEngine::new(SAMPLE_RATE, opts.params);
    let frames = usize::try_from(SAMPLE_RATE.saturating_mul(opts.seconds)).unwrap_or(44_100);

    if let Some(path) = opts.out_path {
        let wav = engine.render_wav(frames);
        if let Err(err) = fs::write(&path, &wav) {
            eprintln!("failed to write {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
        println!("wrote {} ({} bytes)", path.display(), wav.len());
        if !opts.play {
            return ExitCode::SUCCESS;
        }
    }

    if opts.loop_mode {
        return run_loop(&mut engine, frames, opts.telemetry);
    }

    let wav = engine.render_wav(frames);
    let tmp = env::temp_dir().join(format!("desk-ambient-{}.wav", std::process::id()));
    if let Err(err) = fs::write(&tmp, &wav) {
        eprintln!("failed to write temp wav {}: {err}", tmp.display());
        return ExitCode::FAILURE;
    }
    let status = Command::new("/usr/bin/afplay").arg(&tmp).status();
    let _ = fs::remove_file(&tmp);
    match status {
        Ok(exit) if exit.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(err) => {
            eprintln!("failed to launch afplay: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_loop(engine: &mut AmbientEngine, frames: usize, telemetry: bool) -> ExitCode {
    let (tx, rx) = mpsc::channel::<AmbientParams>();
    let base = engine.params();
    thread::spawn(move || {
        let stdin = io::stdin();
        let mut current = base;
        for line in stdin.lock().lines().map_while(Result::ok) {
            if let Some(updated) = parse_param_line(&line, current) {
                current = updated;
                if tx.send(current).is_err() {
                    break;
                }
            }
        }
    });

    let pid = std::process::id();
    let path_a = env::temp_dir().join(format!("desk-ambient-{pid}-a.wav"));
    let path_b = env::temp_dir().join(format!("desk-ambient-{pid}-b.wav"));
    let mut use_a = true;

    let initial_frames = engine.render_frames(frames);
    let initial_wav = desk_core::ambient::wav::encode_stereo_wav(&initial_frames, SAMPLE_RATE);
    if fs::write(&path_a, &initial_wav).is_err() {
        return ExitCode::FAILURE;
    }

    let mut current_path = &path_a;
    let mut current_telemetry = if telemetry {
        Some(encode_telemetry(&initial_frames, engine.params()))
    } else {
        None
    };

    loop {
        while let Ok(next_params) = rx.try_recv() {
            engine.set_params(next_params);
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

        if let Some(ref line) = current_telemetry {
            let mut stdout = io::stdout().lock();
            let _ = writeln!(stdout, "{line}");
            let _ = stdout.flush();
        }

        // Pre-render the next phrase while the current one plays.
        let next_path = if use_a { &path_b } else { &path_a };
        let next_frames = engine.render_frames(frames);
        let next_wav = desk_core::ambient::wav::encode_stereo_wav(&next_frames, SAMPLE_RATE);
        if fs::write(next_path, &next_wav).is_err() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&path_a);
            let _ = fs::remove_file(&path_b);
            return ExitCode::FAILURE;
        }
        let next_telemetry = if telemetry {
            Some(encode_telemetry(&next_frames, engine.params()))
        } else {
            None
        };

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
        current_telemetry = next_telemetry;
    }
}

fn encode_telemetry(
    frames: &[desk_core::ambient::wav::StereoFrame],
    params: AmbientParams,
) -> String {
    // 20 Hz slices, 16 signed-byte samples per slice (spread across 512 frames so sub-bass waves show clearly).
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
        "WAVE bpm={:.1} intensity={:.2} bass={:.2} space={:.2} brightness={:.2} tension={:.2} data={hex}",
        params.bpm,
        params.intensity,
        params.bass_weight,
        params.space,
        params.brightness,
        params.tension,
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

fn parse_param_line(line: &str, base: AmbientParams) -> Option<AmbientParams> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut next = base;
    for pair in trimmed.split(',') {
        let Some((key, raw_val)) = pair.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = raw_val.trim();
        match key {
            "bpm" => {
                if let Ok(v) = val.parse::<f64>() {
                    next.bpm = v;
                }
            }
            "root_midi" => {
                if let Ok(v) = val.parse::<u8>() {
                    next.root_midi = v;
                }
            }
            "intensity" => {
                if let Ok(v) = val.parse::<f64>() {
                    next.intensity = v;
                }
            }
            "bass_weight" => {
                if let Ok(v) = val.parse::<f64>() {
                    next.bass_weight = v;
                }
            }
            "space" => {
                if let Ok(v) = val.parse::<f64>() {
                    next.space = v;
                }
            }
            "brightness" => {
                if let Ok(v) = val.parse::<f64>() {
                    next.brightness = v;
                }
            }
            "tension" => {
                if let Ok(v) = val.parse::<f64>() {
                    next.tension = v;
                }
            }
            "master_gain" => {
                if let Ok(v) = val.parse::<f64>() {
                    next.master_gain = v;
                }
            }
            _ => {}
        }
    }
    Some(next.sanitized())
}
