//! Floor lifecycle, interruption race, concurrent bid permutations, deadlines, and identity bindings (Cases 1–7).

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

/// Cases 1, 2, 3: Minimal interruption race (`completion_first`, `human_first` stale-only refusal,
/// and `same_batch` in both array orders) + post-pruning inspection of canceled invocation.
#[test]
fn cases_1_2_3_minimal_interruption_race_and_canceled_invocation_inspection() {
    let suite = run_minimal_race_suite().unwrap();

    // Case 1: Completion first -> bot reply published at c4, human post at c5.
    assert_eq!(suite.completion_first.len(), 6);
    assert_eq!(
        suite.completion_first[4].milestone_tag,
        "bot_reply_published"
    );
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
        assert!(
            !dup_step.pairwise_independence[0]
                .intersecting_resources
                .is_empty()
        );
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
    let root_before = u.branches["w0"]
        .cuts
        .last()
        .unwrap()
        .decision
        .post_root_hex
        .clone();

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
