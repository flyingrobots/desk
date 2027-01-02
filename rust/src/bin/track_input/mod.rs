//! Bounded decode of the Studio bridge's ordered text records.
use super::{DelaySpec, NoteEvent, OscillatorPatch, ReverbSpec, TrackSpec, Waveform};
use std::io::BufRead;

const BYTES: usize = 8192;
const LINE: usize = 512;
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    Source,
    Io,
    ByteLimit,
    LineLimit,
    RecordLimit,
    Incomplete,
    Malformed,
    Range,
    FrameLimit,
}
use Refusal::{ByteLimit, FrameLimit, Incomplete, LineLimit, Malformed, Range, RecordLimit};
type Result<T> = std::result::Result<T, Refusal>;

pub(super) fn parse(reader: impl BufRead) -> Result<TrackSpec> {
    let mut buffer = [0; BYTES];
    let mut used = 0usize;
    let mut line = 0usize;
    for byte in reader.bytes() {
        let b = byte.map_err(|_| Refusal::Io)?;
        *buffer.get_mut(used).ok_or(ByteLimit)? = b;
        used += 1;
        line = if b == b'\n' { 0 } else { line + 1 };
        if line > LINE {
            return Err(LineLimit);
        }
    }
    let text = std::str::from_utf8(buffer.get(..used).ok_or(ByteLimit)?).map_err(|_| Malformed)?;
    if !text.ends_with("END\n") {
        return Err(Incomplete);
    }
    if !text
        .bytes()
        .all(|b| b == b'\n' || b == b' ' || b.is_ascii_graphic())
    {
        return Err(Malformed);
    }
    decode(text)
}

// Require each key exactly once in serializer order, with no ignored suffix.
fn fields<'a, const N: usize>(line: &'a str, kind: &str, names: [&str; N]) -> Result<[&'a str; N]> {
    let mut tokens = line.split_ascii_whitespace();
    if tokens.next() != Some(kind) {
        return Err(Malformed);
    }
    let mut values = [""; N];
    for (slot, name) in values.iter_mut().zip(names) {
        let (key, value) = tokens
            .next()
            .and_then(|t| t.split_once('='))
            .ok_or(Malformed)?;
        if key != name || value.is_empty() {
            return Err(Malformed);
        }
        *slot = value;
    }
    if tokens.next().is_some() {
        return Err(Malformed);
    }
    Ok(values)
}

fn integer<T: std::str::FromStr + Ord + Copy>(s: &str, min: T, max: T) -> Result<T> {
    if !s.bytes().all(|b| b.is_ascii_digit()) || (s.starts_with('0') && s.len() > 1) {
        return Err(Malformed);
    }
    let n = s.parse().map_err(|_| Range)?;
    if n < min || n > max {
        return Err(Range);
    }
    Ok(n)
}

fn unit(s: &str, min: f64, max: f64) -> Result<f64> {
    let value = s.parse::<f64>().map_err(|_| Malformed)?;
    if !value.is_finite() || value.is_sign_negative() || !(min..=max).contains(&value) {
        return Err(Range);
    }
    // JavaScript serializes magnitudes below 1e-6 in exponential form.
    if value.to_string() != s && !(value > 0. && value < 1e-6 && format!("{value:e}") == s) {
        return Err(Malformed);
    }
    Ok(value)
}

fn patch(line: &str) -> Result<(OscillatorPatch, u64)> {
    let [wave, detune, cutoff, res, atk, dec, sus, rel] = fields(
        line,
        "PATCH",
        [
            "waveform",
            "detune",
            "cutoff",
            "resonance",
            "attack",
            "decay",
            "sustain",
            "release",
        ],
    )?;
    let release = integer(rel, 10u16, 5000)?;
    Ok((
        OscillatorPatch {
            waveform: Waveform::from_id(integer(wave, 0, 9)?),
            detune_cents: f64::from(integer(detune, 0u16, 50)?),
            cutoff_hz: f64::from(integer(cutoff, 40u16, 8820)?),
            resonance: unit(res, 0., 0.9)?,
            attack_ms: f64::from(integer(atk, 1u16, 4000)?),
            decay_ms: f64::from(integer(dec, 5u16, 4000)?),
            sustain: unit(sus, 0., 1.)?,
            release_ms: f64::from(release),
        },
        u64::from(release),
    ))
}

fn decode(text: &str) -> Result<TrackSpec> {
    let mut lines = text.lines().peekable();
    let expected = if lines.peek().is_some_and(|s| s.starts_with("DESK-TRACK/")) {
        let [p, n] = fields(
            lines.next().ok_or(Incomplete)?,
            "DESK-TRACK/1",
            ["patches", "notes"],
        )?;
        Some((integer(p, 1usize, 8)?, integer(n, 1usize, 64)?))
    } else {
        None
    };
    let [b, t] = fields(
        lines.next().ok_or(Incomplete)?,
        "TRACK",
        ["bpm", "ticks_per_beat"],
    )?;
    let bpm = integer(b, 30u16, 240)?;
    let ticks = integer(t, 1u16, 16)?;
    let [left, right, feedback, damping, amount] = fields(
        lines.next().ok_or(Incomplete)?,
        "DELAY",
        ["left_ms", "right_ms", "feedback", "damp", "mix"],
    )?;
    let delay = DelaySpec {
        left_ms: f64::from(integer(left, 10u16, 1900)?),
        right_ms: f64::from(integer(right, 10u16, 1900)?),
        feedback: unit(feedback, 0., 0.85)?,
        damp: unit(damping, 0., 0.92)?,
        mix: unit(amount, 0., 1.)?,
    };
    let [room, damp, mix] = fields(
        lines.next().ok_or(Incomplete)?,
        "REVERB",
        ["room_size", "damp", "mix"],
    )?;
    let reverb = ReverbSpec {
        room_size: unit(room, 0., 1.)?,
        damp: unit(damp, 0.05, 0.9)?,
        mix: unit(mix, 0., 1.)?,
    };
    let mut patches = Vec::new();
    let mut releases = Vec::new();
    let mut notes = Vec::new();
    while lines.peek().is_some_and(|s| s.starts_with("PATCH ")) {
        if patches.len() == 8 {
            return Err(RecordLimit);
        }
        let (voice, release) = patch(lines.next().ok_or(Incomplete)?)?;
        patches.push(voice);
        releases.push(release);
    }
    let rate = u64::from(bpm) * u64::from(ticks);
    while lines.peek().is_some_and(|s| s.starts_with("NOTE ")) {
        if notes.len() == 64 {
            return Err(RecordLimit);
        }
        let [c, midi, start, dur, vel] = fields(
            lines.next().ok_or(Incomplete)?,
            "NOTE",
            ["channel", "midi", "start", "dur", "vel"],
        )?;
        let channel = integer(c, 0usize, 7)?;
        let release = releases.get(channel).ok_or(Range)?;
        let start_tick = integer(start, 0u64, 4096)?;
        let duration_ticks = integer(dur, 1u64, 256)?;
        // All operands are bounded above. Compare exact millisecond numerators.
        let span = (start_tick + duration_ticks) * 60000 + (release + 1500) * rate;
        if span * 44100 > 16_777_215 * 1000 * rate {
            return Err(FrameLimit);
        }
        notes.push(NoteEvent {
            channel,
            midi: integer(midi, 0, 127)?,
            start_tick,
            duration_ticks,
            velocity: unit(vel, 0., 1.)?,
        });
    }
    if notes.is_empty() || expected.is_some_and(|counts| counts != (patches.len(), notes.len())) {
        return Err(Incomplete);
    }
    if lines.next() != Some("END") || lines.next().is_some() {
        return Err(Malformed);
    }
    Ok(TrackSpec {
        bpm: f64::from(bpm),
        ticks_per_beat: u64::from(ticks),
        patches,
        notes,
        delay,
        reverb,
    })
}

#[cfg(test)]
mod tests;
