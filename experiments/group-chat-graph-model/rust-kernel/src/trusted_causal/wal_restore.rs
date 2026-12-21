//! Read-only in-memory WAL recovery into a fresh `TrustedRuntimeHost` and verified causal chain projection.

use warp_core::{
    AttachmentOwner, CausalReceiptHistoryDirection, CausalReceiptHistoryEntry,
    CausalReceiptHistoryRequest, InboxPolicy, IngressPayload, PlaybackMode, ProvenanceStore,
    TickReceiptDisposition, TrustedRuntimeHost, TrustedRuntimeWalRecovery, WarpOp,
    WorldlineRuntime, WorldlineState, WriterHead, WriterHeadKey, causal_wal::RecoveryTailPosture,
    make_head_id,
};

use crate::bootstrap::{bootstrap_room_engine, default_room_participants};
use crate::director::{
    DirectorObserveAwardVars, OP_DIRECTOR_OBSERVE_AWARD, build_director_genesis_store,
    director_obs_node_id, director_root_node_id,
};
use crate::protocol::decode_eint_vars;
use crate::rules::rule_id_for_name;
use crate::trusted_host::{
    CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD, TrustedGateA1Host, build_fresh_host_engine,
    chat_contract_package, director_contract_package,
};

use super::{TrustedCausalError, VerifiedCausalFocusChainV1, project_history_entry};

impl TrustedGateA1Host {
    /// Runs `TrustedRuntimeWal::recover_read_only()` and restores all witnessed submissions,
    /// provenance commits, and receipt correlations into a **brand-new** `TrustedRuntimeHost`
    /// initialized only from genesis worldlines and installed contract packages (zero shared live indexes),
    /// asserting 1:1 parity of frontiers, correlations, outcomes, and `causal_receipt_history` across both worlds!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if WAL recovery fails, material is missing, or fresh-host state diverges.
    #[expect(
        clippy::too_many_lines,
        reason = "restores witnessed submissions, provenance commits, correlations, and compares receipt history"
    )]
    pub fn recover_and_verify_fresh_host_from_wal(
        &mut self,
    ) -> Result<(TrustedRuntimeHost, TrustedRuntimeWalRecovery), TrustedCausalError> {
        let recovery = self
            .inner_host()
            .runtime_wal()
            .ok_or(TrustedCausalError::RuntimeWalUnavailable)?
            .recover_read_only()
            .map_err(|e| TrustedCausalError::WalRecoveryFailed(e.to_string()))?;

        if recovery.certificate.tail_posture != RecoveryTailPosture::Clean {
            return Err(TrustedCausalError::WalRecoveryFailed(format!(
                "expected RecoveryTailPosture::Clean, got {:?}",
                recovery.certificate.tail_posture
            )));
        }
        if !recovery.missing_submission_envelopes.is_empty() {
            return Err(TrustedCausalError::MissingSubmissionEnvelopes {
                missing_count: recovery.missing_submission_envelopes.len(),
            });
        }
        if !recovery.missing_runtime_state_deltas.is_empty() {
            return Err(TrustedCausalError::MissingRuntimeStateDeltas {
                missing_count: recovery.missing_runtime_state_deltas.len(),
            });
        }

        // Build a brand-new `TrustedRuntimeHost` from fresh genesis worldlines and installed contract packages!
        let mut sorted_p = default_room_participants();
        sorted_p.sort_by_key(|p| p.seat);
        let (_, _, chat_genesis_state, _) = bootstrap_room_engine(
            "synth-lab-123",
            "Synth Lab Group Chat",
            &sorted_p,
            self.policy(),
        )
        .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        let chat_wl = self.chat_worldline_id();

        let mut fresh_runtime = WorldlineRuntime::new();
        fresh_runtime
            .register_worldline(chat_wl, chat_genesis_state)
            .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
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
            .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;

        if let (Some(dir_wl), Some(cfg)) = (self.director_worldline_id(), self.director_config()) {
            let (_, d_store) = build_director_genesis_store(cfg)
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
            let d_state = WorldlineState::from_root_store(d_store, director_root_node_id())
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
            fresh_runtime
                .register_worldline(dir_wl, d_state)
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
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
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        }

        let mut fresh_host = TrustedRuntimeHost::new(fresh_runtime, build_fresh_host_engine())
            .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        fresh_host
            .register_contract_package(chat_contract_package())
            .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        if self.director_worldline_id().is_some() {
            fresh_host
                .register_contract_package(director_contract_package())
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        }

        let mut parts = fresh_host.into_parts();
        parts
            .runtime_mut()
            .restore_witnessed_submission_persistence(recovery.witnessed_submissions.clone())
            .map_err(|e| {
                TrustedCausalError::FreshHostRestoreFailed(format!("restore submissions: {e}"))
            })?;
        for entry in &recovery.provenance_entries {
            parts
                .provenance_mut()
                .append_local_commit(entry.clone())
                .map_err(|e| {
                    TrustedCausalError::FreshHostRestoreFailed(format!("append_local_commit: {e}"))
                })?;
        }
        let mut restored_rt = parts.runtime().clone();
        restored_rt
            .restore_causal_runtime_history(
                parts.provenance(),
                &recovery.provenance_entries,
                &recovery.receipt_correlations,
            )
            .map_err(|e| {
                TrustedCausalError::FreshHostRestoreFailed(format!("restore causal history: {e}"))
            })?;
        *parts.runtime_mut() = restored_rt;
        let mut restored_host = TrustedRuntimeHost::from_parts(parts);

        // Verify 1:1 parity across live host and fresh restored host!
        let mut worlds_to_check = vec![chat_wl];
        if let Some(dir_wl) = self.director_worldline_id() {
            worlds_to_check.push(dir_wl);
        }

        for wl in &worlds_to_check {
            let live_frontier = self
                .inner_host()
                .runtime()
                .worldlines()
                .get(wl)
                .ok_or_else(|| TrustedCausalError::FreshHostRestoreFailed("live wl".to_owned()))?;
            let rest_frontier = restored_host
                .runtime()
                .worldlines()
                .get(wl)
                .ok_or_else(|| TrustedCausalError::FreshHostRestoreFailed("rest wl".to_owned()))?;
            if live_frontier.frontier_tick() != rest_frontier.frontier_tick()
                || live_frontier.state().state_root() != rest_frontier.state().state_root()
            {
                return Err(TrustedCausalError::FreshHostRestoreFailed(
                    "restored frontier tick or state_root diverged from live host".to_owned(),
                ));
            }
        }

        // Compare all ticketed submission records, envelopes, outcomes, and correlations!
        for rec in self.ticketed_receipts().to_vec() {
            let sub_bytes = hex::decode(&rec.submission_id_hex)
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
            let sub_id: [u8; 32] = sub_bytes.try_into().map_err(|_| {
                TrustedCausalError::FreshHostRestoreFailed("bad submission_id len".to_owned())
            })?;
            let live_sub = self.inner_host().runtime().witnessed_submission(&sub_id);
            let rest_sub = restored_host.runtime().witnessed_submission(&sub_id);
            let live_env = self
                .inner_host()
                .runtime()
                .witnessed_submission_envelope(&sub_id);
            let rest_env = restored_host
                .runtime()
                .witnessed_submission_envelope(&sub_id);
            let live_corr = self
                .inner_host()
                .runtime()
                .receipt_correlation_for_submission(&sub_id);
            let rest_corr = restored_host
                .runtime()
                .receipt_correlation_for_submission(&sub_id);
            if live_sub != rest_sub || live_env != rest_env || live_corr != rest_corr {
                return Err(TrustedCausalError::FreshHostRestoreFailed(format!(
                    "restored submission/envelope/correlation diverged for {}",
                    rec.submission_id_hex
                )));
            }
            let live_outcome = self.inner_host_mut().app().observe_intent_outcome(&sub_id);
            let rest_outcome = restored_host.app().observe_intent_outcome(&sub_id);
            if live_outcome != rest_outcome {
                return Err(TrustedCausalError::FreshHostRestoreFailed(format!(
                    "restored IntentOutcome diverged for {}",
                    rec.submission_id_hex
                )));
            }
        }

        // Compare `causal_receipt_history` across both traversal directions on every registered worldline!
        for wl in worlds_to_check {
            let basis = restored_host
                .runtime()
                .worldlines()
                .get(&wl)
                .ok_or_else(|| {
                    TrustedCausalError::FreshHostRestoreFailed(
                        "restored host missing checked worldline".to_owned(),
                    )
                })?
                .frontier_tick();
            for dir in [
                CausalReceiptHistoryDirection::OldestFirst,
                CausalReceiptHistoryDirection::NewestFirst,
            ] {
                let live_page = self
                    .query_causal_receipt_history(wl, basis, dir, 64, None)
                    .map_err(|e| {
                        TrustedCausalError::FreshHostRestoreFailed(format!(
                            "live causal_receipt_history: {e}"
                        ))
                    })?;
                let rest_page = restored_host
                    .app()
                    .causal_receipt_history(CausalReceiptHistoryRequest {
                        worldline_id: wl,
                        basis_frontier_tick: basis,
                        direction: dir,
                        page_size: 64,
                        cursor: None,
                    })
                    .map_err(|e| {
                        TrustedCausalError::FreshHostRestoreFailed(format!(
                            "restored causal_receipt_history: {e}"
                        ))
                    })?;
                if live_page != rest_page {
                    return Err(TrustedCausalError::FreshHostRestoreFailed(
                        "restored causal_receipt_history page differed from live host".to_owned(),
                    ));
                }
            }
        }

        Ok((restored_host, recovery))
    }

    /// Projects the full verified Scene 04 causal focus chain (`FocusLeaseV1 -> W_director entry -> CausalTickReceiptRef -> W_chat entry -> derive_floor_award -> Round 3 bids`).
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if projection or WAL verification fails.
    pub fn project_verified_causal_chain(
        &mut self,
    ) -> Result<VerifiedCausalFocusChainV1, TrustedCausalError> {
        let dir_wl = self.director_worldline_id().ok_or_else(|| {
            TrustedCausalError::DirectorUnavailable("W_director not configured".to_owned())
        })?;
        let snap = self
            .current_director_snapshot()
            .map_err(|e| TrustedCausalError::DirectorUnavailable(e.to_string()))?;

        let dir_basis = self
            .inner_host()
            .runtime()
            .worldlines()
            .get(&dir_wl)
            .ok_or_else(|| {
                TrustedCausalError::DirectorUnavailable("W_director frontier missing".to_owned())
            })?
            .frontier_tick();
        let expected_cue_id = self
            .director_config()
            .map(|c| c.cue_id.clone())
            .ok_or_else(|| {
                TrustedCausalError::DirectorUnavailable("director_config missing".to_owned())
            })?;
        let obs_rule_a = rule_id_for_name("cmd/director/observe_award");
        let obs_rule_b = rule_id_for_name(CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD);
        let obs_node = director_obs_node_id(&expected_cue_id);

        let mut dir_entries: Vec<CausalReceiptHistoryEntry> = Vec::new();
        let mut cursor = None;
        let mut completeness_label: String;
        loop {
            let dir_page = self
                .query_causal_receipt_history(
                    dir_wl,
                    dir_basis,
                    CausalReceiptHistoryDirection::OldestFirst,
                    32,
                    cursor.clone(),
                )
                .map_err(|e| TrustedCausalError::ReceiptHistoryObstructed(e.to_string()))?;
            completeness_label = format!("{:?}", dir_page.completeness);
            dir_entries.extend(dir_page.entries);
            match dir_page.next_cursor {
                Some(next) if cursor.as_ref() != Some(&next) => {
                    cursor = Some(next);
                }
                _ => break,
            }
        }

        let consumer_entry = dir_entries.iter().find(|e| {
            if e.causal_parent_receipts.is_empty() {
                return false;
            }
            let Some(env) = self
                .inner_host()
                .runtime()
                .witnessed_submission_envelope(&e.submission_id)
            else {
                return false;
            };
            let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            let Ok((op_id, vars_bytes)) = echo_wasm_abi::unpack_intent_v1(intent_bytes) else {
                return false;
            };
            if op_id != OP_DIRECTOR_OBSERVE_AWARD {
                return false;
            }
            let Some(vars) = decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes) else {
                return false;
            };
            if vars.cue_id != expected_cue_id {
                return false;
            }
            e.receipt_ref
                .worldline_tick_after
                .checked_sub(1)
                .and_then(|pt| self.inner_host().provenance().entry(dir_wl, pt).ok())
                .is_some_and(|pe| {
                    let applied = pe.tick_receipt.as_ref().is_some_and(|tr| {
                        tr.entries().iter().any(|re| {
                            re.disposition == TickReceiptDisposition::Applied
                                && (re.rule_id == obs_rule_a || re.rule_id == obs_rule_b)
                        })
                    });
                    let mutated = pe.patch.as_ref().is_some_and(|p| {
                        p.ops.iter().any(|op| {
                            matches!(
                                op,
                                WarpOp::SetAttachment { key, value: Some(_) }
                                    if matches!(key.owner, AttachmentOwner::Node(nk) if nk.local_id == obs_node)
                            )
                        })
                    });
                    applied && mutated
                })
        });

        let (
            projected_consumer,
            cited_parent_hex,
            projected_producer,
            rederived_award,
            round_ordinal,
            consec_bots,
            bid_scores,
        ) = if let Some(ce) = consumer_entry {
            let parent_ref = ce.causal_parent_receipts[0];
            let chat_wl = self.chat_worldline_id();
            let mut chat_cursor = None;
            let mut found_prod = None;
            while found_prod.is_none() {
                let chat_page = self
                    .query_causal_receipt_history(
                        chat_wl,
                        parent_ref.worldline_tick_after,
                        CausalReceiptHistoryDirection::NewestFirst,
                        32,
                        chat_cursor.clone(),
                    )
                    .map_err(|e| TrustedCausalError::ReceiptHistoryObstructed(e.to_string()))?;
                if let Some(p) = chat_page
                    .entries
                    .into_iter()
                    .find(|e| e.receipt_ref == parent_ref)
                {
                    found_prod = Some(p);
                    break;
                }
                match chat_page.next_cursor {
                    Some(next) if chat_cursor.as_ref() != Some(&next) => chat_cursor = Some(next),
                    _ => break,
                }
            }
            let prod = found_prod.ok_or_else(|| {
                TrustedCausalError::InvalidCausalParent(
                    "cited W_chat parent absent in history".to_owned(),
                )
            })?;
            let (award, ord, consec, scores) =
                self.derive_ticketed_floor_award_at_ref(parent_ref)?;
            (
                Some(project_history_entry(ce)),
                Some(hex::encode(parent_ref.to_canonical_bytes())),
                Some(project_history_entry(&prod)),
                Some(award),
                Some(ord),
                Some(consec),
                scores,
            )
        } else {
            (None, None, None, None, None, None, Vec::new())
        };

        let (_, _) = self.recover_and_verify_fresh_host_from_wal()?;

        Ok(VerifiedCausalFocusChainV1 {
            focus: snap.focus,
            observed_award: snap.observed,
            director_consumer_entry: projected_consumer,
            cited_chat_parent_ref_hex: cited_parent_hex,
            chat_producer_entry: projected_producer,
            rederived_chat_award: rederived_award,
            resolved_bid_round_ordinal: round_ordinal,
            consecutive_bots_before: consec_bots,
            round_bid_scores: bid_scores,
            history_completeness: completeness_label,
            in_memory_wal_fresh_restore_verified: true,
        })
    }
}
