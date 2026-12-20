//! Native Rust verification tests for `T5` (`flyingrobots/desk#130`, Gate A.1 `A.1.0–A.1.3`):
//! - Single `TrustedRuntimeHost` (`workers(1)`) with `enable_in_memory_runtime_wal()`
//! - Separate `W_chat` and `W_director` worldlines, `WarpId`s, genesis states, and writer heads
//! - Host-derived `admit_installed_contract_submission` (`pending -> staged -> applied`)
//! - Uninstalled `op_id` and wrong `IntentKind` refused fail-closed without acquiring a ticket
//! - Duplicate `IngressEnvelope` detected without blind restaging
//! - Interleaved `W_chat` and `W_director` mutations preserving complete semantic `W_chat` root parity
//!   against the chat-only ticketed control run!

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

use group_chat_kernel::fixtures::build_wallet_walkthrough_universe;
use group_chat_kernel::trusted_host::TrustedGateA1Host;

#[test]
fn a1_1_to_3_two_worldline_trusted_runtime_host_wal_admission_and_interleaved_isolation() {
    let report =
        TrustedGateA1Host::run_a1_0_to_3_self_check().expect("A.1.1-A.1.3 self-check must succeed");

    assert_eq!(report["in_memory_wal_active"], true);
    assert!(report["wal_frame_count"].as_u64().unwrap() > 10);
    assert!(report["wal_commit_count"].as_u64().unwrap() > 10);
    assert_ne!(
        report["chat_worldline_id_hex"],
        report["director_worldline_id_hex"]
    );
    assert_ne!(report["chat_warp_id_hex"], report["director_warp_id_hex"]);
    assert_eq!(report["peer_worldline_isolation_verified"], true);
    assert_eq!(report["uninstalled_op_refused_without_ticket"], true);
    assert_eq!(report["wrong_intent_kind_refused_without_ticket"], true);
    assert_eq!(report["duplicate_submission_not_restaged"], true);
    assert_eq!(report["chat_roots_match_chat_only_control"], true);
    assert_eq!(report["chat_cuts_compared"], 17);
    assert_eq!(report["chat_award_receipt"]["pending_before_staging"], true);
    assert_eq!(report["chat_award_receipt"]["staged_before_tick"], true);
    assert_eq!(report["chat_award_receipt"]["applied_after_tick"], true);
    assert_eq!(
        report["director_time_receipt"]["pending_before_staging"],
        true
    );
    assert_eq!(report["director_time_receipt"]["staged_before_tick"], true);
    assert_eq!(report["director_time_receipt"]["applied_after_tick"], true);

    // Interleaved stress check: interleave `W_director` clock steps AFTER EVERY 2 `W_chat` batches
    // and assert global ticks advance monotonically while `W_chat` semantic per-cut `state_root`s
    // remain bit-for-bit identical to the chat-only ticketed control!
    let ref_u = build_wallet_walkthrough_universe().unwrap();
    let batches = ref_u.branches["w0"].own_batches[..16].to_vec();

    let mut interleaved = TrustedGateA1Host::boot_default_two_worlds("a1-interleaved").unwrap();
    let mut chat_ctrl = TrustedGateA1Host::boot_chat_only_control().unwrap();

    let mut dir_ts = 19_000u64;
    let mut dir_ord = 1u64;
    for (idx, b) in batches.iter().enumerate() {
        interleaved.step_chat_batch_ticketed(b).unwrap();
        chat_ctrl.step_chat_batch_ticketed(b).unwrap();
        if idx % 2 == 1 {
            let chat_before = interleaved.current_chat_state_root();
            interleaved
                .advance_director_time_ticketed(dir_ts, dir_ord)
                .unwrap();
            assert_eq!(interleaved.current_chat_state_root(), chat_before);
            dir_ts += 400;
            dir_ord += 1;
        }
    }

    assert_eq!(
        interleaved.chat_roots_by_cut(),
        chat_ctrl.chat_roots_by_cut(),
        "Interleaving W_director mutations in the shared TrustedRuntimeHost must never alter semantic W_chat state_roots"
    );

    // Confirm monotonic global commit ticks across all ticketed receipts in `interleaved`!
    let mut prev_global = 0u64;
    for rec in interleaved.ticketed_receipts() {
        assert!(
            rec.commit_global_tick.0 >= prev_global,
            "global commit tick regressed: {} < {prev_global}",
            rec.commit_global_tick.0
        );
        prev_global = rec.commit_global_tick.0;
    }
}

#[test]
fn a1_4_cross_worldline_causal_tick_receipt_ref_parent_and_frontier_pagination() {
    use warp_core::{
        CausalReceiptHistoryCompleteness, CausalReceiptHistoryDirection, IngressCausalParent,
        WorldlineTick,
    };

    // Order A: observeAward (with CausalTickReceiptRef parent) arrives BEFORE advanceTime(23_600)
    let mut host_a = TrustedGateA1Host::boot_default_two_worlds("a1-4-order-a").unwrap();
    let chat_wl = host_a.chat_worldline_id();
    let dir_wl = host_a.director_worldline_id().unwrap();

    // Genesis Frontier(0): 0 entries, inspected == None, Established completeness!
    let genesis_page = host_a
        .query_causal_receipt_history(
            chat_wl,
            WorldlineTick::ZERO,
            CausalReceiptHistoryDirection::OldestFirst,
            16,
            None,
        )
        .expect("Frontier(0) causal_receipt_history must succeed");
    assert!(genesis_page.entries.is_empty());
    assert_eq!(genesis_page.inspected, None);
    assert_eq!(
        genesis_page.completeness,
        CausalReceiptHistoryCompleteness::Established
    );

    let (_chat_rec, award_ref) = host_a.step_scene_04_chat_award_ticketed().unwrap();
    assert_eq!(award_ref.worldline_tick_after, WorldlineTick::from_raw(16));

    // Frontier(1) vs provenance Tick(0) on W_chat:
    let f1_page = host_a
        .query_causal_receipt_history(
            chat_wl,
            WorldlineTick::from_raw(1),
            CausalReceiptHistoryDirection::OldestFirst,
            16,
            None,
        )
        .unwrap();
    assert_eq!(f1_page.entries.len(), 1);
    assert_eq!(
        f1_page.inspected.unwrap().first,
        WorldlineTick::from_raw(0),
        "Frontier(1) must inspect provenance entry Tick(0)"
    );

    // Export canonical BoundFloorAwardEnvelopeV1 carrying AwardSourceRefV1::TicketedReceipt
    let (bound_env, bound_bytes) = host_a
        .export_ticketed_bound_award(0, "req-a1-scene-04", award_ref)
        .expect("ticketed bound award export must succeed");
    assert_eq!(bound_env.award.winner_agent_id, "codex");
    assert_eq!(bound_env.award.lease_id, "w0-lease-3");
    assert_eq!(
        bound_env.award.source_ref.ticketed_receipt_ref(),
        Some(award_ref)
    );

    // Deliver into W_director with IngressCausalParent::TickReceipt { receipt_ref: award_ref }
    let (_obs_rec, dir_obs_ref) = host_a
        .observe_director_award_with_verified_parent(
            &bound_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )
        .expect("verified cross-worldline parent admission must succeed");

    // Advance W_director clock to due time (23,600 ms) so FocusLeaseV1 commits
    let (_time_rec, dir_time_ref) = host_a.advance_director_time_ticketed(23_600, 2).unwrap();
    assert_eq!(
        dir_time_ref.worldline_tick_after,
        WorldlineTick::from_raw(2)
    );

    // Query W_director causal_receipt_history in OldestFirst, NewestFirst, and page_size=1 cursor pagination!
    let dir_oldest = host_a
        .query_causal_receipt_history(
            dir_wl,
            WorldlineTick::from_raw(2),
            CausalReceiptHistoryDirection::OldestFirst,
            16,
            None,
        )
        .unwrap();
    assert_eq!(
        dir_oldest.completeness,
        CausalReceiptHistoryCompleteness::Established
    );
    assert_eq!(dir_oldest.entries.len(), 2);
    assert_eq!(dir_oldest.entries[0].receipt_ref, dir_obs_ref);
    assert_eq!(
        dir_oldest.entries[0].causal_parent_receipts,
        vec![award_ref],
        "W_director consumer entry must cite W_chat's exact Round 3 CausalTickReceiptRef"
    );
    assert!(dir_oldest.entries[1].causal_parent_receipts.is_empty());

    let dir_newest = host_a
        .query_causal_receipt_history(
            dir_wl,
            WorldlineTick::from_raw(2),
            CausalReceiptHistoryDirection::NewestFirst,
            16,
            None,
        )
        .unwrap();
    assert_eq!(dir_newest.entries.len(), 2);
    assert_eq!(dir_newest.entries[0].receipt_ref, dir_time_ref);
    assert_eq!(dir_newest.entries[1].receipt_ref, dir_obs_ref);

    // Cursor pagination with page_size = 1
    let p1 = host_a
        .query_causal_receipt_history(
            dir_wl,
            WorldlineTick::from_raw(2),
            CausalReceiptHistoryDirection::OldestFirst,
            1,
            None,
        )
        .unwrap();
    assert_eq!(p1.entries.len(), 1);
    assert!(p1.next_cursor.is_some());
    let p2 = host_a
        .query_causal_receipt_history(
            dir_wl,
            WorldlineTick::from_raw(2),
            CausalReceiptHistoryDirection::OldestFirst,
            1,
            p1.next_cursor,
        )
        .unwrap();
    assert_eq!(p2.entries.len(), 1);
    assert_eq!(p2.entries[0].receipt_ref, dir_time_ref);

    // Order B: advanceTime(23_600) arrives BEFORE observeAward -> freezes first, then commits focus on observeAward!
    let mut host_b = TrustedGateA1Host::boot_default_two_worlds("a1-4-order-b").unwrap();
    let (_, award_ref_b) = host_b.step_scene_04_chat_award_ticketed().unwrap();
    host_b.advance_director_time_ticketed(23_600, 1).unwrap();
    let snap_frozen = host_b.current_director_snapshot().unwrap();
    assert!(snap_frozen.focus.is_none());
    assert!(snap_frozen.obstruction.is_some());

    let (_, bytes_b) = host_b
        .export_ticketed_bound_award(0, "req-a1-scene-04", award_ref_b)
        .unwrap();
    host_b
        .observe_director_award_with_verified_parent(
            &bytes_b,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref_b,
            }],
        )
        .unwrap();
    let snap_resumed = host_b.current_director_snapshot().unwrap();
    assert!(snap_resumed.obstruction.is_none());
    assert_eq!(snap_resumed.focus.as_ref().unwrap().lease_id, "w0-lease-3");

    // Full end-to-end chain projection check:
    let chain = host_a.project_verified_causal_chain().unwrap();
    assert_eq!(chain.focus.as_ref().unwrap().winner_agent_id, "codex");
    assert_eq!(chain.resolved_bid_round_ordinal, Some(3));
    assert_eq!(chain.consecutive_bots_before, Some(1));
    assert_eq!(chain.round_bid_scores.len(), 3);
    assert!(chain.in_memory_wal_fresh_restore_verified);
}

#[test]
fn a1_5_in_memory_wal_fresh_host_recovery_and_negative_controls() {
    let report = TrustedGateA1Host::run_a1_4_to_5_self_check()
        .expect("A.1.4-A.1.5 self-check including WAL recovery and negative controls must succeed");

    assert_eq!(report["live_parent_resolution_verified"], true);
    assert_eq!(report["fresh_host_wal_recovery_verified"], true);
    assert_eq!(report["intermediate_tick_recovery_sweeps_verified"], true);
    assert_eq!(
        report["negative_controls"]["lying_payload_rejected_at_receiving_boundary"],
        true
    );
    assert_eq!(
        report["negative_controls"]["invented_parent_obstructs_causal_history"],
        true
    );
    assert_eq!(
        report["negative_controls"]["missing_submission_envelope_detected"],
        true
    );
    assert_eq!(
        report["negative_controls"]["missing_runtime_state_delta_detected"],
        true
    );
    assert_eq!(
        report["negative_controls"]["conflicting_receipt_correlation_rejected"],
        true
    );
    assert_eq!(
        report["negative_controls"]["uncommitted_tail_frames_quarantined"],
        true
    );
}
