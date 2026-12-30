//! Golden lifecycle, typed Echo `warp-core` graph nodes/edges/CBOR atoms, revision lineage,
//! `echo.dpo@2` content addressing, and observed Echo rewrite rule conformance (`F-1`, `F-15`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "integration test suite fails loudly"
)]

use std::collections::BTreeSet;

use desk_project_warp::atoms::{AttachmentMetadata, AttachmentOrigin, RevisionKind};
use desk_project_warp::schema::{
    EDGE_HAS_ATTACHMENT, EDGE_HAS_META, EDGE_HAS_PAYLOAD, EDGE_HAS_PROJECTED_FILE,
    EDGE_PREV_REVISION, TY_AGENT_ATTACHMENT, TY_ATOM_CBOR, TY_ATOM_RAW, TY_ATTACHMENT_META,
    TY_ATTACHMENT_PAYLOAD, TY_PROJECT_ROOT, TY_PROJECTED_FILE, atom_attachment_digest,
    content_addressed_edge_id, content_addressed_node_id, project_readonly_footprint_law,
    project_root_node_id, project_warp_id, ty_id,
};
use desk_project_warp::{
    ActorId, AtomError, AtomQuery, AttachAgentRevisionRequest, ClosureQuery,
    EchoWarpAtomLawpackView, EchoWarpLawpackView, EdgeQuery, Guide, KernelError, MediaType,
    ProjectGraphKernel, ProjectName, ProjectReadOnlyFileRequest, ProjectRootHeader, ReadScope,
    RevisionNodeHeader, VirtualPath, default_closure_selector,
};
use echo_edict_canonical::{CanonicalValueV1, encode_canonical_cbor_v1};
use warp_core::content_address_v1::OutgoingEdge;
use warp_core::{ActualFootprintPosture, AttachmentValue, NodeId, TypeId};

fn full_project_scope(kernel: &ProjectGraphKernel, extra_nodes: &[NodeId]) -> ReadScope {
    let mut allowed_node_ids = BTreeSet::new();
    allowed_node_ids.insert(kernel.root_node_id());
    for id in extra_nodes {
        allowed_node_ids.insert(*id);
    }
    let allowed_node_types = BTreeSet::from([
        ty_id(TY_PROJECT_ROOT),
        ty_id(TY_AGENT_ATTACHMENT),
        ty_id(TY_PROJECTED_FILE),
        ty_id(TY_ATTACHMENT_META),
        ty_id(TY_ATTACHMENT_PAYLOAD),
    ]);
    let allowed_edge_types = BTreeSet::from([
        ty_id(EDGE_HAS_ATTACHMENT),
        ty_id(EDGE_HAS_PROJECTED_FILE),
        ty_id(EDGE_PREV_REVISION),
        ty_id(EDGE_HAS_META),
        ty_id(EDGE_HAS_PAYLOAD),
    ]);
    let allowed_atom_types = BTreeSet::from([ty_id(TY_ATOM_CBOR), ty_id(TY_ATOM_RAW)]);
    ReadScope {
        allowed_node_ids,
        allowed_node_types,
        allowed_edge_types,
        allowed_atom_types,
    }
}

struct GoldenFixture {
    project: ProjectName,
    kernel: ProjectGraphKernel,
    cbor_payload: Vec<u8>,
    rev2_payload: Vec<u8>,
    source_digest: [u8; 32],
    rev1: desk_project_warp::CommittedRevision,
    rev2: desk_project_warp::CommittedRevision,
    proj: desk_project_warp::CommittedRevision,
}

fn build_golden_fixture() -> GoldenFixture {
    let project = ProjectName::parse("desk-alpha").expect("valid project name");
    let mut kernel = ProjectGraphKernel::bootstrap(project.clone()).expect("bootstrap succeeds");
    assert_eq!(kernel.warp_id(), project_warp_id(&project));
    assert_eq!(kernel.root_node_id(), project_root_node_id(&project));

    let cbor_payload = encode_canonical_cbor_v1(&CanonicalValueV1::Map(vec![
        (
            CanonicalValueV1::Text("kind".to_owned()),
            CanonicalValueV1::Text("plan".to_owned()),
        ),
        (
            CanonicalValueV1::Text("steps".to_owned()),
            CanonicalValueV1::Integer(3),
        ),
    ]))
    .expect("encode cbor");
    let rev1 = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("notes/plan.cbor").expect("path"),
            revision: 1,
            author: ActorId::parse("codex").expect("actor"),
            media_type: MediaType::parse("application/cbor").expect("media type"),
            payload_atom_type: ty_id(TY_ATOM_CBOR),
            payload_bytes: cbor_payload.clone(),
            parent_node_id: None,
        })
        .expect("attach rev1");
    assert_eq!(rev1.worldline_tick, 1);

    let footprints = kernel.worldline_state().last_execution_footprints();
    assert!(!footprints.is_empty(), "Echo recorded execution footprint");
    assert!(
        footprints
            .iter()
            .all(|fp| fp.posture() == ActualFootprintPosture::RecordedAndEnforced),
        "all project rewrite rules must execute under RecordedAndEnforced posture"
    );

    let rev2_payload = b"updated plan markdown".to_vec();
    let rev2 = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("notes/plan.md").expect("path"),
            revision: 2,
            author: ActorId::parse("agy").expect("actor"),
            media_type: MediaType::parse("text/markdown").expect("media type"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: rev2_payload.clone(),
            parent_node_id: Some(rev1.revision_node_id),
        })
        .expect("attach rev2");
    assert_eq!(rev2.worldline_tick, 2);

    let projected_payload = b"fn main() {}\n".to_vec();
    let source_digest = *blake3::hash(&projected_payload).as_bytes();
    let proj = kernel
        .project_read_only_file(ProjectReadOnlyFileRequest {
            path: VirtualPath::parse("src/main.rs").expect("path"),
            revision: 1,
            media_type: MediaType::parse("text/x-rust").expect("media type"),
            source_digest,
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: projected_payload,
            parent_node_id: None,
        })
        .expect("project read-only file");
    assert_eq!(proj.worldline_tick, 3);

    GoldenFixture {
        project,
        kernel,
        cbor_payload,
        rev2_payload,
        source_digest,
        rev1,
        rev2,
        proj,
    }
}

#[test]
fn golden_content_addressing_matches_warp_core_echo_dpo_v2() {
    // Oracle: warp_core::content_address_v1 (`echo.dpo@2` identity law 1).
    let fx = build_golden_fixture();
    let expected_warp = fx.kernel.warp_id();
    let expected_payload_id = content_addressed_node_id(
        expected_warp,
        ty_id(TY_ATTACHMENT_PAYLOAD),
        ty_id(TY_ATOM_RAW),
        &fx.rev2_payload,
        &[],
    )
    .expect("payload content id");
    assert_eq!(fx.rev2.payload_node_id, expected_payload_id);

    let expected_rev2_header = RevisionNodeHeader {
        kind: RevisionKind::AgentAttachment,
        revision: 2,
        payload_digest: atom_attachment_digest(ty_id(TY_ATOM_RAW), &fx.rev2_payload),
    }
    .to_cbor_bytes()
    .expect("header cbor");
    let expected_rev2_id = content_addressed_node_id(
        expected_warp,
        ty_id(TY_AGENT_ATTACHMENT),
        ty_id(TY_ATOM_CBOR),
        &expected_rev2_header,
        &[
            OutgoingEdge {
                edge_type: ty_id(EDGE_HAS_META),
                to: fx.rev2.meta_node_id,
            },
            OutgoingEdge {
                edge_type: ty_id(EDGE_HAS_PAYLOAD),
                to: fx.rev2.payload_node_id,
            },
            OutgoingEdge {
                edge_type: ty_id(EDGE_PREV_REVISION),
                to: fx.rev1.revision_node_id,
            },
        ],
    )
    .expect("rev2 content id");
    assert_eq!(fx.rev2.revision_node_id, expected_rev2_id);
}

#[test]
fn golden_project_root_agent_attachments_lineage_and_projected_file_round_trip_through_lawpacks() {
    // Oracle: flyingrobots/desk#158 Golden test plan & echo.warp@1 / echo.warp.atom@1 specs.
    let fx = build_golden_fixture();
    let expected_warp = fx.kernel.warp_id();
    let expected_root = fx.kernel.root_node_id();
    let store = fx.kernel.graph_store().expect("graph store");
    let scope = full_project_scope(
        &fx.kernel,
        &[
            fx.rev1.revision_node_id,
            fx.rev1.meta_node_id,
            fx.rev1.payload_node_id,
            fx.rev2.revision_node_id,
            fx.rev2.meta_node_id,
            fx.rev2.payload_node_id,
            fx.proj.revision_node_id,
            fx.proj.meta_node_id,
            fx.proj.payload_node_id,
        ],
    );

    let mut view = EchoWarpLawpackView::new(store, scope.clone());
    let root_atom = view
        .read_atom(&AtomQuery {
            warp_id: expected_warp,
            node_id: expected_root,
            type_id: ty_id(TY_ATOM_CBOR),
        })
        .expect("read root atom");
    let decoded_root = ProjectRootHeader::from_cbor_bytes(root_atom.as_bytes()).expect("root cbor");
    assert_eq!(decoded_root.project, fx.project);

    let att_edges = view
        .outgoing_edges(&EdgeQuery {
            warp_id: expected_warp,
            node_id: expected_root,
            edge_type: ty_id(EDGE_HAS_ATTACHMENT),
        })
        .expect("root attachment edges");
    let mut expected_edge_ids = vec![
        content_addressed_edge_id(
            expected_warp,
            expected_root,
            ty_id(EDGE_HAS_ATTACHMENT),
            fx.rev1.revision_node_id,
        ),
        content_addressed_edge_id(
            expected_warp,
            expected_root,
            ty_id(EDGE_HAS_ATTACHMENT),
            fx.rev2.revision_node_id,
        ),
    ];
    expected_edge_ids.sort();
    assert_eq!(
        att_edges
            .as_slice()
            .iter()
            .map(|r| r.edge_id)
            .collect::<Vec<_>>(),
        expected_edge_ids
    );

    let closure = view
        .closure(
            &ClosureQuery {
                warp_id: expected_warp,
                node_id: expected_root,
                edge_types: vec![ty_id(EDGE_HAS_ATTACHMENT), ty_id(EDGE_PREV_REVISION)],
                max_nodes: 8,
                max_depth: 4,
                guide: Guide {
                    a: 0,
                    b: 0,
                    follow_a: true,
                    follow_b: true,
                    reach: 4,
                },
            },
            default_closure_selector,
        )
        .expect("closure succeeds");
    assert_eq!(closure.nodes.len(), 3, "root + rev1 + rev2");
    assert_eq!(closure.nodes[0].node_id, expected_root);
    assert!(closure.nodes.iter().all(|row| row.atom_bytes.len() <= 64));
    assert_eq!(view.budget_usage().write_bytes, 0);
}

#[test]
fn golden_companion_echo_warp_atom_reads_metadata_and_payload_atoms() {
    // Oracle: lawpacks/echo.warp.atom@1 — readAtom without graphReads.
    let fx = build_golden_fixture();
    let expected_warp = fx.kernel.warp_id();
    let store = fx.kernel.graph_store().expect("graph store");
    let scope = full_project_scope(
        &fx.kernel,
        &[
            fx.rev1.payload_node_id,
            fx.proj.meta_node_id,
            fx.proj.payload_node_id,
        ],
    );

    let mut atom_view = EchoWarpAtomLawpackView::new(store, scope);
    let proj_meta_bytes = atom_view
        .read_atom(&AtomQuery {
            warp_id: expected_warp,
            node_id: fx.proj.meta_node_id,
            type_id: ty_id(TY_ATOM_CBOR),
        })
        .expect("read projected file metadata via echo.warp.atom@1");
    let proj_meta = AttachmentMetadata::from_cbor_bytes(proj_meta_bytes.as_bytes()).expect("meta");
    assert_eq!(proj_meta.media_type.as_str(), "text/x-rust");
    assert_eq!(
        proj_meta.origin,
        AttachmentOrigin::ReadOnlyDiskProjection {
            source_digest: fx.source_digest,
        }
    );

    let rev1_bytes = atom_view
        .read_atom(&AtomQuery {
            warp_id: expected_warp,
            node_id: fx.rev1.payload_node_id,
            type_id: ty_id(TY_ATOM_CBOR),
        })
        .expect("read rev1 payload via echo.warp.atom@1");
    assert_eq!(rev1_bytes.as_bytes(), fx.cbor_payload.as_slice());
    assert_eq!(atom_view.budget_usage().write_bytes, 0);
}

#[test]
fn attaching_revision_with_missing_parent_node_is_rejected_without_mutating_state() {
    let project = ProjectName::parse("lineage-guard").expect("project");
    let mut kernel = ProjectGraphKernel::bootstrap(project).expect("bootstrap");
    let root_before = kernel.worldline_state().state_root();
    let tick_before = kernel.worldline_state().current_tick();

    let err = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("doc.txt").expect("path"),
            revision: 2,
            author: ActorId::parse("codex").expect("actor"),
            media_type: MediaType::parse("text/plain").expect("media type"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: b"orphan".to_vec(),
            parent_node_id: Some(NodeId([0xaa; 32])),
        })
        .expect_err("missing parent must fail");

    assert_eq!(err, KernelError::MissingParentRevision);
    assert_eq!(kernel.worldline_state().state_root(), root_before);
    assert_eq!(kernel.worldline_state().current_tick(), tick_before);
}

#[test]
fn project_readonly_footprint_law_parses_directly_in_warp_core() {
    // Oracle: warp_core::edict_effects::EffectFootprintLaw::from_canonical_bytes.
    let law = project_readonly_footprint_law().expect("warp-core accepts project footprint law");
    let _ = law;
}

#[test]
fn distinct_projects_have_distinct_warp_ids_and_content_addressed_node_ids() {
    let mut alpha = ProjectGraphKernel::bootstrap(ProjectName::parse("proj-alpha").expect("alpha"))
        .expect("bootstrap alpha");
    let mut beta = ProjectGraphKernel::bootstrap(ProjectName::parse("proj-beta").expect("beta"))
        .expect("bootstrap beta");
    assert_ne!(alpha.warp_id(), beta.warp_id());
    assert_ne!(alpha.root_node_id(), beta.root_node_id());

    let req = AttachAgentRevisionRequest {
        path: VirtualPath::parse("same.txt").expect("path"),
        revision: 1,
        author: ActorId::parse("codex").expect("actor"),
        media_type: MediaType::parse("text/plain").expect("media"),
        payload_atom_type: ty_id(TY_ATOM_RAW),
        payload_bytes: b"identical content".to_vec(),
        parent_node_id: None,
    };
    let rev_a = alpha.attach_agent_revision(req.clone()).expect("attach a");
    let rev_b = beta.attach_agent_revision(req).expect("attach b");
    assert_ne!(rev_a.payload_node_id, rev_b.payload_node_id);
    assert_ne!(rev_a.revision_node_id, rev_b.revision_node_id);
}

#[test]
fn warp_core_effect_range_read_session_reads_project_graph_edges_with_pinned_budget() {
    // Oracle: warp_core::edict_effects::EffectRangeReadSession against committed WorldlineState.
    use warp_core::edict_effects::{EffectRangeReadError, EffectRangeReadSession};
    use warp_core::{
        EchoOperationBudgetV1, NodeKey, OutgoingEdgeRange, WorldlineFrontier, WorldlineId,
    };

    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("session-check").expect("project"))
            .expect("bootstrap");
    let committed = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("hello.txt").expect("path"),
            revision: 1,
            author: ActorId::parse("codex").expect("actor"),
            media_type: MediaType::parse("text/plain").expect("media"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: b"hello".to_vec(),
            parent_node_id: None,
        })
        .expect("attach");

    let frontier = WorldlineFrontier::new(
        WorldlineId::from_bytes(kernel.warp_id().0),
        kernel.worldline_state().clone(),
    );
    let budget = EchoOperationBudgetV1::new(
        desk_project_warp::BUDGET_CEILING_STEPS,
        desk_project_warp::BUDGET_CEILING_READ_BYTES,
        desk_project_warp::BUDGET_CEILING_WRITE_BYTES,
    );
    let mut session = EffectRangeReadSession::new(
        &frontier,
        &[ty_id(EDGE_HAS_ATTACHMENT)],
        desk_project_warp::MAX_EDGE_SCANS,
        budget,
    );
    let edges = session
        .read(OutgoingEdgeRange {
            source: NodeKey {
                warp_id: kernel.warp_id(),
                local_id: kernel.root_node_id(),
            },
            edge_type: ty_id(EDGE_HAS_ATTACHMENT),
        })
        .expect("allowed edge type read succeeds")
        .expect("root node is present");
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].to, committed.revision_node_id);

    // Undeclared edge type is rejected by warp-core with FootprintLawViolation.
    let denied = session.read(OutgoingEdgeRange {
        source: NodeKey {
            warp_id: kernel.warp_id(),
            local_id: kernel.root_node_id(),
        },
        edge_type: ty_id(EDGE_HAS_PROJECTED_FILE),
    });
    assert_eq!(denied, Err(EffectRangeReadError::FootprintLawViolation));
}

#[test]
fn deterministic_replay_of_identical_rewrites_produces_identical_state_root_and_patch_digests() {
    let run_sequence = || {
        let project = ProjectName::parse("det-proj").expect("project");
        let mut kernel = ProjectGraphKernel::bootstrap(project).expect("bootstrap");
        let r1 = kernel
            .attach_agent_revision(AttachAgentRevisionRequest {
                path: VirtualPath::parse("a/b.txt").expect("path"),
                revision: 1,
                author: ActorId::parse("codex").expect("actor"),
                media_type: MediaType::parse("text/plain").expect("media"),
                payload_atom_type: ty_id(TY_ATOM_RAW),
                payload_bytes: b"hello".to_vec(),
                parent_node_id: None,
            })
            .expect("r1");
        let r2 = kernel
            .project_read_only_file(ProjectReadOnlyFileRequest {
                path: VirtualPath::parse("README.md").expect("path"),
                revision: 1,
                media_type: MediaType::parse("text/markdown").expect("media"),
                source_digest: *blake3::hash(b"# Title\n").as_bytes(),
                payload_atom_type: ty_id(TY_ATOM_RAW),
                payload_bytes: b"# Title\n".to_vec(),
                parent_node_id: None,
            })
            .expect("r2");
        let store = kernel.graph_store().expect("store");
        let root_att = store
            .node_attachment(&kernel.root_node_id())
            .cloned()
            .expect("root attachment");
        assert!(matches!(root_att, AttachmentValue::Atom(_)));
        (r1, r2)
    };

    let (a1, a2) = run_sequence();
    let (b1, b2) = run_sequence();
    assert_eq!(a1, b1);
    assert_eq!(a2, b2);
}

#[test]
fn non_revision_parent_node_types_are_rejected_without_mutating_state() {
    // Oracle: AC-1 revision lineage must connect only revision nodes (AgentAttachment / ProjectedFile),
    // preventing ProjectRoot cycles and AttachmentPayload (>64 B) ClosureStorageMalformed poisoning.
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("parent-type-guard").expect("project"))
            .expect("bootstrap");
    let rev1 = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("notes/v1.bin").expect("path"),
            revision: 1,
            author: ActorId::parse("codex").expect("actor"),
            media_type: MediaType::parse("application/octet-stream").expect("media"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: vec![0x42; 128],
            parent_node_id: None,
        })
        .expect("rev1");

    let root_before = kernel.worldline_state().state_root();
    let tick_before = kernel.worldline_state().current_tick();

    for (label, bad_parent) in [
        ("ProjectRoot", kernel.root_node_id()),
        ("AttachmentMeta", rev1.meta_node_id),
        ("AttachmentPayload", rev1.payload_node_id),
    ] {
        let err = kernel
            .attach_agent_revision(AttachAgentRevisionRequest {
                path: VirtualPath::parse("notes/v2.txt").expect("path"),
                revision: 2,
                author: ActorId::parse("codex").expect("actor"),
                media_type: MediaType::parse("text/plain").expect("media"),
                payload_atom_type: ty_id(TY_ATOM_RAW),
                payload_bytes: b"bad lineage".to_vec(),
                parent_node_id: Some(bad_parent),
            })
            .expect_err(&format!("{label} must be rejected as parent_node_id"));
        assert!(
            matches!(err, KernelError::InvalidParentRevision { .. }),
            "{label} must fail with InvalidParentRevision, got {err:?}"
        );
        assert_eq!(kernel.worldline_state().state_root(), root_before);
        assert_eq!(kernel.worldline_state().current_tick(), tick_before);
    }
}

#[test]
fn non_monotonic_revision_relative_to_parent_is_rejected_without_mutating_state() {
    // Oracle: AC-1 & KernelError::InvalidRevision — child revision must be strictly greater than parent.
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("monotonic-guard").expect("project"))
            .expect("bootstrap");
    let rev2 = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("notes/v2.txt").expect("path"),
            revision: 2,
            author: ActorId::parse("codex").expect("actor"),
            media_type: MediaType::parse("text/plain").expect("media"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: b"v2".to_vec(),
            parent_node_id: None,
        })
        .expect("rev2");

    let root_before = kernel.worldline_state().state_root();
    let tick_before = kernel.worldline_state().current_tick();

    for bad_rev in [2u64, 1u64] {
        let err = kernel
            .attach_agent_revision(AttachAgentRevisionRequest {
                path: VirtualPath::parse("notes/v2-dup.txt").expect("path"),
                revision: bad_rev,
                author: ActorId::parse("codex").expect("actor"),
                media_type: MediaType::parse("text/plain").expect("media"),
                payload_atom_type: ty_id(TY_ATOM_RAW),
                payload_bytes: b"non-monotonic".to_vec(),
                parent_node_id: Some(rev2.revision_node_id),
            })
            .expect_err("revision <= parent.revision must fail");
        assert!(
            matches!(err, KernelError::InvalidRevision { revision, .. } if revision == bad_rev),
            "expected InvalidRevision for {bad_rev}, got {err:?}"
        );
        assert_eq!(kernel.worldline_state().state_root(), root_before);
        assert_eq!(kernel.worldline_state().current_tick(), tick_before);
    }
}

#[test]
fn undeclared_payload_atom_type_is_rejected_without_mutating_state() {
    // Oracle: AC-1/AC-2 — payload_atom_type must be TY_ATOM_CBOR or TY_ATOM_RAW.
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("atom-type-guard").expect("project"))
            .expect("bootstrap");
    let root_before = kernel.worldline_state().state_root();
    let tick_before = kernel.worldline_state().current_tick();

    let err = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("notes/unknown.bin").expect("path"),
            revision: 1,
            author: ActorId::parse("codex").expect("actor"),
            media_type: MediaType::parse("application/octet-stream").expect("media"),
            payload_atom_type: TypeId([0xee; 32]),
            payload_bytes: b"rogue".to_vec(),
            parent_node_id: None,
        })
        .expect_err("undeclared payload_atom_type must fail");
    assert_eq!(
        err,
        KernelError::UnsupportedPayloadAtomType,
        "undeclared payload_atom_type must fail with UnsupportedPayloadAtomType"
    );
    assert_eq!(kernel.worldline_state().state_root(), root_before);
    assert_eq!(kernel.worldline_state().current_tick(), tick_before);
}

#[test]
fn application_cbor_media_type_with_raw_atom_type_enforces_canonical_cbor() {
    // Oracle: AC-4 — application/cbor + TY_ATOM_RAW cannot bypass canonical CBOR / -0 rejection.
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("cbor-media-guard").expect("project"))
            .expect("bootstrap");
    let root_before = kernel.worldline_state().state_root();
    let tick_before = kernel.worldline_state().current_tick();

    let neg_zero_f16 = vec![0xf9u8, 0x80, 0x00];
    let err = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("notes/bad.cbor").expect("path"),
            revision: 1,
            author: ActorId::parse("codex").expect("actor"),
            media_type: MediaType::parse("application/cbor").expect("media"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: neg_zero_f16.clone(),
            parent_node_id: None,
        })
        .expect_err("application/cbor + TY_ATOM_RAW with -0.0 must fail");
    assert!(
        matches!(err, KernelError::Atom(AtomError::CanonicalCbor(_))),
        "expected CanonicalCbor error, got {err:?}"
    );
    assert_eq!(kernel.worldline_state().state_root(), root_before);
    assert_eq!(kernel.worldline_state().current_tick(), tick_before);

    let proj_err = kernel
        .project_read_only_file(ProjectReadOnlyFileRequest {
            path: VirtualPath::parse("host/bad.cbor").expect("path"),
            revision: 1,
            media_type: MediaType::parse("application/cbor").expect("media"),
            source_digest: *blake3::hash(&neg_zero_f16).as_bytes(),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: neg_zero_f16,
            parent_node_id: None,
        })
        .expect_err("projected application/cbor + TY_ATOM_RAW with -0.0 must fail");
    assert!(matches!(
        proj_err,
        KernelError::Atom(AtomError::CanonicalCbor(_))
    ));
    assert_eq!(kernel.worldline_state().state_root(), root_before);
    assert_eq!(kernel.worldline_state().current_tick(), tick_before);
}
