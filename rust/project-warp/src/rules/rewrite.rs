//! Observed Echo `warp-core` rewrite rules and canonical CBOR EINT command payloads for Desk
//! Project revisions.

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use warp_core::{
    AtomPayload, AttachmentKey, AttachmentValue, ConflictPolicy, EdgeRecord, Engine,
    ExecutionGraphView, Footprint, GraphView, Hash, NodeId, NodeKey, NodeRecord, PatternGraph,
    RewriteRule, RuleExecutor, TickDelta, TypeId, WarpId, WarpOp, eint_vars_for_op,
    matches_eint_op, observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use super::batch_rewrite::commit_projection_batch_rule;
use super::{CMD_ATTACH_AGENT_REVISION, CMD_PROJECT_READ_ONLY_FILE};
use crate::error::KernelError;
use crate::schema::{
    EDGE_HAS_ATTACHMENT, EDGE_HAS_META, EDGE_HAS_PAYLOAD, EDGE_HAS_PROJECTED_FILE,
    EDGE_PREV_REVISION, TY_AGENT_ATTACHMENT, TY_ATOM_CBOR, TY_ATTACHMENT_META,
    TY_ATTACHMENT_PAYLOAD, TY_PROJECTED_FILE, TY_PROJECTION_MANIFEST, TY_PROJECTION_MANIFEST_META,
    content_addressed_edge_id, ty_id,
};

/// EINT operation ID for [`CMD_ATTACH_AGENT_REVISION`].
pub const OP_ATTACH_AGENT_REVISION: u32 = 0x5052_0001;
/// EINT operation ID for [`CMD_PROJECT_READ_ONLY_FILE`].
pub const OP_PROJECT_READ_ONLY_FILE: u32 = 0x5052_0002;

/// Canonical CBOR command payload carried inside an EINT envelope for both project rewrite rules.
pub(super) struct CommitRevisionVars {
    pub(super) root_node_id: NodeId,
    pub(super) revision_node_id: NodeId,
    pub(super) revision_node_type: TypeId,
    pub(super) root_edge_type: TypeId,
    pub(super) revision_header_cbor: Vec<u8>,
    pub(super) meta_node_id: NodeId,
    pub(super) meta_cbor: Vec<u8>,
    pub(super) payload_node_id: NodeId,
    pub(super) payload_atom_type: TypeId,
    pub(super) payload_bytes: Vec<u8>,
    pub(super) parent_node_id: Option<NodeId>,
}

impl CommitRevisionVars {
    pub(super) fn encode_cbor(&self) -> Result<Vec<u8>, KernelError> {
        let parent = match self.parent_node_id {
            Some(id) => CanonicalValueV1::Bytes(id.0.to_vec()),
            None => CanonicalValueV1::Null,
        };
        let value = CanonicalValueV1::Map(vec![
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
            (
                CanonicalValueV1::Text("revision_node_type".to_owned()),
                CanonicalValueV1::Bytes(self.revision_node_type.0.to_vec()),
            ),
            (
                CanonicalValueV1::Text("root_edge_type".to_owned()),
                CanonicalValueV1::Bytes(self.root_edge_type.0.to_vec()),
            ),
            (
                CanonicalValueV1::Text("root_node_id".to_owned()),
                CanonicalValueV1::Bytes(self.root_node_id.0.to_vec()),
            ),
        ]);
        encode_canonical_cbor_v1(&value).map_err(|err| KernelError::Atom(err.into()))
    }

    pub(super) fn decode_cbor(bytes: &[u8]) -> Option<Self> {
        let CanonicalValueV1::Map(entries) = decode_canonical_cbor_v1(bytes).ok()? else {
            return None;
        };
        let get = |key: &str| {
            entries.iter().find_map(|(k, v)| match k {
                CanonicalValueV1::Text(name) if name == key => Some(v),
                _ => None,
            })
        };
        let get_bytes = |key: &str| match get(key)? {
            CanonicalValueV1::Bytes(b) => Some(b.clone()),
            _ => None,
        };
        let get_b32 = |key: &str| -> Option<[u8; 32]> { get_bytes(key)?.try_into().ok() };
        let parent_node_id = match get("parent_node_id")? {
            CanonicalValueV1::Null => None,
            CanonicalValueV1::Bytes(b) => Some(NodeId(b.as_slice().try_into().ok()?)),
            _ => return None,
        };
        Some(Self {
            root_node_id: NodeId(get_b32("root_node_id")?),
            revision_node_id: NodeId(get_b32("revision_node_id")?),
            revision_node_type: TypeId(get_b32("revision_node_type")?),
            root_edge_type: TypeId(get_b32("root_edge_type")?),
            revision_header_cbor: get_bytes("revision_header_cbor")?,
            meta_node_id: NodeId(get_b32("meta_node_id")?),
            meta_cbor: get_bytes("meta_cbor")?,
            payload_node_id: NodeId(get_b32("payload_node_id")?),
            payload_atom_type: TypeId(get_b32("payload_atom_type")?),
            payload_bytes: get_bytes("payload_bytes")?,
            parent_node_id,
        })
    }
}

pub(super) fn rule_id_for_name(name: &str) -> Hash {
    *blake3::hash(name.as_bytes()).as_bytes()
}

pub(super) fn register_project_rules(engine: &mut Engine) -> Result<(), KernelError> {
    let rules = [
        RewriteRule {
            id: rule_id_for_name(CMD_ATTACH_AGENT_REVISION),
            name: CMD_ATTACH_AGENT_REVISION,
            left: PatternGraph { nodes: Vec::new() },
            matcher: matches_attach_agent_revision,
            executor: RuleExecutor::observed(execute_attach_agent_revision),
            compute_footprint: footprint_attach_agent_revision,
            factor_mask: 0,
            conflict_policy: ConflictPolicy::Abort,
            join_fn: None,
        },
        RewriteRule {
            id: rule_id_for_name(CMD_PROJECT_READ_ONLY_FILE),
            name: CMD_PROJECT_READ_ONLY_FILE,
            left: PatternGraph { nodes: Vec::new() },
            matcher: matches_project_read_only_file,
            executor: RuleExecutor::observed(execute_project_read_only_file),
            compute_footprint: footprint_project_read_only_file,
            factor_mask: 0,
            conflict_policy: ConflictPolicy::Abort,
            join_fn: None,
        },
        commit_projection_batch_rule(),
    ];
    for rule in rules {
        engine
            .register_rule(rule)
            .map_err(|err| KernelError::Engine {
                stage: "register_rule",
                detail: err.to_string(),
            })?;
    }
    Ok(())
}

pub(super) fn is_readonly_projected_node_type(ty: TypeId) -> bool {
    ty == ty_id(TY_PROJECTED_FILE)
        || ty == ty_id(TY_PROJECTION_MANIFEST)
        || ty == ty_id(TY_PROJECTION_MANIFEST_META)
}

fn matches_attach_agent_revision(view: GraphView<'_>, scope: &NodeId) -> bool {
    if !matches_eint_op(view, scope, OP_ATTACH_AGENT_REVISION) {
        return false;
    }
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_ATTACH_AGENT_REVISION) else {
        return false;
    };
    let Some(vars) = CommitRevisionVars::decode_cbor(vars_bytes) else {
        return false;
    };
    if vars.revision_node_type != ty_id(TY_AGENT_ATTACHMENT)
        || vars.root_edge_type != ty_id(EDGE_HAS_ATTACHMENT)
    {
        return false;
    }
    for target in [
        vars.revision_node_id,
        vars.meta_node_id,
        vars.payload_node_id,
    ] {
        if let Some(rec) = view.node(&target)
            && is_readonly_projected_node_type(rec.ty)
        {
            return false;
        }
    }
    if let Some(parent) = vars.parent_node_id {
        let Some(parent_rec) = view.node(&parent) else {
            return false;
        };
        if parent_rec.ty != ty_id(TY_AGENT_ATTACHMENT) {
            return false;
        }
    }
    true
}

fn matches_project_read_only_file(view: GraphView<'_>, scope: &NodeId) -> bool {
    if !matches_eint_op(view, scope, OP_PROJECT_READ_ONLY_FILE) {
        return false;
    }
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_PROJECT_READ_ONLY_FILE) else {
        return false;
    };
    let Some(vars) = CommitRevisionVars::decode_cbor(vars_bytes) else {
        return false;
    };
    vars.revision_node_type == ty_id(TY_PROJECTED_FILE)
        && vars.root_edge_type == ty_id(EDGE_HAS_PROJECTED_FILE)
}

fn footprint_attach_agent_revision(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    footprint_commit_revision(view, scope, OP_ATTACH_AGENT_REVISION)
}

fn footprint_project_read_only_file(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    footprint_commit_revision(view, scope, OP_PROJECT_READ_ONLY_FILE)
}

fn execute_attach_agent_revision(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    execute_commit_revision(view, scope, OP_ATTACH_AGENT_REVISION, delta);
}

fn execute_project_read_only_file(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    execute_commit_revision(view, scope, OP_PROJECT_READ_ONLY_FILE, delta);
}

fn footprint_commit_revision(view: GraphView<'_>, scope: &NodeId, op_id: u32) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, op_id) else {
        return fp;
    };
    let Some(vars) = CommitRevisionVars::decode_cbor(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();

    fp.n_read.insert_with_warp(warp_id, vars.root_node_id);
    if let Some(parent) = vars.parent_node_id {
        fp.n_read.insert_with_warp(warp_id, parent);
    }

    for node_id in [
        vars.payload_node_id,
        vars.meta_node_id,
        vars.revision_node_id,
    ] {
        let key = NodeKey {
            warp_id,
            local_id: node_id,
        };
        fp.n_read.insert(key);
        fp.n_write.insert(key);
        fp.a_write.insert(AttachmentKey::node_alpha(key));
    }

    let edge_meta = content_addressed_edge_id(
        warp_id,
        vars.revision_node_id,
        ty_id(EDGE_HAS_META),
        vars.meta_node_id,
    );
    let edge_payload = content_addressed_edge_id(
        warp_id,
        vars.revision_node_id,
        ty_id(EDGE_HAS_PAYLOAD),
        vars.payload_node_id,
    );
    let edge_root = content_addressed_edge_id(
        warp_id,
        vars.root_node_id,
        vars.root_edge_type,
        vars.revision_node_id,
    );

    fp.n_write.insert_with_warp(warp_id, vars.root_node_id);
    fp.e_write.insert_with_warp(warp_id, edge_meta);
    fp.e_write.insert_with_warp(warp_id, edge_payload);
    fp.e_write.insert_with_warp(warp_id, edge_root);

    if let Some(parent) = vars.parent_node_id {
        let edge_parent = content_addressed_edge_id(
            warp_id,
            vars.revision_node_id,
            ty_id(EDGE_PREV_REVISION),
            parent,
        );
        fp.e_write.insert_with_warp(warp_id, edge_parent);
    }

    fp
}

fn execute_commit_revision(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    op_id: u32,
    delta: &mut TickDelta,
) {
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, op_id) else {
        return;
    };
    let Some(vars) = CommitRevisionVars::decode_cbor(vars_bytes) else {
        return;
    };
    if view.node(&vars.root_node_id).is_none() {
        return;
    }
    if op_id == OP_ATTACH_AGENT_REVISION {
        if vars.revision_node_type != ty_id(TY_AGENT_ATTACHMENT)
            || vars.root_edge_type != ty_id(EDGE_HAS_ATTACHMENT)
        {
            return;
        }
        for target in [
            vars.revision_node_id,
            vars.meta_node_id,
            vars.payload_node_id,
        ] {
            if let Some(rec) = view.node(&target)
                && is_readonly_projected_node_type(rec.ty)
            {
                return;
            }
        }
    }
    if let Some(parent) = vars.parent_node_id {
        let Some(parent_record) = view.node(&parent) else {
            return;
        };
        if op_id == OP_ATTACH_AGENT_REVISION {
            if parent_record.ty != ty_id(TY_AGENT_ATTACHMENT) {
                return;
            }
        } else if parent_record.ty != ty_id(TY_AGENT_ATTACHMENT)
            && parent_record.ty != ty_id(TY_PROJECTED_FILE)
        {
            return;
        }
    }

    let warp_id = view.warp_id();
    emit_node_with_atom(
        delta,
        warp_id,
        vars.payload_node_id,
        ty_id(TY_ATTACHMENT_PAYLOAD),
        vars.payload_atom_type,
        vars.payload_bytes,
    );
    emit_node_with_atom(
        delta,
        warp_id,
        vars.meta_node_id,
        ty_id(TY_ATTACHMENT_META),
        ty_id(TY_ATOM_CBOR),
        vars.meta_cbor,
    );
    emit_node_with_atom(
        delta,
        warp_id,
        vars.revision_node_id,
        vars.revision_node_type,
        ty_id(TY_ATOM_CBOR),
        vars.revision_header_cbor,
    );

    emit_content_edge(
        delta,
        warp_id,
        vars.revision_node_id,
        ty_id(EDGE_HAS_META),
        vars.meta_node_id,
    );
    emit_content_edge(
        delta,
        warp_id,
        vars.revision_node_id,
        ty_id(EDGE_HAS_PAYLOAD),
        vars.payload_node_id,
    );
    if let Some(parent) = vars.parent_node_id {
        emit_content_edge(
            delta,
            warp_id,
            vars.revision_node_id,
            ty_id(EDGE_PREV_REVISION),
            parent,
        );
    }
    emit_content_edge(
        delta,
        warp_id,
        vars.root_node_id,
        vars.root_edge_type,
        vars.revision_node_id,
    );
}

pub(super) fn emit_node_with_atom(
    delta: &mut TickDelta,
    warp_id: WarpId,
    node_id: NodeId,
    node_type: TypeId,
    atom_type: TypeId,
    atom_bytes: Vec<u8>,
) {
    let key = NodeKey {
        warp_id,
        local_id: node_id,
    };
    delta.emit(WarpOp::UpsertNode {
        node: key,
        record: NodeRecord { ty: node_type },
    });
    delta.emit(WarpOp::SetAttachment {
        key: AttachmentKey::node_alpha(key),
        value: Some(AttachmentValue::Atom(AtomPayload::new(
            atom_type,
            atom_bytes.into(),
        ))),
    });
}

pub(super) fn emit_content_edge(
    delta: &mut TickDelta,
    warp_id: WarpId,
    from: NodeId,
    edge_type: TypeId,
    to: NodeId,
) {
    delta.emit(WarpOp::UpsertEdge {
        warp_id,
        record: EdgeRecord {
            id: content_addressed_edge_id(warp_id, from, edge_type, to),
            from,
            to,
            ty: edge_type,
        },
    });
}
