//! This module owns a local speech model and serializes dictation requests.
#![forbid(unsafe_code)]
mod capture;
use serde_json::json;
use std::{
    io::{self, Read},
    path::Path,
    process::ExitCode,
    sync::mpsc,
    time::Instant,
};
use transcribe_rs::{
    SpeechModel, TranscribeOptions,
    onnx::{Quantization, parakeet::ParakeetModel},
    whisper_cpp::WhisperEngine,
};

fn load(path: &Path) -> Result<Box<dyn SpeechModel>, transcribe_rs::TranscribeError> {
    if path.is_dir() {
        Ok(Box::new(ParakeetModel::load(path, &Quantization::Int8)?))
    } else {
        Ok(Box::new(WhisperEngine::load(path)?))
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next() else {
        return ExitCode::FAILURE;
    };
    let started = Instant::now();
    let Ok(mut model) = load(Path::new(&path)) else {
        println!(
            "{}",
            json!({"error":"Could not load the local speech model."})
        );
        return ExitCode::FAILURE;
    };
    let options = TranscribeOptions {
        language: Some("en".into()),
        ..Default::default()
    };
    // File mode is separate from live capture and never opens a microphone.
    if let Some(file) = args.next() {
        let loaded = started.elapsed().as_millis();
        let now = Instant::now();
        let Ok(result) = model.transcribe_file(Path::new(&file), &options) else {
            return ExitCode::FAILURE;
        };
        println!(
            "{}",
            json!({"text":result.text,"load_ms":loaded,"inference_ms":now.elapsed().as_millis()})
        );
        return ExitCode::SUCCESS;
    }
    let (tx, rx) = mpsc::sync_channel(2);
    std::thread::spawn(move || {
        for byte in io::stdin().lock().bytes().map_while(Result::ok) {
            if tx.send(byte).is_err() {
                break;
            }
        }
    });
    while let Ok(command) = rx.recv() {
        if command == b'?' {
            println!("{}", json!({"ready":true}));
            continue;
        }
        let seconds = match command {
            b'r' => 30,
            b't' => 4,
            _ => continue,
        };
        let result = capture::record(&rx, seconds).and_then(|audio| {
            println!("{}", json!({"phase":"transcribing"}));
            model
                .transcribe(&audio, &options)
                .map(|r| r.text)
                .map_err(|_| "Local transcription failed.")
        });
        if command == b't' {
            println!(
                "{}",
                json!({"recognized":result.is_ok_and(|text| !text.trim().is_empty())})
            );
            continue;
        }
        match result {
            Ok(text) => println!("{}", json!({"text":text})),
            Err(error) => println!("{}", json!({"error":error})),
        }
    }
    ExitCode::SUCCESS
}
