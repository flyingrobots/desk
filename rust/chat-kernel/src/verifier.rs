//! Pure standalone verification engine and out-of-band policy minting (`flyingrobots/desk#133`, Gate A.1 §3, §6 & `A.1.7`).
//!
//! **Courier-independence invariant:** This module has ZERO dependency edges to the presentation
//! courier, `GroupChatKernel`, or any UI/DOM state. It depends solely on Echo's codecs, pinned
//! `W_chat` and `W_director` contract packages, `derive_floor_award`, `PresentationEvidenceBundleV1`,
//! and an externally supplied [`TrustedVerificationPolicyV1`].

#![deny(clippy::arithmetic_side_effects)]

mod check_anchor;
mod check_award_law;
mod check_chat_reexec;
mod check_compatibility;
mod check_director_reexec;
mod check_parent_entry;
mod policy;
mod trusted_policy;
mod verification_report;

use crate::ids::hex32;

#[cfg(feature = "demo-kernel")]
pub use self::policy::build_honest_bundle_with_arrival_order;
#[cfg(feature = "test-fault-harness")]
pub(crate) use self::policy::extract_worldline_tip_anchor_from_reference_host;
pub use self::trusted_policy::{
    AnchorOriginKind, AnchorPolicy, PrerequisiteOrder, SubjectHistoricalAnchorV1,
    TrustedVerificationPolicyV1, WorldlineHistoricalAnchorV1,
};
pub use self::verification_report::{
    ALL_VERIFICATION_CHECKS, DirectorDependencyProofV1, ReplayTickComparisonRowV1,
    VerificationCheckResultV1, VerificationFailureDetailV1, VerificationReportV1,
    VerificationVerdict, WorldReplayTraceV1,
};

#[cfg(any(test, feature = "test-fault-harness"))]
pub use self::check_director_reexec::{
    DirectorFocusStepEvidence, validate_director_focus_dependency,
};
#[cfg(any(test, feature = "test-fault-harness"))]
pub use self::check_parent_entry::select_unique_applied_observation;
#[cfg(any(test, feature = "test-fault-harness"))]
pub use self::verification_report::ReplayComparatorControl;

use self::verification_report::{finalize_verification_report, push_check_not_run};

/// Canonical schema version for [`TrustedVerificationPolicyV1`].
pub const VERIFICATION_POLICY_SCHEMA_V1: &str = "desk.exp.verification_policy/v1";
/// Canonical schema version for [`VerificationReportV1`].
pub const VERIFICATION_REPORT_SCHEMA_V1: &str = "desk.exp.verification_report/v1";
/// Hard upper bound (`256 KiB`) on untrusted policy CBOR inputs.
pub const MAX_VERIFICATION_POLICY_BYTES: usize = 256 * 1024;

/// Executes all 9 non-suppressing Gate A.1 verification checks in a fresh context with zero bridge state.
#[must_use]
pub fn verify_bundle_against_policy(
    policy_bytes: &[u8],
    bundle_bytes: &[u8],
) -> VerificationReportV1 {
    verify_bundle_internal(
        policy_bytes,
        bundle_bytes,
        #[cfg(any(test, feature = "test-fault-harness"))]
        &ReplayComparatorControl::default(),
    )
}

/// Non-shipped test harness entry point applying [`ReplayComparatorControl`] (`P02`, `P03`, `P06`)
/// through the identical 9-check verification and verdict-aggregation pipeline.
#[cfg(any(test, feature = "test-fault-harness"))]
#[must_use]
pub fn verify_bundle_against_policy_with_comparator_control(
    policy_bytes: &[u8],
    bundle_bytes: &[u8],
    control: &ReplayComparatorControl<'_>,
) -> VerificationReportV1 {
    verify_bundle_internal(policy_bytes, bundle_bytes, control)
}

fn verify_bundle_internal(
    policy_bytes: &[u8],
    bundle_bytes: &[u8],
    #[cfg(any(test, feature = "test-fault-harness"))] control: &ReplayComparatorControl<'_>,
) -> VerificationReportV1 {
    let policy_digest_hex = hex32(blake3::hash(policy_bytes).as_bytes());
    let bundle_digest_hex = hex32(blake3::hash(bundle_bytes).as_bytes());
    let mut report = VerificationReportV1 {
        schema_version: VERIFICATION_REPORT_SCHEMA_V1.to_owned(),
        verdict: VerificationVerdict::Rejected,
        policy_digest_hex,
        bundle_digest_hex,
        bridge_diagnostics_stripped: false,
        original_wal_recovery_passed: false,
        independent_reexecution_passed: false,
        replay_self_consistent: false,
        causal_protocol_verified: false,
        subject_tip_anchor_verified: false,
        director_tip_anchor_verified: false,
        historical_anchor_verified: false,
        fixture_conformance_verified: false,
        authenticated_historical_performance: false,
        both_anchors_externally_committed: false,
        verified_claim_scope: None,
        derived_winner_agent_id: None,
        claimed_winner_agent_id: None,
        reexecuted_director_observed_winner: None,
        reexecuted_director_focus_winner: None,
        focused_lease_id: None,
        acknowledgment_evidence: None,
        chat_replay_trace: None,
        director_replay_trace: None,
        director_dependency_proof: None,
        checks: Vec::with_capacity(9),
        first_failure: None,
        all_failures: Vec::new(),
    };

    // Checks 1, 2, and 3: Policy/manifest compatibility, WAL structural recovery, and non-suppressing ACK evidence.
    let Some((policy, bundle, mut restored_host)) =
        check_compatibility::run_checks_1_to_3(policy_bytes, bundle_bytes, &mut report)
    else {
        return finalize_verification_report(report);
    };

    // Check 4: Independent `W_chat` cold reexecution.
    let chat_verified =
        check_chat_reexec::run_check_4(&policy, &bundle, &restored_host, &mut report);

    // Check 5 & Check 8: Disconnected `W_director` cold reexecution + focus dependency.
    // Runs unconditionally whenever Check 2 (`wal_structural_recovery`) succeeded (`P01`, `P02`, `P03`)!
    let director_verified = check_director_reexec::run_checks_5_and_8(
        &policy,
        &bundle,
        &restored_host,
        #[cfg(any(test, feature = "test-fault-harness"))]
        control,
        &mut report,
    );

    // Check 6: Paginated `W_director` receipt scan, unapplied decoy skip, and exact `W_chat` parent resolution.
    #[cfg(any(test, feature = "test-fault-harness"))]
    let page_size_override = control.history_page_size_override;
    #[cfg(not(any(test, feature = "test-fault-harness")))]
    let page_size_override: Option<usize> = None;

    let parent_resolved = check_parent_entry::run_check_6(
        &policy,
        &bundle,
        &mut restored_host,
        director_verified.as_ref(),
        page_size_override,
        &mut report,
    );

    // Check 7: Award semantics (`derive_floor_award` on reexecuted `W_chat` vs claimed envelope & focus).
    if let (Some(chat_ok), Some(parent_ok)) = (chat_verified.as_ref(), parent_resolved) {
        check_award_law::run_check_7(
            &policy,
            &bundle,
            &restored_host,
            chat_ok,
            &parent_ok,
            director_verified.as_ref(),
            &mut report,
        );
    } else {
        push_check_not_run(
            &mut report,
            7,
            "award_semantics",
            "requires chat_reexecution (Check 4) and exact_parent_resolution (Check 6) to pass",
        );
    }

    // Check 9: Independent dual-world historical anchors (`W_chat` + `W_director`).
    check_anchor::run_check_9(
        &policy,
        chat_verified.as_ref(),
        director_verified.as_ref(),
        &mut report,
    );

    finalize_verification_report(report)
}
