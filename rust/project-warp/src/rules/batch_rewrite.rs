//! Observed Echo `warp-core` rewrite rule (`CMD_COMMIT_PROJECTION_BATCH`) for committing an
//! entire multi-file disk projection snapshot and active projection manifest atomically in one
//! Echo tick.

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use warp_core::{
    AttachmentKey, ConflictPolicy, EdgeKey, ExecutionGraphView, Footprint, GraphView, NodeId,
    PatternGraph, RewriteRule, RuleExecutor, TickDelta, TypeId, WarpOp, eint_vars_for_op,
    matches_eint_op, observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use super::CMD_COMMIT_PROJECTION_BATCH;
use super::rewrite::{emit_content_edge, emit_node_with_atom, rule_id_for_name};
use crate::error::KernelError;
use crate::schema::{
    EDGE_HAS_MANIFEST, EDGE_HAS_META, EDGE_HAS_PAYLOAD, EDGE_HAS_PROJECTED_FILE,
    EDGE_PREV_MANIFEST, EDGE_PREV_REVISION, TY_AGENT_ATTACHMENT, TY_ATOM_CBOR, TY_ATTACHMENT_META,
    TY_ATTACHMENT_PAYLOAD, TY_PROJECT_ROOT, TY_PROJECTED_FILE, TY_PROJECTION_MANIFEST,
    TY_PROJECTION_MANIFEST_META, content_addressed_edge_id, ty_id,
};

/// EINT operation ID for [`CMD_COMMIT_PROJECTION_BATCH`].
pub const OP_COMMIT_PROJECTION_BATCH: u32 = 0x5052_0003;

/// Staged canonical payloads for one newly added or updated `TY_PROJECTED_FILE` revision.
pub(crate) struct StagedProjectedFileVars {
    pub(crate) revision_node_id: NodeId,
    pub(crate) revision_header_cbor: Vec<u8>,
    pub(crate) meta_node_id: NodeId,
    pub(crate) meta_cbor: Vec<u8>,
    pub(crate) payload_node_id: NodeId,
    pub(crate) payload_atom_type: TypeId,
    pub(crate) payload_bytes: Vec<u8>,
    pub(crate) parent_node_id: Option<NodeId>,
}

/// Canonical CBOR EINT command payload for committing a multi-file disk projection snapshot and
/// replacing the active `ProjectRoot -> ProjectionManifest` edge atomically in one Echo tick.
pub(crate) struct CommitProjectionBatchVars {
    pub(crate) root_node_id: NodeId,
    pub(crate) prev_manifest_id: Option<NodeId>,
    pub(crate) manifest_node_id: NodeId,
    pub(crate) manifest_header_cbor: Vec<u8>,
    pub(crate) manifest_meta_node_id: NodeId,
    pub(crate) manifest_meta_cbor: Vec<u8>,
    pub(crate) active_revision_node_ids: Vec<NodeId>,
    pub(crate) staged_files: Vec<StagedProjectedFileVars>,
}

impl CommitProjectionBatchVars {
    pub(crate) fn encode_cbor(&self) -> Result<Vec<u8>, KernelError> {
        let prev = match self.prev_manifest_id {
            Some(id) => CanonicalValueV1::Bytes(id.0.to_vec()),
            None => CanonicalValueV1::Null,
        };
        let active_ids = self
            .active_revision_node_ids
            .iter()
            .map(|id| CanonicalValueV1::Bytes(id.0.to_vec()))
            .collect();
        let staged = self
            .staged_files
            .iter()
            .map(StagedProjectedFileVars::to_cbor_value)
            .collect();
        let value = CanonicalValueV1::Map(vec![
            (
                CanonicalValueV1::Text("active_revision_node_ids".to_owned()),
                CanonicalValueV1::Array(active_ids),
            ),
            (
                CanonicalValueV1::Text("manifest_header_cbor".to_owned()),
                CanonicalValueV1::Bytes(self.manifest_header_cbor.clone()),
            ),
            (
                CanonicalValueV1::Text("manifest_meta_cbor".to_owned()),
                CanonicalValueV1::Bytes(self.manifest_meta_cbor.clone()),
            ),
            (
                CanonicalValueV1::Text("manifest_meta_node_id".to_owned()),
                CanonicalValueV1::Bytes(self.manifest_meta_node_id.0.to_vec()),
            ),
            (
                CanonicalValueV1::Text("manifest_node_id".to_owned()),
                CanonicalValueV1::Bytes(self.manifest_node_id.0.to_vec()),
            ),
            (CanonicalValueV1::Text("prev_manifest_id".to_owned()), prev),
            (
                CanonicalValueV1::Text("root_node_id".to_owned()),
                CanonicalValueV1::Bytes(self.root_node_id.0.to_vec()),
            ),
            (
                CanonicalValueV1::Text("staged_files".to_owned()),
                CanonicalValueV1::Array(staged),
            ),
        ]);
        encode_canonical_cbor_v1(&value).map_err(|err| KernelError::Atom(err.into()))
    }

    pub(crate) fn decode_cbor(bytes: &[u8]) -> Option<Self> {
        let CanonicalValueV1::Map(entries) = decode_canonical_cbor_v1(bytes).ok()? else {
            return None;
        };
        let prev_manifest_id = match map_get(&entries, "prev_manifest_id")? {
            CanonicalValueV1::Null => None,
            CanonicalValueV1::Bytes(b) => Some(NodeId(b.as_slice().try_into().ok()?)),
            _ => return None,
        };
        let CanonicalValueV1::Array(raw_active) = map_get(&entries, "active_revision_node_ids")?
        else {
            return None;
        };
        let mut active_revision_node_ids = Vec::with_capacity(raw_active.len());
        for item in raw_active {
            let CanonicalValueV1::Bytes(b) = item else {
                return None;
            };
            active_revision_node_ids.push(NodeId(b.as_slice().try_into().ok()?));
        }

        let CanonicalValueV1::Array(raw_staged) = map_get(&entries, "staged_files")? else {
            return None;
        };
        let mut staged_files = Vec::with_capacity(raw_staged.len());
        for item in raw_staged {
            staged_files.push(StagedProjectedFileVars::from_cbor_value(item)?);
        }

        Some(Self {
            root_node_id: NodeId(map_b32(&entries, "root_node_id")?),
            prev_manifest_id,
            manifest_node_id: NodeId(map_b32(&entries, "manifest_node_id")?),
            manifest_header_cbor: map_bytes(&entries, "manifest_header_cbor")?,
            manifest_meta_node_id: NodeId(map_b32(&entries, "manifest_meta_node_id")?),
            manifest_meta_cbor: map_bytes(&entries, "manifest_meta_cbor")?,
            active_revision_node_ids,
            staged_files,
        })
    }
}

impl StagedProjectedFileVars {
    fn to_cbor_value(&self) -> CanonicalValueV1 {
        let parent = match self.parent_node_id {
            Some(id) => CanonicalValueV1::Bytes(id.0.to_vec()),
            None => CanonicalValueV1::Null,
        };
        CanonicalValueV1::Map(vec![
            (
                CanonicalValueV1::Text("meta_cbor".to_owned()),
                CanonicalValueV1::Bytes(self.meta_cbor.clone()),
            ),
            (
                CanonicalValueV1::Text("meta_node_id".to_owned()),
                CanonicalValueV1::Bytes(self.meta_node_id.0.to_vec()),
            ),
            (CanonicalValueV1::Text("parent_node_id".to_owned()), parent),
            (
                CanonicalValueV1::Text("payload_atom_type".to_owned()),
                CanonicalValueV1::Bytes(self.payload_atom_type.0.to_vec()),
            ),
            (
                CanonicalValueV1::Text("payload_bytes".to_owned()),
                CanonicalValueV1::Bytes(self.payload_bytes.clone()),
            ),
            (
                CanonicalValueV1::Text("payload_node_id".to_owned()),
                CanonicalValueV1::Bytes(self.payload_node_id.0.to_vec()),
            ),
            (
                CanonicalValueV1::Text("revision_header_cbor".to_owned()),
                CanonicalValueV1::Bytes(self.revision_header_cbor.clone()),
            ),
            (
                CanonicalValueV1::Text("revision_node_id".to_owned()),
                CanonicalValueV1::Bytes(self.revision_node_id.0.to_vec()),
            ),
        ])
    }

    fn from_cbor_value(value: &CanonicalValueV1) -> Option<Self> {
        let CanonicalValueV1::Map(entries) = value else {
            return None;
        };
        let parent_node_id = match map_get(entries, "parent_node_id")? {
            CanonicalValueV1::Null => None,
            CanonicalValueV1::Bytes(b) => Some(NodeId(b.as_slice().try_into().ok()?)),
            _ => return None,
        };
        Some(Self {
            revision_node_id: NodeId(map_b32(entries, "revision_node_id")?),
            revision_header_cbor: map_bytes(entries, "revision_header_cbor")?,
            meta_node_id: NodeId(map_b32(entries, "meta_node_id")?),
            meta_cbor: map_bytes(entries, "meta_cbor")?,
            payload_node_id: NodeId(map_b32(entries, "payload_node_id")?),
            payload_atom_type: TypeId(map_b32(entries, "payload_atom_type")?),
            payload_bytes: map_bytes(entries, "payload_bytes")?,
            parent_node_id,
        })
    }
}

pub(super) fn commit_projection_batch_rule() -> RewriteRule {
    RewriteRule {
        id: rule_id_for_name(CMD_COMMIT_PROJECTION_BATCH),
        name: CMD_COMMIT_PROJECTION_BATCH,
        left: PatternGraph { nodes: Vec::new() },
        matcher: matches_commit_projection_batch,
        executor: RuleExecutor::observed(execute_commit_projection_batch),
        compute_footprint: footprint_commit_projection_batch,
        factor_mask: 0,
        conflict_policy: ConflictPolicy::Abort,
        join_fn: None,
    }
}

fn matches_commit_projection_batch(view: GraphView<'_>, scope: &NodeId) -> bool {
    if !matches_eint_op(view, scope, OP_COMMIT_PROJECTION_BATCH) {
        return false;
    }
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_COMMIT_PROJECTION_BATCH) else {
        return false;
    };
    let Some(vars) = CommitProjectionBatchVars::decode_cbor(vars_bytes) else {
        return false;
    };
    let Some(root_record) = view.node(&vars.root_node_id) else {
        return false;
    };
    if root_record.ty != ty_id(TY_PROJECT_ROOT) {
        return false;
    }
    if let Some(prev) = vars.prev_manifest_id {
        let Some(prev_record) = view.node(&prev) else {
            return false;
        };
        if prev_record.ty != ty_id(TY_PROJECTION_MANIFEST) {
            return false;
        }
    }
    for file in &vars.staged_files {
        if let Some(parent) = file.parent_node_id {
            let Some(parent_rec) = view.node(&parent) else {
                return false;
            };
            if parent_rec.ty != ty_id(TY_PROJECTED_FILE) {
                return false;
            }
        }
        if let Some(existing) = view.node(&file.revision_node_id)
            && existing.ty == ty_id(TY_AGENT_ATTACHMENT)
        {
            return false;
        }
    }
    true
}

fn footprint_commit_projection_batch(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_COMMIT_PROJECTION_BATCH) else {
        return fp;
    };
    let Some(vars) = CommitProjectionBatchVars::decode_cbor(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();

    fp.n_read.insert_with_warp(warp_id, vars.root_node_id);
    fp.n_write.insert_with_warp(warp_id, vars.root_node_id);

    if let Some(prev) = vars.prev_manifest_id {
        declare_prev_manifest_footprint(
            &mut fp,
            warp_id,
            vars.root_node_id,
            vars.manifest_node_id,
            prev,
        );
    }
    for file in &vars.staged_files {
        declare_staged_file_footprint(&mut fp, warp_id, file);
    }
    declare_manifest_footprint(&mut fp, warp_id, &vars);
    fp
}

fn declare_prev_manifest_footprint(
    fp: &mut Footprint,
    warp_id: warp_core::WarpId,
    root_node_id: NodeId,
    manifest_node_id: NodeId,
    prev: NodeId,
) {
    fp.n_read.insert_with_warp(warp_id, prev);
    let old_edge = content_addressed_edge_id(warp_id, root_node_id, ty_id(EDGE_HAS_MANIFEST), prev);
    fp.e_write.insert_with_warp(warp_id, old_edge);
    fp.a_write.insert(AttachmentKey::edge_beta(EdgeKey {
        warp_id,
        local_id: old_edge,
    }));
    let prev_edge =
        content_addressed_edge_id(warp_id, manifest_node_id, ty_id(EDGE_PREV_MANIFEST), prev);
    fp.e_write.insert_with_warp(warp_id, prev_edge);
}

fn declare_staged_file_footprint(
    fp: &mut Footprint,
    warp_id: warp_core::WarpId,
    file: &StagedProjectedFileVars,
) {
    fp.n_read.insert_with_warp(warp_id, file.revision_node_id);
    if let Some(parent) = file.parent_node_id {
        fp.n_read.insert_with_warp(warp_id, parent);
        let edge_prev = content_addressed_edge_id(
            warp_id,
            file.revision_node_id,
            ty_id(EDGE_PREV_REVISION),
            parent,
        );
        fp.e_write.insert_with_warp(warp_id, edge_prev);
    }
    for node_id in [
        file.payload_node_id,
        file.meta_node_id,
        file.revision_node_id,
    ] {
        let key = warp_core::NodeKey {
            warp_id,
            local_id: node_id,
        };
        fp.n_write.insert(key);
        fp.a_write.insert(AttachmentKey::node_alpha(key));
    }
    let edge_meta = content_addressed_edge_id(
        warp_id,
        file.revision_node_id,
        ty_id(EDGE_HAS_META),
        file.meta_node_id,
    );
    let edge_payload = content_addressed_edge_id(
        warp_id,
        file.revision_node_id,
        ty_id(EDGE_HAS_PAYLOAD),
        file.payload_node_id,
    );
    fp.e_write.insert_with_warp(warp_id, edge_meta);
    fp.e_write.insert_with_warp(warp_id, edge_payload);
}

fn declare_manifest_footprint(
    fp: &mut Footprint,
    warp_id: warp_core::WarpId,
    vars: &CommitProjectionBatchVars,
) {
    for node_id in [vars.manifest_meta_node_id, vars.manifest_node_id] {
        let key = warp_core::NodeKey {
            warp_id,
            local_id: node_id,
        };
        fp.n_write.insert(key);
        fp.a_write.insert(AttachmentKey::node_alpha(key));
    }
    let edge_manifest_meta = content_addressed_edge_id(
        warp_id,
        vars.manifest_node_id,
        ty_id(EDGE_HAS_META),
        vars.manifest_meta_node_id,
    );
    let edge_root_manifest = content_addressed_edge_id(
        warp_id,
        vars.root_node_id,
        ty_id(EDGE_HAS_MANIFEST),
        vars.manifest_node_id,
    );
    fp.e_write.insert_with_warp(warp_id, edge_manifest_meta);
    fp.e_write.insert_with_warp(warp_id, edge_root_manifest);
    for rev_id in &vars.active_revision_node_ids {
        let edge_proj = content_addressed_edge_id(
            warp_id,
            vars.manifest_node_id,
            ty_id(EDGE_HAS_PROJECTED_FILE),
            *rev_id,
        );
        fp.e_write.insert_with_warp(warp_id, edge_proj);
    }
}

fn execute_commit_projection_batch(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_COMMIT_PROJECTION_BATCH)
    else {
        return;
    };
    let Some(vars) = CommitProjectionBatchVars::decode_cbor(vars_bytes) else {
        return;
    };
    if !verify_execution_preconditions(view, &vars) {
        return;
    }

    let warp_id = view.warp_id();
    for file in vars.staged_files {
        emit_staged_projected_file(delta, warp_id, file);
    }
    emit_manifest_and_root_edges(
        delta,
        warp_id,
        vars.root_node_id,
        vars.prev_manifest_id,
        vars.manifest_node_id,
        vars.manifest_header_cbor,
        vars.manifest_meta_node_id,
        vars.manifest_meta_cbor,
        vars.active_revision_node_ids,
    );
}

fn verify_execution_preconditions(
    view: &mut ExecutionGraphView<'_, '_>,
    vars: &CommitProjectionBatchVars,
) -> bool {
    let Some(root_record) = view.node(&vars.root_node_id) else {
        return false;
    };
    if root_record.ty != ty_id(TY_PROJECT_ROOT) {
        return false;
    }
    if let Some(prev) = vars.prev_manifest_id {
        let Some(prev_record) = view.node(&prev) else {
            return false;
        };
        if prev_record.ty != ty_id(TY_PROJECTION_MANIFEST) {
            return false;
        }
    }
    for file in &vars.staged_files {
        if let Some(parent) = file.parent_node_id {
            let Some(parent_rec) = view.node(&parent) else {
                return false;
            };
            if parent_rec.ty != ty_id(TY_PROJECTED_FILE) {
                return false;
            }
        }
        if let Some(existing) = view.node(&file.revision_node_id)
            && existing.ty == ty_id(TY_AGENT_ATTACHMENT)
        {
            return false;
        }
    }
    true
}

fn emit_staged_projected_file(
    delta: &mut TickDelta,
    warp_id: warp_core::WarpId,
    file: StagedProjectedFileVars,
) {
    emit_node_with_atom(
        delta,
        warp_id,
        file.payload_node_id,
        ty_id(TY_ATTACHMENT_PAYLOAD),
        file.payload_atom_type,
        file.payload_bytes,
    );
    emit_node_with_atom(
        delta,
        warp_id,
        file.meta_node_id,
        ty_id(TY_ATTACHMENT_META),
        ty_id(TY_ATOM_CBOR),
        file.meta_cbor,
    );
    emit_node_with_atom(
        delta,
        warp_id,
        file.revision_node_id,
        ty_id(TY_PROJECTED_FILE),
        ty_id(TY_ATOM_CBOR),
        file.revision_header_cbor,
    );
    emit_content_edge(
        delta,
        warp_id,
        file.revision_node_id,
        ty_id(EDGE_HAS_META),
        file.meta_node_id,
    );
    emit_content_edge(
        delta,
        warp_id,
        file.revision_node_id,
        ty_id(EDGE_HAS_PAYLOAD),
        file.payload_node_id,
    );
    if let Some(parent) = file.parent_node_id {
        emit_content_edge(
            delta,
            warp_id,
            file.revision_node_id,
            ty_id(EDGE_PREV_REVISION),
            parent,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal emission helper taking unpacked CommitProjectionBatchVars fields"
)]
fn emit_manifest_and_root_edges(
    delta: &mut TickDelta,
    warp_id: warp_core::WarpId,
    root_node_id: NodeId,
    prev_manifest_id: Option<NodeId>,
    manifest_node_id: NodeId,
    manifest_header_cbor: Vec<u8>,
    manifest_meta_node_id: NodeId,
    manifest_meta_cbor: Vec<u8>,
    active_revision_node_ids: Vec<NodeId>,
) {
    emit_node_with_atom(
        delta,
        warp_id,
        manifest_meta_node_id,
        ty_id(TY_PROJECTION_MANIFEST_META),
        ty_id(TY_ATOM_CBOR),
        manifest_meta_cbor,
    );
    emit_node_with_atom(
        delta,
        warp_id,
        manifest_node_id,
        ty_id(TY_PROJECTION_MANIFEST),
        ty_id(TY_ATOM_CBOR),
        manifest_header_cbor,
    );
    emit_content_edge(
        delta,
        warp_id,
        manifest_node_id,
        ty_id(EDGE_HAS_META),
        manifest_meta_node_id,
    );

    if let Some(prev) = prev_manifest_id {
        emit_content_edge(
            delta,
            warp_id,
            manifest_node_id,
            ty_id(EDGE_PREV_MANIFEST),
            prev,
        );
        let old_edge =
            content_addressed_edge_id(warp_id, root_node_id, ty_id(EDGE_HAS_MANIFEST), prev);
        delta.emit(WarpOp::DeleteEdge {
            warp_id,
            from: root_node_id,
            edge_id: old_edge,
        });
    }

    for rev_id in active_revision_node_ids {
        emit_content_edge(
            delta,
            warp_id,
            manifest_node_id,
            ty_id(EDGE_HAS_PROJECTED_FILE),
            rev_id,
        );
    }

    emit_content_edge(
        delta,
        warp_id,
        root_node_id,
        ty_id(EDGE_HAS_MANIFEST),
        manifest_node_id,
    );
}

fn map_get<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Option<&'a CanonicalValueV1> {
    entries.iter().find_map(|(k, v)| match k {
        CanonicalValueV1::Text(name) if name == key => Some(v),
        _ => None,
    })
}

fn map_bytes(entries: &[(CanonicalValueV1, CanonicalValueV1)], key: &str) -> Option<Vec<u8>> {
    match map_get(entries, key)? {
        CanonicalValueV1::Bytes(b) => Some(b.clone()),
        _ => None,
    }
}

fn map_b32(entries: &[(CanonicalValueV1, CanonicalValueV1)], key: &str) -> Option<[u8; 32]> {
    map_bytes(entries, key)?.try_into().ok()
}
