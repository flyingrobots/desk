//! Structured verdict, check result, dependency proof, and report contracts (`VerificationReportV1`).

#![deny(clippy::arithmetic_side_effects)]

use serde::{Deserialize, Serialize};
use warp_core::TickReceiptDisposition;

use crate::award_law::CONTRACT_CMD_RESOLVE_BIDS;
use crate::ids::U64Str;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};

/// Top-level verification verdict (§6, `A.1.7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VerificationVerdict {
    /// All 6 ordered checks passed (`exit 0`).
    Verified,
    /// A structural, cryptographic, causal, semantic, or historical-anchor check failed (`exit 1`).
    Rejected,
    /// Bundle is replay-consistent so far, but required retained evidence or independent policy anchors are missing (`exit 1`).
    Incomplete,
    /// Policy or bundle uses an unknown schema version or unpinned Echo revision (`exit 1`).
    Unsupported,
}

impl VerificationVerdict {
    /// Returns the canonical uppercase string (`"VERIFIED"`, `"REJECTED"`, `"INCOMPLETE"`, `"UNSUPPORTED"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "VERIFIED",
            Self::Rejected => "REJECTED",
            Self::Incomplete => "INCOMPLETE",
            Self::Unsupported => "UNSUPPORTED",
        }
    }
}

/// Exact structured coordinate of the first failing/incomplete check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationFailureDetailV1 {
    /// Stable check identifier (`"policy_and_manifest_compatibility"`, `"cross_worldline_parent_and_award_law"`, etc.).
    pub check_id: String,
    /// Specific field or invariant that failed (`"award.winner_agent_id"`, `"policy.expected_subject_tip_anchor"`, etc.).
    pub field: String,
    /// Expected value under policy / derived law.
    pub expected: String,
    /// Observed value in bundle.
    pub observed: String,
    /// Actionable human/machine explanation.
    pub detail: String,
}

/// Status of an individual ordered verification check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationCheckResultV1 {
    /// 1-based check ordinal (`1..=6`).
    pub ordinal: u32,
    /// Stable check identifier.
    pub check_id: String,
    /// `"passed"`, `"rejected"`, `"incomplete"`, `"unsupported"`, or `"skipped"`.
    pub status: String,
    /// Concise summary of what was verified or why it failed.
    pub summary: String,
}

/// Observed prerequisite arrival order & footprint dependency summary for Check 5 (`Amendment 5`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorDependencyProofV1 {
    /// `"evidence_before_due_time"` (`observeAward -> advanceTime`) or `"due_time_before_evidence"` (`advanceTime -> observeAward`).
    pub prerequisite_arrival_order: String,
    /// 1-based `W_director` tick where `ObservationSlot` was written (`observeAward`).
    pub observation_write_tick: U64Str,
    /// 1-based `W_director` tick where `FocusSlot` was written (`FocusLeaseV1`).
    pub focus_commit_tick: U64Str,
    /// Rule name that committed `FocusLeaseV1` (`"cmd/director/advance_time"` or `"cmd/director/observe_award"`).
    pub focus_committing_rule: String,
    /// True iff `RuleExecutor::observed` footprint on `focus_commit_tick` read the earlier prerequisite's attachment and wrote `FocusSlot`!
    pub observed_footprint_read_write_verified: bool,
    /// True iff re-executing `W_director` with `observeAward` omitted kept `FocusSlot == None` past `due_time_ms`!
    pub counterfactual_omission_kept_focus_none: bool,
}

/// Complete deterministic verification report (`desk.exp.verification_report/v1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationReportV1 {
    /// Report schema (`"desk.exp.verification_report/v1"`).
    pub schema_version: String,
    /// Final verdict (`VERIFIED`, `REJECTED`, `INCOMPLETE`, `UNSUPPORTED`).
    pub verdict: VerificationVerdict,
    /// BLAKE3 digest of the input policy bytes in 64-char hex.
    pub policy_digest_hex: String,
    /// BLAKE3 digest of the input bundle bytes in 64-char hex.
    pub bundle_digest_hex: String,
    /// True iff `optional_bridge_diagnostics` was stripped prior to verification.
    pub bridge_diagnostics_stripped: bool,
    /// True iff original-WAL patch/correlation recovery succeeded (reported separately from rule reexecution!).
    pub original_wal_recovery_passed: bool,
    /// True iff standalone `W_chat` and `W_director` rewrite-rule reexecution from trusted genesis matched all WAL commits!
    pub independent_reexecution_passed: bool,
    /// True iff the bundle's internal replay & WAL commits were self-consistent (even if Check 4 or Check 6 rejected!).
    pub replay_self_consistent: bool,
    /// True iff out-of-band historical subject tip anchors matched (`false` when missing or mismatched).
    pub historical_anchor_verified: bool,
    /// Verified winning agent ID from `derive_floor_award` when Check 4 ran (`"codex"`).
    pub derived_winner_agent_id: Option<String>,
    /// Claimed winning agent ID in `W_director` when Check 4 ran.
    pub claimed_winner_agent_id: Option<String>,
    /// Focused lease ID committed in `W_director` when present (`"w0-lease-3"`).
    pub focused_lease_id: Option<String>,
    /// Check 5 execution dependency evidence across both prerequisite arrival orders.
    pub director_dependency_proof: Option<DirectorDependencyProofV1>,
    /// Ordered outcomes of Checks 1..=6.
    pub checks: Vec<VerificationCheckResultV1>,
    /// Exact coordinate of the first failing/incomplete check (`None` iff `verdict == VERIFIED`).
    pub first_failure: Option<VerificationFailureDetailV1>,
}

pub(super) fn is_applied_resolve_bids(receipt: &warp_core::TickReceipt) -> bool {
    let resolve_a = rule_id_for_name(CMD_RESOLVE_BIDS);
    let resolve_b = rule_id_for_name(CONTRACT_CMD_RESOLVE_BIDS);
    receipt.entries().iter().any(|entry| {
        entry.disposition == TickReceiptDisposition::Applied
            && (entry.rule_id == resolve_a || entry.rule_id == resolve_b)
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal check-failure builder packs verdict, check coordinate, and expected-vs-observed witness strings"
)]
pub(super) fn fail_report(
    base: &mut VerificationReportV1,
    verdict: VerificationVerdict,
    ordinal: u32,
    check_id: &str,
    field: &str,
    expected: impl Into<String>,
    observed: impl Into<String>,
    detail: impl Into<String>,
) -> Box<VerificationReportV1> {
    let exp_s = expected.into();
    let obs_s = observed.into();
    let det_s = detail.into();
    let status_str = match verdict {
        VerificationVerdict::Verified => "passed",
        VerificationVerdict::Rejected => "rejected",
        VerificationVerdict::Incomplete => "incomplete",
        VerificationVerdict::Unsupported => "unsupported",
    };
    base.verdict = verdict;
    base.checks.push(VerificationCheckResultV1 {
        ordinal,
        check_id: check_id.to_owned(),
        status: status_str.to_owned(),
        summary: det_s.clone(),
    });
    base.first_failure = Some(VerificationFailureDetailV1 {
        check_id: check_id.to_owned(),
        field: field.to_owned(),
        expected: exp_s,
        observed: obs_s,
        detail: det_s,
    });
    Box::new(base.clone())
}
