//! Lossless string-transported u64 codecs and domain identifiers.

use core::fmt;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// Lossless `u64` wrapper serialized as a base-10 string across JSON boundaries
/// so JavaScript `Number` never truncates 64-bit counters, ordinals, or timestamps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct U64Str(pub u64);

impl From<u64> for U64Str {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl fmt::Display for U64Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Serialize for U64Str {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for U64Str {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct U64StrVisitor;

        impl de::Visitor<'_> for U64StrVisitor {
            type Value = U64Str;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a base-10 u64 string or non-negative integer")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                value.parse::<u64>().map(U64Str).map_err(E::custom)
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(U64Str(value))
            }
        }

        deserializer.deserialize_any(U64StrVisitor)
    }
}

/// Formats a 32-byte Echo hash as 64 lowercase hexadecimal characters.
#[must_use]
pub fn hex32(bytes: &[u8; 32]) -> String {
    hex::encode(bytes)
}

/// Computes a domain-separated 32-byte BLAKE3 digest.
#[must_use]
pub fn domain_hash(domain: &str, parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    for part in parts {
        let len = u64::try_from(part.len()).unwrap_or(u64::MAX);
        hasher.update(&len.to_le_bytes());
        hasher.update(part);
    }
    *hasher.finalize().as_bytes()
}

/// Derives a deterministic 32-byte Echo `WorldlineId` from a human-readable branch name.
#[must_use]
pub fn worldline_bytes(worldline_id: &str) -> [u8; 32] {
    domain_hash("desk:exp:worldline:v1", &[worldline_id.as_bytes()])
}

/// Builds a stable cut identifier (`<worldline>@c<index>`).
#[must_use]
pub fn format_cut_id(worldline_id: &str, cut_index: usize) -> String {
    format!("{worldline_id}@c{cut_index}")
}
