#![allow(clippy::expect_used, reason = "test process and fixture setup")]
use std::{
    fs,
    io::Write,
    process::{Command, Output, Stdio},
};
const TRACK: &str = include_str!("silent.track");

#[test]
fn synth_cli_refuses_incomplete_input_before_output() {
    let dir = std::env::temp_dir().join(format!("desk-cli-{}", std::process::id()));
    fs::create_dir(&dir).expect("scratch");
    let wav = dir.join("out.wav");
    let invoke = |args: &[&str], input: &str| -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_desk-synth"))
            .args(args)
            .arg("--out")
            .arg(&wav)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("runner");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input.as_bytes())
            .expect("input");
        child.wait_with_output().expect("result")
    };
    for (args, input) in [
        (&["--track-stdin"][..], TRACK.replace("END\n", "")),
        (&["--track-stdin"], String::new()),
        (&["--track-stdin"], TRACK.replace("vel=0", "vel=NaN")),
        (&["--track-stdin"], TRACK.replace("dur=1", "dur=x")),
        (&[], String::new()),
        (&["--demo", "--track-stdin"], TRACK.to_owned()),
    ] {
        let result = invoke(args, &input);
        assert_eq!(result.status.code(), Some(2));
        assert_eq!(result.stdout, Vec::<u8>::new());
        assert!(String::from_utf8_lossy(&result.stderr).starts_with("desk-synth: "));
        assert!(!wav.exists());
    }
    assert!(invoke(&["--track-stdin"], TRACK).status.success());
    let legacy = fs::read(&wav).expect("wav");
    assert!(legacy.starts_with(b"RIFF"));
    assert!(legacy.iter().skip(44).all(|b| *b == 0));
    fs::remove_file(&wav).expect("remove fixture output");
    assert!(
        invoke(
            &["--track-stdin"],
            &format!("DESK-TRACK/1 patches=1 notes=1\n{TRACK}")
        )
        .status
        .success()
    );
    assert_eq!(legacy, fs::read(&wav).expect("framed"));
    fs::remove_file(&wav).expect("remove fixture output");
    fs::remove_dir(dir).expect("remove scratch");
}
