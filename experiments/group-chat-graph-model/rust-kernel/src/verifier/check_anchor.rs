//! Check 9 (`historical_anchors`): Independent dual-world historical tip anchors (`W_chat` + `W_director`, `P07`, `INV-25`).

#![deny(clippy::arithmetic_side_effects)]

use crate::ids::hex32;

use super::check_chat_reexec::ChatReexecVerified;
use super::check_director_reexec::DirectorReexecVerified;
use super::trusted_policy::{AnchorOriginKind, TrustedVerificationPolicyV1};
use super::verification_report::{
    VerificationReportV1, push_check_not_run, push_check_pass, record_check_issue,
};

const CHECK_9: &str = "historical_anchors";

#[expect(
    clippy::too_many_lines,
    reason = "evaluates W_chat and W_director independent historical anchors and distinguishes regenerated fixture conformance from external historical commitment"
)]
pub(super) fn run_check_9(
    policy: &TrustedVerificationPolicyV1,
    chat_verified: Option<&ChatReexecVerified>,
    director_verified: Option<&DirectorReexecVerified>,
    report: &mut VerificationReportV1,
) {
    // Evaluate `W_chat` anchor if present:
    if let Some(subj_anchor) = &policy.expected_subject_tip_anchor {
        let Some(chat_ok) = chat_verified else {
            push_check_not_run(
                report,
                9,
                CHECK_9,
                "requires chat_reexecution (Check 4) to pass before comparing subject historical anchor",
            );
            return;
        };
        if chat_ok.chat_len != subj_anchor.expected_frontier_tick {
            record_check_issue(
                report,
                "FAIL",
                9,
                CHECK_9,
                "chat_worldline.tip_frontier_tick",
                subj_anchor.expected_frontier_tick.to_string(),
                chat_ok.chat_len.to_string(),
                "subject worldline tip frontier tick disagreed with out-of-band historical anchor",
            );
            return;
        }
        if chat_ok.chat_tip_state_root != subj_anchor.expected_tip_state_root {
            record_check_issue(
                report,
                "FAIL",
                9,
                CHECK_9,
                "chat_worldline.tip_state_root",
                hex32(&subj_anchor.expected_tip_state_root),
                hex32(&chat_ok.chat_tip_state_root),
                "subject worldline tip state_root disagreed with out-of-band historical anchor",
            );
            return;
        }
        if chat_ok.verified_chat_tip_commit_hash != subj_anchor.expected_tip_commit_hash {
            record_check_issue(
                report,
                "FAIL",
                9,
                CHECK_9,
                "chat_worldline.tip_commit_hash",
                hex32(&subj_anchor.expected_tip_commit_hash),
                hex32(&chat_ok.verified_chat_tip_commit_hash),
                "subject worldline tip commit_hash disagreed with out-of-band historical anchor",
            );
            return;
        }
        report.subject_tip_anchor_verified = true;
    }

    // Evaluate `W_director` anchor if present:
    if let Some(dir_anchor) = &policy.expected_director_tip_anchor {
        let Some(dir_ok) = director_verified.filter(|d| d.check_5_passed) else {
            push_check_not_run(
                report,
                9,
                CHECK_9,
                "requires director_reexecution (Check 5) to pass before comparing director historical anchor",
            );
            return;
        };
        if dir_ok.dir_len != dir_anchor.expected_frontier_tick {
            record_check_issue(
                report,
                "FAIL",
                9,
                CHECK_9,
                "director_worldline.tip_frontier_tick",
                dir_anchor.expected_frontier_tick.to_string(),
                dir_ok.dir_len.to_string(),
                "director worldline tip frontier tick disagreed with out-of-band historical anchor",
            );
            return;
        }
        if dir_ok.dir_tip_state_root != dir_anchor.expected_tip_state_root {
            record_check_issue(
                report,
                "FAIL",
                9,
                CHECK_9,
                "director_worldline.tip_state_root",
                hex32(&dir_anchor.expected_tip_state_root),
                hex32(&dir_ok.dir_tip_state_root),
                "director worldline tip state_root disagreed with out-of-band historical anchor",
            );
            return;
        }
        if dir_ok.verified_dir_tip_commit_hash != dir_anchor.expected_tip_commit_hash {
            record_check_issue(
                report,
                "FAIL",
                9,
                CHECK_9,
                "director_worldline.tip_commit_hash",
                hex32(&dir_anchor.expected_tip_commit_hash),
                hex32(&dir_ok.verified_dir_tip_commit_hash),
                "director worldline tip commit_hash disagreed with out-of-band historical anchor",
            );
            return;
        }
        report.director_tip_anchor_verified = true;
    }

    match (
        policy.expected_subject_tip_anchor.as_ref(),
        policy.expected_director_tip_anchor.as_ref(),
    ) {
        (Some(subj_a), Some(dir_a)) => {
            report.both_anchors_externally_committed = subj_a.anchor_origin
                == AnchorOriginKind::ExternalHistoricalCommitment
                && dir_a.anchor_origin == AnchorOriginKind::ExternalHistoricalCommitment;
            push_check_pass(
                report,
                9,
                CHECK_9,
                format!(
                    "verified dual-world historical anchors (chat={}, director={}, external_commitment={})",
                    subj_a.anchor_provenance,
                    dir_a.anchor_provenance,
                    report.both_anchors_externally_committed
                ),
            );
        }
        (None, _) => {
            record_check_issue(
                report,
                "INCOMPLETE",
                9,
                CHECK_9,
                "policy.expected_subject_tip_anchor",
                "Some(SubjectHistoricalAnchorV1)",
                "None",
                "external policy lacks an independent historical W_chat tip anchor",
            );
        }
        (Some(_), None) => {
            record_check_issue(
                report,
                "INCOMPLETE",
                9,
                CHECK_9,
                "policy.expected_director_tip_anchor",
                "Some(WorldlineHistoricalAnchorV1)",
                "None",
                "external policy verified W_chat subject anchor, but lacks an independent W_director historical tip anchor",
            );
        }
    }
}
