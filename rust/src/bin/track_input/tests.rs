#![allow(clippy::expect_used, reason = "fixture assertions")]
use super::*;
use crate::run;
use std::{
    io::{self, BufReader, Read},
    process::ExitCode,
};
const TRACK: &str = include_str!("../../../../tests/silent.track");

#[test]
fn only_complete_scores_reach_the_player() {
    let mut calls = 0;
    let mut play = |_, score: &TrackSpec| {
        calls += 1;
        assert_eq!(score.notes.len(), 1);
        assert_eq!(score.notes.first().expect("note").midi, 0);
        ExitCode::SUCCESS
    };
    let args = ["--track-stdin".to_owned()];
    for bad in [
        String::new(),
        TRACK.replace("vel=0", "vel=NaN"),
        TRACK.replace("vel=0", "vel=inf"),
        TRACK.replace("vel=0", "vel=800"),
        TRACK.replace("dur=1", "dur=0"),
        TRACK.replace("channel=0", "channel=1"),
        TRACK.replace("start=0", "start=4096"),
        TRACK.replace("1200", "12000"),
        TRACK.replace("waveform=0", "waveform=10"),
        TRACK.replace("bpm=120", "bpm=120 bpm=120"),
        TRACK.replace("bpm=120", "bpm"),
        TRACK.replace("END\n", ""),
        format!("{TRACK}END\n"),
        format!("DESK-TRACK/1 patches=1 notes=2\n{TRACK}"),
        TRACK.replace("REVERB", "TRACK"),
    ] {
        assert!(run(&args, bad.as_bytes(), &mut play).is_err());
    }
    assert_eq!(
        run(&args, TRACK.as_bytes(), &mut play),
        Ok(ExitCode::SUCCESS)
    );
    assert_eq!(calls, 1);
    assert_eq!(
        run(&["--demo".into()], io::empty(), |_, _| ExitCode::SUCCESS),
        Ok(ExitCode::SUCCESS)
    );
}

#[test]
fn inclusive_budgets() {
    let patch = TRACK
        .lines()
        .find(|s| s.starts_with("PATCH"))
        .expect("patch");
    let note = TRACK.lines().find(|s| s.starts_with("NOTE")).expect("note");
    let full = TRACK
        .replace(patch, &[patch; 8].join("\n"))
        .replace(note, &[note; 64].join("\n"));
    assert!(parse(full.as_bytes()).is_ok());
    for extra in [patch, note] {
        assert_eq!(
            parse(
                full.replacen(extra, &format!("{extra}\n{extra}"), 1)
                    .as_bytes()
            )
            .err(),
            Some(RecordLimit)
        );
    }
    let mut remaining = BYTES - full.len();
    let mut padded = String::new();
    for line in full.lines() {
        let extra = remaining.min(LINE - line.len());
        remaining -= extra;
        padded.push_str(line);
        padded.push_str(&" ".repeat(extra));
        padded.push('\n');
    }
    assert_eq!(padded.len(), BYTES);
    assert!(parse(padded.as_bytes()).is_ok());
    padded.push('x');
    assert_eq!(parse(padded.as_bytes()).err(), Some(ByteLimit));
    assert_eq!(
        parse(format!(" {padded}").as_bytes()).err(),
        Some(LineLimit)
    );
}

struct Fault;
impl Read for Fault {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("injected"))
    }
}

#[test]
fn fragmentation_truncation_and_read_errors() {
    for i in 0..=TRACK.len() {
        let (prefix, suffix) = TRACK.as_bytes().split_at(i);
        assert!(parse(prefix.chain(suffix)).is_ok());
        assert_eq!(
            parse(BufReader::new(prefix.chain(Fault))).err(),
            Some(Refusal::Io)
        );
        if i < TRACK.len() {
            assert!(parse(prefix).is_err());
        }
        for byte in [0, 10, 127, 128, 255] {
            let bytes = [byte];
            let mutated = prefix.chain(&bytes[..]).chain(suffix);
            assert!(parse(mutated).is_err());
        }
    }
}
