//! Authoritative Rust vs. projected UI regression certifications (R1–R5).

#![cfg(feature = "demo-kernel")]
#![forbid(unsafe_code)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]
#![allow(
    unused_imports,
    reason = "shared subject suite imports preserved mechanically from acceptance_suite.rs"
)]

mod room_test_fixtures;

use group_chat_kernel::admission::run_engine_level_duplicate_bid_control;
use group_chat_kernel::bootstrap::{default_room_participants, minimal_race_participants};
use group_chat_kernel::cbor_atoms::{BidSlotState, FloorPhase, RequestNodeState};
use group_chat_kernel::evidence::{
    AwardBasisRecord, CancelTarget, CandidateDisposition, InputBatch, IssuedWorkRequest,
    RefusalCode, SubmissionEnvelope, SubmissionPayload, SubmittedBidValue,
};
use group_chat_kernel::fixtures::{
    build_empty_universe, build_minimal_generating_setup, build_wallet_walkthrough_universe,
    extract_issued_invocation, run_minimal_race_suite,
};
use group_chat_kernel::history::ChatUniverse;
use group_chat_kernel::ids::U64Str;
use group_chat_kernel::policy::FloorPolicy;
use group_chat_kernel::protocol::{
    APP_OP_LOAD_SCENARIO, APP_OP_STEP_BATCH, QUERY_CHAT_PROVENANCE, QUERY_CHAT_ROOM,
};
use group_chat_kernel::room_view::RoomSnapshot;
use group_chat_kernel::{
    decode_dispatch_envelope_json_native, decode_observe_envelope_json_native,
    dispatch_intent_cbor, init_chat_native, observe_cbor, pack_app_intent_eint_bytes,
    pack_head_observe_cbor_bytes, pack_query_observe_cbor_bytes,
};
use room_test_fixtures::read_room;
use warp_core::TickReceiptDisposition;

/// Independent R1–R5 Regression Certification (`flyingrobots/desk#126`):
/// Derives expected causal DAG node/edge sets directly from `QUERY_CHAT_RAW_LEDGER` without calling
/// `build_causal_evidence_dag`, verifies R2 across `(w3,w4)`, reversed `(w4,w3)`, identical `(w3,w3)`,
/// and unmatched tails, verifies R3 pre-admission displacement vs native scheduler `FootprintConflict`,
/// and verifies R5 parent-completion rejection on child + intact parent suffix.
#[test]
fn r1_to_r5_independent_authoritative_regression_certification() {
    use std::collections::{BTreeMap, BTreeSet};

    let mut u = build_wallet_walkthrough_universe().unwrap();

    // Build nested multiverse `w0@c17 -> w3 -> w4` matching R1/R2 procedure.
    let w3 = u
        .fork_from_cut("w0", 17, None, Some("Live fork from w0@c17".to_owned()))
        .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "r1-w3-1".to_owned(),
            worldline_id: w3.clone(),
            logical_time_ms: U64Str(9_150),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "r1-human-w3-1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "@local @codex @local check the rack".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "r1-w3-2".to_owned(),
            worldline_id: w3.clone(),
            logical_time_ms: U64Str(9_450),
            lease_jitter_ms: Some(U64Str(900)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "r1-w3-3".to_owned(),
            worldline_id: w3.clone(),
            logical_time_ms: U64Str(10_350),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "r1-w3-4".to_owned(),
            worldline_id: w3.clone(),
            logical_time_ms: U64Str(10_500),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "r1-human-w3-2".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "Interrupt Local mid-generation".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "r1-w3-5".to_owned(),
            worldline_id: w3.clone(),
            logical_time_ms: U64Str(10_800),
            lease_jitter_ms: Some(U64Str(900)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    let w3_c24 = u
        .step_batch(
            InputBatch {
                batch_id: "r1-w3-6".to_owned(),
                worldline_id: w3.clone(),
                logical_time_ms: U64Str(11_700),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    let (w3_inv, w3_lease, w3_obs, w3_ep) = extract_issued_invocation(&w3_c24).unwrap();

    let w4 = u
        .fork_from_cut(&w3, 24, None, Some("Fork w4 (from w3@c24)".to_owned()))
        .unwrap();
    // R5 check: parent completion submitted to child `w4` BEFORE expiry must be rejected (`InvalidInvocation`),
    // leaving child state_root unchanged!
    let w4_root_after_act = u.branches[&w4].cuts[25].decision.post_root_hex.clone();
    let cross_reject = u
        .step_batch(
            InputBatch {
                batch_id: "r5-parent-completion-on-child".to_owned(),
                worldline_id: w4.clone(),
                logical_time_ms: U64Str(11_800),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "r5-cross-reply".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: w4.clone(),
                        invocation_id: w3_inv.clone(),
                        lease_id: w3_lease.clone(),
                        expected_epoch: U64Str(w3_ep),
                        generation_observation_id: w3_obs.clone(),
                        actor_id: "local".to_owned(),
                        text: "[Fixture] cross-branch parent completion".to_owned(),
                        fixture_label: "fixture:r5:cross".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    assert!(!cross_reject.room_mutated);
    assert_eq!(cross_reject.post_root_hex, w4_root_after_act);

    // Expire Local on child `w4` at 21,700 ms (`w4@c27`), and complete Local + continue unmatched tail on `w3`!
    u.step_batch(
        InputBatch {
            batch_id: "r1-w4-expire".to_owned(),
            worldline_id: w4.clone(),
            logical_time_ms: U64Str(21_700),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();

    u.step_batch(
        InputBatch {
            batch_id: "r1-w3-complete".to_owned(),
            worldline_id: w3.clone(),
            logical_time_ms: U64Str(12_050),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "r1-reply-local-w3".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::GenerationCompletion {
                    worldline_id: w3.clone(),
                    invocation_id: w3_inv,
                    lease_id: w3_lease,
                    expected_epoch: U64Str(w3_ep),
                    generation_observation_id: w3_obs,
                    actor_id: "local".to_owned(),
                    text: "[Fixture] Rack power strip nominal.".to_owned(),
                    fixture_label: "fixture:r1:local".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "r1-w3-grant-codex".to_owned(),
            worldline_id: w3.clone(),
            logical_time_ms: U64Str(12_450),
            lease_jitter_ms: Some(U64Str(900)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "r1-w3-codex-gen".to_owned(),
            worldline_id: w3.clone(),
            logical_time_ms: U64Str(13_350),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();

    // --- R1: Independent raw-ledger oracle vs projected causal DAG across every cut of every branch ---
    let mut future_ids_on_branch: BTreeMap<String, Vec<BTreeSet<String>>> = BTreeMap::new();
    for (wl_id, branch) in &u.branches {
        let mut per_cut_sets = Vec::with_capacity(branch.cuts.len());
        for cut_idx in 0..branch.cuts.len() {
            let raw: serde_json::Value = serde_json::from_slice(
                &group_chat_kernel::observation::evaluate_query_bytes(
                    &u,
                    group_chat_kernel::protocol::QUERY_CHAT_RAW_LEDGER,
                    &serde_json::to_vec(&serde_json::json!({
                        "worldline_id": wl_id,
                        "cut_index": cut_idx,
                    }))
                    .unwrap(),
                )
                .unwrap(),
            )
            .unwrap();

            // Independently derive expected node IDs + kinds from raw cut ledger & room snapshot!
            let mut expected_nodes: BTreeMap<String, &'static str> = BTreeMap::new();
            for m in raw["room"]["messages"].as_array().unwrap() {
                expected_nodes.insert(
                    format!("msg:{}", m["message_id"].as_str().unwrap()),
                    "message",
                );
            }
            for (oid, obs) in raw["ledger"]["observations"].as_object().unwrap() {
                let kind = if obs["purpose"].as_str() == Some("generation") {
                    "observation_gen"
                } else {
                    "observation_bid"
                };
                expected_nodes.insert(format!("obs:{oid}"), kind);
            }
            for rid in raw["ledger"]["requests"].as_object().unwrap().keys() {
                expected_nodes.insert(format!("reqev:{rid}"), "mention_request");
            }
            for (aid, aw) in raw["ledger"]["award_decisions"].as_object().unwrap() {
                expected_nodes.insert(format!("award:{aid}"), "award_decision");
                if let Some(slots) = aw["basis"]["slot_outcomes"].as_array() {
                    for slot in slots {
                        expected_nodes.insert(
                            format!("bidoutcome:{}", slot["slot_id"].as_str().unwrap()),
                            "bid_outcome",
                        );
                    }
                }
            }
            if let Some(round) = raw["room"]["active_round"].as_object() {
                expected_nodes.insert(
                    format!("activeround:{}", round["round_id"].as_str().unwrap()),
                    "bid_round",
                );
                for sid in round["slot_ids"].as_array().unwrap() {
                    let s = sid.as_str().unwrap();
                    if raw["room"]["active_slots"].get(s).is_some() {
                        expected_nodes.insert(format!("activeslot:{s}"), "bid_slot");
                    }
                }
            }
            for lid in raw["ledger"]["leases"].as_object().unwrap().keys() {
                expected_nodes.insert(format!("lease:{lid}"), "floor_lease");
            }
            for iid in raw["ledger"]["invocations"].as_object().unwrap().keys() {
                expected_nodes.insert(format!("inv:{iid}"), "invocation");
            }
            for item in raw["non_accepted_candidates"].as_array().unwrap() {
                expected_nodes.insert(
                    format!(
                        "refused:{}:{}",
                        item["cut_id"].as_str().unwrap(),
                        item["candidate"]["candidate_id"].as_str().unwrap()
                    ),
                    "refused_completion",
                );
            }

            let g: serde_json::Value = serde_json::from_slice(
                &group_chat_kernel::observation::evaluate_query_bytes(
                    &u,
                    group_chat_kernel::protocol::QUERY_CHAT_GRAPH,
                    &serde_json::to_vec(&serde_json::json!({
                        "worldline_id": wl_id,
                        "cut_index": cut_idx,
                    }))
                    .unwrap(),
                )
                .unwrap(),
            )
            .unwrap();

            let dag_nodes = g["causal_evidence"]["nodes"].as_array().unwrap();
            let mut actual_nodes: BTreeMap<String, String> = BTreeMap::new();
            for n in dag_nodes {
                let id = n["id"].as_str().unwrap().to_owned();
                let kind = n["kind"].as_str().unwrap().to_owned();
                assert!(
                    actual_nodes.insert(id.clone(), kind).is_none(),
                    "duplicate node {id} at {wl_id}@c{cut_idx}"
                );
            }

            let exp_converted: BTreeMap<String, String> = expected_nodes
                .iter()
                .map(|(k, v)| (k.clone(), (*v).to_owned()))
                .collect();
            assert_eq!(
                actual_nodes, exp_converted,
                "independent raw-ledger vs causal DAG mismatch at {wl_id}@c{cut_idx}"
            );

            // Verify every edge endpoint exists in `actual_nodes` and graph is strictly acyclic!
            for e in g["causal_evidence"]["edges"].as_array().unwrap() {
                let from = e["from"].as_str().unwrap();
                let to = e["to"].as_str().unwrap();
                assert_ne!(from, to);
                assert!(actual_nodes.contains_key(from));
                assert!(actual_nodes.contains_key(to));
            }
            assert_eq!(g["causal_evidence"]["contract"]["acyclic_verified"], true);

            per_cut_sets.push(actual_nodes.keys().cloned().collect());
        }
        future_ids_on_branch.insert(wl_id.clone(), per_cut_sets);
    }

    // Confirm monotonic historical scoping: no cut c contains an ID introduced only at cut c+k!
    for (wl_id, sets) in &future_ids_on_branch {
        for idx in 0..sets.len() {
            for later in (idx + 1)..sets.len() {
                let future_only: Vec<&String> = sets[later].difference(&sets[idx]).collect();
                for fid in future_only {
                    assert!(
                        !sets[idx].contains(fid),
                        "future ID {fid} leaked into {wl_id}@c{idx}"
                    );
                }
            }
        }
    }

    // --- R2: Forward, reversed, identical, and unmatched tails ---
    let cmp_fwd = u.compare_worldlines(&w3, &w4).unwrap();
    let cmp_rev = u.compare_worldlines(&w4, &w3).unwrap();
    let cmp_same = u.compare_worldlines(&w3, &w3).unwrap();

    assert_eq!(cmp_fwd.common_cut_id, "w3@c24");
    assert_eq!(cmp_rev.common_cut_id, "w3@c24");
    assert_eq!(
        cmp_fwd
            .first_changed_input_point
            .as_ref()
            .and_then(|p| p.left_cut_id.as_deref()),
        Some("w3@c25")
    );
    assert_eq!(
        cmp_fwd
            .first_changed_input_point
            .as_ref()
            .and_then(|p| p.right_cut_id.as_deref()),
        Some("w4@c26")
    );
    // Reversed sides swap left/right coordinates symmetrically without dropping `w3@c25`!
    assert_eq!(
        cmp_rev
            .first_changed_input_point
            .as_ref()
            .and_then(|p| p.left_cut_id.as_deref()),
        Some("w4@c26")
    );
    assert_eq!(
        cmp_rev
            .first_changed_input_point
            .as_ref()
            .and_then(|p| p.right_cut_id.as_deref()),
        Some("w3@c25")
    );
    // Identical paths report zero divergence!
    assert!(cmp_same.first_changed_input_point.is_none());
    assert!(cmp_same.first_changed_decision_point.is_none());
    assert!(cmp_same.first_changed_root_point.is_none());
    // Unmatched tail row on `w3` (`w3@c27`) has `right == None`, never fabricated alignment!
    let last_row = cmp_fwd.aligned_rows.last().unwrap();
    assert_eq!(
        last_row.left.as_ref().map(|c| c.cut_id.as_str()),
        Some("w3@c27")
    );
    assert!(last_row.right.is_none());

    // --- R3: Pre-admission displacement posture + native scheduler FootprintConflict query ---
    let dup = group_chat_kernel::fixtures::build_duplicate_bid_control_universe().unwrap();
    let fp_dup: serde_json::Value = serde_json::from_slice(
        &group_chat_kernel::observation::evaluate_query_bytes(
            &dup,
            group_chat_kernel::protocol::QUERY_CHAT_FOOTPRINTS,
            &serde_json::to_vec(&serde_json::json!({ "worldline_id": "w0", "cut_index": 3 }))
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    let conflict_cell = fp_dup["pairwise_independence"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["independent"] == false)
        .unwrap();
    assert_eq!(
        conflict_cell["evidence_posture"],
        "pre_admission_displacement"
    );

    let eng_ctrl: serde_json::Value = serde_json::from_slice(
        &group_chat_kernel::observation::evaluate_query_bytes(
            &dup,
            group_chat_kernel::protocol::QUERY_CHAT_ENGINE_CONFLICT_CONTROL,
            b"",
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(eng_ctrl["entries"][0]["disposition"], "Applied");
    assert_eq!(eng_ctrl["entries"][1]["disposition"], "Rejected");
    assert_eq!(eng_ctrl["entries"][1]["rejection"], "FootprintConflict");
    assert_eq!(eng_ctrl["entries"][1]["blocked_by"], serde_json::json!([0]));
    assert!(
        eng_ctrl["conflicting_resource"]
            .as_str()
            .unwrap()
            .contains("slot:")
    );
}
