//! Self-contained `A.1.4–A.1.5` cross-worldline causal recovery and negative-control suite.

use warp_core::{
    CausalReceiptHistoryDirection, CausalReceiptHistoryObstruction, GlobalTick,
    IngressCausalParent, WorldlineTick,
    causal_wal::{
        AffectedFrontier, AffectedFrontierKind, Lsn, PayloadCodecId, PayloadSchemaId,
        RecoveredReceiptIndex, RecoveryAccessMode, RecoveryTailPosture, SubmissionAcceptanceRecord,
        TickReceiptRecord, WalAppendAuthority, WalDurabilityMode, WalReceiptCorrelationRecord,
        WalRecordKind, WalRecoveryIndexError, WalRuntimeStateDeltaRecord, WalSegmentId,
        WalTickDecision, WalTransactionBuilder, WalTransactionId, WalTransactionKind,
        WriterEpochId, build_submission_acceptance_transaction, build_tick_transaction,
        recover_from_frames_and_commits, recover_receipt_index, recover_submission_index,
    },
};

use crate::director::{DirectorObserveAwardVars, OP_DIRECTOR_OBSERVE_AWARD, make_director_ingress};
use crate::fixtures::build_wallet_walkthrough_universe;
use crate::trusted_host::TrustedGateA1Host;

use super::TrustedCausalError;

impl TrustedGateA1Host {
    /// Executes the full self-contained `A.1.4–A.1.5` native + WASM verification suite and returns a structured JSON report.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if any positive check or negative control fails.
    #[expect(
        clippy::too_many_lines,
        reason = "executes positive cross-worldline causal recovery plus 6 negative controls"
    )]
    pub fn run_a1_4_to_5_self_check() -> Result<serde_json::Value, TrustedCausalError> {
        // 1. Positive end-to-end A.1.4 + A.1.5 run + intermediate-tick WAL recovery sweep!
        let ref_u = build_wallet_walkthrough_universe()
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let batches = ref_u.branches["w0"].own_batches[..16].to_vec();

        let mut host = Self::boot_default_two_worlds("a1-4-to-5-self-check")
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;

        let mut award_ref_opt = None;
        for b in &batches {
            let emitted = host
                .step_chat_batch_ticketed(b)
                .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
            if b.batch_id == "w0-b16-resolve3" {
                award_ref_opt = emitted.into_iter().next().map(|pair| pair.1);
            }
            // Intermediate-tick recovery sweep: verify fresh-host WAL recovery at EVERY step!
            let _ = host.recover_and_verify_fresh_host_from_wal()?;
        }
        let award_ref = award_ref_opt.ok_or_else(|| {
            TrustedCausalError::HostExecution("missing Round 3 award ref".to_owned())
        })?;

        let (honest_bound, honest_bytes) =
            host.export_ticketed_bound_award(0, "req-scene-04-a1", award_ref)?;

        // Negative Control 1: Lying payload naming `"agy"` paired with Codex's genuine `CausalTickReceiptRef`
        // MUST fail closed at `observe_director_award_with_verified_parent` BEFORE unlocking focus!
        let mut lying_bound = honest_bound;
        lying_bound.award.winner_agent_id = "agy".to_owned();
        let lying_bytes = lying_bound.to_canonical_cbor().map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("lying cbor: {e}"))
        })?;
        let lying_rejected = matches!(
            host.observe_director_award_with_verified_parent(
                &lying_bytes,
                vec![IngressCausalParent::TickReceipt {
                    receipt_ref: award_ref
                }],
            ),
            Err(TrustedCausalError::SemanticParentMismatch {
                field: "winner_agent_id",
                ref expected,
                ref observed,
            }) if expected == "codex" && observed == "agy"
        );
        if !lying_rejected {
            return Err(TrustedCausalError::HostExecution(
                "lying payload naming agy was not rejected at receiving boundary".to_owned(),
            ));
        }

        // Admit honest parent-bearing observation + advance time to 23,600 ms -> commit FocusLeaseV1!
        let _ = host.observe_director_award_with_verified_parent(
            &honest_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )?;
        let _ = host.recover_and_verify_fresh_host_from_wal()?;
        let _ = host
            .advance_director_time_ticketed(23_600, 2)
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let (_, recovery) = host.recover_and_verify_fresh_host_from_wal()?;
        let verified_chain = host.project_verified_causal_chain()?;

        // Negative Control 2: Invented / unresolved `CausalTickReceiptRef` parent -> `CausalParentUnavailable`!
        let mut bad_parent_host = Self::boot_default_two_worlds("a1-invented-parent")
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let dir_wl_bad = bad_parent_host
            .director_worldline_id()
            .ok_or_else(|| TrustedCausalError::DirectorUnavailable("missing dir wl".to_owned()))?;
        let dir_cfg_bad = bad_parent_host
            .director_config()
            .cloned()
            .ok_or_else(|| TrustedCausalError::DirectorUnavailable("missing dir cfg".to_owned()))?;
        let mut invented_ref = award_ref;
        invented_ref.commit_hash = [0xEE; 32];
        let invented_env = make_director_ingress(
            &dir_cfg_bad.director_worldline_id,
            OP_DIRECTOR_OBSERVE_AWARD,
            &DirectorObserveAwardVars {
                cue_id: dir_cfg_bad.cue_id,
                bound_envelope_cbor: honest_bytes.clone(),
            },
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: invented_ref,
            }],
        )
        .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let _ = bad_parent_host
            .submit_admit_and_tick_one(&dir_cfg_bad.director_worldline_id, invented_env)
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let invented_parent_obstructed = matches!(
            bad_parent_host.query_causal_receipt_history(
                dir_wl_bad,
                WorldlineTick::from_raw(1),
                CausalReceiptHistoryDirection::OldestFirst,
                16,
                None,
            ),
            Err(CausalReceiptHistoryObstruction::CausalParentUnavailable { .. })
        );
        if !invented_parent_obstructed {
            return Err(TrustedCausalError::HostExecution(
                "invented parent did not trigger CausalParentUnavailable".to_owned(),
            ));
        }

        // Negative Control 3: Missing submission envelope (`build_submission_acceptance_transaction` without envelope frame)
        let dummy_epoch = WriterEpochId::from_hash([0x11; 32]);
        let dummy_seg = WalSegmentId::from_raw(1);
        let dummy_codec = PayloadCodecId::from_hash([0x22; 32]);
        let dummy_schema = PayloadSchemaId::from_hash([0x33; 32]);
        let dummy_domain = [0x44; 32];
        let sub_no_env_tx = build_submission_acceptance_transaction(
            WalTransactionBuilder::new(
                dummy_epoch,
                dummy_seg,
                WalTransactionId::from_hash([0x55; 32]),
                WalTransactionKind::SubmissionIntake,
                WalAppendAuthority::SubmissionIntake,
                Lsn::from_raw(1),
                [0; 32],
                [0; 32],
                WalDurabilityMode::Buffered,
                dummy_codec,
                dummy_schema,
                1,
                1,
                dummy_domain,
            ),
            SubmissionAcceptanceRecord {
                submission_id: [0x66; 32],
                canonical_envelope_digest: [0x77; 32],
                idempotency_key_digest: None,
                acceptance_evidence_digest: [0x88; 32],
            },
            vec![AffectedFrontier {
                kind: AffectedFrontierKind::SubmissionQueue,
                before_digest: [0; 32],
                after_digest: [0x99; 32],
            }],
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let no_env_scan = recover_from_frames_and_commits(
            &sub_no_env_tx.frames,
            core::slice::from_ref(&sub_no_env_tx.commit),
            RecoveryAccessMode::ReadOnly,
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let no_env_subs = recover_submission_index(&no_env_scan)
            .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let has_retained_env_frame = no_env_scan.transactions[0]
            .frames
            .iter()
            .any(|f| f.header.record_kind == WalRecordKind::SubmissionEnvelopeRetained);
        let missing_submission_envelope_detected =
            no_env_subs.get(&[0x66; 32]).is_some() && !has_retained_env_frame;

        // Negative Control 4: Missing runtime state delta (`build_tick_transaction` digest-only without replayable state delta)
        let digest_only_tick_tx = build_tick_transaction(
            WalTransactionBuilder::new(
                dummy_epoch,
                dummy_seg,
                WalTransactionId::from_hash([0xAA; 32]),
                WalTransactionKind::SchedulerTick,
                WalAppendAuthority::TrustedScheduler,
                Lsn::from_raw(1),
                [0; 32],
                [0; 32],
                WalDurabilityMode::Buffered,
                dummy_codec,
                dummy_schema,
                1,
                1,
                dummy_domain,
            ),
            TickReceiptRecord {
                receipt_ref: award_ref,
                decision: WalTickDecision::Applied,
            },
            WalReceiptCorrelationRecord {
                receipt_ref: award_ref,
                causal_parent_receipts: Vec::new(),
            },
            [0xBB; 32],
            vec![AffectedFrontier {
                kind: AffectedFrontierKind::ReceiptIndex,
                before_digest: [0; 32],
                after_digest: [0xCC; 32],
            }],
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let digest_only_scan = recover_from_frames_and_commits(
            &digest_only_tick_tx.frames,
            core::slice::from_ref(&digest_only_tick_tx.commit),
            RecoveryAccessMode::ReadOnly,
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let digest_only_receipts = recover_receipt_index(&digest_only_scan)
            .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let has_replayable_delta_frame = digest_only_scan.transactions[0]
            .frames
            .iter()
            .filter(|f| f.header.record_kind == WalRecordKind::RuntimeStateDeltaRecorded)
            .any(|f| {
                WalRuntimeStateDeltaRecord::from_payload_bytes(&f.payload.canonical_bytes).is_ok()
            });
        let missing_runtime_state_delta_detected = digest_only_receipts
            .receipt_by_submission
            .get(&award_ref.submission_id)
            == Some(&award_ref)
            && !has_replayable_delta_frame;

        // Negative Control 5: Conflicting receipt correlation (`ConflictingReceiptForSubmission`)
        let mut conflicting_ref = award_ref;
        conflicting_ref.commit_global_tick = GlobalTick::from_raw(999);
        let conflicting_receipt_correlation_rejected = matches!(
            RecoveredReceiptIndex::from_receipt_correlation_records(
                [
                    TickReceiptRecord {
                        receipt_ref: award_ref,
                        decision: WalTickDecision::Applied,
                    },
                    TickReceiptRecord {
                        receipt_ref: conflicting_ref,
                        decision: WalTickDecision::Applied,
                    },
                ],
                Vec::new(),
            ),
            Err(WalRecoveryIndexError::ConflictingReceiptForSubmission { .. })
        );

        // Negative Control 6: Uncommitted tail frames (`WouldTruncateAfter` in ReadOnly mode)
        let wal = host
            .inner_host()
            .runtime_wal()
            .ok_or(TrustedCausalError::RuntimeWalUnavailable)?;
        let all_frames = wal.frames();
        let all_commits = wal.commits();
        let truncated_commits = &all_commits[..all_commits.len().saturating_sub(1)];
        let last_committed_lsn = truncated_commits
            .last()
            .ok_or_else(|| {
                TrustedCausalError::WalRecoveryFailed(
                    "expected non-empty truncated commits".to_owned(),
                )
            })?
            .last_lsn;
        let tail_scan = recover_from_frames_and_commits(
            &all_frames,
            truncated_commits,
            RecoveryAccessMode::ReadOnly,
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let uncommitted_tail_frames_quarantined = tail_scan.tail_posture
            == RecoveryTailPosture::WouldTruncateAfter(last_committed_lsn)
            && tail_scan.transactions.len() == truncated_commits.len();

        if !missing_submission_envelope_detected
            || !missing_runtime_state_delta_detected
            || !conflicting_receipt_correlation_rejected
            || !uncommitted_tail_frames_quarantined
        {
            return Err(TrustedCausalError::WalRecoveryFailed(
                "one or more WAL negative controls did not fail closed".to_owned(),
            ));
        }

        Ok(serde_json::json!({
            "live_parent_resolution_verified": true,
            "fresh_host_wal_recovery_verified": true,
            "intermediate_tick_recovery_sweeps_verified": true,
            "recovered_provenance_entry_count": recovery.provenance_entries.len(),
            "recovered_correlation_count": recovery.receipt_correlations.len(),
            "recovery_tail_posture": format!("{:?}", recovery.certificate.tail_posture),
            "verified_causal_chain": verified_chain,
            "negative_controls": {
                "lying_payload_rejected_at_receiving_boundary": lying_rejected,
                "invented_parent_obstructs_causal_history": invented_parent_obstructed,
                "missing_submission_envelope_detected": missing_submission_envelope_detected,
                "missing_runtime_state_delta_detected": missing_runtime_state_delta_detected,
                "conflicting_receipt_correlation_rejected": conflicting_receipt_correlation_rejected,
                "uncommitted_tail_frames_quarantined": uncommitted_tail_frames_quarantined,
            }
        }))
    }
}
