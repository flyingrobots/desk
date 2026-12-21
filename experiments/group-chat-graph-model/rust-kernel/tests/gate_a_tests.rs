//! Native Rust verification suite for Gate A (`flyingrobots/desk#128`):
//! - Independent `W_director` genesis, `WarpId`, `WorldlineId`, and `RuleExecutor::observed` footprints
//! - Both arrival orders (`observe_award -> advance_time` and `advance_time -> observe_award`)
//! - Omission of either prerequisite (no focus + non-spoiler masking / late-evidence freeze)
//! - Dropped-frame multi-boundary deterministic marker crossing
//! - Duplicate delivery retry idempotence
//! - Stale session / wrong round selector (Round 2 Agy award rejected for Scene 04 selector)
//! - Interrupted-acknowledgment reconciliation by stable `action_id` + fail-closed uncertain halt
//! - Disconnected `W_director` cold replay with `W_chat` reads and writes disabled
//! - Chat-isolation differential proof: changing camera framing & due time leaves `W_chat` inputs,
//!   decisions, patches, and `state_root`s bit-for-bit identical to the chat-only control!

#![cfg(feature = "demo-kernel")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

use group_chat_kernel::award_law::warp_state_root;
use group_chat_kernel::bridge::{BridgeActionStatus, BridgeError, GateABridge};
use group_chat_kernel::director::{
    CMD_DIRECTOR_ADVANCE_TIME, CMD_DIRECTOR_OBSERVE_AWARD, DirectorConfigV1, DirectorRevealPhase,
    DirectorUniverse, SCENE_04_DEFAULT_DUE_MS,
};
use group_chat_kernel::fixtures::build_scene_04_rehearsal_chat_universe;

#[test]
fn gate_a_both_arrival_orders_omission_freeze_resume_and_disconnected_cold_replay() {
    let chat = build_scene_04_rehearsal_chat_universe().unwrap();
    let genesis_root = warp_state_root(chat.branches["w0"].frontier_state.initial_state()).unwrap();

    // Confirm distinct `WarpId`s for `W_chat` vs `W_director`!
    let cfg_a = DirectorConfigV1::scene_04_default("sess-order-a", genesis_root);
    let mut dir_a = DirectorUniverse::new(cfg_a.clone()).unwrap();
    assert_ne!(chat.warp_id, dir_a.warp_id);

    // --- Order A: Evidence arrives FIRST (early at t=0), then presentation clock advances ---
    let mut bridge_a = GateABridge::new(&cfg_a.session_id, &cfg_a.show_revision);
    assert!(bridge_a.check_subject_mutation_forbidden().is_err());

    let (resolved_cut, _env_a, bytes_a) = bridge_a
        .export_award_from_subject(&chat, &cfg_a, 0, "req-scene-04", None)
        .unwrap();
    assert_eq!(
        resolved_cut, 16,
        "round selector must discover Round 3 at cut 16"
    );

    bridge_a
        .deliver_bound_award_to_director(
            &mut dir_a,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(resolved_cut),
            &bytes_a,
            group_chat_kernel::bridge::AckDeliveryMode::AcknowledgeOnCommit,
        )
        .unwrap();

    // Early award BEFORE due time: `observed` is recorded, `focus` is `None`, and spoilers stay MASKED!
    let snap_early = &dir_a.tip_cut().snapshot;
    assert!(snap_early.observed.is_some());
    assert!(snap_early.focus.is_none());
    assert!(snap_early.mask_winner_spoilers);
    assert_eq!(snap_early.reveal_phase, DirectorRevealPhase::PreSceneMasked);

    // Advance into raw bids (19,500 ms) and penalty (22,000 ms) -> still masked!
    dir_a.advance_playhead_ms(19_500).unwrap();
    assert_eq!(
        dir_a.tip_cut().snapshot.reveal_phase,
        DirectorRevealPhase::RawBidsOnly
    );
    assert!(dir_a.tip_cut().snapshot.mask_winner_spoilers);

    dir_a.advance_playhead_ms(22_000).unwrap();
    assert_eq!(
        dir_a.tip_cut().snapshot.reveal_phase,
        DirectorRevealPhase::PenaltyAppliedMasked
    );
    assert!(dir_a.tip_cut().snapshot.mask_winner_spoilers);

    // Cross `due_time_ms` (`23,600 ms`) -> `cmd/director/advance_time` reads `ObservedFloorAward` and commits `FocusLeaseV1`!
    let focus_cut_a = dir_a.advance_playhead_ms(SCENE_04_DEFAULT_DUE_MS).unwrap();
    assert!(!focus_cut_a.snapshot.mask_winner_spoilers);
    assert_eq!(
        focus_cut_a.snapshot.reveal_phase,
        DirectorRevealPhase::WinnerFocused
    );
    let focus_a = focus_cut_a
        .snapshot
        .focus
        .as_ref()
        .expect("FocusLeaseV1 must commit once both prerequisites hold");
    assert_eq!(focus_a.lease_id, "w0-lease-3");
    assert_eq!(focus_a.winner_agent_id, "codex");
    assert_eq!(focus_a.committed_by_rule, CMD_DIRECTOR_ADVANCE_TIME);
    // Actual observed execution reads/writes prove dependency on `director:obs:...` -> `director:focus:...`!
    assert!(
        focus_cut_a
            .observed_reads
            .iter()
            .any(|r| r.contains("atom:director:obs:"))
    );
    assert!(
        focus_cut_a
            .observed_writes
            .iter()
            .any(|w| w.contains("atom:director:focus:"))
    );

    // --- Order B: Presentation clock crosses `due_time_ms` FIRST (dropped frame 0 -> 24,000 ms!), then late evidence arrives ---
    let cfg_b = DirectorConfigV1::scene_04_default("sess-order-a", genesis_root);
    let mut dir_b = DirectorUniverse::new(cfg_b.clone()).unwrap();
    let mut bridge_b = GateABridge::new(&cfg_b.session_id, &cfg_b.show_revision);

    // Dropped frame jumps straight from `0` to `23,600 ms`: must cross every earlier marker in ascending order
    // AND freeze reveal with explicit `CueObstructionV1` because `observed_floor_award` is missing!
    let frozen_cut = dir_b.advance_playhead_ms(SCENE_04_DEFAULT_DUE_MS).unwrap();
    assert_eq!(
        frozen_cut.snapshot.crossed_markers,
        vec![
            "19000:scene_enter_raw_bids",
            "21500:recency_penalty_revealed",
            "22700:threshold_revealed",
            "23600:winner_focus_due",
        ]
    );
    assert_eq!(
        frozen_cut.snapshot.reveal_phase,
        DirectorRevealPhase::FrozenAwaitingEvidence
    );
    assert!(frozen_cut.snapshot.mask_winner_spoilers);
    assert!(frozen_cut.snapshot.focus.is_none());
    let obstr = frozen_cut
        .snapshot
        .obstruction
        .as_ref()
        .expect("late evidence must record explicit CueObstructionV1");
    assert_eq!(obstr.missing_predicate, "observed_floor_award");
    assert_eq!(obstr.frozen_at_director_cut, 1);

    // Now deliver valid evidence -> freeze clears and `cmd/director/observe_award` commits `FocusLeaseV1` once!
    bridge_b
        .deliver_bound_award_to_director(
            &mut dir_b,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(resolved_cut),
            &bytes_a,
            group_chat_kernel::bridge::AckDeliveryMode::AcknowledgeOnCommit,
        )
        .unwrap();
    let resumed_cut = dir_b.tip_cut();
    assert!(resumed_cut.snapshot.obstruction.is_none());
    assert!(!resumed_cut.snapshot.mask_winner_spoilers);
    let focus_b = resumed_cut
        .snapshot
        .focus
        .as_ref()
        .expect("late evidence must resume and commit FocusLeaseV1");
    assert_eq!(focus_b.committed_by_rule, CMD_DIRECTOR_OBSERVE_AWARD);

    // Semantic focus target, lease, winner, consumed observation ID, and pointer schedule match across BOTH orders!
    assert_eq!(focus_a.lease_id, focus_b.lease_id);
    assert_eq!(focus_a.winner_agent_id, focus_b.winner_agent_id);
    assert_eq!(
        focus_a.consumed_observation_id,
        focus_b.consumed_observation_id
    );
    assert_eq!(
        focus_a.pointer_motion_start_ms,
        focus_b.pointer_motion_start_ms
    );

    // Disconnected cold replay of BOTH runs with `W_chat` completely absent (`subject_access_disabled = true`)!
    let rep_a = dir_a.cold_replay_disconnected().unwrap();
    assert!(
        rep_a.passed,
        "Order A cold replay failed: {:?}",
        rep_a.mismatches
    );
    assert!(rep_a.subject_access_disabled);

    let rep_b = dir_b.cold_replay_disconnected().unwrap();
    assert!(
        rep_b.passed,
        "Order B cold replay failed: {:?}",
        rep_b.mismatches
    );
    assert!(rep_b.subject_access_disabled);
}

#[test]
fn gate_a_duplicate_idempotence_wrong_basis_interrupted_ack_reconcile_and_chat_isolation() {
    let chat_control = build_scene_04_rehearsal_chat_universe().unwrap();
    let chat_with_director = build_scene_04_rehearsal_chat_universe().unwrap();
    let genesis_root = warp_state_root(
        chat_with_director.branches["w0"]
            .frontier_state
            .initial_state(),
    )
    .unwrap();

    // 1. Interrupted acknowledgment reconciliation + duplicate retry idempotence:
    let cfg = DirectorConfigV1::scene_04_default("sess-ack-test", genesis_root);
    let mut dir = DirectorUniverse::new(cfg.clone()).unwrap();
    let mut bridge = GateABridge::new(&cfg.session_id, &cfg.show_revision);

    let (cut_idx, _env, bytes) = bridge
        .export_award_from_subject(&chat_with_director, &cfg, 0, "req-ack", None)
        .unwrap();

    // Interrupt right after `W_director` commits, before bridge records acknowledgment!
    let pending = bridge
        .deliver_bound_award_to_director(
            &mut dir,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(cut_idx),
            &bytes,
            group_chat_kernel::bridge::AckDeliveryMode::InterruptBeforeAck,
        )
        .unwrap();
    assert!(matches!(
        pending.status,
        BridgeActionStatus::PendingAck { .. }
    ));
    let cuts_after_first = dir.cuts.len();

    // Blind retry before reconciliation is blocked fail-closed!
    assert!(matches!(
        bridge.deliver_bound_award_to_director(
            &mut dir,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(cut_idx),
            &bytes,
            group_chat_kernel::bridge::AckDeliveryMode::AcknowledgeOnCommit,
        ),
        Err(BridgeError::UnreconciledPendingAction { .. })
    ));

    // Reconcile by stable `action_id` -> verifies committed digest in `W_director` and promotes to `Acknowledged` without duplicate commit!
    let reconciled = bridge
        .reconcile_interrupted_action(&dir, &pending.action_id)
        .unwrap();
    assert!(matches!(
        reconciled.status,
        BridgeActionStatus::Acknowledged { .. }
    ));
    assert_eq!(dir.cuts.len(), cuts_after_first);

    // Duplicate delivery after acknowledgment is a pure no-op (zero additional `W_director` commits)!
    let dup = bridge
        .deliver_bound_award_to_director(
            &mut dir,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(cut_idx),
            &bytes,
            group_chat_kernel::bridge::AckDeliveryMode::AcknowledgeOnCommit,
        )
        .unwrap();
    assert_eq!(dup.attempt, 3);
    assert_eq!(dir.cuts.len(), cuts_after_first);

    // Uncertain interrupted action against a fresh `W_director` that never committed it -> halts fail-closed!
    let mut bridge_uncertain = GateABridge::new(&cfg.session_id, &cfg.show_revision);
    let mut dir_dropped = DirectorUniverse::new(cfg.clone()).unwrap();
    let p2 = bridge_uncertain
        .deliver_bound_award_to_director(
            &mut dir_dropped,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(cut_idx),
            &bytes,
            group_chat_kernel::bridge::AckDeliveryMode::InterruptBeforeAck,
        )
        .unwrap();
    let fresh_empty_dir = DirectorUniverse::new(cfg.clone()).unwrap();
    assert!(matches!(
        bridge_uncertain.reconcile_interrupted_action(&fresh_empty_dir, &p2.action_id),
        Err(BridgeError::BridgeHalted(_))
    ));
    assert!(bridge_uncertain.halted_reason.is_some());

    // 2. Stale session AND wrong round selector (Round 2 Agy AirTag award delivered to Scene 04 Round 3 cue) -> rejected!
    let stale_bridge = GateABridge::new("old-stale-session", &cfg.show_revision);
    let (_, _, stale_bytes) = stale_bridge
        .export_award_from_subject(&chat_with_director, &cfg, 0, "req-stale", None)
        .unwrap();
    assert!(matches!(
        bridge.deliver_bound_award_to_director(
            &mut dir,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(cut_idx),
            &stale_bytes,
            group_chat_kernel::bridge::AckDeliveryMode::AcknowledgeOnCommit,
        ),
        Err(BridgeError::StaleSessionOrBinding(_))
    ));

    let mut round2_cfg = cfg.clone();
    round2_cfg.selector.resolved_bid_round_ordinal = 2;
    round2_cfg.selector.expected_consecutive_bots_before = 0;
    let (_, _, round2_agy_bytes) = bridge
        .export_award_from_subject(&chat_with_director, &round2_cfg, 1, "req-r2", None)
        .unwrap();
    assert!(matches!(
        bridge.deliver_bound_award_to_director(
            &mut dir,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(11),
            &round2_agy_bytes,
            group_chat_kernel::bridge::AckDeliveryMode::AcknowledgeOnCommit,
        ),
        Err(BridgeError::SubjectBasisMismatch(_))
    ));

    // 3. Chat-isolation differential proof: change director framing (`camera_policy_revision = 9`) and
    // `due_time_ms = 25,100`, run full director focus sequence, and compare `W_chat` inputs, decisions,
    // patches, and `state_root`s against `chat_control`!
    let mut alt_cfg = DirectorConfigV1::scene_04_default("sess-alt-camera", genesis_root);
    alt_cfg.due_time_ms = 25_100;
    alt_cfg.pointer_policy.camera_policy_revision = 9;
    let mut alt_dir = DirectorUniverse::new(alt_cfg.clone()).unwrap();
    let mut alt_bridge = GateABridge::new(&alt_cfg.session_id, &alt_cfg.show_revision);
    let (_, _, alt_bytes) = alt_bridge
        .export_award_from_subject(&chat_with_director, &alt_cfg, 0, "req-alt", None)
        .unwrap();
    alt_bridge
        .deliver_bound_award_to_director(
            &mut alt_dir,
            group_chat_kernel::bridge::SubjectCutBinding::Resolved(16),
            &alt_bytes,
            group_chat_kernel::bridge::AckDeliveryMode::AcknowledgeOnCommit,
        )
        .unwrap();
    alt_dir.advance_playhead_ms(25_100).unwrap();
    assert_eq!(
        alt_dir
            .tip_cut()
            .snapshot
            .focus
            .as_ref()
            .unwrap()
            .camera_policy_revision,
        9
    );

    let ctrl_b = &chat_control.branches["w0"];
    let subj_b = &chat_with_director.branches["w0"];
    assert_eq!(ctrl_b.own_batches, subj_b.own_batches);
    assert_eq!(ctrl_b.cuts.len(), subj_b.cuts.len());
    for (c_cut, s_cut) in ctrl_b.cuts.iter().zip(subj_b.cuts.iter()) {
        assert_eq!(c_cut.decision, s_cut.decision);
        assert_eq!(c_cut.decision.post_root_hex, s_cut.decision.post_root_hex);
    }
}
