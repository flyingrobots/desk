//! Descriptor-walked, fail-closed host file read confinement for Desk's Rust host.
//!
//! This crate opens trusted host roots once as directory descriptors and traverses
//! validated relative virtual paths one component at a time with `openat`, `O_NOFOLLOW`,
//! `O_CLOEXEC`, `O_NONBLOCK`, and `O_NOCTTY`, eliminating string-path re-resolution and
//! ancestor directory symlink-swap TOCTOU races.
//!
//! # Trust boundary
//!
//! Configured [`RootSpec`] paths must come from trusted host configuration, not untrusted
//! input: on Unix, `ConfinedRootSet::open` opens each configured root once without
//! `O_NOFOLLOW` (following symlinks along or at the root path and resolving relative paths
//! against the process current working directory), then enforces `O_NOFOLLOW` strictly on
//! every [`VirtualPath`] component traversed within each pinned root descriptor.
//!
//! # Platform support
//!
//! The descriptor-backed confinement runtime (`ConfinedRootSet` and `read_confined_file`) is
//! compiled only on Unix targets (`#[cfg(unix)]`). Pure value and error types
//! ([`VirtualPath`], [`ByteLimit`], [`RootSpec`], [`RootPresence`], [`ConfinedFile`],
//! [`ConfinedFileMetadata`], and the error enums) compile on all targets, including
//! `wasm32-unknown-unknown`.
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
