//! Reconstructs a fresh `TrustedRuntimeHost` directly from exported WAL frames (zero rule execution).

#![deny(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

use warp_core::{
    Hash, InboxPolicy, IngressEnvelope, IngressSubmissionGeneration, IntentSubmissionRecord,
    PlaybackMode, ProvenanceEntry, ProvenanceStore, ReceiptCorrelationPersistenceRecord,
    TrustedRuntimeHost, WarpId, WitnessedSubmissionPersistenceRecord,
    WitnessedSubmissionPersistenceSnapshot, WorldlineId, WorldlineRuntime, WorldlineState,
    WriterHead, WriterHeadKey,
    causal_wal::{
        RecoveredSubmissionIndex, RecoveryScanReport, TickReceiptRecord,
        WalReceiptCorrelationRecord, WalRecordKind, WalRuntimeStateDeltaRecord,
        WalSubmissionEnvelopeRecord, WalTransactionKind,
    },
    make_head_id,
};

use crate::bootstrap::bootstrap_room_engine;
use crate::director::{build_director_genesis_store, director_root_node_id};
use crate::ids::hex32;
use crate::trusted_host::{
    build_fresh_host_engine, chat_contract_package, director_contract_package,
};

use super::PortableBundleError;
use super::bundle_manifest::PresentationEvidenceBundleV1;

pub(super) struct RestoredWalHost {
    pub(super) restored_host: TrustedRuntimeHost,
    pub(super) chat_wl: WorldlineId,
    pub(super) dir_wl: WorldlineId,
    pub(super) chat_warp_id: WarpId,
    pub(super) dir_warp_id: WarpId,
    pub(super) participant_ids: Vec<String>,
    pub(super) recovered_envelope_count: usize,
    pub(super) provenance_entry_count: usize,
    pub(super) receipt_correlation_count: usize,
}

pub(super) fn restore_fresh_host_from_wal(
    bundle: &PresentationEvidenceBundleV1,
    scan: &RecoveryScanReport,
    submissions_idx: &RecoveredSubmissionIndex,
) -> Result<RestoredWalHost, PortableBundleError> {
    // ---------------------------------------------------------------------
    // PROPERTY 3: Semantic Evidence Recovery Directly From WAL Frames
    //             (ZERO scheduler ticks, ZERO rewrite rule execution!)
    // ---------------------------------------------------------------------
    let mut env_by_sub: BTreeMap<Hash, WalSubmissionEnvelopeRecord> = BTreeMap::new();
    for tx in &scan.transactions {
        for frame in &tx.frames {
            if frame.header.record_kind == WalRecordKind::SubmissionEnvelopeRetained {
                let mat =
                    WalSubmissionEnvelopeRecord::from_payload_bytes(&frame.payload.canonical_bytes)
                        .map_err(|e| {
                            PortableBundleError::SemanticRecoveryFailed(format!(
                                "decode SubmissionEnvelopeRetained: {e:?}"
                            ))
                        })?;
                if env_by_sub.insert(mat.submission_id, mat).is_some() {
                    return Err(PortableBundleError::SemanticRecoveryFailed(
                        "duplicate SubmissionEnvelopeRetained for submission_id".to_owned(),
                    ));
                }
            }
        }
    }

    let mut witnessed_records = Vec::with_capacity(submissions_idx.len());
    for (sub_id, sub_entry) in submissions_idx.entries() {
        let mat = env_by_sub.remove(sub_id).ok_or_else(|| {
            PortableBundleError::MissingRetainedMaterial {
                coordinate: format!("submission:{}", hex32(sub_id)),
                detail: format!("missing SubmissionEnvelopeRetained for {}", hex32(sub_id)),
            }
        })?;
        if mat.canonical_envelope_digest != sub_entry.acceptance.canonical_envelope_digest
            || mat.submission_generation == 0
        {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "SubmissionEnvelopeRetained digest/generation mismatch".to_owned(),
            ));
        }
        let envelope =
            IngressEnvelope::from_retained_bytes(&mat.retained_envelope_bytes).map_err(|e| {
                PortableBundleError::SemanticRecoveryFailed(format!(
                    "IngressEnvelope::from_retained_bytes: {e}"
                ))
            })?;
        if envelope.ingress_id() != sub_entry.acceptance.canonical_envelope_digest {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "decoded IngressEnvelope::ingress_id mismatch".to_owned(),
            ));
        }
        witnessed_records.push(WitnessedSubmissionPersistenceRecord {
            submission: IntentSubmissionRecord {
                submission_id: *sub_id,
                ingress_id: sub_entry.acceptance.canonical_envelope_digest,
                head_key: mat.head_key,
                submission_generation: IngressSubmissionGeneration::from_raw(
                    mat.submission_generation,
                ),
            },
            envelope,
        });
    }
    if !env_by_sub.is_empty() {
        return Err(PortableBundleError::SemanticRecoveryFailed(
            "orphan SubmissionEnvelopeRetained frame lacked accepted submission entry".to_owned(),
        ));
    }
    let recovered_envelope_count = witnessed_records.len();
    let witnessed_snapshot = WitnessedSubmissionPersistenceSnapshot::new(witnessed_records);

    let mut provenance_entries: Vec<ProvenanceEntry> = Vec::new();
    let mut receipt_correlations: Vec<ReceiptCorrelationPersistenceRecord> = Vec::new();

    for tx in &scan.transactions {
        if tx.commit.transaction_kind != WalTransactionKind::SchedulerTick {
            continue;
        }
        let state_delta_idx = tx
            .frames
            .iter()
            .position(|f| f.header.record_kind == WalRecordKind::RuntimeStateDeltaRecorded)
            .ok_or_else(|| PortableBundleError::MissingRetainedMaterial {
                coordinate: format!("tx:{}", hex32(&tx.commit.transaction_id.as_hash())),
                detail: "SchedulerTick missing RuntimeStateDeltaRecorded frame".to_owned(),
            })?;
        if state_delta_idx.saturating_add(1) != tx.frames.len() {
            return Err(PortableBundleError::WalStructuralInvalid(format!(
                "SchedulerTick tx:{} contains {} unexpected trailing frame(s) after RuntimeStateDeltaRecorded",
                hex32(&tx.commit.transaction_id.as_hash()),
                tx.frames
                    .len()
                    .saturating_sub(state_delta_idx.saturating_add(1))
            )));
        }
        let state_delta_frame = &tx.frames[state_delta_idx];
        let raw_delta_bytes = &state_delta_frame.payload.canonical_bytes;
        if raw_delta_bytes.len() == 32 && !raw_delta_bytes.starts_with(b"EPRV") {
            return Err(PortableBundleError::MissingRetainedMaterial {
                coordinate: format!(
                    "tx:{}/lsn:{}",
                    hex32(&tx.commit.transaction_id.as_hash()),
                    state_delta_frame.header.lsn.as_u64()
                ),
                detail: "RuntimeStateDeltaRecorded retained 32-byte digest only without replayable ProvenanceEntry bytes".to_owned(),
            });
        }
        let state_delta =
            WalRuntimeStateDeltaRecord::from_payload_bytes(raw_delta_bytes).map_err(|e| {
                PortableBundleError::WalStructuralInvalid(format!(
                    "corrupt WalRuntimeStateDeltaRecord payload: {e}"
                ))
            })?;
        let entry = state_delta.provenance_entry().clone();
        let head_key = entry.head_key.ok_or_else(|| {
            PortableBundleError::SemanticRecoveryFailed(
                "ProvenanceEntry missing head_key".to_owned(),
            )
        })?;

        let mut idx: usize = 0;
        while idx < state_delta_idx {
            let next_idx = idx.checked_add(1).ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("index overflow".to_owned())
            })?;
            let rf = tx.frames.get(idx).ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("missing receipt frame".to_owned())
            })?;
            let cf = tx.frames.get(next_idx).ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("missing correlation frame".to_owned())
            })?;
            if rf.header.record_kind != WalRecordKind::TickReceiptRecorded
                || cf.header.record_kind != WalRecordKind::ReceiptCorrelationRecorded
            {
                return Err(PortableBundleError::SemanticRecoveryFailed(
                    "unexpected frame layout inside SchedulerTick".to_owned(),
                ));
            }
            let tick_rec = TickReceiptRecord::from_payload_bytes(&rf.payload.canonical_bytes)
                .map_err(|e| {
                    PortableBundleError::SemanticRecoveryFailed(format!(
                        "decode TickReceiptRecord: {e:?}"
                    ))
                })?;
            let corr_rec =
                WalReceiptCorrelationRecord::from_payload_bytes(&cf.payload.canonical_bytes)
                    .map_err(|e| {
                        PortableBundleError::SemanticRecoveryFailed(format!(
                            "decode WalReceiptCorrelationRecord: {e:?}"
                        ))
                    })?;
            if tick_rec.receipt_ref != corr_rec.receipt_ref
                || tick_rec.receipt_ref.receipt_content_digest != state_delta.receipt_digest()
            {
                return Err(PortableBundleError::SemanticRecoveryFailed(
                    "TickReceiptRecord / WalReceiptCorrelationRecord / state_delta mismatch"
                        .to_owned(),
                ));
            }
            receipt_correlations.push(ReceiptCorrelationPersistenceRecord {
                submission_id: tick_rec.receipt_ref.submission_id,
                ticket_digest: tick_rec.receipt_ref.ticket_digest,
                causal_receipt_ref: tick_rec.receipt_ref,
                head_key,
                commit_global_tick: entry.commit_global_tick,
                worldline_tick_after: tick_rec.receipt_ref.worldline_tick_after,
                tick_receipt_digest: tick_rec.receipt_ref.receipt_content_digest,
                commit_hash: entry.expected.commit_hash,
                contract: state_delta.contract().cloned(),
                causal_parent_receipts: corr_rec.causal_parent_receipts,
            });
            idx = idx.checked_add(2).ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("index step overflow".to_owned())
            })?;
        }
        provenance_entries.push(entry);
    }

    // Construct fresh genesis runtime & host with ZERO shared state and ZERO rule execution!
    let mut sorted_seeds = bundle.participant_seeds.clone();
    sorted_seeds.sort_by_key(|p| p.seat);
    let participant_ids: Vec<String> = sorted_seeds
        .iter()
        .map(|p| p.participant_id.clone())
        .collect();
    let (chat_warp_id, _, chat_genesis_state, _) = bootstrap_room_engine(
        &bundle.room_id,
        &bundle.room_title,
        &sorted_seeds,
        &bundle.floor_policy,
    )
    .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
    let chat_wl = WorldlineId::from_bytes(bundle.chat_worldline.worldline_id);
    let (dir_warp_id, d_store) = build_director_genesis_store(&bundle.director_config)
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
    let dir_genesis_state = WorldlineState::from_root_store(d_store, director_root_node_id())
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
    let dir_wl = WorldlineId::from_bytes(bundle.director_worldline.worldline_id);

    if chat_genesis_state.state_root() != bundle.chat_worldline.genesis_state_root {
        return Err(PortableBundleError::SemanticRecoveryFailed(
            "W_chat genesis state_root mismatch".to_owned(),
        ));
    }
    if dir_genesis_state.state_root() != bundle.director_worldline.genesis_state_root {
        return Err(PortableBundleError::SemanticRecoveryFailed(
            "W_director genesis state_root mismatch".to_owned(),
        ));
    }

    let mut fresh_runtime = WorldlineRuntime::new();
    fresh_runtime
        .register_worldline(chat_wl, chat_genesis_state)
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
    fresh_runtime
        .register_writer_head(WriterHead::with_routing(
            WriterHeadKey {
                worldline_id: chat_wl,
                head_id: make_head_id("default"),
            },
            PlaybackMode::Play,
            InboxPolicy::AcceptAll,
            None,
            true,
        ))
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
    fresh_runtime
        .register_worldline(dir_wl, dir_genesis_state)
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
    fresh_runtime
        .register_writer_head(WriterHead::with_routing(
            WriterHeadKey {
                worldline_id: dir_wl,
                head_id: make_head_id("default"),
            },
            PlaybackMode::Play,
            InboxPolicy::AcceptAll,
            None,
            true,
        ))
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

    let mut fresh_host = TrustedRuntimeHost::new(fresh_runtime, build_fresh_host_engine())
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
    fresh_host
        .register_contract_package(chat_contract_package())
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
    fresh_host
        .register_contract_package(director_contract_package())
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

    let mut parts = fresh_host.into_parts();
    parts
        .runtime_mut()
        .restore_witnessed_submission_persistence(witnessed_snapshot)
        .map_err(|e| {
            PortableBundleError::SemanticRecoveryFailed(format!(
                "restore_witnessed_submission_persistence: {e}"
            ))
        })?;
    for entry in &provenance_entries {
        parts
            .provenance_mut()
            .append_local_commit(entry.clone())
            .map_err(|e| {
                PortableBundleError::SemanticRecoveryFailed(format!("append_local_commit: {e}"))
            })?;
    }
    let mut restored_rt = parts.runtime().clone();
    restored_rt
        .restore_causal_runtime_history(
            parts.provenance(),
            &provenance_entries,
            &receipt_correlations,
        )
        .map_err(|e| {
            PortableBundleError::SemanticRecoveryFailed(format!(
                "restore_causal_runtime_history: {e}"
            ))
        })?;
    *parts.runtime_mut() = restored_rt;
    let restored_host = TrustedRuntimeHost::from_parts(parts);
    Ok(RestoredWalHost {
        restored_host,
        chat_wl,
        dir_wl,
        chat_warp_id,
        dir_warp_id,
        participant_ids,
        recovered_envelope_count,
        provenance_entry_count: provenance_entries.len(),
        receipt_correlation_count: receipt_correlations.len(),
    })
}
