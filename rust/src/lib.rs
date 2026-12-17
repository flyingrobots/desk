//! Desk's application state and transitions.
#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::print_stdout, clippy::print_stderr, clippy::exit)]

use std::collections::VecDeque;

#[cfg(target_arch = "wasm32")]
mod wasm;

/// A request to change application state.
pub enum Command {
    /// Replaces the workspace draft.
    ReplaceDraft(String),
}

/// An authoritative draft state published by Desk.
#[derive(Debug, Eq, PartialEq)]
pub struct DraftChanged {
    /// Current draft text.
    pub text: String,
    /// Monotonically increasing revision, starting at zero.
    pub revision: u64,
}

/// Application state and outgoing events owned by one Desk instance.
///
/// ```
/// use desk_core::{Command, Desk, DraftChanged};
/// let mut desk = Desk::default();
/// assert_eq!(desk.next_event(), Some(DraftChanged { text: String::new(), revision: 0 }));
/// assert!(desk.dispatch(Command::ReplaceDraft(String::from("Café 🌱"))));
/// assert!(desk.dispatch(Command::ReplaceDraft(String::new())));
/// assert_eq!(desk.next_event(), Some(DraftChanged { text: String::from("Café 🌱"), revision: 1 }));
/// assert_eq!(desk.next_event(), Some(DraftChanged { text: String::new(), revision: 2 }));
/// assert!(desk.next_event().is_none());
/// ```
pub struct Desk {
    draft: String,
    revision: u64,
    events: VecDeque<DraftChanged>,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            draft: String::new(),
            revision: 0,
            events: VecDeque::from([DraftChanged {
                text: String::new(),
                revision: 0,
            }]),
        }
    }
}

impl Desk {
    /// Applies a command and queues its event. Returns false if revision space is exhausted.
    pub fn dispatch(&mut self, command: Command) -> bool {
        match command {
            Command::ReplaceDraft(text) => self.replace_draft(text),
        }
    }

    /// Takes the oldest queued draft event.
    pub fn next_event(&mut self) -> Option<DraftChanged> {
        self.events.pop_front()
    }

    fn replace_draft(&mut self, text: String) -> bool {
        if self.draft == text {
            return true;
        }

        let Some(revision) = self.revision.checked_add(1) else {
            return false;
        };
        self.draft.clone_from(&text);
        self.revision = revision;
        self.events.push_back(DraftChanged { text, revision });
        true
    }
}
