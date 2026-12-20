//! Native Rust verification tests for `T5` (`flyingrobots/desk#130`, Gate A.1 `A.1.0–A.1.3`):
//! - Single `TrustedRuntimeHost` (`workers(1)`) with `enable_in_memory_runtime_wal()`
//! - Separate `W_chat` and `W_director` worldlines, `WarpId`s, genesis states, and writer heads
//! - Host-derived `admit_installed_contract_submission` (`pending -> staged -> applied`)
//! - Uninstalled `op_id` and wrong `IntentKind` refused fail-closed without acquiring a ticket
//! - Duplicate `IngressEnvelope` detected without blind restaging
//! - Interleaved `W_chat` and `W_director` mutations preserving complete semantic `W_chat` root parity
//!   against the chat-only ticketed control run!

use group_chat_kernel::fixtures::build_wallet_walkthrough_universe;
use group_chat_kernel::trusted_host::TrustedGateA1Host;

#[test]
fn a1_1_to_3_two_worldline_trusted_runtime_host_wal_admission_and_interleaved_isolation() {
    let report = TrustedGateA1Host::run_a1_0_to_3_self_check()
        .expect("A.1.1-A.1.3 self-check must succeed");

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
    assert_eq!(
        report["chat_award_receipt"]["pending_before_staging"],
        true
    );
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
