//! A bounded request/reply pipe to the single Desk process behind both views.
use crate::components::Element;
use serde::Deserialize;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Duration;

#[derive(Deserialize)]
pub struct Frame {
    pub presentation: Presentation,
    pub receipt: String,
    pub commit: String,
    pub columns: u16,
    pub elements: Vec<Element>,
    pub rows: Vec<bijou_rune::CellRow>,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Presentation {
    Bijou,
    Native,
}

pub struct Bridge {
    child: Child,
    frames: Receiver<Result<Frame, String>>,
}

impl Bridge {
    pub fn start() -> Result<Self, String> {
        let child = Command::new("node")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/bridge.mjs"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let (tx, frames) = sync_channel(1);
        let mut bridge = Self { child, frames };
        let output = bridge.child.stdout.take().ok_or("Missing Desk stdout")?;
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                let mut line = String::new();
                if reader.by_ref().take(131072).read_line(&mut line).is_err()
                    || !line.ends_with('\n')
                {
                    break;
                }
                if tx
                    .send(serde_json::from_str(&line).map_err(|e| e.to_string()))
                    .is_err()
                {
                    break;
                }
            }
        });
        Ok(bridge)
    }
    pub fn read(&self) -> Result<Frame, String> {
        self.frames
            .recv_timeout(Duration::from_secs(3))
            .map_err(|e| format!("Desk unavailable ({e})"))?
    }
    pub fn send(&mut self, command: &str) -> Result<Frame, String> {
        let input = self.child.stdin.as_mut().ok_or("Missing Desk stdin")?;
        writeln!(input, "{command}").map_err(|e| e.to_string())?;
        self.read()
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.child.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
