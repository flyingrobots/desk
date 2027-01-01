//! JSON-lines wire structures and validated domain converters for `desk-project-host`.

use std::collections::BTreeSet;

use desk_project_warp::schema::ty_id;
use desk_project_warp::{AttachmentOrigin, ReadScope};
use serde::{Deserialize, Serialize};
use warp_core::{NodeId, TypeId};

use crate::error::HostError;
use crate::projection::{
    AttachmentRecord, CommittedEchoAttachment, ProjectLifecycleState, ProjectProjection,
    ProjectTickRecord, VerifiedHead,
};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum HostRequest {
    Open,
    Verify,
    Recover,
    Close,
    State,
    Projection,
    AttachAgentRevision {
        path: String,
        revision: u64,
        author: String,
        media_type: String,
        payload_atom_kind: String,
        payload_hex: String,
        parent_node_id: Option<String>,
    },
    ReadAtom {
        scope: WireReadScope,
        warp_id: String,
        node_id: String,
        type_id: String,
    },
    OutgoingEdges {
        scope: WireReadScope,
        warp_id: String,
        node_id: String,
        edge_type: String,
    },
    Closure {
        scope: WireReadScope,
        warp_id: String,
        node_id: String,
        edge_types: Vec<String>,
        max_nodes: u64,
        max_depth: u64,
        guide: WireGuide,
    },
}

#[derive(Deserialize)]
pub(super) struct WireReadScope {
    #[serde(rename = "allowed_node_ids")]
    pub(super) node_ids: Vec<String>,
    #[serde(rename = "allowed_node_types")]
    pub(super) node_types: Vec<String>,
    #[serde(rename = "allowed_edge_types")]
    pub(super) edge_types: Vec<String>,
    #[serde(rename = "allowed_atom_types")]
    pub(super) atom_types: Vec<String>,
}

#[derive(Clone, Copy, Deserialize)]
pub(super) struct WireGuide {
    pub(super) a: u64,
    pub(super) b: u64,
    pub(super) follow_a: bool,
    pub(super) follow_b: bool,
    pub(super) reach: u64,
}

#[derive(Serialize)]
pub(super) struct WireHead {
    pub(super) project: String,
    pub(super) warp_id: String,
    pub(super) worldline_id: String,
    pub(super) root_node_id: String,
    pub(super) worldline_tick: u64,
    pub(super) state_root: String,
    pub(super) commit_hash: Option<String>,
    pub(super) attachment_count: usize,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(super) enum WireLifecycleState {
    Unopened,
    Ready { head: WireHead },
    Refused { code: String, message: String },
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum WireOrigin {
    AgentProduced { author: String },
    ReadOnlyDiskProjection { source_digest: String },
}

#[derive(Serialize)]
pub(super) struct WireAttachment {
    pub(super) revision_node_id: String,
    pub(super) meta_node_id: String,
    pub(super) payload_node_id: String,
    pub(super) path: String,
    pub(super) revision: u64,
    pub(super) media_type: String,
    pub(super) origin: WireOrigin,
    pub(super) payload_atom_type: String,
    pub(super) byte_length: u64,
    pub(super) payload_digest: String,
    pub(super) parent_node_id: Option<String>,
}

#[derive(Serialize)]
pub(super) struct WireTick {
    pub(super) worldline_tick: u64,
    pub(super) commit_hash: String,
    pub(super) state_root_before: String,
    pub(super) state_root_after: String,
    pub(super) patch_digest: String,
}

#[derive(Serialize)]
pub(super) struct WireProjection {
    pub(super) head: WireHead,
    pub(super) attachments: Vec<WireAttachment>,
    pub(super) ticks: Vec<WireTick>,
}

#[derive(Serialize)]
pub(super) struct WireCommitted {
    pub(super) revision_node_id: String,
    pub(super) meta_node_id: String,
    pub(super) payload_node_id: String,
    pub(super) worldline_tick: u64,
    pub(super) state_root_before: String,
    pub(super) state_root_after: String,
    pub(super) commit_hash: String,
    pub(super) patch_digest: String,
    pub(super) receipt_content_digest: String,
}

#[derive(Serialize)]
pub(super) struct WireEdgeRow {
    pub(super) edge_id: String,
    pub(super) to_id: String,
}

#[derive(Serialize)]
pub(super) struct WireClosureNode {
    pub(super) node_id: String,
    pub(super) node_type: String,
    pub(super) atom_type: String,
    pub(super) atom_bytes_hex: String,
}

#[derive(Serialize)]
pub(super) struct WireClosureEdge {
    pub(super) from: u64,
    pub(super) slot: u64,
    pub(super) edge_id: String,
    pub(super) node: u64,
}

#[derive(Serialize)]
pub(super) struct WireClosureOccurrence {
    pub(super) node: u64,
    pub(super) depth: u64,
}

#[derive(Serialize)]
pub(super) struct WireClosure {
    pub(super) nodes: Vec<WireClosureNode>,
    pub(super) edges: Vec<WireClosureEdge>,
    pub(super) occurrences: Vec<WireClosureOccurrence>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum WireResponse {
    OkHead {
        ok: bool,
        state: WireLifecycleState,
        head: WireHead,
    },
    OkState {
        ok: bool,
        state: WireLifecycleState,
    },
    OkProjection {
        ok: bool,
        state: WireLifecycleState,
        projection: WireProjection,
    },
    OkCommitted {
        ok: bool,
        state: WireLifecycleState,
        committed: WireCommitted,
    },
    OkAtom {
        ok: bool,
        state: WireLifecycleState,
        atom_bytes_hex: String,
    },
    OkEdges {
        ok: bool,
        state: WireLifecycleState,
        edges: Vec<WireEdgeRow>,
    },
    OkClosure {
        ok: bool,
        state: WireLifecycleState,
        closure: WireClosure,
    },
    Err {
        ok: bool,
        code: String,
        message: String,
        state: WireLifecycleState,
    },
}

pub(super) fn parse_scope(wire: &WireReadScope) -> Result<ReadScope, HostError> {
    let mut allowed_node_ids = BTreeSet::new();
    for raw in &wire.node_ids {
        allowed_node_ids.insert(NodeId(parse_hex32(raw, "allowed_node_ids")?));
    }
    let mut allowed_node_types = BTreeSet::new();
    for raw in &wire.node_types {
        allowed_node_types.insert(parse_type_id(raw, "allowed_node_types")?);
    }
    let mut allowed_edge_types = BTreeSet::new();
    for raw in &wire.edge_types {
        allowed_edge_types.insert(parse_type_id(raw, "allowed_edge_types")?);
    }
    let mut allowed_atom_types = BTreeSet::new();
    for raw in &wire.atom_types {
        allowed_atom_types.insert(parse_type_id(raw, "allowed_atom_types")?);
    }
    Ok(ReadScope {
        allowed_node_ids,
        allowed_node_types,
        allowed_edge_types,
        allowed_atom_types,
    })
}

pub(super) fn parse_type_id(raw: &str, field: &'static str) -> Result<TypeId, HostError> {
    if raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(TypeId(parse_hex32(raw, field)?))
    } else if !raw.is_empty() && raw.len() <= 128 && !raw.chars().any(char::is_control) {
        Ok(ty_id(raw))
    } else {
        Err(HostError::InvalidInput {
            detail: format!("invalid type identifier in {field}"),
        })
    }
}

pub(super) fn parse_hex32(raw: &str, field: &'static str) -> Result<[u8; 32], HostError> {
    let bytes = hex::decode(raw).map_err(|_| HostError::InvalidInput {
        detail: format!("expected 64-hex identifier in {field}"),
    })?;
    bytes.try_into().map_err(|_| HostError::InvalidInput {
        detail: format!("expected 32-byte identifier in {field}"),
    })
}

pub(super) fn wire_head(head: &VerifiedHead) -> WireHead {
    WireHead {
        project: head.project.as_str().to_owned(),
        warp_id: hex::encode(head.warp_id.0),
        worldline_id: hex::encode(head.worldline_id.as_bytes()),
        root_node_id: hex::encode(head.root_node_id.0),
        worldline_tick: head.worldline_tick,
        state_root: hex::encode(head.state_root),
        commit_hash: head.commit_hash.map(hex::encode),
        attachment_count: head.attachment_count,
    }
}

pub(super) fn wire_state(state: &ProjectLifecycleState) -> WireLifecycleState {
    match state {
        ProjectLifecycleState::Unopened => WireLifecycleState::Unopened,
        ProjectLifecycleState::Ready(head) => WireLifecycleState::Ready {
            head: wire_head(head),
        },
        ProjectLifecycleState::Refused(err) => WireLifecycleState::Refused {
            code: err.code.to_owned(),
            message: err.detail.clone(),
        },
    }
}

pub(super) fn wire_attachment(rec: &AttachmentRecord) -> WireAttachment {
    WireAttachment {
        revision_node_id: hex::encode(rec.revision_node_id.0),
        meta_node_id: hex::encode(rec.meta_node_id.0),
        payload_node_id: hex::encode(rec.payload_node_id.0),
        path: rec.path.as_str().to_owned(),
        revision: rec.revision,
        media_type: rec.media_type.as_str().to_owned(),
        origin: match &rec.origin {
            AttachmentOrigin::AgentProduced { author } => WireOrigin::AgentProduced {
                author: author.as_str().to_owned(),
            },
            AttachmentOrigin::ReadOnlyDiskProjection { source_digest } => {
                WireOrigin::ReadOnlyDiskProjection {
                    source_digest: hex::encode(source_digest),
                }
            }
        },
        payload_atom_type: hex::encode(rec.payload_atom_type.0),
        byte_length: rec.byte_length,
        payload_digest: hex::encode(rec.payload_digest),
        parent_node_id: rec.parent_node_id.map(|id| hex::encode(id.0)),
    }
}

pub(super) fn wire_tick(tick: &ProjectTickRecord) -> WireTick {
    WireTick {
        worldline_tick: tick.worldline_tick,
        commit_hash: hex::encode(tick.commit_hash),
        state_root_before: hex::encode(tick.state_root_before),
        state_root_after: hex::encode(tick.state_root_after),
        patch_digest: hex::encode(tick.patch_digest),
    }
}

pub(super) fn wire_projection(proj: &ProjectProjection) -> WireProjection {
    WireProjection {
        head: wire_head(&proj.head),
        attachments: proj.attachments.iter().map(wire_attachment).collect(),
        ticks: proj.ticks.iter().map(wire_tick).collect(),
    }
}

pub(super) fn wire_committed(c: &CommittedEchoAttachment) -> WireCommitted {
    WireCommitted {
        revision_node_id: hex::encode(c.revision_node_id.0),
        meta_node_id: hex::encode(c.meta_node_id.0),
        payload_node_id: hex::encode(c.payload_node_id.0),
        worldline_tick: c.worldline_tick,
        state_root_before: hex::encode(c.state_root_before),
        state_root_after: hex::encode(c.state_root_after),
        commit_hash: hex::encode(c.commit_hash),
        patch_digest: hex::encode(c.patch_digest),
        receipt_content_digest: hex::encode(c.receipt_content_digest),
    }
}
