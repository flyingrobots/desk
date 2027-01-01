//! Canonical Desk validators aligned with `rust/bin/std-files.rs` and
//! `src/pure-tool-protocol.ts`, plus strict canonical CBOR and `-0` rejection.

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1};

use crate::error::{AtomError, ValidationError};

/// Validated Desk project name (`^[a-z][a-z0-9-]{0,31}$`, matching `TOOL_NAME`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectName(String);

impl ProjectName {
    /// Maximum byte length permitted by `src/pure-tool-protocol.ts` `TOOL_NAME`.
    pub const MAX_BYTES: usize = 32;

    /// Parses and validates a Desk project name (`^[a-z][a-z0-9-]{0,31}$`).
    ///
    /// # Errors
    ///
    /// Returns [`ValidationError::InvalidProjectName`] when the name violates `TOOL_NAME`.
    pub fn parse(raw: &str) -> Result<Self, ValidationError> {
        let bytes = raw.as_bytes();
        let Some((&first, rest)) = bytes.split_first() else {
            return Err(ValidationError::InvalidProjectName {
                reason: "project name must not be empty",
            });
        };
        if bytes.len() > Self::MAX_BYTES {
            return Err(ValidationError::InvalidProjectName {
                reason: "project name exceeds 32 bytes",
            });
        }
        if !first.is_ascii_lowercase() {
            return Err(ValidationError::InvalidProjectName {
                reason: "project name must start with an ASCII lowercase letter",
            });
        }
        if !rest
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
        {
            return Err(ValidationError::InvalidProjectName {
                reason: "project name may contain only ASCII lowercase letters, digits, and hyphens",
            });
        }
        Ok(Self(raw.to_owned()))
    }

    /// Borrows the canonical project name string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Validated canonical Desk virtual path (aligned with `rust/bin/std-files.rs`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VirtualPath(String);

impl VirtualPath {
    /// Maximum UTF-8 byte length permitted by `rust/bin/std-files.rs`.
    pub const MAX_BYTES: usize = 240;

    /// Parses and validates a canonical project virtual path.
    ///
    /// Rejects empty paths, paths over `240` UTF-8 bytes, backslashes, colons, all Unicode
    /// control characters (C0, DEL, and C1), and any `'/'`-separated segment equal to `""`,
    /// `"."`, or `".."`. Valid filenames prefixed with `..` (such as `..notes.txt`) are accepted.
    ///
    /// # Errors
    ///
    /// Returns [`ValidationError::InvalidVirtualPath`] when the path violates `std-files` rules.
    pub fn parse(raw: &str) -> Result<Self, ValidationError> {
        if raw.is_empty() {
            return Err(ValidationError::InvalidVirtualPath {
                reason: "path must not be empty",
            });
        }
        if raw.len() > Self::MAX_BYTES {
            return Err(ValidationError::InvalidVirtualPath {
                reason: "path exceeds 240 UTF-8 bytes",
            });
        }
        if raw.contains(['\\', ':']) {
            return Err(ValidationError::InvalidVirtualPath {
                reason: "path must not contain backslashes or colons",
            });
        }
        if raw.chars().any(char::is_control) {
            return Err(ValidationError::InvalidVirtualPath {
                reason: "path must not contain control characters",
            });
        }
        if raw
            .split('/')
            .any(|segment| matches!(segment, "" | "." | ".."))
        {
            return Err(ValidationError::InvalidVirtualPath {
                reason: "path contains an empty or dot traversal segment",
            });
        }
        Ok(Self(raw.to_owned()))
    }

    /// Borrows the canonical virtual path string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Validated canonical RFC 6838 `type/subtype` media type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MediaType(String);

impl MediaType {
    /// Maximum length per RFC 6838 type or subtype segment.
    pub const MAX_SEGMENT_BYTES: usize = 64;

    /// Parses and validates a canonical lowercase `type/subtype` media type (without parameters).
    ///
    /// # Errors
    ///
    /// Returns [`ValidationError::InvalidMediaType`] when the media type is malformed.
    pub fn parse(raw: &str) -> Result<Self, ValidationError> {
        let Some((ty, subtype)) = raw.split_once('/') else {
            return Err(ValidationError::InvalidMediaType {
                reason: "media type must have type/subtype form",
            });
        };
        if subtype.contains('/') {
            return Err(ValidationError::InvalidMediaType {
                reason: "media type must contain exactly one slash",
            });
        }
        if !is_valid_media_segment(ty) || !is_valid_media_segment(subtype) {
            return Err(ValidationError::InvalidMediaType {
                reason: "media type segments must be lowercase RFC 6838 restricted names",
            });
        }
        Ok(Self(raw.to_owned()))
    }

    /// Returns the canonical fallback `application/octet-stream` media type.
    #[must_use]
    pub fn octet_stream() -> Self {
        Self("application/octet-stream".to_owned())
    }

    /// Borrows the canonical media type string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_valid_media_segment(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    let Some((&first, rest)) = bytes.split_first() else {
        return false;
    };
    if bytes.len() > MediaType::MAX_SEGMENT_BYTES {
        return false;
    }
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    rest.iter().all(|byte| {
        byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(
                byte,
                b'!' | b'#' | b'$' | b'&' | b'^' | b'_' | b'.' | b'+' | b'-'
            )
    })
}

/// Validated Desk actor identifier.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActorId(String);

impl ActorId {
    /// Maximum UTF-8 byte length for an actor identifier.
    pub const MAX_BYTES: usize = 64;

    /// Parses and validates an actor identifier.
    ///
    /// # Errors
    ///
    /// Returns [`ValidationError::InvalidActorId`] when the identifier is empty, overlong,
    /// contains control characters, or has leading/trailing whitespace.
    pub fn parse(raw: &str) -> Result<Self, ValidationError> {
        if raw.is_empty() {
            return Err(ValidationError::InvalidActorId {
                reason: "actor id must not be empty",
            });
        }
        if raw.len() > Self::MAX_BYTES {
            return Err(ValidationError::InvalidActorId {
                reason: "actor id exceeds 64 UTF-8 bytes",
            });
        }
        if raw.trim() != raw {
            return Err(ValidationError::InvalidActorId {
                reason: "actor id must not have leading or trailing whitespace",
            });
        }
        if raw.chars().any(char::is_control) {
            return Err(ValidationError::InvalidActorId {
                reason: "actor id must not contain control characters",
            });
        }
        Ok(Self(raw.to_owned()))
    }

    /// Borrows the canonical actor identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Parses a canonical non-negative integer token, explicitly rejecting `-0` and `-0.0`.
///
/// # Errors
///
/// Returns [`ValidationError::NegativeZeroRejected`] for `-0`, `-0.0`, negative values, or
/// non-canonical integer text.
pub fn parse_non_negative_u64_strict(raw: &str) -> Result<u64, ValidationError> {
    if raw.is_empty() || raw.starts_with('-') {
        return Err(ValidationError::NegativeZeroRejected);
    }
    if raw.len() > 1 && raw.starts_with('0') {
        return Err(ValidationError::NegativeZeroRejected);
    }
    if !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ValidationError::NegativeZeroRejected);
    }
    raw.parse::<u64>()
        .map_err(|_| ValidationError::NegativeZeroRejected)
}

/// Decodes and authenticates canonical `edict.canonical-cbor/v1` bytes, rejecting malformed CBOR,
/// non-canonical encodings, trailing data, duplicate keys, and floating-point values including `-0.0`.
///
/// # Errors
///
/// Returns [`AtomError::CanonicalCbor`] if the input fails canonical CBOR validation.
pub fn decode_strict_canonical_cbor(bytes: &[u8]) -> Result<CanonicalValueV1, AtomError> {
    Ok(decode_canonical_cbor_v1(bytes)?)
}
