//! Property 3 (manifest tip authentication + cross-worldline causal chain) & Property 4 assembly.

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    CAUSAL_TICK_RECEIPT_REF_LEN, CausalReceiptHistoryEntry, CausalTickReceiptRef, IngressPayload,
    ProvenanceStore, TickCommitStatus, TickReceiptDisposition, TrustedRuntimeHost, WarpTickPatchV1,
    WorldlineTick,
};

use crate::award_law::{
    AppliedAwardTransition, BoundFloorAwardEnvelopeV1, DIRECTOR_REQUEST_BINDING_SCHEMA_V1,
    derive_floor_award,
};
use crate::cbor_atoms::BidSlotState;
use crate::director::{DirectorObserveAwardVars, DirectorSnapshotV1, OP_DIRECTOR_OBSERVE_AWARD};
use crate::ids::{U64Str, hex32};
use crate::protocol::decode_eint_vars;
use crate::room_view::RoomSnapshot;
use crate::rules::rule_id_for_name;
use crate::trusted_causal::RoundBidScoreSummaryV1;
use crate::trusted_host::CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD;

use super::bundle_manifest::PresentationEvidenceBundleV1;
use super::export::{
    is_applied_resolve_bids_with_floor_mutation, project_recovered_history_entry,
    tip_commit_hash_for,
};
use super::portability_report::{
    AcknowledgmentCoverageReportV1, FourPropertyPortabilityReportV1, RecoveredCausalFocusChainV1,
    ResumableWriterPostureReportV1, SemanticEvidenceRecoveryReportV1,
    WalStructuralValidityReportV1,
};
use super::restore_host::RestoredWalHost;
use super::{MAX_BUNDLE_WAL_COMMITS, PortableBundleError, collect_all_causal_receipt_entries};

pub(super) fn verify_manifest_tips_against_restored_host(
    bundle: &PresentationEvidenceBundleV1,
    restored: &RestoredWalHost,
) -> Result<(), PortableBundleError> {
    let rec_chat_frontier = restored
        .restored_host
        .runtime()
        .worldlines()
        .get(&restored.chat_wl)
        .ok_or_else(|| PortableBundleError::SemanticRecoveryFailed("chat wl".to_owned()))?;
    let rec_dir_frontier = restored
        .restored_host
        .runtime()
        .worldlines()
        .get(&restored.dir_wl)
        .ok_or_else(|| PortableBundleError::SemanticRecoveryFailed("dir wl".to_owned()))?;
    let rec_chat_tick = rec_chat_frontier.frontier_tick();
    let rec_dir_tick = rec_dir_frontier.frontier_tick();
    let rec_chat_root = rec_chat_frontier.state().state_root();
    let rec_dir_root = rec_dir_frontier.state().state_root();

    let rec_chat_commit =
        tip_commit_hash_for(&restored.restored_host, restored.chat_wl, rec_chat_tick)?;
    let rec_dir_commit =
        tip_commit_hash_for(&restored.restored_host, restored.dir_wl, rec_dir_tick)?;

    if rec_chat_tick.as_u64() != bundle.chat_worldline.tip_frontier_tick {
        return Err(PortableBundleError::ManifestTipMismatch {
            worldline: "chat_worldline",
            field: "tip_frontier_tick",
            manifest_value: bundle.chat_worldline.tip_frontier_tick.to_string(),
            recovered_value: rec_chat_tick.as_u64().to_string(),
        });
    }
    if rec_chat_root != bundle.chat_worldline.tip_state_root {
        return Err(PortableBundleError::ManifestTipMismatch {
            worldline: "chat_worldline",
            field: "tip_state_root",
            manifest_value: hex32(&bundle.chat_worldline.tip_state_root),
            recovered_value: hex32(&rec_chat_root),
        });
    }
    if rec_chat_commit != bundle.chat_worldline.tip_commit_hash {
        return Err(PortableBundleError::ManifestTipMismatch {
            worldline: "chat_worldline",
            field: "tip_commit_hash",
            manifest_value: hex32(&bundle.chat_worldline.tip_commit_hash),
            recovered_value: hex32(&rec_chat_commit),
        });
    }
    if rec_dir_tick.as_u64() != bundle.director_worldline.tip_frontier_tick {
        return Err(PortableBundleError::ManifestTipMismatch {
            worldline: "director_worldline",
            field: "tip_frontier_tick",
            manifest_value: bundle.director_worldline.tip_frontier_tick.to_string(),
            recovered_value: rec_dir_tick.as_u64().to_string(),
        });
    }
    if rec_dir_root != bundle.director_worldline.tip_state_root {
        return Err(PortableBundleError::ManifestTipMismatch {
            worldline: "director_worldline",
            field: "tip_state_root",
            manifest_value: hex32(&bundle.director_worldline.tip_state_root),
            recovered_value: hex32(&rec_dir_root),
        });
    }
    if rec_dir_commit != bundle.director_worldline.tip_commit_hash {
        return Err(PortableBundleError::ManifestTipMismatch {
            worldline: "director_worldline",
            field: "tip_commit_hash",
            manifest_value: hex32(&bundle.director_worldline.tip_commit_hash),
            recovered_value: hex32(&rec_dir_commit),
        });
    }
    Ok(())
}

pub(super) fn assemble_four_property_report(
    bundle: &PresentationEvidenceBundleV1,
    bytes: &[u8],
    structural_report: WalStructuralValidityReportV1,
    ack_report: AcknowledgmentCoverageReportV1,
    restored: RestoredWalHost,
) -> Result<(TrustedRuntimeHost, FourPropertyPortabilityReportV1), PortableBundleError> {
    verify_manifest_tips_against_restored_host(bundle, &restored)?;
    let bundle_digest = blake3::hash(bytes);
    let RestoredWalHost {
        mut restored_host,
        chat_wl,
        dir_wl,
        chat_warp_id,
        dir_warp_id,
        participant_ids,
        recovered_envelope_count,
        provenance_entry_count,
        receipt_correlation_count,
    } = restored;

    let rec_chat_frontier = restored_host
        .runtime()
        .worldlines()
        .get(&chat_wl)
        .ok_or_else(|| PortableBundleError::SemanticRecoveryFailed("chat wl".to_owned()))?;
    let rec_dir_frontier = restored_host
        .runtime()
        .worldlines()
        .get(&dir_wl)
        .ok_or_else(|| PortableBundleError::SemanticRecoveryFailed("dir wl".to_owned()))?;
    let rec_chat_tick = rec_chat_frontier.frontier_tick();
    let rec_dir_tick = rec_dir_frontier.frontier_tick();
    let rec_chat_root = rec_chat_frontier.state().state_root();
    let rec_dir_root = rec_dir_frontier.state().state_root();

    // Read recovered `W_director` snapshot & query paginated `causal_receipt_history` across both worlds (`R-7`)!
    let dir_store = restored_host
        .runtime()
        .worldlines()
        .get(&dir_wl)
        .ok_or_else(|| {
            PortableBundleError::SemanticRecoveryFailed("missing W_director frontier".to_owned())
        })?
        .state()
        .warp_state()
        .store(&dir_warp_id)
        .ok_or_else(|| {
            PortableBundleError::SemanticRecoveryFailed("missing dir store".to_owned())
        })?;
    let dir_snap = DirectorSnapshotV1::read_from_store(dir_store, &bundle.director_config.cue_id)
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

    let dir_entries = collect_all_causal_receipt_entries(
        &mut restored_host,
        dir_wl,
        rec_dir_tick,
        32,
        MAX_BUNDLE_WAL_COMMITS,
    )
    .map_err(PortableBundleError::SemanticRecoveryFailed)?;
    let chat_entries = collect_all_causal_receipt_entries(
        &mut restored_host,
        chat_wl,
        rec_chat_tick,
        64,
        MAX_BUNDLE_WAL_COMMITS,
    )
    .map_err(PortableBundleError::SemanticRecoveryFailed)?;

    let obs_rule_a = rule_id_for_name("cmd/director/observe_award");
    let obs_rule_b = rule_id_for_name(CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD);
    let mut applied_observe_entries: Vec<(&CausalReceiptHistoryEntry, DirectorObserveAwardVars)> =
        Vec::new();
    for entry in &dir_entries {
        if let Some(env) = restored_host
            .runtime()
            .witnessed_submission_envelope(&entry.submission_id)
        {
            let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            if let Ok((op_id, vars_bytes)) = echo_wasm_abi::unpack_intent_v1(intent_bytes)
                && op_id == OP_DIRECTOR_OBSERVE_AWARD
                && let Some(obs_vars) = decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes)
                && obs_vars.cue_id == bundle.director_config.cue_id
                && let Some(prov_t) = entry.receipt_ref.worldline_tick_after.checked_sub(1)
                && restored_host
                    .provenance()
                    .entry(dir_wl, prov_t)
                    .ok()
                    .is_some_and(|pe| {
                        let rule_applied = pe.tick_receipt.as_ref().is_some_and(|tr| {
                            tr.entries().iter().any(|re| {
                                re.disposition == TickReceiptDisposition::Applied
                                    && (re.rule_id == obs_rule_a || re.rule_id == obs_rule_b)
                            })
                        });
                        let mutated = pe.patch.as_ref().is_some_and(|p| {
                            let obs_n = crate::director::director_obs_node_id(
                                &bundle.director_config.cue_id,
                            );
                            p.ops.iter().any(|op| {
                                matches!(
                                    op,
                                    warp_core::WarpOp::SetAttachment { key, value: Some(_) }
                                        if matches!(key.owner, warp_core::AttachmentOwner::Node(nk) if nk.local_id == obs_n)
                                )
                            })
                        });
                        rule_applied && mutated
                    })
            {
                applied_observe_entries.push((entry, obs_vars));
            }
        }
    }
    let consumer_opt = if applied_observe_entries.len() == 1
        && applied_observe_entries[0].0.causal_parent_receipts.len() == 1
    {
        Some(&applied_observe_entries[0])
    } else {
        None
    };

    let (
        proj_consumer,
        cited_hex,
        proj_producer,
        rederived_award,
        ord_opt,
        consec_opt,
        bid_scores,
        claimed_bound_opt,
    ) = if let Some((ce, obs_vars)) = consumer_opt {
        let claimed_bound =
            BoundFloorAwardEnvelopeV1::from_canonical_cbor(&obs_vars.bound_envelope_cbor)
                .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        let parent_ref: CausalTickReceiptRef = ce.causal_parent_receipts[0];
        let prod = chat_entries
            .iter()
            .find(|e| e.receipt_ref == parent_ref)
            .ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed(
                    "cited parent absent in recovered W_chat causal_receipt_history".to_owned(),
                )
            })?;
        let prov_tick = parent_ref
            .worldline_tick_after
            .checked_sub(1)
            .ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("parent tick 0".to_owned())
            })?;
        let prov = restored_host.provenance();
        let p_entry = prov
            .entry(chat_wl, prov_tick)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        let p_receipt = p_entry.tick_receipt.as_ref().ok_or_else(|| {
            PortableBundleError::SemanticRecoveryFailed("missing parent receipt".to_owned())
        })?;
        let p_wl_patch = p_entry.patch.as_ref().ok_or_else(|| {
            PortableBundleError::SemanticRecoveryFailed("missing parent patch".to_owned())
        })?;
        let warp_patch = WarpTickPatchV1::new(
            p_wl_patch.policy_id(),
            p_wl_patch.rule_pack_id(),
            TickCommitStatus::Committed,
            p_wl_patch.in_slots.clone(),
            p_wl_patch.out_slots.clone(),
            p_wl_patch.ops.clone(),
        );
        let base_chat_state = restored_host
            .runtime()
            .worldlines()
            .get(&chat_wl)
            .ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("missing W_chat frontier".to_owned())
            })?
            .state();
        let before_st = prov
            .replay_worldline_state_at(chat_wl, base_chat_state, prov_tick)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        let after_st = prov
            .replay_worldline_state_at(chat_wl, base_chat_state, parent_ref.worldline_tick_after)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        let before_store = before_st.warp_state().store(&chat_warp_id).ok_or_else(|| {
            PortableBundleError::SemanticRecoveryFailed("before store".to_owned())
        })?;
        let before_room = RoomSnapshot::read_from_store(before_store, &participant_ids)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

        let mut ord_count: u32 = 0;
        let mut t: u64 = 0;
        while t <= prov_tick.as_u64() {
            let e = prov
                .entry(chat_wl, WorldlineTick::from_raw(t))
                .map_err(|err| PortableBundleError::SemanticRecoveryFailed(err.to_string()))?;
            if let (Some(tr), Some(patch)) = (e.tick_receipt.as_ref(), e.patch.as_ref())
                && is_applied_resolve_bids_with_floor_mutation(tr, &patch.ops)
            {
                ord_count = ord_count.saturating_add(1);
            }
            t = t.saturating_add(1);
        }

        let award = derive_floor_award(
            before_st.warp_state(),
            &AppliedAwardTransition {
                warp_id: chat_warp_id,
                participant_ids: &participant_ids,
                expected_worldline_id: chat_wl,
                expected_branch: &bundle.chat_worldline.branch_name,
                expected_writer_tag: "default",
                actual_worldline_id: chat_wl,
                actual_branch: &bundle.chat_worldline.branch_name,
                actual_writer_tag: "default",
                worldline_tick_after: parent_ref.worldline_tick_after,
                commit_global_tick: Some(parent_ref.commit_global_tick),
                commit_hash: parent_ref.commit_hash,
                receipt: p_receipt,
                patch: &warp_patch,
                ticketed_receipt_ref: Some(parent_ref),
            },
            after_st.warp_state(),
        )
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

        let scores = if let Some(round) = &before_room.active_round {
            let recent_authors: Vec<&str> = before_room
                .messages
                .iter()
                .rev()
                .take(bundle.floor_policy.recency_turn_window)
                .map(|m| m.author_id.as_str())
                .collect();
            let mut rows = Vec::with_capacity(round.slot_ids.len());
            for sid in &round.slot_ids {
                if let Some(slot) = before_room.active_slots.get(sid) {
                    let pen = if recent_authors.contains(&slot.agent_id.as_str()) {
                        bundle.floor_policy.recency_penalty_tenths
                    } else {
                        0
                    };
                    let (raw_s, fin_s) = match &slot.state {
                        BidSlotState::Score { score_tenths, .. } => {
                            (Some(*score_tenths), Some(score_tenths.saturating_sub(pen)))
                        }
                        _ => (None, None),
                    };
                    rows.push(RoundBidScoreSummaryV1 {
                        slot_id: slot.slot_id.clone(),
                        agent_id: slot.agent_id.clone(),
                        raw_score_tenths: raw_s,
                        recency_penalty_tenths: if raw_s.is_some() { pen } else { 0 },
                        final_score_tenths: fin_s,
                        threshold_tenths: round.threshold_tenths,
                        is_winner: slot.slot_id == award.winning_slot_id,
                    });
                }
            }
            rows
        } else {
            Vec::new()
        };

        (
            Some(project_recovered_history_entry(ce)),
            Some(hex::encode(parent_ref.to_canonical_bytes())),
            Some(project_recovered_history_entry(prod)),
            Some(award),
            Some(ord_count),
            Some(before_room.floor.consecutive_bots),
            scores,
            Some((claimed_bound, obs_vars.bound_envelope_cbor.clone())),
        )
    } else {
        (None, None, None, None, None, None, Vec::new(), None)
    };

    let semantic_matches = match (
        &dir_snap.observed,
        &dir_snap.focus,
        &rederived_award,
        &claimed_bound_opt,
        ord_opt,
        consec_opt,
    ) {
        (None, None, None, None, None, None) => applied_observe_entries.is_empty(),
        (
            Some(obs),
            focus_opt,
            Some(award),
            Some((claimed_bound, _raw_bound_cbor)),
            Some(actual_ord),
            Some(actual_consec),
        ) => {
            let cfg = &bundle.director_config;
            let b = &claimed_bound.binding;
            let binding_ok = b.schema_version == DIRECTOR_REQUEST_BINDING_SCHEMA_V1
                && b.show_revision == cfg.show_revision
                && b.session_id == cfg.session_id
                && b.director_branch == cfg.director_worldline_id
                && b.director_branch == bundle.director_worldline.branch_name
                && b.cue_id == cfg.cue_id
                && b.subject_branch == cfg.subject_branch
                && b.expected_subject_genesis_root == cfg.expected_subject_genesis_root
                && b.selector == cfg.selector
                && actual_ord == cfg.selector.resolved_bid_round_ordinal
                && actual_consec == cfg.selector.expected_consecutive_bots_before;
            let digest_ok = claimed_bound
                .canonical_digest()
                .is_ok_and(|d| obs.bound_envelope_digest_hex == hex32(&d));
            let canonical_award_ok = match (
                claimed_bound.award.to_canonical_cbor(),
                award.to_canonical_cbor(),
            ) {
                (Ok(claimed_bytes), Ok(derived_bytes)) => claimed_bytes == derived_bytes,
                _ => false,
            };
            let obs_ok = obs.source_posture == "ticketed_receipt"
                && obs.winner_agent_id == award.winner_agent_id
                && obs.lease_id == award.lease_id
                && obs.round_id == award.round_id
                && obs.winning_slot_id == award.winning_slot_id
                && obs.epoch == award.epoch;
            let foc_ok = focus_opt.as_ref().is_none_or(|f| {
                f.winner_agent_id == award.winner_agent_id
                    && f.lease_id == award.lease_id
                    && f.consumed_observation_id == obs.observation_id
                    && f.award_observation_digest_hex == obs.bound_envelope_digest_hex
            });
            binding_ok
                && digest_ok
                && canonical_award_ok
                && obs_ok
                && foc_ok
                && applied_observe_entries.len() == 1
        }
        _ => false,
    };

    let semantic_report = SemanticEvidenceRecoveryReportV1 {
        recovered_from_original_wal: true,
        simulation_rules_reexecuted: false,
        recovered_submission_envelope_count: recovered_envelope_count,
        recovered_provenance_entry_count: provenance_entry_count,
        recovered_receipt_correlation_count: receipt_correlation_count,
        recovered_chat_frontier_tick: U64Str(rec_chat_tick.as_u64()),
        recovered_chat_state_root_hex: hex32(&rec_chat_root),
        recovered_director_frontier_tick: U64Str(rec_dir_tick.as_u64()),
        recovered_director_state_root_hex: hex32(&rec_dir_root),
        causal_history_completeness: "Established".to_owned(),
        recovered_causal_chain: RecoveredCausalFocusChainV1 {
            focus: dir_snap.focus,
            observed_award: dir_snap.observed,
            director_consumer_entry: proj_consumer,
            cited_chat_parent_ref_hex: cited_hex,
            chat_producer_entry: proj_producer,
            rederived_chat_award: rederived_award,
            resolved_bid_round_ordinal: ord_opt,
            consecutive_bots_before: consec_opt,
            round_bid_scores: bid_scores,
            history_completeness: "Established".to_owned(),
            in_memory_wal_fresh_restore_verified: true,
            semantic_award_matches_rederived_parent: semantic_matches,
        },
    };

    // ---------------------------------------------------------------------
    // PROPERTY 4: Resumable Writer Recovery Posture (explicitly separate!)
    // ---------------------------------------------------------------------
    let unestablished_count = restored_host
        .runtime()
        .admission_coverage_unestablished()
        .len();
    let writer_report = ResumableWriterPostureReportV1 {
            posture: "out_of_scope_read_only_verifier".to_owned(),
            unestablished_writer_worldline_count: unestablished_count,
            crate_private_seams: vec![
                "WorldlineRuntime::attest_complete_witnessed_submissions (pub(crate) in warp-core 845b531)".to_owned(),
                "TrustedRuntimeWal::last_synced_commit_digest (private in warp-core 845b531)".to_owned(),
                "TrustedRuntimeWalConfig::from_in_memory_store (absent; in_memory() starts empty, filesystem() requires std::fs)".to_owned(),
            ],
        };

    let _ = CAUSAL_TICK_RECEIPT_REF_LEN;
    let full_report = FourPropertyPortabilityReportV1 {
        bundle_digest_hex: hex32(bundle_digest.as_bytes()),
        bundle_byte_len: bytes.len(),
        bridge_diagnostics_present: bundle.optional_bridge_diagnostics.is_some(),
        wal_structural_validity: structural_report,
        acknowledgment_coverage: ack_report,
        semantic_evidence_recovery: semantic_report,
        resumable_writer_recovery: writer_report,
    };

    Ok((restored_host, full_report))
}
