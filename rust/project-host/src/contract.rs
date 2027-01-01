//! Pinned `InstalledContractPackage` for Desk Project WARP revisions executed through
//! `warp_core::TrustedRuntimeHost`.

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use echo_registry_api::{
    ArgDef, ContractArtifactVerificationPolicy, EnumDef, ObjectDef, OpDef, OpKind, RegistryInfo,
    RegistryProvider,
};
use warp_core::{
    AtomPayload, AttachmentKey, AttachmentValue, ConflictPolicy, ContractMutationHandler,
    ContractPackageIdentity, EdgeRecord, Engine, EngineBuilder, ExecutionGraphView, Footprint,
    GraphStore, GraphView, Hash, InstalledContractPackage, NodeId, NodeKey, NodeRecord,
    PatternGraph, RewriteRule, RuleExecutor, SchedulerKind, TickDelta, TypeId, WarpId, WarpOp,
    eint_vars_for_op, make_node_id, make_type_id, matches_eint_op, observed_eint_vars_for_op,
    runtime_ingress_eint_read_footprint,
};

use desk_project_warp::schema::{
    EDGE_HAS_META, EDGE_HAS_PAYLOAD, EDGE_PREV_REVISION, TY_AGENT_ATTACHMENT, TY_ATOM_CBOR,
    TY_ATTACHMENT_META, TY_ATTACHMENT_PAYLOAD, TY_PROJECTED_FILE, content_addressed_edge_id, ty_id,
};

use crate::error::HostError;

/// Canonical Echo runtime intent-kind label matched by `TrustedRuntimeHost`.
pub(crate) const EINT_INTENT_KIND_LABEL: &str = "echo.intent/eint-v1";

/// EINT operation ID for attaching an agent-produced WARP revision (`0x5052_0001`).
pub(crate) const OP_ATTACH_AGENT_REVISION: u32 = 0x5052_0001;

/// Pinned 64-hex schema digest for `desk-project-warp` contract package.
const PROJECT_CONTRACT_SCHEMA_SHA256_HEX: &str =
    "50524f4a4543545f574152505f534348454d415f56315f383435423533313030";
/// Pinned 64-hex artifact digest for `desk-project-warp` contract package.
const PROJECT_CONTRACT_ARTIFACT_HASH_HEX: &str =
    "50524f4a4543545f574152505f41525449464143545f56315f38343542353331";
/// Canonical generated-contract rule name for `OP_ATTACH_AGENT_REVISION` (`1347551233`).
const CONTRACT_CMD_ATTACH_AGENT_REVISION: &str = "cmd/contract/50524f4a4543545f574152505f534348454d415f56315f383435423533313030/1347551233/attachAgentRevision";

static VARS_ARGS: &[ArgDef] = &[ArgDef {
    name: "vars",
    ty: "CanonicalCborVars",
    required: true,
    list: false,
}];

static PROJECT_OPS: &[OpDef] = &[OpDef {
    kind: OpKind::Mutation,
    name: "attachAgentRevision",
    op_id: OP_ATTACH_AGENT_REVISION,
    args: VARS_ARGS,
    result_ty: "ProjectCommitReceipt",
    directives_json: "{}",
    footprint_certificate: None,
}];

struct ProjectContractRegistry;

impl RegistryProvider for ProjectContractRegistry {
    fn info(&self) -> RegistryInfo {
        RegistryInfo {
            echo_abi_version: 1,
            codec_id: "cbor-canon-v1",
            registry_version: 1,
            schema_sha256_hex: PROJECT_CONTRACT_SCHEMA_SHA256_HEX,
            wesley_generator_version: "echo-wesley-gen/0.1.0",
            helper_api_version: 1,
        }
    }

    fn op_by_id(&self, op_id: u32) -> Option<&'static OpDef> {
        PROJECT_OPS.iter().find(|op| op.op_id == op_id)
    }

    fn all_ops(&self) -> &'static [OpDef] {
        PROJECT_OPS
    }

    fn all_enums(&self) -> &'static [EnumDef] {
        &[]
    }

    fn all_objects(&self) -> &'static [ObjectDef] {
        &[]
    }
}

/// Canonical CBOR command payload carried inside an EINT envelope for Desk Project revisions.
pub(crate) struct CommitRevisionVars {
    pub(crate) root_node_id: NodeId,
    pub(crate) revision_node_id: NodeId,
    pub(crate) revision_node_type: TypeId,
    pub(crate) root_edge_type: TypeId,
    pub(crate) revision_header_cbor: Vec<u8>,
    pub(crate) meta_node_id: NodeId,
    pub(crate) meta_cbor: Vec<u8>,
    pub(crate) payload_node_id: NodeId,
    pub(crate) payload_atom_type: TypeId,
    pub(crate) payload_bytes: Vec<u8>,
    pub(crate) parent_node_id: Option<NodeId>,
}

impl CommitRevisionVars {
    pub(crate) fn encode_cbor(&self) -> Result<Vec<u8>, HostError> {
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
        encode_canonical_cbor_v1(&value).map_err(|err| HostError::Atom(err.into()))
    }

    fn decode_cbor(bytes: &[u8]) -> Option<Self> {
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

fn rule_id_for_name(name: &str) -> Hash {
    *blake3::hash(name.as_bytes()).as_bytes()
}

/// Builds a fresh single-worker `Engine` suitable for `TrustedRuntimeHost::new`.
pub(crate) fn build_fresh_host_engine() -> Engine {
    let mut store = GraphStore::default();
    let root = make_node_id("desk-project-trusted-host-engine-root");
    store.insert_node(
        root,
        NodeRecord {
            ty: make_type_id("world"),
        },
    );
    EngineBuilder::new(store, root)
        .scheduler(SchedulerKind::Radix)
        .workers(1)
        .build()
}

/// Builds the pinned `InstalledContractPackage` for Desk Project WARP revisions.
pub(crate) fn project_contract_package() -> InstalledContractPackage<'static> {
    static REGISTRY: ProjectContractRegistry = ProjectContractRegistry;
    InstalledContractPackage {
        identity: ContractPackageIdentity {
            package_name: "desk-project-warp",
            package_version: "0.1.0",
            artifact_hash_hex: PROJECT_CONTRACT_ARTIFACT_HASH_HEX,
        },
        registry: &REGISTRY,
        verification_policy: ContractArtifactVerificationPolicy {
            echo_abi_version: 1,
            codec_id: "cbor-canon-v1",
            registry_version: 1,
            schema_sha256_hex: PROJECT_CONTRACT_SCHEMA_SHA256_HEX,
            wesley_generator_version: "echo-wesley-gen/0.1.0",
            helper_api_version: 1,
            footprint_certificates: &[],
            require_mutation_footprint_certificates: false,
        },
        mutation_handlers: vec![ContractMutationHandler {
            op_id: OP_ATTACH_AGENT_REVISION,
            rule: RewriteRule {
                id: rule_id_for_name(CONTRACT_CMD_ATTACH_AGENT_REVISION),
                name: CONTRACT_CMD_ATTACH_AGENT_REVISION,
                left: PatternGraph { nodes: Vec::new() },
                matcher: matches_attach_agent_revision,
                executor: RuleExecutor::observed(execute_attach_agent_revision),
                compute_footprint: footprint_attach_agent_revision,
                factor_mask: 0,
                conflict_policy: ConflictPolicy::Abort,
                join_fn: None,
            },
        }],
        inverse_handlers: Vec::new(),
        query_observers: Vec::new(),
    }
}

fn matches_attach_agent_revision(view: GraphView<'_>, scope: &NodeId) -> bool {
    matches_eint_op(view, scope, OP_ATTACH_AGENT_REVISION)
}

fn footprint_attach_agent_revision(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_ATTACH_AGENT_REVISION) else {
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

fn execute_attach_agent_revision(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_ATTACH_AGENT_REVISION) else {
        return;
    };
    let Some(vars) = CommitRevisionVars::decode_cbor(vars_bytes) else {
        return;
    };
    if view.node(&vars.root_node_id).is_none() {
        return;
    }
    if let Some(parent) = vars.parent_node_id {
        let Some(parent_record) = view.node(&parent) else {
            return;
        };
        if parent_record.ty != ty_id(TY_AGENT_ATTACHMENT)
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

fn emit_node_with_atom(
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

fn emit_content_edge(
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
