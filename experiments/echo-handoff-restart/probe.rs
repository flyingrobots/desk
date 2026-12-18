// SPDX-License-Identifier: Apache-2.0
// Adapted from Echo's trusted_runtime_host_loop_tests.rs at d35b68a24e35fa89bec46b2b88e59d343d1e457e.
use echo_registry_api::{
    ArgDef, ContractArtifactVerificationPolicy, ObjectDef, OpDef, OpKind, RegistryInfo,
    RegistryProvider,
};
use std::{env, fs, path::Path};
use warp_core::{
    ContinuumOccurrence, ContractMutationHandler, ContractPackageIdentity, EngineBuilder,
    GraphStore, GraphView, Hash, InboxPolicy, IngressEnvelope, IngressPayload, IngressTarget,
    IntentOutcome, NodeId, NodeRecord, OPTIC_ADMISSION_TICKET_KIND, OPTIC_ARTIFACT_HANDLE_KIND,
    OpticAdmissionTicket, OpticArtifactHandle, PatternGraph, PlaybackMode, SchedulerKind,
    TickDelta, TrustedRuntimeHost, TrustedRuntimeWalConfig, WarpOp, WorldlineId, WorldlineRuntime,
    WorldlineState, WriterHead, WriterHeadKey, make_head_id, make_intent_kind, make_node_id,
    make_type_id,
};

const SCHEMA_SHA256_HEX: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const MUTATION_OP_ID: u32 = 6001;
const RESULT_TYPE: &str = "test/reference-host/result";
const RESULT_BYTES: &[u8] = b"value=7";
const MUTATION_RULE_NAME: &str =
    "cmd/contract/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/6001/increment";
const MUTATION_RULE_ID_LABEL: &str = "rule:cmd/contract/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/6001/increment";

static INCREMENT_ARGS: &[ArgDef] = &[ArgDef {
    name: "input",
    ty: "IncrementInput",
    required: true,
    list: false,
}];

static OPS: &[OpDef] = &[OpDef {
    kind: OpKind::Mutation,
    name: "increment",
    op_id: MUTATION_OP_ID,
    args: INCREMENT_ARGS,
    result_ty: "CounterValue",
    directives_json: "{}",
    footprint_certificate: None,
}];

struct StaticRegistry;

impl RegistryProvider for StaticRegistry {
    fn info(&self) -> RegistryInfo {
        RegistryInfo {
            echo_abi_version: 1,
            codec_id: "cbor-canon-v1",
            registry_version: 1,
            schema_sha256_hex: SCHEMA_SHA256_HEX,
            wesley_generator_version: "echo-wesley-gen/0.1.0",
            helper_api_version: 1,
        }
    }

    fn op_by_id(&self, op_id: u32) -> Option<&'static OpDef> {
        OPS.iter().find(|op| op.op_id == op_id)
    }

    fn all_ops(&self) -> &'static [OpDef] {
        OPS
    }

    fn all_enums(&self) -> &'static [echo_registry_api::EnumDef] {
        &[]
    }

    fn all_objects(&self) -> &'static [ObjectDef] {
        &[]
    }
}

fn empty_engine() -> warp_core::Engine {
    let mut store = GraphStore::default();
    let root = make_node_id("root");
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

fn contract_execute(
    view: &mut warp_core::ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    if warp_core::observed_eint_vars_for_op(view, scope, MUTATION_OP_ID).is_none() {
        return;
    }
    let warp_id = view.warp_id();
    let result = result_node_id(scope);
    delta.push(WarpOp::UpsertNode {
        node: warp_core::NodeKey {
            warp_id,
            local_id: result,
        },
        record: NodeRecord {
            ty: make_type_id(RESULT_TYPE),
        },
    });
    delta.push(WarpOp::SetAttachment {
        key: warp_core::AttachmentKey::node_alpha(warp_core::NodeKey {
            warp_id,
            local_id: result,
        }),
        value: Some(warp_core::AttachmentValue::Atom(
            warp_core::AtomPayload::new(
                make_type_id(RESULT_TYPE),
                bytes::Bytes::copy_from_slice(RESULT_BYTES),
            ),
        )),
    });
}

fn contract_matches(view: GraphView<'_>, scope: &NodeId) -> bool {
    warp_core::eint_vars_for_op(view, scope, MUTATION_OP_ID).is_some()
}

fn contract_footprint(view: GraphView<'_>, scope: &NodeId) -> warp_core::Footprint {
    let mut footprint = warp_core::runtime_ingress_eint_read_footprint(view, scope);
    let warp_id = view.warp_id();
    let result = result_node_id(scope);
    footprint.n_write.insert_with_warp(warp_id, result);
    footprint
        .a_write
        .insert(warp_core::AttachmentKey::node_alpha(warp_core::NodeKey {
            warp_id,
            local_id: result,
        }));
    footprint
}

fn contract_rule() -> warp_core::RewriteRule {
    warp_core::RewriteRule {
        id: make_type_id(MUTATION_RULE_ID_LABEL).0,
        name: MUTATION_RULE_NAME,
        left: PatternGraph { nodes: vec![] },
        matcher: contract_matches,
        executor: warp_core::RuleExecutor::observed(contract_execute),
        compute_footprint: contract_footprint,
        factor_mask: 0,
        conflict_policy: warp_core::ConflictPolicy::Abort,
        join_fn: None,
    }
}

fn package() -> warp_core::InstalledContractPackage<'static> {
    static REGISTRY: StaticRegistry = StaticRegistry;
    warp_core::InstalledContractPackage {
        identity: ContractPackageIdentity {
            package_name: "reference-counter",
            package_version: "0.1.0",
            artifact_hash_hex: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        },
        registry: &REGISTRY,
        verification_policy: ContractArtifactVerificationPolicy {
            echo_abi_version: 1,
            codec_id: "cbor-canon-v1",
            registry_version: 1,
            schema_sha256_hex: SCHEMA_SHA256_HEX,
            wesley_generator_version: "echo-wesley-gen/0.1.0",
            helper_api_version: 1,
            footprint_certificates: &[],
            require_mutation_footprint_certificates: false,
        },
        mutation_handlers: vec![ContractMutationHandler {
            op_id: MUTATION_OP_ID,
            rule: contract_rule(),
        }],
        inverse_handlers: vec![],
        query_observers: vec![],
    }
}

fn runtime() -> (WorldlineRuntime, WorldlineId) {
    let mut runtime = WorldlineRuntime::new();
    let worldline_id = WorldlineId::from_bytes([1; 32]);
    runtime
        .register_worldline(worldline_id, WorldlineState::empty())
        .expect("worldline should register");
    runtime
        .register_writer_head(WriterHead::with_routing(
            WriterHeadKey {
                worldline_id,
                head_id: make_head_id("default"),
            },
            PlaybackMode::Play,
            InboxPolicy::AcceptAll,
            None,
            true,
        ))
        .expect("writer head should register");
    (runtime, worldline_id)
}

fn occurred_eint_envelope(
    worldline_id: WorldlineId,
    occurrence_key: u8,
    applied_digest: Hash,
    vars: &[u8],
) -> IngressEnvelope {
    IngressEnvelope::continuum_occurred_intent(
        IngressTarget::DefaultWriter { worldline_id },
        make_intent_kind("echo.intent/eint-v1"),
        echo_wasm_abi::pack_intent_v1(MUTATION_OP_ID, vars).expect("EINT should pack"),
        Vec::new(),
        ContinuumOccurrence::new([occurrence_key; 32], applied_digest),
    )
}

fn admission_ticket(seed: u8) -> OpticAdmissionTicket {
    OpticAdmissionTicket {
        kind: OPTIC_ADMISSION_TICKET_KIND.to_owned(),
        artifact_handle: OpticArtifactHandle {
            kind: OPTIC_ARTIFACT_HANDLE_KIND.to_owned(),
            id: format!("reference-host-{seed}"),
        },
        artifact_hash: format!("artifact-hash-{seed}"),
        operation_id: format!("operation-{seed}"),
        requirements_digest: format!("requirements-{seed}"),
        canonical_variables_digest: vec![seed],
        basis_request_digest: [seed; 32],
        aperture_request_digest: [seed.wrapping_add(1); 32],
        budget_request_digest: [seed.wrapping_add(2); 32],
        law_witness_digest: [seed.wrapping_add(3); 32],
        ticket_digest: [seed.wrapping_add(4); 32],
    }
}

fn result_node_id(scope: &NodeId) -> NodeId {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"test.reference-runtime-host.result-node");
    hasher.update(scope.as_bytes());
    NodeId(hasher.finalize().into())
}

const MAX_MEMBER_BYTES: usize = 4096;

fn host(wal: &Path) -> (TrustedRuntimeHost, WorldlineId) {
    let (runtime, worldline) = runtime();
    let mut host = TrustedRuntimeHost::new(runtime, empty_engine()).expect("initialize runtime");
    host.enable_runtime_wal(TrustedRuntimeWalConfig::filesystem(wal))
        .expect("initialize or recover filesystem WAL");
    host.register_contract_package(package())
        .expect("register synthetic contract");
    (host, worldline)
}

fn encode_handoff(instructions: &[u8], attachment: &[u8]) -> Option<Vec<u8>> {
    if instructions.len() > MAX_MEMBER_BYTES
        || attachment.len() > MAX_MEMBER_BYTES
        || std::str::from_utf8(instructions).is_err()
    {
        return None;
    }
    let mut result = b"HD01".to_vec();
    result.extend(u32::try_from(instructions.len()).ok()?.to_le_bytes());
    result.extend(instructions);
    result.extend(attachment);
    Some(result)
}

fn split_handoff(vars: &[u8]) -> Option<(&[u8], &[u8])> {
    let material = vars.strip_prefix(b"HD01")?;
    let (length, data) = material.split_at_checked(4)?;
    let end = u32::from_le_bytes(length.try_into().ok()?) as usize;
    let (instructions, attachment) = data.split_at_checked(end)?;
    (instructions.len() <= MAX_MEMBER_BYTES
        && attachment.len() <= MAX_MEMBER_BYTES
        && std::str::from_utf8(instructions).is_ok())
    .then_some((instructions, attachment))
}

fn write(wal: &Path, originals: &Path) {
    let instructions = fs::read(originals.join("instructions")).expect("fixture instructions");
    let attachment = fs::read(originals.join("attachment")).expect("fixture attachment");
    let Some(vars) = encode_handoff(&instructions, &attachment) else {
        assert!(instructions.len() > MAX_MEMBER_BYTES || attachment.len() > MAX_MEMBER_BYTES);
        println!("refused=fixture-member-limit before_echo_ingress=true");
        return;
    };
    let applied_digest = blake3::hash(&vars).into();
    let (mut host, worldline) = host(wal);
    let committed = host
        .app()
        .submit_intent_with_runtime_wal_ack(occurred_eint_envelope(
            worldline,
            1,
            applied_digest,
            &vars,
        ))
        .expect("durable submission acknowledgment");
    let pending = host
        .app()
        .submit_intent_with_runtime_wal_ack(occurred_eint_envelope(
            worldline,
            2,
            applied_digest,
            &vars,
        ))
        .expect("second occurrence submission acknowledgment");
    assert_ne!(committed.submission_id, pending.submission_id);
    host.stage_installed_contract_submission(committed.submission_id, &admission_ticket(81))
        .expect("stage installed contract");
    host.run_until_idle(4).expect("commit synthetic transition");
    let IntentOutcome::Applied { receipt, .. } =
        host.app().observe_intent_outcome(&committed.submission_id)
    else {
        panic!("expected committed receipt");
    };
    println!(
        "{} {} {}",
        hex::encode(committed.submission_id),
        hex::encode(pending.submission_id),
        hex::encode(receipt.causal_receipt_ref.identity_digest()),
    );
    // The driver kills the parked writer after recording only the expected coordinates.
    use std::io::Write;
    std::io::stdout()
        .flush()
        .expect("publish durable fixture coordinate");
    loop {
        std::thread::park();
    }
}

fn read(wal: &Path, ids: &[String], expected_receipt: &str, output: &Path) {
    let (mut host, _) = host(wal);
    let before = host.runtime_wal().expect("runtime WAL").commits().len();
    for (expected, id) in ["applied", "pending"].into_iter().zip(ids) {
        let pin: Hash = hex::decode(id)
            .expect("hex id")
            .try_into()
            .expect("32 byte ID");
        let outcome = host.app().observe_intent_outcome(&pin);
        let envelope = host
            .runtime()
            .witnessed_submission_envelope(&pin)
            .expect("recover witnessed canonical envelope");
        let IngressPayload::LocalIntent { intent_bytes, .. } = envelope.payload();
        let (op, vars) = echo_wasm_abi::unpack_intent_v1(intent_bytes).expect("EINT decode");
        assert_eq!(op, MUTATION_OP_ID);
        let (instructions, attachment) = split_handoff(vars).expect("bounded fixture decode");
        match (expected, outcome) {
            ("applied", IntentOutcome::Applied { receipt, .. }) => {
                assert_eq!(
                    hex::encode(receipt.causal_receipt_ref.identity_digest()),
                    expected_receipt,
                );
                assert_eq!(receipt.causal_receipt_ref.submission_id, pin);
                println!("applied id={id} receipt={receipt:?}");
            }
            ("pending", IntentOutcome::Pending { .. }) => println!("pending id={id}"),
            (_, other) => panic!("unexpected outcome {other:?}"),
        }
        fs::write(
            output.join(format!("{expected}.instructions")),
            instructions,
        )
        .expect("export recovered instructions");
        fs::write(output.join(format!("{expected}.attachment")), attachment)
            .expect("export recovered attachment");
    }
    let unknown = [0xff; 32];
    assert!(
        host.runtime()
            .witnessed_submission_envelope(&unknown)
            .is_none()
    );
    assert!(matches!(
        host.app().observe_intent_outcome(&unknown),
        IntentOutcome::Unknown { .. }
    ));
    assert_eq!(
        host.runtime_wal().expect("runtime WAL").commits().len(),
        before
    );
    println!("unknown=preserved committed_records_before={before} after={before}");
}

fn main() {
    let args: Vec<_> = env::args().collect();
    match args.as_slice() {
        [_, mode, wal, originals] if mode == "write" => write(Path::new(wal), Path::new(originals)),
        [_, mode, wal, output, applied, pending, receipt] if mode == "read" => {
            read(
                Path::new(wal),
                &[applied.clone(), pending.clone()],
                receipt,
                Path::new(output),
            );
        }
        _ => panic!(
            "usage: probe write WAL ORIGINALS | probe read WAL OUTPUT APPLIED PENDING RECEIPT"
        ),
    }
}
