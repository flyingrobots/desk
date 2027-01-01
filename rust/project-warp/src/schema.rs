//! Pinned Echo WARP lawpack coordinates, ceilings, and deterministic `warp-core` / `echo.dpo@2`
//! node, edge, and type identifiers for Desk Projects.

use std::collections::BTreeSet;

use echo_edict_canonical::{CanonicalValueV1, encode_canonical_cbor_v1};
use warp_core::content_address_v1::{self, ContentAddressError, OutgoingEdge};
use warp_core::edict_effects::{EffectFootprintLaw, EffectLawError};
use warp_core::{EdgeId, Hash, NodeId, TypeId, WarpId, make_node_id, make_type_id, make_warp_id};

use crate::error::AtomError;
use crate::validation::ProjectName;

/// Pinned Echo git commit revision shared across Desk's Cargo locks.
pub const PINNED_ECHO_REVISION: &str = "845b53191fa487233b6e99f51af0c02551cdb06b";

/// Pinned `echo.warp@1` lawpack coordinate.
pub const ECHO_WARP_LAWPACK_ID: &str = "echo.warp@1";
/// Pinned `echo.warp@1` manifest SHA-256 digest (`lawpacks/echo.warp@1/pinned/manifest.sha256`).
pub const ECHO_WARP_MANIFEST_DIGEST: &str =
    "sha256:ee9ac24b0389113a764e5eeba5b14ea0b798cad01c4410ff015113bfebfa3430";
/// Pinned `echo.warp@1` exports coordinate.
pub const ECHO_WARP_EXPORTS_COORDINATE: &str = "echo.warp.exports/v1";
/// Pinned `echo.warp@1` Echo target adapter coordinate.
pub const ECHO_WARP_ADAPTER_COORDINATE: &str = "echo.warp.echo-adapter/v1";

/// Pinned `echo.warp.atom@1` companion lawpack coordinate.
pub const ECHO_WARP_ATOM_LAWPACK_ID: &str = "echo.warp.atom@1";
/// Pinned `echo.warp.atom@1` manifest SHA-256 digest
/// (`lawpacks/echo.warp.atom@1/pinned/manifest.sha256`).
pub const ECHO_WARP_ATOM_MANIFEST_DIGEST: &str =
    "sha256:d4a01dfde41b406d08cc8da6d3bf88a8fdf7050651fc37ebe3637ae293005145";
/// Pinned `echo.warp.atom@1` exports coordinate.
pub const ECHO_WARP_ATOM_EXPORTS_COORDINATE: &str = "echo.warp.atom.exports/v1";
/// Pinned `echo.warp.atom@1` Echo target adapter coordinate.
pub const ECHO_WARP_ATOM_ADAPTER_COORDINATE: &str = "echo.warp.atom.echo-adapter/v1";

/// Pinned `echo.warp@1.AtomBytes` ceiling (`Bytes<max=4096>`).
pub const MAX_ATOM_BYTES: usize = 4096;
/// Pinned `echo.warp@1.Edges` ceiling (`List<..., max=16>`).
pub const MAX_OUTGOING_EDGES: usize = 16;
/// Pinned maximum files per atomic disk projection manifest (`== MAX_OUTGOING_EDGES`).
pub const MAX_PROJECTION_BATCH_FILES: usize = MAX_OUTGOING_EDGES;
/// Pinned maximum aggregate payload bytes per atomic disk projection batch
/// (`== BUDGET_CEILING_READ_BYTES`, `16 * 4096`).
pub const MAX_PROJECTION_BATCH_BYTES: usize = 65_536;
/// Pinned `graphReads.maxClosureDepth` ceiling (`4`).
pub const MAX_CLOSURE_DEPTH: u64 = 4;
/// Pinned `graphReads.maxClosureNodes` and `Closure.nodes` ceiling (`8`).
pub const MAX_CLOSURE_NODES: usize = 8;
/// Pinned `Closure.edges` ceiling (`12`).
pub const MAX_CLOSURE_EDGES: usize = 12;
/// Pinned `Closure.occurrences` ceiling (`12`).
pub const MAX_CLOSURE_OCCURRENCES: usize = 12;
/// Pinned `NodeRow.atomBytes` ceiling (`Bytes<max=64>`).
pub const MAX_CLOSURE_NODE_ATOM_BYTES: usize = 64;
/// Pinned `ClosureQuery.edgeTypes` ceiling (`List<Bytes<exact=32>, max=2>`).
pub const MAX_CLOSURE_EDGE_TYPES: usize = 2;
/// Pinned `graphReads.maxEdgeScans` and `footprintLaw.max_range_edges` ceiling (`64`).
pub const MAX_EDGE_SCANS: u64 = 64;
/// Pinned `footprintLaw.max_reads` ceiling (`64`).
pub const MAX_READS: u64 = 64;
/// Pinned `footprintLaw.max_writes` ceiling (`0`, strictly read-only).
pub const MAX_WRITES: u64 = 0;
/// Pinned `budgetCeiling.steps` (`1048576`).
pub const BUDGET_CEILING_STEPS: u64 = 1_048_576;
/// Pinned `budgetCeiling.readBytes` (`65536`).
pub const BUDGET_CEILING_READ_BYTES: u64 = 65_536;
/// Pinned `budgetCeiling.writeBytes` (`0`, strictly read-only).
pub const BUDGET_CEILING_WRITE_BYTES: u64 = 0;
/// Pinned `maxInputBytes` (`1024`).
pub const MAX_INPUT_BYTES: usize = 1024;
/// Pinned `maxResultBytes` (`16384`).
pub const MAX_RESULT_BYTES: usize = 16_384;
/// Pinned `maxAllocatedBytes` (`16777216`).
pub const MAX_ALLOCATED_BYTES: u64 = 16_777_216;

/// Node type tag for a Desk project root node.
pub const TY_PROJECT_ROOT: &str = "desk/project/root";
/// Node type tag for an immutable agent-produced WARP attachment revision node.
pub const TY_AGENT_ATTACHMENT: &str = "desk/project/agent_attachment";
/// Node type tag for an immutable read-only projected file node.
pub const TY_PROJECTED_FILE: &str = "desk/project/projected_file";
/// Node type tag for a structural read-only disk projection manifest node (`<= 64` B header).
pub const TY_PROJECTION_MANIFEST: &str = "desk/project/projection_manifest";
/// Node type tag for the canonical CBOR projection manifest metadata table (`<= 4096` B).
pub const TY_PROJECTION_MANIFEST_META: &str = "desk/project/projection_manifest_meta";
/// Node type tag for an immutable canonical CBOR metadata node.
pub const TY_ATTACHMENT_META: &str = "desk/project/attachment_meta";
/// Node type tag for an immutable content-addressed payload atom node.
pub const TY_ATTACHMENT_PAYLOAD: &str = "desk/project/attachment_payload";

/// Atom type tag for canonical CBOR (`edict.canonical-cbor/v1`) Desk project payloads.
pub const TY_ATOM_CBOR: &str = "desk/project/atom.cbor.v1";
/// Atom type tag for raw attachment payload bytes.
pub const TY_ATOM_RAW: &str = "desk/project/atom.raw.v1";

/// Edge type connecting `ProjectRoot -> AgentAttachment`.
pub const EDGE_HAS_ATTACHMENT: &str = "desk/project/has_attachment";
/// Edge type connecting `ProjectRoot -> ProjectedFile` or `ProjectionManifest -> ProjectedFile`.
pub const EDGE_HAS_PROJECTED_FILE: &str = "desk/project/has_projected_file";
/// Edge type connecting `ProjectRoot -> ProjectionManifest` (at most one active edge per tick).
pub const EDGE_HAS_MANIFEST: &str = "desk/project/has_manifest";
/// Edge type connecting `ProjectionManifest(g) -> ProjectionManifest(g-1)` for manifest lineage.
pub const EDGE_PREV_MANIFEST: &str = "desk/project/prev_manifest";
/// Edge type connecting a revision node to its parent revision node (`Revision(n) -> Revision(n-1)`).
pub const EDGE_PREV_REVISION: &str = "desk/project/prev_revision";
/// Edge type connecting a revision node to its canonical CBOR `AttachmentMeta` node.
pub const EDGE_HAS_META: &str = "desk/project/has_meta";
/// Edge type connecting a revision node to its content-addressed `AttachmentPayload` node.
pub const EDGE_HAS_PAYLOAD: &str = "desk/project/has_payload";

/// Deterministic `TypeId` from a Desk schema label using `warp_core::make_type_id`.
#[must_use]
pub fn ty_id(label: &str) -> TypeId {
    make_type_id(label)
}

/// Deterministic `WarpId` for a Desk project using `warp_core::make_warp_id`.
#[must_use]
pub fn project_warp_id(project: &ProjectName) -> WarpId {
    make_warp_id(&format!("desk.project/{}", project.as_str()))
}

/// Deterministic root `NodeId` for a Desk project using `warp_core::make_node_id`.
#[must_use]
pub fn project_root_node_id(project: &ProjectName) -> NodeId {
    make_node_id(&format!("desk.project/{}/root", project.as_str()))
}

/// Computes Echo's `echo.dpo@2` / `ContentAddressV1` attachment digest for an atom payload.
#[must_use]
pub fn atom_attachment_digest(atom_type: TypeId, atom_bytes: &[u8]) -> Hash {
    content_address_v1::attachment_digest(atom_type, atom_bytes)
}

/// Computes Echo's `echo.dpo@2` / `ContentAddressV1` content node ID.
///
/// # Errors
///
/// Returns [`ContentAddressError::DuplicateOutgoingEdge`] if two outgoing edges share
/// `(edge_type, to)`.
pub fn content_addressed_node_id(
    warp_id: WarpId,
    node_type: TypeId,
    atom_type: TypeId,
    atom_bytes: &[u8],
    outgoing: &[OutgoingEdge],
) -> Result<NodeId, ContentAddressError> {
    content_address_v1::content_node_id(warp_id, node_type, atom_type, atom_bytes, outgoing)
}

/// Computes Echo's `echo.dpo@2` / `ContentAddressV1` content edge ID.
#[must_use]
pub fn content_addressed_edge_id(
    warp_id: WarpId,
    from: NodeId,
    edge_type: TypeId,
    to: NodeId,
) -> EdgeId {
    content_address_v1::content_edge_id(warp_id, from, edge_type, to)
}

fn sorted_type_id_array(labels: &[&str]) -> CanonicalValueV1 {
    let sorted: BTreeSet<TypeId> = labels.iter().map(|label| ty_id(label)).collect();
    CanonicalValueV1::Array(
        sorted
            .into_iter()
            .map(|id| CanonicalValueV1::Bytes(id.0.to_vec()))
            .collect(),
    )
}

/// Encodes Desk Project's read-only `EffectFootprintLaw` as canonical CBOR (`max_writes = 0`,
/// `max_reads = 64`, `max_range_edges = 64`, sorted Desk project node/edge/atom type sets).
///
/// # Errors
///
/// Returns [`AtomError`] if canonical CBOR encoding fails.
pub fn encode_project_readonly_footprint_law_cbor() -> Result<Vec<u8>, AtomError> {
    let law = CanonicalValueV1::Map(vec![
        (
            CanonicalValueV1::Text("atom_types".to_owned()),
            sorted_type_id_array(&[TY_ATOM_CBOR, TY_ATOM_RAW]),
        ),
        (
            CanonicalValueV1::Text("max_range_edges".to_owned()),
            CanonicalValueV1::Integer(i128::from(MAX_EDGE_SCANS)),
        ),
        (
            CanonicalValueV1::Text("max_reads".to_owned()),
            CanonicalValueV1::Integer(i128::from(MAX_READS)),
        ),
        (
            CanonicalValueV1::Text("max_writes".to_owned()),
            CanonicalValueV1::Integer(i128::from(MAX_WRITES)),
        ),
        (
            CanonicalValueV1::Text("portal_owner_types".to_owned()),
            CanonicalValueV1::Array(Vec::new()),
        ),
        (
            CanonicalValueV1::Text("range_edge_types".to_owned()),
            sorted_type_id_array(&[
                EDGE_HAS_ATTACHMENT,
                EDGE_HAS_PROJECTED_FILE,
                EDGE_HAS_MANIFEST,
                EDGE_PREV_MANIFEST,
                EDGE_PREV_REVISION,
                EDGE_HAS_META,
                EDGE_HAS_PAYLOAD,
            ]),
        ),
        (
            CanonicalValueV1::Text("read_node_types".to_owned()),
            sorted_type_id_array(&[
                TY_PROJECT_ROOT,
                TY_AGENT_ATTACHMENT,
                TY_PROJECTED_FILE,
                TY_PROJECTION_MANIFEST,
                TY_PROJECTION_MANIFEST_META,
                TY_ATTACHMENT_META,
                TY_ATTACHMENT_PAYLOAD,
            ]),
        ),
        (
            CanonicalValueV1::Text("write_edge_types".to_owned()),
            CanonicalValueV1::Array(Vec::new()),
        ),
        (
            CanonicalValueV1::Text("write_node_types".to_owned()),
            CanonicalValueV1::Array(Vec::new()),
        ),
    ]);
    Ok(encode_canonical_cbor_v1(&law)?)
}

/// Constructs and validates Desk Project's read-only [`EffectFootprintLaw`] directly via
/// `warp_core::edict_effects::EffectFootprintLaw::from_canonical_bytes`.
///
/// # Errors
///
/// Returns [`EffectLawError`] if the encoded footprint law is rejected by `warp-core`.
pub fn project_readonly_footprint_law() -> Result<EffectFootprintLaw, EffectLawError> {
    let bytes =
        encode_project_readonly_footprint_law_cbor().map_err(|_| EffectLawError::InvalidLaw)?;
    EffectFootprintLaw::from_canonical_bytes(&bytes)
}
