//! Value types for root capability specifications, read ceilings, and read results.

use std::path::PathBuf;

use crate::VirtualPath;

/// Maximum number of bytes allowed when reading a confined host file.
///
/// This crate imposes no built-in default or maximum ceiling; callers own and must pin the
/// byte ceiling appropriate to their host contract.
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

/// Whether a configured host root must exist when opened by `ConfinedRootSet::open` (Unix only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootPresence {
    /// The root must exist and be an accessible directory; missing roots fail closed.
    Required,
    /// Any root whose open returns `ENOENT` — including an absent directory, a dangling symlink,
    /// or an empty path (`""`) — is skipped without failing or breaking other valid roots.
    Optional,
}

/// Configuration for a single authorized host root directory.
///
/// # Trust boundary
///
/// `RootSpec` paths must come from trusted host configuration, not untrusted input. On Unix,
/// `ConfinedRootSet::open` opens each configured root once without `O_NOFOLLOW` (following
/// symlinks along or at the root path and resolving relative paths against the process current
/// working directory) and pins the resulting directory inode for the lifetime of the set.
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
///
/// `fstat` checks (`RegularFile`, `nlink == 1`, `dev`, `ino`) are captured point-in-time before
/// reading rather than snapshot-isolated against concurrent local writers. [`Self::len`] records
/// the exact number of bytes actually read into [`ConfinedFile::bytes`] (bounded by the caller's
/// [`ByteLimit`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfinedFileMetadata {
    /// Verified byte length actually read from the descriptor (matches `bytes.len()`).
    pub len: u64,
    /// Device identifier reported by `fstat` (negative `st_dev` values on signed-`dev_t`
    /// platforms fall back to `0`).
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
