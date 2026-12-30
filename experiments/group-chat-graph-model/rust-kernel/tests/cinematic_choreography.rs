//! Cinematic parallel-bidding choreography and engine-level duplicate-bid conflict control.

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

/// Verifies structured choreography evidence, 5-class footprint matrix cells (`shared_reads`,
/// `write_write_conflict`, `read_write_conflict`), and the `"duplicate_bid_control"` negative-control scenario.
#[test]
fn cinematic_choreography_and_duplicate_bid_control_evidence() {
    let dup = group_chat_kernel::fixtures::build_duplicate_bid_control_universe().unwrap();
    assert_eq!(dup.cursor, ("w0".to_owned(), 3));

    // Cut 3: Agy + two competing Codex bids on `codex` slot
    let fp3: serde_json::Value = serde_json::from_slice(
        &group_chat_kernel::observation::evaluate_query_bytes(
            &dup,
            group_chat_kernel::protocol::QUERY_CHAT_FOOTPRINTS,
            &serde_json::to_vec(&serde_json::json!({ "worldline_id": "w0", "cut_index": 3 }))
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();

    let cells = fp3["pairwise_independence"].as_array().unwrap();
    assert_eq!(cells.len(), 3);
    assert!(
        cells.iter().any(|c| c["classification"] == "shared_reads"
            && c["evidence_posture"] == "declared_and_observed"
            && !c["shared_reads"].as_array().unwrap().is_empty()),
        "Agy x Codex#1 must be classified as shared_reads with declared_and_observed posture"
    );
    assert!(
        cells
            .iter()
            .any(|c| c["classification"] == "write_write_conflict"
                && !c["ww_conflicts"].as_array().unwrap().is_empty()
                && !c["rw_conflicts"].as_array().unwrap().is_empty()),
        "Codex#1 x Codex#2 must exhibit write_write_conflict and rw_conflicts on the shared slot"
    );

    // Verify Wallet Walkthrough choreography projections for arbitration (`w0@c16`), interruption (`w0@c18`), and refusal (`w0@c19`).
    let wallet = build_wallet_walkthrough_universe().unwrap();
    let g16: serde_json::Value = serde_json::from_slice(
        &group_chat_kernel::observation::evaluate_query_bytes(
            &wallet,
            group_chat_kernel::protocol::QUERY_CHAT_GRAPH,
            &serde_json::to_vec(&serde_json::json!({ "worldline_id": "w0", "cut_index": 16 }))
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(g16["step_choreography"]["event_class"], "bid_resolution");
    assert_eq!(g16["step_choreography"]["suggested_duration_ms"], 3_000);
    assert_eq!(
        g16["step_choreography"]["arbitration_card"]["winner_agent_id"],
        "codex"
    );
    assert!(
        !g16["step_choreography"]["retired_nodes"]
            .as_array()
            .unwrap()
            .is_empty(),
        "w0@c16 must report retired BidRound and BidSlot nodes for retirement choreography"
    );

    let g18: serde_json::Value = serde_json::from_slice(
        &group_chat_kernel::observation::evaluate_query_bytes(
            &wallet,
            group_chat_kernel::protocol::QUERY_CHAT_GRAPH,
            &serde_json::to_vec(&serde_json::json!({ "worldline_id": "w0", "cut_index": 18 }))
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        g18["step_choreography"]["event_class"],
        "human_interruption"
    );
    assert_eq!(
        g18["step_choreography"]["interruption_card"]["epoch_before"],
        "5"
    );
    assert_eq!(
        g18["step_choreography"]["interruption_card"]["epoch_after"],
        "6"
    );

    let g19: serde_json::Value = serde_json::from_slice(
        &group_chat_kernel::observation::evaluate_query_bytes(
            &wallet,
            group_chat_kernel::protocol::QUERY_CHAT_GRAPH,
            &serde_json::to_vec(&serde_json::json!({ "worldline_id": "w0", "cut_index": 19 }))
                .unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        g19["step_choreography"]["event_class"],
        "stale_completion_refusal"
    );
    assert_eq!(
        g19["step_choreography"]["deterministic_explanation"]["hold_callout"],
        "The history advanced. The room didn't change."
    );
}
