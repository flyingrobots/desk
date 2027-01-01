//! Typed errors for virtual path validation, root capability opening, and confined reads.

use std::{error::Error, fmt, io};

use crate::ByteLimit;

/// Failure returned when parsing or validating a canonical relative virtual path.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum VirtualPathError {
    /// The supplied path was empty.
    Empty,
    /// The full UTF-8 path exceeded [`crate::MAX_VIRTUAL_PATH_BYTES`].
    TooLong {
        /// Observed UTF-8 byte length.
        len: usize,
        /// Maximum permitted UTF-8 byte length.
        max: usize,
    },
    /// The path contained a forbidden separator or drive delimiter (`\` or `:`).
    ForbiddenCharacter {
        /// The offending character.
        ch: char,
    },
    /// The path contained a C0 or C1 Unicode control character (including NUL).
    ControlCharacter {
        /// Scalar value of the offending control character.
        code_point: u32,
    },
    /// The path contained a leading, trailing, or repeated `/` producing an empty segment.
    EmptySegment,
    /// The path contained a `.` or `..` traversal segment.
    RelativeTraversalSegment,
}

impl fmt::Display for VirtualPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("virtual path must not be empty"),
            Self::TooLong { len, max } => {
                write!(f, "virtual path length {len} exceeds maximum {max} bytes")
            }
            Self::ForbiddenCharacter { ch } => {
                write!(f, "virtual path contains forbidden character '{ch}'")
            }
            Self::ControlCharacter { code_point } => {
                write!(
                    f,
                    "virtual path contains control character U+{code_point:04X}"
                )
            }
            Self::EmptySegment => f.write_str("virtual path contains an empty segment"),
            Self::RelativeTraversalSegment => {
                f.write_str("virtual path contains a '.' or '..' traversal segment")
            }
        }
    }
}

impl Error for VirtualPathError {}

/// Failure returned when opening an authorized host root capability directory.
#[derive(Debug)]
#[non_exhaustive]
pub enum RootOpenError {
    /// A required root directory does not exist.
    NotFound {
        /// Zero-based index of the root specification in the input sequence.
        root_index: usize,
    },
    /// A configured root path exists but is not a directory.
    NotDirectory {
        /// Zero-based index of the root specification in the input sequence.
        root_index: usize,
    },
    /// Opening a configured root directory was denied by OS permissions.
    PermissionDenied {
        /// Zero-based index of the root specification in the input sequence.
        root_index: usize,
    },
    /// An unexpected OS error occurred while opening a configured root directory.
    Io {
        /// Zero-based index of the root specification in the input sequence.
        root_index: usize,
        /// Underlying OS I/O error.
        source: io::Error,
    },
}

impl fmt::Display for RootOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { root_index } => {
                write!(f, "required root {root_index} does not exist")
            }
            Self::NotDirectory { root_index } => {
                write!(f, "configured root {root_index} is not a directory")
            }
            Self::PermissionDenied { root_index } => {
                write!(f, "permission denied opening configured root {root_index}")
            }
            Self::Io { root_index, source } => {
                write!(
                    f,
                    "i/o error opening configured root {root_index}: {source}"
                )
            }
        }
    }
}

impl Error for RootOpenError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::NotFound { .. } | Self::NotDirectory { .. } | Self::PermissionDenied { .. } => {
                None
            }
        }
    }
}

/// Classification of a rejected non-regular file observed by `fstat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NonRegularFileKind {
    /// Directory node.
    Directory,
    /// FIFO / named pipe.
    Fifo,
    /// Symbolic link.
    Symlink,
    /// Character device node.
    CharacterDevice,
    /// Block device node.
    BlockDevice,
    /// Unix domain socket.
    Socket,
    /// Any other non-regular file type.
    Other,
}

impl fmt::Display for NonRegularFileKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Directory => f.write_str("directory"),
            Self::Fifo => f.write_str("fifo"),
            Self::Symlink => f.write_str("symlink"),
            Self::CharacterDevice => f.write_str("character device"),
            Self::BlockDevice => f.write_str("block device"),
            Self::Socket => f.write_str("socket"),
            Self::Other => f.write_str("non-regular file"),
        }
    }
}

/// Failure returned when reading a file through a confined host root set.
#[derive(Debug)]
#[non_exhaustive]
pub enum ConfinementError {
    /// The requested virtual path failed validation before any descriptor traversal.
    InvalidVirtualPath(VirtualPathError),
    /// The root capability set has zero authorized open roots (fail-closed).
    NoAuthorizedRoots,
    /// No authorized root contained an entry at the requested virtual path.
    NotFound {
        /// Canonical virtual path requested.
        path: String,
    },
    /// Traversal encountered a symbolic link at an intermediate directory or leaf component.
    SymlinkRejected {
        /// Canonical virtual path requested.
        path: String,
        /// Offending component name.
        component: String,
    },
    /// An intermediate path component existed but was not a directory.
    NotDirectoryComponent {
        /// Canonical virtual path requested.
        path: String,
        /// Offending intermediate component name.
        component: String,
    },
    /// The opened leaf descriptor was not a regular file (for example, a FIFO or directory).
    NotRegularFile {
        /// Canonical virtual path requested.
        path: String,
        /// Observed non-regular file kind.
        kind: NonRegularFileKind,
    },
    /// The opened regular file had `st_nlink != 1` (hard link or unlinked inode).
    HardLinkRejected {
        /// Canonical virtual path requested.
        path: String,
        /// Observed hard-link count from `fstat`.
        nlink: u64,
    },
    /// The file size or streamed byte count exceeded the configured byte ceiling.
    SizeLimitExceeded {
        /// Canonical virtual path requested.
        path: String,
        /// Configured byte ceiling.
        limit: ByteLimit,
        /// Observed size or lower bound (`limit + 1`) that triggered rejection.
        observed: u64,
    },
    /// The OS denied permission while traversing or opening the file.
    PermissionDenied {
        /// Canonical virtual path requested.
        path: String,
    },
    /// A non-blocking read would have blocked instead of completing immediately.
    WouldBlock {
        /// Canonical virtual path requested.
        path: String,
    },
    /// An unexpected OS I/O error occurred during traversal, `fstat`, or reading.
    Io {
        /// Canonical virtual path requested.
        path: String,
        /// Underlying OS I/O error.
        source: io::Error,
    },
}

impl From<VirtualPathError> for ConfinementError {
    fn from(value: VirtualPathError) -> Self {
        Self::InvalidVirtualPath(value)
    }
}

impl fmt::Display for ConfinementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVirtualPath(err) => write!(f, "invalid virtual path: {err}"),
            Self::NoAuthorizedRoots => f.write_str("no authorized host roots configured"),
            Self::NotFound { path } => write!(f, "confined file not found: {path}"),
            Self::SymlinkRejected { path, component } => {
                write!(
                    f,
                    "symbolic link rejected at component '{component}' in '{path}'"
                )
            }
            Self::NotDirectoryComponent { path, component } => {
                write!(
                    f,
                    "intermediate component '{component}' in '{path}' is not a directory"
                )
            }
            Self::NotRegularFile { path, kind } => {
                write!(f, "non-regular file ({kind}) rejected at '{path}'")
            }
            Self::HardLinkRejected { path, nlink } => {
                write!(
                    f,
                    "hard-linked file rejected at '{path}' (observed nlink={nlink}, required 1)"
                )
            }
            Self::SizeLimitExceeded {
                path,
                limit,
                observed,
            } => {
                write!(
                    f,
                    "file '{path}' exceeds byte limit {} (observed at least {observed} bytes)",
                    limit.as_usize()
                )
            }
            Self::PermissionDenied { path } => {
                write!(f, "permission denied reading confined file '{path}'")
            }
            Self::WouldBlock { path } => {
                write!(f, "non-blocking read would block on '{path}'")
            }
            Self::Io { path, source } => {
                write!(f, "i/o error reading confined file '{path}': {source}")
            }
        }
    }
}

impl Error for ConfinementError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidVirtualPath(err) => Some(err),
            Self::Io { source, .. } => Some(source),
            Self::NoAuthorizedRoots
            | Self::NotFound { .. }
            | Self::SymlinkRejected { .. }
            | Self::NotDirectoryComponent { .. }
            | Self::NotRegularFile { .. }
            | Self::HardLinkRejected { .. }
            | Self::SizeLimitExceeded { .. }
            | Self::PermissionDenied { .. }
            | Self::WouldBlock { .. } => None,
        }
    }
}
