//! Opt-in Desk adapter around Echo's pinned trusted text host.
#![forbid(unsafe_code)]

use std::cell::Cell;

use warp_wasm::trusted_edit_host::{Basis, EditSession, MAX_TEXT_BYTES, Refusal, View};
use wasm_bindgen::prelude::*;

const ATTEMPT_LIMIT: u32 = 256;

thread_local! {
    static NEXT_SESSION: Cell<u64> = const { Cell::new(0) };
}

#[wasm_bindgen]
pub struct PilotReading {
    text: String,
    basis: String,
    revision: u64,
    commit_id: Option<String>,
}

#[wasm_bindgen]
impl PilotReading {
    #[wasm_bindgen(getter)]
    pub fn text(&self) -> String {
        self.text.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn basis(&self) -> String {
        self.basis.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    #[wasm_bindgen(getter, js_name = commitId)]
    pub fn commit_id(&self) -> Option<String> {
        self.commit_id.clone()
    }
}

#[wasm_bindgen]
pub struct PilotDraft {
    session: EditSession,
    session_id: u64,
    attempts: u32,
    stopped: bool,
}

fn js_error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

fn read_complete(session: &EditSession) -> Result<View, JsError> {
    let view = session
        .read(0, MAX_TEXT_BYTES)
        .map_err(|error| js_error(error.kind()))?;
    if view.offset != 0 || view.truncated || view.text.len() != view.total_len {
        return Err(JsError::new("Echo returned an incomplete reading"));
    }
    Ok(view)
}

#[wasm_bindgen]
impl PilotDraft {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Self, JsError> {
        let session_id = NEXT_SESSION
            .with(|next| {
                let id = next.get().checked_add(1)?;
                next.set(id);
                Some(id)
            })
            .ok_or_else(|| JsError::new("Echo pilot session space exhausted"))?;
        let session = EditSession::open("").map_err(js_error)?;
        read_complete(&session)?;
        Ok(Self {
            session,
            session_id,
            attempts: 0,
            stopped: false,
        })
    }

    pub fn read(&self) -> Result<PilotReading, JsError> {
        if self.stopped {
            return Err(JsError::new(
                "Echo pilot stopped with an unresolved outcome",
            ));
        }
        let view = read_complete(&self.session)?;
        let history = self.session.history();
        let revision = u64::try_from(history.len()).map_err(js_error)?;
        let commit_id = if let Some(commit) = history.last() {
            if commit.basis_after != view.basis
                || commit.receipt.worldline_tick_after != view.basis.worldline_tick
            {
                return Err(JsError::new(
                    "Echo readback does not match the latest commit",
                ));
            }
            Some(commit.receipt.commit_id.clone())
        } else {
            if view.basis.worldline_tick != 0 || !view.text.is_empty() {
                return Err(JsError::new(
                    "Echo opening reading does not match the empty draft",
                ));
            }
            None
        };
        Ok(PilotReading {
            basis: self.basis_token(&view.basis),
            text: view.text,
            revision,
            commit_id,
        })
    }

    /// Reads committed evidence by zero-based history index, independently of draft readback.
    #[wasm_bindgen(js_name = tickArtifact)]
    pub fn tick_artifact(&self, index: usize) -> Result<Option<js_sys::Object>, JsValue> {
        let Some(commit) = self.session.history().get(index) else {
            return Ok(None);
        };
        let receipt = &commit.receipt;
        let artifact = js_sys::Object::new();
        for (key, value) in [
            ("posture", JsValue::from_str(&receipt.posture)),
            ("commitId", JsValue::from_str(&receipt.commit_id)),
            (
                "stateRootBefore",
                JsValue::from_str(&receipt.state_root_before),
            ),
            (
                "stateRootAfter",
                JsValue::from_str(&receipt.state_root_after),
            ),
            (
                "worldlineTickAfter",
                JsValue::from_str(&receipt.worldline_tick_after.to_string()),
            ),
            (
                "basisDigestBefore",
                JsValue::from_str(&commit.basis_before.digest),
            ),
            (
                "basisDigestAfter",
                JsValue::from_str(&commit.basis_after.digest),
            ),
            (
                "basisTickBefore",
                JsValue::from_str(&commit.basis_before.worldline_tick.to_string()),
            ),
            (
                "startByte",
                JsValue::from_f64(f64::from(u32::try_from(commit.start).map_err(js_error)?)),
            ),
            (
                "endByte",
                JsValue::from_f64(f64::from(u32::try_from(commit.end).map_err(js_error)?)),
            ),
            (
                "insertedBytes",
                JsValue::from_f64(f64::from(u32::try_from(commit.inserted).map_err(js_error)?)),
            ),
        ] {
            js_sys::Reflect::set(&artifact, &JsValue::from_str(key), &value)?;
        }
        Ok(Some(artifact))
    }

    pub fn replace(&mut self, basis: &str, text: &str) -> Result<PilotReading, JsError> {
        if self.stopped || self.attempts >= ATTEMPT_LIMIT {
            return Err(JsError::new("Echo pilot cannot accept another edit"));
        }
        self.attempts += 1;

        let current = read_complete(&self.session)?;
        if self.basis_token(&current.basis) != basis {
            return Err(JsError::new(
                "Echo pilot refused a stale or foreign draft basis",
            ));
        }
        if text.len() > MAX_TEXT_BYTES {
            return Err(JsError::new(
                "Echo pilot replacement exceeds the text limit",
            ));
        }
        if current.text == text {
            return self.read();
        }

        let commit = match self
            .session
            .propose(&current.basis, 0, current.total_len, text)
        {
            Ok(commit) => commit,
            Err(error) => {
                if matches!(&error, Refusal::Echo(_)) {
                    self.stopped = true;
                }
                return Err(js_error(error.kind()));
            }
        };
        let reading = self.read().and_then(|reading| {
            if reading.text != text
                || reading.commit_id.as_deref() != Some(&commit.receipt.commit_id)
            {
                return Err(JsError::new("Echo commit and complete readback disagree"));
            }
            Ok(reading)
        });
        if reading.is_err() {
            self.stopped = true;
        }
        reading
    }
}

impl PilotDraft {
    fn basis_token(&self, basis: &Basis) -> String {
        format!(
            "{}:{}:{}",
            self.session_id, basis.worldline_tick, basis.digest
        )
    }
}
