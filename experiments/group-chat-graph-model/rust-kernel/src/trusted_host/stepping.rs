//! Witnessed WAL submission, host-derived contract admission, and single-tick stepping.

use warp_core::{
    CausalTickReceiptRef, IngressEnvelope, IntentOutcome, ReceiptCorrelationRecord,
    TicketedRuntimeIngressDisposition,
};

use crate::admission::prepare_worldline_batch;
use crate::director::{DirectorAdvanceTimeVars, OP_DIRECTOR_ADVANCE_TIME, make_director_ingress};
#[cfg(feature = "test-fault-harness")]
use crate::director::{DirectorObserveAwardVars, OP_DIRECTOR_OBSERVE_AWARD};
use crate::error::KernelError;
use crate::evidence::InputBatch;
use crate::fixtures::build_wallet_walkthrough_universe;
use crate::ids::{U64Str, hex32};

use super::{TicketedMutationReceiptV1, TrustedGateA1Host, TrustedHostError};

impl TrustedGateA1Host {
    /// Submits, admits via host-derived package evidence, and ticks ONE raw [`IngressEnvelope`]
    /// on `branch_label`, verifying `Pending (unstaged) -> Pending (staged) -> Applied` and
    /// resolvable [`ReceiptCorrelationRecord`] (`A.1.2`).
    ///
    /// Duplicate envelopes (`handle.duplicate == true`) return [`TrustedHostError::DuplicateSubmission`]
    /// without blindly restaging. Uninstalled operations or wrong `IntentKind` fail closed at
    /// `admit_installed_contract_submission` without acquiring a ticket!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] on duplicate, admission refusal, or tick failure.
    pub fn submit_admit_and_tick_one(
        &mut self,
        branch_label: &str,
        envelope: IngressEnvelope,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedHostError> {
        let target_wl = envelope.target().worldline_id();
        let handle = self
            .host
            .app()
            .submit_intent_with_runtime_wal_ack(envelope)
            .map_err(|e| TrustedHostError::SubmissionFailed(e.to_string()))?;

        if handle.duplicate {
            return Err(TrustedHostError::DuplicateSubmission {
                submission_id_hex: hex32(&handle.submission_id),
            });
        }

        let pre_outcome = self
            .host
            .app()
            .observe_intent_outcome(&handle.submission_id);
        let pending_before_staging = matches!(
            pre_outcome,
            IntentOutcome::Pending {
                ticketed_ingress_id: None,
                ..
            }
        );
        if !pending_before_staging {
            return Err(TrustedHostError::ExecutionFailed(format!(
                "expected Pending(None) before staging, got {pre_outcome:?}"
            )));
        }

        let disposition = self
            .host
            .admit_installed_contract_submission(handle.submission_id)
            .map_err(|e| TrustedHostError::AdmissionRefused(e.to_string()))?;
        let staged_ticket_digest = match &disposition {
            TicketedRuntimeIngressDisposition::Staged { record, .. }
            | TicketedRuntimeIngressDisposition::Duplicate { record } => record.ticket_digest,
        };

        let mid_outcome = self
            .host
            .app()
            .observe_intent_outcome(&handle.submission_id);
        let staged_before_tick = matches!(
            mid_outcome,
            IntentOutcome::Pending {
                ticketed_ingress_id: Some(_),
                ..
            }
        );
        if !staged_before_tick {
            return Err(TrustedHostError::ExecutionFailed(format!(
                "expected Pending(Some) after staging, got {mid_outcome:?}"
            )));
        }

        let _steps = self
            .host
            .tick_once()
            .map_err(|e| TrustedHostError::ExecutionFailed(format!("tick_once: {e}")))?;

        let post_outcome = self
            .host
            .app()
            .observe_intent_outcome(&handle.submission_id);
        let applied_after_tick = matches!(post_outcome, IntentOutcome::Applied { .. });
        if !applied_after_tick {
            return Err(TrustedHostError::ExecutionFailed(format!(
                "expected Applied after tick_once, got {post_outcome:?}"
            )));
        }

        let corr: &ReceiptCorrelationRecord = self
            .host
            .runtime()
            .receipt_correlation_for_submission(&handle.submission_id)
            .ok_or_else(|| {
                TrustedHostError::ExecutionFailed(
                    "missing ReceiptCorrelationRecord for applied submission".to_owned(),
                )
            })?;
        if corr.ticket_digest != staged_ticket_digest {
            return Err(TrustedHostError::ExecutionFailed(
                "ReceiptCorrelationRecord ticket_digest mismatch".to_owned(),
            ));
        }
        let causal_ref = corr.causal_receipt_ref;
        let by_ref = self
            .host
            .runtime()
            .receipt_correlation_for_receipt_ref(&causal_ref)
            .ok_or_else(|| {
                TrustedHostError::ExecutionFailed(
                    "reverse lookup by CausalTickReceiptRef failed".to_owned(),
                )
            })?;
        if by_ref.submission_id != handle.submission_id {
            return Err(TrustedHostError::ExecutionFailed(
                "reverse lookup submission_id mismatch".to_owned(),
            ));
        }

        let post_root = self
            .host
            .runtime()
            .worldlines()
            .get(&target_wl)
            .ok_or_else(|| {
                TrustedHostError::ExecutionFailed("missing target worldline".to_owned())
            })?
            .state()
            .state_root();

        let rec = TicketedMutationReceiptV1 {
            branch: branch_label.to_owned(),
            worldline_id_hex: hex32(target_wl.as_bytes()),
            submission_id_hex: hex32(&handle.submission_id),
            ingress_id_hex: hex32(&handle.ingress_id),
            ticket_digest_hex: hex32(&corr.ticket_digest),
            pending_before_staging,
            staged_before_tick,
            applied_after_tick,
            worldline_tick_after: U64Str(causal_ref.worldline_tick_after.as_u64()),
            commit_global_tick: U64Str(causal_ref.commit_global_tick.as_u64()),
            commit_hash_hex: hex32(&causal_ref.commit_hash),
            post_state_root_hex: hex32(&post_root),
            receipt_content_digest_hex: hex32(&causal_ref.receipt_content_digest),
            causal_receipt_ref_hex: hex::encode(causal_ref.to_canonical_bytes()),
        };
        self.ticketed_receipts.push(rec.clone());
        Ok((rec, causal_ref))
    }

    /// Admits and executes one chat [`InputBatch`] on `W_chat` through `TrustedRuntimeHost` + WAL!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if preparation, admission, or ticking fails.
    #[expect(
        clippy::too_many_lines,
        reason = "prepares batch, tickets multi-envelope transaction, and records receipts"
    )]
    pub fn step_chat_batch_ticketed(
        &mut self,
        batch: &InputBatch,
    ) -> Result<Vec<(TicketedMutationReceiptV1, CausalTickReceiptRef)>, TrustedHostError> {
        let mut prepared = {
            let frontier = self
                .host
                .runtime()
                .worldlines()
                .get(&self.chat_worldline_id)
                .ok_or_else(|| TrustedHostError::Kernel("missing W_chat frontier".to_owned()))?;
            prepare_worldline_batch(
                self.chat_warp_id,
                frontier.state(),
                &self.chat_branch_name,
                self.chat_cut_count,
                self.chat_last_time_ms,
                &self.participant_ids,
                batch,
                &self.policy,
                &mut self.chat_ids,
                &mut self.chat_ledger,
            )
            .map_err(|e| TrustedHostError::Kernel(e.to_string()))?
        };
        self.chat_last_time_ms = prepared.batch_time_ms;

        if prepared.admitted_envelopes.is_empty() {
            let cur_root_hex = hex32(&self.current_chat_state_root());
            self.chat_cut_count = self.chat_cut_count.saturating_add(1);
            self.chat_roots_by_cut.push(cur_root_hex);
            return Ok(Vec::new());
        }

        if prepared.admitted_envelopes.len() == 1
            && let Some((_, _, env)) = prepared.admitted_envelopes.pop()
        {
            let pair = self.submit_admit_and_tick_one(&self.chat_branch_name.clone(), env)?;
            self.chat_cut_count = self.chat_cut_count.saturating_add(1);
            self.chat_roots_by_cut
                .push(pair.0.post_state_root_hex.clone());
            return Ok(vec![pair]);
        }

        let mut staged_handles = Vec::with_capacity(prepared.admitted_envelopes.len());
        for (_, _, env) in prepared.admitted_envelopes {
            let handle = self
                .host
                .app()
                .submit_intent_with_runtime_wal_ack(env)
                .map_err(|e| TrustedHostError::SubmissionFailed(e.to_string()))?;
            if handle.duplicate {
                return Err(TrustedHostError::DuplicateSubmission {
                    submission_id_hex: hex32(&handle.submission_id),
                });
            }
            let pre_ok = matches!(
                self.host
                    .app()
                    .observe_intent_outcome(&handle.submission_id),
                IntentOutcome::Pending {
                    ticketed_ingress_id: None,
                    ..
                }
            );
            let disp = self
                .host
                .admit_installed_contract_submission(handle.submission_id)
                .map_err(|e| TrustedHostError::AdmissionRefused(e.to_string()))?;
            let t_digest = match &disp {
                TicketedRuntimeIngressDisposition::Staged { record, .. }
                | TicketedRuntimeIngressDisposition::Duplicate { record } => record.ticket_digest,
            };
            let staged_ok = matches!(
                self.host
                    .app()
                    .observe_intent_outcome(&handle.submission_id),
                IntentOutcome::Pending {
                    ticketed_ingress_id: Some(_),
                    ..
                }
            );
            staged_handles.push((handle, t_digest, pre_ok, staged_ok));
        }

        self.host
            .tick_once()
            .map_err(|e| TrustedHostError::ExecutionFailed(format!("tick_once batch: {e}")))?;

        let post_root_hex = hex32(&self.current_chat_state_root());
        let mut out = Vec::with_capacity(staged_handles.len());
        for (handle, expected_td, pre_ok, staged_ok) in staged_handles {
            let applied_ok = matches!(
                self.host
                    .app()
                    .observe_intent_outcome(&handle.submission_id),
                IntentOutcome::Applied { .. }
            );
            if !applied_ok {
                return Err(TrustedHostError::ExecutionFailed(
                    "multi-envelope batch member did not apply".to_owned(),
                ));
            }
            let corr = self
                .host
                .runtime()
                .receipt_correlation_for_submission(&handle.submission_id)
                .ok_or_else(|| {
                    TrustedHostError::ExecutionFailed("missing batch correlation".to_owned())
                })?;
            if corr.ticket_digest != expected_td {
                return Err(TrustedHostError::ExecutionFailed(
                    "batch ticket_digest mismatch".to_owned(),
                ));
            }
            let cref = corr.causal_receipt_ref;
            let rec = TicketedMutationReceiptV1 {
                branch: self.chat_branch_name.clone(),
                worldline_id_hex: hex32(self.chat_worldline_id.as_bytes()),
                submission_id_hex: hex32(&handle.submission_id),
                ingress_id_hex: hex32(&handle.ingress_id),
                ticket_digest_hex: hex32(&corr.ticket_digest),
                pending_before_staging: pre_ok,
                staged_before_tick: staged_ok,
                applied_after_tick: applied_ok,
                worldline_tick_after: U64Str(cref.worldline_tick_after.as_u64()),
                commit_global_tick: U64Str(cref.commit_global_tick.as_u64()),
                commit_hash_hex: hex32(&cref.commit_hash),
                post_state_root_hex: post_root_hex.clone(),
                receipt_content_digest_hex: hex32(&cref.receipt_content_digest),
                causal_receipt_ref_hex: hex::encode(cref.to_canonical_bytes()),
            };
            self.ticketed_receipts.push(rec.clone());
            out.push((rec, cref));
        }

        self.chat_cut_count = self.chat_cut_count.saturating_add(1);
        self.chat_roots_by_cut.push(post_root_hex);
        Ok(out)
    }

    /// Runs the 16 recorded Scene 04 wallet batches (`w0-b01..=w0-b16`) on `W_chat` through
    /// ticketed `TrustedRuntimeHost` admission, returning the exact Round 3 award receipt &
    /// `CausalTickReceiptRef`!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if any batch fails ticketed execution.
    pub fn step_scene_04_chat_award_ticketed(
        &mut self,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedHostError> {
        let ref_u = build_wallet_walkthrough_universe()
            .map_err(|e: KernelError| TrustedHostError::Kernel(e.to_string()))?;
        let batches = ref_u.branches["w0"]
            .own_batches
            .get(..16)
            .ok_or_else(|| TrustedHostError::Kernel("missing 16 wallet batches".to_owned()))?
            .to_vec();

        let mut last_award = None;
        for b in &batches {
            let emitted = self.step_chat_batch_ticketed(b)?;
            if b.batch_id == "w0-b16-resolve3" {
                last_award = emitted.into_iter().next();
            }
        }
        last_award.ok_or_else(|| {
            TrustedHostError::ExecutionFailed("Round 3 award batch produced no receipt".to_owned())
        })
    }

    /// Submits, admits, and ticks `cmd/director/advance_time` on `W_director` through `TrustedRuntimeHost` + WAL!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if `W_director` is not configured or admission fails.
    pub fn advance_director_time_ticketed(
        &mut self,
        playhead_ms: u64,
        director_cut_ordinal: u64,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedHostError> {
        let cfg = self
            .director_config
            .clone()
            .ok_or_else(|| TrustedHostError::Kernel("W_director not configured".to_owned()))?;
        let env = make_director_ingress(
            &cfg.director_worldline_id,
            OP_DIRECTOR_ADVANCE_TIME,
            &DirectorAdvanceTimeVars {
                cue_id: cfg.cue_id,
                playhead_ms,
                director_cut_ordinal,
            },
            Vec::new(),
        )
        .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        self.submit_admit_and_tick_one(&cfg.director_worldline_id, env)
    }

    /// Test-harness-only raw submission of `cmd/director/observe_award` **without** running the
    /// live `derive_floor_award` parent semantic guard (`R-5`).
    ///
    /// Excluded from shipping `demo-kernel` and `verifier-wasm` builds so shipping WASM cannot
    /// bypass `observe_director_award_with_verified_parent`.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if `W_director` is not configured or admission fails.
    #[cfg(feature = "test-fault-harness")]
    pub fn observe_director_award_ticketed(
        &mut self,
        bound_envelope_cbor: &[u8],
        causal_parents: Vec<warp_core::IngressCausalParent>,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedHostError> {
        let cfg = self
            .director_config
            .clone()
            .ok_or_else(|| TrustedHostError::Kernel("W_director not configured".to_owned()))?;
        let env = make_director_ingress(
            &cfg.director_worldline_id,
            OP_DIRECTOR_OBSERVE_AWARD,
            &DirectorObserveAwardVars {
                cue_id: cfg.cue_id,
                bound_envelope_cbor: bound_envelope_cbor.to_vec(),
            },
            causal_parents,
        )
        .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        self.submit_admit_and_tick_one(&cfg.director_worldline_id, env)
    }
}
