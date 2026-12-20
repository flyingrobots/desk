//! Integration tests for `T9` (`flyingrobots/desk#134`, Gate A.1 §7 & `A.1.8`):
//! - All 13 deterministic lying-bridge interventions across both the live fail-closed guard
//!   (verifying zero fabricated consumer commits and withheld focus) and offline `echo-presentation-verify`
//! - Isolated non-demo `lying-permissive` bundle where native parent resolution is green and ordinary
//!   `W_director` replay is self-consistent, while Check 4 (`derive_floor_award`) returns `REJECTED`
//!   naming `expected = "codex"`, `observed = "agy"`
//! - Truncated parent retention bundle returning `INCOMPLETE` (never falsely claiming absence)
//! - Separately anchored `"Agy legally wins Round 3"` control run passing `echo-presentation-verify` as `VERIFIED`
//!   with the identical `W_director` rules, cue, and selector
//! - Timer-only and decorative observation-ID mutant calibration checks
//! - Shipping safety invariant: `GroupChatKernel` / `init_chat` never exposes the permissive bypass.

#![cfg(feature = "test-fault-harness")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

use group_chat_kernel::fault_bridge::{
    build_agy_legally_wins_control_policy_and_bundle,
    build_permissive_lying_bundle_for_verifier_test,
    build_truncated_retention_bundle_for_verifier_test,
    run_all_thirteen_lying_bridge_interventions,
};
use group_chat_kernel::verifier::{
    AnchorPolicy, TrustedVerificationPolicyV1, VerificationVerdict, verify_bundle_against_policy,
};

#[test]
fn p4a_shipping_demo_and_verifier_exclude_fault_bridge_permissive_bypass_and_host_test() {
    let kernel_src = concat!(
        include_str!("../src/kernel.rs"),
        include_str!("../src/kernel/dispatch.rs"),
        include_str!("../src/kernel/observe.rs"),
        include_str!("../src/kernel/rehearsal.rs"),
    );
    let lib_src = concat!(
        include_str!("../src/lib.rs"),
        include_str!("../src/wasm_abi_codec.rs"),
    );
    let host_src = concat!(
        include_str!("../src/trusted_host.rs"),
        include_str!("../src/trusted_host/boot.rs"),
        include_str!("../src/trusted_host/contracts.rs"),
        include_str!("../src/trusted_host/self_check.rs"),
        include_str!("../src/trusted_host/stepping.rs"),
    );
    let cargo_toml = include_str!("../Cargo.toml");

    assert!(
        !kernel_src.contains("fault_bridge")
            && !kernel_src.contains("build_permissive_lying_bundle_for_verifier_test"),
        "Shipping GroupChatKernel must have zero dependency on fault_bridge!"
    );
    assert!(
        lib_src.contains("#[cfg(feature = \"test-fault-harness\")]\npub mod fault_bridge;"),
        "lib.rs must gate `pub mod fault_bridge;` behind test-fault-harness!"
    );
    assert!(
        lib_src.contains(
            "#[cfg(feature = \"test-fault-harness\")]\n#[wasm_bindgen]\npub fn export_permissive_lying_bundle_cbor"
        ),
        "lib.rs must gate export_permissive_lying_bundle_cbor behind test-fault-harness!"
    );
    assert!(
        host_src.contains(
            "#[cfg(feature = \"test-fault-harness\")]\n    pub fn observe_director_award_ticketed"
        ),
        "trusted_host.rs must gate observe_director_award_ticketed behind test-fault-harness!"
    );
    assert!(
        cargo_toml.contains("default = [\"demo-kernel\"]") && !cargo_toml.contains("host_test"),
        "Cargo.toml default features must be demo-kernel only with zero warp-core/host_test!"
    );
}

#[test]
fn all_thirteen_lying_bridge_interventions_pass_live_and_offline_verdicts() {
    let suite = run_all_thirteen_lying_bridge_interventions()
        .expect("all 13 Gate A.1 §7 interventions must execute cleanly");

    assert!(suite.all_thirteen_passed);
    assert_eq!(suite.rows.len(), 13);
    for (idx, row) in suite.rows.iter().enumerate() {
        assert_eq!(row.row_number, u32::try_from(idx + 1).unwrap());
        assert!(
            row.passed,
            "§7 row {} ({}) failed: {row:?}",
            row.row_number, row.intervention_id
        );
    }

    // Headline live check: green native parent check + red `derive_floor_award` check + withheld focus + zero consumer commit!
    assert!(suite.headline_live_attempt.native_parent_resolved_green);
    assert!(suite.headline_live_attempt.semantic_award_mismatch_red);
    assert_eq!(suite.headline_live_attempt.derived_expected_winner, "codex");
    assert_eq!(suite.headline_live_attempt.claimed_payload_winner, "agy");
    assert!(suite.headline_live_attempt.live_focus_withheld);
    assert_eq!(suite.headline_live_attempt.director_tick_unchanged, 0);

    // Permissive offline check: ordinary replay agrees (`replay_self_consistent == true`), Check 4 REJECTED (`codex` vs `agy`)!
    let perm = &suite.permissive_lying_offline_report;
    assert_eq!(perm.verdict, VerificationVerdict::Rejected);
    assert!(perm.original_wal_recovery_passed);
    assert!(perm.replay_self_consistent);
    let fail = perm.first_failure.as_ref().unwrap();
    assert_eq!(fail.check_id, "cross_worldline_parent_and_award_law");
    assert_eq!(fail.field, "award.winner_agent_id");
    assert_eq!(fail.expected, "codex");
    assert_eq!(fail.observed, "agy");

    // Truncated retention check: INCOMPLETE (not REJECTED!)
    let trunc = &suite.truncated_retention_offline_report;
    assert_eq!(trunc.verdict, VerificationVerdict::Incomplete);

    // Agy legally wins Round 3 control: VERIFIED under its own out-of-band policy, REJECTED under original wallet policy!
    let agy_ok = &suite.agy_legally_wins_verified_report;
    assert_eq!(agy_ok.verdict, VerificationVerdict::Verified);
    assert_eq!(agy_ok.derived_winner_agent_id.as_deref(), Some("agy"));
    assert_eq!(agy_ok.claimed_winner_agent_id.as_deref(), Some("agy"));
    assert_eq!(agy_ok.focused_lease_id.as_deref(), Some("w0-lease-3"));

    let agy_wrong_pol = &suite.agy_against_wallet_policy_rejected_report;
    assert_eq!(agy_wrong_pol.verdict, VerificationVerdict::Rejected);
    assert!(agy_wrong_pol.replay_self_consistent);
    assert_eq!(
        agy_wrong_pol.first_failure.as_ref().unwrap().check_id,
        "historical_anchor_authenticity"
    );
}

#[test]
fn standalone_offline_bundles_for_permissive_lie_truncated_retention_and_agy_control_verify_cleanly()
 {
    let sid = "a1-8-standalone";
    let wallet_pol =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();

    let perm_bytes = build_permissive_lying_bundle_for_verifier_test(sid).unwrap();
    let perm_rep = verify_bundle_against_policy(&wallet_pol, &perm_bytes);
    assert_eq!(perm_rep.verdict, VerificationVerdict::Rejected);
    assert_eq!(
        perm_rep.first_failure.as_ref().unwrap().field,
        "award.winner_agent_id"
    );

    let trunc_bytes = build_truncated_retention_bundle_for_verifier_test(sid).unwrap();
    let trunc_rep = verify_bundle_against_policy(&wallet_pol, &trunc_bytes);
    assert_eq!(trunc_rep.verdict, VerificationVerdict::Incomplete);

    let (agy_pol, agy_bytes) = build_agy_legally_wins_control_policy_and_bundle(sid).unwrap();
    let agy_rep = verify_bundle_against_policy(&agy_pol.to_canonical_cbor().unwrap(), &agy_bytes);
    assert_eq!(
        agy_rep.verdict,
        VerificationVerdict::Verified,
        "{agy_rep:?}"
    );
    assert_eq!(agy_rep.derived_winner_agent_id.as_deref(), Some("agy"));
}
