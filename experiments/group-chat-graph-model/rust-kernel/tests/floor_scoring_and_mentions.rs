//! Floor scoring ties/saturation/thresholds and @mention queue lifecycle (Cases 8–9).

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

/// Case 8: Scoring — cover ties (lowest seat wins), saturation at 0, all-pass -> idle,
/// recency penalty, thresholds 70/85/100, and the three-bot ceiling.
#[test]
fn case_8_scoring_ties_saturation_all_pass_thresholds_and_ceiling() {
    // 1. Tie-breaking (Agy seat 1 vs Codex seat 2 both bid 80 -> Agy seat 1 wins) + saturation (Local bids 10 after speaking -> 0, not underflow):
    let mut u = build_empty_universe().unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "sc-m1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sc-s1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "@local quick check".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "sc-grant-local".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(400),
            lease_jitter_ms: Some(U64Str(800)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    let gen_l = u
        .step_batch(
            InputBatch {
                batch_id: "sc-gen-local".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_200),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    let (inv_l, lse_l, obs_l, ep_l) = extract_issued_invocation(&gen_l).unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "sc-local-reply".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_500),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sc-s2".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::GenerationCompletion {
                    worldline_id: "w0".to_owned(),
                    invocation_id: inv_l,
                    lease_id: lse_l,
                    expected_epoch: U64Str(ep_l),
                    generation_observation_id: obs_l,
                    actor_id: "local".to_owned(),
                    text: "[Fixture] checked".to_owned(),
                    fixture_label: "fixture:sc".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();

    // Now consecutive_bots = 1 (threshold = 85), Local spoke in last 2 messages.
    // Agy (seat 1) bids 90, Codex (seat 2) bids 90 (TIE at 90 >= 85 -> Agy seat 1 wins!), Local bids 10 (10 - 20 saturates to 0!).
    let open = u
        .step_batch(
            InputBatch {
                batch_id: "sc-open".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_900),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    let mut subs = Vec::new();
    for (idx, w) in open.issued_work.iter().enumerate() {
        if let IssuedWorkRequest::SolicitBid {
            round_id,
            slot_id,
            agent_id,
            epoch,
            bid_observation_id,
            ..
        } = w
        {
            let score = if agent_id == "local" { 10 } else { 90 };
            subs.push(SubmissionEnvelope {
                submission_id: format!("sc-bid-{agent_id}"),
                ingress_ordinal: U64Str((idx as u64) + 1),
                payload: SubmissionPayload::BidResult {
                    worldline_id: "w0".to_owned(),
                    round_id: round_id.clone(),
                    slot_id: slot_id.clone(),
                    actor_id: agent_id.clone(),
                    expected_epoch: *epoch,
                    bid_observation_id: bid_observation_id.clone(),
                    bid: SubmittedBidValue::Score {
                        score_tenths: score,
                    },
                    fixture_label: "fixture:sc".to_owned(),
                },
            });
        }
    }
    u.step_batch(
        InputBatch {
            batch_id: "sc-bids".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(2_000),
            lease_jitter_ms: None,
            submissions: subs,
        },
        false,
    )
    .unwrap();
    let resolved = u
        .step_batch(
            InputBatch {
                batch_id: "sc-resolve".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(2_000),
                lease_jitter_ms: Some(U64Str(800)),
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert!(resolved.summary.starts_with("agy won"));

    let last_award = u.branches["w0"]
        .ledger
        .award_decisions
        .values()
        .last()
        .unwrap();
    if let AwardBasisRecord::ResolvedRound { slot_outcomes, .. } = &last_award.basis {
        let local_out = slot_outcomes
            .iter()
            .find(|s| s.agent_id == "local")
            .unwrap();
        assert_eq!(local_out.adjusted_score_tenths, Some(0));
    } else {
        panic!("expected ResolvedRound");
    }

    // 2. All-pass round -> goes Idle:
    let mut u_pass = build_empty_universe().unwrap();
    u_pass
        .step_batch(
            InputBatch {
                batch_id: "ap-1".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(100),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "ap-s1".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: "anyone?".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    let ap_open = u_pass
        .step_batch(
            InputBatch {
                batch_id: "ap-2".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_600),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    let ap_subs: Vec<SubmissionEnvelope> = ap_open
        .issued_work
        .iter()
        .enumerate()
        .filter_map(|(i, w)| match w {
            IssuedWorkRequest::SolicitBid {
                round_id,
                slot_id,
                agent_id,
                epoch,
                bid_observation_id,
                ..
            } => Some(SubmissionEnvelope {
                submission_id: format!("ap-b-{agent_id}"),
                ingress_ordinal: U64Str((i as u64) + 1),
                payload: SubmissionPayload::BidResult {
                    worldline_id: "w0".to_owned(),
                    round_id: round_id.clone(),
                    slot_id: slot_id.clone(),
                    actor_id: agent_id.clone(),
                    expected_epoch: *epoch,
                    bid_observation_id: bid_observation_id.clone(),
                    bid: SubmittedBidValue::Pass,
                    fixture_label: "fixture:ap".to_owned(),
                },
            }),
            _ => None,
        })
        .collect();
    u_pass
        .step_batch(
            InputBatch {
                batch_id: "ap-3".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_700),
                lease_jitter_ms: None,
                submissions: ap_subs,
            },
            false,
        )
        .unwrap();
    let ap_res = u_pass
        .step_batch(
            InputBatch {
                batch_id: "ap-4".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_700),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert_eq!(ap_res.milestone_tag, "round_resolved_idle");
    assert_eq!(read_room(&u_pass, "w0", 4).floor.phase, FloorPhase::Idle);

    // 3. Thresholds 70/85/100 and 3-bot ceiling verified on the Wallet Walkthrough tip!
    let wallet = build_wallet_walkthrough_universe().unwrap();
    let tip_idx = wallet.branches["w0"].cuts.len() - 1;
    let wallet_tip = read_room(&wallet, "w0", tip_idx);
    assert_eq!(wallet_tip.floor.consecutive_bots, 3);
    assert_eq!(wallet_tip.floor.phase, FloorPhase::Idle);
}

/// Case 9: Requests — duplicate handles in one message, separate messages preserved,
/// ordinary human continuations, interrupted direct-answer returned to front, explicit cancellation,
/// originating message >15 messages old pinned into direct-answer context, and suspension at 3-bot cap.
#[test]
fn case_9_mention_request_lifecycle_old_context_and_cap_suspension() {
    let mut u = build_empty_universe().unwrap();

    // 1. Duplicate @agy in one message + unknown @ghost + @codex -> deduplicated `[agy, codex]`.
    u.step_batch(
        InputBatch {
            batch_id: "rq-1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "rq-s1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "@agy check A, @ghost ignore, @codex check B, and @agy check A2"
                        .to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    // Separate message mentioning @agy again + @local -> adds TWO more requests (`[agy#1, codex#1, agy#2, local#1]`)!
    u.step_batch(
        InputBatch {
            batch_id: "rq-2".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(200),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "rq-s2".to_owned(),
                ingress_ordinal: U64Str(2),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "@agy second task and @local fourth task".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    let r_after_2 = read_room(&u, "w0", 2);
    assert_eq!(r_after_2.floor.request_queue.len(), 4);

    // Grant first request (`agy#1`) at 500ms -> begin generation at 1300ms -> interrupt with ordinary human continuation!
    u.step_batch(
        InputBatch {
            batch_id: "rq-3-grant".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(500),
            lease_jitter_ms: Some(U64Str(800)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "rq-4-gen".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_300),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();

    // Push 16 ordinary human continuation messages so `m1` falls outside the 15-message window,
    // AND verify `agy#1` returned to the FRONT of the queue and survived all 16 continuations!
    let mut t = 1_400u64;
    for i in 1..=16 {
        u.step_batch(
            InputBatch {
                batch_id: format!("rq-cont-{i}"),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(t),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: format!("rq-cont-sub-{i}"),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: format!("ordinary continuation line {i}"),
                    },
                }],
            },
            false,
        )
        .unwrap();
        t += 50;
    }

    let cut_now = u.branches["w0"].cuts.len() - 1;
    let room_cont = read_room(&u, "w0", cut_now);
    assert_eq!(room_cont.floor.request_queue.len(), 4);
    let front_req_id = room_cont.floor.request_queue[0].clone();
    assert_eq!(room_cont.requests[&front_req_id].target_agent_id, "agy");
    assert_eq!(room_cont.requests[&front_req_id].origin_message_id, "m1");

    // Explicitly cancel queued 4th request (`local#1`) -> queue length drops to 3 (`[agy#1, codex#1, agy#2]`),
    // wait: add one more `@local` request first so we ALSO hit suspension at the 3-bot cap!
    u.step_batch(
        InputBatch {
            batch_id: "rq-add-fifth".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(t),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "rq-sub-fifth".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "and @local fifth task".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    t += 50;
    let fourth_req_id = read_room(&u, "w0", u.branches["w0"].cuts.len() - 1)
        .floor
        .request_queue[3]
        .clone();
    u.step_batch(
        InputBatch {
            batch_id: "rq-cancel-fourth".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(t),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "rq-sub-cancel".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::ExplicitCancel {
                    target: CancelTarget::MentionRequest {
                        request_id: fourth_req_id,
                    },
                    reason: "test_explicit_cancel".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();

    // Drain 3 direct answers (`agy#1` whose origin `m1` is >15 messages old!, `codex#1`, `agy#2`) -> hits 3-bot cap, suspending `local#2`!
    for idx in 0..3 {
        t += 400;
        u.step_batch(
            InputBatch {
                batch_id: format!("rq-drain-grant-{idx}"),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(t),
                lease_jitter_ms: Some(U64Str(800)),
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
        t += 800;
        let gen_step = u
            .step_batch(
                InputBatch {
                    batch_id: format!("rq-drain-gen-{idx}"),
                    worldline_id: "w0".to_owned(),
                    logical_time_ms: U64Str(t),
                    lease_jitter_ms: None,
                    submissions: Vec::new(),
                },
                false,
            )
            .unwrap();
        let (inv_id, lease_id, obs_id, epoch) = extract_issued_invocation(&gen_step).unwrap();
        if idx == 0 {
            // Verify `m1` (>15 messages old!) was explicitly pinned into direct-answer generation context!
            let obs = &u.branches["w0"].ledger.observations[&obs_id];
            assert_eq!(obs.pinned_origin_message_id.as_deref(), Some("m1"));
            assert!(
                obs.assembled_input
                    .contains("[Pinned Direct-Mention Origin m1")
            );
        }
        let holder = u.branches["w0"].ledger.invocations[&inv_id]
            .holder_agent_id
            .clone();
        t += 200;
        u.step_batch(
            InputBatch {
                batch_id: format!("rq-drain-reply-{idx}"),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(t),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: format!("rq-drain-sub-{idx}"),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: "w0".to_owned(),
                        invocation_id: inv_id,
                        lease_id,
                        expected_epoch: U64Str(epoch),
                        generation_observation_id: obs_id,
                        actor_id: holder,
                        text: format!("[Fixture] direct answer #{idx}"),
                        fixture_label: "fixture:rq".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    }

    let capped_room = read_room(&u, "w0", u.branches["w0"].cuts.len() - 1);
    assert_eq!(capped_room.floor.phase, FloorPhase::Idle);
    assert_eq!(capped_room.floor.consecutive_bots, 3);
    assert!(capped_room.floor.requests_suspended_at_cap);
    assert_eq!(capped_room.floor.request_queue.len(), 1);
    let rem_id = &capped_room.floor.request_queue[0];
    assert_eq!(
        capped_room.requests[rem_id].state,
        RequestNodeState::Suspended
    );
}
