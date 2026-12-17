//! Desk's application state and transitions.
#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::print_stdout, clippy::print_stderr, clippy::exit)]

#[cfg(target_arch = "wasm32")]
mod wasm;

/// Application state owned by a single Desk instance.
///
/// ```
/// use desk_core::Desk;
///
/// let mut desk = Desk::default();
/// assert_eq!(desk.draft(), "");
/// desk.replace_draft(String::from("Café 🌱"));
/// assert_eq!(desk.draft(), "Café 🌱");
/// desk.replace_draft(String::new());
/// assert_eq!(desk.draft(), "");
/// ```
#[derive(Default)]
pub struct Desk {
    draft: String,
}

impl Desk {
    /// Borrows the current workspace draft.
    pub fn draft(&self) -> &str {
        &self.draft
    }

    /// Replaces the workspace draft, taking ownership of the supplied text.
    pub fn replace_draft(&mut self, draft: String) {
        self.draft = draft;
    }
}
