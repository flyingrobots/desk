//! Non-demo offline bundle generators (`lying-permissive` and `truncated` retention controls).

use warp_core::{
    IngressCausalParent,
    causal_wal::{
        AffectedFrontier, AffectedFrontierKind, PayloadCodecId, PayloadSchemaId,
        WalAppendAuthority, WalDurabilityMode, WalFrame, WalRecordKind, WalSegmentId,
        WalTransactionBuilder, WalTransactionCommit, WalTransactionId, WalTransactionKind,
        WriterEpochId,
    },
};

use crate::portable_bundle::{
    BridgeDiagnosticsSectionV1, PortableWalCommitV1, PortableWalFrameV1,
    PresentationEvidenceBundleV1,
};
use crate::trusted_host::TrustedGateA1Host;
use crate::verifier::{PrerequisiteOrder, build_honest_bundle_with_arrival_order};

/// Builds the isolated non-demo `lying-permissive` bundle (real Codex `CausalTickReceiptRef` parent +
/// canonical `agy` payload admitted with genuine fresh ticketing so ordinary `W_director` replay agrees
/// while `echo-presentation-verify` Check 4 returns `REJECTED`).
///
/// # Errors
///
/// Returns an error string if bundle generation fails.
pub fn build_permissive_lying_bundle_for_verifier_test(
    session_id: &str,
) -> Result<Vec<u8>, String> {
    let mut host =
        TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
    let (_, codex_award_ref) = host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let (honest_bound, _) = host
        .export_ticketed_bound_award(0, "req-permissive-lie", codex_award_ref)
        .map_err(|e| e.to_string())?;

    let mut lying_bound = honest_bound;
    lying_bound.award.winner_agent_id = "agy".to_owned();
    let lying_cbor = lying_bound.to_canonical_cbor().map_err(|e| e.to_string())?;

    // Bypass ONLY the host-side `derive_floor_award` precheck (`observe_director_award_ticketed`)
    // while using 100% genuine `TrustedRuntimeHost` ticketing + genuine `CausalTickReceiptRef` parent!
    host.observe_director_award_ticketed(
        &lying_cbor,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_award_ref,
        }],
    )
    .map_err(|e| e.to_string())?;
    host.advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;

    let bundle = PresentationEvidenceBundleV1::export_from_trusted_host(
        &host,
        Some(BridgeDiagnosticsSectionV1 {
            delivery_summary: "isolated_permissive_test_harness:lying_winner_agy".to_owned(),
            delivery_attempt_count: 1,
        }),
    )
    .map_err(|e| e.to_string())?;
    bundle.to_canonical_cbor().map_err(|e| e.to_string())
}

/// Builds a structurally valid bundle whose parent `WalRuntimeStateDeltaRecord` was truncated to a
/// 32-byte digest-only record (`RuntimeStateDeltaRecorded` without replayable entry bytes) so
/// `echo-presentation-verify` returns `INCOMPLETE` rather than falsely claiming absence (`REJECTED`).
///
/// # Errors
///
/// Returns an error string if bundle construction fails.
pub fn build_truncated_retention_bundle_for_verifier_test(
    session_id: &str,
) -> Result<Vec<u8>, String> {
    let honest_bytes =
        build_honest_bundle_with_arrival_order(session_id, PrerequisiteOrder::EvidenceFirst)?;
    let mut bundle = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes)
        .map_err(|e| e.to_string())?;

    let orig_frames: Vec<WalFrame> = bundle
        .wal_frames
        .iter()
        .map(PortableWalFrameV1::to_wal_frame)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let orig_commits: Vec<WalTransactionCommit> = bundle
        .wal_commits
        .iter()
        .map(PortableWalCommitV1::to_wal_commit)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    // Find the `SchedulerTick` commit for `W_chat` Round 3 award (the last `SchedulerTick` before `W_director` intake)
    let target_tx_idx = orig_commits
        .iter()
        .enumerate()
        .filter(|(_, c)| c.transaction_kind == WalTransactionKind::SchedulerTick)
        .nth(15)
        .map(|(i, _)| i)
        .ok_or_else(|| "missing 16th SchedulerTick commit".to_owned())?;

    let mut rebuilt_frames: Vec<WalFrame> = Vec::with_capacity(orig_frames.len());
    let mut rebuilt_commits: Vec<WalTransactionCommit> = Vec::with_capacity(orig_commits.len());

    let mut prev_frame_digest = orig_frames
        .first()
        .map_or([0; 32], |f| f.header.previous_frame_digest);
    let mut prev_commit_digest = orig_commits
        .first()
        .map_or([0; 32], |c| c.previous_committed_transaction_digest);

    for (tx_idx, orig_commit) in orig_commits.iter().enumerate() {
        let tx_frames: Vec<&WalFrame> = orig_frames
            .iter()
            .filter(|f| {
                f.header.transaction_id == orig_commit.transaction_id
                    && f.header.lsn >= orig_commit.first_lsn
                    && f.header.lsn <= orig_commit.last_lsn
            })
            .collect();
        let f0 = tx_frames
            .first()
            .ok_or_else(|| "empty tx frames".to_owned())?;

        if tx_idx < target_tx_idx {
            for f in &tx_frames {
                prev_frame_digest = f.digest();
                rebuilt_frames.push((*f).clone());
            }
            prev_commit_digest = orig_commit.commit_digest;
            rebuilt_commits.push(orig_commit.clone());
            continue;
        }

        let authority = match orig_commit.transaction_kind {
            WalTransactionKind::SubmissionIntake => WalAppendAuthority::SubmissionIntake,
            WalTransactionKind::SchedulerTick => WalAppendAuthority::TrustedScheduler,
            _ => WalAppendAuthority::RuntimeControl,
        };
        let frontier_kind = match orig_commit.transaction_kind {
            WalTransactionKind::SubmissionIntake => AffectedFrontierKind::SubmissionQueue,
            _ => AffectedFrontierKind::ReceiptIndex,
        };
        let mut builder = WalTransactionBuilder::new(
            WriterEpochId::from_hash(orig_commit.writer_epoch.as_hash()),
            WalSegmentId::from_raw(f0.header.segment_id.as_u64()),
            WalTransactionId::from_hash(orig_commit.transaction_id.as_hash()),
            orig_commit.transaction_kind,
            authority,
            orig_commit.first_lsn,
            prev_frame_digest,
            prev_commit_digest,
            WalDurabilityMode::Buffered,
            PayloadCodecId::from_hash(f0.header.payload_codec_id.as_hash()),
            PayloadSchemaId::from_hash(f0.header.payload_schema_id.as_hash()),
            f0.header.payload_schema_version,
            f0.header.canonical_encoding_version,
            f0.header.digest_domain,
        );

        for f in &tx_frames {
            if tx_idx == target_tx_idx
                && f.header.record_kind == WalRecordKind::RuntimeStateDeltaRecorded
            {
                // Replace replayable `WalRuntimeStateDeltaRecord` with a 32-byte digest-only payload!
                let digest_only = blake3::hash(&f.payload.canonical_bytes);
                builder
                    .push_record(
                        WalRecordKind::RuntimeStateDeltaRecorded,
                        digest_only.as_bytes().to_vec(),
                    )
                    .map_err(|e| format!("{e:?}"))?;
            } else {
                builder
                    .push_record(f.header.record_kind, f.payload.canonical_bytes.clone())
                    .map_err(|e| format!("{e:?}"))?;
            }
        }

        let committed = builder
            .commit(vec![AffectedFrontier {
                kind: frontier_kind,
                before_digest: [0; 32],
                after_digest: [0x5A; 32],
            }])
            .map_err(|e| format!("{e:?}"))?;
        if let Some(last_f) = committed.frames.last() {
            prev_frame_digest = last_f.digest();
        }
        prev_commit_digest = committed.commit.commit_digest;
        rebuilt_frames.extend(committed.frames);
        rebuilt_commits.push(committed.commit);
    }

    bundle.acknowledgment_boundary.acknowledged_commit_digests = Vec::new();
    bundle.wal_frames = rebuilt_frames
        .iter()
        .map(PortableWalFrameV1::from_wal_frame)
        .collect();
    bundle.wal_commits = rebuilt_commits
        .iter()
        .map(PortableWalCommitV1::from_wal_commit)
        .collect();
    bundle.optional_bridge_diagnostics = None;
    bundle.to_canonical_cbor().map_err(|e| e.to_string())
}

/// Builds a structurally valid WAL bundle whose replayable `EPRV` state-delta payload (> 32 bytes)
/// is corrupted in place (with valid recomputed frame & commit checksums) so `wal_structural_recovery`
/// returns `REJECTED` rather than `INCOMPLETE` (`P04`).
///
/// # Errors
///
/// Returns an error string if bundle construction fails.
pub fn build_corrupt_eprv_bundle_for_verifier_test(session_id: &str) -> Result<Vec<u8>, String> {
    let honest_bytes =
        build_honest_bundle_with_arrival_order(session_id, PrerequisiteOrder::EvidenceFirst)?;
    let mut bundle = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes)
        .map_err(|e| e.to_string())?;

    let orig_frames: Vec<WalFrame> = bundle
        .wal_frames
        .iter()
        .map(PortableWalFrameV1::to_wal_frame)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let orig_commits: Vec<WalTransactionCommit> = bundle
        .wal_commits
        .iter()
        .map(PortableWalCommitV1::to_wal_commit)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let target_tx_idx = orig_commits
        .iter()
        .enumerate()
        .filter(|(_, c)| c.transaction_kind == WalTransactionKind::SchedulerTick)
        .nth(15)
        .map(|(i, _)| i)
        .ok_or_else(|| "missing 16th SchedulerTick commit".to_owned())?;

    let mut rebuilt_frames: Vec<WalFrame> = Vec::with_capacity(orig_frames.len());
    let mut rebuilt_commits: Vec<WalTransactionCommit> = Vec::with_capacity(orig_commits.len());
    let mut prev_frame_digest = orig_frames
        .first()
        .map_or([0; 32], |f| f.header.previous_frame_digest);
    let mut prev_commit_digest = orig_commits
        .first()
        .map_or([0; 32], |c| c.previous_committed_transaction_digest);

    for (tx_idx, orig_commit) in orig_commits.iter().enumerate() {
        let tx_frames: Vec<&WalFrame> = orig_frames
            .iter()
            .filter(|f| {
                f.header.transaction_id == orig_commit.transaction_id
                    && f.header.lsn >= orig_commit.first_lsn
                    && f.header.lsn <= orig_commit.last_lsn
            })
            .collect();
        let f0 = tx_frames
            .first()
            .ok_or_else(|| "empty tx frames".to_owned())?;

        if tx_idx < target_tx_idx {
            for f in &tx_frames {
                prev_frame_digest = f.digest();
                rebuilt_frames.push((*f).clone());
            }
            prev_commit_digest = orig_commit.commit_digest;
            rebuilt_commits.push(orig_commit.clone());
            continue;
        }

        let authority = match orig_commit.transaction_kind {
            WalTransactionKind::SubmissionIntake => WalAppendAuthority::SubmissionIntake,
            WalTransactionKind::SchedulerTick => WalAppendAuthority::TrustedScheduler,
            _ => WalAppendAuthority::RuntimeControl,
        };
        let frontier_kind = match orig_commit.transaction_kind {
            WalTransactionKind::SubmissionIntake => AffectedFrontierKind::SubmissionQueue,
            _ => AffectedFrontierKind::ReceiptIndex,
        };
        let mut builder = WalTransactionBuilder::new(
            WriterEpochId::from_hash(orig_commit.writer_epoch.as_hash()),
            WalSegmentId::from_raw(f0.header.segment_id.as_u64()),
            WalTransactionId::from_hash(orig_commit.transaction_id.as_hash()),
            orig_commit.transaction_kind,
            authority,
            orig_commit.first_lsn,
            prev_frame_digest,
            prev_commit_digest,
            WalDurabilityMode::Buffered,
            PayloadCodecId::from_hash(f0.header.payload_codec_id.as_hash()),
            PayloadSchemaId::from_hash(f0.header.payload_schema_id.as_hash()),
            f0.header.payload_schema_version,
            f0.header.canonical_encoding_version,
            f0.header.digest_domain,
        );

        for f in &tx_frames {
            if tx_idx == target_tx_idx
                && f.header.record_kind == WalRecordKind::RuntimeStateDeltaRecorded
            {
                // Corrupt a >32-byte replayable state-delta record in place (`len != 32` -> corrupt EPRV -> REJECTED!)
                let mut corrupted_bytes = f.payload.canonical_bytes.clone();
                let mid = corrupted_bytes.len() / 2;
                corrupted_bytes[mid] ^= 0xFF;
                builder
                    .push_record(WalRecordKind::RuntimeStateDeltaRecorded, corrupted_bytes)
                    .map_err(|e| format!("{e:?}"))?;
            } else {
                builder
                    .push_record(f.header.record_kind, f.payload.canonical_bytes.clone())
                    .map_err(|e| format!("{e:?}"))?;
            }
        }

        let committed = builder
            .commit(vec![AffectedFrontier {
                kind: frontier_kind,
                before_digest: [0; 32],
                after_digest: [0x5A; 32],
            }])
            .map_err(|e| format!("{e:?}"))?;
        if let Some(last_f) = committed.frames.last() {
            prev_frame_digest = last_f.digest();
        }
        prev_commit_digest = committed.commit.commit_digest;
        rebuilt_frames.extend(committed.frames);
        rebuilt_commits.push(committed.commit);
    }

    bundle.acknowledgment_boundary.acknowledged_commit_digests = Vec::new();
    bundle.wal_frames = rebuilt_frames
        .iter()
        .map(PortableWalFrameV1::from_wal_frame)
        .collect();
    bundle.wal_commits = rebuilt_commits
        .iter()
        .map(PortableWalCommitV1::from_wal_commit)
        .collect();
    bundle.optional_bridge_diagnostics = None;
    bundle.to_canonical_cbor().map_err(|e| e.to_string())
}

/// Produces a real committed-but-unacknowledged WAL transaction via `warp-core`'s
/// `submit_intents_with_runtime_wal_ack(vec![valid_env, invalid_env])`, where `valid_env` commits
/// into a structurally `Clean` WAL before `invalid_env` aborts batch handle return (`P08`, `INV-26`).
///
/// # Errors
///
/// Returns an error string if setup fails.
pub fn build_real_deferred_sync_unacknowledged_bundle_for_verifier_test(
    session_id: &str,
) -> Result<Vec<u8>, String> {
    use warp_core::{IngressEnvelope, IngressTarget, WorldlineId, make_intent_kind};

    let mut host =
        TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
    let (_, award_ref) = host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let (_, award_bytes) = host
        .export_ticketed_bound_award(0, "req-scene-04-export", award_ref)
        .map_err(|e| e.to_string())?;
    host.observe_director_award_with_verified_parent(
        &award_bytes,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: award_ref,
        }],
    )
    .map_err(|e| e.to_string())?;
    host.advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;

    let pre_bundle = PresentationEvidenceBundleV1::export_from_trusted_host(&host, None)
        .map_err(|e| e.to_string())?;
    let acked_subs_before = pre_bundle
        .acknowledgment_boundary
        .acknowledged_submission_ids;
    let acked_refs_before = pre_bundle.acknowledgment_boundary.acknowledged_receipt_refs;
    let wal_frames_before = pre_bundle.wal_frames.len();

    let dir_wl = host
        .director_worldline_id()
        .ok_or_else(|| "missing director worldline".to_owned())?;
    let valid_env = IngressEnvelope::local_intent(
        IngressTarget::DefaultWriter {
            worldline_id: dir_wl,
        },
        make_intent_kind("echo.intent/eint-v1"),
        echo_wasm_abi::pack_intent_v1(0x4452_0002, &[0xa0]).map_err(|e| format!("{e:?}"))?,
    );
    let invalid_env = IngressEnvelope::local_intent(
        IngressTarget::DefaultWriter {
            worldline_id: WorldlineId::from_bytes([0xFE; 32]),
        },
        make_intent_kind("echo.intent/eint-v1"),
        vec![0x00],
    );
    let batch_res = host
        .inner_host_mut()
        .app()
        .submit_intents_with_runtime_wal_ack(vec![valid_env, invalid_env]);
    if batch_res.is_ok() {
        return Err("expected invalid second envelope to abort batch handle return".to_owned());
    }

    let mut post_bundle = PresentationEvidenceBundleV1::export_from_trusted_host(&host, None)
        .map_err(|e| e.to_string())?;
    if post_bundle.wal_frames.len() <= wal_frames_before {
        return Err(
            "expected valid first envelope to append a committed WAL transaction".to_owned(),
        );
    }
    post_bundle
        .acknowledgment_boundary
        .acknowledged_submission_ids = acked_subs_before;
    post_bundle
        .acknowledgment_boundary
        .acknowledged_receipt_refs = acked_refs_before;
    post_bundle.optional_bridge_diagnostics = None;
    post_bundle.to_canonical_cbor().map_err(|e| e.to_string())
}
