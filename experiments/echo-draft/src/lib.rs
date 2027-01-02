//! Desk's Wasm boundary for draft, inspection and project worldlines.
#![forbid(unsafe_code)]

mod draft;
mod inspection;
mod project;

use std::cell::Cell;

use draft::{Command, Disposition, Draft, View};
pub use project::ProjectSegment;
use wasm_bindgen::prelude::*;

thread_local! {
    static NEXT_SESSION: Cell<u64> = const { Cell::new(0) };
}

#[wasm_bindgen]
pub struct PilotReading {
    text: String,
    submission: Option<String>,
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

    /// Submitted text, present only when the current cut is a prompt submission.
    #[wasm_bindgen(getter)]
    pub fn submission(&self) -> Option<String> {
        self.submission.clone()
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
    session: Draft,
    session_id: u64,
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

#[wasm_bindgen]
impl PilotDraft {
    /// Open an independent version-one project journal segment.
    ///
    /// # Errors
    ///
    /// Returns an error if Echo cannot verify the initial empty atom.
    #[wasm_bindgen(js_name = projectSegment)]
    pub fn project_segment() -> Result<ProjectSegment, JsError> {
        ProjectSegment::open()
    }

    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Self, JsError> {
        let session_id = NEXT_SESSION
            .with(|next| {
                let id = next.get().checked_add(1)?;
                next.set(id);
                Some(id)
            })
            .ok_or_else(|| JsError::new("Echo pilot session space exhausted"))?;
        Ok(Self {
            session: Draft::open().map_err(js_error)?,
            session_id,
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
            Some(view) if self.basis_token(view) == basis => view,
            _ => {
                current = self.session.read().map_err(js_error)?;
                if self.basis_token(&current) != basis {
                    return Ok(None);
                }
                &current
            }
        };
        let graph = inspection::Inspection::new(basis, &source.text).map_err(js_error)?;
        Ok(Some(PilotInspection(graph)))
    }

    /// Submit a prompt against an observed cut. The graph decides whether
    /// to clear the editor and checks any address removed by routing.
    ///
    /// # Errors
    ///
    /// Returns an error for a stale basis, stopped pilot or unverified result.
    #[wasm_bindgen(js_name = submitPrompt)]
    pub fn submit_prompt(
        &mut self,
        basis: &str,
        text: &str,
        clear_draft: Option<bool>,
        omitted_prefix: Option<String>,
    ) -> Result<Option<PilotReading>, JsError> {
        let command = Command::Submit {
            prompt: text.into(),
            clear_draft,
            omitted_prefix: omitted_prefix.as_deref().map(Into::into),
        };
        match self.admit(basis, command)? {
            Disposition::Applied => self.confirm().map(Some),
            Disposition::PromptRefused => Ok(None),
            _ => Err(JsError::new("invalid prompt disposition")),
        }
    }

    pub fn read(&self) -> Result<PilotReading, JsError> {
        if self.stopped {
            return Err(JsError::new(
                "Echo pilot stopped with an unresolved outcome",
            ));
        }
        let view = self.session.read().map_err(js_error)?;
        Ok(PilotReading {
            basis: self.basis_token(&view),
            text: view.text,
            revision: view.revision,
            commit_id: view.commit_id,
            submission: view.submission,
        })
    }

    /// Reads committed evidence by zero-based history index, independently of draft readback.
    #[wasm_bindgen(js_name = tickArtifact)]
    pub fn tick_artifact(&self, index: usize) -> Result<Option<js_sys::Object>, JsValue> {
        let Some(tick) = self.session.tick(index) else {
            return Ok(None);
        };
        let artifact = js_sys::Object::new();
        for (key, value) in [
            ("posture", JsValue::from_str("committed")),
            ("commitId", JsValue::from_str(&tick.commit_id)),
            (
                "stateRootBefore",
                JsValue::from_str(&tick.state_root_before),
            ),
            ("stateRootAfter", JsValue::from_str(&tick.state_root_after)),
            (
                "worldlineTickAfter",
                JsValue::from_str(&tick.revision.to_string()),
            ),
            ("basisDigestBefore", JsValue::from_str(&tick.digest_before)),
            ("basisDigestAfter", JsValue::from_str(&tick.digest_after)),
            (
                "basisTickBefore",
                JsValue::from_str(&tick.revision_before.to_string()),
            ),
            ("startByte", JsValue::from_f64(0.0)),
            ("endByte", JsValue::from_f64(f64::from(tick.replaced_bytes))),
            (
                "insertedBytes",
                JsValue::from_f64(f64::from(tick.inserted_bytes)),
            ),
        ] {
            js_sys::Reflect::set(&artifact, &JsValue::from_str(key), &value)?;
        }
        Ok(Some(artifact))
    }

    /// An unchanged or over-budget edit returns the last verified reading.
    ///
    /// # Errors
    ///
    /// Returns an error for a stale basis, stopped pilot or unverified result.
    pub fn replace(&mut self, basis: &str, text: &str) -> Result<PilotReading, JsError> {
        match self.admit(basis, Command::Replace { text: text.into() })? {
            Disposition::Applied => self.confirm(),
            Disposition::Unchanged | Disposition::EditRefused => self.read(),
            _ => Err(JsError::new("invalid edit disposition")),
        }
    }
}

impl PilotDraft {
    fn admit(&mut self, basis: &str, command: Command) -> Result<Disposition, JsError> {
        if self.stopped {
            return Err(JsError::new("Echo pilot cannot accept another command"));
        }
        // The session tag scopes the live handle. Only its deterministic
        // tick and digest enter replay. Foreign handles supply no basis.
        let observed = basis
            .strip_prefix(&format!("{}:", self.session_id))
            .filter(|suffix| suffix.len() <= 96)
            .map(str::to_owned);
        let before = self.session.read().map_err(js_error)?;
        match self.session.admit(observed, command) {
            Ok(Disposition::Stale) => Err(stale_basis()),
            Ok(Disposition::Applied) => {
                self.inspection_source = Some(before);
                Ok(Disposition::Applied)
            }
            Ok(other) => Ok(other),
            Err(error) => {
                self.stopped = true;
                Err(js_error(error))
            }
        }
    }

    fn confirm(&mut self) -> Result<PilotReading, JsError> {
        let reading = self.read();
        if reading.is_err() {
            self.stopped = true;
        }
        reading
    }

    fn basis_token(&self, view: &View) -> String {
        format!("{}:{}", self.session_id, view.basis)
    }
}

fn stale_basis() -> JsError {
    JsError::new("Echo pilot refused a stale or foreign draft basis")
}
