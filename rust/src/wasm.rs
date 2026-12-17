//! Maps Desk commands and events onto the generated JavaScript API.

use wasm_bindgen::prelude::*;

use crate::{Command, Desk, DraftChanged};

/// An independently owned Desk instance for a JavaScript host.
#[wasm_bindgen]
pub struct DeskCore {
    desk: Desk,
}

/// A draft event crossing from Rust into JavaScript.
#[wasm_bindgen]
pub struct DraftEvent(DraftChanged);

#[wasm_bindgen]
impl DraftEvent {
    /// Returns the authoritative draft text.
    #[wasm_bindgen(getter)]
    pub fn text(&self) -> String {
        self.0.text.clone()
    }

    /// Returns the draft revision as a JavaScript `BigInt`.
    #[wasm_bindgen(getter)]
    pub fn revision(&self) -> u64 {
        self.0.revision
    }
}

#[wasm_bindgen]
impl DeskCore {
    /// Starts an instance and queues its initial draft event.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            desk: Desk::default(),
        }
    }

    /// Dispatches a draft replacement command to Rust.
    #[wasm_bindgen(js_name = dispatchReplaceDraft)]
    pub fn dispatch_replace_draft(&mut self, text: String) -> Result<(), JsError> {
        if self.desk.dispatch(Command::ReplaceDraft(text)) {
            Ok(())
        } else {
            Err(JsError::new("Desk draft revision is exhausted"))
        }
    }

    /// Sends a prompt through the Rust session and returns its accepted text.
    #[wasm_bindgen(js_name = submitPrompt)]
    pub fn submit_prompt(&mut self, text: String) -> Option<String> {
        self.desk.dispatch(Command::SubmitPrompt(text));
        self.desk.next_prompt()
    }

    /// Takes the next event, or returns undefined when the queue is empty.
    #[wasm_bindgen(js_name = nextEvent)]
    pub fn next_event(&mut self) -> Option<DraftEvent> {
        self.desk.next_event().map(DraftEvent)
    }
}

impl Default for DeskCore {
    fn default() -> Self {
        Self::new()
    }
}
