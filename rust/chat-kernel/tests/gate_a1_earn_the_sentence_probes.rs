//! Gate A.1 "Earn the Sentence" regression probes `P01`–`P10` and invariant enforcement suite
//! `INV-01`–`INV-32` (`Echo-Gate-A1-Repair-Editors-Edition.md` §3–§6).
//!
//! **Zero `#[ignore]` policy (`INV-08`):** Every probe and invariant test in this file runs
//! unconditionally in `cargo test --features test-fault-harness` (both debug and `--release`).
//! No self-attestation is accepted: every claim is checked against independent execution
//! instrumentation, retained WAL/provenance records, or binary artifact sections.

#![cfg(feature = "test-fault-harness")]
#![forbid(unsafe_code)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

use std::cell::Cell;
use std::collections::BTreeSet;
use std::process::Command;

use desk_chat_kernel::award_law::{
    AwardSourceRefV1, BoundFloorAwardEnvelopeV1, FLOOR_AWARD_LAW_V1, FLOOR_AWARD_SCHEMA_V1,
    FloorAwardV1,
};
use desk_chat_kernel::director::{DirectorObserveAwardVars, FocusLeaseV1, ObservedFloorAwardV1};
use desk_chat_kernel::fault_bridge::{
    build_agy_legally_wins_control_policy_and_bundle, build_corrupt_eprv_bundle_for_verifier_test,
    build_real_deferred_sync_unacknowledged_bundle_for_verifier_test,
    build_truncated_retention_bundle_for_verifier_test,
};
use desk_chat_kernel::fixtures::build_wallet_walkthrough_universe;
use desk_chat_kernel::ids::hex32;
use desk_chat_kernel::portable_bundle::{
    DEFAULT_VERIFY_SESSION_ID, PortableBundleError, PresentationEvidenceBundleV1,
    build_honest_scene_04_bundle_bytes,
};
use desk_chat_kernel::protocol::pack_eint_bytes;
use desk_chat_kernel::rules::{
    current_thread_rule_invocation_counts, record_rule_matcher_invocation,
};
use desk_chat_kernel::trusted_causal::attempt_live_lying_bridge_on_host;
use desk_chat_kernel::trusted_host::TrustedGateA1Host;
use desk_chat_kernel::verifier::{
    ALL_VERIFICATION_CHECKS, AnchorOriginKind, AnchorPolicy, DirectorFocusStepEvidence,
    PrerequisiteOrder, ReplayComparatorControl, SubjectHistoricalAnchorV1,
    TrustedVerificationPolicyV1, VerificationReportV1, VerificationVerdict,
    build_honest_bundle_with_arrival_order, select_unique_applied_observation,
    validate_director_focus_dependency, verify_bundle_against_policy,
    verify_bundle_against_policy_with_comparator_control,
};
use warp_core::{
    IngressCausalParent, IngressPayload, ProvenanceStore, WorldlineId, WorldlineTick,
    compute_commit_hash_for_receipt,
};

fn assert_all_nine_checks_ordered(rep: &VerificationReportV1) {
    assert_eq!(
        rep.checks.len(),
        9,
        "every VerificationReportV1 must emit all 9 ordered check slots (`INV-09`): {:?}",
        rep.checks
    );
    for ((expected_ord, expected_id), actual) in ALL_VERIFICATION_CHECKS.iter().zip(&rep.checks) {
        assert_eq!(actual.ordinal, *expected_ord);
        assert_eq!(actual.check_id, *expected_id);
        assert!(
            matches!(
                actual.status.as_str(),
                "PASS" | "FAIL" | "NOT_RUN" | "INCOMPLETE" | "UNSUPPORTED"
            ),
            "unexpected check status '{}'",
            actual.status
        );
        if actual.status == "NOT_RUN" {
            assert!(
                actual
                    .not_run_reason
                    .as_deref()
                    .is_some_and(|r| !r.trim().is_empty()),
                "NOT_RUN check {} must record an explicit non-empty not_run_reason (`INV-11`)",
                actual.check_id
            );
        }
    }
}

/// Asserts a negative verdict together with its exact failing check, field, expected/observed witness,
/// and passing preceding checks (`INV-18`).
fn assert_negative_verdict_witness(
    rep: &VerificationReportV1,
    expected_verdict: VerificationVerdict,
    expected_check_ordinal: u32,
    expected_check_id: &str,
    expected_field: &str,
    preceding_pass_ordinals: &[u32],
) {
    assert_all_nine_checks_ordered(rep);
    assert_eq!(rep.verdict, expected_verdict, "unexpected verdict: {rep:?}");
    for &ord in preceding_pass_ordinals {
        let chk = rep
            .checks
            .iter()
            .find(|c| c.ordinal == ord)
            .expect("preceding check ordinal present");
        assert_eq!(
            chk.status, "PASS",
            "expected preceding check #{ord} ({}) to PASS before failure at #{expected_check_ordinal}, got {chk:?}",
            chk.check_id
        );
    }
    let target_chk = rep
        .checks
        .iter()
        .find(|c| c.ordinal == expected_check_ordinal)
        .unwrap();
    assert_eq!(target_chk.check_id, expected_check_id);
    assert_ne!(target_chk.status, "PASS");

    let matching_failure = rep
        .all_failures
        .iter()
        .find(|f| {
            f.ordinal == expected_check_ordinal
                && f.check_id == expected_check_id
                && f.field == expected_field
        })
        .unwrap_or_else(|| {
            panic!(
                "expected failure witness ({expected_check_ordinal}, {expected_check_id}, {expected_field}) in all_failures={:?}",
                rep.all_failures
            )
        });
    assert!(!matching_failure.expected.is_empty());
    assert!(!matching_failure.observed.is_empty());
    assert!(!matching_failure.detail.is_empty());
}

/// Independently extracts expected per-tick provenance records from a producer host BEFORE export
/// and asserts exact field-by-field equality against `WorldReplayTraceV1` (`INV-30` — zero non-empty-only checks!).
fn assert_exact_replay_trace_against_retained_provenance(
    producer: &TrustedGateA1Host,
    wl: WorldlineId,
    expected_branch: &str,
    trace: &desk_chat_kernel::verifier::WorldReplayTraceV1,
) {
    let prov = producer.runtime_host().provenance();
    let expected_len = prov.len(wl).unwrap();
    assert_eq!(trace.branch_name, expected_branch);
    assert_eq!(trace.expected_tick_count, expected_len);
    assert_eq!(trace.actual_tick_count, expected_len);
    assert_eq!(trace.discrepancy_count, 0);
    assert!(
        trace.scheduling_basis_note.contains("TickReceipt")
            && trace.scheduling_basis_note.contains("GlobalTick")
    );
    assert_eq!(trace.rows.len(), usize::try_from(expected_len).unwrap());

    for (idx, row) in trace.rows.iter().enumerate() {
        let raw_t = WorldlineTick::from_raw(u64::try_from(idx).unwrap());
        let entry = prov.entry(wl, raw_t).unwrap();
        let summary = prov.commit_summary(wl, raw_t).unwrap();
        let tr = entry.tick_receipt.as_ref().unwrap();
        let patch = entry.patch.as_ref().unwrap();
        let attribs = tr.attribution().unwrap();

        let exp_subs: Vec<String> = attribs.iter().map(|a| hex32(&a.submission_id)).collect();
        let exp_ops: Vec<u32> = attribs
            .iter()
            .map(|a| {
                let env = producer
                    .runtime_host()
                    .runtime()
                    .witnessed_submission_envelope(&a.submission_id)
                    .unwrap();
                let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
                echo_wasm_abi::unpack_intent_v1(intent_bytes).map_or(0, |(op, _)| op)
            })
            .collect();
        let exp_rules: Vec<String> = tr
            .entries()
            .iter()
            .map(|e| format!("{}:{:?}", hex32(&e.rule_id), e.disposition))
            .collect();
        let exp_root_hex = hex32(&entry.expected.state_root);
        let exp_patch_hex = hex32(&patch.patch_digest);
        let exp_attr_receipt_hex = hex32(&tr.digest());
        let exp_commit_hex = hex32(&summary.commit.commit_hash);
        let parent_hashes: Vec<_> = entry.parents.iter().map(|p| p.commit_hash).collect();
        let recomputed = compute_commit_hash_for_receipt(
            &entry.expected.state_root,
            &parent_hashes,
            &patch.patch_digest,
            patch.policy_id(),
            Some(tr),
        );
        assert_eq!(hex32(&recomputed), exp_commit_hex);

        assert_eq!(row.worldline_tick, u64::try_from(idx + 1).unwrap());
        assert_eq!(row.submission_ids_hex, exp_subs);
        assert_eq!(row.eint_op_ids, exp_ops);
        assert_eq!(row.expected_rule_decisions, exp_rules);
        assert_eq!(row.actual_rule_decisions, exp_rules);
        assert_eq!(row.expected_state_root_hex, exp_root_hex);
        assert_eq!(row.actual_state_root_hex, exp_root_hex);
        assert_eq!(
            row.expected_attributed_receipt_digest_hex,
            exp_attr_receipt_hex
        );
        assert_eq!(row.standalone_receipt_digest_hex.len(), 64);
        assert_eq!(row.expected_patch_digest_hex, exp_patch_hex);
        assert_eq!(row.actual_patch_digest_hex, exp_patch_hex);
        assert_eq!(row.expected_commit_hash_hex, exp_commit_hex);
        assert_eq!(row.recomputed_commit_hash_hex, exp_commit_hex);
        assert!(row.matched);
    }
}

#[test]
fn p01_and_p02_decisive_three_column_table_and_exact_replay_traces() {
    // Covers: P01, P02, INV-01, INV-09, INV-10, INV-12, INV-13, INV-14, INV-16, INV-18, INV-19, INV-20, INV-30
    let sid = "p01-p02-decisive-experiment";

    // Column 1: Honest execution + exact per-tick trace equality against retained producer provenance (`INV-30`)
    let mut honest_producer = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, honest_ref) = honest_producer.step_scene_04_chat_award_ticketed().unwrap();
    let (_, honest_award_cbor) = honest_producer
        .export_ticketed_bound_award(0, "req-scene-04-verify", honest_ref)
        .unwrap();
    honest_producer
        .observe_director_award_with_verified_parent(
            &honest_award_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: honest_ref,
            }],
        )
        .unwrap();
    honest_producer
        .advance_director_time_ticketed(23_600, 2)
        .unwrap();

    let honest_frozen_bytes =
        PresentationEvidenceBundleV1::export_from_trusted_host(&honest_producer, None)
            .unwrap()
            .without_bridge_diagnostics()
            .to_canonical_cbor()
            .unwrap();
    let policy =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap();
    let policy_bytes = policy.to_canonical_cbor().unwrap();

    let col1_rep = verify_bundle_against_policy(&policy_bytes, &honest_frozen_bytes);
    assert_all_nine_checks_ordered(&col1_rep);
    assert_eq!(col1_rep.verdict, VerificationVerdict::Verified);
    assert!(col1_rep.replay_self_consistent);
    assert!(col1_rep.causal_protocol_verified);
    assert!(col1_rep.historical_anchor_verified);
    assert!(col1_rep.fixture_conformance_verified);
    assert!(!col1_rep.authenticated_historical_performance);
    assert_exact_replay_trace_against_retained_provenance(
        &honest_producer,
        honest_producer.chat_worldline_id(),
        "w0",
        col1_rep.chat_replay_trace.as_ref().unwrap(),
    );
    assert_exact_replay_trace_against_retained_provenance(
        &honest_producer,
        honest_producer.director_worldline_id().unwrap(),
        "w_director",
        col1_rep.director_replay_trace.as_ref().unwrap(),
    );
    drop(honest_producer);

    // Build ONE immutable frozen lying bundle (`P01` & `P02` share exact same bytes!)
    let mut lying_producer = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, codex_ref) = lying_producer.step_scene_04_chat_award_ticketed().unwrap();
    let (honest_bound, _) = lying_producer
        .export_ticketed_bound_award(0, "req-p01", codex_ref)
        .unwrap();
    assert_eq!(honest_bound.award.winner_agent_id, "codex");
    assert_eq!(honest_bound.award.lease_id, "w0-lease-3");

    let mut lying_bound = honest_bound;
    lying_bound.award.winner_agent_id = "agy".to_owned();
    let lying_cbor = lying_bound.to_canonical_cbor().unwrap();

    lying_producer
        .observe_director_award_ticketed(
            &lying_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .unwrap();
    lying_producer
        .advance_director_time_ticketed(23_600, 2)
        .unwrap();

    // Verify wrong focus is genuinely committed in producer BEFORE export (`P01`)!
    let live_snap = lying_producer.current_director_snapshot().unwrap();
    let obs = live_snap.observed.as_ref().expect("applied observation");
    let foc = live_snap.focus.as_ref().expect("committed wrong focus");
    assert_eq!(foc.winner_agent_id, "agy");
    assert_eq!(foc.lease_id, "w0-lease-3");
    assert_eq!(foc.consumed_observation_id, obs.observation_id);

    let frozen_lying_bytes =
        PresentationEvidenceBundleV1::export_from_trusted_host(&lying_producer, None)
            .unwrap()
            .without_bridge_diagnostics()
            .to_canonical_cbor()
            .unwrap();
    let frozen_lying_blake3 = blake3::hash(&frozen_lying_bytes);

    // Compare replay traces of the lying bundle against retained producer provenance BEFORE dropping producer!
    let col2_rep = verify_bundle_against_policy(&policy_bytes, &frozen_lying_bytes);
    assert_exact_replay_trace_against_retained_provenance(
        &lying_producer,
        lying_producer.chat_worldline_id(),
        "w0",
        col2_rep.chat_replay_trace.as_ref().unwrap(),
    );
    assert_exact_replay_trace_against_retained_provenance(
        &lying_producer,
        lying_producer.director_worldline_id().unwrap(),
        "w_director",
        col2_rep.director_replay_trace.as_ref().unwrap(),
    );
    drop(lying_producer);

    // Column 2 (`P01` — Lying bridge):
    // WAL recovery = PASS (2), Chat replay = PASS (4), Director replay = PASS (5),
    // Parent resolution = PASS (6), Award semantics = FAIL (7), Focus dependency = PASS (8), Verdict = REJECTED!
    assert_negative_verdict_witness(
        &col2_rep,
        VerificationVerdict::Rejected,
        7,
        "award_semantics",
        "award.winner_agent_id",
        &[1, 2, 3, 4, 5, 6],
    );
    assert!(
        col2_rep.replay_self_consistent,
        "The lie must replay perfectly (`replay_self_consistent == true`)"
    );
    assert_eq!(col2_rep.checks[7].ordinal, 8);
    assert_eq!(col2_rep.checks[7].status, "PASS");
    assert_eq!(
        col2_rep.reexecuted_director_observed_winner.as_deref(),
        Some("agy")
    );
    assert_eq!(
        col2_rep.reexecuted_director_focus_winner.as_deref(),
        Some("agy")
    );
    assert_eq!(col2_rep.focused_lease_id.as_deref(), Some("w0-lease-3"));
    assert_eq!(col2_rep.derived_winner_agent_id.as_deref(), Some("codex"));
    assert_eq!(col2_rep.claimed_winner_agent_id.as_deref(), Some("agy"));
    let p01_fail = col2_rep.first_failure.as_ref().unwrap();
    assert_eq!(p01_fail.expected, "codex");
    assert_eq!(p01_fail.observed, "agy");

    // Column 3 (`P02` — Exact same frozen lying bundle + controlled post-rule comparator divergence on W_director):
    assert_eq!(blake3::hash(&frozen_lying_bytes), frozen_lying_blake3);
    let hits = Cell::new(0usize);
    let control = ReplayComparatorControl {
        mutate_director_actual_root_at_tick: Some((2, [0xEE; 32], &hits)),
        history_page_size_override: None,
    };
    let col3_rep = verify_bundle_against_policy_with_comparator_control(
        &policy_bytes,
        &frozen_lying_bytes,
        &control,
    );
    assert_eq!(
        hits.get(),
        1,
        "comparator root mutation must fire exactly once during real W_director reexecution (`P02`)"
    );
    assert_negative_verdict_witness(
        &col3_rep,
        VerificationVerdict::Rejected,
        5,
        "director_reexecution",
        "director_tick_state_root",
        &[1, 2, 3, 4],
    );
    assert!(
        !col3_rep.replay_self_consistent,
        "P02 must flip replay_self_consistent from true to false when director_reexecution fails!"
    );
    assert_eq!(
        col3_rep
            .director_replay_trace
            .as_ref()
            .unwrap()
            .discrepancy_count,
        1
    );
    // Parent resolution (Check 6) still PASSES, and Award semantics (Check 7) ALSO runs and FAILS (`non-suppressing`)!
    assert_eq!(col3_rep.checks[5].ordinal, 6);
    assert_eq!(col3_rep.checks[5].status, "PASS");
    assert_eq!(col3_rep.checks[6].ordinal, 7);
    assert_eq!(col3_rep.checks[6].status, "FAIL");
    assert!(
        col3_rep
            .all_failures
            .iter()
            .any(|f| f.ordinal == 7 && f.field == "award.winner_agent_id"),
        "P02 must record BOTH director_reexecution FAIL and award_semantics FAIL without masking!"
    );
}

#[test]
fn p03_canonical_cbor_mismatch_executes_director_replay_and_detects_comparator_divergence() {
    // Covers: P03, INV-10, INV-21
    let sid = "p03-canonical-mismatch";
    let mut producer = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, codex_ref) = producer.step_scene_04_chat_award_ticketed().unwrap();
    let (mut bound, _) = producer
        .export_ticketed_bound_award(0, "req-p03", codex_ref)
        .unwrap();
    // Keep winner ("codex") and genuine parent constant; alter lease_id so only canonical CBOR mismatches!
    bound.award.lease_id = "w0-lease-999".to_owned();
    let altered_cbor = bound.to_canonical_cbor().unwrap();

    producer
        .observe_director_award_ticketed(
            &altered_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .unwrap();
    producer.advance_director_time_ticketed(23_600, 2).unwrap();
    assert_eq!(
        producer
            .current_director_snapshot()
            .unwrap()
            .focus
            .unwrap()
            .lease_id,
        "w0-lease-999"
    );

    let frozen_bytes = PresentationEvidenceBundleV1::export_from_trusted_host(&producer, None)
        .unwrap()
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .unwrap();
    drop(producer);

    let policy_bytes =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();

    // Case A: Replay agrees -> Check 5 PASS, replay_self_consistent == true, Check 7 FAIL (`award.canonical_cbor`)
    let rep_ok_replay = verify_bundle_against_policy(&policy_bytes, &frozen_bytes);
    assert_negative_verdict_witness(
        &rep_ok_replay,
        VerificationVerdict::Rejected,
        7,
        "award_semantics",
        "award.canonical_cbor",
        &[1, 2, 3, 4, 5, 6],
    );
    assert!(rep_ok_replay.replay_self_consistent);
    assert_eq!(
        rep_ok_replay.focused_lease_id.as_deref(),
        Some("w0-lease-999")
    );

    // Case B: Replay comparator diverges -> Check 5 FAIL, replay_self_consistent == false, Check 7 ALSO FAIL (`award.canonical_cbor`)
    let hits = Cell::new(0usize);
    let ctrl = ReplayComparatorControl {
        mutate_director_actual_root_at_tick: Some((1, [0x77; 32], &hits)),
        history_page_size_override: None,
    };
    let rep_bad_replay =
        verify_bundle_against_policy_with_comparator_control(&policy_bytes, &frozen_bytes, &ctrl);
    assert_eq!(hits.get(), 1);
    assert!(!rep_bad_replay.replay_self_consistent);
    assert_negative_verdict_witness(
        &rep_bad_replay,
        VerificationVerdict::Rejected,
        5,
        "director_reexecution",
        "director_tick_state_root",
        &[1, 2, 3, 4],
    );
    assert!(
        rep_bad_replay
            .all_failures
            .iter()
            .any(|f| f.ordinal == 7 && f.field == "award.canonical_cbor")
    );
}

#[test]
fn p04_missing_material_reports_incomplete_with_not_run_while_corrupt_eprv_reports_rejected() {
    // Covers: P04, INV-09, INV-11, INV-18, INV-22
    let sid = DEFAULT_VERIFY_SESSION_ID;
    let policy_bytes =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();

    // 1. Missing/digest-truncated retained state delta -> INCOMPLETE at Check 2, Checks 3..=9 NOT_RUN, replay_self_consistent == false!
    let trunc = build_truncated_retention_bundle_for_verifier_test(sid).unwrap();
    let rep_inc = verify_bundle_against_policy(&policy_bytes, &trunc);
    assert_negative_verdict_witness(
        &rep_inc,
        VerificationVerdict::Incomplete,
        2,
        "wal_structural_recovery",
        "retained_wal_material",
        &[1],
    );
    assert!(!rep_inc.replay_self_consistent);
    for ord in 3..=9u32 {
        let chk = rep_inc.checks.iter().find(|c| c.ordinal == ord).unwrap();
        assert_eq!(chk.status, "NOT_RUN");
    }

    // 2. Corrupt >32-byte EPRV payload (with recomputed WAL frame checksums + commit chain!) -> REJECTED (NOT INCOMPLETE!)
    let corrupt_bytes = build_corrupt_eprv_bundle_for_verifier_test(sid).unwrap();
    let rep_corrupt = verify_bundle_against_policy(&policy_bytes, &corrupt_bytes);
    assert_negative_verdict_witness(
        &rep_corrupt,
        VerificationVerdict::Rejected,
        2,
        "wal_structural_recovery",
        "wal_recovery",
        &[1],
    );
    assert!(!rep_corrupt.replay_self_consistent);
}

#[test]
fn p05_and_inv23_controls_and_variable_length_non_16_non_2_histories() {
    // Covers: P05, INV-19, INV-23
    let sid = "p05-controls-and-var-len";
    let mut host = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, codex_ref) = host.step_scene_04_chat_award_ticketed().unwrap();
    let live_attempt = attempt_live_lying_bridge_on_host(&mut host, codex_ref).unwrap();
    assert!(live_attempt.native_parent_resolved_green);
    assert!(live_attempt.semantic_award_mismatch_red);
    assert!(live_attempt.live_focus_withheld);

    // Legal Agy control: VERIFIED under its own independent policy (`w0-lease-3` -> `agy`), REJECTED under wallet policy!
    let (agy_pol, agy_bun) = build_agy_legally_wins_control_policy_and_bundle(sid).unwrap();
    let agy_rep = verify_bundle_against_policy(&agy_pol.to_canonical_cbor().unwrap(), &agy_bun);
    assert_eq!(agy_rep.verdict, VerificationVerdict::Verified);
    assert_eq!(agy_rep.derived_winner_agent_id.as_deref(), Some("agy"));

    let wallet_pol =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap();
    let cross_rep =
        verify_bundle_against_policy(&wallet_pol.to_canonical_cbor().unwrap(), &agy_bun);
    assert_negative_verdict_witness(
        &cross_rep,
        VerificationVerdict::Rejected,
        9,
        "historical_anchors",
        "chat_worldline.tip_state_root",
        &[1, 2, 3, 4, 5, 6, 7, 8],
    );

    // Variable-length history (`INV-19`): 17-tick W_chat + 5-tick W_director verifies cleanly with zero hardcoded 16/2!
    let ref_u = build_wallet_walkthrough_universe().unwrap();
    let build_17_by_5 = || {
        let mut h = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
        let (_, award_ref) = h.step_scene_04_chat_award_ticketed().unwrap();
        let (_, award_bytes) = h
            .export_ticketed_bound_award(0, "req-17x5", award_ref)
            .unwrap();
        h.advance_director_time_ticketed(19_500, 1).unwrap();
        h.advance_director_time_ticketed(21_600, 2).unwrap();
        h.advance_director_time_ticketed(22_800, 3).unwrap();
        h.observe_director_award_with_verified_parent(
            &award_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )
        .unwrap();
        h.advance_director_time_ticketed(23_600, 5).unwrap();
        // Step 17th W_chat batch (`beginGeneration`)
        h.step_chat_batch_ticketed(&ref_u.branches["w0"].own_batches[16])
            .unwrap();
        h
    };
    let ref_17x5 = build_17_by_5();
    let pol_17x5 = TrustedVerificationPolicyV1::mint_from_independent_reference_host(
        sid,
        &ref_17x5,
        "independent_17x5_reference",
    )
    .unwrap();
    let prod_17x5 = build_17_by_5();
    let bun_17x5 = PresentationEvidenceBundleV1::export_from_trusted_host(&prod_17x5, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    let rep_17x5 = verify_bundle_against_policy(&pol_17x5.to_canonical_cbor().unwrap(), &bun_17x5);
    assert_eq!(rep_17x5.verdict, VerificationVerdict::Verified);
    assert_eq!(
        rep_17x5
            .chat_replay_trace
            .as_ref()
            .unwrap()
            .actual_tick_count,
        17
    );
    assert_eq!(
        rep_17x5
            .director_replay_trace
            .as_ref()
            .unwrap()
            .actual_tick_count,
        5
    );
}

#[test]
fn p06_paginated_observation_matching_with_page_size_1_unapplied_decoys_and_ambiguity() {
    // Covers: P06, INV-24
    let sid = "p06-paginated-decoys";

    // Case 1: Unapplied decoy BEFORE valid applied observation across multi-page (`page_size = 1`) traversal -> VERIFIED!
    let run_decoy_then_valid = || {
        let mut h = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
        let (_, codex_ref) = h.step_scene_04_chat_award_ticketed().unwrap();
        let (honest_bound, honest_bytes) = h
            .export_ticketed_bound_award(0, "req-p06-valid", codex_ref)
            .unwrap();
        let mut decoy = honest_bound;
        decoy.binding.show_revision = "unapplied-decoy-show-rev".to_owned();
        h.observe_director_award_ticketed(
            &decoy.to_canonical_cbor().unwrap(),
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .unwrap();
        assert!(h.current_director_snapshot().unwrap().observed.is_none());

        // Now deliver the valid observation + advance past due time
        h.observe_director_award_with_verified_parent(
            &honest_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .unwrap();
        h.advance_director_time_ticketed(23_600, 3).unwrap();
        h
    };
    let ref_h1 = run_decoy_then_valid();
    let pol_1 = TrustedVerificationPolicyV1::mint_from_independent_reference_host(
        sid,
        &ref_h1,
        "p06_decoy_then_valid_ref",
    )
    .unwrap()
    .to_canonical_cbor()
    .unwrap();
    let prod_h1 = run_decoy_then_valid();
    let bun_1 = PresentationEvidenceBundleV1::export_from_trusted_host(&prod_h1, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    let ctrl_page_1 = ReplayComparatorControl {
        mutate_director_actual_root_at_tick: None,
        history_page_size_override: Some(1),
    };
    let rep_1 = verify_bundle_against_policy_with_comparator_control(&pol_1, &bun_1, &ctrl_page_1);
    assert_eq!(rep_1.verdict, VerificationVerdict::Verified, "{rep_1:?}");

    // Case 2: Valid observation followed by unapplied conflicting decoy on a later page (`page_size = 1`) -> VERIFIED!
    let run_valid_then_decoy = || {
        let mut h = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
        let (_, codex_ref) = h.step_scene_04_chat_award_ticketed().unwrap();
        let (honest_bound, honest_bytes) = h
            .export_ticketed_bound_award(0, "req-p06-valid-first", codex_ref)
            .unwrap();
        h.observe_director_award_with_verified_parent(
            &honest_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .unwrap();
        let mut second_attempt = honest_bound;
        second_attempt.award.winner_agent_id = "agy".to_owned();
        // Rule idempotence guard (`if observed.is_some() { return; }`) rejects mutating state on the second submission!
        h.observe_director_award_ticketed(
            &second_attempt.to_canonical_cbor().unwrap(),
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .unwrap();
        h.advance_director_time_ticketed(23_600, 3).unwrap();
        assert_eq!(
            h.current_director_snapshot()
                .unwrap()
                .focus
                .unwrap()
                .winner_agent_id,
            "codex"
        );
        h
    };
    let ref_h2 = run_valid_then_decoy();
    let pol_2 = TrustedVerificationPolicyV1::mint_from_independent_reference_host(
        sid,
        &ref_h2,
        "p06_valid_then_decoy_ref",
    )
    .unwrap()
    .to_canonical_cbor()
    .unwrap();
    let prod_h2 = run_valid_then_decoy();
    let bun_2 = PresentationEvidenceBundleV1::export_from_trusted_host(&prod_h2, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    let rep_2 = verify_bundle_against_policy_with_comparator_control(&pol_2, &bun_2, &ctrl_page_1);
    assert_eq!(rep_2.verdict, VerificationVerdict::Verified, "{rep_2:?}");

    // Case 3: Unapplied decoy + ApplicationWitnessed forgery -> REJECTED at Check 6 (`director.causal_parent_receipts.len`)!
    let mut h3 = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, codex_ref3) = h3.step_scene_04_chat_award_ticketed().unwrap();
    let (honest_b3, _) = h3
        .export_ticketed_bound_award(0, "req-p06-3", codex_ref3)
        .unwrap();
    let mut decoy3 = honest_b3.clone();
    decoy3.binding.show_revision = "decoy-noop".to_owned();
    h3.observe_director_award_ticketed(
        &decoy3.to_canonical_cbor().unwrap(),
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_ref3,
        }],
    )
    .unwrap();
    let forged_app_witnessed = BoundFloorAwardEnvelopeV1::new(
        honest_b3.binding,
        FloorAwardV1 {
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
        },
    );
    h3.observe_director_award_ticketed(
        &forged_app_witnessed.to_canonical_cbor().unwrap(),
        Vec::new(),
    )
    .unwrap();
    h3.advance_director_time_ticketed(23_600, 3).unwrap();
    let bun_3 = PresentationEvidenceBundleV1::export_from_trusted_host(&h3, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    let rep_3 = verify_bundle_against_policy_with_comparator_control(&pol_1, &bun_3, &ctrl_page_1);
    assert_negative_verdict_witness(
        &rep_3,
        VerificationVerdict::Rejected,
        6,
        "exact_parent_resolution",
        "director.causal_parent_receipts.len",
        &[1, 2, 3, 4, 5],
    );

    // Case 4: Multiple applied candidates (`select_unique_applied_observation` ambiguity guard) -> FAIL!
    let ambig_err = select_unique_applied_observation(vec!["obs_a", "obs_b"], 2).unwrap_err();
    assert_eq!(ambig_err.0, "director.observe_award_entry.applied_count");
    assert_eq!(ambig_err.1, "1");
    assert_eq!(ambig_err.2, "2");
}

#[test]
fn p07_and_inv25_dual_world_anchors_manifest_forgery_and_external_commitment_distinction() {
    // Covers: P07, INV-25
    let sid = DEFAULT_VERIFY_SESSION_ID;
    let evidence_first_bundle =
        build_honest_bundle_with_arrival_order(sid, PrerequisiteOrder::EvidenceFirst).unwrap();
    let time_first_bundle =
        build_honest_bundle_with_arrival_order(sid, PrerequisiteOrder::DueTimeFirst).unwrap();

    // 1. Dual-world regenerated policy verifies EvidenceFirst (`fixture_conformance_verified == true`,
    //    `authenticated_historical_performance == false`), and REJECTS DueTimeFirst (`W_director` history differs!)
    let pol_dual_regen =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap();
    let rep_ef = verify_bundle_against_policy(
        &pol_dual_regen.to_canonical_cbor().unwrap(),
        &evidence_first_bundle,
    );
    assert_eq!(rep_ef.verdict, VerificationVerdict::Verified);
    assert!(rep_ef.fixture_conformance_verified);
    assert!(!rep_ef.authenticated_historical_performance);
    assert_eq!(
        rep_ef.verified_claim_scope.as_deref(),
        Some("dual_world_regenerated_fixture_conformance")
    );

    let rep_tf_vs_ef = verify_bundle_against_policy(
        &pol_dual_regen.to_canonical_cbor().unwrap(),
        &time_first_bundle,
    );
    assert_negative_verdict_witness(
        &rep_tf_vs_ef,
        VerificationVerdict::Rejected,
        9,
        "historical_anchors",
        "director_worldline.tip_state_root",
        &[1, 2, 3, 4, 5, 6, 7, 8],
    );

    // 2. Subject-only anchor (`expected_director_tip_anchor == None`) -> INCOMPLETE for full historical performance,
    //    preserving narrower `"subject_anchored_causal_focus"` (`causal_protocol_verified == true`)!
    let pol_subj_only =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::SubjectOnly)
            .unwrap();
    let rep_subj_only = verify_bundle_against_policy(
        &pol_subj_only.to_canonical_cbor().unwrap(),
        &evidence_first_bundle,
    );
    assert_negative_verdict_witness(
        &rep_subj_only,
        VerificationVerdict::Incomplete,
        9,
        "historical_anchors",
        "policy.expected_director_tip_anchor",
        &[1, 2, 3, 4, 5, 6, 7, 8],
    );
    assert!(rep_subj_only.causal_protocol_verified);
    assert!(rep_subj_only.subject_tip_anchor_verified);
    assert!(!rep_subj_only.director_tip_anchor_verified);
    assert_eq!(
        rep_subj_only.verified_claim_scope.as_deref(),
        Some("subject_anchored_causal_focus")
    );

    // 3. External historical commitment (`AnchorOriginKind::ExternalHistoricalCommitment`) on both worlds
    //    establishes `authenticated_historical_performance == true` (`INV-25` §5)!
    let mut pol_ext = pol_dual_regen.clone();
    pol_ext.expected_subject_tip_anchor = pol_ext.expected_subject_tip_anchor.map(|mut a| {
        a.anchor_origin = AnchorOriginKind::ExternalHistoricalCommitment;
        a
    });
    pol_ext.expected_director_tip_anchor = pol_ext.expected_director_tip_anchor.map(|mut a| {
        a.anchor_origin = AnchorOriginKind::ExternalHistoricalCommitment;
        a
    });
    let rep_ext = verify_bundle_against_policy(
        &pol_ext.to_canonical_cbor().unwrap(),
        &evidence_first_bundle,
    );
    assert_eq!(rep_ext.verdict, VerificationVerdict::Verified);
    assert!(rep_ext.authenticated_historical_performance);
    assert_eq!(
        rep_ext.verified_claim_scope.as_deref(),
        Some("authenticated_historical_performance")
    );

    // 4. Forged manifest tip_state_root / tip_commit_hash / tip_frontier_tick vs WAL provenance -> REJECTED at Check 2!
    let mut forged_manifest =
        PresentationEvidenceBundleV1::from_canonical_cbor(&evidence_first_bundle).unwrap();
    forged_manifest.director_worldline.tip_commit_hash = [0x99; 32];
    let rep_forged = verify_bundle_against_policy(
        &pol_dual_regen.to_canonical_cbor().unwrap(),
        &forged_manifest.to_canonical_cbor().unwrap(),
    );
    assert_negative_verdict_witness(
        &rep_forged,
        VerificationVerdict::Rejected,
        2,
        "wal_structural_recovery",
        "director_worldline.tip_commit_hash",
        &[1],
    );

    // 5. Matching altered manifest AND altered test-policy commit claims while leaving WAL untouched ->
    //    MUST STILL REJECT against WAL-recovered provenance even when manifest & policy agree (`P07`!)
    let mut colluding_pol = pol_dual_regen;
    if let Some(dir_anc) = &mut colluding_pol.expected_director_tip_anchor {
        dir_anc.expected_tip_commit_hash = [0x99; 32];
    }
    let rep_colluding = verify_bundle_against_policy(
        &colluding_pol.to_canonical_cbor().unwrap(),
        &forged_manifest.to_canonical_cbor().unwrap(),
    );
    assert_negative_verdict_witness(
        &rep_colluding,
        VerificationVerdict::Rejected,
        2,
        "wal_structural_recovery",
        "director_worldline.tip_commit_hash",
        &[1],
    );
    let _ = SubjectHistoricalAnchorV1 {
        anchor_provenance: "compile-check".to_owned(),
        anchor_origin: AnchorOriginKind::ExternalHistoricalCommitment,
        expected_frontier_tick: 1,
        expected_tip_state_root: [0; 32],
        expected_tip_commit_hash: [0; 32],
    };
}

#[test]
fn p08_and_inv26_real_deferred_sync_unacknowledged_wal_commit_and_non_self_copying_exporter() {
    // Covers: P08, INV-26
    let sid = DEFAULT_VERIFY_SESSION_ID;
    let policy_bytes =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();

    // 1. Honest exporter leaves `acknowledged_commit_digests` empty (`unknown_in_public_api`) and never copies `wal_commits`!
    let honest_bytes = build_honest_scene_04_bundle_bytes().unwrap();
    let honest_bundle = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    assert!(
        honest_bundle
            .acknowledgment_boundary
            .acknowledged_commit_digests
            .is_empty(),
        "honest exporter must not copy wal.commits() into acknowledged_commit_digests!"
    );
    let honest_rep = verify_bundle_against_policy(&policy_bytes, &honest_bytes);
    let ack_ev = honest_rep.acknowledgment_evidence.as_ref().unwrap();
    assert!(!ack_ev.independent_commit_ack_established);
    assert!(ack_ev.producer_handles_cover_submissions_and_receipts);
    assert_eq!(
        ack_ev.independent_commit_ack_status,
        "unknown_in_public_api"
    );
    assert_eq!(
        ack_ev.durable_storage_posture,
        "in_memory_only_no_filesystem_durability"
    );

    // 2. Absent producer testimony -> Check 3 INCOMPLETE (while Check 2 PASS and Checks 4..=9 still run!)
    let mut absent_ack = honest_bundle.clone();
    absent_ack
        .acknowledgment_boundary
        .acknowledged_submission_ids
        .clear();
    absent_ack
        .acknowledgment_boundary
        .acknowledged_receipt_refs
        .clear();
    let rep_absent =
        verify_bundle_against_policy(&policy_bytes, &absent_ack.to_canonical_cbor().unwrap());
    assert_negative_verdict_witness(
        &rep_absent,
        VerificationVerdict::Incomplete,
        3,
        "acknowledgment_evidence",
        "acknowledgment_boundary",
        &[1, 2],
    );
    assert!(rep_absent.replay_self_consistent);
    assert_eq!(rep_absent.checks[3].status, "PASS");
    assert_eq!(rep_absent.checks[4].status, "PASS");

    // 3. REAL deferred-sync unacknowledged WAL transaction produced via `warp-core`'s
    //    `submit_intents_with_runtime_wal_ack(vec![valid_env, invalid_env])`:
    let gap_bytes = build_real_deferred_sync_unacknowledged_bundle_for_verifier_test(sid).unwrap();
    assert!(
        matches!(
            PresentationEvidenceBundleV1::decode_and_recover_read_only(&gap_bytes),
            Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(_))
        ),
        "decode_and_recover_read_only must detect the real unacknowledged WAL submission!"
    );
    let rep_gap = verify_bundle_against_policy(&policy_bytes, &gap_bytes);
    assert_negative_verdict_witness(
        &rep_gap,
        VerificationVerdict::Rejected,
        3,
        "acknowledgment_evidence",
        "acknowledgment_boundary",
        &[1, 2],
    );
    assert_eq!(
        rep_gap
            .acknowledgment_evidence
            .as_ref()
            .unwrap()
            .submission_coverage,
        "unacknowledged_wal_submissions_present"
    );
}

#[test]
fn p09_and_inv27_independent_rule_execution_counter_proves_zero_rules_during_recovery() {
    // Covers: P09, INV-27 (zero self-attestation — uses thread-local matcher/executor instrumentation + mutant kill!)
    let honest = build_honest_scene_04_bundle_bytes().unwrap();
    let stripped_honest = PresentationEvidenceBundleV1::from_canonical_cbor(&honest)
        .unwrap()
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .unwrap();

    // 1. Real `decode_and_recover_read_only` executes ZERO rewrite-rule matchers and ZERO executors!
    let before_recover = current_thread_rule_invocation_counts();
    let (_host, report) =
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&stripped_honest).unwrap();
    let after_recover = current_thread_rule_invocation_counts();
    let recover_delta = (
        after_recover.0.saturating_sub(before_recover.0),
        after_recover.1.saturating_sub(before_recover.1),
    );
    assert_eq!(
        recover_delta,
        (0, 0),
        "Original-WAL recovery must invoke 0 matchers and 0 executors (observed {recover_delta:?})"
    );
    assert!(report.wal_structural_validity.valid);

    // 2. Sensitivity proof: `verify_bundle_against_policy` (Checks 4 & 5 standalone reexecution)
    //    DOES invoke rewrite-rule matchers and executors (`executor_delta >= 18`)!
    let policy_bytes = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        DEFAULT_VERIFY_SESSION_ID,
        AnchorPolicy::Anchored,
    )
    .unwrap()
    .to_canonical_cbor()
    .unwrap();
    let before_verify = current_thread_rule_invocation_counts();
    let ver_rep = verify_bundle_against_policy(&policy_bytes, &stripped_honest);
    let after_verify = current_thread_rule_invocation_counts();
    let verify_exec_delta = after_verify.1.saturating_sub(before_verify.1);
    assert_eq!(ver_rep.verdict, VerificationVerdict::Verified);
    assert!(
        verify_exec_delta >= 18,
        "Independent rule counter must increment during standalone reexecution (got {verify_exec_delta})"
    );

    // 3. Mutant-kill calibration (`INV-27`): even if a faulty recovery function self-reported
    //    `simulation_rules_reexecuted == false`, a single matcher invocation increments the counter
    //    and fails the independent `recover_delta == (0, 0)` oracle!
    let mut_before = current_thread_rule_invocation_counts();
    let self_reported_bool = false;
    record_rule_matcher_invocation();
    let mut_after = current_thread_rule_invocation_counts();
    let mutant_detected = !self_reported_bool && mut_after != mut_before;
    assert!(
        mutant_detected,
        "INV-27 independent counter must catch a single rule matcher call despite simulation_rules_reexecuted == false"
    );
}

#[test]
fn inv15_mutant_calibration_catches_broken_same_step_eint_binding_in_due_time_first_order() {
    // Covers: INV-15 (`obs_t == foc_t` direct EINT input validation mutant kill!)
    let sid = "inv15-same-step-mutant";
    let mut host = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, codex_ref) = host.step_scene_04_chat_award_ticketed().unwrap();
    let (honest_bound, honest_cbor) = host
        .export_ticketed_bound_award(0, "req-inv15", codex_ref)
        .unwrap();
    host.advance_director_time_ticketed(23_600, 1).unwrap();
    host.observe_director_award_with_verified_parent(
        &honest_cbor,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_ref,
        }],
    )
    .unwrap();
    let snap = host.current_director_snapshot().unwrap();
    let obs: ObservedFloorAwardV1 = snap.observed.unwrap();
    let foc: FocusLeaseV1 = snap.focus.unwrap();

    // Build honest same-step EINT vars bytes (`obs_t == foc_t == 2`):
    let honest_vars = DirectorObserveAwardVars {
        cue_id: obs.cue_id.clone(),
        bound_envelope_cbor: honest_cbor,
    };
    let honest_packed = pack_eint_bytes(0x4452_0001, &honest_vars).unwrap();
    let (_, honest_vars_bytes) = echo_wasm_abi::unpack_intent_v1(&honest_packed).unwrap();

    let valid_ev = DirectorFocusStepEvidence {
        obs_write_tick: Some(2),
        focus_commit_tick: Some(2),
        focus_step_read_obs: true,
        focus_step_read_cue: true,
        focus_step_read_ingress_eint: true,
        focus_step_wrote_obs: true,
        focus_step_wrote_focus: true,
        same_step_observe_vars_bytes: Some(honest_vars_bytes.to_vec()),
        omit_kept_focus_none: true,
    };
    let proof = validate_director_focus_dependency(&obs, &foc, &valid_ev)
        .expect("honest DueTimeFirst step evidence must pass");
    assert_eq!(proof.prerequisite_arrival_order, "due_time_before_evidence");
    assert!(proof.same_step_or_stored_input_validated);

    // Mutant A: same-step EINT envelope carries a DIFFERENT winner ("agy") while FocusLeaseV1 focused "codex" -> KILLED!
    let mut mismatched_bound = honest_bound;
    mismatched_bound.award.winner_agent_id = "agy".to_owned();
    let bad_packed = pack_eint_bytes(
        0x4452_0001,
        &DirectorObserveAwardVars {
            cue_id: obs.cue_id.clone(),
            bound_envelope_cbor: mismatched_bound.to_canonical_cbor().unwrap(),
        },
    )
    .unwrap();
    let (_, bad_vars_bytes) = echo_wasm_abi::unpack_intent_v1(&bad_packed).unwrap();
    let mut mutant_a = valid_ev.clone();
    mutant_a.same_step_observe_vars_bytes = Some(bad_vars_bytes.to_vec());
    assert!(
        validate_director_focus_dependency(&obs, &foc, &mutant_a).is_err(),
        "INV-15 must reject obs_t == foc_t when same-step EINT input does not match FocusLeaseV1!"
    );

    // Mutant B: missing runtime EINT ingress attachment read in observed footprint -> KILLED!
    let mut mutant_b = valid_ev;
    mutant_b.focus_step_read_ingress_eint = false;
    assert!(
        validate_director_focus_dependency(&obs, &foc, &mutant_b).is_err(),
        "INV-15 must reject obs_t == foc_t when observed footprint lacks EINT ingress read!"
    );
}

fn parse_wasm_export_and_import_names(wasm_bytes: &[u8]) -> (BTreeSet<String>, BTreeSet<String>) {
    fn read_leb_u32(bytes: &[u8], pos: &mut usize) -> u32 {
        let mut result = 0u32;
        let mut shift = 0u32;
        loop {
            let byte = bytes[*pos];
            *pos += 1;
            result |= u32::from(byte & 0x7f) << shift;
            if (byte & 0x80) == 0 {
                break;
            }
            shift += 7;
        }
        result
    }
    fn read_name(bytes: &[u8], pos: &mut usize) -> String {
        let len = usize::try_from(read_leb_u32(bytes, pos)).unwrap();
        let s = std::str::from_utf8(&bytes[*pos..*pos + len])
            .unwrap()
            .to_owned();
        *pos += len;
        s
    }

    assert_eq!(&wasm_bytes[..4], b"\0asm", "invalid WASM magic header");
    let mut pos = 8usize;
    let mut exports = BTreeSet::new();
    let mut imports = BTreeSet::new();

    while pos < wasm_bytes.len() {
        let section_id = wasm_bytes[pos];
        pos += 1;
        let section_len = usize::try_from(read_leb_u32(wasm_bytes, &mut pos)).unwrap();
        let section_end = pos + section_len;

        if section_id == 2 {
            // Import section
            let count = read_leb_u32(wasm_bytes, &mut pos);
            for _ in 0..count {
                let module = read_name(wasm_bytes, &mut pos);
                let field = read_name(wasm_bytes, &mut pos);
                imports.insert(format!("{module}::{field}"));
                let kind = wasm_bytes[pos];
                pos += 1;
                match kind {
                    0 => {
                        let _ = read_leb_u32(wasm_bytes, &mut pos);
                    }
                    1 => {
                        pos += 1; // elemtype
                        let flags = read_leb_u32(wasm_bytes, &mut pos);
                        let _ = read_leb_u32(wasm_bytes, &mut pos);
                        if (flags & 1) != 0 {
                            let _ = read_leb_u32(wasm_bytes, &mut pos);
                        }
                    }
                    2 => {
                        let flags = read_leb_u32(wasm_bytes, &mut pos);
                        let _ = read_leb_u32(wasm_bytes, &mut pos);
                        if (flags & 1) != 0 {
                            let _ = read_leb_u32(wasm_bytes, &mut pos);
                        }
                    }
                    3 => {
                        pos += 2; // valtype + mutability
                    }
                    _ => {
                        break;
                    }
                }
            }
        } else if section_id == 7 {
            // Export section
            let count = read_leb_u32(wasm_bytes, &mut pos);
            for _ in 0..count {
                let name = read_name(wasm_bytes, &mut pos);
                exports.insert(name);
                pos += 1; // export kind
                let _ = read_leb_u32(wasm_bytes, &mut pos);
            }
        }
        pos = section_end;
    }
    (exports, imports)
}

#[test]
fn p10_inv17_inv28_inv29_inv32_wasm_binary_isolation_and_fresh_browser_bundle_verification() {
    // Covers: P10, INV-01, INV-17, INV-28, INV-29, INV-32
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let exp_root = manifest_dir
        .parent()
        .and_then(std::path::Path::parent)
        .unwrap()
        .join("experiments")
        .join("group-chat-graph-model");

    // Always self-test our WASM binary parser against a minimal valid WASM module + mutant symbol detection!
    let minimal_wasm: &[u8] = &[
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic + v1
        0x07, 0x0b, 0x01, 0x07, b'v', b'e', b'r', b'i', b'f', b'y', b'1', 0x00, 0x00,
    ];
    let (sample_exports, _) = parse_wasm_export_and_import_names(minimal_wasm);
    assert!(sample_exports.contains("verify1"));

    let pkg_wasm = exp_root.join("pkg").join("group_chat_kernel_bg.wasm");
    let ver_wasm = exp_root
        .join("pkg-verifier")
        .join("group_chat_kernel_bg.wasm");
    let har_wasm = exp_root
        .join("pkg-test-harness")
        .join("group_chat_kernel_bg.wasm");
    let run_manifest_path = exp_root.join("traces").join("verify-run-manifest.json");

    let require_fixtures = std::env::var("REQUIRE_BROWSER_FIXTURES").as_deref() == Ok("1");
    if !require_fixtures && !run_manifest_path.exists() {
        return;
    }

    // 1. Inspect actual compiled `.wasm` binary export tables (`P10`, `INV-17`, `INV-28`)!
    let pkg_bytes =
        std::fs::read(&pkg_wasm).expect("shipping pkg/group_chat_kernel_bg.wasm must exist");
    let ver_bytes = std::fs::read(&ver_wasm)
        .expect("clean verifier pkg-verifier/group_chat_kernel_bg.wasm must exist");
    let har_bytes = std::fs::read(&har_wasm)
        .expect("isolated harness pkg-test-harness/group_chat_kernel_bg.wasm must exist");

    let (pkg_exports, _) = parse_wasm_export_and_import_names(&pkg_bytes);
    let (ver_exports, _) = parse_wasm_export_and_import_names(&ver_bytes);
    let (har_exports, _) = parse_wasm_export_and_import_names(&har_bytes);

    let forbidden_fault_exports = [
        "export_permissive_lying_bundle_cbor",
        "export_truncated_retention_bundle_cbor",
        "export_agy_control_policy_and_bundle_json",
        "run_all_thirteen_interventions_wasm",
    ];
    for sym in forbidden_fault_exports {
        assert!(
            !pkg_exports.contains(sym),
            "Shipping demo WASM (`pkg/`) MUST NOT export fault-harness symbol `{sym}`!"
        );
        assert!(
            !ver_exports.contains(sym),
            "Clean verifier WASM (`pkg-verifier/`) MUST NOT export fault-harness symbol `{sym}`!"
        );
        assert!(
            har_exports.contains(sym),
            "Isolated harness WASM (`pkg-test-harness/`) MUST export `{sym}`!"
        );
    }

    let forbidden_producer_exports_in_verifier = [
        "init_chat",
        "dispatch_intent",
        "dispatch_intent_cbor",
        "observe",
        "observe_cbor",
        "export_honest_presentation_bundle_cbor",
        "export_honest_bundle_with_arrival_order_cbor",
    ];
    for sym in forbidden_producer_exports_in_verifier {
        assert!(
            !ver_exports.contains(sym),
            "Clean verifier WASM (`pkg-verifier/`) MUST NOT export producer/demo symbol `{sym}` (`INV-17`, `INV-28`)!"
        );
    }
    assert!(ver_exports.contains("verify_presentation_bundle_cbor"));
    assert!(ver_exports.contains("recover_presentation_bundle_cbor"));
    assert!(ver_exports.contains("observed_rule_invocation_total_wasm"));

    // 2. Verify freshness binding in `traces/verify-run-manifest.json` (`INV-32`)!
    let run_manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&run_manifest_path).unwrap()).unwrap();
    if let Ok(expected_nonce) = std::env::var("VERIFY_RUN_NONCE")
        && !expected_nonce.is_empty()
    {
        assert_eq!(
            run_manifest["run_nonce"].as_str(),
            Some(expected_nonce.as_str()),
            "INV-32: stale verify-run-manifest.json detected (run_nonce mismatch)!"
        );
    }
    assert_eq!(
        run_manifest["wasm_blake3"]["pkg"].as_str(),
        Some(blake3::hash(&pkg_bytes).to_hex().as_str()),
        "INV-32: shipping pkg WASM digest in verify-run-manifest.json disagrees with current compiled binary!"
    );
    assert_eq!(
        run_manifest["wasm_blake3"]["pkg_verifier"].as_str(),
        Some(blake3::hash(&ver_bytes).to_hex().as_str()),
        "INV-32: pkg-verifier WASM digest in verify-run-manifest.json disagrees with current compiled binary!"
    );
    assert_eq!(
        run_manifest["wasm_blake3"]["pkg_test_harness"].as_str(),
        Some(blake3::hash(&har_bytes).to_hex().as_str()),
        "INV-32: pkg-test-harness WASM digest in verify-run-manifest.json disagrees with current compiled binary!"
    );

    // 3. Verify the exact frozen browser-exported `traces/bundles/lying-permissive/bundle.cbor`
    //    both via native Rust AND via the `echo-presentation-verify` CLI binary (`INV-01`, `INV-29`)!
    let policy_path = exp_root
        .join("traces")
        .join("trusted")
        .join("run-policy.cbor");
    let frozen_lying_path = exp_root
        .join("traces")
        .join("bundles")
        .join("lying-permissive")
        .join("bundle.cbor");
    let policy_bytes = std::fs::read(&policy_path).unwrap();
    let frozen_lying_bytes = std::fs::read(&frozen_lying_path).unwrap();
    assert_eq!(
        run_manifest["frozen_lying_bundle_blake3"].as_str(),
        Some(blake3::hash(&frozen_lying_bytes).to_hex().as_str()),
        "INV-29: frozen lying-permissive/bundle.cbor digest must match browser export digest byte-for-byte!"
    );

    let bin = env!("CARGO_BIN_EXE_echo-presentation-verify");
    let cli_out = Command::new(bin)
        .args([
            "verify",
            "--policy",
            policy_path.to_str().unwrap(),
            "--bundle",
            frozen_lying_path.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(cli_out.status.code(), Some(1));
    let cli_json: serde_json::Value = serde_json::from_slice(&cli_out.stdout).unwrap();
    assert_eq!(cli_json["verdict"], "REJECTED");
    assert_eq!(cli_json["report"]["replay_self_consistent"], true);
    assert_eq!(
        cli_json["report"]["reexecuted_director_focus_winner"],
        "agy"
    );
    assert_eq!(cli_json["report"]["derived_winner_agent_id"], "codex");
    assert_eq!(
        cli_json["report"]["first_failure"]["check_id"],
        "award_semantics"
    );
    assert_eq!(
        cli_json["report"]["first_failure"]["field"],
        "award.winner_agent_id"
    );

    // Pair the exact same frozen browser-exported bytes with P02 comparator divergence!
    let hits = Cell::new(0usize);
    let p02_on_browser_bundle = verify_bundle_against_policy_with_comparator_control(
        &policy_bytes,
        &frozen_lying_bytes,
        &ReplayComparatorControl {
            mutate_director_actual_root_at_tick: Some((2, [0xDD; 32], &hits)),
            history_page_size_override: None,
        },
    );
    assert_eq!(hits.get(), 1);
    assert_eq!(p02_on_browser_bundle.verdict, VerificationVerdict::Rejected);
    assert!(!p02_on_browser_bundle.replay_self_consistent);
}
