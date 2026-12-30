//! Bind a compiler-produced std.files operation to one private Echo graph.
//! Uses the public Echo effect package and invocation contracts pinned in Cargo.lock.
use super::{ATOM, NODE, Result};
use echo_edict_canonical::{
    CanonicalValueV1 as V, decode_canonical_cbor_v1 as decode, encode_canonical_cbor_v1 as encode,
};
use warp_core::{
    AttachmentValue, EchoOperationAdmissionPolicy, EchoOperationApplicationBasisV1,
    EchoOperationInvocationAdmissionPolicy, EngineBuilder, ExecutableOperationPackage, GraphStore,
    InboxPolicy, NodeKey, PlaybackMode, TrustedRuntimeHost, TypeId, WorldlineId, WorldlineRuntime,
    WorldlineState, WriterHead, WriterHeadKey, echo_operation_package_id_v1,
    edict_effects::TypedNodeRead, edict_pure::EvaluationLimits, make_head_id,
};

fn bytes(x: &[u8]) -> V {
    V::Bytes(x.to_vec())
}
fn text(x: &str) -> V {
    V::Text(x.to_owned())
}
fn record<const N: usize>(fields: [(&str, V); N]) -> V {
    V::Map(fields.into_iter().map(|(k, v)| (text(k), v)).collect())
}
fn hash(domain: &[u8], data: &[u8]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(domain);
    h.update(&(data.len() as u64).to_le_bytes());
    h.update(data);
    h.finalize().into()
}

pub(super) struct Operation {
    pub package: Vec<u8>,
    pub source: Option<NodeKey>,
    pub destination: Option<NodeKey>,
    pub content: String,
    pub grant: [u8; 32],
}

impl Operation {
    fn input(&self, root: NodeKey) -> Result<Vec<u8>> {
        let mut input = vec![(text("anchor"), bytes(&self.grant))];
        if let Some(key) = self.source {
            input.push((
                text("source"),
                record([
                    ("warpId", bytes(&key.warp_id.0)),
                    ("nodeId", bytes(&key.local_id.0)),
                    ("typeId", bytes(&ATOM.0)),
                ]),
            ));
        }
        if let Some(key) = self.destination {
            input.push((
                text("ancestry"),
                record([
                    ("warpId", bytes(&key.warp_id.0)),
                    ("edgeId", bytes(&super::ancestry(key).0)),
                    ("toId", bytes(&self.source.unwrap_or(root).local_id.0)),
                    ("fromId", bytes(&key.local_id.0)),
                    ("edgeType", bytes(&[0x5d; 32])),
                ]),
            ));
            input.push((
                text("destination"),
                record([
                    ("warpId", bytes(&key.warp_id.0)),
                    ("nodeId", bytes(&key.local_id.0)),
                    ("nodeType", bytes(&NODE.0)),
                    ("atomType", bytes(&ATOM.0)),
                    ("atomBytes", bytes(self.content.as_bytes())),
                ]),
            ));
        }
        Ok(encode(&V::Map(input))?)
    }

    pub fn apply(&self, store: &mut GraphStore, root: NodeKey) -> Result<(String, String)> {
        let input = self.input(root)?;
        let state = WorldlineState::from_root_store(store.clone(), root.local_id)?;
        let mut overlay = state.warp_state().clone();
        let head = WriterHeadKey {
            worldline_id: WorldlineId::from_bytes(root.warp_id.0),
            head_id: make_head_id("std.files"),
        };
        let mut runtime = WorldlineRuntime::new();
        runtime.register_worldline(head.worldline_id, state)?;
        runtime.register_writer_head(WriterHead::with_routing(
            head,
            PlaybackMode::Play,
            InboxPolicy::AcceptAll,
            None,
            true,
        ))?;
        let mut host = TrustedRuntimeHost::new(
            runtime,
            EngineBuilder::new(store.clone(), root.local_id).build(),
        )?;
        let id = echo_operation_package_id_v1(&self.package).as_hash();
        let package = ExecutableOperationPackage::prepare(&self.package, id)?;
        let authority = package.authority_profile_identity();
        let budget = package.budget_ceiling();
        let policy = EchoOperationAdmissionPolicy::exact(
            id,
            package.operation_coordinate(),
            authority,
            budget,
        );
        let accepted = host.admit_echo_operation_package(&policy, self.package.to_vec())?;
        let installed = host.install_admitted_echo_operation_package(accepted)?;
        let app = EchoOperationApplicationBasisV1::new(
            hash(
                b"echo:operation-profile:v1\0",
                b"echo.operation.basis.edict-effect/v1",
            ),
            hash(b"echo:operation-edict-effect-basis:v1\0", &input),
        );
        let basis = host.echo_operation_evaluation_basis_v1(head, app)?;
        let request = record([
            ("schema", text("echo.operation-invocation/v1")),
            ("kind", text("edict-effect-program/v1")),
            ("package_id", bytes(&id)),
            (
                "operation_coordinate",
                text(installed.operation_coordinate()),
            ),
            ("authority_grant_identity", bytes(&self.grant)),
            (
                "delegated_budget",
                record([
                    ("steps", V::Integer(budget.steps().into())),
                    ("read_bytes", V::Integer(budget.read_bytes().into())),
                    ("write_bytes", V::Integer(budget.write_bytes().into())),
                ]),
            ),
            ("application_input_bytes", bytes(&input)),
            (
                "evaluation_basis",
                record([
                    ("worldline_id", bytes(head.worldline_id.as_bytes())),
                    ("head_id", bytes(head.head_id.as_bytes())),
                    (
                        "worldline_tick",
                        V::Integer(basis.worldline_tick().as_u64().into()),
                    ),
                    ("commit_global_tick", V::Null),
                    ("state_root", bytes(&basis.state_root())),
                    ("commit_id", bytes(&basis.commit_id())),
                    (
                        "application_basis_schema_identity",
                        bytes(&app.schema_identity()),
                    ),
                    (
                        "application_basis_value_identity",
                        bytes(&app.value_identity()),
                    ),
                ]),
            ),
        ]);
        let admitted = host.admit_echo_operation_invocation(
            &EchoOperationInvocationAdmissionPolicy::new(authority, self.grant, budget),
            &encode(&request)?,
        )?;
        let program = installed
            .program()
            .as_effect_program()
            .ok_or("expected std.files effect package")?;
        let limits = EvaluationLimits {
            max_package_bytes: 98304,
            max_input_bytes: 65536,
            max_output_bytes: 65536,
            max_steps: 1000000,
            max_allocated_bytes: 8388608,
        };
        let mut frame = host
            .effect_evaluation_frame_v1(basis, &[], 0, budget, limits)?
            .with_footprint_law(program.footprint_law().clone())?;
        let aperture: Vec<_> = self
            .source
            .map(|node| TypedNodeRead {
                node,
                absent_node_type: TypeId(NODE.0),
            })
            .into_iter()
            .collect();
        frame
            .evaluate_effect(program, &input, &aperture)
            .map_err(|e| format!("file evaluation: {e:?}"))?;
        let patch =
            host.derive_echo_operation_effects(&admitted, frame.into_effect_evaluation(262144)?)?;
        let V::Bytes(content) = decode(patch.completed().output())? else {
            return Err("expected file text".into());
        };
        if patch.patch().ops().len() != if self.destination.is_some() { 3 } else { 0 } {
            return Err("unexpected file footprint".into());
        }
        patch.patch().apply_to_state(&mut overlay)?;
        if let Some(key) = self.destination {
            let next = overlay.store(&key.warp_id).ok_or("missing project graph")?;
            let Some(AttachmentValue::Atom(atom)) = next.node_attachment(&key.local_id) else {
                return Err("missing file attachment".into());
            };
            if atom.type_id != ATOM || atom.bytes.as_ref() != content {
                return Err("file readback mismatch".into());
            }
            if !next.edges_from(&key.local_id).any(|edge| {
                edge.to == self.source.unwrap_or(root).local_id
                    && edge.id == super::ancestry(key)
                    && edge.ty == TypeId([0x5d; 32])
            }) {
                return Err("missing Echo ancestry edge".into());
            }
            *store = next.clone();
        }
        Ok((
            String::from_utf8(content)?,
            hex::encode(patch.patch().digest()),
        ))
    }
}
