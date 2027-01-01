//! Pre-allocation CBOR structural header bounds validation for untrusted presentation bundles.
//!
//! This module owns O(n) zero-preallocation CBOR header scanning before `decode_canonical_cbor_v1`
//! allocates any `CanonicalValueV1` containers (`flyingrobots/desk#141`, Gate A.1 `F-10`).

#![deny(clippy::arithmetic_side_effects)]

use super::{MAX_BUNDLE_WAL_COMMITS, MAX_BUNDLE_WAL_FRAMES, PortableBundleError};

const MAX_CBOR_NESTING_DEPTH: usize = 32;
const MAX_CBOR_ARRAY_ELEMENTS: usize = 524_288;
const MAX_CBOR_MAP_ENTRIES: usize = 4_096;

#[derive(Clone, Copy)]
enum TopLevelCapField {
    WalFrames,
    WalCommits,
}

enum CborScanStep {
    Root,
    ArrayElem {
        remaining: usize,
    },
    MapKey {
        remaining_pairs: usize,
        is_top_level: bool,
    },
    MapValue {
        remaining_pairs_after: usize,
        is_top_level: bool,
        top_level_cap: Option<TopLevelCapField>,
    },
}

fn read_cbor_header(bytes: &[u8], pos: &mut usize) -> Result<(u8, u64), PortableBundleError> {
    let initial = *bytes.get(*pos).ok_or_else(|| {
        PortableBundleError::CanonicalCodec("unexpected end of CBOR input".to_owned())
    })?;
    *pos = pos.checked_add(1).ok_or_else(|| {
        PortableBundleError::CanonicalCodec("CBOR offset arithmetic overflow".to_owned())
    })?;
    let major = initial >> 5;
    let additional = initial & 0x1f;
    let arg = match additional {
        0..=23 => u64::from(additional),
        24 => {
            let b = *bytes.get(*pos).ok_or_else(|| {
                PortableBundleError::CanonicalCodec("truncated 1-byte CBOR argument".to_owned())
            })?;
            *pos = pos.checked_add(1).ok_or_else(|| {
                PortableBundleError::CanonicalCodec("CBOR offset arithmetic overflow".to_owned())
            })?;
            u64::from(b)
        }
        25 => {
            let end = pos.checked_add(2).ok_or_else(|| {
                PortableBundleError::CanonicalCodec("CBOR offset arithmetic overflow".to_owned())
            })?;
            let slice = bytes.get(*pos..end).ok_or_else(|| {
                PortableBundleError::CanonicalCodec("truncated 2-byte CBOR argument".to_owned())
            })?;
            let arr: [u8; 2] = slice.try_into().map_err(|_| {
                PortableBundleError::CanonicalCodec("invalid 2-byte CBOR argument".to_owned())
            })?;
            *pos = end;
            u64::from(u16::from_be_bytes(arr))
        }
        26 => {
            let end = pos.checked_add(4).ok_or_else(|| {
                PortableBundleError::CanonicalCodec("CBOR offset arithmetic overflow".to_owned())
            })?;
            let slice = bytes.get(*pos..end).ok_or_else(|| {
                PortableBundleError::CanonicalCodec("truncated 4-byte CBOR argument".to_owned())
            })?;
            let arr: [u8; 4] = slice.try_into().map_err(|_| {
                PortableBundleError::CanonicalCodec("invalid 4-byte CBOR argument".to_owned())
            })?;
            *pos = end;
            u64::from(u32::from_be_bytes(arr))
        }
        27 => {
            let end = pos.checked_add(8).ok_or_else(|| {
                PortableBundleError::CanonicalCodec("CBOR offset arithmetic overflow".to_owned())
            })?;
            let slice = bytes.get(*pos..end).ok_or_else(|| {
                PortableBundleError::CanonicalCodec("truncated 8-byte CBOR argument".to_owned())
            })?;
            let arr: [u8; 8] = slice.try_into().map_err(|_| {
                PortableBundleError::CanonicalCodec("invalid 8-byte CBOR argument".to_owned())
            })?;
            *pos = end;
            u64::from_be_bytes(arr)
        }
        _ => {
            return Err(PortableBundleError::CanonicalCodec(format!(
                "unsupported CBOR additional info {additional}"
            )));
        }
    };
    Ok((major, arg))
}

fn push_bounded(
    stack: &mut Vec<CborScanStep>,
    frame: CborScanStep,
) -> Result<(), PortableBundleError> {
    if stack.len() >= MAX_CBOR_NESTING_DEPTH {
        return Err(PortableBundleError::CanonicalCodec(format!(
            "CBOR nesting depth exceeds {MAX_CBOR_NESTING_DEPTH}"
        )));
    }
    stack.push(frame);
    Ok(())
}

/// Validates CBOR container length headers, nesting depth, and top-level `wal_frames` /
/// `wal_commits` element caps without pre-allocating buffers proportional to untrusted headers.
pub(super) fn validate_cbor_prealloc_bounds(bytes: &[u8]) -> Result<(), PortableBundleError> {
    let mut pos: usize = 0;
    let mut stack: Vec<CborScanStep> = Vec::with_capacity(MAX_CBOR_NESTING_DEPTH);
    stack.push(CborScanStep::Root);

    while let Some(step) = stack.pop() {
        let (is_root, reading_top_level_key, top_level_cap, pending_map_next) = match step {
            CborScanStep::Root => (true, false, None, None),
            CborScanStep::ArrayElem { remaining } => {
                if let Some(next_rem) = remaining.checked_sub(1)
                    && next_rem > 0
                {
                    stack.push(CborScanStep::ArrayElem {
                        remaining: next_rem,
                    });
                }
                (false, false, None, None)
            }
            CborScanStep::MapKey {
                remaining_pairs,
                is_top_level,
            } => {
                let remaining_after = remaining_pairs.checked_sub(1).ok_or_else(|| {
                    PortableBundleError::CanonicalCodec("CBOR map counter underflow".to_owned())
                })?;
                (
                    false,
                    is_top_level,
                    None,
                    Some((remaining_after, is_top_level)),
                )
            }
            CborScanStep::MapValue {
                remaining_pairs_after,
                is_top_level,
                top_level_cap,
            } => {
                if remaining_pairs_after > 0 {
                    stack.push(CborScanStep::MapKey {
                        remaining_pairs: remaining_pairs_after,
                        is_top_level,
                    });
                }
                (false, false, top_level_cap, None)
            }
        };

        let (major, arg) = read_cbor_header(bytes, &mut pos)?;
        let remaining_bytes = bytes.len().checked_sub(pos).ok_or_else(|| {
            PortableBundleError::CanonicalCodec("CBOR cursor out of bounds".to_owned())
        })?;

        let mut captured_top_level_cap = None;
        let child_frame = match major {
            0 | 1 | 7 => None,
            2 | 3 => {
                let len = usize::try_from(arg).map_err(|_| {
                    PortableBundleError::CanonicalCodec(format!(
                        "CBOR string length {arg} exceeds platform usize"
                    ))
                })?;
                if len > remaining_bytes {
                    return Err(PortableBundleError::CanonicalCodec(format!(
                        "CBOR string length {len} exceeds remaining {remaining_bytes} bytes"
                    )));
                }
                let end = pos.checked_add(len).ok_or_else(|| {
                    PortableBundleError::CanonicalCodec("CBOR string offset overflow".to_owned())
                })?;
                if reading_top_level_key
                    && major == 3
                    && let Some(key_bytes) = bytes.get(pos..end)
                {
                    captured_top_level_cap = match key_bytes {
                        b"wal_frames" => Some(TopLevelCapField::WalFrames),
                        b"wal_commits" => Some(TopLevelCapField::WalCommits),
                        _ => None,
                    };
                }
                pos = end;
                None
            }
            4 => {
                let len = usize::try_from(arg).map_err(|_| {
                    PortableBundleError::CanonicalCodec(format!(
                        "CBOR array length {arg} exceeds platform usize"
                    ))
                })?;
                if let Some(cap_field) = top_level_cap {
                    let (field, limit) = match cap_field {
                        TopLevelCapField::WalFrames => ("wal_frames", MAX_BUNDLE_WAL_FRAMES),
                        TopLevelCapField::WalCommits => ("wal_commits", MAX_BUNDLE_WAL_COMMITS),
                    };
                    if len > limit {
                        return Err(PortableBundleError::CollectionExceedsCap {
                            field,
                            actual: len,
                            limit,
                        });
                    }
                }
                if len > MAX_CBOR_ARRAY_ELEMENTS {
                    return Err(PortableBundleError::CollectionExceedsCap {
                        field: "cbor_array",
                        actual: len,
                        limit: MAX_CBOR_ARRAY_ELEMENTS,
                    });
                }
                if len > remaining_bytes {
                    return Err(PortableBundleError::CanonicalCodec(format!(
                        "CBOR array length {len} exceeds remaining {remaining_bytes} bytes"
                    )));
                }
                (len > 0).then_some(CborScanStep::ArrayElem { remaining: len })
            }
            5 => {
                let pairs = usize::try_from(arg).map_err(|_| {
                    PortableBundleError::CanonicalCodec(format!(
                        "CBOR map length {arg} exceeds platform usize"
                    ))
                })?;
                if pairs > MAX_CBOR_MAP_ENTRIES {
                    return Err(PortableBundleError::CollectionExceedsCap {
                        field: "cbor_map",
                        actual: pairs,
                        limit: MAX_CBOR_MAP_ENTRIES,
                    });
                }
                let min_bytes = pairs.checked_mul(2).ok_or_else(|| {
                    PortableBundleError::CanonicalCodec(format!(
                        "CBOR map length {pairs} byte bound overflow"
                    ))
                })?;
                if min_bytes > remaining_bytes {
                    return Err(PortableBundleError::CanonicalCodec(format!(
                        "CBOR map length {pairs} exceeds remaining {remaining_bytes} bytes"
                    )));
                }
                (pairs > 0).then_some(CborScanStep::MapKey {
                    remaining_pairs: pairs,
                    is_top_level: is_root,
                })
            }
            6 => {
                return Err(PortableBundleError::CanonicalCodec(
                    "CBOR semantic tags are not permitted in canonical presentation bundles"
                        .to_owned(),
                ));
            }
            _ => {
                return Err(PortableBundleError::CanonicalCodec(format!(
                    "unsupported CBOR major type {major}"
                )));
            }
        };

        if let Some((remaining_pairs_after, is_top_level)) = pending_map_next {
            push_bounded(
                &mut stack,
                CborScanStep::MapValue {
                    remaining_pairs_after,
                    is_top_level,
                    top_level_cap: captured_top_level_cap,
                },
            )?;
        }

        if let Some(frame) = child_frame {
            push_bounded(&mut stack, frame)?;
        }
    }

    if pos != bytes.len() {
        return Err(PortableBundleError::CanonicalCodec(
            "trailing bytes after canonical CBOR root item".to_owned(),
        ));
    }
    Ok(())
}
