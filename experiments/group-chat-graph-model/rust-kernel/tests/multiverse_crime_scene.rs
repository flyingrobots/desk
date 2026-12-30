//! Multiverse branch comparison alignment and complete Evidence DAG projection.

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

/// Regression test for the nested-fork "multiverse crime scene" (`w0@c17 -> w3 -> w4`):
/// 1. Every single cut across `w0`, `w1`, `w2`, `w3`, `w4` satisfies the Evidence DAG completeness
///    and acyclicity contract (`dag_counts == ledger_counts`, `unaccounted_entities == []`,
///    including `16/16` observations, `5/5` awards, `7/7` invocations at `w4@c26` and `4/4` invocations at `w1@c19`).
/// 2. `compare_worldlines("w3", "w4")` isolates `w4@c25` Branch Activation onto its own row and
///    identifies `first_changed_input` as `w3@c25` (Local's reply completion) vs `w4@c26` (Local's timeout),
///    never skipping `w3@c25` due to ordinal shift.
#[test]
fn multiverse_crime_scene_evidence_completeness_and_branch_comparison() {
    let mut u = build_wallet_walkthrough_universe().unwrap();

    // Verify `w1@c19` has 4/4 invocations in the Evidence DAG (including parent's retired_on_fork invocation!).
    let g_w1_19: serde_json::Value = serde_json::from_slice(
        &group_chat_kernel::observation::evaluate_query_bytes(
            &u,
            group_chat_kernel::protocol::QUERY_CHAT_GRAPH,
            &serde_json::to_vec(&serde_json::json!({ "worldline_id": "w1", "cut_index": 19 }))
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        g_w1_19["causal_evidence"]["contract"]["complete_coverage_verified"],
        true
    );
    assert_eq!(
        g_w1_19["causal_evidence"]["contract"]["ledger_counts"]["invocations"],
        4
    );
    assert_eq!(
        g_w1_19["causal_evidence"]["contract"]["dag_counts"]["invocations"],
        4
    );

    // 1. Fork `w3` from `w0@c17` while Codex is generating (`t = 9000ms` -> `w3@c18` branch activation).
    let w3 = u
        .fork_from_cut("w0", 17, None, Some("Live fork from w0@c17".to_owned()))
        .unwrap();
    assert_eq!(w3, "w3");

    // 2. Submit `@local @codex @local check the rack 🎛️` at `t = 9150ms` (`w3@c19`).
    u.step_batch(
        InputBatch {
            batch_id: "ui-batch-w3-1".to_owned(),
            worldline_id: "w3".to_owned(),
            logical_time_ms: U64Str(9_150),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "ui-human-w3-1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "@local @codex @local check the rack 🎛️".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();

    // 3. Debounce (`w3@c20` at 9450ms, jitter 900ms) -> Local typing -> Local begins generation (`w3@c21` at 10350ms).
    u.step_batch(
        InputBatch {
            batch_id: "ui-batch-w3-2".to_owned(),
            worldline_id: "w3".to_owned(),
            logical_time_ms: U64Str(9_450),
            lease_jitter_ms: Some(U64Str(900)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "ui-batch-w3-3".to_owned(),
            worldline_id: "w3".to_owned(),
            logical_time_ms: U64Str(10_350),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();

    // 4. Interrupt Local mid-generation at `10500ms` (`w3@c22` -> Local's direct request returns to front of queue!).
    u.step_batch(
        InputBatch {
            batch_id: "ui-batch-w3-4".to_owned(),
            worldline_id: "w3".to_owned(),
            logical_time_ms: U64Str(10_500),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "ui-human-w3-2".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "Hold on, check power strip B first.".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();

    // 5. Debounce (`w3@c23` at 10800ms, jitter 900ms) -> Local begins generation at `11700ms` (`w3@c24`, deadline `21700ms`!).
    u.step_batch(
        InputBatch {
            batch_id: "ui-batch-w3-5".to_owned(),
            worldline_id: "w3".to_owned(),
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
                batch_id: "ui-batch-w3-6".to_owned(),
                worldline_id: "w3".to_owned(),
                logical_time_ms: U64Str(11_700),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert_eq!(w3_c24.cut_id, "w3@c24");
    let (w3_inv, w3_lease, w3_obs, w3_ep) = extract_issued_invocation(&w3_c24).unwrap();

    // 6. Fork `w4` from `w3@c24` (`w4@c25` branch activation) and expire Local's generation at `21700ms` (`w4@c26`)!
    let w4 = u
        .fork_from_cut("w3", 24, None, Some("Fork w4 (from w3@c24)".to_owned()))
        .unwrap();
    assert_eq!(w4, "w4");
    let w4_c26 = u
        .step_batch(
            InputBatch {
                batch_id: "ui-batch-w4-expire".to_owned(),
                worldline_id: "w4".to_owned(),
                logical_time_ms: U64Str(21_700),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert_eq!(w4_c26.cut_id, "w4@c26");

    // Verify Evidence DAG at `w4@c26` has 16/16 observations, 5/5 awards, 7/7 invocations, 0 unaccounted!
    let g_w4_26: serde_json::Value = serde_json::from_slice(
        &group_chat_kernel::observation::evaluate_query_bytes(
            &u,
            group_chat_kernel::protocol::QUERY_CHAT_GRAPH,
            &serde_json::to_vec(&serde_json::json!({ "worldline_id": "w4", "cut_index": 26 }))
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    let contract = &g_w4_26["causal_evidence"]["contract"];
    assert_eq!(contract["acyclic_verified"], true);
    assert_eq!(contract["complete_coverage_verified"], true);
    assert_eq!(contract["ledger_counts"]["observations"], 16);
    assert_eq!(contract["dag_counts"]["observations"], 16);
    assert_eq!(contract["ledger_counts"]["awards"], 5);
    assert_eq!(contract["dag_counts"]["awards"], 5);
    assert_eq!(contract["ledger_counts"]["invocations"], 7);
    assert_eq!(contract["dag_counts"]["invocations"], 7);

    // 7. Return to `w3`, let Local finish at `12050ms` (`w3@c25`), then grant Codex floor (`w3@c26`) and start Codex generation (`w3@c27`).
    u.step_batch(
        InputBatch {
            batch_id: "ui-batch-w3-local-reply".to_owned(),
            worldline_id: "w3".to_owned(),
            logical_time_ms: U64Str(12_050),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "ui-reply-local-w3".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::GenerationCompletion {
                    worldline_id: "w3".to_owned(),
                    invocation_id: w3_inv,
                    lease_id: w3_lease,
                    expected_epoch: U64Str(w3_ep),
                    generation_observation_id: w3_obs,
                    actor_id: "local".to_owned(),
                    text: "[Synthetic local fixture] Power strip B is drawing steady 1.4A."
                        .to_owned(),
                    fixture_label: "synthetic:w3:local".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "ui-batch-w3-grant-codex".to_owned(),
            worldline_id: "w3".to_owned(),
            logical_time_ms: U64Str(12_450),
            lease_jitter_ms: Some(U64Str(900)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "ui-batch-w3-codex-gen".to_owned(),
            worldline_id: "w3".to_owned(),
            logical_time_ms: U64Str(13_350),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();

    // 8. Verify `compare_worldlines("w3", "w4")` identifies `w3@c25` (Local's completion) vs `w4@c26` (Local's timeout)!
    let cmp = u.compare_worldlines("w3", "w4").unwrap();
    assert_eq!(cmp.common_cut_id, "w3@c24");
    assert_eq!(
        cmp.branch_activation_cut.as_ref().map(|t| t.0.as_str()),
        Some("w4@c25")
    );
    let pt = cmp
        .first_changed_input_point
        .expect("must detect first changed input");
    assert_eq!(pt.post_fork_ordinal, 1);
    assert_eq!(pt.left_cut_id.as_deref(), Some("w3@c25"));
    assert_eq!(pt.right_cut_id.as_deref(), Some("w4@c26"));
    assert!(pt.left_detail.contains("w3@c25") && pt.left_detail.contains("local reply"));
    assert!(pt.right_detail.contains("w4@c26") && pt.right_detail.contains("expired"));

    // 9. Exhaustively verify Evidence DAG contract on EVERY cut of EVERY worldline (`w0`..`w4`)!
    for (wl_id, branch) in &u.branches {
        for cut_idx in 0..branch.cuts.len() {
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
            assert_eq!(
                g["causal_evidence"]["contract"]["acyclic_verified"], true,
                "cycle detected at {wl_id}@c{cut_idx}"
            );
            assert_eq!(
                g["causal_evidence"]["contract"]["complete_coverage_verified"], true,
                "incomplete evidence coverage at {wl_id}@c{cut_idx}: {:?}",
                g["causal_evidence"]["contract"]
            );
        }
    }
}
