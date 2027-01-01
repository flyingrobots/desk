//! Isolated `--no-default-features` / `verifier-wasm` profile tests (`INV-17`, `INV-27`, `INV-28`, `INV-32`).
//!
//! This test target compiles and runs WITHOUT `demo-kernel` (`bridge`, `kernel`, `observation`, `warp-wasm`)
//! and WITHOUT `test-fault-harness` (`fault_bridge`), proving at the Cargo feature and compiler symbol
//! resolution boundary that `verifier` and `portable_bundle` recovery have zero dependency on producer,
//! courier, or UI modules.

#![forbid(unsafe_code)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

use desk_chat_kernel::portable_bundle::{
    MAX_PRESENTATION_BUNDLE_BYTES, PortableBundleError, PresentationEvidenceBundleV1,
};
use desk_chat_kernel::rules::current_thread_rule_invocation_counts;
use desk_chat_kernel::verifier::{
    ALL_VERIFICATION_CHECKS, VerificationVerdict, verify_bundle_against_policy,
};

#[test]
fn verifier_only_profile_enforces_nine_checks_fail_closed_and_zero_rule_execution_on_decode() {
    assert_eq!(ALL_VERIFICATION_CHECKS.len(), 9);

    // Oversized bundle rejected fail-closed with zero rule invocations
    let before = current_thread_rule_invocation_counts();
    let oversized = vec![0u8; MAX_PRESENTATION_BUNDLE_BYTES + 1];
    let Err(err) = PresentationEvidenceBundleV1::decode_and_recover_read_only(&oversized) else {
        panic!("oversized bundle must fail closed");
    };
    assert!(matches!(err, PortableBundleError::BundleTooLarge { .. }));
    let after = current_thread_rule_invocation_counts();
    assert_eq!(
        before, after,
        "decode_and_recover_read_only must execute zero rewrite rules"
    );

    // Malformed policy/bundle returns all 9 check slots with Check 1 FAIL and Checks 2..=9 NOT_RUN
    let rep = verify_bundle_against_policy(&[0xff], &[0xff]);
    assert_eq!(rep.verdict, VerificationVerdict::Rejected);
    assert!(!rep.replay_self_consistent);
    assert_eq!(rep.checks.len(), 9);
    assert_eq!(rep.checks[0].ordinal, 1);
    assert_eq!(rep.checks[0].status, "FAIL");
    for (idx, chk) in rep.checks.iter().enumerate().skip(1) {
        assert_eq!(chk.ordinal, u32::try_from(idx + 1).unwrap());
        assert_eq!(chk.status, "NOT_RUN");
        assert!(chk.not_run_reason.is_some());
    }
}

#[test]
fn verifier_only_profile_verifies_fresh_browser_bundles_when_present_or_required() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let exp_root = manifest_dir
        .parent()
        .and_then(std::path::Path::parent)
        .unwrap()
        .join("experiments")
        .join("group-chat-graph-model");
    let traces_dir = exp_root.join("traces");
    let run_manifest_path = traces_dir.join("verify-run-manifest.json");
    let policy_path = traces_dir.join("trusted").join("run-policy.cbor");
    let honest_path = traces_dir.join("bundles").join("honest.bundle.cbor");
    let lying_path = traces_dir
        .join("bundles")
        .join("lying-permissive")
        .join("bundle.cbor");

    let require_fixtures = std::env::var("REQUIRE_BROWSER_FIXTURES").as_deref() == Ok("1");
    if !require_fixtures && !run_manifest_path.exists() {
        return;
    }

    assert!(
        run_manifest_path.is_file(),
        "REQUIRE_BROWSER_FIXTURES=1 requires fresh traces/verify-run-manifest.json"
    );
    let manifest_json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&run_manifest_path).unwrap()).unwrap();
    if let Ok(expected_nonce) = std::env::var("VERIFY_RUN_NONCE")
        && !expected_nonce.is_empty()
    {
        assert_eq!(
            manifest_json["run_nonce"].as_str(),
            Some(expected_nonce.as_str()),
            "stale traces/verify-run-manifest.json detected (run_nonce mismatch)!"
        );
    }

    let policy_bytes = std::fs::read(&policy_path).unwrap();
    let honest_bytes = std::fs::read(&honest_path).unwrap();
    let lying_bytes = std::fs::read(&lying_path).unwrap();

    // 1. Zero rule invocations during original-WAL read-only recovery (`INV-27`)!
    let counts_before = current_thread_rule_invocation_counts();
    let (_host, port_rep) =
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&honest_bytes).unwrap();
    let counts_after = current_thread_rule_invocation_counts();
    assert_eq!(
        counts_before, counts_after,
        "Original-WAL recovery must invoke 0 rewrite matchers and 0 executors!"
    );
    assert!(port_rep.wal_structural_validity.valid);

    // 2. Honest browser bundle -> VERIFIED in pure verifier-only profile!
    let honest_rep = verify_bundle_against_policy(&policy_bytes, &honest_bytes);
    assert_eq!(honest_rep.verdict, VerificationVerdict::Verified);
    assert!(honest_rep.replay_self_consistent);

    // 3. Frozen browser-produced lying-permissive bundle -> replay_self_consistent == true AND REJECTED!
    let lying_rep = verify_bundle_against_policy(&policy_bytes, &lying_bytes);
    assert_eq!(lying_rep.verdict, VerificationVerdict::Rejected);
    assert!(lying_rep.replay_self_consistent);
    assert_eq!(
        lying_rep.reexecuted_director_focus_winner.as_deref(),
        Some("agy")
    );
    assert_eq!(lying_rep.derived_winner_agent_id.as_deref(), Some("codex"));
    let fail = lying_rep.first_failure.as_ref().unwrap();
    assert_eq!(fail.check_id, "award_semantics");
    assert_eq!(fail.field, "award.winner_agent_id");
    assert_eq!(fail.expected, "codex");
    assert_eq!(fail.observed, "agy");
}
