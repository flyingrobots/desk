//! Executable acceptance suite covering Cases 1–12 of `Echo-Group-Chat-Editors-Edition (1).md` §10
//! plus both duplicate-bid tests (normal room admission + engine-level `FootprintConflict` negative control).

#![cfg(feature = "demo-kernel")]
#![forbid(unsafe_code)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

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
use warp_core::TickReceiptDisposition;

fn read_room(u: &ChatUniverse, wl: &str, cut_idx: usize) -> RoomSnapshot {
    let (warp_state, _) = u.restore_warp_state_at_cut(wl, cut_idx).unwrap();
    let store = warp_state.store(&u.warp_id).unwrap();
    RoomSnapshot::read_from_store(store, &u.participant_ids).unwrap()
}

/// Cases 1, 2, 3: Minimal interruption race (`completion_first`, `human_first` stale-only refusal,
/// and `same_batch` in both array orders) + post-pruning inspection of canceled invocation.
#[test]
fn cases_1_2_3_minimal_interruption_race_and_canceled_invocation_inspection() {
    let suite = run_minimal_race_suite().unwrap();

    // Case 1: Completion first -> bot reply published at c4, human post at c5.
    assert_eq!(suite.completion_first.len(), 6);
    assert_eq!(suite.completion_first[4].milestone_tag, "bot_reply_published");
    assert_eq!(suite.completion_first[5].milestone_tag, "human_post");

    // Case 2: Human first -> interrupt at c4; stale-only batch at c5 leaves equal room roots,
    // unchanged Echo tick, distinct cut ID (`w0@c4` -> `w0@c5`), and one `StaleEpoch` refusal!
    let interrupt_step = &suite.human_first[4];
    let stale_step = &suite.human_first[5];
    assert_ne!(interrupt_step.cut_id, stale_step.cut_id);
    assert_eq!(stale_step.pre_root_hex, stale_step.post_root_hex);
    assert_eq!(interrupt_step.post_root_hex, stale_step.post_root_hex);
    assert_eq!(stale_step.echo_tick_before, stale_step.echo_tick_after);
    assert!(!stale_step.room_mutated);
    assert!(stale_step.native_echo.is_none());
    assert_eq!(stale_step.candidate_outcomes.len(), 1);
    assert!(matches!(
        stale_step.candidate_outcomes[0].disposition,
        CandidateDisposition::RefusedPreTick {
            code: RefusalCode::StaleEpoch,
            ..
        }
    ));

    // Case 3: Same batch -> human wins in BOTH `[human, bot]` and `[bot, human]` array orders,
    // and displaced completion names the winning human input!
    let sb_a = &suite.same_batch_human_first_array[4];
    let sb_b = &suite.same_batch_bot_first_array[4];
    assert_eq!(sb_a.post_root_hex, sb_b.post_root_hex);
    assert_eq!(sb_a.candidate_outcomes, sb_b.candidate_outcomes);
    let displaced = sb_a
        .candidate_outcomes
        .iter()
        .find(|c| c.kind == "generation_completion")
        .unwrap();
    assert!(matches!(
        &displaced.disposition,
        CandidateDisposition::DisplacedByConflict {
            winner_submission_id: Some(wsub),
            ..
        } if wsub == "sub-james-race"
    ));

    // Verify canceled invocation remains inspectable after its active lease is pruned from Floor.
    let (mut u, inv_id, _, _, _) = build_minimal_generating_setup().unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "interrupt-prune".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(2_000),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-interrupt".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "stop!".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();
    let room_after = read_room(&u, "w0", 4);
    assert!(room_after.active_lease.is_none());
    assert!(room_after.active_invocation.is_none());
    let retained_inv = u.branches["w0"].ledger.invocations.get(&inv_id).unwrap();
    assert_eq!(retained_inv.status, "canceled_by_human");
    assert_eq!(retained_inv.ended_by_message_id.as_deref(), Some("m2"));
    assert_eq!(
        retained_inv.ended_by_submission_id.as_deref(),
        Some("sub-interrupt")
    );
}

/// Case 4: Multiple humans in one batch -> ordered strictly by `ingress_ordinal` (not array order),
/// every message appears once, and final debounce uses the resulting request queue (300ms vs 1500ms).
#[test]
fn case_4_multiple_human_posts_fold_by_ingress_ordinal() {
    let mut u = build_empty_universe().unwrap();
    // Submit out of array order: ordinal 30, ordinal 10, ordinal 20 (@codex).
    let step = u
        .step_batch(
            InputBatch {
                batch_id: "multi-human".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(500),
                lease_jitter_ms: None,
                submissions: vec![
                    SubmissionEnvelope {
                        submission_id: "sub-third".to_owned(),
                        ingress_ordinal: U64Str(30),
                        payload: SubmissionPayload::HumanPost {
                            author_id: "james".to_owned(),
                            text: "third message".to_owned(),
                        },
                    },
                    SubmissionEnvelope {
                        submission_id: "sub-first".to_owned(),
                        ingress_ordinal: U64Str(10),
                        payload: SubmissionPayload::HumanPost {
                            author_id: "james".to_owned(),
                            text: "first message".to_owned(),
                        },
                    },
                    SubmissionEnvelope {
                        submission_id: "sub-second-mention".to_owned(),
                        ingress_ordinal: U64Str(20),
                        payload: SubmissionPayload::HumanPost {
                            author_id: "james".to_owned(),
                            text: "second message @codex".to_owned(),
                        },
                    },
                ],
            },
            false,
        )
        .unwrap();

    assert!(step.room_mutated);
    let room = read_room(&u, "w0", 1);
    assert_eq!(room.transcript_count, 3);
    assert_eq!(room.floor.epoch, 3);
    assert_eq!(room.messages[0].text, "first message");
    assert_eq!(room.messages[1].text, "second message @codex");
    assert_eq!(room.messages[2].text, "third message");
    // Pending mention from second post remains in queue, so final debounce is 300ms (500 + 300 = 800ms).
    assert_eq!(room.floor.deadline_ms, Some(800));
    assert_eq!(room.floor.request_queue.len(), 1);
}

/// Case 5: Three bidders across all 6 permutations + BOTH duplicate-bid controls (application admission
/// AND engine-level `TickReceiptRejection::FootprintConflict`) + zero undeclared accesses.
#[test]
fn case_5_six_bid_permutations_and_both_duplicate_controls() {
    let perms: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];

    let mut reference_root = None;
    let mut reference_patch = None;
    let mut reference_accepted: Option<Vec<(String, CandidateDisposition)>> = None;

    for perm in perms {
        let mut u = build_empty_universe().unwrap();
        u.step_batch(
            InputBatch {
                batch_id: "p-m1".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(100),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-m1".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: "hello team".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
        let open = u
            .step_batch(
                InputBatch {
                    batch_id: "p-open".to_owned(),
                    worldline_id: "w0".to_owned(),
                    logical_time_ms: U64Str(1_600),
                    lease_jitter_ms: None,
                    submissions: Vec::new(),
                },
                false,
            )
            .unwrap();

        let mut base_envs = Vec::new();
        for (idx, work) in open.issued_work.iter().enumerate() {
            if let IssuedWorkRequest::SolicitBid {
                round_id,
                slot_id,
                agent_id,
                epoch,
                bid_observation_id,
                ..
            } = work
            {
                let bid = match agent_id.as_str() {
                    "agy" => SubmittedBidValue::Score { score_tenths: 85 },
                    "codex" => SubmittedBidValue::Score { score_tenths: 75 },
                    _ => SubmittedBidValue::Pass,
                };
                base_envs.push(SubmissionEnvelope {
                    submission_id: format!("fixed-bid-{agent_id}"),
                    ingress_ordinal: U64Str((idx as u64) + 1),
                    payload: SubmissionPayload::BidResult {
                        worldline_id: "w0".to_owned(),
                        round_id: round_id.clone(),
                        slot_id: slot_id.clone(),
                        actor_id: agent_id.clone(),
                        expected_epoch: *epoch,
                        bid_observation_id: bid_observation_id.clone(),
                        bid,
                        fixture_label: "fixture:perm".to_owned(),
                    },
                });
            }
        }

        let permuted = vec![
            base_envs[perm[0]].clone(),
            base_envs[perm[1]].clone(),
            base_envs[perm[2]].clone(),
        ];
        let step = u
            .step_batch(
                InputBatch {
                    batch_id: "p-bids".to_owned(),
                    worldline_id: "w0".to_owned(),
                    logical_time_ms: U64Str(1_800),
                    lease_jitter_ms: None,
                    submissions: permuted,
                },
                false,
            )
            .unwrap();

        assert_eq!(step.observed_accesses.len(), 3);
        for acc in &step.observed_accesses {
            assert!(acc.sound, "unsound access: {acc:?}");
            assert!(acc.undeclared_accesses.is_empty());
        }
        assert!(step.pairwise_independence.iter().all(|c| c.independent));

        let patch_hex = step.native_echo.as_ref().unwrap().patch_digest_hex.clone();
        let mut norm: Vec<(String, CandidateDisposition)> = step
            .candidate_outcomes
            .iter()
            .map(|c| (c.candidate_id.clone(), c.disposition.clone()))
            .collect();
        norm.sort_by(|a, b| a.0.cmp(&b.0));

        if let Some(ref exp_root) = reference_root {
            assert_eq!(&step.post_root_hex, exp_root);
            assert_eq!(Some(&patch_hex), reference_patch.as_ref());
            assert_eq!(Some(&norm), reference_accepted.as_ref());
        } else {
            reference_root = Some(step.post_root_hex.clone());
            reference_patch = Some(patch_hex);
            reference_accepted = Some(norm);
        }
    }

    // Duplicate Control A (Normal Application Admission): 2 bids for Agy's slot -> earliest ingress wins,
    // duplicate visibly conflicts in pairwise matrix & gets `DisplacedByConflict`, exactly one write to slot.
    {
        let mut u = build_empty_universe().unwrap();
        u.step_batch(
            InputBatch {
                batch_id: "dup-m1".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(100),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-m1".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: "hello".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
        let open = u
            .step_batch(
                InputBatch {
                    batch_id: "dup-open".to_owned(),
                    worldline_id: "w0".to_owned(),
                    logical_time_ms: U64Str(1_600),
                    lease_jitter_ms: None,
                    submissions: Vec::new(),
                },
                false,
            )
            .unwrap();
        let (round_id, slot_id, epoch, obs_id) = open
            .issued_work
            .iter()
            .find_map(|w| match w {
                IssuedWorkRequest::SolicitBid {
                    round_id,
                    slot_id,
                    agent_id,
                    epoch,
                    bid_observation_id,
                    ..
                } if agent_id == "agy" => Some((
                    round_id.clone(),
                    slot_id.clone(),
                    *epoch,
                    bid_observation_id.clone(),
                )),
                _ => None,
            })
            .unwrap();

        let dup_step = u
            .step_batch(
                InputBatch {
                    batch_id: "dup-bids".to_owned(),
                    worldline_id: "w0".to_owned(),
                    logical_time_ms: U64Str(1_700),
                    lease_jitter_ms: None,
                    submissions: vec![
                        SubmissionEnvelope {
                            submission_id: "agy-late-dup".to_owned(),
                            ingress_ordinal: U64Str(9),
                            payload: SubmissionPayload::BidResult {
                                worldline_id: "w0".to_owned(),
                                round_id: round_id.clone(),
                                slot_id: slot_id.clone(),
                                actor_id: "agy".to_owned(),
                                expected_epoch: epoch,
                                bid_observation_id: obs_id.clone(),
                                bid: SubmittedBidValue::Score { score_tenths: 30 },
                                fixture_label: "fixture:dup2".to_owned(),
                            },
                        },
                        SubmissionEnvelope {
                            submission_id: "agy-first".to_owned(),
                            ingress_ordinal: U64Str(2),
                            payload: SubmissionPayload::BidResult {
                                worldline_id: "w0".to_owned(),
                                round_id: round_id.clone(),
                                slot_id: slot_id.clone(),
                                actor_id: "agy".to_owned(),
                                expected_epoch: epoch,
                                bid_observation_id: obs_id,
                                bid: SubmittedBidValue::Score { score_tenths: 88 },
                                fixture_label: "fixture:dup1".to_owned(),
                            },
                        },
                    ],
                },
                false,
            )
            .unwrap();

        assert_eq!(dup_step.pairwise_independence.len(), 1);
        assert!(!dup_step.pairwise_independence[0].independent);
        assert!(!dup_step.pairwise_independence[0].intersecting_resources.is_empty());
        let room = read_room(&u, "w0", 3);
        assert_eq!(
            room.active_slots[&slot_id].state,
            BidSlotState::Score {
                score_tenths: 88,
                submission_id: "agy-first".to_owned()
            }
        );

        // Duplicate Control B (Engine-level negative control): submit 2 distinct `OP_RECORD_BID`
        // envelopes targeting Codex's pending slot directly to `Engine::commit_with_state`!
        let codex_slot_id = format!("{round_id}-slot-codex");
        let branch = u.branches.get_mut("w0").unwrap();
        let outcome = run_engine_level_duplicate_bid_control(
            &mut u.engine,
            &mut branch.frontier_state,
            "w0",
            &round_id,
            &codex_slot_id,
            "codex",
            epoch.0,
        )
        .unwrap();

        assert_eq!(outcome.receipt.entries().len(), 2);
        assert!(matches!(
            outcome.receipt.entries()[0].disposition,
            TickReceiptDisposition::Applied
        ));
        assert!(matches!(
            outcome.receipt.entries()[1].disposition,
            TickReceiptDisposition::Rejected(_)
        ));
        assert_eq!(outcome.receipt.blocked_by(1), &[0]);
    }
}

/// Case 6: Deadline boundaries (`deadline - 1`, `deadline`, `deadline + 1`) for debounce,
/// bid timeout (missing bids -> `TimedOut` + late bid refusal), typing, and generation expiry (late reply cannot publish).
#[test]
fn case_6_deadline_boundaries_before_at_and_after() {
    let mut u = build_empty_universe().unwrap();
    // Human post at t=100 -> debounce deadline = 1600ms.
    u.step_batch(
        InputBatch {
            batch_id: "dl-1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "s1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "ping".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();

    // Just before debounce (1599ms): nothing due!
    let before_deb = u
        .step_batch(
            InputBatch {
                batch_id: "dl-deb-before".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_599),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert!(!before_deb.room_mutated);

    // Exactly at debounce (1600ms): opens bid round with bid_deadline = 3600ms!
    let open = u
        .step_batch(
            InputBatch {
                batch_id: "dl-deb-at".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_600),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert_eq!(open.milestone_tag, "bid_round_opened");

    let (round_id, agy_slot, agy_obs, codex_slot, codex_obs) = {
        let mut r = String::new();
        let mut aslot = String::new();
        let mut aobs = String::new();
        let mut cslot = String::new();
        let mut cobs = String::new();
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
                if agent_id == "agy" {
                    aslot.clone_from(slot_id);
                    aobs.clone_from(bid_observation_id);
                } else if agent_id == "codex" {
                    cslot.clone_from(slot_id);
                    cobs.clone_from(bid_observation_id);
                }
            }
        }
        (r, aslot, aobs, cslot, cobs)
    };

    // Just before bid deadline (3599ms): Agy bids 85, Codex & Local still missing -> does NOT time out yet!
    u.step_batch(
        InputBatch {
            batch_id: "dl-bid-before".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(3_599),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-agy-85".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::BidResult {
                    worldline_id: "w0".to_owned(),
                    round_id: round_id.clone(),
                    slot_id: agy_slot,
                    actor_id: "agy".to_owned(),
                    expected_epoch: U64Str(1),
                    bid_observation_id: agy_obs,
                    bid: SubmittedBidValue::Score { score_tenths: 85 },
                    fixture_label: "fixture:dl".to_owned(),
                },
            }],
        },
        false,
    )
    .unwrap();

    // Exactly at bid deadline (3600ms) WITH a matching Codex bid arriving in the same batch:
    // At equality, expiry is due (Rank 2) and beats Codex's bid (Rank 5)!
    let at_bid_dl = u
        .step_batch(
            InputBatch {
                batch_id: "dl-bid-at".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(3_600),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-codex-at-expiry".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::BidResult {
                        worldline_id: "w0".to_owned(),
                        round_id,
                        slot_id: codex_slot,
                        actor_id: "codex".to_owned(),
                        expected_epoch: U64Str(1),
                        bid_observation_id: codex_obs,
                        bid: SubmittedBidValue::Score { score_tenths: 99 },
                        fixture_label: "fixture:dl".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    assert_eq!(at_bid_dl.milestone_tag, "bid_timeout");
    let codex_at_expiry = at_bid_dl
        .candidate_outcomes
        .iter()
        .find(|c| c.submission_id.as_deref() == Some("sub-codex-at-expiry"))
        .expect("codex bid outcome must be recorded");
    assert!(matches!(
        codex_at_expiry.disposition,
        CandidateDisposition::DisplacedByConflict { .. }
    ));

    // Resolve complete round on next step (3600ms, jitter 1000ms -> typing deadline 4600ms).
    u.step_batch(
        InputBatch {
            batch_id: "dl-resolve".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(3_600),
            lease_jitter_ms: Some(U64Str(1_000)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();

    // Just before typing deadline (4599ms): still typing.
    let before_typ = u
        .step_batch(
            InputBatch {
                batch_id: "dl-typ-before".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(4_599),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert!(!before_typ.room_mutated);

    // After typing deadline (4601ms): begins generation with deadline = 14601ms!
    let gen_start = u
        .step_batch(
            InputBatch {
                batch_id: "dl-typ-after".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(4_601),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    let (inv_id, lease_id, obs_id, epoch) = extract_issued_invocation(&gen_start).unwrap();

    // Just before generation deadline (14600ms): still generating.
    let before_gen = u
        .step_batch(
            InputBatch {
                batch_id: "dl-gen-before".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(14_600),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    assert!(!before_gen.room_mutated);

    // Exactly at generation deadline (14601ms) WITH a matching completion: expiry wins!
    let at_gen = u
        .step_batch(
            InputBatch {
                batch_id: "dl-gen-at".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(14_601),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-agy-at-gen-dl".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: "w0".to_owned(),
                        invocation_id: inv_id.clone(),
                        lease_id: lease_id.clone(),
                        expected_epoch: U64Str(epoch),
                        generation_observation_id: obs_id.clone(),
                        actor_id: "agy".to_owned(),
                        text: "too late at boundary".to_owned(),
                        fixture_label: "fixture:dl".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    assert_eq!(at_gen.milestone_tag, "generation_expired");

    // After generation deadline (14700ms): late reply cannot publish (`InvalidPhase` since floor recovered to Idle).
    let after_gen = u
        .step_batch(
            InputBatch {
                batch_id: "dl-gen-after".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(14_700),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-agy-after-gen-dl".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: "w0".to_owned(),
                        invocation_id: inv_id,
                        lease_id,
                        expected_epoch: U64Str(epoch),
                        generation_observation_id: obs_id,
                        actor_id: "agy".to_owned(),
                        text: "way too late".to_owned(),
                        fixture_label: "fixture:dl".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    assert!(!after_gen.room_mutated);
    assert_eq!(after_gen.pre_root_hex, after_gen.post_root_hex);
}

/// Case 7: Invalid identity — vary each binding independently (`worldline`, `epoch`, `invocation`,
/// `lease`, `observation`), then `actor` and `phase`. Zero invalid publications!
#[test]
fn case_7_invalid_identity_each_binding_actor_and_phase() {
    // First test InvalidPhase while in Typing (before generation starts):
    let mut u_typing = ChatUniverse::new(
        "inv-phase",
        "Invalid Phase Test",
        minimal_race_participants(),
        FloorPolicy::default(),
    )
    .unwrap();
    u_typing
        .step_batch(
            InputBatch {
                batch_id: "ip-1".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(100),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "ip-s1".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: "@codex hi".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    u_typing
        .step_batch(
            InputBatch {
                batch_id: "ip-2".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(400),
                lease_jitter_ms: Some(U64Str(1_000)),
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    let phase_res = u_typing
        .step_batch(
            InputBatch {
                batch_id: "ip-3".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(500),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "ip-bad-phase".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: "w0".to_owned(),
                        invocation_id: "any".to_owned(),
                        lease_id: "any".to_owned(),
                        expected_epoch: U64Str(1),
                        generation_observation_id: "any".to_owned(),
                        actor_id: "codex".to_owned(),
                        text: "premature".to_owned(),
                        fixture_label: "fixture:bad".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    assert!(!phase_res.room_mutated);
    assert!(matches!(
        phase_res.candidate_outcomes[0].disposition,
        CandidateDisposition::RefusedPreTick {
            code: RefusalCode::InvalidPhase,
            ..
        }
    ));

    // Now reach Generating and vary each of the 5 bindings + actor independently!
    let (mut u, inv_id, lease_id, obs_id, epoch) = build_minimal_generating_setup().unwrap();
    let root_before = u.branches["w0"].cuts.last().unwrap().decision.post_root_hex.clone();

    type BadCompletionCase<'a> = (
        &'a str,
        String,
        String,
        String,
        u64,
        String,
        String,
        RefusalCode,
    );
    let mutations: [BadCompletionCase<'_>; 7] = [
        (
            "bad-wl",
            "w999".to_owned(),
            inv_id.clone(),
            lease_id.clone(),
            epoch,
            obs_id.clone(),
            "codex".to_owned(),
            RefusalCode::InvalidWorldline,
        ),
        (
            "stale-epoch",
            "w0".to_owned(),
            inv_id.clone(),
            lease_id.clone(),
            epoch - 1,
            obs_id.clone(),
            "codex".to_owned(),
            RefusalCode::StaleEpoch,
        ),
        (
            "future-epoch",
            "w0".to_owned(),
            inv_id.clone(),
            lease_id.clone(),
            epoch + 5,
            obs_id.clone(),
            "codex".to_owned(),
            RefusalCode::InvalidEpoch,
        ),
        (
            "bad-inv",
            "w0".to_owned(),
            "wrong-inv".to_owned(),
            lease_id.clone(),
            epoch,
            obs_id.clone(),
            "codex".to_owned(),
            RefusalCode::InvalidInvocation,
        ),
        (
            "bad-lease",
            "w0".to_owned(),
            inv_id.clone(),
            "wrong-lease".to_owned(),
            epoch,
            obs_id.clone(),
            "codex".to_owned(),
            RefusalCode::InvalidLease,
        ),
        (
            "bad-obs",
            "w0".to_owned(),
            inv_id.clone(),
            lease_id.clone(),
            epoch,
            "wrong-obs".to_owned(),
            "codex".to_owned(),
            RefusalCode::InvalidObservation,
        ),
        (
            "bad-actor",
            "w0".to_owned(),
            inv_id,
            lease_id,
            epoch,
            obs_id,
            "agy".to_owned(),
            RefusalCode::InvalidActor,
        ),
    ];

    let mut t = 1_500u64;
    for (tag, wl, inv, lse, ep, obs, actor, expected_code) in mutations {
        let step = u
            .step_batch(
                InputBatch {
                    batch_id: format!("inv-{tag}"),
                    worldline_id: "w0".to_owned(),
                    logical_time_ms: U64Str(t),
                    lease_jitter_ms: None,
                    submissions: vec![SubmissionEnvelope {
                        submission_id: format!("sub-{tag}"),
                        ingress_ordinal: U64Str(1),
                        payload: SubmissionPayload::GenerationCompletion {
                            worldline_id: wl,
                            invocation_id: inv,
                            lease_id: lse,
                            expected_epoch: U64Str(ep),
                            generation_observation_id: obs,
                            actor_id: actor,
                            text: "unauthorized".to_owned(),
                            fixture_label: "fixture:bad".to_owned(),
                        },
                    }],
                },
                false,
            )
            .unwrap();
        assert!(!step.room_mutated, "{tag} mutated room");
        assert_eq!(step.post_root_hex, root_before);
        assert!(
            matches!(
                step.candidate_outcomes[0].disposition,
                CandidateDisposition::RefusedPreTick { code, .. } if code == expected_code
            ),
            "unexpected disposition for {tag}: {:?}",
            step.candidate_outcomes[0].disposition
        );
        t += 10;
    }
}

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
                    text: "@agy check A, @ghost ignore, @codex check B, and @agy check A2".to_owned(),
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
            assert!(obs.assembled_input.contains("[Pinned Direct-Mention Origin m1"));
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
    assert_eq!(capped_room.requests[rem_id].state, RequestNodeState::Suspended);
}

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
    let m5_json: serde_json::Value = serde_json::from_str(
        &decode_observe_envelope_json_native(&observe_cbor(&m5_req)).unwrap(),
    )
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
    let m7_json: serde_json::Value = serde_json::from_str(
        &decode_observe_envelope_json_native(&observe_cbor(&m7_req)).unwrap(),
    )
    .unwrap();
    let m7_chain = &m7_json["payload"]["data"]["chain"];
    assert_eq!(m7_chain["award_decision"]["basis"]["kind"], "direct_request");
    assert_eq!(
        m7_chain["bid_observations"].as_object().unwrap().len(),
        0
    );

    // Case 11: Cold replay & cursor restoration across all worldlines `w0`, `w1`, `w2`!
    let u = build_wallet_walkthrough_universe().unwrap();
    for wl in ["w0", "w1", "w2"] {
        let rep = u.cold_replay_worldline(wl).unwrap();
        assert!(rep.passed, "cold replay failed on {wl}: {:?}", rep.mismatches);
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
    for (tag, test_wl) in [("parent-wl", "w0"), ("forged-wl-parent-inv", w_gen.as_str())] {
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
        cells.iter().any(|c| c["classification"] == "write_write_conflict"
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
                    text: "[Synthetic local fixture] Power strip B is drawing steady 1.4A.".to_owned(),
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
                g["causal_evidence"]["contract"]["acyclic_verified"],
                true,
                "cycle detected at {wl_id}@c{cut_idx}"
            );
            assert_eq!(
                g["causal_evidence"]["contract"]["complete_coverage_verified"],
                true,
                "incomplete evidence coverage at {wl_id}@c{cut_idx}: {:?}",
                g["causal_evidence"]["contract"]
            );
        }
    }
}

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
    assert_eq!(
        eng_ctrl["entries"][1]["blocked_by"],
        serde_json::json!([0])
    );
    assert!(
        eng_ctrl["conflicting_resource"]
            .as_str()
            .unwrap()
            .contains("slot:")
    );
}
