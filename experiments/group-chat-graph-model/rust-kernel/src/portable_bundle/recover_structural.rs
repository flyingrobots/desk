//! Property 1 (WAL structural validity) and Property 2 (acknowledgment evidence) evaluation (`P08`, `P09`).

#![deny(clippy::arithmetic_side_effects)]

use std::collections::BTreeSet;

use warp_core::{
    Hash,
    causal_wal::{
        RecoveredSubmissionIndex, RecoveryAccessMode, RecoveryScanReport, RecoveryTailPosture,
        WalDurabilityMode, WalFrame, WalTransactionCommit, recover_from_frames_and_commits,
        recover_receipt_index, recover_submission_index,
    },
};

use crate::ids::{U64Str, hex32};

use super::PortableBundleError;
use super::bundle_manifest::{
    PortableWalCommitV1, PortableWalFrameV1, PresentationEvidenceBundleV1,
};
use super::portability_report::{AcknowledgmentCoverageReportV1, WalStructuralValidityReportV1};

#[expect(
    clippy::too_many_lines,
    reason = "evaluates WAL structural scan first, then separates submission coverage, receipt coverage, producer testimony, independent storage ACK, and durability posture"
)]
pub(super) fn verify_structural_and_ack(
    bundle: &PresentationEvidenceBundleV1,
) -> Result<
    (
        RecoveryScanReport,
        RecoveredSubmissionIndex,
        WalStructuralValidityReportV1,
        AcknowledgmentCoverageReportV1,
        Option<PortableBundleError>,
    ),
    PortableBundleError,
> {
    let frames: Vec<WalFrame> = bundle
        .wal_frames
        .iter()
        .map(PortableWalFrameV1::to_wal_frame)
        .collect::<Result<Vec<_>, _>>()?;
    let commits: Vec<WalTransactionCommit> = bundle
        .wal_commits
        .iter()
        .map(PortableWalCommitV1::to_wal_commit)
        .collect::<Result<Vec<_>, _>>()?;

    // ---------------------------------------------------------------------
    // PROPERTY 1: WAL Structural Validity (`recover_from_frames_and_commits`)
    // ---------------------------------------------------------------------
    if !frames
        .windows(2)
        .all(|pair| pair[0].header.lsn < pair[1].header.lsn)
    {
        return Err(PortableBundleError::WalStructuralInvalid(
            "wal_frames must be in strictly increasing LSN order".to_owned(),
        ));
    }
    let mut prev_commit_digest: Option<Hash> = None;
    for (idx, commit) in commits.iter().enumerate() {
        if commit.expected_digest() != commit.commit_digest {
            return Err(PortableBundleError::WalStructuralInvalid(format!(
                "commit[{idx}] digest mismatch"
            )));
        }
        if let Some(expected_prev) = prev_commit_digest
            && commit.previous_committed_transaction_digest != expected_prev
        {
            return Err(PortableBundleError::WalStructuralInvalid(format!(
                "commit[{idx}] previous_committed_transaction_digest chain broken"
            )));
        }
        prev_commit_digest = Some(commit.commit_digest);
    }

    let scan = recover_from_frames_and_commits(&frames, &commits, RecoveryAccessMode::ReadOnly)
        .map_err(|e| PortableBundleError::WalStructuralInvalid(format!("{e:?}")))?;
    if scan.tail_posture != RecoveryTailPosture::Clean {
        return Err(PortableBundleError::WalStructuralInvalid(format!(
            "uncommitted WAL tail frames detected: {:?}",
            scan.tail_posture
        )));
    }
    let last_committed_lsn = commits.last().map_or(0, |c| c.last_lsn.as_u64());
    let structural_report = WalStructuralValidityReportV1 {
        valid: true,
        frame_count: frames.len(),
        committed_transaction_count: scan.transactions.len(),
        last_committed_lsn: U64Str(last_committed_lsn),
        tail_posture: format!("{:?}", scan.tail_posture),
    };

    let submissions_idx = recover_submission_index(&scan)
        .map_err(|e| PortableBundleError::WalStructuralInvalid(format!("{e:?}")))?;
    let receipts_idx = recover_receipt_index(&scan)
        .map_err(|e| PortableBundleError::WalStructuralInvalid(format!("{e:?}")))?;

    // ---------------------------------------------------------------------
    // PROPERTY 2: Acknowledgment Evidence (kept non-suppressing so Check 3 is
    //             evaluated distinctly from Check 2 WAL structural recovery! `P08`)
    // ---------------------------------------------------------------------
    let durability_modes: Vec<String> = commits
        .iter()
        .map(|c| format!("{:?}", c.durability_mode))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut ack_issue: Option<PortableBundleError> = None;

    if bundle.acknowledgment_boundary.wal_store_kind != "in_memory" {
        ack_issue = Some(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
            format!(
                "unsupported wal_store_kind '{}': expected 'in_memory'",
                bundle.acknowledgment_boundary.wal_store_kind
            ),
        ));
    } else if bundle
        .acknowledgment_boundary
        .strict_filesystem_sync_claimed
    {
        ack_issue = Some(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
            "in_memory Buffered WAL cannot claim strict_filesystem_sync_claimed=true".to_owned(),
        ));
    } else {
        for (idx, commit) in commits.iter().enumerate() {
            if matches!(
                commit.durability_mode,
                WalDurabilityMode::StrictFilesystem | WalDurabilityMode::StrictObjectStore
            ) {
                ack_issue = Some(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                    format!(
                        "commit[{idx}] claimed filesystem durability {:?} on in_memory WAL",
                        commit.durability_mode
                    ),
                ));
                break;
            }
        }
    }

    // Optional producer-reported commit digests: NEVER treated as independent storage ACK (`P08`)!
    // If present (e.g., in synthetic negative controls), validate for missing/extra/duplicate entries.
    let reported_commits = &bundle.acknowledgment_boundary.acknowledged_commit_digests;
    let independent_commit_ack_status = if reported_commits.is_empty() {
        "unknown_in_public_api".to_owned()
    } else {
        let ack_commit_set: BTreeSet<Hash> = reported_commits.iter().copied().collect();
        if ack_issue.is_none() {
            for (idx, tx) in scan.transactions.iter().enumerate() {
                if !ack_commit_set.contains(&tx.commit.commit_digest) {
                    ack_issue = Some(PortableBundleError::UnacknowledgedCommitMarker {
                        commit_index: idx,
                        commit_digest_hex: hex32(&tx.commit.commit_digest),
                    });
                    break;
                }
            }
        }
        if ack_issue.is_none()
            && (reported_commits.len() != scan.transactions.len()
                || ack_commit_set.len() != scan.transactions.len())
        {
            ack_issue = Some(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                "acknowledged_commit_digests contained duplicate or phantom superset digests"
                    .to_owned(),
            ));
        }
        "producer_self_reported_only_not_independent".to_owned()
    };

    let ack_subs = &bundle.acknowledgment_boundary.acknowledged_submission_ids;
    let ack_refs = &bundle.acknowledgment_boundary.acknowledged_receipt_refs;

    let testimony_completely_absent =
        !submissions_idx.is_empty() && ack_subs.is_empty() && ack_refs.is_empty();

    let submission_coverage = if testimony_completely_absent {
        "absent_producer_testimony".to_owned()
    } else {
        let ack_sub_set: BTreeSet<Hash> = ack_subs.iter().copied().collect();
        let mut missing_sub: Option<String> = None;
        for (sub_id, _) in submissions_idx.entries() {
            if !ack_sub_set.contains(sub_id) {
                missing_sub = Some(hex32(sub_id));
                break;
            }
        }
        if let Some(sub_hex) = missing_sub {
            if ack_issue.is_none() {
                ack_issue = Some(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                    format!("accepted submission {sub_hex} lacks producer handle ACK"),
                ));
            }
            "unacknowledged_wal_submissions_present".to_owned()
        } else if ack_subs.len() != submissions_idx.len()
            || ack_sub_set.len() != submissions_idx.len()
        {
            if ack_issue.is_none() {
                ack_issue = Some(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                    "acknowledged_submission_ids contained duplicate or phantom superset IDs"
                        .to_owned(),
                ));
            }
            "contradictory_extra_or_duplicate".to_owned()
        } else {
            "all_wal_submissions_covered_by_producer_handles".to_owned()
        }
    };

    let receipt_coverage = if testimony_completely_absent {
        "absent_producer_testimony".to_owned()
    } else {
        let ack_ref_set: BTreeSet<Vec<u8>> = ack_refs.iter().cloned().collect();
        let mut missing_rec: Option<String> = None;
        for rref in receipts_idx.receipt_by_submission.values() {
            if !ack_ref_set.contains(rref.to_canonical_bytes().as_slice()) {
                missing_rec = Some(hex32(&rref.submission_id));
                break;
            }
        }
        if let Some(sub_hex) = missing_rec {
            if ack_issue.is_none() {
                ack_issue = Some(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                    format!("decided receipt for {sub_hex} lacks producer outcome ACK"),
                ));
            }
            "unacknowledged_wal_receipts_present".to_owned()
        } else if ack_refs.len() != receipts_idx.receipt_by_submission.len()
            || ack_ref_set.len() != receipts_idx.receipt_by_submission.len()
        {
            if ack_issue.is_none() {
                ack_issue = Some(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                    "acknowledged_receipt_refs contained duplicate or phantom superset refs"
                        .to_owned(),
                ));
            }
            "contradictory_extra_or_duplicate".to_owned()
        } else {
            "all_wal_receipts_covered_by_producer_outcomes".to_owned()
        }
    };

    if testimony_completely_absent && ack_issue.is_none() {
        ack_issue = Some(PortableBundleError::AbsentAcknowledgmentTestimony(
            "WAL is structurally clean, but producer supplied zero submission/receipt ACK testimony"
                .to_owned(),
        ));
    }

    let handles_cover_all = submission_coverage
        == "all_wal_submissions_covered_by_producer_handles"
        && receipt_coverage == "all_wal_receipts_covered_by_producer_outcomes"
        && ack_issue.is_none();

    let producer_testimony_status = if testimony_completely_absent {
        "absent".to_owned()
    } else if submission_coverage == "unacknowledged_wal_submissions_present"
        || receipt_coverage == "unacknowledged_wal_receipts_present"
        || matches!(
            ack_issue,
            Some(PortableBundleError::UnacknowledgedCommitMarker { .. })
        )
    {
        "unacknowledged_gap".to_owned()
    } else if ack_issue.is_some() {
        "contradictory".to_owned()
    } else {
        "consistent".to_owned()
    };

    let ack_report = AcknowledgmentCoverageReportV1 {
        independent_commit_ack_established: false,
        producer_handles_cover_submissions_and_receipts: handles_cover_all,
        submission_coverage,
        receipt_coverage,
        producer_testimony_status,
        independent_commit_ack_status,
        durable_storage_posture: "in_memory_only_no_filesystem_durability".to_owned(),
        tail_posture_alone_insufficient: true,
        wal_store_kind: bundle.acknowledgment_boundary.wal_store_kind.clone(),
        observed_durability_modes: durability_modes,
        strict_filesystem_sync_claimed: bundle
            .acknowledgment_boundary
            .strict_filesystem_sync_claimed,
        committed_transaction_count: commits.len(),
        producer_reported_commit_digest_count: reported_commits.len(),
        acknowledged_submission_count: if handles_cover_all {
            submissions_idx.len()
        } else {
            ack_subs.len()
        },
        acknowledged_receipt_count: if handles_cover_all {
            receipts_idx.receipt_by_submission.len()
        } else {
            ack_refs.len()
        },
        private_sync_watermark_seam:
            "TrustedRuntimeWal::last_synced_commit_digest (private in warp-core 845b531)"
                .to_owned(),
    };

    Ok((
        scan,
        submissions_idx,
        structural_report,
        ack_report,
        ack_issue,
    ))
}
