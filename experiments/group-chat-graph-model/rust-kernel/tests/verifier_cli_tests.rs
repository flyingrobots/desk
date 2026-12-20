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

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code fails loudly")]

use std::process::Command;

use group_chat_kernel::fixtures::build_wallet_walkthrough_universe;
use group_chat_kernel::portable_bundle::PresentationEvidenceBundleV1;
use group_chat_kernel::trusted_host::TrustedGateA1Host;
use group_chat_kernel::verifier::{
    TrustedVerificationPolicyV1, VerificationVerdict, build_honest_bundle_with_arrival_order,
    verify_bundle_against_policy,
};
use warp_core::IngressCausalParent;

#[test]
fn verifier_source_has_zero_bridge_or_ui_imports() {
    let verifier_src = include_str!("../src/verifier.rs");
    assert!(
        !verifier_src.contains("crate::bridge") && !verifier_src.contains("GateABridge"),
        "verifier.rs must never depend on bridge.rs!"
    );
}

#[test]
fn verifies_both_prerequisite_arrival_orders_and_actual_execution_dependencies_with_bridge_deleted()
{
    let policy =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band("a1-7-dual-order", true).unwrap();
    let policy_bytes = policy.to_canonical_cbor().unwrap();

    // 1. Order A: observeAward -> advanceTime(23_600)
    let raw_order_a = build_honest_bundle_with_arrival_order("a1-7-dual-order", true).unwrap();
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
    let raw_order_b = build_honest_bundle_with_arrival_order("a1-7-dual-order", false).unwrap();
    let stripped_b = PresentationEvidenceBundleV1::from_canonical_cbor(&raw_order_b)
        .unwrap()
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .unwrap();
    let rep_b = verify_bundle_against_policy(&policy_bytes, &stripped_b);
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
    let honest_bytes = build_honest_bundle_with_arrival_order("a1-7-anchors", true).unwrap();

    // 1. Policy WITHOUT out-of-band historical anchors -> INCOMPLETE at Check 6, while replay_self_consistent == true!
    let unanchored_policy =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band("a1-7-anchors", false).unwrap();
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
        "historical_anchor_authenticity"
    );

    // 2. Altered second internally consistent run (steps an extra 17th chat batch `w0-b17` after the Round 3 award!)
    //    verified against the pinned 16-tick historical anchor policy -> REJECTED at Check 6 while replay_self_consistent == true!
    let anchored_policy =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band("a1-7-anchors", true).unwrap();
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
    second_host.advance_director_time_ticketed(23_600, 2).unwrap();

    // Advance W_chat by one more real ticketed step (`w0-b17`) so the bundle is 100% internally valid & honest,
    // yet its tip frontier/root differs from the out-of-band historical anchor!
    let ref_u = build_wallet_walkthrough_universe().unwrap();
    let batch_17 = ref_u.branches["w0"].own_batches[16].clone();
    second_host.step_chat_batch_ticketed(&batch_17).unwrap();
    let second_bundle_bytes =
        PresentationEvidenceBundleV1::export_from_trusted_host(&mut second_host, None)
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
        "historical_anchor_authenticity"
    );
}

#[test]
fn policy_perturbation_suite_pins_exact_first_failing_check_and_unsupported_versions() {
    let base_policy =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band("a1-7-perturb", true).unwrap();
    let honest_bytes = build_honest_bundle_with_arrival_order("a1-7-perturb", true).unwrap();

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
    let scratch_dir = std::env::temp_dir().join("desk-a1-7-cli-test");
    std::fs::create_dir_all(&scratch_dir).unwrap();
    let policy_path = scratch_dir.join("run-policy.cbor");
    let unanchored_path = scratch_dir.join("unanchored-policy.cbor");
    let bundle_dir = scratch_dir.join("honest-dir");
    std::fs::create_dir_all(&bundle_dir).unwrap();
    let bundle_file = bundle_dir.join("bundle.cbor");

    // 1. `--help` and `--schema` emit valid JSON Lines and exit 0 (`CLI_OUTPUT.md`)
    let help_out = Command::new(bin).arg("--help").output().unwrap();
    assert!(help_out.status.success());
    let help_json: serde_json::Value =
        serde_json::from_slice(&help_out.stdout).expect("--help must be JSONL");
    assert_eq!(help_json["kind"], "help");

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
    let raw_bundle = build_honest_bundle_with_arrival_order("cli-session-1", true).unwrap();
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
