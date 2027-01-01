//! This module owns a local speech model and serializes dictation requests.
#![forbid(unsafe_code)]
mod capture;
mod endpoint;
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
    whisper_cpp::{WhisperEngine, WhisperInferenceParams},
};

struct RoomWhisper {
    engine: WhisperEngine,
    names: Option<String>,
}

impl SpeechModel for RoomWhisper {
    fn capabilities(&self) -> transcribe_rs::ModelCapabilities {
        self.engine.capabilities()
    }

    fn transcribe_raw(
        &mut self,
        samples: &[f32],
        options: &TranscribeOptions,
    ) -> Result<transcribe_rs::TranscriptionResult, transcribe_rs::TranscribeError> {
        self.engine.transcribe_with(
            samples,
            &WhisperInferenceParams {
                language: options.language.clone(),
                translate: options.translate,
                initial_prompt: self.names.clone(),
                ..Default::default()
            },
        )
    }
}

fn load(path: &Path) -> Result<Box<dyn SpeechModel>, transcribe_rs::TranscribeError> {
    if path.is_dir() {
        Ok(Box::new(ParakeetModel::load(path, &Quantization::Int8)?))
    } else {
        let names = std::env::var("DESK_LISTEN_NAMES")
            .ok()
            .filter(|s| !s.is_empty() && s.len() <= 384 && !s.contains(char::is_control));
        Ok(Box::new(RoomWhisper {
            engine: WhisperEngine::load(path)?,
            names,
        }))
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
            b'r' | b'a' => 30,
            b't' => 4,
            _ => continue,
        };
        let detector = (command == b'a').then(endpoint::Endpoint::default);
        let result = capture::record(&rx, seconds, detector).and_then(|(audio, paused)| {
            println!("{}", json!({"phase":"transcribing"}));
            model
                .transcribe(&audio, &options)
                .map(|r| (r.text, paused))
                .map_err(|_| "Local transcription failed.")
        });
        if command == b't' {
            println!(
                "{}",
                json!({"recognized":result.is_ok_and(|(text, _)| !text.trim().is_empty())})
            );
            continue;
        }
        match result {
            Ok((text, paused)) => println!("{}", json!({"text":text,"paused":paused})),
            Err(error) => println!("{}", json!({"error":error})),
        }
    }
    ExitCode::SUCCESS
}
