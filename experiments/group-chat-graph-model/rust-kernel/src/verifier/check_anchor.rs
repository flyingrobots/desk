//! Check 6: Out-of-band historical subject tip anchor authenticity.

#![deny(clippy::arithmetic_side_effects)]

use crate::ids::hex32;

use super::check_chat_reexec::ChatReexecVerified;
use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{
    VerificationCheckResultV1, VerificationReportV1, VerificationVerdict, fail_report,
};

pub(super) fn run_check_6(
    policy: &TrustedVerificationPolicyV1,
    chat_verified: &ChatReexecVerified,
    report: &mut VerificationReportV1,
) -> Result<(), Box<VerificationReportV1>> {
    let chat_len = chat_verified.chat_len;
    let verified_chat_tip_commit_hash = chat_verified.verified_chat_tip_commit_hash;
    // =========================================================================
    // CHECK 6: Out-of-Band Historical Subject Tip Anchor Authenticity
    // =========================================================================
    let Some(anchor) = &policy.expected_subject_tip_anchor else {
        return Err(fail_report(
            report,
            VerificationVerdict::Incomplete,
            6,
            "historical_anchor_authenticity",
            "policy.expected_subject_tip_anchor",
            "Some(SubjectHistoricalAnchorV1)",
            "None",
            "bundle replay is self-consistent, but external policy lacks an independent historical subject tip anchor",
        ));
    };

    if chat_len != anchor.expected_frontier_tick {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            6,
            "historical_anchor_authenticity",
            "chat_worldline.tip_frontier_tick",
            anchor.expected_frontier_tick.to_string(),
            chat_len.to_string(),
            "subject worldline tip frontier tick disagreed with out-of-band historical anchor",
        ));
    }
    if chat_verified.chat_tip_state_root != anchor.expected_tip_state_root {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            6,
            "historical_anchor_authenticity",
            "chat_worldline.tip_state_root",
            hex32(&anchor.expected_tip_state_root),
            hex32(&chat_verified.chat_tip_state_root),
            "subject worldline tip state_root disagreed with out-of-band historical anchor",
        ));
    }
    if verified_chat_tip_commit_hash != anchor.expected_tip_commit_hash {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            6,
            "historical_anchor_authenticity",
            "chat_worldline.tip_commit_hash",
            hex32(&anchor.expected_tip_commit_hash),
            hex32(&verified_chat_tip_commit_hash),
            "subject worldline tip commit_hash disagreed with out-of-band historical anchor",
        ));
    }

    report.historical_anchor_verified = true;
    report.verdict = VerificationVerdict::Verified;
    report.checks.push(VerificationCheckResultV1 {
        ordinal: 6,
        check_id: "historical_anchor_authenticity".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "verified against out-of-band historical anchor ({})",
            anchor.anchor_provenance
        ),
    });
    Ok(())
}
