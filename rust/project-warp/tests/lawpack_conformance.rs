//! Conformance tests verifying 100% parity with Echo's pinned `echo.warp@1` and
//! `echo.warp.atom@1` lawpacks: manifest pins, wire schemas, exact ceilings (`4096 B`, `16` edges,
//! depth `4`, `8` closure nodes, `64` edge scans, `65536 B` readBytes), and error taxonomy
//! (`F-2`, `F-13`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "integration test suite fails loudly"
)]

use std::collections::BTreeSet;

use desk_project_warp::schema::{
    BUDGET_CEILING_READ_BYTES, BUDGET_CEILING_STEPS, BUDGET_CEILING_WRITE_BYTES,
    ECHO_WARP_ATOM_LAWPACK_ID, ECHO_WARP_ATOM_MANIFEST_DIGEST, ECHO_WARP_LAWPACK_ID,
    ECHO_WARP_MANIFEST_DIGEST, EDGE_HAS_ATTACHMENT, MAX_ATOM_BYTES, MAX_CLOSURE_DEPTH,
    MAX_CLOSURE_EDGES, MAX_CLOSURE_NODES, MAX_CLOSURE_OCCURRENCES, MAX_EDGE_SCANS,
    MAX_OUTGOING_EDGES, MAX_READS, MAX_WRITES, PINNED_ECHO_REVISION, TY_AGENT_ATTACHMENT,
    TY_ATOM_RAW, TY_PROJECT_ROOT, ty_id,
};
use desk_project_warp::{
    AtomLawpackError, AtomQuery, BudgetUsage, ClosureCandidate, ClosureDecision, ClosureQuery,
    EchoWarpAtomLawpackView, EchoWarpLawpackView, EdgeQuery, Guide, LawpackError,
    ProjectGraphKernel, ProjectName, ReadScope, default_closure_selector,
};
use echo_edict_canonical::{CanonicalValueV1, encode_canonical_cbor_v1};
use warp_core::{
    AtomPayload, AttachmentValue, EdgeId, EdgeRecord, GraphStore, NodeId, NodeRecord, TypeId,
    WarpId,
};

const WARP: WarpId = WarpId([0x61; 32]);
const NODE_TY: TypeId = TypeId([0x6b; 32]);
const EDGE_TY_A: TypeId = TypeId([0x6d; 32]);
const EDGE_TY_B: TypeId = TypeId([0x6e; 32]);
const ATOM_TY: TypeId = TypeId([0x02; 32]);

fn scope_for(nodes: &[NodeId], edges: &[TypeId]) -> ReadScope {
    ReadScope {
        allowed_node_ids: nodes.iter().copied().collect(),
        allowed_node_types: BTreeSet::from([NODE_TY]),
        allowed_edge_types: edges.iter().copied().collect(),
        allowed_atom_types: BTreeSet::from([ATOM_TY]),
    }
}

fn cbor_keys(value: &CanonicalValueV1) -> Vec<&str> {
    let CanonicalValueV1::Map(entries) = value else {
        panic!("expected CBOR map");
    };
    entries
        .iter()
        .map(|(k, _)| match k {
            CanonicalValueV1::Text(name) => name.as_str(),
            other => panic!("expected text key, got {other:?}"),
        })
        .collect()
}

#[test]
fn pinned_lawpack_digests_and_ceilings_match_echo_845b5319() {
    // Oracle: lawpacks/echo.warp@1/pinned/manifest.sha256,
    // lawpacks/echo.warp.atom@1/pinned/manifest.sha256, edict.lawpack.json at rev 845b5319.
    assert_eq!(
        PINNED_ECHO_REVISION,
        "845b53191fa487233b6e99f51af0c02551cdb06b"
    );
    assert_eq!(ECHO_WARP_LAWPACK_ID, "echo.warp@1");
    assert_eq!(
        ECHO_WARP_MANIFEST_DIGEST,
        "sha256:ee9ac24b0389113a764e5eeba5b14ea0b798cad01c4410ff015113bfebfa3430"
    );
    assert_eq!(ECHO_WARP_ATOM_LAWPACK_ID, "echo.warp.atom@1");
    assert_eq!(
        ECHO_WARP_ATOM_MANIFEST_DIGEST,
        "sha256:d4a01dfde41b406d08cc8da6d3bf88a8fdf7050651fc37ebe3637ae293005145"
    );
    assert_eq!(MAX_ATOM_BYTES, 4096);
    assert_eq!(MAX_OUTGOING_EDGES, 16);
    assert_eq!(MAX_CLOSURE_DEPTH, 4);
    assert_eq!(MAX_CLOSURE_NODES, 8);
    assert_eq!(MAX_EDGE_SCANS, 64);
    assert_eq!(MAX_WRITES, 0);
    assert_eq!(BUDGET_CEILING_STEPS, 1_048_576);
    assert_eq!(BUDGET_CEILING_READ_BYTES, 65_536);
    assert_eq!(BUDGET_CEILING_WRITE_BYTES, 0);
}

#[test]
fn canonical_cbor_query_fields_match_echo_warp_v1_schema() {
    // Oracle: lawpacks/echo.warp@1/edict.lawpack.json exports.types.
    let node_a = NodeId([0x10; 32]);
    let atom_q = AtomQuery {
        warp_id: WARP,
        node_id: node_a,
        type_id: ATOM_TY,
    };
    let atom_q_val = atom_q.to_canonical_value();
    assert_eq!(cbor_keys(&atom_q_val), vec!["nodeId", "typeId", "warpId"]);
    assert_eq!(AtomQuery::from_canonical_value(&atom_q_val), Ok(atom_q));

    let edge_q = EdgeQuery {
        warp_id: WARP,
        node_id: node_a,
        edge_type: EDGE_TY_A,
    };
    let edge_q_val = edge_q.to_canonical_value();
    assert_eq!(cbor_keys(&edge_q_val), vec!["edgeType", "nodeId", "warpId"]);
    assert_eq!(EdgeQuery::from_canonical_value(&edge_q_val), Ok(edge_q));

    let closure_q = ClosureQuery {
        warp_id: WARP,
        node_id: node_a,
        edge_types: vec![EDGE_TY_A],
        max_nodes: 8,
        max_depth: 4,
        guide: Guide {
            a: 1,
            b: 2,
            follow_a: true,
            follow_b: false,
            reach: 4,
        },
    };
    let closure_q_val = closure_q.to_canonical_value();
    assert_eq!(
        cbor_keys(&closure_q_val),
        vec![
            "edgeTypes",
            "guide",
            "maxDepth",
            "maxNodes",
            "nodeId",
            "warpId"
        ]
    );
    assert_eq!(
        ClosureQuery::from_canonical_value(&closure_q_val),
        Ok(closure_q)
    );
}

#[test]
fn canonical_cbor_result_fields_match_echo_warp_v1_schema() {
    // Oracle: lawpacks/echo.warp@1/edict.lawpack.json exports.types.
    let node_a = NodeId([0x10; 32]);
    let node_b = NodeId([0x11; 32]);
    let edge_ab = EdgeId([0x20; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(node_a, NodeRecord { ty: NODE_TY });
    store.insert_node(node_b, NodeRecord { ty: NODE_TY });
    store.insert_edge(
        node_a,
        EdgeRecord {
            id: edge_ab,
            from: node_a,
            to: node_b,
            ty: EDGE_TY_A,
        },
    );
    store.set_node_attachment(
        node_a,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            b"root-atom".to_vec().into(),
        ))),
    );
    store.set_node_attachment(
        node_b,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            b"child-atom".to_vec().into(),
        ))),
    );

    let mut view = EchoWarpLawpackView::new(&store, scope_for(&[node_a, node_b], &[EDGE_TY_A]));
    let edges = view
        .outgoing_edges(&EdgeQuery {
            warp_id: WARP,
            node_id: node_a,
            edge_type: EDGE_TY_A,
        })
        .expect("outgoing edges");
    let edges_cbor = encode_canonical_cbor_v1(&edges.to_canonical_value()).expect("encode edges");
    assert_ne!(edges_cbor, Vec::<u8>::new());

    let closure = view
        .closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: node_a,
                edge_types: vec![EDGE_TY_A],
                max_nodes: 8,
                max_depth: 4,
                guide: Guide {
                    a: 1,
                    b: 2,
                    follow_a: true,
                    follow_b: false,
                    reach: 4,
                },
            },
            default_closure_selector,
        )
        .expect("closure");
    let closure_val = closure.to_canonical_value();
    assert_eq!(
        cbor_keys(&closure_val),
        vec!["edges", "nodes", "occurrences"]
    );
    let CanonicalValueV1::Map(fields) = &closure_val else {
        panic!("expected closure map");
    };
    let nodes_arr = fields
        .iter()
        .find_map(|(k, v)| match (k, v) {
            (CanonicalValueV1::Text(name), CanonicalValueV1::Array(items)) if name == "nodes" => {
                Some(items)
            }
            _ => None,
        })
        .expect("nodes array");
    assert_eq!(nodes_arr.len(), 2);
    assert_eq!(
        cbor_keys(&nodes_arr[0]),
        vec!["atomBytes", "atomType", "nodeId", "nodeType"]
    );
}

#[test]
fn empty_project_graph_returns_empty_edges_and_root_only_closure_cleanly() {
    let project = ProjectName::parse("empty-proj").expect("project");
    let kernel = ProjectGraphKernel::bootstrap(project).expect("bootstrap");
    let store = kernel.graph_store().expect("store");
    let scope = ReadScope {
        allowed_node_ids: BTreeSet::from([kernel.root_node_id()]),
        allowed_node_types: BTreeSet::from([ty_id(TY_PROJECT_ROOT), ty_id(TY_AGENT_ATTACHMENT)]),
        allowed_edge_types: BTreeSet::from([ty_id(EDGE_HAS_ATTACHMENT)]),
        allowed_atom_types: BTreeSet::from([
            ty_id(desk_project_warp::TY_ATOM_CBOR),
            ty_id(TY_ATOM_RAW),
        ]),
    };

    let mut view = EchoWarpLawpackView::new(store, scope);
    let edges = view
        .outgoing_edges(&EdgeQuery {
            warp_id: kernel.warp_id(),
            node_id: kernel.root_node_id(),
            edge_type: ty_id(EDGE_HAS_ATTACHMENT),
        })
        .expect("empty outgoing edges succeeds");
    assert_eq!(edges.as_slice(), []);

    let closure = view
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
        .expect("empty project closure succeeds");
    assert_eq!(closure.nodes.len(), 1);
    assert_eq!(closure.edges.len(), 0);
    assert_eq!(closure.occurrences.len(), 1);
}

#[test]
fn unknown_in_scope_node_returns_edge_source_missing_atom_missing_and_closure_start_missing() {
    // Oracle: echo.warp@1 obstructions EdgeSourceMissing, AtomMissing, ClosureStartMissing.
    let root = NodeId([0x70; 32]);
    let missing = NodeId([0x7f; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(root, NodeRecord { ty: NODE_TY });

    let scope = scope_for(&[root, missing], &[EDGE_TY_A]);
    let mut view = EchoWarpLawpackView::new(&store, scope.clone());

    assert_eq!(
        view.outgoing_edges(&EdgeQuery {
            warp_id: WARP,
            node_id: missing,
            edge_type: EDGE_TY_A,
        }),
        Err(LawpackError::EdgeSourceMissing)
    );
    assert_eq!(
        view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: missing,
            type_id: ATOM_TY,
        }),
        Err(LawpackError::AtomMissing)
    );
    assert_eq!(
        view.closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: missing,
                edge_types: vec![EDGE_TY_A],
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
        Err(LawpackError::ClosureStartMissing)
    );

    let mut atom_view = EchoWarpAtomLawpackView::new(&store, scope);
    assert_eq!(
        atom_view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: missing,
            type_id: ATOM_TY,
        }),
        Err(AtomLawpackError::AtomMissing)
    );
}

#[test]
fn exact_atom_byte_boundary_4096_succeeds_and_4097_returns_atom_byte_bound_exceeded() {
    // Oracle: echo.warp@1.AtomBytes = Bytes<max=4096>.
    let n_ok = NodeId([0x30; 32]);
    let n_over = NodeId([0x31; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(n_ok, NodeRecord { ty: NODE_TY });
    store.insert_node(n_over, NodeRecord { ty: NODE_TY });
    let exact = vec![0x42u8; MAX_ATOM_BYTES];
    let over = vec![0x42u8; MAX_ATOM_BYTES + 1];
    store.set_node_attachment(
        n_ok,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            exact.clone().into(),
        ))),
    );
    store.set_node_attachment(
        n_over,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            over.into(),
        ))),
    );

    let scope = scope_for(&[n_ok, n_over], &[EDGE_TY_A]);
    let mut view = EchoWarpLawpackView::new(&store, scope.clone());
    let read_ok = view
        .read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: n_ok,
            type_id: ATOM_TY,
        })
        .expect("4096-byte atom succeeds");
    assert_eq!(read_ok.as_bytes(), exact.as_slice());

    let read_over = view.read_atom(&AtomQuery {
        warp_id: WARP,
        node_id: n_over,
        type_id: ATOM_TY,
    });
    assert_eq!(read_over, Err(LawpackError::AtomByteBoundExceeded));

    // Also verify echo.warp.atom@1 enforces the exact same 4096 / 4097 boundary.
    let mut atom_view = EchoWarpAtomLawpackView::new(&store, scope);
    assert_eq!(
        atom_view
            .read_atom(&AtomQuery {
                warp_id: WARP,
                node_id: n_ok,
                type_id: ATOM_TY,
            })
            .expect("4096 B succeeds on echo.warp.atom@1")
            .as_bytes()
            .len(),
        4096
    );
    assert_eq!(
        atom_view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: n_over,
            type_id: ATOM_TY,
        }),
        Err(AtomLawpackError::AtomByteBoundExceeded)
    );
}

#[test]
fn exact_outgoing_edge_boundary_16_succeeds_and_17_returns_edge_bound_exceeded() {
    // Oracle: echo.warp@1.Edges = List<..., max=16>.
    let build_star = |count: u8| {
        let root = NodeId([0x01; 32]);
        let mut store = GraphStore::new(WARP);
        let mut allowed = vec![root];
        store.insert_node(root, NodeRecord { ty: NODE_TY });
        for idx in 0..count {
            let child = NodeId([0x10 + idx; 32]);
            allowed.push(child);
            store.insert_node(child, NodeRecord { ty: NODE_TY });
            store.insert_edge(
                root,
                EdgeRecord {
                    id: EdgeId([0x80 + idx; 32]),
                    from: root,
                    to: child,
                    ty: EDGE_TY_A,
                },
            );
        }
        (store, root, allowed)
    };

    let (store_16, root_16, allowed_16) = build_star(16);
    let mut view_16 = EchoWarpLawpackView::new(&store_16, scope_for(&allowed_16, &[EDGE_TY_A]));
    let edges_16 = view_16
        .outgoing_edges(&EdgeQuery {
            warp_id: WARP,
            node_id: root_16,
            edge_type: EDGE_TY_A,
        })
        .expect("16 outgoing edges succeeds");
    assert_eq!(edges_16.as_slice().len(), 16);

    let (store_17, root_17, allowed_17) = build_star(17);
    let mut view_17 = EchoWarpLawpackView::new(&store_17, scope_for(&allowed_17, &[EDGE_TY_A]));
    assert_eq!(
        view_17.outgoing_edges(&EdgeQuery {
            warp_id: WARP,
            node_id: root_17,
            edge_type: EDGE_TY_A,
        }),
        Err(LawpackError::EdgeBoundExceeded)
    );
}

#[test]
fn exact_closure_depth_4_succeeds_and_depth_5_returns_closure_depth_bound_exceeded() {
    // Oracle: echo.warp@1 graphReads.maxClosureDepth = 4.
    let build_chain = |edges: u8| {
        let mut store = GraphStore::new(WARP);
        let mut nodes = Vec::new();
        for idx in 0..=edges {
            let id = NodeId([0x40 + idx; 32]);
            nodes.push(id);
            store.insert_node(id, NodeRecord { ty: NODE_TY });
            store.set_node_attachment(
                id,
                Some(AttachmentValue::Atom(AtomPayload::new(
                    ATOM_TY,
                    vec![idx; 8].into(),
                ))),
            );
        }
        for idx in 0..edges {
            let from = nodes[usize::from(idx)];
            let to = nodes[usize::from(idx + 1)];
            store.insert_edge(
                from,
                EdgeRecord {
                    id: EdgeId([0xa0 + idx; 32]),
                    from,
                    to,
                    ty: EDGE_TY_A,
                },
            );
        }
        (store, nodes)
    };

    let (store_4, nodes_4) = build_chain(4);
    let mut view_4 = EchoWarpLawpackView::new(&store_4, scope_for(&nodes_4, &[EDGE_TY_A]));
    let res_4 = view_4
        .closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: nodes_4[0],
                edge_types: vec![EDGE_TY_A],
                max_nodes: 8,
                max_depth: 10, // pinned ceiling intersects to 4!
                guide: Guide {
                    a: 0,
                    b: 0,
                    follow_a: true,
                    follow_b: false,
                    reach: 10,
                },
            },
            default_closure_selector,
        )
        .expect("depth 4 chain succeeds");
    assert_eq!(res_4.nodes.len(), 5);
    assert_eq!(res_4.occurrences.last().expect("last").depth, 4);

    let (store_5, nodes_5) = build_chain(5);
    let mut view_5 = EchoWarpLawpackView::new(&store_5, scope_for(&nodes_5, &[EDGE_TY_A]));
    assert_eq!(
        view_5.closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: nodes_5[0],
                edge_types: vec![EDGE_TY_A],
                max_nodes: 8,
                max_depth: 10, // pinned ceiling 4 must reject depth 5!
                guide: Guide {
                    a: 0,
                    b: 0,
                    follow_a: true,
                    follow_b: false,
                    reach: 10,
                },
            },
            default_closure_selector,
        ),
        Err(LawpackError::ClosureDepthBoundExceeded)
    );
}

#[test]
fn exact_closure_nodes_8_succeeds_and_9_returns_closure_node_bound_exceeded() {
    // Oracle: echo.warp@1 graphReads.maxClosureNodes = 8.
    let build_fan = |children: u8| {
        let root = NodeId([0x50; 32]);
        let mut store = GraphStore::new(WARP);
        let mut nodes = vec![root];
        store.insert_node(root, NodeRecord { ty: NODE_TY });
        for idx in 0..children {
            let child = NodeId([0x51 + idx; 32]);
            nodes.push(child);
            store.insert_node(child, NodeRecord { ty: NODE_TY });
            store.insert_edge(
                root,
                EdgeRecord {
                    id: EdgeId([0xb0 + idx; 32]),
                    from: root,
                    to: child,
                    ty: EDGE_TY_A,
                },
            );
        }
        (store, nodes)
    };

    // 1 root + 7 children = 8 distinct nodes -> succeeds.
    let (store_8, nodes_8) = build_fan(7);
    let mut view_8 = EchoWarpLawpackView::new(&store_8, scope_for(&nodes_8, &[EDGE_TY_A]));
    let res_8 = view_8
        .closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: nodes_8[0],
                edge_types: vec![EDGE_TY_A],
                max_nodes: 64, // pinned ceiling intersects to 8!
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
        .expect("8 closure nodes succeeds");
    assert_eq!(res_8.nodes.len(), 8);

    // 1 root + 8 children = 9 distinct nodes -> ClosureNodeBoundExceeded.
    let (store_9, nodes_9) = build_fan(8);
    let mut view_9 = EchoWarpLawpackView::new(&store_9, scope_for(&nodes_9, &[EDGE_TY_A]));
    assert_eq!(
        view_9.closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: nodes_9[0],
                edge_types: vec![EDGE_TY_A],
                max_nodes: 64, // pinned ceiling 8 must reject 9th node!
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
        Err(LawpackError::ClosureNodeBoundExceeded)
    );
}

#[test]
fn exact_edge_scan_boundary_64_succeeds_and_65_returns_edge_scan_bound_exceeded() {
    // Oracle: echo.warp@1 graphReads.maxEdgeScans = 64 (every edge in bucket counts, matching or not).
    let build_bucket = |non_matching_count: u8| {
        let root = NodeId([0x60; 32]);
        let target = NodeId([0x61; 32]);
        let mut store = GraphStore::new(WARP);
        store.insert_node(root, NodeRecord { ty: NODE_TY });
        store.insert_node(target, NodeRecord { ty: NODE_TY });
        for idx in 0..non_matching_count {
            store.insert_edge(
                root,
                EdgeRecord {
                    id: EdgeId([0x01 + idx; 32]),
                    from: root,
                    to: target,
                    ty: EDGE_TY_B,
                },
            );
        }
        (store, root, target)
    };

    let (store_64, root_64, target_64) = build_bucket(64);
    let mut view_64 =
        EchoWarpLawpackView::new(&store_64, scope_for(&[root_64, target_64], &[EDGE_TY_A]));
    let edges_64 = view_64
        .outgoing_edges(&EdgeQuery {
            warp_id: WARP,
            node_id: root_64,
            edge_type: EDGE_TY_A,
        })
        .expect("64 scanned bucket edges succeeds");
    assert_eq!(edges_64.as_slice(), []);
    assert_eq!(view_64.budget_usage().edge_scans, 64);

    let (store_65, root_65, target_65) = build_bucket(65);
    let mut view_65 =
        EchoWarpLawpackView::new(&store_65, scope_for(&[root_65, target_65], &[EDGE_TY_A]));
    assert_eq!(
        view_65.outgoing_edges(&EdgeQuery {
            warp_id: WARP,
            node_id: root_65,
            edge_type: EDGE_TY_A,
        }),
        Err(LawpackError::EdgeScanBoundExceeded)
    );
}

#[test]
fn cumulative_read_bytes_ceiling_65536_enforced_across_session() {
    // Oracle: echo.warp@1 budgetCeiling.readBytes = 65536 (`F-2`, `F-13`).
    let node = NodeId([0x77; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(node, NodeRecord { ty: NODE_TY });
    // Each readAtom charges 64 (node) + 64 (attachment metadata) + 4096 (payload) = 4224 bytes.
    // 15 reads = 63,360 bytes (<= 65,536); 16th read would be 67,584 bytes (> 65,536) -> BudgetExceeded!
    store.set_node_attachment(
        node,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            vec![0xab; MAX_ATOM_BYTES].into(),
        ))),
    );

    let mut view = EchoWarpLawpackView::new(&store, scope_for(&[node], &[]));
    for _ in 0..15 {
        view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: node,
            type_id: ATOM_TY,
        })
        .expect("within 65536 readBytes budget");
    }
    assert!(view.budget_usage().read_bytes <= BUDGET_CEILING_READ_BYTES);
    let before = view.budget_usage().read_bytes;
    assert_eq!(
        view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: node,
            type_id: ATOM_TY,
        }),
        Err(LawpackError::BudgetExceeded)
    );
    assert_eq!(
        view.budget_usage().read_bytes,
        before,
        "failed budget charge must not mutate committed usage"
    );
}

#[test]
fn closure_over_cyclic_graph_terminates_with_depth_bound_exceeded_and_supports_selector_obstructions()
 {
    let n0 = NodeId([0x70; 32]);
    let n1 = NodeId([0x71; 32]);
    let mut store = GraphStore::new(WARP);
    for (idx, n) in [n0, n1].into_iter().enumerate() {
        store.insert_node(n, NodeRecord { ty: NODE_TY });
        store.set_node_attachment(
            n,
            Some(AttachmentValue::Atom(AtomPayload::new(
                ATOM_TY,
                vec![u8::try_from(idx).expect("idx"); 16].into(),
            ))),
        );
    }
    store.insert_edge(
        n0,
        EdgeRecord {
            id: EdgeId([0x90; 32]),
            from: n0,
            to: n1,
            ty: EDGE_TY_A,
        },
    );
    store.insert_edge(
        n1,
        EdgeRecord {
            id: EdgeId([0x91; 32]),
            from: n1,
            to: n0,
            ty: EDGE_TY_A,
        },
    );

    let scope = scope_for(&[n0, n1], &[EDGE_TY_A]);
    let query = ClosureQuery {
        warp_id: WARP,
        node_id: n0,
        edge_types: vec![EDGE_TY_A],
        max_nodes: 8,
        max_depth: 4,
        guide: Guide {
            a: 0,
            b: 0,
            follow_a: true,
            follow_b: false,
            reach: 8,
        },
    };

    // Cyclic graph hits ClosureDepthBoundExceeded cleanly within budget.
    let mut view = EchoWarpLawpackView::new(&store, scope.clone());
    assert_eq!(
        view.closure(&query, default_closure_selector),
        Err(LawpackError::ClosureDepthBoundExceeded)
    );

    // Selector reporting sufficient == false yields ClosureSelectorInsufficient.
    let mut view2 = EchoWarpLawpackView::new(&store, scope.clone());
    assert_eq!(
        view2.closure(&query, |cand: &ClosureCandidate| ClosureDecision {
            expand: true,
            guide: cand.guide,
            well_formed: true,
            sufficient: false,
        }),
        Err(LawpackError::ClosureSelectorInsufficient)
    );

    // Selector reporting well_formed == false yields ClosureStorageMalformed.
    let mut view3 = EchoWarpLawpackView::new(&store, scope);
    assert_eq!(
        view3.closure(&query, |cand: &ClosureCandidate| ClosureDecision {
            expand: false,
            guide: cand.guide,
            well_formed: false,
            sufficient: true,
        }),
        Err(LawpackError::ClosureStorageMalformed)
    );
}

#[test]
fn closure_rejects_node_atom_over_64_bytes_with_closure_storage_malformed() {
    // Oracle: echo.warp@1.NodeRow atomBytes: Bytes<max=64> and warp-core edict_read/graph.rs:364.
    let n0 = NodeId([0x81; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(n0, NodeRecord { ty: NODE_TY });
    store.set_node_attachment(
        n0,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            vec![0x55; 65].into(),
        ))),
    );

    let mut view = EchoWarpLawpackView::new(&store, scope_for(&[n0], &[EDGE_TY_A]));
    assert_eq!(
        view.closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: n0,
                edge_types: vec![EDGE_TY_A],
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
        Err(LawpackError::ClosureStorageMalformed)
    );
}

#[test]
fn failing_closure_calls_charge_session_budget_and_exhaust_at_budget_exceeded() {
    // Oracle: AC-2/AC-5 monotonic session metering (MAX_READS=64, MAX_EDGE_SCANS=64, readBytes=65536).
    let root = NodeId([0xa0; 32]);
    let mut store = GraphStore::new(WARP);
    let mut nodes = vec![root];
    store.insert_node(root, NodeRecord { ty: NODE_TY });
    store.set_node_attachment(
        root,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            vec![0x11; 64].into(),
        ))),
    );
    for idx in 0..7u8 {
        let child = NodeId([0xa1 + idx; 32]);
        nodes.push(child);
        store.insert_node(child, NodeRecord { ty: NODE_TY });
        store.set_node_attachment(
            child,
            Some(AttachmentValue::Atom(AtomPayload::new(
                ATOM_TY,
                vec![0x20 + idx; 64].into(),
            ))),
        );
        store.insert_edge(
            root,
            EdgeRecord {
                id: EdgeId([0xc0 + idx; 32]),
                from: root,
                to: child,
                ty: EDGE_TY_A,
            },
        );
    }

    let mut view = EchoWarpLawpackView::new(&store, scope_for(&nodes, &[EDGE_TY_A]));
    let query = ClosureQuery {
        warp_id: WARP,
        node_id: root,
        edge_types: vec![EDGE_TY_A],
        max_nodes: 8,
        max_depth: 4,
        guide: Guide {
            a: 0,
            b: 0,
            follow_a: true,
            follow_b: false,
            reach: 4,
        },
    };

    let mut extracted_rows = 0usize;
    let mut hit_budget_exceeded = false;
    for attempt in 0..100usize {
        let mut seen_in_call = 0usize;
        let res = view.closure(&query, |cand: &ClosureCandidate| {
            seen_in_call += 1;
            extracted_rows += 1;
            ClosureDecision {
                expand: false,
                guide: cand.guide,
                well_formed: true,
                sufficient: seen_in_call < 7,
            }
        });
        let usage = view.budget_usage();
        assert!(usage.reads <= MAX_READS);
        assert!(usage.edge_scans <= MAX_EDGE_SCANS);
        assert!(usage.read_bytes <= BUDGET_CEILING_READ_BYTES);
        if attempt == 0 {
            assert_eq!(res, Err(LawpackError::ClosureSelectorInsufficient));
            assert!(
                usage.reads > 0 && usage.edge_scans > 0 && usage.read_bytes > 0,
                "failing closure must charge executed reads/scans/bytes, got {usage:?}"
            );
        }
        if res == Err(LawpackError::BudgetExceeded) {
            hit_budget_exceeded = true;
            break;
        }
    }
    assert!(
        hit_budget_exceeded,
        "repeated failing closure() calls must hit BudgetExceeded; extracted {extracted_rows} rows"
    );
    assert!(
        extracted_rows < 100,
        "must not allow unbounded selector extraction, extracted {extracted_rows} rows"
    );
}

#[test]
fn edge_scan_bound_exceeded_charges_source_lookup_and_exhausts_max_reads() {
    // Oracle: AC-2/AC-5 MAX_READS=64 & MAX_EDGE_SCANS=64 monotonic session metering.
    let root = NodeId([0xb0; 32]);
    let target = NodeId([0xb1; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(root, NodeRecord { ty: NODE_TY });
    store.insert_node(target, NodeRecord { ty: NODE_TY });
    for idx in 0..65u8 {
        store.insert_edge(
            root,
            EdgeRecord {
                id: EdgeId([0x01 + idx; 32]),
                from: root,
                to: target,
                ty: EDGE_TY_B,
            },
        );
    }

    let mut view = EchoWarpLawpackView::new(&store, scope_for(&[root, target], &[EDGE_TY_A]));
    let query = EdgeQuery {
        warp_id: WARP,
        node_id: root,
        edge_type: EDGE_TY_A,
    };

    for expected_reads in 1..=MAX_READS {
        assert_eq!(
            view.outgoing_edges(&query),
            Err(LawpackError::EdgeScanBoundExceeded)
        );
        let usage = view.budget_usage();
        assert_eq!(usage.reads, expected_reads);
        assert_eq!(usage.edge_scans, 0);
        assert_eq!(usage.read_bytes, expected_reads * 64);
    }
    assert_eq!(
        view.outgoing_edges(&query),
        Err(LawpackError::BudgetExceeded)
    );
    assert_eq!(view.budget_usage().reads, MAX_READS);
}

#[test]
fn pre_lookup_scope_denials_incur_zero_budget_charge_across_all_operations() {
    // Oracle: AC-3 — pre-lookup scope denials must remain zero-charge and oracle-free.
    let root = NodeId([0xc0; 32]);
    let secret = NodeId([0xc1; 32]);
    let ghost = NodeId([0xc2; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(root, NodeRecord { ty: NODE_TY });
    store.insert_node(secret, NodeRecord { ty: NODE_TY });
    store.set_node_attachment(
        secret,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            vec![0x99; 2048].into(),
        ))),
    );

    let scope = scope_for(&[root], &[EDGE_TY_A]);
    let mut view = EchoWarpLawpackView::new(&store, scope);
    assert_eq!(
        view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: secret,
            type_id: ATOM_TY,
        }),
        Err(LawpackError::FootprintLawViolation)
    );
    assert_eq!(
        view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: ghost,
            type_id: ATOM_TY,
        }),
        Err(LawpackError::FootprintLawViolation)
    );
    assert_eq!(
        view.outgoing_edges(&EdgeQuery {
            warp_id: WARP,
            node_id: secret,
            edge_type: EDGE_TY_A,
        }),
        Err(LawpackError::FootprintLawViolation)
    );
    assert_eq!(
        view.closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: secret,
                edge_types: vec![EDGE_TY_A],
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
    assert_eq!(view.budget_usage(), BudgetUsage::default());
}

#[test]
fn mid_traversal_scope_denials_charge_parent_work_without_leaking_target_bytes() {
    // Oracle: AC-2/AC-5 — mid-traversal FootprintLawViolation charges in-scope parent work only.
    let root = NodeId([0xc0; 32]);
    let secret = NodeId([0xc1; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(root, NodeRecord { ty: NODE_TY });
    store.insert_node(secret, NodeRecord { ty: NODE_TY });
    store.set_node_attachment(
        secret,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            vec![0x99; 2048].into(),
        ))),
    );
    store.insert_edge(
        root,
        EdgeRecord {
            id: EdgeId([0xd0; 32]),
            from: root,
            to: secret,
            ty: EDGE_TY_A,
        },
    );

    let scope = scope_for(&[root], &[EDGE_TY_A]);
    let mut edge_view = EchoWarpLawpackView::new(&store, scope.clone());
    assert_eq!(
        edge_view.outgoing_edges(&EdgeQuery {
            warp_id: WARP,
            node_id: root,
            edge_type: EDGE_TY_A,
        }),
        Err(LawpackError::FootprintLawViolation)
    );
    assert_eq!(edge_view.budget_usage().reads, 1);
    assert_eq!(edge_view.budget_usage().edge_scans, 1);
    assert_eq!(edge_view.budget_usage().read_bytes, 128);

    let mut closure_view = EchoWarpLawpackView::new(&store, scope);
    assert_eq!(
        closure_view.closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: root,
                edge_types: vec![EDGE_TY_A],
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
    assert_eq!(closure_view.budget_usage().reads, 2);
    assert_eq!(closure_view.budget_usage().edge_scans, 1);
    assert_eq!(closure_view.budget_usage().read_bytes, 256);
}

#[test]
fn echo_warp_lawpack_error_codes_match_all_14_pinned_obstructions() {
    // Oracle: lawpacks/echo.warp@1/edict.lawpack.json (14 obstructions).
    let expected_warp_codes = [
        (LawpackError::AtomMissing, "echo.warp@1.AtomMissing"),
        (
            LawpackError::AtomTypeMismatch,
            "echo.warp@1.AtomTypeMismatch",
        ),
        (LawpackError::AtomRequired, "echo.warp@1.AtomRequired"),
        (
            LawpackError::AtomByteBoundExceeded,
            "echo.warp@1.AtomByteBoundExceeded",
        ),
        (
            LawpackError::EdgeSourceMissing,
            "echo.warp@1.EdgeSourceMissing",
        ),
        (
            LawpackError::EdgeBoundExceeded,
            "echo.warp@1.EdgeBoundExceeded",
        ),
        (
            LawpackError::EdgeScanBoundExceeded,
            "echo.warp@1.EdgeScanBoundExceeded",
        ),
        (
            LawpackError::ClosureStartMissing,
            "echo.warp@1.ClosureStartMissing",
        ),
        (
            LawpackError::ClosureNodeBoundExceeded,
            "echo.warp@1.ClosureNodeBoundExceeded",
        ),
        (
            LawpackError::ClosureDepthBoundExceeded,
            "echo.warp@1.ClosureDepthBoundExceeded",
        ),
        (
            LawpackError::ClosureScanBoundExceeded,
            "echo.warp@1.ClosureScanBoundExceeded",
        ),
        (
            LawpackError::ClosureWorkBoundExceeded,
            "echo.warp@1.ClosureWorkBoundExceeded",
        ),
        (
            LawpackError::ClosureSelectorInsufficient,
            "echo.warp@1.ClosureSelectorInsufficient",
        ),
        (
            LawpackError::ClosureStorageMalformed,
            "echo.warp@1.ClosureStorageMalformed",
        ),
    ];
    for (err, expected) in expected_warp_codes {
        assert_eq!(err.code(), expected);
    }
}

#[test]
fn echo_warp_atom_lawpack_emits_all_4_pinned_obstruction_coordinates_live() {
    // Oracle: lawpacks/echo.warp.atom@1/edict.lawpack.json (4 obstructions).
    let missing = NodeId([0xd1; 32]);
    let wrong_ty_node = NodeId([0xd2; 32]);
    let portal_node = NodeId([0xd3; 32]);
    let huge_node = NodeId([0xd4; 32]);
    let alt_atom_ty = TypeId([0x03; 32]);
    let mut store = GraphStore::new(WARP);
    for n in [wrong_ty_node, portal_node, huge_node] {
        store.insert_node(n, NodeRecord { ty: NODE_TY });
    }
    store.set_node_attachment(
        wrong_ty_node,
        Some(AttachmentValue::Atom(AtomPayload::new(
            alt_atom_ty,
            b"alt".to_vec().into(),
        ))),
    );
    store.set_node_attachment(
        portal_node,
        Some(AttachmentValue::Descend(WarpId([0x99; 32]))),
    );
    store.set_node_attachment(
        huge_node,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            vec![0x55; MAX_ATOM_BYTES + 1].into(),
        ))),
    );

    let scope = ReadScope {
        allowed_node_ids: BTreeSet::from([missing, wrong_ty_node, portal_node, huge_node]),
        allowed_node_types: BTreeSet::from([NODE_TY]),
        allowed_edge_types: BTreeSet::new(),
        allowed_atom_types: BTreeSet::from([ATOM_TY, alt_atom_ty]),
    };
    let mut atom_view = EchoWarpAtomLawpackView::new(&store, scope);
    assert_eq!(
        atom_view
            .read_atom(&AtomQuery {
                warp_id: WARP,
                node_id: missing,
                type_id: ATOM_TY,
            })
            .expect_err("missing")
            .code(),
        "echo.warp.atom@1.AtomMissing"
    );
    assert_eq!(
        atom_view
            .read_atom(&AtomQuery {
                warp_id: WARP,
                node_id: wrong_ty_node,
                type_id: ATOM_TY,
            })
            .expect_err("type mismatch")
            .code(),
        "echo.warp.atom@1.AtomTypeMismatch"
    );
    assert_eq!(
        atom_view
            .read_atom(&AtomQuery {
                warp_id: WARP,
                node_id: portal_node,
                type_id: ATOM_TY,
            })
            .expect_err("portal descend")
            .code(),
        "echo.warp.atom@1.AtomRequired"
    );
    assert_eq!(
        atom_view
            .read_atom(&AtomQuery {
                warp_id: WARP,
                node_id: huge_node,
                type_id: ATOM_TY,
            })
            .expect_err("too large")
            .code(),
        "echo.warp.atom@1.AtomByteBoundExceeded"
    );
    assert_eq!(
        AtomLawpackError::FootprintLawViolation.code(),
        "FootprintLawViolation"
    );
    assert_eq!(AtomLawpackError::BudgetExceeded.code(), "BudgetExceeded");
    assert_eq!(AtomLawpackError::UnreachableWarp.code(), "UnreachableWarp");
    assert_eq!(AtomLawpackError::InvalidQuery.code(), "InvalidQuery");
}

#[test]
fn exact_read_bytes_ceiling_65536_succeeds_and_65537_returns_budget_exceeded() {
    // Oracle: echo.warp@1 & echo.warp.atom@1 budgetCeiling.readBytes = 65536 (+0 / +1 boundary).
    // Each readAtom charges 64 (node) + 64 (attachment) + payload_len.
    // 16 * (128 + 3968) = 65_536 exactly; 15 * 4096 + (128 + 3969) = 65_537 -> BudgetExceeded.
    let n_fit = NodeId([0xe0; 32]);
    let n_plus1 = NodeId([0xe1; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(n_fit, NodeRecord { ty: NODE_TY });
    store.insert_node(n_plus1, NodeRecord { ty: NODE_TY });
    store.set_node_attachment(
        n_fit,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            vec![0x11; 3_968].into(),
        ))),
    );
    store.set_node_attachment(
        n_plus1,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            vec![0x22; 3_969].into(),
        ))),
    );

    let scope = scope_for(&[n_fit, n_plus1], &[]);
    let mut exact_view = EchoWarpLawpackView::new(&store, scope.clone());
    for _ in 0..16 {
        exact_view
            .read_atom(&AtomQuery {
                warp_id: WARP,
                node_id: n_fit,
                type_id: ATOM_TY,
            })
            .expect("exact 65536 bytes succeeds");
    }
    assert_eq!(
        exact_view.budget_usage().read_bytes,
        BUDGET_CEILING_READ_BYTES
    );
    assert_eq!(exact_view.budget_usage().reads, 16);

    let mut over_view = EchoWarpLawpackView::new(&store, scope.clone());
    for _ in 0..15 {
        over_view
            .read_atom(&AtomQuery {
                warp_id: WARP,
                node_id: n_fit,
                type_id: ATOM_TY,
            })
            .expect("first 61440 bytes succeed");
    }
    assert_eq!(over_view.budget_usage().read_bytes, 61_440);
    assert_eq!(
        over_view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: n_plus1,
            type_id: ATOM_TY,
        }),
        Err(LawpackError::BudgetExceeded)
    );
    assert_eq!(over_view.budget_usage().read_bytes, 61_440);

    // Companion echo.warp.atom@1 enforces the exact same 65536 / 65537 ceiling.
    let mut atom_over_view = EchoWarpAtomLawpackView::new(&store, scope);
    for _ in 0..15 {
        atom_over_view
            .read_atom(&AtomQuery {
                warp_id: WARP,
                node_id: n_fit,
                type_id: ATOM_TY,
            })
            .expect("first 61440 bytes succeed on echo.warp.atom@1");
    }
    assert_eq!(
        atom_over_view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: n_plus1,
            type_id: ATOM_TY,
        }),
        Err(AtomLawpackError::BudgetExceeded)
    );
    assert_eq!(atom_over_view.budget_usage().read_bytes, 61_440);
}

#[test]
fn exact_max_reads_64_succeeds_and_65_returns_budget_exceeded() {
    // Oracle: echo.warp@1 footprintLaw.max_reads = 64 (+0 / +1 boundary).
    let node = NodeId([0xe2; 32]);
    let mut store = GraphStore::new(WARP);
    store.insert_node(node, NodeRecord { ty: NODE_TY });
    store.set_node_attachment(
        node,
        Some(AttachmentValue::Atom(AtomPayload::new(
            ATOM_TY,
            Vec::new().into(),
        ))),
    );

    let mut view = EchoWarpLawpackView::new(&store, scope_for(&[node], &[]));
    for _ in 0..MAX_READS {
        view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: node,
            type_id: ATOM_TY,
        })
        .expect("up to 64 reads succeed");
    }
    assert_eq!(view.budget_usage().reads, MAX_READS);
    assert_eq!(
        view.read_atom(&AtomQuery {
            warp_id: WARP,
            node_id: node,
            type_id: ATOM_TY,
        }),
        Err(LawpackError::BudgetExceeded)
    );
    assert_eq!(view.budget_usage().reads, MAX_READS);
}

#[test]
fn exact_closure_edges_12_succeeds_and_13_returns_closure_work_bound_exceeded() {
    // Oracle: echo.warp@1 Closure.edges = List<..., max=12> (+0 / +1 boundary).
    let build_parallel = |count: u8| {
        let n0 = NodeId([0xe4; 32]);
        let n1 = NodeId([0xe5; 32]);
        let mut store = GraphStore::new(WARP);
        store.insert_node(n0, NodeRecord { ty: NODE_TY });
        store.insert_node(n1, NodeRecord { ty: NODE_TY });
        for idx in 0..count {
            store.insert_edge(
                n0,
                EdgeRecord {
                    id: EdgeId([0x40 + idx; 32]),
                    from: n0,
                    to: n1,
                    ty: EDGE_TY_A,
                },
            );
        }
        (store, n0, n1)
    };
    let no_expand = |cand: &ClosureCandidate| ClosureDecision {
        expand: false,
        guide: cand.guide,
        well_formed: true,
        sufficient: true,
    };

    let (store_12, n0_12, n1_12) = build_parallel(12);
    let mut view_12 = EchoWarpLawpackView::new(&store_12, scope_for(&[n0_12, n1_12], &[EDGE_TY_A]));
    let closure_12 = view_12
        .closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: n0_12,
                edge_types: vec![EDGE_TY_A],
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
            no_expand,
        )
        .expect("12 closure edges succeeds");
    assert_eq!(closure_12.edges.len(), MAX_CLOSURE_EDGES);
    assert_eq!(closure_12.occurrences.len(), 1);

    let (store_13, n0_13, n1_13) = build_parallel(13);
    let mut view_13 = EchoWarpLawpackView::new(&store_13, scope_for(&[n0_13, n1_13], &[EDGE_TY_A]));
    assert_eq!(
        view_13.closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: n0_13,
                edge_types: vec![EDGE_TY_A],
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
            no_expand,
        ),
        Err(LawpackError::ClosureWorkBoundExceeded)
    );
}

#[test]
fn exact_closure_occurrences_12_succeeds_and_13_returns_closure_work_bound_exceeded() {
    // Oracle: echo.warp@1 Closure.occurrences = List<..., max=12> (+0 / +1 boundary).
    // Root is occurrence #1, so 11 expanded edges yield 12 occurrences; 12 edges yield 13 -> error
    // (while closure.edges stays <= 12 so the occurrence bound specifically triggers).
    let build_parallel = |count: u8| {
        let n0 = NodeId([0xe6; 32]);
        let n1 = NodeId([0xe7; 32]);
        let mut store = GraphStore::new(WARP);
        store.insert_node(n0, NodeRecord { ty: NODE_TY });
        store.insert_node(n1, NodeRecord { ty: NODE_TY });
        for idx in 0..count {
            store.insert_edge(
                n0,
                EdgeRecord {
                    id: EdgeId([0x60 + idx; 32]),
                    from: n0,
                    to: n1,
                    ty: EDGE_TY_A,
                },
            );
        }
        (store, n0, n1)
    };

    let (store_11, n0_11, n1_11) = build_parallel(11);
    let mut view_11 = EchoWarpLawpackView::new(&store_11, scope_for(&[n0_11, n1_11], &[EDGE_TY_A]));
    let closure_11 = view_11
        .closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: n0_11,
                edge_types: vec![EDGE_TY_A],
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
        .expect("12 closure occurrences succeeds");
    assert_eq!(closure_11.occurrences.len(), MAX_CLOSURE_OCCURRENCES);
    assert_eq!(closure_11.edges.len(), 11);

    let (store_12, n0_12, n1_12) = build_parallel(12);
    let mut view_12 = EchoWarpLawpackView::new(&store_12, scope_for(&[n0_12, n1_12], &[EDGE_TY_A]));
    assert_eq!(
        view_12.closure(
            &ClosureQuery {
                warp_id: WARP,
                node_id: n0_12,
                edge_types: vec![EDGE_TY_A],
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
        Err(LawpackError::ClosureWorkBoundExceeded)
    );
}
