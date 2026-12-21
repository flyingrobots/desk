//! `PresentationEvidenceBundleV1::export_from_trusted_host` and provenance projection helpers.

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    Hash, InstalledInvocationEvidence, ProvenanceStore, TickReceiptDisposition, TrustedRuntimeHost,
    WorldlineId, WorldlineTick, causal_wal::RecoveryTailPosture,
};

use crate::award_law::{CONTRACT_CMD_RESOLVE_BIDS, warp_state_root};
use crate::bootstrap::default_room_participants;
use crate::ids::{U64Str, hex32};
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};
use crate::trusted_causal::ProjectedCausalHistoryEntryV1;
use crate::trusted_host::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX, DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX, TrustedGateA1Host,
};

use super::bundle_manifest::{
    AcknowledgmentBoundaryV1, BridgeDiagnosticsSectionV1, BundleContractIdentityV1,
    BundleWorldlineManifestV1, PortableWalCommitV1, PortableWalFrameV1,
    PresentationEvidenceBundleV1,
};
use super::{
    MAX_BUNDLE_WAL_COMMITS, MAX_BUNDLE_WAL_FRAMES, PINNED_ECHO_REVISION_HEX,
    PRESENTATION_BUNDLE_SCHEMA_V1, PortableBundleError,
};

pub(super) fn tip_commit_hash_for(
    host: &TrustedRuntimeHost,
    wl: WorldlineId,
    frontier_tick: WorldlineTick,
) -> Result<Hash, PortableBundleError> {
    if frontier_tick == WorldlineTick::ZERO {
        return Ok([0; 32]);
    }
    let last_tick = frontier_tick.checked_sub(1).ok_or_else(|| {
        PortableBundleError::ExportPreconditionFailed("frontier_tick underflow".to_owned())
    })?;
    let summary = host
        .provenance()
        .commit_summary(wl, last_tick)
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    Ok(summary.commit.commit_hash)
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

pub(super) fn project_recovered_history_entry(
    entry: &warp_core::CausalReceiptHistoryEntry,
) -> ProjectedCausalHistoryEntryV1 {
    let op_id = entry.contract.as_ref().and_then(|ev| match ev {
        InstalledInvocationEvidence::LegacyContract(rec) => Some(rec.op_id),
        _ => None,
    });
    ProjectedCausalHistoryEntryV1 {
        worldline_id_hex: hex32(entry.receipt_ref.worldline_id.as_bytes()),
        submission_id_hex: hex32(&entry.submission_id),
        worldline_tick_after: U64Str(entry.receipt_ref.worldline_tick_after.as_u64()),
        commit_global_tick: U64Str(entry.receipt_ref.commit_global_tick.as_u64()),
        commit_hash_hex: hex32(&entry.receipt_ref.commit_hash),
        receipt_content_digest_hex: hex32(&entry.receipt_ref.receipt_content_digest),
        receipt_ref_hex: hex::encode(entry.receipt_ref.to_canonical_bytes()),
        contract_op_id: op_id,
        causal_parent_receipt_refs_hex: entry
            .causal_parent_receipts
            .iter()
            .map(|r| hex::encode(r.to_canonical_bytes()))
            .collect(),
    }
}

impl PresentationEvidenceBundleV1 {
    /// Exports a completed [`TrustedGateA1Host`] session into a canonical [`PresentationEvidenceBundleV1`].
    ///
    /// # Errors
    ///
    /// Returns [`PortableBundleError`] if `W_director` or the in-memory runtime WAL is inactive or non-quiescent.
    #[expect(
        clippy::too_many_lines,
        reason = "validates clean WAL boundary and serializes frames, commits, and acknowledgment set"
    )]
    pub fn export_from_trusted_host(
        host: &TrustedGateA1Host,
        bridge_diagnostics: Option<BridgeDiagnosticsSectionV1>,
    ) -> Result<Self, PortableBundleError> {
        let dir_wl = host.director_worldline_id().ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("W_director not configured".to_owned())
        })?;
        let dir_wid = host.director_warp_id().ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("W_director warp_id missing".to_owned())
        })?;
        let dir_cfg = host.director_config().cloned().ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("W_director config missing".to_owned())
        })?;
        let wal = host.inner_host().runtime_wal().ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("in-memory WAL not active".to_owned())
        })?;

        // Verify read-only WAL recovery is healthy & clean before exporting!
        let live_recovery = wal
            .recover_read_only()
            .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
        if live_recovery.certificate.tail_posture != RecoveryTailPosture::Clean {
            return Err(PortableBundleError::ExportPreconditionFailed(format!(
                "cannot export bundle with non-clean WAL tail {:?}",
                live_recovery.certificate.tail_posture
            )));
        }

        let frames = wal.frames();
        let commits = wal.commits();
        if frames.len() > MAX_BUNDLE_WAL_FRAMES {
            return Err(PortableBundleError::CollectionExceedsCap {
                field: "wal_frames",
                actual: frames.len(),
                limit: MAX_BUNDLE_WAL_FRAMES,
            });
        }
        if commits.len() > MAX_BUNDLE_WAL_COMMITS {
            return Err(PortableBundleError::CollectionExceedsCap {
                field: "wal_commits",
                actual: commits.len(),
                limit: MAX_BUNDLE_WAL_COMMITS,
            });
        }

        let chat_wl = host.chat_worldline_id();
        let chat_frontier = host
            .inner_host()
            .runtime()
            .worldlines()
            .get(&chat_wl)
            .ok_or_else(|| {
                PortableBundleError::ExportPreconditionFailed("missing W_chat".to_owned())
            })?;
        let dir_frontier = host
            .inner_host()
            .runtime()
            .worldlines()
            .get(&dir_wl)
            .ok_or_else(|| {
                PortableBundleError::ExportPreconditionFailed("missing W_director".to_owned())
            })?;

        let chat_genesis_root = warp_state_root(chat_frontier.state().initial_state())
            .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
        let dir_genesis_root = warp_state_root(dir_frontier.state().initial_state())
            .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;

        let chat_tip_tick = chat_frontier.frontier_tick();
        let dir_tip_tick = dir_frontier.frontier_tick();
        let chat_tip_commit = tip_commit_hash_for(host.inner_host(), chat_wl, chat_tip_tick)?;
        let dir_tip_commit = tip_commit_hash_for(host.inner_host(), dir_wl, dir_tip_tick)?;

        let (chat_pkg_id_hex, dir_pkg_id_opt) = host.installed_package_ids_hex();
        let dir_pkg_id_hex = dir_pkg_id_opt.ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("missing director package id".to_owned())
        })?;

        let mut ack_subs = Vec::with_capacity(host.ticketed_receipts().len());
        let mut ack_refs = Vec::with_capacity(host.ticketed_receipts().len());
        for rec in host.ticketed_receipts() {
            let sub_vec = hex::decode(&rec.submission_id_hex)
                .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
            let sub_hash: Hash = sub_vec.try_into().map_err(|_| {
                PortableBundleError::ExportPreconditionFailed("bad submission_id hex".to_owned())
            })?;
            let ref_bytes = hex::decode(&rec.causal_receipt_ref_hex)
                .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
            ack_subs.push(sub_hash);
            ack_refs.push(ref_bytes);
        }
        // P08: Do NOT self-copy `wal.commits()` into `acknowledged_commit_digests`!
        // `TrustedRuntimeWal::last_synced_commit_digest` is private in `warp-core` 845b531, and
        // `InMemoryWalStore` has no independent storage ACK watermark beyond producer handles/outcomes.
        let ack_commits: Vec<Hash> = Vec::new();

        Ok(Self {
            schema_version: PRESENTATION_BUNDLE_SCHEMA_V1.to_owned(),
            echo_revision: PINNED_ECHO_REVISION_HEX.to_owned(),
            room_id: "synth-lab-123".to_owned(),
            room_title: "Synth Lab Group Chat".to_owned(),
            participant_seeds: default_room_participants(),
            floor_policy: host.policy().clone(),
            director_config: dir_cfg.clone(),
            chat_package: BundleContractIdentityV1 {
                package_name: "desk-exp-group-chat".to_owned(),
                package_version: "0.1.0".to_owned(),
                schema_sha256_hex: CHAT_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
                artifact_hash_hex: CHAT_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
                package_id_hex: chat_pkg_id_hex,
            },
            director_package: BundleContractIdentityV1 {
                package_name: "desk-exp-presentation-director".to_owned(),
                package_version: "0.1.0".to_owned(),
                schema_sha256_hex: DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
                artifact_hash_hex: DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
                package_id_hex: dir_pkg_id_hex,
            },
            chat_worldline: BundleWorldlineManifestV1 {
                branch_name: host.chat_branch_name().to_owned(),
                worldline_id: *chat_wl.as_bytes(),
                warp_id: host.chat_warp_id().0,
                genesis_state_root: chat_genesis_root,
                tip_frontier_tick: chat_tip_tick.as_u64(),
                tip_state_root: chat_frontier.state().state_root(),
                tip_commit_hash: chat_tip_commit,
            },
            director_worldline: BundleWorldlineManifestV1 {
                branch_name: dir_cfg.director_worldline_id,
                worldline_id: *dir_wl.as_bytes(),
                warp_id: dir_wid.0,
                genesis_state_root: dir_genesis_root,
                tip_frontier_tick: dir_tip_tick.as_u64(),
                tip_state_root: dir_frontier.state().state_root(),
                tip_commit_hash: dir_tip_commit,
            },
            wal_frames: frames
                .iter()
                .map(PortableWalFrameV1::from_wal_frame)
                .collect(),
            wal_commits: commits
                .iter()
                .map(PortableWalCommitV1::from_wal_commit)
                .collect(),
            acknowledgment_boundary: AcknowledgmentBoundaryV1 {
                wal_store_kind: "in_memory".to_owned(),
                strict_filesystem_sync_claimed: false,
                acknowledged_submission_ids: ack_subs,
                acknowledged_receipt_refs: ack_refs,
                acknowledged_commit_digests: ack_commits,
            },
            optional_bridge_diagnostics: bridge_diagnostics,
        })
    }

    /// Returns a clone of this bundle with `optional_bridge_diagnostics` stripped (`None`).
    #[must_use]
    pub fn without_bridge_diagnostics(&self) -> Self {
        let mut copy = self.clone();
        copy.optional_bridge_diagnostics = None;
        copy
    }
}
