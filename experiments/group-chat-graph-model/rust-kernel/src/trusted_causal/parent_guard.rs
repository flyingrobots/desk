//! Cross-worldline `CausalTickReceiptRef` parent derivation and live fail-closed receiving guard.

use warp_core::{
    CausalReceiptHistoryCompleteness, CausalReceiptHistoryCursor, CausalReceiptHistoryDirection,
    CausalReceiptHistoryObstruction, CausalReceiptHistoryPage, CausalReceiptHistoryRequest,
    CausalTickReceiptRef, IngressCausalParent, IngressIdentityVersion, ProvenanceStore,
    TickCommitStatus, WarpTickPatchV1, WorldlineId, WorldlineTick,
};

use crate::award_law::{
    AppliedAwardTransition, BoundFloorAwardEnvelopeV1, DIRECTOR_REQUEST_BINDING_SCHEMA_V1,
    DirectorRequestBindingV1, FloorAwardV1, derive_floor_award,
};
use crate::director::{DirectorObserveAwardVars, OP_DIRECTOR_OBSERVE_AWARD, make_director_ingress};
use crate::room_view::RoomSnapshot;
use crate::trusted_host::{TicketedMutationReceiptV1, TrustedGateA1Host};

use super::{RoundBidScoreSummaryV1, TrustedCausalError, extract_round_bid_scores};

impl TrustedGateA1Host {
    /// Derives [`FloorAwardV1`] (`AwardSourceRefV1::TicketedReceipt`) plus `(resolved_round_ordinal, consecutive_bots_before)`
    /// directly from `W_chat`'s retained provenance and receipt correlation for `award_receipt_ref`.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if `award_receipt_ref` is unindexed, provenance is missing, or `derive_floor_award` rejects.
    pub fn derive_ticketed_floor_award_at_ref(
        &self,
        award_receipt_ref: CausalTickReceiptRef,
    ) -> Result<(FloorAwardV1, u32, u32, Vec<RoundBidScoreSummaryV1>), TrustedCausalError> {
        let chat_wl = self.chat_worldline_id();
        if award_receipt_ref.worldline_id != chat_wl {
            return Err(TrustedCausalError::InvalidCausalParent(
                "cited parent receipt does not target W_chat".to_owned(),
            ));
        }
        let prov_tick = award_receipt_ref
            .worldline_tick_after
            .checked_sub(1)
            .ok_or_else(|| {
                TrustedCausalError::InvalidCausalParent(
                    "worldline_tick_after must be >= 1".to_owned(),
                )
            })?;

        let corr = self
            .inner_host()
            .runtime()
            .receipt_correlation_for_receipt_ref(&award_receipt_ref)
            .ok_or_else(|| {
                TrustedCausalError::InvalidCausalParent(
                    "CausalTickReceiptRef not indexed in runtime correlations".to_owned(),
                )
            })?;
        if corr.causal_receipt_ref != award_receipt_ref {
            return Err(TrustedCausalError::InvalidCausalParent(
                "correlation CausalTickReceiptRef mismatch".to_owned(),
            ));
        }

        let prov = self.inner_host().provenance();
        let entry = prov.entry(chat_wl, prov_tick).map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("provenance entry: {e}"))
        })?;
        if entry.expected.commit_hash != award_receipt_ref.commit_hash
            || entry.commit_global_tick != award_receipt_ref.commit_global_tick
        {
            return Err(TrustedCausalError::InvalidCausalParent(
                "provenance entry commit_hash / commit_global_tick mismatch".to_owned(),
            ));
        }
        let tick_receipt = entry.tick_receipt.as_ref().ok_or_else(|| {
            TrustedCausalError::ParentAwardDerivationFailed(
                "missing TickReceipt on retained provenance entry".to_owned(),
            )
        })?;
        if tick_receipt.digest() != award_receipt_ref.receipt_content_digest {
            return Err(TrustedCausalError::InvalidCausalParent(
                "retained TickReceipt digest mismatch".to_owned(),
            ));
        }
        let wl_patch = entry.patch.as_ref().ok_or_else(|| {
            TrustedCausalError::ParentAwardDerivationFailed(
                "missing WorldlineTickPatchV1 on retained provenance entry".to_owned(),
            )
        })?;
        let warp_patch = WarpTickPatchV1::new(
            wl_patch.policy_id(),
            wl_patch.rule_pack_id(),
            TickCommitStatus::Committed,
            wl_patch.in_slots.clone(),
            wl_patch.out_slots.clone(),
            wl_patch.ops.clone(),
        );
        if warp_patch.digest() != wl_patch.patch_digest {
            return Err(TrustedCausalError::ParentAwardDerivationFailed(
                "reconstructed WarpTickPatchV1 digest differed from WorldlineTickPatchV1"
                    .to_owned(),
            ));
        }

        let base_state = self
            .inner_host()
            .runtime()
            .worldlines()
            .get(&chat_wl)
            .ok_or_else(|| {
                TrustedCausalError::ParentAwardDerivationFailed("W_chat missing".to_owned())
            })?
            .state();
        let before_state = prov
            .replay_worldline_state_at(chat_wl, base_state, prov_tick)
            .map_err(|e| {
                TrustedCausalError::ParentAwardDerivationFailed(format!("replay before: {e}"))
            })?;
        let after_state = prov
            .replay_worldline_state_at(chat_wl, base_state, award_receipt_ref.worldline_tick_after)
            .map_err(|e| {
                TrustedCausalError::ParentAwardDerivationFailed(format!("replay after: {e}"))
            })?;

        let before_store = before_state
            .warp_state()
            .store(&self.chat_warp_id())
            .ok_or_else(|| {
                TrustedCausalError::ParentAwardDerivationFailed("missing before store".to_owned())
            })?;
        let before_room = RoomSnapshot::read_from_store(before_store, self.participant_ids())
            .map_err(|e| TrustedCausalError::ParentAwardDerivationFailed(e.to_string()))?;
        let consecutive_bots_before = before_room.floor.consecutive_bots;

        // Count 1-based resolved bid-round ordinal strictly from retained W_chat provenance entries `0..=prov_tick`!
        let mut resolved_ordinal: u32 = 0;
        for t in 0..=prov_tick.as_u64() {
            let e = prov
                .entry(chat_wl, WorldlineTick::from_raw(t))
                .map_err(|err| {
                    TrustedCausalError::ParentAwardDerivationFailed(format!(
                        "ordinal scan tick {t}: {err}"
                    ))
                })?;
            if let (Some(tr), Some(patch)) = (e.tick_receipt.as_ref(), e.patch.as_ref())
                && super::is_applied_resolve_bids_with_floor_mutation(tr, &patch.ops)
            {
                resolved_ordinal = resolved_ordinal.saturating_add(1);
            }
        }

        let transition = AppliedAwardTransition {
            warp_id: self.chat_warp_id(),
            participant_ids: self.participant_ids(),
            expected_worldline_id: chat_wl,
            expected_branch: self.chat_branch_name(),
            expected_writer_tag: "default",
            actual_worldline_id: chat_wl,
            actual_branch: self.chat_branch_name(),
            actual_writer_tag: "default",
            worldline_tick_after: award_receipt_ref.worldline_tick_after,
            commit_global_tick: Some(award_receipt_ref.commit_global_tick),
            commit_hash: award_receipt_ref.commit_hash,
            receipt: tick_receipt,
            patch: &warp_patch,
            ticketed_receipt_ref: Some(award_receipt_ref),
        };

        let award = derive_floor_award(
            before_state.warp_state(),
            &transition,
            after_state.warp_state(),
        )
        .map_err(|e| TrustedCausalError::ParentAwardDerivationFailed(e.to_string()))?;

        let bid_scores = extract_round_bid_scores(
            &before_room,
            self.policy().recency_turn_window,
            self.policy().recency_penalty_tenths,
            &award.winning_slot_id,
        );

        Ok((award, resolved_ordinal, consecutive_bots_before, bid_scores))
    }

    /// Exports a canonical [`BoundFloorAwardEnvelopeV1`] (`AwardSourceRefV1::TicketedReceipt`) from `W_chat`
    /// at `award_receipt_ref`, enforcing `W_director`'s round selector (`ordinal == 3, consecutive_bots_before == 1`).
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if selector verification or canonical CBOR encoding fails.
    pub fn export_ticketed_bound_award(
        &self,
        action_index: u32,
        request_id: &str,
        award_receipt_ref: CausalTickReceiptRef,
    ) -> Result<(BoundFloorAwardEnvelopeV1, Vec<u8>), TrustedCausalError> {
        let cfg = self.director_config().cloned().ok_or_else(|| {
            TrustedCausalError::DirectorUnavailable("W_director not configured".to_owned())
        })?;
        let (award, actual_ordinal, actual_consec, _) =
            self.derive_ticketed_floor_award_at_ref(award_receipt_ref)?;
        if actual_ordinal != cfg.selector.resolved_bid_round_ordinal {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "resolved_bid_round_ordinal",
                expected: cfg.selector.resolved_bid_round_ordinal.to_string(),
                observed: actual_ordinal.to_string(),
            });
        }
        if actual_consec != cfg.selector.expected_consecutive_bots_before {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "expected_consecutive_bots_before",
                expected: cfg.selector.expected_consecutive_bots_before.to_string(),
                observed: actual_consec.to_string(),
            });
        }
        let binding = DirectorRequestBindingV1 {
            schema_version: DIRECTOR_REQUEST_BINDING_SCHEMA_V1.to_owned(),
            show_revision: cfg.show_revision,
            session_id: cfg.session_id,
            director_branch: cfg.director_worldline_id,
            cue_id: cfg.cue_id,
            action_index,
            request_id: request_id.to_owned(),
            subject_branch: cfg.subject_branch,
            expected_subject_genesis_root: cfg.expected_subject_genesis_root,
            selector: cfg.selector,
        };
        let bound = BoundFloorAwardEnvelopeV1::new(binding, award);
        let bytes = bound.to_canonical_cbor().map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("canonical CBOR encode: {e}"))
        })?;
        Ok((bound, bytes))
    }

    /// Queries `TrustedRuntimeApp::causal_receipt_history` at an explicit `basis_frontier_tick`.
    ///
    /// # Errors
    ///
    /// Returns [`CausalReceiptHistoryObstruction`] if out of bounds, cursor-mismatched, or obstructed.
    pub fn query_causal_receipt_history(
        &mut self,
        worldline_id: WorldlineId,
        basis_frontier_tick: WorldlineTick,
        direction: CausalReceiptHistoryDirection,
        page_size: usize,
        cursor: Option<CausalReceiptHistoryCursor>,
    ) -> Result<CausalReceiptHistoryPage, CausalReceiptHistoryObstruction> {
        self.inner_host_mut()
            .app()
            .causal_receipt_history(CausalReceiptHistoryRequest {
                worldline_id,
                basis_frontier_tick,
                direction,
                page_size,
                cursor,
            })
    }

    /// Admits `cmd/director/observe_award` onto `W_director` with `IngressCausalParent::TickReceipt`,
    /// verifying at the receiving boundary that:
    /// 1. Exactly one `IngressCausalParent::TickReceipt` parent is supplied (`SeparatedCausal`).
    /// 2. `parent_ref` resolves in `W_chat`'s `causal_receipt_history` with `Established` completeness.
    /// 3. Re-evaluating `derive_floor_award` on `W_chat`'s retained parent transition produces bytes
    ///    identical to the submitted `BoundFloorAwardEnvelopeV1::award`!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] on missing/invalid parent, history obstruction, or semantic mismatch.
    pub fn observe_director_award_with_verified_parent(
        &mut self,
        bound_envelope_cbor: &[u8],
        causal_parents: Vec<IngressCausalParent>,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedCausalError> {
        let cfg = self.director_config().cloned().ok_or_else(|| {
            TrustedCausalError::DirectorUnavailable("W_director not configured".to_owned())
        })?;
        if causal_parents.len() != 1 {
            return Err(TrustedCausalError::InvalidCausalParent(format!(
                "expected exactly 1 IngressCausalParent::TickReceipt, got {}",
                causal_parents.len()
            )));
        }
        let parent_ref = causal_parents[0].receipt_ref();
        let envelope = BoundFloorAwardEnvelopeV1::from_canonical_cbor(bound_envelope_cbor)
            .map_err(|e| {
                TrustedCausalError::ParentAwardDerivationFailed(format!(
                    "canonical CBOR decode: {e}"
                ))
            })?;
        if envelope.award.source_ref.ticketed_receipt_ref() != Some(parent_ref) {
            return Err(TrustedCausalError::InvalidCausalParent(
                "BoundFloorAwardEnvelopeV1 source_ref does not match IngressCausalParent::TickReceipt"
                    .to_owned(),
            ));
        }

        // Verify parent resolves in W_chat's retained causal receipt history with Established completeness!
        let chat_wl = self.chat_worldline_id();
        let parent_page = self
            .query_causal_receipt_history(
                chat_wl,
                parent_ref.worldline_tick_after,
                CausalReceiptHistoryDirection::NewestFirst,
                16,
                None,
            )
            .map_err(|e| TrustedCausalError::ReceiptHistoryObstructed(e.to_string()))?;
        if parent_page.completeness != CausalReceiptHistoryCompleteness::Established {
            return Err(TrustedCausalError::ReceiptHistoryObstructed(format!(
                "expected Established completeness on W_chat, got {:?}",
                parent_page.completeness
            )));
        }
        if !parent_page
            .entries
            .iter()
            .any(|entry| entry.receipt_ref == parent_ref)
        {
            return Err(TrustedCausalError::InvalidCausalParent(
                "cited parent receipt absent from W_chat causal_receipt_history".to_owned(),
            ));
        }

        // Re-evaluate `derive_floor_award` on W_chat's retained parent transition!
        let (rederived_award, actual_ordinal, actual_consec, _) =
            self.derive_ticketed_floor_award_at_ref(parent_ref)?;
        if actual_ordinal != envelope.binding.selector.resolved_bid_round_ordinal {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "resolved_bid_round_ordinal",
                expected: actual_ordinal.to_string(),
                observed: envelope
                    .binding
                    .selector
                    .resolved_bid_round_ordinal
                    .to_string(),
            });
        }
        if actual_consec != envelope.binding.selector.expected_consecutive_bots_before {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "expected_consecutive_bots_before",
                expected: actual_consec.to_string(),
                observed: envelope
                    .binding
                    .selector
                    .expected_consecutive_bots_before
                    .to_string(),
            });
        }
        if envelope.award.winner_agent_id != rederived_award.winner_agent_id {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "winner_agent_id",
                expected: rederived_award.winner_agent_id,
                observed: envelope.award.winner_agent_id,
            });
        }
        let expected_award_cbor = rederived_award.to_canonical_cbor().map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("re-encode award: {e}"))
        })?;
        let observed_award_cbor = envelope.award.to_canonical_cbor().map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("encode observed award: {e}"))
        })?;
        if expected_award_cbor != observed_award_cbor {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "award_canonical_cbor",
                expected: hex::encode(expected_award_cbor),
                observed: hex::encode(observed_award_cbor),
            });
        }

        let dir_env = make_director_ingress(
            &cfg.director_worldline_id,
            OP_DIRECTOR_OBSERVE_AWARD,
            &DirectorObserveAwardVars {
                cue_id: cfg.cue_id.clone(),
                bound_envelope_cbor: bound_envelope_cbor.to_vec(),
            },
            causal_parents,
        )
        .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;

        if dir_env.identity_version() != IngressIdentityVersion::SeparatedCausal {
            return Err(TrustedCausalError::InvalidCausalParent(format!(
                "expected SeparatedCausal identity version on parent-bearing envelope, got {:?}",
                dir_env.identity_version()
            )));
        }

        self.submit_admit_and_tick_one(&cfg.director_worldline_id, dir_env)
            .map_err(|e| match e {
                crate::trusted_host::TrustedHostError::DuplicateSubmission {
                    submission_id_hex,
                } => TrustedCausalError::DuplicateSubmission { submission_id_hex },
                other => TrustedCausalError::HostExecution(other.to_string()),
            })
    }
}
