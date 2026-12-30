//! Canonical relative virtual-path validation aligned with `rust/bin/std-files.rs`.
#![deny(clippy::arithmetic_side_effects)]

use std::fmt;

use crate::VirtualPathError;

/// Maximum UTF-8 byte length permitted for a virtual path (and any component),
/// matching `rust/bin/std-files.rs`.
pub const MAX_VIRTUAL_PATH_BYTES: usize = 240;

/// A validated relative virtual path safe for per-component `openat` traversal.
///
/// Rules match `rust/bin/std-files.rs`:
/// - non-empty and at most [`MAX_VIRTUAL_PATH_BYTES`] UTF-8 bytes;
/// - no `\` or `:` characters;
/// - no C0, DEL, or C1 Unicode control characters (`char::is_control`);
/// - no empty segments (rejecting leading `/`, trailing `/`, and `//`);
/// - no `.` or `..` traversal segments (while allowing `..`-prefixed filenames
///   such as `..notes.txt`).
///
/// ```
/// use desk_host_confinement::{VirtualPath, VirtualPathError};
///
/// let ok = VirtualPath::parse("notes/..notes.txt").expect("valid filename");
/// assert_eq!(ok.as_str(), "notes/..notes.txt");
/// assert_eq!(
///     VirtualPath::parse("../escape.txt"),
///     Err(VirtualPathError::RelativeTraversalSegment)
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VirtualPath(String);

impl VirtualPath {
    /// Parses and validates a relative virtual path.
    ///
    /// # Errors
    ///
    /// Returns [`VirtualPathError`] if the path is empty, exceeds [`MAX_VIRTUAL_PATH_BYTES`],
    /// contains `\`, `:`, or any Unicode C0/C1 control character, has an empty segment, or
    /// contains a `.` or `..` traversal segment.
    pub fn parse(raw: &str) -> Result<Self, VirtualPathError> {
        if raw.is_empty() {
            return Err(VirtualPathError::Empty);
        }
        if raw.len() > MAX_VIRTUAL_PATH_BYTES {
            return Err(VirtualPathError::TooLong {
                len: raw.len(),
                max: MAX_VIRTUAL_PATH_BYTES,
            });
        }
        for ch in raw.chars() {
            if ch.is_control() {
                return Err(VirtualPathError::ControlCharacter {
                    code_point: u32::from(ch),
                });
            }
            if matches!(ch, '\\' | ':') {
                return Err(VirtualPathError::ForbiddenCharacter { ch });
            }
        }
        for segment in raw.split('/') {
            if segment.is_empty() {
                return Err(VirtualPathError::EmptySegment);
            }
            if matches!(segment, "." | "..") {
                return Err(VirtualPathError::RelativeTraversalSegment);
            }
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the validated canonical virtual path string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Iterates over the validated path components from outermost directory to leaf filename.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// Splits the path into its optional parent prefix and final leaf filename.
    #[cfg(unix)]
    pub(crate) fn split_parent_and_leaf(&self) -> (Option<&str>, &str) {
        match self.0.rsplit_once('/') {
            Some((parent, leaf)) => (Some(parent), leaf),
            None => (None, self.0.as_str()),
        }
    }
}

impl AsRef<str> for VirtualPath {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for VirtualPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
