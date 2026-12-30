//! Descriptor-walked, fail-closed host file read confinement for Desk's Rust host.
//!
//! This crate opens authorized host roots once as directory descriptors and traverses
//! validated relative virtual paths one component at a time with `openat`, `O_NOFOLLOW`,
//! `O_CLOEXEC`, and `O_NONBLOCK`, eliminating string-path re-resolution and ancestor
//! directory symlink-swap TOCTOU races.
#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::print_stdout, clippy::print_stderr, clippy::exit)]

#[cfg(unix)]
mod bounded_read;
mod error;
mod limits;
#[cfg(unix)]
mod unix_confined;
mod virtual_path;

pub use error::{ConfinementError, NonRegularFileKind, RootOpenError, VirtualPathError};
pub use limits::{ByteLimit, ConfinedFile, ConfinedFileMetadata, RootPresence, RootSpec};
#[cfg(unix)]
pub use unix_confined::{ConfinedRootSet, read_confined_file};
pub use virtual_path::{MAX_VIRTUAL_PATH_BYTES, VirtualPath};
