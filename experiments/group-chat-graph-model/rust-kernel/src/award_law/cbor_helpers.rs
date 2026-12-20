//! Strict `edict.canonical-cbor/v1` value constructors and map extractors.

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::CanonicalValueV1;

use super::AwardDerivationError;

pub(super) fn ctext(s: &str) -> CanonicalValueV1 {
    CanonicalValueV1::Text(s.to_owned())
}

pub(super) fn copt_text(s: Option<&str>) -> CanonicalValueV1 {
    match s {
        Some(v) => CanonicalValueV1::Text(v.to_owned()),
        None => CanonicalValueV1::Null,
    }
}

pub(super) fn cbytes(bytes: &[u8]) -> CanonicalValueV1 {
    CanonicalValueV1::Bytes(bytes.to_vec())
}

pub(super) fn cu64(n: u64) -> CanonicalValueV1 {
    CanonicalValueV1::Integer(i128::from(n))
}

pub(super) fn cu32(n: u32) -> CanonicalValueV1 {
    CanonicalValueV1::Integer(i128::from(n))
}

pub(super) fn cmap(mut pairs: Vec<(&str, CanonicalValueV1)>) -> CanonicalValueV1 {
    pairs.sort_by(|(ka, _), (kb, _)| {
        ka.len()
            .cmp(&kb.len())
            .then_with(|| ka.as_bytes().cmp(kb.as_bytes()))
    });
    CanonicalValueV1::Map(
        pairs
            .into_iter()
            .map(|(k, v)| (CanonicalValueV1::Text(k.to_owned()), v))
            .collect(),
    )
}

pub(super) fn as_map<'a>(
    val: &'a CanonicalValueV1,
    context: &'static str,
) -> Result<&'a [(CanonicalValueV1, CanonicalValueV1)], AwardDerivationError> {
    match val {
        CanonicalValueV1::Map(entries) => Ok(entries.as_slice()),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "{context}: expected CBOR map"
        ))),
    }
}

pub(super) fn as_exact_map<'a>(
    val: &'a CanonicalValueV1,
    context: &'static str,
    expected_len: usize,
) -> Result<&'a [(CanonicalValueV1, CanonicalValueV1)], AwardDerivationError> {
    let entries = as_map(val, context)?;
    if entries.len() != expected_len {
        return Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "{context}: expected {expected_len} map entries, found {}",
            entries.len()
        )));
    }
    Ok(entries)
}

pub(super) fn req_val<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<&'a CanonicalValueV1, AwardDerivationError> {
    for (k, v) in entries {
        if let CanonicalValueV1::Text(ks) = k
            && ks == key
        {
            return Ok(v);
        }
    }
    Err(AwardDerivationError::MalformedCanonicalStructure(format!(
        "missing required key '{key}'"
    )))
}

pub(super) fn req_text<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<&'a str, AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Text(s) => Ok(s.as_str()),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected text for key '{key}'"
        ))),
    }
}

pub(super) fn opt_text(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<Option<String>, AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Null => Ok(None),
        CanonicalValueV1::Text(s) => Ok(Some(s.clone())),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected text or null for key '{key}'"
        ))),
    }
}

pub(super) fn req_u64(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<u64, AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Integer(n) => u64::try_from(*n).map_err(|_| {
            AwardDerivationError::MalformedCanonicalStructure(format!(
                "out-of-range u64 for key '{key}'"
            ))
        }),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected integer for key '{key}'"
        ))),
    }
}

pub(super) fn req_u32(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<u32, AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Integer(n) => u32::try_from(*n).map_err(|_| {
            AwardDerivationError::MalformedCanonicalStructure(format!(
                "out-of-range u32 for key '{key}'"
            ))
        }),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected u32 integer for key '{key}'"
        ))),
    }
}

pub(super) fn req_fixed_bytes<const N: usize>(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<[u8; N], AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Bytes(b) => <[u8; N]>::try_from(b.as_slice()).map_err(|_| {
            AwardDerivationError::MalformedCanonicalStructure(format!(
                "expected {N} bytes for key '{key}', got {}",
                b.len()
            ))
        }),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected byte string for key '{key}'"
        ))),
    }
}
