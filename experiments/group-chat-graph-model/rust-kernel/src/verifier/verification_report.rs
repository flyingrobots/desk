//! Structured verdict, 9-check results, ordered per-world replay comparison traces, and report contracts (`VerificationReportV1`).

#![deny(clippy::arithmetic_side_effects)]

use serde::{Deserialize, Serialize};
use warp_core::TickReceiptDisposition;

use crate::award_law::CONTRACT_CMD_RESOLVE_BIDS;
use crate::ids::U64Str;
use crate::portable_bundle::AcknowledgmentCoverageReportV1;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};

#[cfg(any(test, feature = "test-fault-harness"))]
use warp_core::Hash;

/// Ordered specification of all 9 non-suppressing Gate A.1 verification checks (§3).
pub const ALL_VERIFICATION_CHECKS: [(u32, &str); 9] = [
    (1, "policy_and_manifest_compatibility"),
    (2, "wal_structural_recovery"),
    (3, "acknowledgment_evidence"),
    (4, "chat_reexecution"),
    (5, "director_reexecution"),
    (6, "exact_parent_resolution"),
    (7, "award_semantics"),
    (8, "focus_dependency"),
    (9, "historical_anchors"),
];

/// Top-level verification verdict (§6, `A.1.7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VerificationVerdict {
    /// All 9 checks passed, including dual-world (`W_chat` + `W_director`) independent historical anchors (`exit 0`).
    Verified,
    /// A structural, cryptographic, replay, causal, semantic, or historical-anchor check failed (`exit 1`).
    Rejected,
    /// Bundle passed every runnable check so far, but required retained evidence, ACK testimony, or dual-world historical anchors are missing (`exit 1`).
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

/// Exact structured coordinate of a failing or incomplete check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationFailureDetailV1 {
    /// 1-based check ordinal (`1..=9`).
    pub ordinal: u32,
    /// Stable check identifier (`"award_semantics"`, `"director_reexecution"`, `"historical_anchors"`, etc.).
    pub check_id: String,
    /// Check outcome tier (`"FAIL"`, `"INCOMPLETE"`, `"UNSUPPORTED"`).
    pub status: String,
    /// Specific field or invariant that failed (`"award.winner_agent_id"`, `"director_tick_state_root"`, etc.).
    pub field: String,
    /// Expected value under policy / derived law / recorded WAL.
    pub expected: String,
    /// Observed value in bundle or reexecution.
    pub observed: String,
    /// Actionable human/machine explanation.
    pub detail: String,
}

/// Status of an individual ordered verification check (`1..=9`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationCheckResultV1 {
    /// 1-based check ordinal (`1..=9`).
    pub ordinal: u32,
    /// Stable check identifier.
    pub check_id: String,
    /// Canonical status (`"PASS"`, `"FAIL"`, `"NOT_RUN"`, `"INCOMPLETE"`, or `"UNSUPPORTED"`).
    pub status: String,
    /// Explicit reason when `status == "NOT_RUN"`.
    pub not_run_reason: Option<String>,
    /// Concise summary of what was verified or why it failed/was skipped.
    pub summary: String,
}

/// Per-tick comparison record produced during standalone `W_chat` or `W_director` rule reexecution (§3, §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayTickComparisonRowV1 {
    /// 1-based worldline tick (`WorldlineTick` after commit).
    pub worldline_tick: u64,
    /// Attributed witnessed `submission_id`s in 64-char hex.
    pub submission_ids_hex: Vec<String>,
    /// Decoded EINT `op_id`s (`0` if non-EINT payload).
    pub eint_op_ids: Vec<u32>,
    /// Expected `(rule_id_hex, disposition)` decisions from WAL-recovered `TickReceipt`.
    pub expected_rule_decisions: Vec<String>,
    /// Actual `(rule_id_hex, disposition)` decisions from standalone `Engine::commit_with_state`.
    pub actual_rule_decisions: Vec<String>,
    /// Expected `state_root` from WAL-recovered provenance entry (64-char hex).
    pub expected_state_root_hex: String,
    /// Actual `state_root` from standalone rule execution (64-char hex; reflects comparator control in `P02`/`P03`).
    pub actual_state_root_hex: String,
    /// Expected attributed `TickReceipt` digest from WAL provenance (64-char hex).
    pub expected_attributed_receipt_digest_hex: String,
    /// Standalone unattributed `Engine::commit_with_state` `TickReceipt` digest (64-char hex; rule entries compared directly).
    pub standalone_receipt_digest_hex: String,
    /// Expected `WorldlineTickPatchV1` digest from WAL provenance (64-char hex).
    pub expected_patch_digest_hex: String,
    /// Actual `WarpTickPatchV1` digest from standalone rule execution (64-char hex).
    pub actual_patch_digest_hex: String,
    /// Expected `commit_hash` from WAL-recovered `commit_summary` (64-char hex).
    pub expected_commit_hash_hex: String,
    /// Recomputed `commit_hash` via `compute_commit_hash_for_receipt` binding actual `state_root` + actual `patch_digest` + retained attributed receipt (64-char hex).
    pub recomputed_commit_hash_hex: String,
    /// True iff rule decisions, `state_root`, `patch_digest`, patch ops, and `commit_hash` all matched!
    pub matched: bool,
}

/// Complete ordered replay trace for one worldline (`W_chat` or `W_director`, §3 & §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldReplayTraceV1 {
    /// Worldline branch name (`"w0"` or `"w_director"`).
    pub branch_name: String,
    /// Expected committed tick count from WAL provenance.
    pub expected_tick_count: u64,
    /// Actual reexecuted tick count on standalone `Engine`.
    pub actual_tick_count: u64,
    /// Number of ticks that diverged (`0` iff every tick matched).
    pub discrepancy_count: usize,
    /// Explicit note documenting how runtime attribution / `GlobalTick` scheduling basis relates to standalone `Engine::commit_with_state`.
    pub scheduling_basis_note: String,
    /// Ordered per-tick comparison records (`1..=actual_tick_count`).
    pub rows: Vec<ReplayTickComparisonRowV1>,
}

/// Observed prerequisite arrival order & footprint dependency summary for Check 8 (`focus_dependency`).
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
    /// True iff `RuleExecutor::observed` footprint (and direct same-step EINT input validation when `obs_t == foc_t`) verified both prerequisites!
    pub observed_footprint_read_write_verified: bool,
    /// True iff direct same-step EINT input payload matched `ObservedFloorAwardV1` and `FocusLeaseV1` when `obs_t == foc_t` (or `true` when `obs_t < foc_t` read stored `ObservationSlot`).
    pub same_step_or_stored_input_validated: bool,
    /// True iff re-executing `W_director` with `observeAward` omitted kept `FocusSlot == None` past `due_time_ms`!
    pub counterfactual_omission_kept_focus_none: bool,
}

/// Complete deterministic verification report (`desk.exp.verification_report/v1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "verification report exposes distinct machine-readable boolean flags for WAL recovery, replay consistency, causal protocol, and per-world historical anchors"
)]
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
    /// True iff original-WAL structural & patch/correlation recovery succeeded (`Check 2 == PASS`).
    pub original_wal_recovery_passed: bool,
    /// True iff standalone `W_chat` and `W_director` reexecution AND focus dependency passed (`Checks 4, 5, 8 == PASS`).
    pub independent_reexecution_passed: bool,
    /// True iff BOTH `W_chat` and `W_director` completed non-vacuous standalone reexecution with zero discrepancies (`Checks 4 & 5 == PASS`, never hardcoded on early exit! `P01`, `P02`).
    pub replay_self_consistent: bool,
    /// True iff Checks `1..=8` all passed (preserving narrower verified result when historical anchors are partial/omitted! `P07`).
    pub causal_protocol_verified: bool,
    /// True iff `expected_subject_tip_anchor` (`W_chat`) was provided and matched WAL provenance + reexecuted state.
    pub subject_tip_anchor_verified: bool,
    /// True iff `expected_director_tip_anchor` (`W_director`) was provided and matched WAL provenance + reexecuted state.
    pub director_tip_anchor_verified: bool,
    /// True iff independent historical anchors covered BOTH `W_chat` and `W_director` and matched (`Check 9 == PASS`).
    pub historical_anchor_verified: bool,
    /// True iff dual-world anchors matched (either `regenerated_reference_fixture` or `external_historical_commitment`, `INV-25`).
    pub fixture_conformance_verified: bool,
    /// True iff all 9 checks passed AND both `W_chat` and `W_director` anchors carry `AnchorOriginKind::ExternalHistoricalCommitment` (`INV-25` §5!).
    pub authenticated_historical_performance: bool,
    /// True iff both matched anchors carried `AnchorOriginKind::ExternalHistoricalCommitment`.
    pub both_anchors_externally_committed: bool,
    /// Explicit verified claim scope (`Some("authenticated_historical_performance")`, `Some("subject_anchored_causal_focus")`, `Some("unanchored_causal_protocol")`, or `None` on failure).
    pub verified_claim_scope: Option<String>,
    /// Verified winning agent ID from `derive_floor_award` on `W_chat` when Check 7 ran (`"codex"`).
    pub derived_winner_agent_id: Option<String>,
    /// Claimed winning agent ID in `W_director`'s consumed envelope when Check 6 ran (`"agy"` in `P01`).
    pub claimed_winner_agent_id: Option<String>,
    /// Observed winning agent ID reproduced in standalone `W_director` `ObservationSlot` during Check 5 (`"agy"` in `P01`).
    pub reexecuted_director_observed_winner: Option<String>,
    /// Focused winning agent ID reproduced in standalone `W_director` `FocusLeaseV1` during Check 5 (`"agy"` in `P01`).
    pub reexecuted_director_focus_winner: Option<String>,
    /// Focused lease ID reproduced in standalone `W_director` `FocusLeaseV1` during Check 5 (`"w0-lease-3"`).
    pub focused_lease_id: Option<String>,
    /// Separated 5-field acknowledgment evidence report from Check 3 (`P08`).
    pub acknowledgment_evidence: Option<AcknowledgmentCoverageReportV1>,
    /// Complete ordered `W_chat` replay comparison trace from Check 4 (`P01`, `P02`, §5).
    pub chat_replay_trace: Option<WorldReplayTraceV1>,
    /// Complete ordered `W_director` replay comparison trace from Check 5 (`P01`, `P02`, §5).
    pub director_replay_trace: Option<WorldReplayTraceV1>,
    /// Check 8 execution dependency evidence across both prerequisite arrival orders.
    pub director_dependency_proof: Option<DirectorDependencyProofV1>,
    /// Ordered outcomes of all 9 checks (`PASS`, `FAIL`, `NOT_RUN`, `INCOMPLETE`, `UNSUPPORTED`).
    pub checks: Vec<VerificationCheckResultV1>,
    /// Deterministic primary diagnosis explaining `verdict` (`None` iff `verdict == VERIFIED`).
    pub first_failure: Option<VerificationFailureDetailV1>,
    /// Complete ordered list of all failing or incomplete checks recorded during non-suppressing execution (`P02`).
    pub all_failures: Vec<VerificationFailureDetailV1>,
}

/// Non-shipped comparator control used strictly by `P02`, `P03`, and `P06` tests to exercise
/// replay-comparator divergence and page-size-1 cursor traversal through the real production aggregation path.
#[cfg(any(test, feature = "test-fault-harness"))]
#[derive(Default)]
pub struct ReplayComparatorControl<'a> {
    /// Optional post-execution actual `state_root` substitution on `W_director` at `(1-based tick, substituted_root, hit_counter)`.
    pub mutate_director_actual_root_at_tick: Option<(u64, Hash, &'a std::cell::Cell<usize>)>,
    /// Cursor page size override for `causal_receipt_history` (`None` uses default `32`).
    pub history_page_size_override: Option<usize>,
}

pub(super) fn is_applied_resolve_bids_with_floor_mutation(
    receipt: &warp_core::TickReceipt,
    ops: &[warp_core::WarpOp],
) -> bool {
    let resolve_a = rule_id_for_name(CMD_RESOLVE_BIDS);
    let resolve_b = rule_id_for_name(CONTRACT_CMD_RESOLVE_BIDS);
    let rule_applied = receipt.entries().iter().any(|entry| {
        entry.disposition == TickReceiptDisposition::Applied
            && (entry.rule_id == resolve_a || entry.rule_id == resolve_b)
    });
    if !rule_applied {
        return false;
    }
    let fl_node = crate::schema::floor_node_id();
    ops.iter().any(|op| {
        matches!(
            op,
            warp_core::WarpOp::SetAttachment { key, value: Some(_) }
                if matches!(key.owner, warp_core::AttachmentOwner::Node(nk) if nk.local_id == fl_node)
        )
    })
}

pub(super) fn push_check_pass(
    report: &mut VerificationReportV1,
    ordinal: u32,
    check_id: &str,
    summary: impl Into<String>,
) {
    report.checks.push(VerificationCheckResultV1 {
        ordinal,
        check_id: check_id.to_owned(),
        status: "PASS".to_owned(),
        not_run_reason: None,
        summary: summary.into(),
    });
}

pub(super) fn push_check_not_run(
    report: &mut VerificationReportV1,
    ordinal: u32,
    check_id: &str,
    reason: impl Into<String>,
) {
    let r = reason.into();
    report.checks.push(VerificationCheckResultV1 {
        ordinal,
        check_id: check_id.to_owned(),
        status: "NOT_RUN".to_owned(),
        not_run_reason: Some(r.clone()),
        summary: format!("not run: {r}"),
    });
}

#[expect(
    clippy::too_many_arguments,
    reason = "records non-suppressing check outcome and structured failure witness together"
)]
pub(super) fn record_check_issue(
    report: &mut VerificationReportV1,
    status: &str,
    ordinal: u32,
    check_id: &str,
    field: &str,
    expected: impl Into<String>,
    observed: impl Into<String>,
    detail: impl Into<String>,
) {
    let exp_s = expected.into();
    let obs_s = observed.into();
    let det_s = detail.into();
    report.checks.push(VerificationCheckResultV1 {
        ordinal,
        check_id: check_id.to_owned(),
        status: status.to_owned(),
        not_run_reason: None,
        summary: det_s.clone(),
    });
    report.all_failures.push(VerificationFailureDetailV1 {
        ordinal,
        check_id: check_id.to_owned(),
        status: status.to_owned(),
        field: field.to_owned(),
        expected: exp_s,
        observed: obs_s,
        detail: det_s,
    });
}

pub(super) fn append_remaining_not_run(
    report: &mut VerificationReportV1,
    from_ordinal: u32,
    reason: &str,
) {
    for (ord, cid) in ALL_VERIFICATION_CHECKS {
        if ord >= from_ordinal && !report.checks.iter().any(|c| c.ordinal == ord) {
            push_check_not_run(report, ord, cid, reason);
        }
    }
}

pub(super) fn finalize_verification_report(
    mut report: VerificationReportV1,
) -> VerificationReportV1 {
    report.checks.sort_by_key(|c| c.ordinal);
    report.all_failures.sort_by_key(|f| f.ordinal);

    let check_passed = |ord: u32| {
        report
            .checks
            .iter()
            .any(|c| c.ordinal == ord && c.status == "PASS")
    };

    let chat_non_vacuous = check_passed(4)
        && report
            .chat_replay_trace
            .as_ref()
            .is_some_and(|t| t.actual_tick_count > 0 && t.discrepancy_count == 0);
    let dir_non_vacuous = check_passed(5)
        && report
            .director_replay_trace
            .as_ref()
            .is_some_and(|t| t.actual_tick_count > 0 && t.discrepancy_count == 0);

    report.original_wal_recovery_passed = check_passed(2);
    report.replay_self_consistent = chat_non_vacuous && dir_non_vacuous;
    report.independent_reexecution_passed = report.replay_self_consistent && check_passed(8);
    report.causal_protocol_verified = (1..=8).all(check_passed);
    report.historical_anchor_verified = check_passed(9)
        && report.subject_tip_anchor_verified
        && report.director_tip_anchor_verified;
    report.fixture_conformance_verified =
        report.causal_protocol_verified && report.historical_anchor_verified;
    report.authenticated_historical_performance =
        report.fixture_conformance_verified && report.both_anchors_externally_committed;

    report.verified_claim_scope = if report.authenticated_historical_performance {
        Some("authenticated_historical_performance".to_owned())
    } else if report.fixture_conformance_verified {
        Some("dual_world_regenerated_fixture_conformance".to_owned())
    } else if report.causal_protocol_verified && report.subject_tip_anchor_verified {
        Some("subject_anchored_causal_focus".to_owned())
    } else if report.causal_protocol_verified {
        Some("unanchored_causal_protocol".to_owned())
    } else {
        None
    };

    let has_status = |s: &str| report.checks.iter().any(|c| c.status == s);
    report.verdict = if has_status("UNSUPPORTED") {
        VerificationVerdict::Unsupported
    } else if has_status("FAIL") {
        VerificationVerdict::Rejected
    } else if has_status("INCOMPLETE") || has_status("NOT_RUN") {
        VerificationVerdict::Incomplete
    } else {
        VerificationVerdict::Verified
    };

    let target_failure_status = match report.verdict {
        VerificationVerdict::Verified => None,
        VerificationVerdict::Unsupported => Some("UNSUPPORTED"),
        VerificationVerdict::Rejected => Some("FAIL"),
        VerificationVerdict::Incomplete => Some("INCOMPLETE"),
    };
    report.first_failure = target_failure_status.and_then(|st| {
        report
            .all_failures
            .iter()
            .find(|f| f.status == st)
            .cloned()
            .or_else(|| report.all_failures.first().cloned())
    });

    report
}
