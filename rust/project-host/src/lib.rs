//! Authoritative Echo worldline host for Desk Projects (`flyingrobots/desk#160`).
//!
//! Wraps Echo's `warp_core::TrustedRuntimeHost` with `TrustedRuntimeWalConfig::filesystem` and
//! `desk-project-warp`'s pinned `echo.warp@1` / `echo.warp.atom@1` graph schema so Desk Projects
//! persist and verify agent WARP attachments exclusively through Echo's authoritative WAL with
//! zero standalone `warp-receipts.jsonl` sidecar.
//!
//! ```
//! use desk_project_host::{HostError, ProjectHostSession, ProjectLifecycleState};
//! use desk_project_warp::ProjectName;
//!
//! let dir = std::env::temp_dir().join(format!(
//!     "desk-project-host-doctest-{}",
//!     std::process::id()
//! ));
//! let _ = std::fs::remove_dir_all(&dir);
//! let mut session = ProjectHostSession::new(dir.clone(), ProjectName::parse("desk").unwrap());
//! assert!(matches!(session.projection(), Err(HostError::NotReady)));
//! let head = session.open().unwrap();
//! assert_eq!(head.worldline_tick, 0);
//! assert!(matches!(session.lifecycle_state(), ProjectLifecycleState::Ready(_)));
//! session.close();
//! let _ = std::fs::remove_dir_all(&dir);
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::print_stdout, clippy::print_stderr, clippy::exit)]

mod contract;
pub mod error;
pub mod projection;
pub mod protocol;
pub mod session;

pub use error::{HostError, HostRefusal};
pub use projection::{
    AttachmentRecord, CommittedEchoAttachment, ProjectLifecycleState, ProjectProjection,
    ProjectTickRecord, VerifiedHead,
};
pub use protocol::{MAX_IPC_LINE_BYTES, handle_ipc_line};
pub use session::{ECHO_WAL_DIR_NAME, ProjectHostSession};
