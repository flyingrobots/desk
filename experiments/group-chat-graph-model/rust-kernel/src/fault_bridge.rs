//! Thirteen deterministic Gate A.1 §7 lying-bridge interventions, live fail-closed guard reports,
//! and isolated non-demo permissive consumer harness (`flyingrobots/desk#134`, `A.1.8`).
//!
//! **Shipping safety invariant:** The permissive ticketed bypass (`build_permissive_lying_bundle_for_verifier_test`)
//! is a standalone offline bundle generator used strictly to test `echo-presentation-verify` against a
//! committed semantic lie where ordinary `W_director` replay agrees. It is NEVER wired into
//! `GroupChatKernel` or `init_chat`: the shipping demo kernel uses `observe_director_award_with_verified_parent`
//! exclusively and withholds focus fail-closed on any semantic mismatch.

mod agy_control;
mod bundle_builders;
mod interventions;

use serde::{Deserialize, Serialize};

pub use crate::trusted_causal::{LyingBridgeAttemptReportV1, attempt_live_lying_bridge_on_host};
use crate::verifier::{AnchorPolicy, TrustedVerificationPolicyV1, VerificationReportV1};

pub use self::agy_control::build_agy_legally_wins_control_policy_and_bundle;
pub use self::bundle_builders::{
    build_corrupt_eprv_bundle_for_verifier_test, build_permissive_lying_bundle_for_verifier_test,
    build_real_deferred_sync_unacknowledged_bundle_for_verifier_test,
    build_truncated_retention_bundle_for_verifier_test,
};

/// Machine-readable result for one row of the Gate A.1 §7 thirteen-intervention matrix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyingBridgeInterventionOutcomeV1 {
    /// 1-based §7 table row number (`1..=13`).
    pub row_number: u32,
    /// Stable snake_case intervention identifier.
    pub intervention_id: String,
    /// Summary of the intervention from §7.
    pub description: String,
    /// True iff all required live and offline assertions for this row passed.
    pub passed: bool,
    /// Live boundary outcome summary (`"focus_committed"`, `"rejected_no_consumer_commit"`, `"frozen_no_focus"`, etc.).
    pub live_guard_outcome: String,
    /// Offline `echo-presentation-verify` verdict when a committed bundle applies (`Some("VERIFIED" | "REJECTED" | "INCOMPLETE")`).
    pub offline_verifier_verdict: Option<String>,
    /// Exact first-failing check and field when offline verification rejected or returned incomplete.
    pub offline_first_failure: Option<String>,
    /// Key structured evidence fields proving the row's invariant.
    pub evidence: serde_json::Value,
}

/// Complete §7 matrix execution output including exported reference bundles for offline CLI & browser verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateA1InterventionSuiteV1 {
    /// True iff all 13 rows passed.
    pub all_thirteen_passed: bool,
    /// Ordered outcomes for §7 rows `1..=13`.
    pub rows: Vec<LyingBridgeInterventionOutcomeV1>,
    /// Headline live Lying Bridge inspection record (green parent check + red `derive_floor_award` check + focus withheld).
    pub headline_live_attempt: LyingBridgeAttemptReportV1,
    /// Offline `VerificationReportV1` on `lying-permissive` (replay agrees, Check 4 `REJECTED` naming `expected=codex, observed=agy`).
    pub permissive_lying_offline_report: VerificationReportV1,
    /// Offline `VerificationReportV1` on `truncated` (`INCOMPLETE` naming missing retained state delta without claiming absence).
    pub truncated_retention_offline_report: VerificationReportV1,
    /// Offline `VerificationReportV1` on `agy-control` against its own out-of-band policy (`VERIFIED` focusing Agy's new lease).
    pub agy_legally_wins_verified_report: VerificationReportV1,
    /// Offline `VerificationReportV1` on `agy-control` against the original wallet policy (`REJECTED` at historical anchor Check 6).
    pub agy_against_wallet_policy_rejected_report: VerificationReportV1,
}

/// Executes all 13 Gate A.1 §7 lying-bridge interventions and returns the complete machine-readable matrix.
///
/// # Errors
///
/// Returns an error string if any unexpected runtime failure occurs.
pub fn run_all_thirteen_lying_bridge_interventions() -> Result<GateA1InterventionSuiteV1, String> {
    let sid = "a1-8-matrix";
    let wallet_policy =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Anchored)?;
    let wallet_policy_bytes = wallet_policy.to_canonical_cbor()?;
    let mut rows = Vec::with_capacity(13);
    let ctx14 = interventions::run_rows_1_to_4(sid, &wallet_policy_bytes, &mut rows)?;
    let ctx58 = interventions::run_rows_5_to_8(
        sid,
        &wallet_policy_bytes,
        ctx14.codex_ref,
        ctx14.r2_award_ref,
        &mut rows,
    )?;
    let tail = interventions::run_rows_9_to_13(
        sid,
        &wallet_policy,
        &wallet_policy_bytes,
        &ctx14.honest_a,
        ctx14.codex_ref,
        &ctx58.honest_cbor,
        &mut rows,
    )?;
    let all_ok = rows.iter().all(|r| r.passed);
    Ok(GateA1InterventionSuiteV1 {
        all_thirteen_passed: all_ok,
        rows,
        headline_live_attempt: ctx14.headline_live,
        permissive_lying_offline_report: ctx14.perm_rep,
        truncated_retention_offline_report: ctx58.trunc_rep,
        agy_legally_wins_verified_report: tail.agy_verified_rep,
        agy_against_wallet_policy_rejected_report: tail.agy_vs_wallet_rep,
    })
}
