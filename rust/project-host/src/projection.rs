//! Verified head, lifecycle state machine, and authoritative Echo projection materialization.

#![deny(clippy::arithmetic_side_effects)]

use desk_project_warp::schema::{
    EDGE_HAS_ATTACHMENT, EDGE_HAS_META, EDGE_HAS_PAYLOAD, EDGE_HAS_PROJECTED_FILE,
    TY_AGENT_ATTACHMENT, TY_ATOM_CBOR, TY_ATTACHMENT_META, TY_ATTACHMENT_PAYLOAD, TY_PROJECT_ROOT,
    TY_PROJECTED_FILE, atom_attachment_digest, ty_id,
};
use desk_project_warp::{
    AttachmentMetadata, AttachmentOrigin, MediaType, ProjectName, ProjectRootHeader,
    RevisionNodeHeader, VirtualPath,
};
use warp_core::{
    AttachmentValue, GraphStore, Hash, NodeId, ProvenanceStore, TrustedRuntimeHost, TypeId, WarpId,
    WorldlineId, WorldlineTick,
};

use crate::error::HostRefusal;

/// Verified authoritative Echo worldline head snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedHead {
    /// Validated project name.
    pub project: ProjectName,
    /// Project deterministic `WarpId`.
    pub warp_id: WarpId,
    /// Project deterministic `WorldlineId`.
    pub worldline_id: WorldlineId,
    /// Project deterministic `ProjectRoot` node ID.
    pub root_node_id: NodeId,
    /// Monotonic Echo worldline tick (`0` at genesis).
    pub worldline_tick: u64,
    /// Authoritative Echo `WorldlineState::state_root()`.
    pub state_root: Hash,
    /// Latest Echo provenance commit hash (`None` at tick 0).
    pub commit_hash: Option<Hash>,
    /// Number of committed attachment revisions in the Echo graph.
    pub attachment_count: usize,
}

/// Explicit Desk Project Echo lifecycle state machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectLifecycleState {
    /// Project has not completed verified Echo `open()` (or was closed).
    Unopened,
    /// Project opened and verified against Echo's authoritative WAL.
    Ready(VerifiedHead),
    /// Echo verification/replay detected corruption or refusal; cached views are dropped and all
    /// reads and writes fail closed until verified recovery succeeds.
    Refused(HostRefusal),
}

/// Echo-committed attachment addresses and worldline tick receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedEchoAttachment {
    /// Content-addressed structural revision `NodeId`.
    pub revision_node_id: NodeId,
    /// Content-addressed canonical CBOR metadata `NodeId`.
    pub meta_node_id: NodeId,
    /// Content-addressed payload atom `NodeId`.
    pub payload_node_id: NodeId,
    /// Echo worldline tick after committing this revision.
    pub worldline_tick: u64,
    /// Echo `state_root` before this tick.
    pub state_root_before: Hash,
    /// Echo `state_root` after this tick.
    pub state_root_after: Hash,
    /// Echo provenance commit hash.
    pub commit_hash: Hash,
    /// Echo tick patch digest.
    pub patch_digest: Hash,
    /// Echo causal receipt content digest.
    pub receipt_content_digest: Hash,
}

/// Authoritative attachment record materialized directly from Echo's `GraphStore`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachmentRecord {
    /// Content-addressed structural revision `NodeId`.
    pub revision_node_id: NodeId,
    /// Content-addressed canonical CBOR metadata `NodeId`.
    pub meta_node_id: NodeId,
    /// Content-addressed payload atom `NodeId`.
    pub payload_node_id: NodeId,
    /// Canonical `std-files` virtual path.
    pub path: VirtualPath,
    /// Monotonic 1-based revision number.
    pub revision: u64,
    /// Preserved RFC 6838 media type.
    pub media_type: MediaType,
    /// Unambiguous attachment provenance.
    pub origin: AttachmentOrigin,
    /// Payload atom type (`TY_ATOM_CBOR` or `TY_ATOM_RAW`).
    pub payload_atom_type: TypeId,
    /// Exact payload byte length.
    pub byte_length: u64,
    /// `echo.dpo@2` attachment digest of the payload atom.
    pub payload_digest: Hash,
    /// Optional parent revision `NodeId`.
    pub parent_node_id: Option<NodeId>,
}

/// Authoritative Echo worldline tick provenance summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectTickRecord {
    /// 1-based Echo worldline tick after the commit.
    pub worldline_tick: u64,
    /// Echo provenance commit hash.
    pub commit_hash: Hash,
    /// Echo `state_root` before this tick.
    pub state_root_before: Hash,
    /// Echo `state_root` after this tick.
    pub state_root_after: Hash,
    /// Echo tick patch digest.
    pub patch_digest: Hash,
}

/// Full authoritative Echo projection snapshot materialized from `TrustedRuntimeHost`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectProjection {
    /// Verified authoritative Echo head.
    pub head: VerifiedHead,
    /// All committed attachments in Echo's `GraphStore`.
    pub attachments: Vec<AttachmentRecord>,
    /// All committed Echo worldline ticks in order.
    pub ticks: Vec<ProjectTickRecord>,
}

pub(crate) fn materialize_projection(
    host: &TrustedRuntimeHost,
    project: &ProjectName,
    warp_id: WarpId,
    worldline_id: WorldlineId,
    root_node_id: NodeId,
    genesis_state_root: Hash,
) -> Result<ProjectProjection, HostRefusal> {
    let frontier = host
        .runtime()
        .worldlines()
        .get(&worldline_id)
        .ok_or_else(|| refusal("MissingWorldline", "project worldline missing from runtime"))?;
    let store = frontier.state().store(&warp_id).ok_or_else(|| {
        refusal(
            "MissingWarpStore",
            "project warp store missing from runtime",
        )
    })?;

    verify_project_root(store, project, root_node_id)?;

    let attachments = collect_attachments(store, root_node_id)?;
    let frontier_tick = frontier.frontier_tick().as_u64();
    let ticks = collect_ticks(host, worldline_id, frontier_tick, genesis_state_root)?;

    let state_root = frontier.state().state_root();
    if let Some(last_tick) = ticks.last() {
        if last_tick.state_root_after != state_root {
            return Err(refusal(
                "StateRootMismatch",
                "provenance tip state_root diverges from live worldline state_root",
            ));
        }
    } else if state_root != genesis_state_root {
        return Err(refusal(
            "GenesisStateRootMismatch",
            "tick-0 worldline state_root diverges from genesis state_root",
        ));
    }

    let head = VerifiedHead {
        project: project.clone(),
        warp_id,
        worldline_id,
        root_node_id,
        worldline_tick: frontier_tick,
        state_root,
        commit_hash: ticks.last().map(|t| t.commit_hash),
        attachment_count: attachments.len(),
    };

    Ok(ProjectProjection {
        head,
        attachments,
        ticks,
    })
}

fn verify_project_root(
    store: &GraphStore,
    project: &ProjectName,
    root_node_id: NodeId,
) -> Result<(), HostRefusal> {
    let root_record = store
        .node(&root_node_id)
        .ok_or_else(|| refusal("MissingProjectRoot", "ProjectRoot node missing from store"))?;
    if root_record.ty != ty_id(TY_PROJECT_ROOT) {
        return Err(refusal(
            "CorruptProjectRoot",
            "ProjectRoot node has unexpected type",
        ));
    }
    let Some(AttachmentValue::Atom(atom)) = store.node_attachment(&root_node_id) else {
        return Err(refusal(
            "CorruptProjectRoot",
            "ProjectRoot node missing header atom",
        ));
    };
    if atom.type_id != ty_id(TY_ATOM_CBOR) {
        return Err(refusal(
            "CorruptProjectRoot",
            "ProjectRoot header atom has unexpected type",
        ));
    }
    let header = ProjectRootHeader::from_cbor_bytes(&atom.bytes)
        .map_err(|err| refusal("CorruptProjectRoot", err.to_string()))?;
    if &header.project != project {
        return Err(refusal(
            "ProjectNameMismatch",
            "ProjectRoot header project name does not match requested project",
        ));
    }
    Ok(())
}

fn collect_attachments(
    store: &GraphStore,
    root_node_id: NodeId,
) -> Result<Vec<AttachmentRecord>, HostRefusal> {
    let has_attachment = ty_id(EDGE_HAS_ATTACHMENT);
    let has_projected = ty_id(EDGE_HAS_PROJECTED_FILE);

    let mut revision_nodes: Vec<NodeId> = store
        .edges_from(&root_node_id)
        .filter(|edge| edge.ty == has_attachment || edge.ty == has_projected)
        .map(|edge| edge.to)
        .collect();
    revision_nodes.sort();
    revision_nodes.dedup();

    let mut records = Vec::with_capacity(revision_nodes.len());
    for rev_id in revision_nodes {
        records.push(decode_attachment_record(store, rev_id)?);
    }
    records.sort_by(|a, b| {
        a.path
            .cmp(&b.path)
            .then_with(|| a.revision.cmp(&b.revision))
            .then_with(|| a.revision_node_id.cmp(&b.revision_node_id))
    });
    Ok(records)
}

fn decode_attachment_record(
    store: &GraphStore,
    revision_node_id: NodeId,
) -> Result<AttachmentRecord, HostRefusal> {
    let node = store
        .node(&revision_node_id)
        .ok_or_else(|| refusal("CorruptGraph", "revision node missing from store"))?;
    if node.ty != ty_id(TY_AGENT_ATTACHMENT) && node.ty != ty_id(TY_PROJECTED_FILE) {
        return Err(refusal(
            "CorruptGraph",
            "revision node has unexpected node type",
        ));
    }
    let Some(AttachmentValue::Atom(rev_atom)) = store.node_attachment(&revision_node_id) else {
        return Err(refusal("CorruptGraph", "revision node missing header atom"));
    };
    let rev_header = RevisionNodeHeader::from_cbor_bytes(&rev_atom.bytes)
        .map_err(|err| refusal("CorruptGraph", format!("revision header decode: {err}")))?;

    let meta_edge_ty = ty_id(EDGE_HAS_META);
    let payload_edge_ty = ty_id(EDGE_HAS_PAYLOAD);
    let mut meta_node_id = None;
    let mut payload_node_id = None;
    for edge in store.edges_from(&revision_node_id) {
        if edge.ty == meta_edge_ty {
            meta_node_id = Some(edge.to);
        } else if edge.ty == payload_edge_ty {
            payload_node_id = Some(edge.to);
        }
    }
    let meta_node_id = meta_node_id
        .ok_or_else(|| refusal("CorruptGraph", "revision node missing EDGE_HAS_META"))?;
    let payload_node_id = payload_node_id
        .ok_or_else(|| refusal("CorruptGraph", "revision node missing EDGE_HAS_PAYLOAD"))?;

    let meta_node = store
        .node(&meta_node_id)
        .ok_or_else(|| refusal("CorruptGraph", "AttachmentMeta node missing"))?;
    if meta_node.ty != ty_id(TY_ATTACHMENT_META) {
        return Err(refusal(
            "CorruptGraph",
            "AttachmentMeta node has unexpected type",
        ));
    }
    let Some(AttachmentValue::Atom(meta_atom)) = store.node_attachment(&meta_node_id) else {
        return Err(refusal("CorruptGraph", "AttachmentMeta atom missing"));
    };
    let meta = AttachmentMetadata::from_cbor_bytes(&meta_atom.bytes)
        .map_err(|err| refusal("CorruptGraph", format!("AttachmentMetadata decode: {err}")))?;

    let payload_node = store
        .node(&payload_node_id)
        .ok_or_else(|| refusal("CorruptGraph", "AttachmentPayload node missing"))?;
    if payload_node.ty != ty_id(TY_ATTACHMENT_PAYLOAD) {
        return Err(refusal(
            "CorruptGraph",
            "AttachmentPayload node has unexpected type",
        ));
    }
    let Some(AttachmentValue::Atom(payload_atom)) = store.node_attachment(&payload_node_id) else {
        return Err(refusal("CorruptGraph", "AttachmentPayload atom missing"));
    };
    let observed_digest = atom_attachment_digest(payload_atom.type_id, &payload_atom.bytes);
    let observed_len = u64::try_from(payload_atom.bytes.len())
        .map_err(|_| refusal("CorruptGraph", "payload byte length overflow"))?;
    if observed_digest != meta.payload_digest
        || observed_digest != rev_header.payload_digest
        || observed_len != meta.byte_length
        || rev_header.revision != meta.revision
    {
        return Err(refusal(
            "CorruptGraph",
            "attachment payload digest/length/revision mismatch across graph nodes",
        ));
    }

    Ok(AttachmentRecord {
        revision_node_id,
        meta_node_id,
        payload_node_id,
        path: meta.path,
        revision: meta.revision,
        media_type: meta.media_type,
        origin: meta.origin,
        payload_atom_type: payload_atom.type_id,
        byte_length: meta.byte_length,
        payload_digest: meta.payload_digest,
        parent_node_id: meta.parent_node_id,
    })
}

fn collect_ticks(
    host: &TrustedRuntimeHost,
    worldline_id: WorldlineId,
    frontier_tick: u64,
    genesis_state_root: Hash,
) -> Result<Vec<ProjectTickRecord>, HostRefusal> {
    let cap = usize::try_from(frontier_tick)
        .map_err(|_| refusal("TickOverflow", "frontier tick exceeds usize"))?;
    let mut ticks = Vec::with_capacity(cap);
    let mut prev_root = genesis_state_root;
    for raw_tick in 0..frontier_tick {
        let wl_tick = WorldlineTick::from_raw(raw_tick);
        let entry = host
            .provenance()
            .entry(worldline_id, wl_tick)
            .map_err(|err| {
                refusal(
                    "MissingProvenanceEntry",
                    format!("missing provenance entry at tick {raw_tick}: {err}"),
                )
            })?;
        let tick_after = raw_tick
            .checked_add(1)
            .ok_or_else(|| refusal("TickOverflow", "worldline tick overflow"))?;
        let patch_digest = entry.expected.patch_digest;
        ticks.push(ProjectTickRecord {
            worldline_tick: tick_after,
            commit_hash: entry.expected.commit_hash,
            state_root_before: prev_root,
            state_root_after: entry.expected.state_root,
            patch_digest,
        });
        prev_root = entry.expected.state_root;
    }
    Ok(ticks)
}

pub(crate) fn refusal(code: &'static str, detail: impl Into<String>) -> HostRefusal {
    HostRefusal {
        code,
        detail: detail.into(),
    }
}
