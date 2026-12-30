//! Value types for root capability specifications, read ceilings, and read results.

use std::path::PathBuf;

use crate::VirtualPath;

/// Maximum number of bytes allowed when reading a confined host file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteLimit(usize);

impl ByteLimit {
    /// Creates a new byte ceiling for confined file reads.
    pub const fn new(max_bytes: usize) -> Self {
        Self(max_bytes)
    }

    /// Returns the configured byte ceiling as a `usize`.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Whether a configured host root must exist when opening a [`crate::ConfinedRootSet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootPresence {
    /// The root must exist and be an accessible directory; missing roots fail closed.
    Required,
    /// A missing root (`ENOENT`) is skipped without failing or breaking other valid roots.
    Optional,
}

/// Configuration for a single authorized host root directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootSpec {
    path: PathBuf,
    presence: RootPresence,
}

impl RootSpec {
    /// Declares a required host root directory.
    pub fn required(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            presence: RootPresence::Required,
        }
    }

    /// Declares an optional host root directory that may be absent (`ENOENT`).
    pub fn optional(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            presence: RootPresence::Optional,
        }
    }

    /// Returns the configured host root path.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Returns whether the root is required or optional.
    pub const fn presence(&self) -> RootPresence {
        self.presence
    }
}

/// Descriptor-verified metadata captured from `fstat` on the opened confined file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfinedFileMetadata {
    /// Verified byte length read from the descriptor.
    pub len: u64,
    /// Device identifier reported by `fstat`.
    pub dev: u64,
    /// Inode number reported by `fstat`.
    pub ino: u64,
    /// Hard-link count verified by `fstat` (always `1` for admitted files).
    pub nlink: u64,
}

/// Result of reading a verified regular file from an authorized confined root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfinedFile {
    /// Zero-based index of the [`RootSpec`] that satisfied the read.
    pub root_index: usize,
    /// Validated canonical virtual path that was traversed.
    pub path: VirtualPath,
    /// Exact file contents bounded by the requested [`ByteLimit`].
    pub bytes: Vec<u8>,
    /// Descriptor-verified metadata from `fstat`.
    pub metadata: ConfinedFileMetadata,
}
