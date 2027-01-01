//! Strict read-scope isolation (`F-10`) and randomized mixed-scope topology stress tests (`F-10`,
//! `F-13`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "integration test suite fails loudly"
)]

use std::collections::BTreeSet;

use desk_project_warp::schema::{
    BUDGET_CEILING_READ_BYTES, EDGE_HAS_ATTACHMENT, TY_AGENT_ATTACHMENT, TY_ATOM_CBOR, TY_ATOM_RAW,
    TY_PROJECT_ROOT, ty_id,
};
use desk_project_warp::{
    ActorId, AtomLawpackError, AtomQuery, AttachAgentRevisionRequest, ClosureQuery,
    EchoWarpAtomLawpackView, EchoWarpLawpackView, EdgeQuery, Guide, LawpackError, MediaType,
    ProjectGraphKernel, ProjectName, ReadScope, VirtualPath, default_closure_selector,
};
use warp_core::{
    AtomPayload, AttachmentValue, EdgeId, EdgeRecord, GraphStore, NodeId, NodeRecord, TypeId,
    WarpId,
};

#[test]
fn empty_allowed_node_ids_denies_root_access_across_all_lawpack_operations() {
    // Oracle: flyingrobots/desk#158 F-10 — no implicit rootNodeId exemption.
    let project = ProjectName::parse("isolated").expect("project");
    let kernel = ProjectGraphKernel::bootstrap(project).expect("bootstrap");
    let store = kernel.graph_store().expect("store");
    let empty_scope = ReadScope {
        allowed_node_ids: BTreeSet::new(),
        allowed_node_types: BTreeSet::from([ty_id(TY_PROJECT_ROOT)]),
        allowed_edge_types: BTreeSet::from([ty_id(EDGE_HAS_ATTACHMENT)]),
        allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_CBOR)]),
    };

    let mut view = EchoWarpLawpackView::new(store, empty_scope.clone());
    assert_eq!(
        view.read_atom(&AtomQuery {
            warp_id: kernel.warp_id(),
            node_id: kernel.root_node_id(),
            type_id: ty_id(TY_ATOM_CBOR),
        }),
        Err(LawpackError::FootprintLawViolation)
    );
    assert_eq!(
        view.outgoing_edges(&EdgeQuery {
            warp_id: kernel.warp_id(),
            node_id: kernel.root_node_id(),
            edge_type: ty_id(EDGE_HAS_ATTACHMENT),
        }),
        Err(LawpackError::FootprintLawViolation)
    );
    assert_eq!(
        view.closure(
            &ClosureQuery {
                warp_id: kernel.warp_id(),
                node_id: kernel.root_node_id(),
                edge_types: vec![ty_id(EDGE_HAS_ATTACHMENT)],
                max_nodes: 8,
                max_depth: 4,
                guide: Guide {
                    a: 0,
                    b: 0,
                    follow_a: true,
                    follow_b: false,
                    reach: 4,
                },
            },
            default_closure_selector,
        ),
        Err(LawpackError::FootprintLawViolation)
    );

    let mut atom_view = EchoWarpAtomLawpackView::new(store, empty_scope);
    assert_eq!(
        atom_view.read_atom(&AtomQuery {
            warp_id: kernel.warp_id(),
            node_id: kernel.root_node_id(),
            type_id: ty_id(TY_ATOM_CBOR),
        }),
        Err(AtomLawpackError::FootprintLawViolation)
    );
}

#[test]
fn out_of_scope_queries_do_not_leak_node_existence_or_deterministic_node_ids() {
    // Oracle: F-10 — existing out-of-scope node and nonexistent node produce identical opaque error.
    let project = ProjectName::parse("no-oracle").expect("project");
    let mut kernel = ProjectGraphKernel::bootstrap(project).expect("bootstrap");
    let secret = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("secret.txt").expect("path"),
            revision: 1,
            author: ActorId::parse("codex").expect("actor"),
            media_type: MediaType::parse("text/plain").expect("media"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: b"classified".to_vec(),
            parent_node_id: None,
        })
        .expect("attach secret");

    let ghost = NodeId([0xde; 32]);
    let store = kernel.graph_store().expect("store");
    let scope = ReadScope {
        allowed_node_ids: BTreeSet::from([kernel.root_node_id()]),
        allowed_node_types: BTreeSet::from([ty_id(TY_PROJECT_ROOT), ty_id(TY_AGENT_ATTACHMENT)]),
        allowed_edge_types: BTreeSet::from([ty_id(EDGE_HAS_ATTACHMENT)]),
        allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_CBOR), ty_id(TY_ATOM_RAW)]),
    };

    let mut view_secret = EchoWarpLawpackView::new(store, scope.clone());
    let mut view_ghost = EchoWarpLawpackView::new(store, scope.clone());

    let err_secret = view_secret
        .read_atom(&AtomQuery {
            warp_id: kernel.warp_id(),
            node_id: secret.payload_node_id,
            type_id: ty_id(TY_ATOM_RAW),
        })
        .expect_err("secret payload is out of scope");
    let err_ghost = view_ghost
        .read_atom(&AtomQuery {
            warp_id: kernel.warp_id(),
            node_id: ghost,
            type_id: ty_id(TY_ATOM_RAW),
        })
        .expect_err("ghost node is out of scope");

    // Identical error variant, identical Display string, identical zero budget charge!
    assert_eq!(err_secret, LawpackError::FootprintLawViolation);
    assert_eq!(err_secret, err_ghost);
    assert_eq!(err_secret.to_string(), err_ghost.to_string());
    assert_eq!(view_secret.budget_usage(), view_ghost.budget_usage());

    // Out-of-scope edge traversal from in-scope root MUST return FootprintLawViolation (not silent filter!).
    let mut view_edges = EchoWarpLawpackView::new(store, scope.clone());
    let edge_err = view_edges
        .outgoing_edges(&EdgeQuery {
            warp_id: kernel.warp_id(),
            node_id: kernel.root_node_id(),
            edge_type: ty_id(EDGE_HAS_ATTACHMENT),
        })
        .expect_err("edge to out-of-scope revision must fail closed");
    assert_eq!(edge_err, LawpackError::FootprintLawViolation);

    // Out-of-scope closure traversal from in-scope root MUST return FootprintLawViolation!
    let mut view_closure = EchoWarpLawpackView::new(store, scope);
    let closure_err = view_closure
        .closure(
            &ClosureQuery {
                warp_id: kernel.warp_id(),
                node_id: kernel.root_node_id(),
                edge_types: vec![ty_id(EDGE_HAS_ATTACHMENT)],
                max_nodes: 8,
                max_depth: 4,
                guide: Guide {
                    a: 0,
                    b: 0,
                    follow_a: true,
                    follow_b: false,
                    reach: 4,
                },
            },
            default_closure_selector,
        )
        .expect_err("closure into out-of-scope node must fail closed");
    assert_eq!(closure_err, LawpackError::FootprintLawViolation);
}

/// Deterministic xorshift64* PRNG for reproducible fuzz/stress topology generation.
struct XorShift64(u64);

impl XorShift64 {
    const fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn range(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        usize::try_from(self.next_u64() % u64::try_from(upper).expect("usize fits u64"))
            .expect("remainder fits usize")
    }
}

fn build_randomized_trial(
    rng: &mut XorShift64,
    trial: u8,
    warp: WarpId,
    node_ty: TypeId,
    edge_ty: TypeId,
    atom_ty: TypeId,
) -> (GraphStore, Vec<NodeId>, BTreeSet<NodeId>) {
    let node_count = 4 + rng.range(16);
    let mut store = GraphStore::new(warp);
    let mut all_nodes = Vec::with_capacity(node_count);
    let mut allowed_nodes = BTreeSet::new();

    for idx in 0..node_count {
        let mut id_bytes = [0u8; 32];
        id_bytes[0] = trial;
        id_bytes[1] = u8::try_from(idx).expect("idx fits u8");
        let nid = NodeId(id_bytes);
        all_nodes.push(nid);
        store.insert_node(nid, NodeRecord { ty: node_ty });

        let payload_len = if rng.range(4) == 0 {
            rng.range(4096)
        } else {
            rng.range(64)
        };
        store.set_node_attachment(
            nid,
            Some(AttachmentValue::Atom(AtomPayload::new(
                atom_ty,
                vec![trial ^ u8::try_from(idx).expect("idx"); payload_len].into(),
            ))),
        );
        if rng.range(2) == 0 {
            allowed_nodes.insert(nid);
        }
    }

    let edge_count = rng.range(36);
    for eidx in 0..edge_count {
        let from = all_nodes[rng.range(node_count)];
        let to = all_nodes[rng.range(node_count)];
        let mut eid = [0u8; 32];
        eid[0] = trial;
        eid[1] = u8::try_from(eidx).expect("eidx");
        eid[2] = 0xee;
        store.insert_edge(
            from,
            EdgeRecord {
                id: EdgeId(eid),
                from,
                to,
                ty: edge_ty,
            },
        );
    }

    (store, all_nodes, allowed_nodes)
}

fn verify_target_queries(
    view: &mut EchoWarpLawpackView<'_>,
    allowed_nodes: &BTreeSet<NodeId>,
    warp: WarpId,
    edge_ty: TypeId,
    atom_ty: TypeId,
    target: NodeId,
    replay: &str,
) -> (usize, usize) {
    let mut allowed_successes = 0usize;
    let mut scope_denials = 0usize;
    let in_scope = allowed_nodes.contains(&target);

    let atom_res = view.read_atom(&AtomQuery {
        warp_id: warp,
        node_id: target,
        type_id: atom_ty,
    });
    assert!(
        view.budget_usage().read_bytes <= BUDGET_CEILING_READ_BYTES,
        "readBytes ceiling violated (replay: {replay})"
    );
    if !in_scope {
        assert_eq!(
            atom_res,
            Err(LawpackError::FootprintLawViolation),
            "out-of-scope readAtom leaked (replay: {replay})"
        );
        scope_denials += 1;
    } else if atom_res.is_ok() {
        allowed_successes += 1;
    }

    let edge_res = view.outgoing_edges(&EdgeQuery {
        warp_id: warp,
        node_id: target,
        edge_type: edge_ty,
    });
    assert!(
        view.budget_usage().read_bytes <= BUDGET_CEILING_READ_BYTES,
        "readBytes ceiling violated after outgoingEdges (replay: {replay})"
    );
    match edge_res {
        Ok(edges) => {
            assert!(in_scope, "out-of-scope outgoingEdges (replay: {replay})");
            for row in edges.as_slice() {
                assert!(
                    allowed_nodes.contains(&row.to_id),
                    "out-of-scope edge target leaked (replay: {replay})"
                );
            }
        }
        Err(LawpackError::FootprintLawViolation) => scope_denials += 1,
        Err(
            LawpackError::EdgeBoundExceeded
            | LawpackError::EdgeScanBoundExceeded
            | LawpackError::BudgetExceeded,
        ) => assert!(in_scope),
        Err(other) => panic!("unexpected edge error {other:?} (replay: {replay})"),
    }

    scope_denials += verify_closure_query(view, allowed_nodes, warp, edge_ty, target, replay);
    (allowed_successes, scope_denials)
}

fn verify_closure_query(
    view: &mut EchoWarpLawpackView<'_>,
    allowed_nodes: &BTreeSet<NodeId>,
    warp: WarpId,
    edge_ty: TypeId,
    target: NodeId,
    replay: &str,
) -> usize {
    let in_scope = allowed_nodes.contains(&target);
    let closure_res = view.closure(
        &ClosureQuery {
            warp_id: warp,
            node_id: target,
            edge_types: vec![edge_ty],
            max_nodes: 8,
            max_depth: 4,
            guide: Guide {
                a: 0,
                b: 0,
                follow_a: true,
                follow_b: false,
                reach: 4,
            },
        },
        default_closure_selector,
    );
    assert!(
        view.budget_usage().read_bytes <= BUDGET_CEILING_READ_BYTES,
        "readBytes ceiling violated after closure (replay: {replay})"
    );
    match closure_res {
        Ok(closure) => {
            assert!(in_scope, "out-of-scope closure (replay: {replay})");
            assert!(closure.nodes.len() <= 8);
            for row in &closure.nodes {
                assert!(
                    allowed_nodes.contains(&row.node_id),
                    "out-of-scope node leaked via closure (replay: {replay})"
                );
                assert!(row.atom_bytes.len() <= 64);
            }
            0
        }
        Err(LawpackError::FootprintLawViolation) => 1,
        Err(
            LawpackError::ClosureNodeBoundExceeded
            | LawpackError::ClosureDepthBoundExceeded
            | LawpackError::ClosureScanBoundExceeded
            | LawpackError::ClosureWorkBoundExceeded
            | LawpackError::ClosureSelectorInsufficient
            | LawpackError::ClosureStorageMalformed
            | LawpackError::BudgetExceeded,
        ) => {
            assert!(in_scope);
            0
        }
        Err(other) => panic!("unexpected closure error {other:?} (replay: {replay})"),
    }
}

#[test]
fn randomized_mixed_scope_topologies_never_leak_out_of_scope_nodes_or_exceed_read_bytes() {
    // Oracle: flyingrobots/desk#158 Fuzz and stress test plan.
    let seed: u64 = std::env::var("DESK_FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0x5EED_0158_C0DE_CAFE);
    let replay = format!(
        "DESK_FUZZ_SEED={seed} cargo test --manifest-path rust/project-warp/Cargo.toml --test scope_isolation_and_fuzz"
    );

    let mut rng = XorShift64::new(seed);
    let warp = WarpId([0x44; 32]);
    let node_ty = TypeId([0x45; 32]);
    let edge_ty = TypeId([0x46; 32]);
    let atom_ty = TypeId([0x47; 32]);

    let mut total_queries = 0usize;
    let mut allowed_successes = 0usize;
    let mut scope_denials = 0usize;

    for trial in 0..64u8 {
        let (store, all_nodes, allowed_nodes) =
            build_randomized_trial(&mut rng, trial, warp, node_ty, edge_ty, atom_ty);
        let scope = ReadScope {
            allowed_node_ids: allowed_nodes.clone(),
            allowed_node_types: BTreeSet::from([node_ty]),
            allowed_edge_types: BTreeSet::from([edge_ty]),
            allowed_atom_types: BTreeSet::from([atom_ty]),
        };
        let mut view = EchoWarpLawpackView::new(&store, scope);

        for &target in &all_nodes {
            total_queries += 1;
            let (ok_count, deny_count) = verify_target_queries(
                &mut view,
                &allowed_nodes,
                warp,
                edge_ty,
                atom_ty,
                target,
                &replay,
            );
            allowed_successes += ok_count;
            scope_denials += deny_count;
        }
    }

    assert!(total_queries > 256);
    assert!(allowed_successes > 0, "witnessed in-scope reads");
    assert!(scope_denials > 0, "witnessed out-of-scope denials");
}
