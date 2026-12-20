//! Unit, edge-case, and canonical-CBOR mutation tests for `derive_floor_award` (`flyingrobots/desk#127`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

use group_chat_kernel::award_law::{
    AppliedAwardTransition, AwardDerivationError, AwardSourceRefV1, BoundFloorAwardEnvelopeV1,
    DIRECTOR_REQUEST_BINDING_SCHEMA_V1, DirectorRequestBindingV1, FLOOR_AWARD_LAW_V1,
    FLOOR_AWARD_SCHEMA_V1, FloorAwardV1, MAX_AWARD_ENVELOPE_BYTES, RoundSelectorV1,
    derive_floor_award,
};
use group_chat_kernel::evidence::{
    InputBatch, IssuedWorkRequest, SubmissionEnvelope, SubmissionPayload, SubmittedBidValue,
};
use group_chat_kernel::fixtures::{build_empty_universe, build_wallet_walkthrough_universe};
use group_chat_kernel::history::ChatUniverse;
use group_chat_kernel::ids::{U64Str, worldline_bytes};
use warp_core::{CausalTickReceiptRef, GlobalTick, WorldlineId, WorldlineTick};

fn extract_transition_at_cut<'a>(
    u: &'a ChatUniverse,
    wl: &'a str,
    cut_index: usize,
) -> (
    warp_core::WarpState,
    warp_core::WarpState,
    &'a warp_core::Snapshot,
    &'a warp_core::TickReceipt,
    &'a warp_core::WarpTickPatchV1,
    WorldlineTick,
) {
    assert!(cut_index > 0);
    let (before_state, prev_cp) = u.restore_warp_state_at_cut(wl, cut_index - 1).unwrap();
    let (after_state, cur_cp) = u.restore_warp_state_at_cut(wl, cut_index).unwrap();
    assert_eq!(
        cur_cp.echo_tick_count,
        prev_cp.echo_tick_count + 1,
        "cut {wl}@c{cut_index} did not commit one Echo tick"
    );
    let branch = &u.branches[wl];
    let (snap, receipt, patch) = &branch.frontier_state.tick_history()[cur_cp.echo_tick_count - 1];
    let tick_after = WorldlineTick::from_raw(cur_cp.decision.echo_tick_after.0);
    (before_state, after_state, snap, receipt, patch, tick_after)
}

#[test]
fn derives_scene_04_codex_award_and_preceding_agy_award_deterministically() {
    let u = build_wallet_walkthrough_universe().unwrap();
    let wl_id = WorldlineId::from_bytes(worldline_bytes("w0"));

    // 1. Preceding round (`w0@c11`): Agy 92, Codex 78, Local 72 -> Agy wins `w0-lease-2`!
    let (before_11, after_11, snap_11, receipt_11, patch_11, tick_11) =
        extract_transition_at_cut(&u, "w0", 11);
    let award_r2 = derive_floor_award(
        &before_11,
        &AppliedAwardTransition {
            warp_id: u.warp_id,
            participant_ids: &u.participant_ids,
            expected_worldline_id: wl_id,
            expected_branch: "w0",
            expected_writer_tag: "default",
            actual_worldline_id: wl_id,
            actual_branch: "w0",
            actual_writer_tag: "default",
            worldline_tick_after: tick_11,
            commit_global_tick: None,
            commit_hash: snap_11.hash,
            receipt: receipt_11,
            patch: patch_11,
            ticketed_receipt_ref: None,
        },
        &after_11,
    )
    .expect("round 2 resolution must derive FloorAwardV1 for agy");

    assert_eq!(award_r2.schema_version, FLOOR_AWARD_SCHEMA_V1);
    assert_eq!(award_r2.law_version, FLOOR_AWARD_LAW_V1);
    assert_eq!(award_r2.winner_agent_id, "agy");
    assert_eq!(award_r2.round_id, "w0-round-2");
    assert_eq!(award_r2.lease_id, "w0-lease-2");
    assert_eq!(award_r2.invocation_id, None);

    // 2. Scene 04 (`w0@c16`): Agy 95 - 20 = 75, Codex 88 >= 85, Local Pass -> Codex wins `w0-lease-3` at epoch 5!
    let (before_16, after_16, snap_16, receipt_16, patch_16, tick_16) =
        extract_transition_at_cut(&u, "w0", 16);
    let ticketed_ref = CausalTickReceiptRef {
        worldline_id: wl_id,
        worldline_tick_after: tick_16,
        commit_global_tick: GlobalTick::from_raw(tick_16.as_u64()),
        commit_hash: snap_16.hash,
        submission_id: [0x42; 32],
        ticket_digest: [0x53; 32],
        receipt_content_digest: receipt_16.digest(),
    };

    let award_scene_04 = derive_floor_award(
        &before_16,
        &AppliedAwardTransition {
            warp_id: u.warp_id,
            participant_ids: &u.participant_ids,
            expected_worldline_id: wl_id,
            expected_branch: "w0",
            expected_writer_tag: "default",
            actual_worldline_id: wl_id,
            actual_branch: "w0",
            actual_writer_tag: "default",
            worldline_tick_after: tick_16,
            commit_global_tick: Some(GlobalTick::from_raw(tick_16.as_u64())),
            commit_hash: snap_16.hash,
            receipt: receipt_16,
            patch: patch_16,
            ticketed_receipt_ref: Some(ticketed_ref),
        },
        &after_16,
    )
    .expect("Scene 04 round-3 resolution must derive FloorAwardV1 for codex");

    assert_eq!(award_scene_04.room_id, "synth-lab-123");
    assert_eq!(award_scene_04.epoch, 5);
    assert_eq!(award_scene_04.round_id, "w0-round-3");
    assert_eq!(award_scene_04.winning_slot_id, "w0-round-3-slot-codex");
    assert_eq!(award_scene_04.lease_id, "w0-lease-3");
    assert_eq!(award_scene_04.winner_agent_id, "codex");
    assert_eq!(
        award_scene_04.invocation_id, None,
        "invocation is not yet committed at cmd/chat/resolve_bids"
    );
    assert_eq!(
        award_scene_04.source_ref.ticketed_receipt_ref(),
        Some(ticketed_ref)
    );

    // Verify canonical CBOR round-trip and separate DirectorRequestBindingV1 envelope!
    let genesis_root = group_chat_kernel::award_law::warp_state_root(
        u.branches["w0"].frontier_state.initial_state(),
    )
    .unwrap();
    let binding = DirectorRequestBindingV1 {
        schema_version: DIRECTOR_REQUEST_BINDING_SCHEMA_V1.to_owned(),
        show_revision: "the-message-that-never-appeared@m1".to_owned(),
        session_id: "session-gate-a1".to_owned(),
        director_branch: "w_director".to_owned(),
        cue_id: "scene-04-arbitration-focus".to_owned(),
        action_index: 0,
        request_id: "req-scene-04-round-selector".to_owned(),
        subject_branch: "w0".to_owned(),
        expected_subject_genesis_root: genesis_root,
        selector: RoundSelectorV1 {
            room_id: "synth-lab-123".to_owned(),
            resolved_bid_round_ordinal: 2,
            expected_consecutive_bots_before: 1,
        },
    };
    let bound = BoundFloorAwardEnvelopeV1::new(binding, award_scene_04.clone());
    let cbor_a = bound.to_canonical_cbor().unwrap();
    let cbor_b = bound.to_canonical_cbor().unwrap();
    assert_eq!(
        cbor_a, cbor_b,
        "canonical CBOR encoding must be deterministic"
    );

    let decoded = BoundFloorAwardEnvelopeV1::from_canonical_cbor(&cbor_a).unwrap();
    assert_eq!(decoded, bound);
    assert_eq!(
        decoded.award.canonical_digest().unwrap(),
        award_scene_04.canonical_digest().unwrap()
    );
}

#[test]
fn fails_closed_on_wrong_rule_preexisting_lease_idle_round_and_identity_mismatches() {
    let u = build_wallet_walkthrough_universe().unwrap();
    let wl_id = WorldlineId::from_bytes(worldline_bytes("w0"));

    // 1. `w0@c17` is `cmd/chat/begin_generation` where `w0-lease-3` already existed -> must reject!
    let (before_17, after_17, snap_17, receipt_17, patch_17, tick_17) =
        extract_transition_at_cut(&u, "w0", 17);
    let err_17 = derive_floor_award(
        &before_17,
        &AppliedAwardTransition {
            warp_id: u.warp_id,
            participant_ids: &u.participant_ids,
            expected_worldline_id: wl_id,
            expected_branch: "w0",
            expected_writer_tag: "default",
            actual_worldline_id: wl_id,
            actual_branch: "w0",
            actual_writer_tag: "default",
            worldline_tick_after: tick_17,
            commit_global_tick: None,
            commit_hash: snap_17.hash,
            receipt: receipt_17,
            patch: patch_17,
            ticketed_receipt_ref: None,
        },
        &after_17,
    )
    .unwrap_err();
    assert!(
        matches!(err_17, AwardDerivationError::NoAppliedResolveBids { .. }),
        "begin_generation transition must fail NoAppliedResolveBids, got {err_17:?}"
    );

    // 2. Identity mismatches (`WorldlineMismatch`, `BranchMismatch`, `WriterMismatch`, tampered `after` state) on `w0@c16`!
    let (before_16, after_16, snap_16, receipt_16, patch_16, tick_16) =
        extract_transition_at_cut(&u, "w0", 16);
    let other_wl = WorldlineId::from_bytes(worldline_bytes("w1"));

    assert!(matches!(
        derive_floor_award(
            &before_16,
            &AppliedAwardTransition {
                warp_id: u.warp_id,
                participant_ids: &u.participant_ids,
                expected_worldline_id: wl_id,
                expected_branch: "w0",
                expected_writer_tag: "default",
                actual_worldline_id: other_wl,
                actual_branch: "w0",
                actual_writer_tag: "default",
                worldline_tick_after: tick_16,
                commit_global_tick: None,
                commit_hash: snap_16.hash,
                receipt: receipt_16,
                patch: patch_16,
                ticketed_receipt_ref: None,
            },
            &after_16,
        ),
        Err(AwardDerivationError::WorldlineMismatch { .. })
    ));

    assert!(matches!(
        derive_floor_award(
            &before_16,
            &AppliedAwardTransition {
                warp_id: u.warp_id,
                participant_ids: &u.participant_ids,
                expected_worldline_id: wl_id,
                expected_branch: "w0",
                expected_writer_tag: "default",
                actual_worldline_id: wl_id,
                actual_branch: "w1",
                actual_writer_tag: "default",
                worldline_tick_after: tick_16,
                commit_global_tick: None,
                commit_hash: snap_16.hash,
                receipt: receipt_16,
                patch: patch_16,
                ticketed_receipt_ref: None,
            },
            &after_16,
        ),
        Err(AwardDerivationError::BranchMismatch { .. })
    ));

    assert!(matches!(
        derive_floor_award(
            &before_16,
            &AppliedAwardTransition {
                warp_id: u.warp_id,
                participant_ids: &u.participant_ids,
                expected_worldline_id: wl_id,
                expected_branch: "w0",
                expected_writer_tag: "default",
                actual_worldline_id: wl_id,
                actual_branch: "w0",
                actual_writer_tag: "rogue-writer",
                worldline_tick_after: tick_16,
                commit_global_tick: None,
                commit_hash: snap_16.hash,
                receipt: receipt_16,
                patch: patch_16,
                ticketed_receipt_ref: None,
            },
            &after_16,
        ),
        Err(AwardDerivationError::WriterMismatch { .. })
    ));

    // Passing `after_17` with `patch_16` must fail `PatchVerificationFailed` (`before + patch != after`)!
    assert!(matches!(
        derive_floor_award(
            &before_16,
            &AppliedAwardTransition {
                warp_id: u.warp_id,
                participant_ids: &u.participant_ids,
                expected_worldline_id: wl_id,
                expected_branch: "w0",
                expected_writer_tag: "default",
                actual_worldline_id: wl_id,
                actual_branch: "w0",
                actual_writer_tag: "default",
                worldline_tick_after: tick_16,
                commit_global_tick: None,
                commit_hash: snap_16.hash,
                receipt: receipt_16,
                patch: patch_16,
                ticketed_receipt_ref: None,
            },
            &after_17,
        ),
        Err(AwardDerivationError::PatchVerificationFailed(_))
    ));

    // 3. All-pass round resolving to `Idle` must fail with typed `NoLeaseAwarded`!
    let mut u_idle = build_empty_universe().unwrap();
    u_idle
        .step_batch(
            InputBatch {
                batch_id: "idle-m1".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(100),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "idle-s1".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: "All pass test".to_owned(),
                    },
                }],
            },
            false,
        )
        .unwrap();
    let open = u_idle
        .step_batch(
            InputBatch {
                batch_id: "idle-open".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_600),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    let pass_subs: Vec<SubmissionEnvelope> = open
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
                submission_id: format!("idle-bid-{agent_id}"),
                ingress_ordinal: U64Str((i as u64) + 1),
                payload: SubmissionPayload::BidResult {
                    worldline_id: "w0".to_owned(),
                    round_id: round_id.clone(),
                    slot_id: slot_id.clone(),
                    actor_id: agent_id.clone(),
                    expected_epoch: *epoch,
                    bid_observation_id: bid_observation_id.clone(),
                    bid: SubmittedBidValue::Pass,
                    fixture_label: "fixture:idle".to_owned(),
                },
            }),
            _ => None,
        })
        .collect();
    u_idle
        .step_batch(
            InputBatch {
                batch_id: "idle-bids".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_700),
                lease_jitter_ms: None,
                submissions: pass_subs,
            },
            false,
        )
        .unwrap();
    u_idle
        .step_batch(
            InputBatch {
                batch_id: "idle-resolve".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(1_700),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();

    let (b_idle, a_idle, s_idle, r_idle, p_idle, t_idle) =
        extract_transition_at_cut(&u_idle, "w0", 4);
    let err_idle = derive_floor_award(
        &b_idle,
        &AppliedAwardTransition {
            warp_id: u_idle.warp_id,
            participant_ids: &u_idle.participant_ids,
            expected_worldline_id: wl_id,
            expected_branch: "w0",
            expected_writer_tag: "default",
            actual_worldline_id: wl_id,
            actual_branch: "w0",
            actual_writer_tag: "default",
            worldline_tick_after: t_idle,
            commit_global_tick: None,
            commit_hash: s_idle.hash,
            receipt: r_idle,
            patch: p_idle,
            ticketed_receipt_ref: None,
        },
        &a_idle,
    )
    .unwrap_err();
    assert!(matches!(
        err_idle,
        AwardDerivationError::NoLeaseAwarded { .. }
    ));
}

#[test]
fn canonical_cbor_rejects_trailing_truncated_oversized_schema_mismatch_and_seeded_mutations() {
    let sample = FloorAwardV1 {
        schema_version: FLOOR_AWARD_SCHEMA_V1.to_owned(),
        law_version: FLOOR_AWARD_LAW_V1.to_owned(),
        source_ref: AwardSourceRefV1::ApplicationWitnessed {
            subject_worldline: [0x11; 32],
            worldline_tick_after: 16,
            commit_hash: [0x22; 32],
            state_root: [0x33; 32],
            receipt_digest: [0x44; 32],
            patch_digest: [0x55; 32],
        },
        subject_branch: "w0".to_owned(),
        writer_tag: "default".to_owned(),
        room_id: "synth-lab-123".to_owned(),
        epoch: 5,
        round_id: "w0-round-3".to_owned(),
        winning_slot_id: "w0-round-3-slot-codex".to_owned(),
        lease_id: "w0-lease-3".to_owned(),
        winner_agent_id: "codex".to_owned(),
        invocation_id: None,
    };
    let binding = DirectorRequestBindingV1 {
        schema_version: DIRECTOR_REQUEST_BINDING_SCHEMA_V1.to_owned(),
        show_revision: "the-message-that-never-appeared@m1".to_owned(),
        session_id: "sess-1".to_owned(),
        director_branch: "w_director".to_owned(),
        cue_id: "scene-04".to_owned(),
        action_index: 0,
        request_id: "req-1".to_owned(),
        subject_branch: "w0".to_owned(),
        expected_subject_genesis_root: [0x99; 32],
        selector: RoundSelectorV1 {
            room_id: "synth-lab-123".to_owned(),
            resolved_bid_round_ordinal: 2,
            expected_consecutive_bots_before: 1,
        },
    };
    let env = BoundFloorAwardEnvelopeV1::new(binding, sample);
    let valid_bytes = env.to_canonical_cbor().unwrap();

    // 1. Trailing byte -> rejected!
    let mut with_trailing = valid_bytes.clone();
    with_trailing.push(0x00);
    assert!(matches!(
        BoundFloorAwardEnvelopeV1::from_canonical_cbor(&with_trailing),
        Err(AwardDerivationError::CanonicalDecoding(_))
    ));

    // 2. Every truncated prefix -> rejected!
    for cut in 0..valid_bytes.len() {
        assert!(
            BoundFloorAwardEnvelopeV1::from_canonical_cbor(&valid_bytes[..cut]).is_err(),
            "truncated prefix {cut}/{} unexpectedly decoded",
            valid_bytes.len()
        );
    }

    // 3. Oversized buffer -> rejected before decode!
    let oversized = vec![0xa0; MAX_AWARD_ENVELOPE_BYTES + 1];
    assert!(matches!(
        BoundFloorAwardEnvelopeV1::from_canonical_cbor(&oversized),
        Err(AwardDerivationError::PayloadTooLarge { .. })
    ));

    // 4. Non-canonical integer encoding (CBOR map of 0 items encoded with 1-byte length `0xb8 0x00` instead of `0xa0`) -> rejected!
    assert!(matches!(
        BoundFloorAwardEnvelopeV1::from_canonical_cbor(&[0xb8, 0x00]),
        Err(AwardDerivationError::CanonicalDecoding(_))
    ));

    // 5. Wrong schema version -> rejected!
    let mut wrong_schema = env.clone();
    wrong_schema.award.schema_version = "desk.exp.floor_award/v99".to_owned();
    assert!(matches!(
        wrong_schema.to_canonical_cbor(),
        Err(AwardDerivationError::UnsupportedSchemaVersion(_))
    ));

    // 6. Deterministic seeded single-byte mutation sweep across the entire frame:
    // any mutated frame that happens to remain syntactically valid UTF-8/bytes must never
    // produce a non-canonical decode or silently match the original digest!
    let orig_digest = env.canonical_digest().unwrap();
    let mut lcg: u64 = 0x5EED_CAFE_1270_0001;
    for idx in 0..valid_bytes.len() {
        lcg = lcg
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let mask = ((lcg >> 32) as u8) | 1;
        let mut mutated = valid_bytes.clone();
        mutated[idx] ^= mask;
        if let Ok(decoded_mut) = BoundFloorAwardEnvelopeV1::from_canonical_cbor(&mutated) {
            assert_eq!(decoded_mut.to_canonical_cbor().unwrap(), mutated);
            assert_ne!(decoded_mut.canonical_digest().unwrap(), orig_digest);
        }
    }
}
