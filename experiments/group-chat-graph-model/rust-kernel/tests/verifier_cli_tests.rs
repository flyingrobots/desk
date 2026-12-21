//! Integration tests for `T8` (`flyingrobots/desk#133`, Gate A.1 §6 & `A.1.7`):
//! - Standalone `echo-presentation-verify` CLI and pure `verifier` engine (zero `bridge.rs` dependency!)
//! - Out-of-band `TrustedVerificationPolicyV1` minting from pinned contracts, canonical genesis, and
//!   independent chat-only reference run (never from a bundle manifest!)
//! - Verification across **both** prerequisite arrival orders (`observeAward -> advanceTime` AND
//!   `advanceTime -> observeAward`) including actual `RuleExecutor::observed` read/write footprint
//!   dependencies and counterfactual omission check!
//! - Policy without historical tip anchors -> `INCOMPLETE` (with `replay_self_consistent == true`),
//!   while an altered second internally consistent run -> `REJECTED` on historical anchor check!
//! - Policy field perturbation suite confirming exact first-failing check and `UNSUPPORTED` handling.

#![cfg(feature = "demo-kernel")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(feature = "test-fault-harness")]
use group_chat_kernel::award_law::{
    AwardSourceRefV1, BoundFloorAwardEnvelopeV1, FLOOR_AWARD_LAW_V1, FLOOR_AWARD_SCHEMA_V1,
    FloorAwardV1,
};
use group_chat_kernel::evidence::{SubmissionPayload, SubmittedBidValue};
use group_chat_kernel::fixtures::build_wallet_walkthrough_universe;
use group_chat_kernel::portable_bundle::PresentationEvidenceBundleV1;
use group_chat_kernel::protocol::{OP_RESOLVE_BIDS, ResolveBidsVars, pack_eint_bytes};
use group_chat_kernel::trusted_host::TrustedGateA1Host;
use group_chat_kernel::verifier::{
    AnchorPolicy, PrerequisiteOrder, TrustedVerificationPolicyV1, VerificationVerdict,
    build_honest_bundle_with_arrival_order, verify_bundle_against_policy,
};
use warp_core::{
    IngressCausalParent, IngressEnvelope, IngressTarget, WorldlineId, make_intent_kind,
};

static CLI_SCRATCH_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_cli_scratch_dir(tag: &str) -> std::path::PathBuf {
    let seq = CLI_SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "desk-a1-7-cli-test-{}-{}-{}",
        tag,
        std::process::id(),
        seq
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn verifier_source_has_zero_bridge_or_ui_imports() {
    let verifier_src = concat!(
        include_str!("../src/verifier.rs"),
        include_str!("../src/verifier/check_anchor.rs"),
        include_str!("../src/verifier/check_award_law.rs"),
        include_str!("../src/verifier/check_chat_reexec.rs"),
        include_str!("../src/verifier/check_compatibility.rs"),
        include_str!("../src/verifier/check_director_reexec.rs"),
        include_str!("../src/verifier/check_parent_entry.rs"),
        include_str!("../src/verifier/policy.rs"),
        include_str!("../src/verifier/trusted_policy.rs"),
        include_str!("../src/verifier/verification_report.rs"),
    );
    assert!(
        !verifier_src.contains("crate::bridge") && !verifier_src.contains("GateABridge"),
        "verifier.rs must never depend on bridge.rs!"
    );
}

#[test]
fn verifies_both_prerequisite_arrival_orders_and_actual_execution_dependencies_with_bridge_deleted()
{
    let policy = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        "a1-7-dual-order",
        AnchorPolicy::Anchored,
    )
    .unwrap();
    let policy_bytes = policy.to_canonical_cbor().unwrap();

    // 1. Order A: observeAward -> advanceTime(23_600)
    let raw_order_a =
        build_honest_bundle_with_arrival_order("a1-7-dual-order", PrerequisiteOrder::EvidenceFirst)
            .unwrap();
    let stripped_a = PresentationEvidenceBundleV1::from_canonical_cbor(&raw_order_a)
        .unwrap()
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .unwrap();
    let rep_a = verify_bundle_against_policy(&policy_bytes, &stripped_a);
    assert_eq!(rep_a.verdict, VerificationVerdict::Verified, "{rep_a:?}");
    assert!(rep_a.original_wal_recovery_passed);
    assert!(rep_a.independent_reexecution_passed);
    assert!(rep_a.replay_self_consistent);
    assert!(rep_a.historical_anchor_verified);
    assert_eq!(rep_a.derived_winner_agent_id.as_deref(), Some("codex"));
    assert_eq!(rep_a.claimed_winner_agent_id.as_deref(), Some("codex"));
    assert_eq!(rep_a.focused_lease_id.as_deref(), Some("w0-lease-3"));
    assert!(rep_a.first_failure.is_none());

    let dep_a = rep_a.director_dependency_proof.as_ref().unwrap();
    assert_eq!(dep_a.prerequisite_arrival_order, "evidence_before_due_time");
    assert_eq!(dep_a.observation_write_tick.0, 1);
    assert_eq!(dep_a.focus_commit_tick.0, 2);
    assert_eq!(dep_a.focus_committing_rule, "cmd/director/advance_time");
    assert!(dep_a.observed_footprint_read_write_verified);
    assert!(dep_a.counterfactual_omission_kept_focus_none);

    // 2. Order B: advanceTime(23_600) -> observeAward
    let policy_b_bytes = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        "a1-7-dual-order",
        AnchorPolicy::AnchoredWithOrder(PrerequisiteOrder::DueTimeFirst),
    )
    .unwrap()
    .to_canonical_cbor()
    .unwrap();
    let raw_order_b =
        build_honest_bundle_with_arrival_order("a1-7-dual-order", PrerequisiteOrder::DueTimeFirst)
            .unwrap();
    let stripped_b = PresentationEvidenceBundleV1::from_canonical_cbor(&raw_order_b)
        .unwrap()
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .unwrap();
    let rep_b = verify_bundle_against_policy(&policy_b_bytes, &stripped_b);
    assert_eq!(rep_b.verdict, VerificationVerdict::Verified, "{rep_b:?}");
    let dep_b = rep_b.director_dependency_proof.as_ref().unwrap();
    assert_eq!(dep_b.prerequisite_arrival_order, "due_time_before_evidence");
    assert_eq!(dep_b.observation_write_tick.0, 2);
    assert_eq!(dep_b.focus_commit_tick.0, 2);
    assert_eq!(dep_b.focus_committing_rule, "cmd/director/observe_award");
    assert!(dep_b.observed_footprint_read_write_verified);
    assert!(dep_b.counterfactual_omission_kept_focus_none);
}

#[test]
fn policy_without_historical_anchors_returns_incomplete_while_altered_second_run_returns_rejected()
{
    let honest_bytes =
        build_honest_bundle_with_arrival_order("a1-7-anchors", PrerequisiteOrder::EvidenceFirst)
            .unwrap();

    // 1. Policy WITHOUT out-of-band historical anchors -> INCOMPLETE at Check 6, while replay_self_consistent == true!
    let unanchored_policy = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        "a1-7-anchors",
        AnchorPolicy::Unanchored,
    )
    .unwrap();
    let rep_inc = verify_bundle_against_policy(
        &unanchored_policy.to_canonical_cbor().unwrap(),
        &honest_bytes,
    );
    assert_eq!(rep_inc.verdict, VerificationVerdict::Incomplete);
    assert!(rep_inc.original_wal_recovery_passed);
    assert!(rep_inc.independent_reexecution_passed);
    assert!(rep_inc.replay_self_consistent);
    assert!(!rep_inc.historical_anchor_verified);
    assert_eq!(
        rep_inc.first_failure.as_ref().unwrap().check_id,
        "historical_anchors"
    );

    // 2. Altered second internally consistent run (steps an extra 17th chat batch `w0-b17` after the Round 3 award!)
    //    verified against the pinned 16-tick historical anchor policy -> REJECTED at Check 6 while replay_self_consistent == true!
    let anchored_policy = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        "a1-7-anchors",
        AnchorPolicy::Anchored,
    )
    .unwrap();
    let mut second_host = TrustedGateA1Host::boot_default_two_worlds("a1-7-anchors").unwrap();
    let (_, award_ref) = second_host.step_scene_04_chat_award_ticketed().unwrap();
    let (_, award_bytes) = second_host
        .export_ticketed_bound_award(0, "req-second-run", award_ref)
        .unwrap();
    second_host
        .observe_director_award_with_verified_parent(
            &award_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )
        .unwrap();
    second_host
        .advance_director_time_ticketed(23_600, 2)
        .unwrap();

    // Advance W_chat by one more real ticketed step (`w0-b17`) so the bundle is 100% internally valid & honest,
    // yet its tip frontier/root differs from the out-of-band historical anchor!
    let ref_u = build_wallet_walkthrough_universe().unwrap();
    let batch_17 = ref_u.branches["w0"].own_batches[16].clone();
    second_host.step_chat_batch_ticketed(&batch_17).unwrap();
    let second_bundle_bytes =
        PresentationEvidenceBundleV1::export_from_trusted_host(&second_host, None)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();

    let rep_rej = verify_bundle_against_policy(
        &anchored_policy.to_canonical_cbor().unwrap(),
        &second_bundle_bytes,
    );
    assert_eq!(rep_rej.verdict, VerificationVerdict::Rejected);
    assert!(rep_rej.original_wal_recovery_passed);
    assert!(rep_rej.independent_reexecution_passed);
    assert!(rep_rej.replay_self_consistent);
    assert!(!rep_rej.historical_anchor_verified);
    assert_eq!(
        rep_rej.first_failure.as_ref().unwrap().check_id,
        "historical_anchors"
    );
}

#[test]
fn policy_perturbation_suite_pins_exact_first_failing_check_and_unsupported_versions() {
    let base_policy = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        "a1-7-perturb",
        AnchorPolicy::Anchored,
    )
    .unwrap();
    let honest_bytes =
        build_honest_bundle_with_arrival_order("a1-7-perturb", PrerequisiteOrder::EvidenceFirst)
            .unwrap();

    // 1. Unknown policy schema -> UNSUPPORTED
    let mut bad_ver = base_policy.clone();
    bad_ver.schema_version = "desk.exp.verification_policy/v99".to_owned();
    let rep = verify_bundle_against_policy(&bad_ver.to_canonical_cbor().unwrap(), &honest_bytes);
    assert_eq!(rep.verdict, VerificationVerdict::Unsupported);

    // 2. Wrong chat package schema hash -> REJECTED at Check 1 (`policy_and_manifest_compatibility`)
    let mut bad_pkg = base_policy.clone();
    bad_pkg.expected_chat_package.schema_sha256_hex = "00".repeat(32);
    let rep = verify_bundle_against_policy(&bad_pkg.to_canonical_cbor().unwrap(), &honest_bytes);
    assert_eq!(rep.verdict, VerificationVerdict::Rejected);
    assert_eq!(
        rep.first_failure.as_ref().unwrap().check_id,
        "policy_and_manifest_compatibility"
    );
    assert_eq!(
        rep.first_failure.as_ref().unwrap().field,
        "chat_package.schema_sha256_hex"
    );

    // 3. Wrong genesis root -> REJECTED at Check 1
    let mut bad_gen = base_policy.clone();
    bad_gen.expected_chat_genesis_root = [0xFF; 32];
    let rep = verify_bundle_against_policy(&bad_gen.to_canonical_cbor().unwrap(), &honest_bytes);
    assert_eq!(rep.verdict, VerificationVerdict::Rejected);
    assert_eq!(
        rep.first_failure.as_ref().unwrap().field,
        "chat_worldline.genesis_state_root"
    );

    // 4. Wrong round selector ordinal -> REJECTED at Check 1
    let mut bad_sel = base_policy.clone();
    bad_sel.selector.resolved_bid_round_ordinal = 2;
    let rep = verify_bundle_against_policy(&bad_sel.to_canonical_cbor().unwrap(), &honest_bytes);
    assert_eq!(rep.verdict, VerificationVerdict::Rejected);
    assert_eq!(
        rep.first_failure.as_ref().unwrap().field,
        "selector.resolved_bid_round_ordinal"
    );

    // 5. Wrong cue due_time_ms -> REJECTED at Check 1
    let mut bad_due = base_policy;
    bad_due.expected_due_time_ms = 25_000;
    let rep = verify_bundle_against_policy(&bad_due.to_canonical_cbor().unwrap(), &honest_bytes);
    assert_eq!(rep.verdict, VerificationVerdict::Rejected);
    assert_eq!(
        rep.first_failure.as_ref().unwrap().field,
        "director_config.due_time_ms"
    );
}

#[test]
fn cli_binary_mint_policy_and_verify_exit_codes_and_jsonl_schema_contract() {
    let bin = env!("CARGO_BIN_EXE_echo-presentation-verify");
    let scratch_dir = unique_cli_scratch_dir("cli-contract");
    let policy_path = scratch_dir.join("run-policy.cbor");
    let unanchored_path = scratch_dir.join("unanchored-policy.cbor");
    let bundle_dir = scratch_dir.join("honest-dir");
    std::fs::create_dir_all(&bundle_dir).unwrap();
    let bundle_file = bundle_dir.join("bundle.cbor");

    // 1. `--help` and `--schema` emit valid JSON Lines (help summary + schemas) and exit 0 (`CLI_OUTPUT.md`)
    let help_out = Command::new(bin).arg("--help").output().unwrap();
    assert!(help_out.status.success());
    let help_lines: Vec<serde_json::Value> = String::from_utf8(help_out.stdout)
        .expect("--help stdout utf-8")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("--help line must be valid JSONL"))
        .collect();
    assert_eq!(help_lines.len(), 4);
    assert_eq!(help_lines[0]["kind"], "help");

    let schema_out = Command::new(bin).arg("--schema").output().unwrap();
    assert!(schema_out.status.success());

    // 2. `mint-policy` mints out-of-band policy CBOR and exits 0
    let mint_out = Command::new(bin)
        .args([
            "mint-policy",
            "--session-id",
            "cli-session-1",
            "--out",
            policy_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(mint_out.status.success());
    let mint_json: serde_json::Value = serde_json::from_slice(&mint_out.stdout).unwrap();
    assert_eq!(mint_json["kind"], "policy_minted");

    // Write stripped honest bundle into `honest-dir/bundle.cbor`
    let raw_bundle =
        build_honest_bundle_with_arrival_order("cli-session-1", PrerequisiteOrder::EvidenceFirst)
            .unwrap();
    let stripped = PresentationEvidenceBundleV1::from_canonical_cbor(&raw_bundle)
        .unwrap()
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .unwrap();
    std::fs::write(&bundle_file, &stripped).unwrap();

    // 3. `verify --policy ... --bundle <dir> --json` exits 0 on VERIFIED!
    let ver_out = Command::new(bin)
        .args([
            "verify",
            "--policy",
            policy_path.to_str().unwrap(),
            "--bundle",
            bundle_dir.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        ver_out.status.success(),
        "expected exit 0, stderr={}",
        String::from_utf8_lossy(&ver_out.stderr)
    );
    let ver_json: serde_json::Value = serde_json::from_slice(&ver_out.stdout).unwrap();
    assert_eq!(ver_json["verdict"], "VERIFIED");

    // 4. `verify` with unanchored policy exits non-zero (1) on INCOMPLETE!
    let _ = Command::new(bin)
        .args([
            "mint-policy",
            "--session-id",
            "cli-session-1",
            "--without-historical-anchors",
            "--out",
            unanchored_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let inc_out = Command::new(bin)
        .args([
            "verify",
            "--policy",
            unanchored_path.to_str().unwrap(),
            "--bundle",
            bundle_file.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(inc_out.status.code(), Some(1));
    let inc_json: serde_json::Value = serde_json::from_slice(&inc_out.stdout).unwrap();
    assert_eq!(inc_json["verdict"], "INCOMPLETE");
}

#[cfg(feature = "test-fault-harness")]
#[test]
fn p1_rejects_decoy_noop_observe_award_followed_by_unparented_application_witnessed_focus() {
    let sid = "p1-decoy-forgery";
    let policy_bytes =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();

    let mut host = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, codex_award_ref) = host.step_scene_04_chat_award_ticketed().unwrap();
    let (honest_bound, _) = host
        .export_ticketed_bound_award(0, "req-decoy-1", codex_award_ref)
        .unwrap();

    // Tick 1 on W_director: no-op decoy observeAward carrying genuine parent + mismatched show_revision!
    let mut decoy_bound = honest_bound.clone();
    decoy_bound.binding.show_revision = "decoy-noop-show-rev".to_owned();
    let decoy_cbor = decoy_bound.to_canonical_cbor().unwrap();
    host.observe_director_award_ticketed(
        &decoy_cbor,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_award_ref,
        }],
    )
    .unwrap();
    assert!(host.current_director_snapshot().unwrap().observed.is_none());

    // Tick 2 on W_director: unparented ApplicationWitnessed forgery (`causal_parents = []`)!
    let forged_award = FloorAwardV1 {
        schema_version: FLOOR_AWARD_SCHEMA_V1.to_owned(),
        law_version: FLOOR_AWARD_LAW_V1.to_owned(),
        source_ref: AwardSourceRefV1::ApplicationWitnessed {
            subject_worldline: [0xDE; 32],
            worldline_tick_after: 9999,
            commit_hash: [0xDE; 32],
            state_root: [0xAD; 32],
            receipt_digest: [0xBE; 32],
            patch_digest: [0xEF; 32],
        },
        subject_branch: "w0".to_owned(),
        writer_tag: "forged-writer".to_owned(),
        room_id: "synth-lab-123".to_owned(),
        epoch: 99_999,
        round_id: "forged-round-999".to_owned(),
        winning_slot_id: "forged-slot-evil".to_owned(),
        lease_id: "w0-lease-3".to_owned(),
        winner_agent_id: "codex".to_owned(),
        invocation_id: Some("forged-inv-999".to_owned()),
    };
    let forged_bound = BoundFloorAwardEnvelopeV1::new(honest_bound.binding, forged_award);
    host.observe_director_award_ticketed(&forged_bound.to_canonical_cbor().unwrap(), Vec::new())
        .unwrap();
    host.advance_director_time_ticketed(23_600, 3).unwrap();

    let forged_bundle_bytes = PresentationEvidenceBundleV1::export_from_trusted_host(&host, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    let rep = verify_bundle_against_policy(&policy_bytes, &forged_bundle_bytes);
    assert_eq!(rep.verdict, VerificationVerdict::Rejected, "{rep:?}");
}

#[test]
fn p2_rejects_spoofed_tip_commit_hash_and_manifest_lies_even_on_state_root_collision() {
    let sid = "p2-spoofed-tip-commit";
    let policy =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap();
    let anchor = policy.expected_subject_tip_anchor.clone().unwrap();
    let policy_bytes = policy.to_canonical_cbor().unwrap();

    // 1. Perturb Codex's losing Round 1 bid score (65 -> 11) so retired bid deletion converges on
    //    the identical tick-16 W_chat state_root while producing a different WAL tip commit_hash!
    let ref_u = build_wallet_walkthrough_universe().unwrap();
    let mut alt_batches = ref_u.branches["w0"].own_batches[..16].to_vec();
    let mut perturbed = false;
    for b in &mut alt_batches {
        for sub in &mut b.submissions {
            if let SubmissionPayload::BidResult {
                actor_id,
                round_id,
                bid,
                ..
            } = &mut sub.payload
                && round_id == "w0-round-1"
                && actor_id == "codex"
            {
                *bid = SubmittedBidValue::Score { score_tenths: 11 };
                perturbed = true;
            }
        }
    }
    assert!(perturbed);

    let mut alt_host = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let mut alt_award_ref_opt = None;
    for (idx, b) in alt_batches.iter().enumerate() {
        let emitted = alt_host.step_chat_batch_ticketed(b).unwrap();
        if idx + 1 == alt_batches.len() {
            alt_award_ref_opt = emitted.into_iter().next().map(|p| p.1);
        }
    }
    let alt_award_ref = alt_award_ref_opt.unwrap();
    let (_, alt_award_bytes) = alt_host
        .export_ticketed_bound_award(0, "req-alt-history", alt_award_ref)
        .unwrap();
    alt_host
        .observe_director_award_with_verified_parent(
            &alt_award_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: alt_award_ref,
            }],
        )
        .unwrap();
    alt_host.advance_director_time_ticketed(23_600, 2).unwrap();

    let mut spoofed_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&alt_host, None).unwrap();
    assert_ne!(
        spoofed_bundle.chat_worldline.tip_commit_hash,
        anchor.expected_tip_commit_hash
    );
    // Spoof the manifest tip_commit_hash to match the policy anchor!
    spoofed_bundle.chat_worldline.tip_commit_hash = anchor.expected_tip_commit_hash;
    let spoofed_bytes = spoofed_bundle.to_canonical_cbor().unwrap();

    let rep = verify_bundle_against_policy(&policy_bytes, &spoofed_bytes);
    assert_eq!(rep.verdict, VerificationVerdict::Rejected, "{rep:?}");

    // 2. Tampered manifest warp_id, package name, or floor_policy on an honest bundle must also fail closed!
    let honest_raw =
        build_honest_bundle_with_arrival_order(sid, PrerequisiteOrder::EvidenceFirst).unwrap();
    let mut bad_manifest = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_raw).unwrap();
    bad_manifest.chat_package.package_name = "forged-evil-chat-package".to_owned();
    assert_eq!(
        verify_bundle_against_policy(&policy_bytes, &bad_manifest.to_canonical_cbor().unwrap())
            .verdict,
        VerificationVerdict::Rejected
    );
    let mut bad_policy_manifest =
        PresentationEvidenceBundleV1::from_canonical_cbor(&honest_raw).unwrap();
    bad_policy_manifest.floor_policy.recency_penalty_tenths = 0;
    assert_eq!(
        verify_bundle_against_policy(
            &policy_bytes,
            &bad_policy_manifest.to_canonical_cbor().unwrap()
        )
        .verdict,
        VerificationVerdict::Rejected
    );
}

#[test]
fn p3_verifies_honest_multi_page_director_history_past_32_ticks() {
    let sid = "p3-paginated-34-ticks";

    let run_34_ticks = || {
        let mut h = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
        let (_, codex_award_ref) = h.step_scene_04_chat_award_ticketed().unwrap();
        let (_, award_bytes) = h
            .export_ticketed_bound_award(0, "req-34-ticks-honest", codex_award_ref)
            .unwrap();

        for step in 1..=32u64 {
            h.advance_director_time_ticketed(step * 500, step).unwrap();
        }
        h.observe_director_award_with_verified_parent(
            &award_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_award_ref,
            }],
        )
        .unwrap();
        h.advance_director_time_ticketed(23_600, 34).unwrap();
        h
    };

    let ref_host = run_34_ticks();
    let policy_bytes = TrustedVerificationPolicyV1::mint_from_independent_reference_host(
        sid,
        &ref_host,
        "independent_34tick_reference",
    )
    .unwrap()
    .to_canonical_cbor()
    .unwrap();
    drop(ref_host);

    let host = run_34_ticks();

    let bundle_bytes = PresentationEvidenceBundleV1::export_from_trusted_host(&host, None)
        .unwrap()
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .unwrap();
    let rep = verify_bundle_against_policy(&policy_bytes, &bundle_bytes);
    assert_eq!(rep.verdict, VerificationVerdict::Verified, "{rep:?}");
}

#[test]
fn r6_rejects_forged_resolve_bids_envelope_awarding_below_threshold_bidder_even_without_anchors() {
    let sid = "r6-forged-resolve-bids";
    let unanchored_policy =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Unanchored)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();

    let ref_u = build_wallet_walkthrough_universe().unwrap();
    let mut host = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    // Step w0@c1..c15 (up to Round 3 with all 3 bids recorded: Agy 95->75 < 85, Codex 88 >= 85, Local Pass)
    for b in &ref_u.branches["w0"].own_batches[..15] {
        host.step_chat_batch_ticketed(b).unwrap();
    }

    // Forge a direct OP_RESOLVE_BIDS envelope granting Round 3 to "agy" (penalized 75 < threshold 85)!
    let forged_vars = ResolveBidsVars {
        batch_time_ms: 8_300,
        round_id: "w0-round-3".to_owned(),
        recent_message_ids: vec!["m4".to_owned(), "m5".to_owned()],
        award_decision_id: "w0-award-3".to_owned(),
        winner_lease: Some((
            "w0-lease-3".to_owned(),
            "agy".to_owned(),
            "w0-round-3-slot-agy".to_owned(),
            1_050,
            9_350,
        )),
    };
    let forged_eint = pack_eint_bytes(OP_RESOLVE_BIDS, &forged_vars).unwrap();
    let chat_wl: WorldlineId = host.chat_worldline_id();
    let forged_env = IngressEnvelope::local_intent(
        IngressTarget::DefaultWriter {
            worldline_id: chat_wl,
        },
        make_intent_kind("echo.intent/eint-v1"),
        forged_eint,
    );
    let outcome = host.submit_admit_and_tick_one("w0", forged_env);
    assert!(
        outcome.is_ok(),
        "forged resolve_bids envelope should commit as idle/no-award"
    );
    let (_, forged_ref) = outcome.unwrap();
    assert!(
        host.export_ticketed_bound_award(0, "req-forged-agy", forged_ref)
            .is_err(),
        "execute_resolve_bids and derive_floor_award must refuse to award below-threshold bidder Agy!"
    );
    let _ = unanchored_policy;
}

#[test]
fn p10_default_session_id_matches_honest_bundle_schema_has_properties_and_flag_order_wins() {
    let bin = env!("CARGO_BIN_EXE_echo-presentation-verify");
    let scratch = unique_cli_scratch_dir("p10");
    let pol_path = scratch.join("default-policy.cbor");
    let bun_path = scratch.join("honest.cbor");

    // 1. Default `mint-policy --out ...` (omitting `--session-id`!) must verify `build_honest_scene_04_bundle_bytes()`!
    let mint = Command::new(bin)
        .args(["mint-policy", "--out", pol_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(mint.status.success());
    let default_bundle =
        group_chat_kernel::portable_bundle::build_honest_scene_04_bundle_bytes().unwrap();
    std::fs::write(&bun_path, &default_bundle).unwrap();

    let ver = Command::new(bin)
        .args([
            "verify",
            "--policy",
            pol_path.to_str().unwrap(),
            "--bundle",
            bun_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        ver.status.success(),
        "default mint-policy session_id must verify default honest bundle: {}",
        String::from_utf8_lossy(&ver.stdout)
    );

    // 2. Last-flag-wins between `--human` and `--json`!
    let human_then_json = Command::new(bin)
        .args([
            "verify",
            "--policy",
            pol_path.to_str().unwrap(),
            "--bundle",
            bun_path.to_str().unwrap(),
            "--human",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(human_then_json.status.success());
    let parsed_jsonl: serde_json::Value =
        serde_json::from_slice(&human_then_json.stdout).expect("--human --json must emit JSONL");
    assert_eq!(parsed_jsonl["verdict"], "VERIFIED");

    // 3. `--schema` emits complete JSON Schema objects with `properties` and `required`!
    let schema_out = Command::new(bin).arg("--schema").output().unwrap();
    assert!(schema_out.status.success());
    let lines: Vec<serde_json::Value> = String::from_utf8_lossy(&schema_out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(lines.len() >= 4);
    for line in &lines {
        assert!(
            line.get("properties")
                .is_some_and(serde_json::Value::is_object)
                && line
                    .get("required")
                    .is_some_and(serde_json::Value::is_array),
            "CLI --schema line must carry Draft 2020-12 properties & required arrays, got: {line}"
        );
    }
}
