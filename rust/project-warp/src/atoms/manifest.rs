//! Canonical CBOR (`edict.canonical-cbor/v1`) projection manifest header (`<= 64` B) and
//! persistent manifest metadata table (`<= 4096` B) stored inside Echo's `GraphStore`.

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::CanonicalValueV1;
use warp_core::{AtomPayload, AttachmentValue, Hash, NodeId, TypeId};

use super::{
    check_limit, cmap, ctext, encode_bounded, exact_map, req_bytes32, req_i128, req_text, req_u64,
    req_val,
};
use crate::error::AtomError;
use crate::schema::{
    MAX_ATOM_BYTES, MAX_CLOSURE_NODE_ATOM_BYTES, MAX_PROJECTION_BATCH_FILES, TY_ATOM_CBOR,
    TY_ATOM_RAW, ty_id,
};
use crate::validation::{MediaType, VirtualPath, decode_strict_canonical_cbor};

const PROJECTION_MANIFEST_HEADER_KIND: i128 = 3;

/// Compact canonical CBOR header (`<= 64` B) stored on a `TY_PROJECTION_MANIFEST` structural node
/// so `echo.warp@1.closure` can traverse `ProjectRoot -> ProjectionManifest -> ProjectedFile`
/// within the pinned `64`-byte `NodeRow.atomBytes` ceiling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectionManifestHeader {
    /// Monotonic 1-based projection manifest generation.
    pub generation: u64,
    /// Number of active projected files linked from this manifest (`<= 16`).
    pub entry_count: u64,
    /// `echo.dpo@2` attachment digest of the linked `TY_PROJECTION_MANIFEST_META` atom.
    pub manifest_data_digest: Hash,
}

impl ProjectionManifestHeader {
    /// Encodes this manifest header into canonical CBOR bytes (`<= 64` B).
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if `generation == 0`, `entry_count` exceeds
    /// [`MAX_PROJECTION_BATCH_FILES`], or canonical CBOR encoding exceeds `64` bytes.
    pub fn to_cbor_bytes(&self) -> Result<Vec<u8>, AtomError> {
        if self.generation == 0 {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestHeader",
                detail: "generation must be >= 1".to_owned(),
            });
        }
        let max_entries = u64::try_from(MAX_PROJECTION_BATCH_FILES).unwrap_or(u64::MAX);
        if self.entry_count > max_entries {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestHeader",
                detail: format!("entry_count exceeds max {MAX_PROJECTION_BATCH_FILES}"),
            });
        }
        let value = cmap(vec![
            ("c", CanonicalValueV1::Integer(i128::from(self.entry_count))),
            ("g", CanonicalValueV1::Integer(i128::from(self.generation))),
            (
                "h",
                CanonicalValueV1::Bytes(self.manifest_data_digest.to_vec()),
            ),
            (
                "k",
                CanonicalValueV1::Integer(PROJECTION_MANIFEST_HEADER_KIND),
            ),
        ]);
        encode_bounded(&value, MAX_CLOSURE_NODE_ATOM_BYTES)
    }

    /// Encodes this manifest header into a `warp_core::AttachmentValue::Atom`.
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if canonical CBOR encoding fails.
    pub fn to_attachment(&self) -> Result<AttachmentValue, AtomError> {
        let bytes = self.to_cbor_bytes()?;
        Ok(AttachmentValue::Atom(AtomPayload::new(
            ty_id(TY_ATOM_CBOR),
            bytes.into(),
        )))
    }

    /// Decodes a `ProjectionManifestHeader` from canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if the CBOR is malformed, non-canonical, or violates schema bounds.
    pub fn from_cbor_bytes(bytes: &[u8]) -> Result<Self, AtomError> {
        check_limit(bytes.len(), MAX_CLOSURE_NODE_ATOM_BYTES)?;
        let value = decode_strict_canonical_cbor(bytes)?;
        let entries = exact_map(&value, "ProjectionManifestHeader", &["c", "g", "h", "k"])?;
        let kind = req_i128(entries, "k", "ProjectionManifestHeader")?;
        if kind != PROJECTION_MANIFEST_HEADER_KIND {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestHeader",
                detail: format!("unexpected header kind {kind}"),
            });
        }
        let entry_count = req_u64(entries, "c", "ProjectionManifestHeader")?;
        let max_entries = u64::try_from(MAX_PROJECTION_BATCH_FILES).unwrap_or(u64::MAX);
        if entry_count > max_entries {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestHeader",
                detail: format!("entry_count exceeds max {MAX_PROJECTION_BATCH_FILES}"),
            });
        }
        let generation = req_u64(entries, "g", "ProjectionManifestHeader")?;
        if generation == 0 {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestHeader",
                detail: "generation must be >= 1".to_owned(),
            });
        }
        let manifest_data_digest = req_bytes32(entries, "h", "ProjectionManifestHeader")?;
        Ok(Self {
            generation,
            entry_count,
            manifest_data_digest,
        })
    }
}

/// One persisted entry inside [`ProjectionManifestData`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectionManifestEntry {
    /// Canonical relative virtual path of the projected host file.
    pub path: VirtualPath,
    /// Preserved canonical RFC 6838 media type.
    pub media_type: MediaType,
    /// Payload atom type (`TY_ATOM_CBOR` or `TY_ATOM_RAW`).
    pub payload_atom_type: TypeId,
    /// Monotonic 1-based projected file revision number.
    pub revision: u64,
    /// BLAKE3 digest of the projected host file bytes.
    pub source_digest: Hash,
    /// Content-addressed `TY_PROJECTED_FILE` revision `NodeId`.
    pub revision_node_id: NodeId,
}

/// Canonical CBOR projection manifest metadata table (`<= 4096` B) stored on a
/// `TY_PROJECTION_MANIFEST_META` node.
///
/// Persists the active projected file paths, preserved media types, payload atom encodings,
/// revisions, source digests, and active `TY_PROJECTED_FILE` node IDs strictly inside Echo's
/// causal graph so restarts reconstruct projection state with zero ephemeral host configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectionManifestData {
    /// Monotonic 1-based projection manifest generation.
    pub generation: u64,
    /// Optional previous `TY_PROJECTION_MANIFEST` node ID in causal lineage.
    pub parent_manifest_id: Option<NodeId>,
    /// Strictly path-sorted, duplicate-free active projected file entries (`<= 16`).
    pub entries: Vec<ProjectionManifestEntry>,
}

impl ProjectionManifestData {
    /// Encodes this projection manifest table into canonical CBOR bytes (`<= 4096` B).
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if `generation == 0`, entries exceed [`MAX_PROJECTION_BATCH_FILES`],
    /// paths are unsorted or duplicated, an entry uses an unsupported payload atom type or
    /// `revision == 0`, or encoded CBOR exceeds `4096` bytes.
    pub fn to_cbor_bytes(&self) -> Result<Vec<u8>, AtomError> {
        if self.generation == 0 {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestData",
                detail: "generation must be >= 1".to_owned(),
            });
        }
        if self.entries.len() > MAX_PROJECTION_BATCH_FILES {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestData",
                detail: format!("entry count exceeds max {MAX_PROJECTION_BATCH_FILES}"),
            });
        }

        let mut prev_path: Option<&VirtualPath> = None;
        let mut encoded_entries = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            if let Some(prev) = prev_path
                && entry.path <= *prev
            {
                return Err(AtomError::InvalidSchema {
                    context: "ProjectionManifestData",
                    detail: "entries must be strictly sorted by unique virtual path".to_owned(),
                });
            }
            prev_path = Some(&entry.path);
            encoded_entries.push(encode_manifest_entry(entry)?);
        }

        let parent_value = match self.parent_manifest_id {
            Some(id) => CanonicalValueV1::Bytes(id.0.to_vec()),
            None => CanonicalValueV1::Null,
        };
        let value = cmap(vec![
            ("e", CanonicalValueV1::Array(encoded_entries)),
            ("g", CanonicalValueV1::Integer(i128::from(self.generation))),
            ("p", parent_value),
        ]);
        encode_bounded(&value, MAX_ATOM_BYTES)
    }

    /// Encodes this manifest table into a `warp_core::AttachmentValue::Atom`.
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if canonical CBOR encoding fails.
    pub fn to_attachment(&self) -> Result<AttachmentValue, AtomError> {
        let bytes = self.to_cbor_bytes()?;
        Ok(AttachmentValue::Atom(AtomPayload::new(
            ty_id(TY_ATOM_CBOR),
            bytes.into(),
        )))
    }

    /// Decodes a `ProjectionManifestData` record from canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if the CBOR is malformed, non-canonical, contains unknown keys,
    /// violates sorted unique path order, or exceeds pinned bounds.
    pub fn from_cbor_bytes(bytes: &[u8]) -> Result<Self, AtomError> {
        check_limit(bytes.len(), MAX_ATOM_BYTES)?;
        let value = decode_strict_canonical_cbor(bytes)?;
        let fields = exact_map(&value, "ProjectionManifestData", &["e", "g", "p"])?;
        let generation = req_u64(fields, "g", "ProjectionManifestData")?;
        if generation == 0 {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestData",
                detail: "generation must be >= 1".to_owned(),
            });
        }
        let parent_manifest_id = match req_val(fields, "p", "ProjectionManifestData")? {
            CanonicalValueV1::Null => None,
            CanonicalValueV1::Bytes(raw) => {
                let array: [u8; 32] =
                    raw.as_slice()
                        .try_into()
                        .map_err(|_| AtomError::InvalidSchema {
                            context: "ProjectionManifestData.p",
                            detail: "expected 32-byte node id".to_owned(),
                        })?;
                Some(NodeId(array))
            }
            _ => {
                return Err(AtomError::InvalidSchema {
                    context: "ProjectionManifestData.p",
                    detail: "expected null or 32-byte node id".to_owned(),
                });
            }
        };
        let CanonicalValueV1::Array(raw_entries) = req_val(fields, "e", "ProjectionManifestData")?
        else {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestData.e",
                detail: "expected array".to_owned(),
            });
        };
        if raw_entries.len() > MAX_PROJECTION_BATCH_FILES {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestData.e",
                detail: format!("entry count exceeds max {MAX_PROJECTION_BATCH_FILES}"),
            });
        }

        let mut entries = Vec::with_capacity(raw_entries.len());
        let mut prev_path: Option<VirtualPath> = None;
        for raw_entry in raw_entries {
            let entry = decode_manifest_entry(raw_entry)?;
            if let Some(prev) = &prev_path
                && entry.path <= *prev
            {
                return Err(AtomError::InvalidSchema {
                    context: "ProjectionManifestData.e",
                    detail: "entries must be strictly sorted by unique virtual path".to_owned(),
                });
            }
            prev_path = Some(entry.path.clone());
            entries.push(entry);
        }

        Ok(Self {
            generation,
            parent_manifest_id,
            entries,
        })
    }
}

fn encode_manifest_entry(entry: &ProjectionManifestEntry) -> Result<CanonicalValueV1, AtomError> {
    if entry.revision == 0 {
        return Err(AtomError::InvalidSchema {
            context: "ProjectionManifestEntry",
            detail: "revision must be >= 1".to_owned(),
        });
    }
    let atom_tag = if entry.payload_atom_type == ty_id(TY_ATOM_CBOR) {
        "cbor"
    } else if entry.payload_atom_type == ty_id(TY_ATOM_RAW) {
        "raw"
    } else {
        return Err(AtomError::InvalidSchema {
            context: "ProjectionManifestEntry",
            detail: "unsupported payload atom type".to_owned(),
        });
    };
    Ok(cmap(vec![
        ("a", ctext(atom_tag)),
        ("d", CanonicalValueV1::Bytes(entry.source_digest.to_vec())),
        ("m", ctext(entry.media_type.as_str())),
        (
            "n",
            CanonicalValueV1::Bytes(entry.revision_node_id.0.to_vec()),
        ),
        ("p", ctext(entry.path.as_str())),
        ("r", CanonicalValueV1::Integer(i128::from(entry.revision))),
    ]))
}

fn decode_manifest_entry(value: &CanonicalValueV1) -> Result<ProjectionManifestEntry, AtomError> {
    let fields = exact_map(
        value,
        "ProjectionManifestEntry",
        &["a", "d", "m", "n", "p", "r"],
    )?;
    let payload_atom_type = match req_text(fields, "a", "ProjectionManifestEntry")? {
        "cbor" => ty_id(TY_ATOM_CBOR),
        "raw" => ty_id(TY_ATOM_RAW),
        other => {
            return Err(AtomError::InvalidSchema {
                context: "ProjectionManifestEntry.a",
                detail: format!("unknown payload atom tag {other}"),
            });
        }
    };
    let source_digest = req_bytes32(fields, "d", "ProjectionManifestEntry")?;
    let media_type = MediaType::parse(req_text(fields, "m", "ProjectionManifestEntry")?)?;
    let revision_node_id = NodeId(req_bytes32(fields, "n", "ProjectionManifestEntry")?);
    let path = VirtualPath::parse(req_text(fields, "p", "ProjectionManifestEntry")?)?;
    let revision = req_u64(fields, "r", "ProjectionManifestEntry")?;
    if revision == 0 {
        return Err(AtomError::InvalidSchema {
            context: "ProjectionManifestEntry",
            detail: "revision must be >= 1".to_owned(),
        });
    }
    Ok(ProjectionManifestEntry {
        path,
        media_type,
        payload_atom_type,
        revision,
        source_digest,
        revision_node_id,
    })
}
