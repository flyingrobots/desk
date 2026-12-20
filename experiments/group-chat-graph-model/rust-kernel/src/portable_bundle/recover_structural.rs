//! Property 1 (WAL structural validity) and Property 2 (acknowledgment coverage) verification.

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

pub(super) fn verify_structural_and_ack(
    bundle: &PresentationEvidenceBundleV1,
) -> Result<
    (
        RecoveryScanReport,
        RecoveredSubmissionIndex,
        WalStructuralValidityReportV1,
        AcknowledgmentCoverageReportV1,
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

    // ---------------------------------------------------------------------
    // PROPERTY 2: Acknowledgment Coverage (distinct from `RecoveryTailPosture::Clean`!)
    // ---------------------------------------------------------------------
    if bundle.acknowledgment_boundary.wal_store_kind != "in_memory" {
        return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
            format!(
                "unsupported wal_store_kind '{}': expected 'in_memory'",
                bundle.acknowledgment_boundary.wal_store_kind
            ),
        ));
    }
    if bundle
        .acknowledgment_boundary
        .strict_filesystem_sync_claimed
    {
        return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
            "in_memory Buffered WAL cannot claim strict_filesystem_sync_claimed=true".to_owned(),
        ));
    }
    for (idx, commit) in commits.iter().enumerate() {
        if matches!(
            commit.durability_mode,
            WalDurabilityMode::StrictFilesystem | WalDurabilityMode::StrictObjectStore
        ) {
            return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                format!(
                    "commit[{idx}] claimed filesystem durability {:?} on in_memory WAL",
                    commit.durability_mode
                ),
            ));
        }
    }

    let ack_commit_set: BTreeSet<Hash> = bundle
        .acknowledgment_boundary
        .acknowledged_commit_digests
        .iter()
        .copied()
        .collect();
    for (idx, tx) in scan.transactions.iter().enumerate() {
        if !ack_commit_set.contains(&tx.commit.commit_digest) {
            return Err(PortableBundleError::UnacknowledgedCommitMarker {
                commit_index: idx,
                commit_digest_hex: hex32(&tx.commit.commit_digest),
            });
        }
    }
    if bundle
        .acknowledgment_boundary
        .acknowledged_commit_digests
        .len()
        != scan.transactions.len()
        || ack_commit_set.len() != scan.transactions.len()
    {
        return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
            "acknowledged_commit_digests contained duplicate or phantom superset digests"
                .to_owned(),
        ));
    }

    let submissions_idx = recover_submission_index(&scan)
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(format!("{e:?}")))?;
    let receipts_idx = recover_receipt_index(&scan)
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(format!("{e:?}")))?;

    let ack_sub_set: BTreeSet<Hash> = bundle
        .acknowledgment_boundary
        .acknowledged_submission_ids
        .iter()
        .copied()
        .collect();
    for (sub_id, _) in submissions_idx.entries() {
        if !ack_sub_set.contains(sub_id) {
            return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                format!("accepted submission {} lacks host ACK", hex32(sub_id)),
            ));
        }
    }
    if bundle
        .acknowledgment_boundary
        .acknowledged_submission_ids
        .len()
        != submissions_idx.len()
        || ack_sub_set.len() != submissions_idx.len()
    {
        return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
            "acknowledged_submission_ids contained duplicate or phantom superset IDs".to_owned(),
        ));
    }
    let ack_ref_set: BTreeSet<Vec<u8>> = bundle
        .acknowledgment_boundary
        .acknowledged_receipt_refs
        .iter()
        .cloned()
        .collect();
    for rref in receipts_idx.receipt_by_submission.values() {
        if !ack_ref_set.contains(rref.to_canonical_bytes().as_slice()) {
            return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                format!(
                    "decided receipt for {} lacks host ACK",
                    hex32(&rref.submission_id)
                ),
            ));
        }
    }
    if bundle
        .acknowledgment_boundary
        .acknowledged_receipt_refs
        .len()
        != receipts_idx.receipt_by_submission.len()
        || ack_ref_set.len() != receipts_idx.receipt_by_submission.len()
    {
        return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
            "acknowledged_receipt_refs contained duplicate or phantom superset refs".to_owned(),
        ));
    }

    let durability_modes: Vec<String> = commits
        .iter()
        .map(|c| format!("{:?}", c.durability_mode))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let ack_report = AcknowledgmentCoverageReportV1 {
        all_commits_acknowledged: true,
        tail_posture_alone_insufficient: true,
        wal_store_kind: bundle.acknowledgment_boundary.wal_store_kind.clone(),
        observed_durability_modes: durability_modes,
        strict_filesystem_sync_claimed: bundle
            .acknowledgment_boundary
            .strict_filesystem_sync_claimed,
        acknowledged_commit_count: commits.len(),
        acknowledged_submission_count: submissions_idx.len(),
        acknowledged_receipt_count: receipts_idx.receipt_by_submission.len(),
        private_sync_watermark_seam:
            "TrustedRuntimeWal::last_synced_commit_digest (private in warp-core 845b531)".to_owned(),
    };

    Ok((scan, submissions_idx, structural_report, ack_report))
}
