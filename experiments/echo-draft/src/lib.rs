//! Opt-in Desk adapter around Echo's pinned trusted text host.
#![forbid(unsafe_code)]

mod inspection;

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

struct LocalDraft {
    text: String,
    revision: u64,
}

#[wasm_bindgen]
pub struct PilotDraft {
    session: EditSession,
    session_id: u64,
    attempts: u32,
    local_draft: Option<LocalDraft>,
    stopped: bool,
    // A successful commit can lose its host acknowledgement. Retain the
    // preimage for inspection without accepting source text from the host.
    inspection_source: Option<View>,
}

/// Read-only capability for one frozen source. It has no draft or room write port.
#[wasm_bindgen]
pub struct PilotInspection(inspection::Inspection);

#[wasm_bindgen]
impl PilotInspection {
    /// Admit an inspection command and return its verified projection.
    ///
    /// # Errors
    ///
    /// Returns an error if the inspection graph cannot verify the transition.
    pub fn inspect(&mut self, command: &str) -> Result<Option<String>, JsError> {
        self.0.inspect(command).map_err(js_error)
    }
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
            local_draft: None,
            stopped: false,
            inspection_source: None,
        })
    }

    /// Open an independent inspection graph at a verified draft cut.
    ///
    /// # Errors
    ///
    /// Returns an error for unreadable source atoms or graph initialization failure.
    #[wasm_bindgen(js_name = openInspection)]
    pub fn open_inspection(&self, basis: &str) -> Result<Option<PilotInspection>, JsError> {
        let current;
        let source = match &self.inspection_source {
            Some(view) if self.basis_token(&view.basis) == basis => view,
            _ => {
                current = read_complete(&self.session)?;
                if self.basis_token(&current.basis) != basis {
                    return Ok(None);
                }
                &current
            }
        };
        let graph =
            inspection::Inspection::new(basis, draft_text(&source.text)?).map_err(js_error)?;
        Ok(Some(PilotInspection(graph)))
    }

    #[wasm_bindgen(js_name = submitPrompt)]
    pub fn submit_prompt(
        &mut self,
        basis: &str,
        text: &str,
        clear_draft: bool,
    ) -> Result<Option<PilotReading>, JsError> {
        let observed = self.read()?;
        if observed.basis != basis {
            return Err(stale_basis());
        }
        if text.trim().is_empty()
            || text.len() > MAX_TEXT_BYTES
            || self.local_draft.is_some()
            || self.attempts >= ATTEMPT_LIMIT
        {
            return Ok(None);
        }
        // Echo's pinned text host has one atom. Bind the actual submission
        // and remaining editor text in one rewrite, even for repeated sends.
        let current = read_complete(&self.session)?;
        let draft = if clear_draft { "" } else { &observed.text };
        let atom = format!(
            "\0prompt.submit:{}:{}:{text}{draft}",
            current.basis.worldline_tick,
            text.len()
        );
        if atom.len() > MAX_TEXT_BYTES {
            return Ok(None);
        }
        self.commit(current, &atom).map(Some)
    }

    pub fn read(&self) -> Result<PilotReading, JsError> {
        if self.stopped {
            return Err(JsError::new(
                "Echo pilot stopped with an unresolved outcome",
            ));
        }
        if let Some(local) = &self.local_draft {
            return Ok(PilotReading {
                basis: local_basis(self.session_id, local.revision),
                text: local.text.clone(),
                revision: local.revision,
                commit_id: None,
            });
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
            text: draft_text(&view.text)?.to_owned(),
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
        if self.stopped {
            return Err(JsError::new("Echo pilot cannot accept another edit"));
        }
        if let Some(local) = &mut self.local_draft {
            if local_basis(self.session_id, local.revision) != basis {
                return Err(stale_basis());
            }
            if local.text != text {
                local.revision = next_local_revision(local.revision)?;
                local.text = text.to_owned();
            }
            return self.read();
        }

        let current = read_complete(&self.session)?;
        if self.basis_token(&current.basis) != basis {
            return Err(stale_basis());
        }
        if draft_text(&current.text)? == text {
            return self.read();
        }
        // Escape the reserved prefix so user text cannot pose as a submission.
        let escaped;
        let atom = if text.starts_with('\0') {
            escaped = format!("\0{text}");
            &escaped
        } else {
            text
        };
        if atom.len() > MAX_TEXT_BYTES || self.attempts >= ATTEMPT_LIMIT {
            // Echo's experiment is bounded. Keep accepting edits in Desk's Rust session
            // after that boundary without creating or claiming additional Echo ticks.
            let revision = u64::try_from(self.session.history().len()).map_err(js_error)?;
            self.local_draft = Some(LocalDraft {
                text: text.to_owned(),
                revision: next_local_revision(revision)?,
            });
            return self.read();
        }
        self.commit(current, atom)
    }
}

impl PilotDraft {
    fn commit(&mut self, current: View, atom: &str) -> Result<PilotReading, JsError> {
        self.attempts += 1;

        let proposal = self
            .session
            .propose(&current.basis, 0, current.total_len, atom);
        self.inspection_source = Some(current);
        let commit = match proposal {
            Ok(commit) => commit,
            Err(error) => {
                if matches!(&error, Refusal::Echo(_)) {
                    self.stopped = true;
                }
                return Err(js_error(error.kind()));
            }
        };
        let reading = self.read().and_then(|reading| {
            if read_complete(&self.session)?.text != atom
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

    fn basis_token(&self, basis: &Basis) -> String {
        format!(
            "{}:{}:{}",
            self.session_id, basis.worldline_tick, basis.digest
        )
    }
}

fn stale_basis() -> JsError {
    JsError::new("Echo pilot refused a stale or foreign draft basis")
}

fn next_local_revision(revision: u64) -> Result<u64, JsError> {
    revision
        .checked_add(1)
        .ok_or_else(|| JsError::new("Desk draft revision is exhausted"))
}

fn local_basis(session_id: u64, revision: u64) -> String {
    format!("{session_id}:local:{revision}")
}

// Length in UTF-8 bytes keeps every delimiter legal inside either text.
fn draft_text(atom: &str) -> Result<&str, JsError> {
    let Some(frame) = atom.strip_prefix("\0prompt.submit:") else {
        return Ok(atom.strip_prefix('\0').unwrap_or(atom));
    };
    let invalid = || JsError::new("invalid Echo submission frame");
    let (_, payload) = frame.split_once(':').ok_or_else(invalid)?;
    let (len, body) = payload.split_once(':').ok_or_else(invalid)?;
    let offset = len.parse::<usize>().map_err(|_| invalid())?;
    body.get(offset..).ok_or_else(invalid)
}
