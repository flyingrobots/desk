//! Receive complete snapshots off the UI thread. Only the newest is retained.
use super::Frame;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Duration;

type Update = Result<Frame, String>;

pub struct Pipe {
    child: Child,
    inbox: Arc<Mutex<Option<Update>>>,
    wake: Arc<OnceLock<rune::Waker>>,
    events: Option<mpsc::SyncSender<serde_json::Value>>,
}

fn read(reader: &mut impl BufRead) -> Update {
    let mut line = String::new();
    let len = reader
        .by_ref()
        // Live flybys can include a second mesh alongside three speakers.
        .take(8_388_608)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    if len == 0 {
        return Err(String::new());
    }
    if !line.ends_with('\n') {
        return Err("Incomplete Desk frame".into());
    }
    serde_json::from_str(&line).map_err(|e| format!("Invalid Desk frame: {e}"))
}

impl Pipe {
    pub fn open(live: bool) -> Result<(Self, Frame), String> {
        let child = Command::new("node")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/window.mjs"))
            .args(live.then_some("--live"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let (events, rx) = mpsc::sync_channel::<serde_json::Value>(256);
        let mut pipe = Self {
            child,
            events: Some(events),
            inbox: Arc::default(),
            wake: Arc::default(),
        };
        let output = pipe.child.stdout.take().ok_or("Missing Desk stdout")?;
        let mut input = pipe.child.stdin.take().ok_or("Missing Desk stdin")?;
        std::thread::spawn(move || {
            for event in rx {
                if writeln!(input, "{event}").is_err() {
                    break;
                }
            }
        });
        let inbox = pipe.inbox.clone();
        let wake = pipe.wake.clone();
        let (tx, first) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            if tx.send(read(&mut reader)).is_err() {
                return;
            }
            loop {
                let update = read(&mut reader);
                let end = update.is_err();
                let Ok(mut slot) = inbox.lock() else { break };
                *slot = Some(update);
                drop(slot);
                if let Some(waker) = wake.get() {
                    waker();
                }
                if end {
                    break;
                }
            }
        });
        let frame = first
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "Desk startup timed out")?
            .map_err(|error| {
                if error.is_empty() {
                    "Desk stopped during startup".into()
                } else {
                    error
                }
            })?;
        Ok((pipe, frame))
    }
    pub fn setup(&self, waker: rune::Waker) {
        let _ = self.wake.set(waker);
    }
    pub fn take(&mut self) -> Result<Option<Frame>, String> {
        let next = self
            .inbox
            .lock()
            .map_err(|_| "Desk display channel failed")?
            .take();
        if matches!(&next,Some(Err(error)) if error.is_empty()) {
            let status = self.child.try_wait().map_err(|e| e.to_string())?;
            if status.is_some_and(|s| !s.success()) {
                return Err("Desk stopped unexpectedly".into());
            }
        }
        next.transpose()
    }
    pub fn send(&self, event: serde_json::Value) -> Result<(), String> {
        self.events
            .as_ref()
            .ok_or("Desk input closed")?
            .try_send(event)
            .map_err(|_| "Desk input channel unavailable".into())
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        // Closing stdin lets Bijou dispose the room, detached audio players
        // and session history before the last-resort termination deadline.
        self.events.take();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < deadline {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => break,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
