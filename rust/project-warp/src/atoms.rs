//! Canonical CBOR (`edict.canonical-cbor/v1`) payload atoms stored inside `warp-core` node
//! attachments for Desk Projects.

#![deny(clippy::arithmetic_side_effects)]

mod manifest;

use echo_edict_canonical::{CanonicalValueV1, encode_canonical_cbor_v1};
use warp_core::{AtomPayload, AttachmentValue, Hash, NodeId};

pub use self::manifest::{
    ProjectionManifestData, ProjectionManifestEntry, ProjectionManifestHeader,
};

use crate::error::AtomError;
use crate::schema::{MAX_ATOM_BYTES, MAX_CLOSURE_NODE_ATOM_BYTES, TY_ATOM_CBOR, ty_id};
use crate::validation::{
    ActorId, MediaType, ProjectName, VirtualPath, decode_strict_canonical_cbor,
};

const ROOT_HEADER_KIND: i128 = 0;
const AGENT_ATTACHMENT_HEADER_KIND: i128 = 1;
const PROJECTED_FILE_HEADER_KIND: i128 = 2;

/// Compact canonical CBOR header (`<= 64` B) stored on a `ProjectRoot` node so `echo.warp@1.closure`
/// materializes every root `NodeRow` within the pinned `64`-byte `NodeRow.atomBytes` ceiling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectRootHeader {
    /// Canonical validated Desk project name.
    pub project: ProjectName,
}

impl ProjectRootHeader {
    /// Encodes this root header into canonical CBOR bytes (`<= 64` B).
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if canonical CBOR encoding fails or exceeds `64` bytes.
    pub fn to_cbor_bytes(&self) -> Result<Vec<u8>, AtomError> {
        let value = cmap(vec![
            ("k", CanonicalValueV1::Integer(ROOT_HEADER_KIND)),
            ("p", ctext(self.project.as_str())),
        ]);
        encode_bounded(&value, MAX_CLOSURE_NODE_ATOM_BYTES)
    }

    /// Encodes this root header into a `warp_core::AttachmentValue::Atom`.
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

    /// Decodes a `ProjectRootHeader` from canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if the CBOR is malformed, non-canonical, or violates the schema.
    pub fn from_cbor_bytes(bytes: &[u8]) -> Result<Self, AtomError> {
        check_limit(bytes.len(), MAX_CLOSURE_NODE_ATOM_BYTES)?;
        let value = decode_strict_canonical_cbor(bytes)?;
        let entries = exact_map(&value, "ProjectRootHeader", &["k", "p"])?;
        let kind = req_i128(entries, "k", "ProjectRootHeader")?;
        if kind != ROOT_HEADER_KIND {
            return Err(AtomError::InvalidSchema {
                context: "ProjectRootHeader",
                detail: format!("unexpected header kind {kind}"),
            });
        }
        let project = ProjectName::parse(req_text(entries, "p", "ProjectRootHeader")?)?;
        Ok(Self { project })
    }
}

/// Discriminator for a structural revision node in the Desk Project WARP graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevisionKind {
    /// Agent-produced WARP attachment revision node (`TY_AGENT_ATTACHMENT`).
    AgentAttachment,
    /// Read-only projected host file node (`TY_PROJECTED_FILE`).
    ProjectedFile,
}

/// Compact canonical CBOR header (`<= 64` B) stored on an `AgentAttachment` or `ProjectedFile`
/// structural node so `echo.warp@1.closure` can traverse lineage within `NodeRow.atomBytes <= 64`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionNodeHeader {
    /// Structural revision kind.
    pub kind: RevisionKind,
    /// Monotonic 1-based revision number.
    pub revision: u64,
    /// `echo.dpo@2` attachment digest of the linked payload atom.
    pub payload_digest: Hash,
}

impl RevisionNodeHeader {
    /// Encodes this revision header into canonical CBOR bytes (`<= 64` B).
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if canonical CBOR encoding fails, `revision == 0`, or output exceeds
    /// `64` bytes.
    pub fn to_cbor_bytes(&self) -> Result<Vec<u8>, AtomError> {
        if self.revision == 0 {
            return Err(AtomError::InvalidSchema {
                context: "RevisionNodeHeader",
                detail: "revision must be >= 1".to_owned(),
            });
        }
        let kind_tag = match self.kind {
            RevisionKind::AgentAttachment => AGENT_ATTACHMENT_HEADER_KIND,
            RevisionKind::ProjectedFile => PROJECTED_FILE_HEADER_KIND,
        };
        let value = cmap(vec![
            ("h", CanonicalValueV1::Bytes(self.payload_digest.to_vec())),
            ("k", CanonicalValueV1::Integer(kind_tag)),
            ("r", CanonicalValueV1::Integer(i128::from(self.revision))),
        ]);
        encode_bounded(&value, MAX_CLOSURE_NODE_ATOM_BYTES)
    }

    /// Encodes this revision header into a `warp_core::AttachmentValue::Atom`.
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

    /// Decodes a `RevisionNodeHeader` from canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if the CBOR is malformed, non-canonical, or violates the schema.
    pub fn from_cbor_bytes(bytes: &[u8]) -> Result<Self, AtomError> {
        check_limit(bytes.len(), MAX_CLOSURE_NODE_ATOM_BYTES)?;
        let value = decode_strict_canonical_cbor(bytes)?;
        let entries = exact_map(&value, "RevisionNodeHeader", &["h", "k", "r"])?;
        let payload_digest = req_bytes32(entries, "h", "RevisionNodeHeader")?;
        let kind = match req_i128(entries, "k", "RevisionNodeHeader")? {
            AGENT_ATTACHMENT_HEADER_KIND => RevisionKind::AgentAttachment,
            PROJECTED_FILE_HEADER_KIND => RevisionKind::ProjectedFile,
            other => {
                return Err(AtomError::InvalidSchema {
                    context: "RevisionNodeHeader",
                    detail: format!("unexpected revision kind {other}"),
                });
            }
        };
        let revision = req_u64(entries, "r", "RevisionNodeHeader")?;
        if revision == 0 {
            return Err(AtomError::InvalidSchema {
                context: "RevisionNodeHeader",
                detail: "revision must be >= 1".to_owned(),
            });
        }
        Ok(Self {
            kind,
            revision,
            payload_digest,
        })
    }
}

/// Unambiguous provenance classification for a Desk Project attachment.
///
/// Replaces boolean `readOnly` flags inside read-only views (`F-15`): every lawpack view is
/// unconditionally read-only, while this enum distinguishes agent-authored WARP attachments from
/// read-only host file projections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttachmentOrigin {
    /// Authored by an agent or Desk participant inside the Project WARP graph.
    AgentProduced {
        /// Validated author identifier.
        author: ActorId,
    },
    /// Immutable read-only projection of an external host file snapshot.
    ReadOnlyDiskProjection {
        /// BLAKE3 digest of the projected host source content.
        source_digest: Hash,
    },
}

/// Canonical CBOR metadata payload (`<= 4096` B) stored on an `AttachmentMeta` node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachmentMetadata {
    /// Canonical `std-files` virtual path within the project.
    pub path: VirtualPath,
    /// Monotonic 1-based revision number.
    pub revision: u64,
    /// Preserved canonical RFC 6838 media type (never silently overwritten to octet-stream).
    pub media_type: MediaType,
    /// Unambiguous origin classification (no `readOnly: false` flag).
    pub origin: AttachmentOrigin,
    /// Exact payload byte length (`<= 4096` B for lawpack-readable atoms).
    pub byte_length: u64,
    /// `echo.dpo@2` attachment digest of the payload atom.
    pub payload_digest: Hash,
    /// Optional parent revision `NodeId` forming the causal revision lineage.
    pub parent_node_id: Option<NodeId>,
}

impl AttachmentMetadata {
    /// Encodes this metadata record into canonical CBOR bytes (`<= 4096` B).
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if canonical CBOR encoding fails, `revision == 0`, `byte_length`
    /// exceeds `4096`, or the encoded CBOR exceeds `4096` bytes.
    pub fn to_cbor_bytes(&self) -> Result<Vec<u8>, AtomError> {
        if self.revision == 0 {
            return Err(AtomError::InvalidSchema {
                context: "AttachmentMetadata",
                detail: "revision must be >= 1".to_owned(),
            });
        }
        let max_bytes = u64::try_from(MAX_ATOM_BYTES).unwrap_or(u64::MAX);
        if self.byte_length > max_bytes {
            return Err(AtomError::ByteBoundExceeded {
                observed: usize::try_from(self.byte_length).unwrap_or(usize::MAX),
                limit: MAX_ATOM_BYTES,
            });
        }
        let origin_value = match &self.origin {
            AttachmentOrigin::AgentProduced { author } => cmap(vec![
                ("author", ctext(author.as_str())),
                ("kind", ctext("agent_produced")),
            ]),
            AttachmentOrigin::ReadOnlyDiskProjection { source_digest } => cmap(vec![
                ("kind", ctext("read_only_disk_projection")),
                (
                    "source_digest",
                    CanonicalValueV1::Bytes(source_digest.to_vec()),
                ),
            ]),
        };
        let parent_value = match self.parent_node_id {
            Some(node_id) => CanonicalValueV1::Bytes(node_id.0.to_vec()),
            None => CanonicalValueV1::Null,
        };
        let value = cmap(vec![
            (
                "byte_length",
                CanonicalValueV1::Integer(i128::from(self.byte_length)),
            ),
            ("media_type", ctext(self.media_type.as_str())),
            ("origin", origin_value),
            ("parent_node_id", parent_value),
            ("path", ctext(self.path.as_str())),
            (
                "payload_digest",
                CanonicalValueV1::Bytes(self.payload_digest.to_vec()),
            ),
            (
                "revision",
                CanonicalValueV1::Integer(i128::from(self.revision)),
            ),
        ]);
        encode_bounded(&value, MAX_ATOM_BYTES)
    }

    /// Encodes this metadata record into a `warp_core::AttachmentValue::Atom`.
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

    /// Decodes an `AttachmentMetadata` record from canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AtomError`] if the CBOR is malformed, non-canonical, contains unknown keys or
    /// forbidden fields (such as `readOnly`), or fails domain validation.
    pub fn from_cbor_bytes(bytes: &[u8]) -> Result<Self, AtomError> {
        check_limit(bytes.len(), MAX_ATOM_BYTES)?;
        let value = decode_strict_canonical_cbor(bytes)?;
        let entries = exact_map(
            &value,
            "AttachmentMetadata",
            &[
                "byte_length",
                "media_type",
                "origin",
                "parent_node_id",
                "path",
                "payload_digest",
                "revision",
            ],
        )?;
        let byte_length = req_u64(entries, "byte_length", "AttachmentMetadata")?;
        let max_bytes = u64::try_from(MAX_ATOM_BYTES).unwrap_or(u64::MAX);
        if byte_length > max_bytes {
            return Err(AtomError::ByteBoundExceeded {
                observed: usize::try_from(byte_length).unwrap_or(usize::MAX),
                limit: MAX_ATOM_BYTES,
            });
        }
        let media_type = MediaType::parse(req_text(entries, "media_type", "AttachmentMetadata")?)?;
        let origin_raw = req_val(entries, "origin", "AttachmentMetadata")?;
        let origin = decode_origin(origin_raw)?;
        let parent_node_id = match req_val(entries, "parent_node_id", "AttachmentMetadata")? {
            CanonicalValueV1::Null => None,
            CanonicalValueV1::Bytes(raw) => {
                let array: [u8; 32] =
                    raw.as_slice()
                        .try_into()
                        .map_err(|_| AtomError::InvalidSchema {
                            context: "AttachmentMetadata.parent_node_id",
                            detail: "expected 32 bytes".to_owned(),
                        })?;
                Some(NodeId(array))
            }
            _ => {
                return Err(AtomError::InvalidSchema {
                    context: "AttachmentMetadata.parent_node_id",
                    detail: "expected null or 32-byte node id".to_owned(),
                });
            }
        };
        let path = VirtualPath::parse(req_text(entries, "path", "AttachmentMetadata")?)?;
        let payload_digest = req_bytes32(entries, "payload_digest", "AttachmentMetadata")?;
        let revision = req_u64(entries, "revision", "AttachmentMetadata")?;
        if revision == 0 {
            return Err(AtomError::InvalidSchema {
                context: "AttachmentMetadata",
                detail: "revision must be >= 1".to_owned(),
            });
        }
        Ok(Self {
            path,
            revision,
            media_type,
            origin,
            byte_length,
            payload_digest,
            parent_node_id,
        })
    }
}

fn decode_origin(value: &CanonicalValueV1) -> Result<AttachmentOrigin, AtomError> {
    let CanonicalValueV1::Map(entries) = value else {
        return Err(AtomError::InvalidSchema {
            context: "AttachmentOrigin",
            detail: "expected CBOR map".to_owned(),
        });
    };
    match req_text(entries, "kind", "AttachmentOrigin")? {
        "agent_produced" => {
            let exact = exact_map(
                value,
                "AttachmentOrigin::AgentProduced",
                &["author", "kind"],
            )?;
            let author = ActorId::parse(req_text(
                exact,
                "author",
                "AttachmentOrigin::AgentProduced",
            )?)?;
            Ok(AttachmentOrigin::AgentProduced { author })
        }
        "read_only_disk_projection" => {
            let exact = exact_map(
                value,
                "AttachmentOrigin::ReadOnlyDiskProjection",
                &["kind", "source_digest"],
            )?;
            let source_digest = req_bytes32(
                exact,
                "source_digest",
                "AttachmentOrigin::ReadOnlyDiskProjection",
            )?;
            Ok(AttachmentOrigin::ReadOnlyDiskProjection { source_digest })
        }
        other => Err(AtomError::InvalidSchema {
            context: "AttachmentOrigin",
            detail: format!("unknown origin kind {other}"),
        }),
    }
}

pub(super) fn ctext(value: &str) -> CanonicalValueV1 {
    CanonicalValueV1::Text(value.to_owned())
}

pub(super) fn cmap(entries: Vec<(&str, CanonicalValueV1)>) -> CanonicalValueV1 {
    CanonicalValueV1::Map(entries.into_iter().map(|(k, v)| (ctext(k), v)).collect())
}

pub(super) fn encode_bounded(value: &CanonicalValueV1, limit: usize) -> Result<Vec<u8>, AtomError> {
    let bytes = encode_canonical_cbor_v1(value)?;
    check_limit(bytes.len(), limit)?;
    Ok(bytes)
}

pub(super) fn check_limit(observed: usize, limit: usize) -> Result<(), AtomError> {
    if observed > limit {
        return Err(AtomError::ByteBoundExceeded { observed, limit });
    }
    Ok(())
}

pub(super) fn exact_map<'a>(
    value: &'a CanonicalValueV1,
    context: &'static str,
    expected_keys: &[&str],
) -> Result<&'a [(CanonicalValueV1, CanonicalValueV1)], AtomError> {
    let CanonicalValueV1::Map(entries) = value else {
        return Err(AtomError::InvalidSchema {
            context,
            detail: "expected CBOR map".to_owned(),
        });
    };
    if entries.len() != expected_keys.len() {
        return Err(AtomError::InvalidSchema {
            context,
            detail: format!(
                "expected {} fields, found {}",
                expected_keys.len(),
                entries.len()
            ),
        });
    }
    for key in expected_keys {
        let _ = req_val(entries, key, context)?;
    }
    Ok(entries)
}

pub(super) fn req_val<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
    context: &'static str,
) -> Result<&'a CanonicalValueV1, AtomError> {
    entries
        .iter()
        .find_map(|(k, v)| match k {
            CanonicalValueV1::Text(name) if name == key => Some(v),
            _ => None,
        })
        .ok_or_else(|| AtomError::InvalidSchema {
            context,
            detail: format!("missing field {key}"),
        })
}

pub(super) fn req_text<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
    context: &'static str,
) -> Result<&'a str, AtomError> {
    match req_val(entries, key, context)? {
        CanonicalValueV1::Text(s) => Ok(s.as_str()),
        _ => Err(AtomError::InvalidSchema {
            context,
            detail: format!("field {key} must be text"),
        }),
    }
}

pub(super) fn req_i128(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
    context: &'static str,
) -> Result<i128, AtomError> {
    match req_val(entries, key, context)? {
        CanonicalValueV1::Integer(n) => Ok(*n),
        _ => Err(AtomError::InvalidSchema {
            context,
            detail: format!("field {key} must be integer"),
        }),
    }
}

pub(super) fn req_u64(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
    context: &'static str,
) -> Result<u64, AtomError> {
    let n = req_i128(entries, key, context)?;
    u64::try_from(n).map_err(|_| AtomError::InvalidSchema {
        context,
        detail: format!("field {key} must be non-negative u64"),
    })
}

pub(super) fn req_bytes32(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
    context: &'static str,
) -> Result<[u8; 32], AtomError> {
    match req_val(entries, key, context)? {
        CanonicalValueV1::Bytes(raw) => {
            raw.as_slice()
                .try_into()
                .map_err(|_| AtomError::InvalidSchema {
                    context,
                    detail: format!("field {key} must be 32 bytes"),
                })
        }
        _ => Err(AtomError::InvalidSchema {
            context,
            detail: format!("field {key} must be bytes"),
        }),
    }
}
