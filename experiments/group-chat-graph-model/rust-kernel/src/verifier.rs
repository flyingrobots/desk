//! Pure standalone verification engine and out-of-band policy minting (`flyingrobots/desk#133`, Gate A.1 §6 & `A.1.7`).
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

pub use self::policy::build_honest_bundle_with_arrival_order;
pub use self::trusted_policy::{
    AnchorPolicy, PrerequisiteOrder, SubjectHistoricalAnchorV1, TrustedVerificationPolicyV1,
};
pub use self::verification_report::{
    DirectorDependencyProofV1, VerificationCheckResultV1, VerificationFailureDetailV1,
    VerificationReportV1, VerificationVerdict,
};

/// Canonical schema version for [`TrustedVerificationPolicyV1`].
pub const VERIFICATION_POLICY_SCHEMA_V1: &str = "desk.exp.verification_policy/v1";
/// Canonical schema version for [`VerificationReportV1`].
pub const VERIFICATION_REPORT_SCHEMA_V1: &str = "desk.exp.verification_report/v1";
/// Hard upper bound (`256 KiB`) on untrusted policy CBOR inputs.
pub const MAX_VERIFICATION_POLICY_BYTES: usize = 256 * 1024;

/// Executes all 6 ordered Gate A.1 §6 verification checks in a fresh context with zero bridge state.
#[must_use]
pub fn verify_bundle_against_policy(
    policy_bytes: &[u8],
    bundle_bytes: &[u8],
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
        historical_anchor_verified: false,
        derived_winner_agent_id: None,
        claimed_winner_agent_id: None,
        focused_lease_id: None,
        director_dependency_proof: None,
        checks: Vec::with_capacity(6),
        first_failure: None,
    };
    let (policy, bundle, mut restored_host) =
        match check_compatibility::run_checks_1_and_2(policy_bytes, bundle_bytes, &mut report) {
            Ok(ok) => ok,
            Err(failed) => return *failed,
        };
    let chat_verified =
        match check_chat_reexec::run_check_3(&policy, &bundle, &restored_host, &mut report) {
            Ok(ok) => ok,
            Err(failed) => return *failed,
        };
    let parent_entry = match check_parent_entry::resolve_director_parent_entry(
        &policy,
        &bundle,
        &mut restored_host,
        chat_verified.chat_wl,
        &mut report,
    ) {
        Ok(ok) => ok,
        Err(failed) => return *failed,
    };
    let parent_verified = match check_award_law::verify_parent_award_law(
        &policy,
        &bundle,
        &restored_host,
        &chat_verified,
        parent_entry,
        &mut report,
    ) {
        Ok(ok) => ok,
        Err(failed) => return *failed,
    };
    if let Err(failed) = check_director_reexec::run_check_5(
        &policy,
        &bundle,
        &restored_host,
        &parent_verified,
        &mut report,
    ) {
        return *failed;
    }
    if let Err(failed) = check_anchor::run_check_6(&policy, &chat_verified, &mut report) {
        return *failed;
    }
    report
}
