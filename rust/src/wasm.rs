//! Maps the Desk state machine onto the generated JavaScript API.

use wasm_bindgen::prelude::*;

use crate::Desk;

/// An independently owned Desk instance for a JavaScript host.
#[wasm_bindgen]
pub struct DeskCore {
    desk: Desk,
}

#[wasm_bindgen]
impl DeskCore {
    /// Starts a Desk instance with an empty draft.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            desk: Desk::default(),
        }
    }

    /// Applies a draft replacement to this instance.
    #[wasm_bindgen(js_name = replaceDraft)]
    pub fn replace_draft(&mut self, text: String) {
        self.desk.replace_draft(text);
    }

    /// Returns the authoritative draft as a JavaScript string.
    pub fn snapshot(&self) -> String {
        self.desk.draft().to_owned()
    }
}

impl Default for DeskCore {
    fn default() -> Self {
        Self::new()
    }
}
