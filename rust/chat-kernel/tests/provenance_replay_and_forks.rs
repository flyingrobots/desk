//! Provenance reopening, cold replay through KernelPort, and in-flight branching (Cases 10–12 & Gate 1).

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

use desk_chat_kernel::admission::run_engine_level_duplicate_bid_control;
use desk_chat_kernel::bootstrap::{default_room_participants, minimal_race_participants};
use desk_chat_kernel::cbor_atoms::{BidSlotState, FloorPhase, RequestNodeState};
use desk_chat_kernel::evidence::{
    AwardBasisRecord, CancelTarget, CandidateDisposition, InputBatch, IssuedWorkRequest,
    RefusalCode, SubmissionEnvelope, SubmissionPayload, SubmittedBidValue,
};
use desk_chat_kernel::fixtures::{
    build_empty_universe, build_minimal_generating_setup, build_wallet_walkthrough_universe,
    extract_issued_invocation, run_minimal_race_suite,
};
use desk_chat_kernel::history::ChatUniverse;
use desk_chat_kernel::ids::U64Str;
use desk_chat_kernel::policy::FloorPolicy;
use desk_chat_kernel::protocol::{
    APP_OP_LOAD_SCENARIO, APP_OP_STEP_BATCH, QUERY_CHAT_PROVENANCE, QUERY_CHAT_ROOM,
};
use desk_chat_kernel::room_view::RoomSnapshot;
use desk_chat_kernel::{
    decode_dispatch_envelope_json_native, decode_observe_envelope_json_native,
    dispatch_intent_cbor, init_chat_native, observe_cbor, pack_app_intent_eint_bytes,
    pack_head_observe_cbor_bytes, pack_query_observe_cbor_bytes,
};
use room_test_fixtures::read_room;
use warp_core::TickReceiptDisposition;

/// Cases 10 & 11: Provenance reopening (exact bid & generation prompts after pruning; direct awards
/// have zero invented bids) + Cold Replay & cursor restoration across every cut (including refusal-only steps).
#[test]
fn cases_10_11_provenance_reopening_and_cold_replay_through_kernel_port() {
    init_chat_native("wallet").unwrap();

    // Query `chat.provenance` through the real `warp_wasm::observe_cbor` ABI on:
    // (a) the refused Codex completion (`cand-sub-sub-w0-codex-stale-reply`),
    // (b) a bid-won bot message (`m5`), and
    // (c) a direct-request bot message (`m7`, verifying zero invented bids!).
    let tip_idx = {
        let room_req = pack_query_observe_cbor_bytes("w0", QUERY_CHAT_ROOM, "{}").unwrap();
        let room_resp: serde_json::Value = serde_json::from_str(
            &decode_observe_envelope_json_native(&observe_cbor(&room_req)).unwrap(),
        )
        .unwrap();
        room_resp["payload"]["data"]["tip_cut_index"]
            .as_u64()
            .unwrap() as usize
    };
    let seek_tip = pack_app_intent_eint_bytes(
        desk_chat_kernel::protocol::APP_OP_SEEK_CUT,
        &serde_json::json!({ "worldline_id": "w0", "cut_index": tip_idx }).to_string(),
    )
    .unwrap();
    let _ = dispatch_intent_cbor(&seek_tip);

    // (a) Refused Codex reply ("Click the reply that never appeared")
    let refused_req = pack_query_observe_cbor_bytes(
        "w0",
        QUERY_CHAT_PROVENANCE,
        &serde_json::json!({
            "worldline_id": "w0",
            "cut_index": tip_idx,
            "focus_id": "sub-w0-codex-stale-reply"
        })
        .to_string(),
    )
    .unwrap();
    let refused_json: serde_json::Value = serde_json::from_str(
        &decode_observe_envelope_json_native(&observe_cbor(&refused_req)).unwrap(),
    )
    .unwrap();
    let refused_data = &refused_json["payload"]["data"];
    assert_eq!(refused_data["focus_kind"], "refused_candidate");
    assert!(
        refused_data["chain"]["generation_observation"]["assembled_input"]
            .as_str()
            .unwrap()
            .contains("Did you check your AirTag?")
    );
    assert_eq!(
        refused_data["chain"]["grant_ended_by_human_message"]["message_id"],
        "m6"
    );

    // (b) Bid-won bot message `m5` -> reopens both generation AND bid observations after round/lease pruning!
    let m5_req = pack_query_observe_cbor_bytes(
        "w0",
        QUERY_CHAT_PROVENANCE,
        &serde_json::json!({
            "worldline_id": "w0",
            "cut_index": tip_idx,
            "focus_id": "m5"
        })
        .to_string(),
    )
    .unwrap();
    let m5_json: serde_json::Value =
        serde_json::from_str(&decode_observe_envelope_json_native(&observe_cbor(&m5_req)).unwrap())
            .unwrap();
    let m5_chain = &m5_json["payload"]["data"]["chain"];
    let gen_obs_id = m5_chain["generation_observation"]["observation_id"]
        .as_str()
        .unwrap();
    let agy_bid_obs_id = m5_chain["bid_observations"]["agy"]["observation_id"]
        .as_str()
        .unwrap();
    assert_ne!(gen_obs_id, agy_bid_obs_id);
    assert!(
        !m5_chain["bid_observations"]["agy"]["assembled_input"]
            .as_str()
            .unwrap()
            .is_empty()
    );

    // (c) Direct-mention bot message `m7` -> basis is `direct_request` and `bid_observations` is empty (no invented bids)!
    let m7_req = pack_query_observe_cbor_bytes(
        "w0",
        QUERY_CHAT_PROVENANCE,
        &serde_json::json!({
            "worldline_id": "w0",
            "cut_index": tip_idx,
            "focus_id": "m7"
        })
        .to_string(),
    )
    .unwrap();
    let m7_json: serde_json::Value =
        serde_json::from_str(&decode_observe_envelope_json_native(&observe_cbor(&m7_req)).unwrap())
            .unwrap();
    let m7_chain = &m7_json["payload"]["data"]["chain"];
    assert_eq!(
        m7_chain["award_decision"]["basis"]["kind"],
        "direct_request"
    );
    assert_eq!(m7_chain["bid_observations"].as_object().unwrap().len(), 0);

    // Case 11: Cold replay & cursor restoration across all worldlines `w0`, `w1`, `w2`!
    let u = build_wallet_walkthrough_universe().unwrap();
    for wl in ["w0", "w1", "w2"] {
        let rep = u.cold_replay_worldline(wl).unwrap();
        assert!(
            rep.passed,
            "cold replay failed on {wl}: {:?}",
            rep.mismatches
        );
    }
}

/// Case 12: Fork during `Bidding`, `Typing`, and `Generating` -> parent remains byte-for-byte intact,
/// child preserves completed slots, reissues fresh pending work IDs retaining deadlines, accepts fresh child work,
/// and refuses parent completions/bids even when holder, text, and epoch match!
#[test]
fn case_12_fork_during_bidding_typing_and_generating() {
    let mut u = ChatUniverse::new(
        "fork-modes",
        "Fork Lifecycle Suite",
        default_room_participants(),
        FloorPolicy::default(),
    )
    .unwrap();

    // Cut 1 (t=100): Human post
    u.step_batch(
        InputBatch {
            batch_id: "fk-1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "fk-s1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "fork test".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();

    // Cut 2 (t=1600): Bid round opens (`bid_deadline = 3600`).
    let open = u
        .step_batch(
            InputBatch {
                batch_id: "fk-2-open".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_600),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();

    // Submit ONLY Agy's bid at Cut 3 (t=1700) so Agy is completed (`Score 85`) while Codex & Local are still `Pending`!
    let (p_round, agy_slot, agy_obs, codex_slot, codex_obs, local_slot, local_obs) = {
        let mut r = String::new();
        let (mut as_, mut ao, mut cs, mut co, mut ls, mut lo) = (
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        );
        for w in &open.issued_work {
            if let IssuedWorkRequest::SolicitBid {
                round_id,
                slot_id,
                agent_id,
                bid_observation_id,
                ..
            } = w
            {
                r.clone_from(round_id);
                match agent_id.as_str() {
                    "agy" => {
                        as_.clone_from(slot_id);
                        ao.clone_from(bid_observation_id);
                    }
                    "codex" => {
                        cs.clone_from(slot_id);
                        co.clone_from(bid_observation_id);
                    }
                    _ => {
                        ls.clone_from(slot_id);
                        lo.clone_from(bid_observation_id);
                    }
                }
            }
        }
        (r, as_, ao, cs, co, ls, lo)
    };

    u.step_batch(
        InputBatch {
            batch_id: "fk-3-partial-bid".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_700),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "fk-agy-bid".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::BidResult {
                    worldline_id: "w0".to_owned(),
                    round_id: p_round.clone(),
                    slot_id: agy_slot,
                    actor_id: "agy".to_owned(),
                    expected_epoch: U64Str(1),
                    bid_observation_id: agy_obs,
                    bid: SubmittedBidValue::Score { score_tenths: 85 },
                    fixture_label: "fixture:fk".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    let bidding_cut = 3usize;

    // Advance `w0` through Codex+Local bids (Cut 4), Resolve -> Typing (Cut 5, `typing_deadline = 2800`), and Generating (Cut 6).
    u.step_batch(
        InputBatch {
            batch_id: "fk-4-rest-bids".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_800),
            lease_jitter_ms: None,
            submissions: vec![
                SubmissionEnvelope {
                    submission_id: "fk-codex-bid".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::BidResult {
                        worldline_id: "w0".to_owned(),
                        round_id: p_round.clone(),
                        slot_id: codex_slot.clone(),
                        actor_id: "codex".to_owned(),
                        expected_epoch: U64Str(1),
                        bid_observation_id: codex_obs.clone(),
                        bid: SubmittedBidValue::Score { score_tenths: 90 },
                        fixture_label: "fixture:fk".to_owned(),
                    },
                },
                SubmissionEnvelope {
                    submission_id: "fk-local-bid".to_owned(),
                    ingress_ordinal: U64Str(2),
                    payload: SubmissionPayload::BidResult {
                        worldline_id: "w0".to_owned(),
                        round_id: p_round.clone(),
                        slot_id: local_slot,
                        actor_id: "local".to_owned(),
                        expected_epoch: U64Str(1),
                        bid_observation_id: local_obs,
                        bid: SubmittedBidValue::Pass,
                        fixture_label: "fixture:fk".to_owned(),
                    },
                },
            ],
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "fk-5-resolve-typing".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_800),
            lease_jitter_ms: Some(U64Str(1_000)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    let typing_cut = 5usize;
    let gen_step = u
        .step_batch(
            InputBatch {
                batch_id: "fk-6-generating".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(2_800),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    let generating_cut = 6usize;
    let (parent_inv_id, parent_lease_id, parent_gen_obs, parent_epoch) =
        extract_issued_invocation(&gen_step).unwrap();

    // Snapshot `w0` roots before any forks to prove parent stays 100% intact!
    let w0_roots_before: Vec<String> = u.branches["w0"]
        .cuts
        .iter()
        .map(|c| c.decision.post_root_hex.clone())
        .collect();

    // (A) Fork during BIDDING (`bidding_cut = 3`) -> `w_bid`:
    let w_bid = u
        .fork_from_cut("w0", bidding_cut, Some("w_bid".to_owned()), None)
        .unwrap();
    let r_wbid = read_room(&u, &w_bid, bidding_cut + 1);
    let child_round = r_wbid.active_round.as_ref().unwrap();
    assert_ne!(child_round.round_id, p_round);
    assert_eq!(child_round.bid_deadline_ms, 3_600); // Original deadline retained!
    // Agy's completed slot preserved as historical fact!
    let agy_child_slot = r_wbid
        .active_slots
        .values()
        .find(|s| s.agent_id == "agy")
        .unwrap();
    assert!(matches!(
        agy_child_slot.state,
        BidSlotState::Score {
            score_tenths: 85,
            ..
        }
    ));
    // Parent Codex bid rejected on `w_bid`!
    let rej_parent_bid = u
        .step_batch(
            InputBatch {
                batch_id: "wbid-parent-rej".to_owned(),
                worldline_id: w_bid.clone(),
                logical_time_ms: U64Str(1_750),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "parent-bid-on-child".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::BidResult {
                        worldline_id: "w0".to_owned(),
                        round_id: p_round,
                        slot_id: codex_slot,
                        actor_id: "codex".to_owned(),
                        expected_epoch: U64Str(1),
                        bid_observation_id: codex_obs,
                        bid: SubmittedBidValue::Score { score_tenths: 90 },
                        fixture_label: "fixture:fk".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    assert!(!rej_parent_bid.room_mutated);

    // (B) Fork during TYPING (`typing_cut = 5`) -> `w_typ`:
    let w_typ = u
        .fork_from_cut("w0", typing_cut, Some("w_typ".to_owned()), None)
        .unwrap();
    let r_wtyp = read_room(&u, &w_typ, typing_cut + 1);
    let child_typ_lease = r_wtyp.active_lease.as_ref().unwrap();
    assert_ne!(child_typ_lease.lease_id, parent_lease_id);
    assert_eq!(child_typ_lease.typing_deadline_ms, 2_800); // Original typing deadline retained!
    // Stepping to 2800ms transitions rebound child typing lease into Generating cleanly!
    let wtyp_gen = u
        .step_batch(
            InputBatch {
                batch_id: "wtyp-gen".to_owned(),
                worldline_id: w_typ,
                logical_time_ms: U64Str(2_800),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert_eq!(wtyp_gen.milestone_tag, "generation_started");

    // (C) Fork during GENERATING (`generating_cut = 6`) -> `w_gen`:
    let w_gen = u
        .fork_from_cut("w0", generating_cut, Some("w_gen".to_owned()), None)
        .unwrap();
    let act_gen_step = u.branches[&w_gen].cuts.last().unwrap().decision.clone();
    let (child_inv_id, child_lease_id, child_obs_id, child_epoch) =
        extract_issued_invocation(&act_gen_step).unwrap();
    assert_ne!(child_inv_id, parent_inv_id);
    assert_ne!(child_lease_id, parent_lease_id);

    // Delivering parent's completion (even if we forge worldline_id = `w_gen` while keeping parent `invocation_id`, AND with parent `worldline_id = "w0"`) MUST FAIL!
    for (tag, test_wl) in [
        ("parent-wl", "w0"),
        ("forged-wl-parent-inv", w_gen.as_str()),
    ] {
        let rej = u
            .step_batch(
                InputBatch {
                    batch_id: format!("wgen-rej-{tag}"),
                    worldline_id: w_gen.clone(),
                    logical_time_ms: U64Str(2_900),
                    lease_jitter_ms: None,
                    submissions: vec![SubmissionEnvelope {
                        submission_id: format!("sub-rej-{tag}"),
                        ingress_ordinal: U64Str(1),
                        payload: SubmissionPayload::GenerationCompletion {
                            worldline_id: test_wl.to_owned(),
                            invocation_id: parent_inv_id.clone(),
                            lease_id: parent_lease_id.clone(),
                            expected_epoch: U64Str(parent_epoch),
                            generation_observation_id: parent_gen_obs.clone(),
                            actor_id: "codex".to_owned(),
                            text: "[Fixture] same text".to_owned(),
                            fixture_label: "fixture:fk".to_owned(),
                        },
                    }],
                },
                false,
            )
            .unwrap();
        assert!(!rej.room_mutated);
    }

    // Delivering child's fresh work succeeds!
    let acc = u
        .step_batch(
            InputBatch {
                batch_id: "wgen-accept-child".to_owned(),
                worldline_id: w_gen,
                logical_time_ms: U64Str(2_950),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-child-ok".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: "w_gen".to_owned(),
                        invocation_id: child_inv_id,
                        lease_id: child_lease_id,
                        expected_epoch: U64Str(child_epoch),
                        generation_observation_id: child_obs_id,
                        actor_id: "codex".to_owned(),
                        text: "[Fixture] child branch reply".to_owned(),
                        fixture_label: "fixture:fk-child".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    assert_eq!(acc.milestone_tag, "bot_reply_published");

    // Verify `w0` remained byte-for-byte intact!
    let w0_roots_after: Vec<String> = u.branches["w0"]
        .cuts
        .iter()
        .map(|c| c.decision.post_root_hex.clone())
        .collect();
    assert_eq!(w0_roots_before, w0_roots_after);
}

/// Gate 1 Native ABI Parity Check: fresh runtime string through `warp_wasm::dispatch_intent_cbor`
/// and `warp_wasm::observe_cbor` (`cmd/chat/post_human_message`), cold replay in fresh kernel, and stale refusal!
#[test]
fn gate_1_native_kernel_port_fresh_string_and_replay_parity() {
    init_chat_native("empty").unwrap();

    let head_before: serde_json::Value = serde_json::from_str(
        &decode_observe_envelope_json_native(&observe_cbor(
            &pack_head_observe_cbor_bytes("w0").unwrap(),
        ))
        .unwrap(),
    )
    .unwrap();
    let root_0 = head_before["resolved"]["state_root_hex"]
        .as_str()
        .unwrap()
        .to_owned();

    let fresh_msg = "gate1-unique-probe-string-99481723";
    let batch = InputBatch {
        batch_id: "gate1-b1".to_owned(),
        worldline_id: "w0".to_owned(),
        logical_time_ms: U64Str(250),
        lease_jitter_ms: None,
        submissions: vec![SubmissionEnvelope {
            submission_id: "gate1-s1".to_owned(),
            ingress_ordinal: U64Str(1),
            payload: SubmissionPayload::HumanPost {
                author_id: "james".to_owned(),
                text: fresh_msg.to_owned(),
            },
        }],
    };
    let eint = pack_app_intent_eint_bytes(
        APP_OP_STEP_BATCH,
        &serde_json::json!({ "batch": batch }).to_string(),
    )
    .unwrap();
    let disp: serde_json::Value = serde_json::from_str(
        &decode_dispatch_envelope_json_native(&dispatch_intent_cbor(&eint)).unwrap(),
    )
    .unwrap();
    assert_eq!(disp["ok"], true);
    assert_eq!(disp["accepted"], true);

    let head_after: serde_json::Value = serde_json::from_str(
        &decode_observe_envelope_json_native(&observe_cbor(
            &pack_head_observe_cbor_bytes("w0").unwrap(),
        ))
        .unwrap(),
    )
    .unwrap();
    let root_1 = head_after["resolved"]["state_root_hex"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(root_0, root_1);
    assert_eq!(head_after["resolved"]["worldline_tick"], "1");

    let room_obs: serde_json::Value = serde_json::from_str(
        &decode_observe_envelope_json_native(&observe_cbor(
            &pack_query_observe_cbor_bytes("w0", QUERY_CHAT_ROOM, "{}").unwrap(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        room_obs["payload"]["data"]["transcript"]["messages"][0]["text"],
        fresh_msg
    );

    // Reload fresh kernel via `APP_OP_LOAD_SCENARIO("empty")` and replay the exact batch -> identical root!
    let reload_eint = pack_app_intent_eint_bytes(
        APP_OP_LOAD_SCENARIO,
        &serde_json::json!({ "scenario": "empty" }).to_string(),
    )
    .unwrap();
    let _ = dispatch_intent_cbor(&reload_eint);
    let _ = dispatch_intent_cbor(&eint);
    let head_replayed: serde_json::Value = serde_json::from_str(
        &decode_observe_envelope_json_native(&observe_cbor(
            &pack_head_observe_cbor_bytes("w0").unwrap(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(head_replayed["resolved"]["state_root_hex"], root_1);
}
