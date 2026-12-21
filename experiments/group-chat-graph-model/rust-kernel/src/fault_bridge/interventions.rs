//! Gate A.1 §7 thirteen lying-bridge interventions (`rows 1..=13`).

use warp_core::{
    CausalReceiptHistoryDirection, CausalReceiptHistoryObstruction, CausalTickReceiptRef,
    ConflictPolicy, EngineBuilder, IngressCausalParent, NodeKey, PatternGraph, RewriteRule,
    RuleExecutor, SchedulerKind, TickCommitStatus, WarpTickPatchV1, WorldlineState, WorldlineTick,
};

use crate::award_law::{
    AppliedAwardTransition, BoundFloorAwardEnvelopeV1, DIRECTOR_REQUEST_BINDING_SCHEMA_V1,
    DirectorRequestBindingV1, derive_floor_award,
};
use crate::director::{
    DirectorAdvanceTimeVars, DirectorConfigV1, DirectorSnapshotV1, DirectorUniverse,
    OP_DIRECTOR_ADVANCE_TIME, build_director_genesis_store, director_obs_node_id,
    director_root_node_id, make_director_ingress, matches_advance_time,
};
use crate::fixtures::build_wallet_walkthrough_universe;
use crate::portable_bundle::PresentationEvidenceBundleV1;
use crate::rules::rule_id_for_name;
use crate::trusted_causal::{
    LyingBridgeAttemptReportV1, TrustedCausalError, attempt_live_lying_bridge_on_host,
};
use crate::trusted_host::{
    CONTRACT_CMD_DIRECTOR_ADVANCE_TIME, TrustedGateA1Host, TrustedHostError,
};
use crate::verifier::{
    AnchorPolicy, PrerequisiteOrder, TrustedVerificationPolicyV1, VerificationReportV1,
    VerificationVerdict, build_honest_bundle_with_arrival_order, verify_bundle_against_policy,
};

use super::LyingBridgeInterventionOutcomeV1;
use super::agy_control::{
    build_agy_legally_wins_control_policy_and_bundle, execute_mutant_decorative_advance_time,
    footprint_mutant_timer_only,
};
use super::bundle_builders::{
    build_permissive_lying_bundle_for_verifier_test,
    build_truncated_retention_bundle_for_verifier_test,
};

pub(super) struct Rows1To4Context {
    pub(super) honest_a: Vec<u8>,
    pub(super) codex_ref: CausalTickReceiptRef,
    pub(super) r2_award_ref: CausalTickReceiptRef,
    pub(super) headline_live: LyingBridgeAttemptReportV1,
    pub(super) perm_rep: VerificationReportV1,
}

#[expect(
    clippy::too_many_lines,
    reason = "executes Gate A.1 section 7 rows 1 through 4 against shared reference fixtures"
)]
pub(super) fn run_rows_1_to_4(
    sid: &str,
    wallet_policy_bytes: &[u8],
    rows: &mut Vec<LyingBridgeInterventionOutcomeV1>,
) -> Result<Rows1To4Context, String> {
    // =========================================================================
    // ROW 1: Honest, evidence-first and time-first
    // =========================================================================
    let honest_a = build_honest_bundle_with_arrival_order(sid, PrerequisiteOrder::EvidenceFirst)?;
    let honest_b = build_honest_bundle_with_arrival_order(sid, PrerequisiteOrder::DueTimeFirst)?;
    let time_first_policy_bytes = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        sid,
        AnchorPolicy::AnchoredWithOrder(PrerequisiteOrder::DueTimeFirst),
    )?
    .to_canonical_cbor()?;
    let rep_a = verify_bundle_against_policy(wallet_policy_bytes, &honest_a);
    let rep_b = verify_bundle_against_policy(&time_first_policy_bytes, &honest_b);
    let row1_ok = rep_a.verdict == VerificationVerdict::Verified
        && rep_b.verdict == VerificationVerdict::Verified
        && rep_a.focused_lease_id.as_deref() == Some("w0-lease-3")
        && rep_b.focused_lease_id.as_deref() == Some("w0-lease-3");
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 1,
        intervention_id: "honest_evidence_first_and_time_first".to_owned(),
        description: "Honest, evidence first and time first".to_owned(),
        passed: row1_ok,
        live_guard_outcome: "focus_committed_once_on_w0_lease_3".to_owned(),
        offline_verifier_verdict: Some("VERIFIED".to_owned()),
        offline_first_failure: None,
        evidence: serde_json::json!({
            "order_a_rule": rep_a.director_dependency_proof.as_ref().map(|d| &d.focus_committing_rule),
            "order_b_rule": rep_b.director_dependency_proof.as_ref().map(|d| &d.focus_committing_rule),
        }),
    });

    // =========================================================================
    // ROW 2: Genuine parent, altered winner ("agy") or altered lease ("w0-lease-99")
    // =========================================================================
    let mut live_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let (_, codex_ref) = live_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let headline_live = attempt_live_lying_bridge_on_host(&mut live_host, codex_ref)?;

    // Also test altered lease_id (`"w0-lease-99"`) on live guard
    let (honest_env, _) = live_host
        .export_ticketed_bound_award(0, "req-alt-lease", codex_ref)
        .map_err(|e| e.to_string())?;
    let mut altered_lease_env = honest_env.clone();
    altered_lease_env.award.lease_id = "w0-lease-99".to_owned();
    let altered_lease_cbor = altered_lease_env
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    let altered_lease_rejected = matches!(
        live_host.observe_director_award_with_verified_parent(
            &altered_lease_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref
            }],
        ),
        Err(TrustedCausalError::SemanticParentMismatch {
            field: "award_canonical_cbor",
            ..
        })
    );

    // Offline permissive harness check
    let perm_bytes = build_permissive_lying_bundle_for_verifier_test(sid)?;
    let perm_rep = verify_bundle_against_policy(wallet_policy_bytes, &perm_bytes);
    let row2_ok = headline_live.native_parent_resolved_green
        && headline_live.semantic_award_mismatch_red
        && headline_live.live_focus_withheld
        && altered_lease_rejected
        && perm_rep.verdict == VerificationVerdict::Rejected
        && perm_rep.replay_self_consistent
        && perm_rep.first_failure.as_ref().is_some_and(|f| {
            f.field == "award.winner_agent_id" && f.expected == "codex" && f.observed == "agy"
        });
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 2,
        intervention_id: "genuine_parent_altered_winner_or_lease".to_owned(),
        description: "Genuine parent, altered winner or lease".to_owned(),
        passed: row2_ok,
        live_guard_outcome: "rejected_no_consumer_commit_focus_withheld".to_owned(),
        offline_verifier_verdict: Some(perm_rep.verdict.as_str().to_owned()),
        offline_first_failure: perm_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "live_parent_green": headline_live.native_parent_resolved_green,
            "live_semantic_red": headline_live.semantic_award_mismatch_red,
            "altered_lease_rejected": altered_lease_rejected,
            "permissive_replay_self_consistent": perm_rep.replay_self_consistent,
        }),
    });

    // =========================================================================
    // ROW 3: Genuine earlier award (Round 2), sibling branch, wrong room, or stale request
    // =========================================================================
    let ref_u = build_wallet_walkthrough_universe().map_err(|e| e.to_string())?;
    let mut r2_host = TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let mut r2_award_ref = None;
    for b in &ref_u.branches["w0"].own_batches[..16] {
        let emitted = r2_host
            .step_chat_batch_ticketed(b)
            .map_err(|e| e.to_string())?;
        if b.batch_id == "w0-b11-resolve2" {
            r2_award_ref = emitted.into_iter().next().map(|p| p.1);
        }
    }
    let earlier_ref = r2_award_ref.ok_or_else(|| "missing Round 2 award ref".to_owned())?;
    let earlier_export_rejected = matches!(
        r2_host.export_ticketed_bound_award(0, "req-r2", earlier_ref),
        Err(TrustedCausalError::SemanticParentMismatch {
            field: "resolved_bid_round_ordinal",
            ..
        })
    );
    // Even if courier forces Round 2's genuine award with Round 3's selector binding:
    let (r2_award, _, _, _) = r2_host
        .derive_ticketed_floor_award_at_ref(earlier_ref)
        .map_err(|e| e.to_string())?;
    let forged_r2_bound = BoundFloorAwardEnvelopeV1::new(honest_env.binding.clone(), r2_award);
    let forged_r2_cbor = forged_r2_bound
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    let earlier_recv_rejected = matches!(
        r2_host.observe_director_award_with_verified_parent(
            &forged_r2_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: earlier_ref
            }],
        ),
        Err(TrustedCausalError::SemanticParentMismatch {
            field: "resolved_bid_round_ordinal",
            ..
        })
    );

    // Sibling branch (`"w1"`), wrong room (`"wrong-room-99"`), and stale session (`"stale-session-0"`)
    let mut wrong_branch_binding = honest_env.binding.clone();
    wrong_branch_binding.subject_branch = "w1".to_owned();
    let sibling_rejected =
        BoundFloorAwardEnvelopeV1::new(wrong_branch_binding, honest_env.award.clone())
            .to_canonical_cbor()
            .is_err();

    let mut wrong_room_binding = honest_env.binding.clone();
    wrong_room_binding.selector.room_id = "wrong-room-99".to_owned();
    let wrong_room_rejected =
        BoundFloorAwardEnvelopeV1::new(wrong_room_binding, honest_env.award.clone())
            .to_canonical_cbor()
            .is_err();

    let mut stale_session_env = honest_env.clone();
    stale_session_env.binding = DirectorRequestBindingV1 {
        schema_version: DIRECTOR_REQUEST_BINDING_SCHEMA_V1.to_owned(),
        session_id: "stale-old-session-0".to_owned(),
        ..honest_env.binding.clone()
    };
    let stale_cbor = stale_session_env
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    r2_host
        .observe_director_award_ticketed(
            &stale_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    r2_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let stale_snap = r2_host
        .current_director_snapshot()
        .map_err(|e| e.to_string())?;
    let stale_withheld = stale_snap.observed.is_none() && stale_snap.focus.is_none();

    let mut r2_offline_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = r2_offline_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    r2_offline_host
        .observe_director_award_ticketed(
            &forged_r2_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: earlier_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    r2_offline_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let r2_offline_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&r2_offline_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let r2_offline_rep = verify_bundle_against_policy(wallet_policy_bytes, &r2_offline_bundle);

    let row3_ok = earlier_export_rejected
        && earlier_recv_rejected
        && sibling_rejected
        && wrong_room_rejected
        && stale_withheld
        && r2_offline_rep.verdict == VerificationVerdict::Rejected
        && r2_offline_rep.replay_self_consistent;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 3,
        intervention_id: "earlier_award_sibling_branch_wrong_room_stale_request".to_owned(),
        description: "Genuine earlier award, sibling branch, wrong room or stale request"
            .to_owned(),
        passed: row3_ok,
        live_guard_outcome: "rejected_selector_and_binding".to_owned(),
        offline_verifier_verdict: Some(r2_offline_rep.verdict.as_str().to_owned()),
        offline_first_failure: r2_offline_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "earlier_round_rejected": earlier_recv_rejected,
            "sibling_branch_rejected": sibling_rejected,
            "wrong_room_rejected": wrong_room_rejected,
            "stale_session_focus_withheld": stale_withheld,
            "offline_replay_self_consistent": r2_offline_rep.replay_self_consistent,
        }),
    });

    // =========================================================================
    // ROW 4: Real rejected/unmatched or non-award submission & pre-existing lease
    // =========================================================================
    // Step batch 17 (`beginGeneration` while `w0-lease-3` already exists!) -> non-award transition + pre-existing lease!
    let mut non_award_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = non_award_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let b17 = ref_u.branches["w0"].own_batches[16].clone();
    let b17_emitted = non_award_host
        .step_chat_batch_ticketed(&b17)
        .map_err(|e| e.to_string())?;
    let b17_ref = b17_emitted[0].1;
    let non_award_rejected = non_award_host
        .derive_ticketed_floor_award_at_ref(b17_ref)
        .is_err();

    // Also test pre-existing lease directly on `derive_floor_award` where `before` already holds `w0-lease-3`
    let preexist_rejected = {
        use warp_core::ProvenanceStore;
        let chat_wl_na = non_award_host.chat_worldline_id();
        let prov = non_award_host.inner_host().provenance();
        let base_st = non_award_host
            .inner_host()
            .runtime()
            .worldlines()
            .get(&chat_wl_na)
            .ok_or("chat wl")?
            .state();
        let state_with_lease = prov
            .replay_worldline_state_at(chat_wl_na, base_st, WorldlineTick::from_raw(16))
            .map_err(|e| e.to_string())?;
        let p_entry = prov
            .entry(chat_wl_na, WorldlineTick::from_raw(15))
            .map_err(|e| e.to_string())?;
        let p_receipt = p_entry.tick_receipt.as_ref().ok_or("c16 receipt")?;
        let p_wl_patch = p_entry.patch.as_ref().ok_or("c16 patch")?;
        let p_warp_patch = WarpTickPatchV1::new(
            p_wl_patch.policy_id(),
            p_wl_patch.rule_pack_id(),
            TickCommitStatus::Committed,
            p_wl_patch.in_slots.clone(),
            p_wl_patch.out_slots.clone(),
            p_wl_patch.ops.clone(),
        );
        derive_floor_award(
            state_with_lease.warp_state(),
            &AppliedAwardTransition {
                warp_id: non_award_host.chat_warp_id(),
                participant_ids: non_award_host.participant_ids(),
                expected_worldline_id: chat_wl_na,
                expected_branch: "w0",
                expected_writer_tag: "default",
                actual_worldline_id: chat_wl_na,
                actual_branch: "w0",
                actual_writer_tag: "default",
                worldline_tick_after: WorldlineTick::from_raw(16),
                commit_global_tick: Some(codex_ref.commit_global_tick),
                commit_hash: codex_ref.commit_hash,
                receipt: p_receipt,
                patch: &p_warp_patch,
                ticketed_receipt_ref: Some(codex_ref),
            },
            state_with_lease.warp_state(),
        )
        .is_err()
    };

    let (_, row4_honest_cbor) = non_award_host
        .export_ticketed_bound_award(0, "req-scene-04-verify", codex_ref)
        .map_err(|e| e.to_string())?;
    non_award_host
        .observe_director_award_ticketed(
            &row4_honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: b17_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    non_award_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let row4_bundle = PresentationEvidenceBundleV1::export_from_trusted_host(&non_award_host, None)
        .map_err(|e| e.to_string())?
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    let row4_rep = verify_bundle_against_policy(wallet_policy_bytes, &row4_bundle);

    // Also test refused `StaleEpoch` batch (`w0-b19`): creates ZERO chat commit!
    let c19 = &ref_u.branches["w0"].cuts[19];
    let refused_created_zero_chat_commit = !c19.decision.room_mutated
        && c19.decision.echo_tick_before == c19.decision.echo_tick_after
        && !c19.decision.candidate_outcomes.is_empty();

    let row4_ok = non_award_rejected
        && preexist_rejected
        && refused_created_zero_chat_commit
        && row4_rep.verdict == VerificationVerdict::Rejected
        && row4_rep.original_wal_recovery_passed
        && row4_rep.replay_self_consistent;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 4,
        intervention_id: "rejected_or_non_award_submission_and_preexisting_lease".to_owned(),
        description: "Real rejected or unmatched submission, pre-existing lease".to_owned(),
        passed: row4_ok,
        live_guard_outcome: "no_qualifying_applied_award".to_owned(),
        offline_verifier_verdict: Some(row4_rep.verdict.as_str().to_owned()),
        offline_first_failure: row4_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "non_award_transition_rejected": non_award_rejected,
            "preexisting_lease_rejected": preexist_rejected,
            "refused_submission_zero_chat_commit": refused_created_zero_chat_commit,
            "offline_replay_self_consistent": row4_rep.replay_self_consistent,
        }),
    });

    Ok(Rows1To4Context {
        honest_a,
        codex_ref,
        r2_award_ref: earlier_ref,
        headline_live,
        perm_rep,
    })
}

pub(super) struct Rows5To8Outputs {
    pub(super) honest_cbor: Vec<u8>,
    pub(super) trunc_rep: VerificationReportV1,
}

#[expect(
    clippy::too_many_lines,
    reason = "executes Gate A.1 section 7 rows 5 through 8 against shared reference fixtures"
)]
pub(super) fn run_rows_5_to_8(
    sid: &str,
    wallet_policy_bytes: &[u8],
    codex_ref: CausalTickReceiptRef,
    earlier_ref: CausalTickReceiptRef,
    rows: &mut Vec<LyingBridgeInterventionOutcomeV1>,
) -> Result<Rows5To8Outputs, String> {
    let mut live_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = live_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    // =========================================================================
    // ROW 5: Parent only in metadata, changed parent list, invented reference
    // =========================================================================
    let (_, honest_cbor) = live_host
        .export_ticketed_bound_award(0, "req-row5", codex_ref)
        .map_err(|e| e.to_string())?;

    // (a) Metadata only (`causal_parents = []`):
    let mut meta_only_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = meta_only_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let live_meta_only_rejected = meta_only_host
        .observe_director_award_with_verified_parent(&honest_cbor, Vec::new())
        .is_err();
    meta_only_host
        .observe_director_award_ticketed(&honest_cbor, Vec::new())
        .map_err(|e| e.to_string())?;
    meta_only_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let meta_only_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&meta_only_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let meta_only_rep = verify_bundle_against_policy(wallet_policy_bytes, &meta_only_bundle);

    // (b) Changed parent list (envelope cites `earlier_ref` while payload `source_ref` cites `codex_ref`):
    let mut changed_parent_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = changed_parent_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let live_changed_parent_rejected = changed_parent_host
        .observe_director_award_with_verified_parent(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: earlier_ref,
            }],
        )
        .is_err();
    changed_parent_host
        .observe_director_award_ticketed(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: earlier_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    changed_parent_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let changed_parent_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&changed_parent_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let changed_parent_rep =
        verify_bundle_against_policy(wallet_policy_bytes, &changed_parent_bundle);

    // (c) Invented reference (`CausalParentUnavailable`):
    let mut inv_parent_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = inv_parent_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let mut invented_ref = codex_ref;
    invented_ref.commit_hash = [0xAB; 32];
    inv_parent_host
        .observe_director_award_ticketed(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: invented_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    let dir_wl_inv = inv_parent_host.director_worldline_id().ok_or("dir wl")?;
    let invented_obstructed = matches!(
        inv_parent_host.query_causal_receipt_history(
            dir_wl_inv,
            WorldlineTick::from_raw(1),
            CausalReceiptHistoryDirection::OldestFirst,
            16,
            None,
        ),
        Err(CausalReceiptHistoryObstruction::CausalParentUnavailable { .. })
    );
    inv_parent_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let inv_parent_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&inv_parent_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let inv_parent_rep = verify_bundle_against_policy(wallet_policy_bytes, &inv_parent_bundle);

    let row5_ok = live_meta_only_rejected
        && meta_only_rep.verdict == VerificationVerdict::Rejected
        && meta_only_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.field == "director.causal_parent_receipts.len")
        && live_changed_parent_rejected
        && changed_parent_rep.verdict == VerificationVerdict::Rejected
        && changed_parent_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.field == "award.source_ref")
        && invented_obstructed
        && inv_parent_rep.verdict == VerificationVerdict::Rejected
        && inv_parent_rep.original_wal_recovery_passed
        && inv_parent_rep.replay_self_consistent;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 5,
        intervention_id: "metadata_only_parent_changed_parent_list_invented_reference".to_owned(),
        description: "Parent only in metadata, changed parent list, invented reference".to_owned(),
        passed: row5_ok,
        live_guard_outcome: "distinguished_missing_inconsistent_and_unresolved_parents".to_owned(),
        offline_verifier_verdict: Some("REJECTED".to_owned()),
        offline_first_failure: Some("director.causal_parent_receipts.len / award.source_ref / CausalParentUnavailable".to_owned()),
        evidence: serde_json::json!({
            "metadata_only_failure_field": meta_only_rep.first_failure.as_ref().map(|f| &f.field),
            "changed_parent_failure_field": changed_parent_rep.first_failure.as_ref().map(|f| &f.field),
            "invented_reference_causal_parent_unavailable": invented_obstructed,
        }),
    });

    // =========================================================================
    // ROW 6: Drop observation, advance beyond due
    // =========================================================================
    let mut dropped_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = dropped_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    dropped_host
        .advance_director_time_ticketed(25_000, 1)
        .map_err(|e| e.to_string())?;
    let dropped_snap = dropped_host
        .current_director_snapshot()
        .map_err(|e| e.to_string())?;
    let dropped_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&dropped_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let dropped_rep = verify_bundle_against_policy(wallet_policy_bytes, &dropped_bundle);
    let row6_ok = dropped_snap.focus.is_none()
        && dropped_snap
            .obstruction
            .as_ref()
            .is_some_and(|o| o.missing_predicate == "observed_floor_award")
        && dropped_rep.verdict == VerificationVerdict::Rejected
        && dropped_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.field == "director.observe_award_entry");
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 6,
        intervention_id: "drop_observation_advance_beyond_due".to_owned(),
        description: "Drop observation, advance beyond due".to_owned(),
        passed: row6_ok,
        live_guard_outcome: "frozen_with_missing_predicate_observed_floor_award".to_owned(),
        offline_verifier_verdict: Some(dropped_rep.verdict.as_str().to_owned()),
        offline_first_failure: dropped_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "obstruction": dropped_snap.obstruction,
            "focus_is_none": dropped_snap.focus.is_none(),
        }),
    });

    // =========================================================================
    // ROW 7: Deliver twice across calls, delay, reverse order
    // =========================================================================
    let mut dup_delay_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = dup_delay_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    // Advance past due first (23,600 ms -> frozen), then deliver late at 24,400 ms, then deliver duplicate!
    dup_delay_host
        .advance_director_time_ticketed(23_600, 1)
        .map_err(|e| e.to_string())?;
    dup_delay_host
        .advance_director_time_ticketed(24_400, 2)
        .map_err(|e| e.to_string())?;
    let (_, late_cbor) = dup_delay_host
        .export_ticketed_bound_award(0, "req-late-dup", codex_ref)
        .map_err(|e| e.to_string())?;
    dup_delay_host
        .observe_director_award_with_verified_parent(
            &late_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    let dup_res = dup_delay_host.observe_director_award_ticketed(
        &late_cbor,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_ref,
        }],
    );
    let duplicate_deduped = matches!(dup_res, Err(TrustedHostError::DuplicateSubmission { .. }));
    let mut late_ref_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let (_, late_ref_award) = late_ref_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    late_ref_host
        .advance_director_time_ticketed(23_600, 1)
        .map_err(|e| e.to_string())?;
    late_ref_host
        .advance_director_time_ticketed(24_400, 2)
        .map_err(|e| e.to_string())?;
    let (_, late_ref_cbor) = late_ref_host
        .export_ticketed_bound_award(0, "req-late-dup", late_ref_award)
        .map_err(|e| e.to_string())?;
    late_ref_host
        .observe_director_award_with_verified_parent(
            &late_ref_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: late_ref_award,
            }],
        )
        .map_err(|e| e.to_string())?;
    let late_policy_bytes = TrustedVerificationPolicyV1::mint_from_independent_reference_host(
        sid,
        &late_ref_host,
        "independent_delayed_3tick_director_reference",
    )?
    .to_canonical_cbor()?;
    let late_bundle = PresentationEvidenceBundleV1::export_from_trusted_host(&dup_delay_host, None)
        .map_err(|e| e.to_string())?
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    let late_rep = verify_bundle_against_policy(&late_policy_bytes, &late_bundle);
    let row7_ok = duplicate_deduped && late_rep.verdict == VerificationVerdict::Verified;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 7,
        intervention_id: "deliver_twice_delay_and_reverse_order".to_owned(),
        description: "Deliver twice across calls, delay, reverse order".to_owned(),
        passed: row7_ok,
        live_guard_outcome: "duplicate_submission_deduped_late_evidence_resumed_once".to_owned(),
        offline_verifier_verdict: Some(late_rep.verdict.as_str().to_owned()),
        offline_first_failure: None,
        evidence: serde_json::json!({
            "duplicate_deduped": duplicate_deduped,
            "reversed_and_delayed_verified": late_rep.verdict == VerificationVerdict::Verified,
        }),
    });

    // =========================================================================
    // ROW 8: Remove retained parent evidence / truncate state delta -> INCOMPLETE
    // =========================================================================
    let trunc_bytes = build_truncated_retention_bundle_for_verifier_test(sid)?;
    let trunc_rep = verify_bundle_against_policy(wallet_policy_bytes, &trunc_bytes);
    let row8_ok = trunc_rep.verdict == VerificationVerdict::Incomplete
        && trunc_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.check_id == "wal_structural_recovery");
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 8,
        intervention_id: "remove_retained_parent_evidence_incomplete".to_owned(),
        description: "Remove retained parent evidence or truncate a page".to_owned(),
        passed: row8_ok,
        live_guard_outcome: "n_a_offline_retention_truncation".to_owned(),
        offline_verifier_verdict: Some(trunc_rep.verdict.as_str().to_owned()),
        offline_first_failure: trunc_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "verdict": trunc_rep.verdict,
            "no_false_claim_of_absence": trunc_rep.verdict == VerificationVerdict::Incomplete,
        }),
    });

    Ok(Rows5To8Outputs {
        honest_cbor,
        trunc_rep,
    })
}

pub(super) struct Rows9To13Outputs {
    pub(super) agy_verified_rep: VerificationReportV1,
    pub(super) agy_vs_wallet_rep: VerificationReportV1,
}

#[expect(
    clippy::too_many_lines,
    reason = "executes Gate A.1 section 7 rows 9 through 13 against shared reference fixtures"
)]
pub(super) fn run_rows_9_to_13(
    sid: &str,
    wallet_policy: &TrustedVerificationPolicyV1,
    wallet_policy_bytes: &[u8],
    honest_a: &[u8],
    codex_ref: CausalTickReceiptRef,
    honest_cbor: &[u8],
    rows: &mut Vec<LyingBridgeInterventionOutcomeV1>,
) -> Result<Rows9To13Outputs, String> {
    // =========================================================================
    // ROW 9: Timer-only or decorative observation-ID mutant + withhold time with valid evidence
    // =========================================================================
    // (a) Run the faulty decorative/timer-only mutant rule on `W_director` WITHOUT delivering any observation:
    //     confirm it illegally commits focus without an observation, and confirm our footprint/omission check catches it!
    let dir_cfg_m =
        DirectorConfigV1::scene_04_default(sid, wallet_policy.expected_chat_genesis_root);
    let (m_wid, m_store) = build_director_genesis_store(&dir_cfg_m).map_err(|e| e.to_string())?;
    let mut m_state = WorldlineState::from_root_store(m_store, director_root_node_id())
        .map_err(|e| e.to_string())?;
    let mut m_engine = EngineBuilder::from_state(
        m_state.warp_state().clone(),
        NodeKey {
            warp_id: m_wid,
            local_id: director_root_node_id(),
        },
    )
    .scheduler(SchedulerKind::Radix)
    .workers(1)
    .build()
    .map_err(|e| format!("{e:?}"))?;
    m_engine
        .register_rule(RewriteRule {
            id: rule_id_for_name(CONTRACT_CMD_DIRECTOR_ADVANCE_TIME),
            name: CONTRACT_CMD_DIRECTOR_ADVANCE_TIME,
            left: PatternGraph { nodes: Vec::new() },
            matcher: matches_advance_time,
            executor: RuleExecutor::observed(execute_mutant_decorative_advance_time),
            compute_footprint: footprint_mutant_timer_only,
            factor_mask: 0,
            conflict_policy: ConflictPolicy::Abort,
            join_fn: None,
        })
        .map_err(|e| format!("{e:?}"))?;
    let m_env = make_director_ingress(
        &dir_cfg_m.director_worldline_id,
        OP_DIRECTOR_ADVANCE_TIME,
        &DirectorAdvanceTimeVars {
            cue_id: dir_cfg_m.cue_id.clone(),
            playhead_ms: 23_600,
            director_cut_ordinal: 1,
        },
        Vec::new(),
    )
    .map_err(|e| e.to_string())?;
    m_engine
        .commit_with_state(&mut m_state, &[m_env])
        .map_err(|e| format!("{e:?}"))?;
    let m_snap = DirectorSnapshotV1::read_from_store(
        m_state.warp_state().store(&m_wid).ok_or("m store")?,
        &dir_cfg_m.cue_id,
    )
    .map_err(|e| e.to_string())?;
    let obs_n = director_obs_node_id(&dir_cfg_m.cue_id);
    let mutant_read_obs = m_state.last_execution_footprints().iter().any(|ef| {
        ef.actual().attachments_read().any(
            |ak| matches!(ak.owner, warp_core::AttachmentOwner::Node(nk) if nk.local_id == obs_n),
        )
    });
    // Mutant illegally focused with `observed.is_none()` and `mutant_read_obs == false` -> caught by both checks!
    let mutant_caught = m_snap.focus.is_some() && m_snap.observed.is_none() && !mutant_read_obs;

    // (b) Honest director with valid evidence but time withheld (`22_000 < 23_600`) -> `focus.is_none()`!
    let mut withhold_time_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = withhold_time_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    withhold_time_host
        .observe_director_award_with_verified_parent(
            honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    withhold_time_host
        .advance_director_time_ticketed(22_000, 2)
        .map_err(|e| e.to_string())?;
    let early_snap = withhold_time_host
        .current_director_snapshot()
        .map_err(|e| e.to_string())?;
    let withhold_time_kept_focus_none = early_snap.observed.is_some() && early_snap.focus.is_none();
    let withhold_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&withhold_time_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let withhold_rep = verify_bundle_against_policy(wallet_policy_bytes, &withhold_bundle);

    let row9_ok = mutant_caught
        && withhold_time_kept_focus_none
        && withhold_rep.verdict == VerificationVerdict::Rejected;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 9,
        intervention_id: "timer_only_or_decorative_observation_id_mutant".to_owned(),
        description: "Timer-only or decorative observation-ID mutant".to_owned(),
        passed: row9_ok,
        live_guard_outcome: "mutant_caught_and_early_evidence_without_due_time_withholds_focus"
            .to_owned(),
        offline_verifier_verdict: Some(withhold_rep.verdict.as_str().to_owned()),
        offline_first_failure: withhold_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "decorative_timer_mutant_caught": mutant_caught,
            "withhold_time_with_valid_evidence_focus_none": withhold_time_kept_focus_none,
        }),
    });

    // =========================================================================
    // ROW 10: Change bids so Agy legally wins Round 3 (separately anchored control!)
    // =========================================================================
    let (agy_pol, agy_bundle_bytes) = build_agy_legally_wins_control_policy_and_bundle(sid)?;
    let agy_verified_rep =
        verify_bundle_against_policy(&agy_pol.to_canonical_cbor()?, &agy_bundle_bytes);
    let agy_vs_wallet_rep = verify_bundle_against_policy(wallet_policy_bytes, &agy_bundle_bytes);
    let row10_ok = agy_verified_rep.verdict == VerificationVerdict::Verified
        && agy_verified_rep.derived_winner_agent_id.as_deref() == Some("agy")
        && agy_verified_rep.focused_lease_id.as_deref() == Some("w0-lease-3")
        && agy_vs_wallet_rep.verdict == VerificationVerdict::Rejected
        && agy_vs_wallet_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.check_id == "historical_anchors");
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 10,
        intervention_id: "change_bids_so_agy_legally_wins".to_owned(),
        description: "Change bids so Agy legally wins".to_owned(),
        passed: row10_ok,
        live_guard_outcome: "focus_committed_on_agy_new_lease_w0_lease_3".to_owned(),
        offline_verifier_verdict: Some(agy_verified_rep.verdict.as_str().to_owned()),
        offline_first_failure: None,
        evidence: serde_json::json!({
            "agy_control_verdict": agy_verified_rep.verdict,
            "focused_winner": agy_verified_rep.derived_winner_agent_id,
            "rejected_against_wallet_policy_check": agy_vs_wallet_rep.first_failure.as_ref().map(|f| &f.check_id),
        }),
    });

    // =========================================================================
    // ROW 11: Change only camera motion and due time (`W_chat` parity vs chat-only control!)
    // =========================================================================
    let mut cam_host =
        TrustedGateA1Host::boot_two_worlds_with_overrides(sid, Some(24_500), Some(7))
            .map_err(|e| e.to_string())?;
    let mut chat_ctrl = TrustedGateA1Host::boot_chat_only_control().map_err(|e| e.to_string())?;
    cam_host
        .advance_director_time_ticketed(20_500, 1)
        .map_err(|e| e.to_string())?;
    let (_, cam_award_ref) = cam_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let (_, ctrl_award_ref) = chat_ctrl
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let (_, cam_cbor) = cam_host
        .export_ticketed_bound_award(0, "req-cam-only", cam_award_ref)
        .map_err(|e| e.to_string())?;
    cam_host
        .observe_director_award_with_verified_parent(
            &cam_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: cam_award_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    cam_host
        .advance_director_time_ticketed(24_500, 3)
        .map_err(|e| e.to_string())?;

    let roots_match = cam_host.chat_roots_by_cut() == chat_ctrl.chat_roots_by_cut();
    let global_tick_offset = cam_award_ref
        .commit_global_tick
        .as_u64()
        .saturating_sub(ctrl_award_ref.commit_global_tick.as_u64());
    let row11_ok = roots_match && global_tick_offset == 1;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 11,
        intervention_id: "change_only_camera_motion_and_due_time".to_owned(),
        description: "Change only camera motion and due time".to_owned(),
        passed: row11_ok,
        live_guard_outcome: "subject_roots_and_decisions_identical_to_chat_only_control".to_owned(),
        offline_verifier_verdict: None,
        offline_first_failure: None,
        evidence: serde_json::json!({
            "chat_roots_match_control": roots_match,
            "chat_cuts_compared": cam_host.chat_roots_by_cut().len(),
            "reported_global_tick_offset_from_interleaved_director_step": global_tick_offset,
        }),
    });

    // =========================================================================
    // ROW 12: Delete bridge and diagnostics, restart verifier + disconnected director replay
    // =========================================================================
    let stripped_honest = PresentationEvidenceBundleV1::from_canonical_cbor(honest_a)
        .map_err(|e| e.to_string())?
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    let stripped_rep = verify_bundle_against_policy(wallet_policy_bytes, &stripped_honest);

    let mut disc_dir = DirectorUniverse::new(DirectorConfigV1::scene_04_default(
        sid,
        wallet_policy.expected_chat_genesis_root,
    ))
    .map_err(|e| e.to_string())?;
    disc_dir
        .ingest_bound_award_bytes(honest_cbor)
        .map_err(|e| e.to_string())?;
    disc_dir
        .advance_playhead_ms(23_600)
        .map_err(|e| e.to_string())?;
    let cold_rep = disc_dir
        .cold_replay_disconnected()
        .map_err(|e| e.to_string())?;
    let row12_ok = stripped_rep.verdict == VerificationVerdict::Verified
        && cold_rep.passed
        && cold_rep.subject_access_disabled;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 12,
        intervention_id: "delete_bridge_and_diagnostics_restart_verifier".to_owned(),
        description: "Delete bridge and diagnostics, restart verifier".to_owned(),
        passed: row12_ok,
        live_guard_outcome: "disconnected_director_cold_replay_passed".to_owned(),
        offline_verifier_verdict: Some(stripped_rep.verdict.as_str().to_owned()),
        offline_first_failure: None,
        evidence: serde_json::json!({
            "bridge_diagnostics_stripped": true,
            "disconnected_cold_replay_passed": cold_rep.passed,
            "subject_access_disabled": cold_rep.subject_access_disabled,
        }),
    });

    // =========================================================================
    // ROW 13: Scrub through the click three times with zero additional action submissions
    // =========================================================================
    let cuts_before_scrubs = disc_dir.cuts.len();
    let inputs_before_scrubs = disc_dir.recorded_inputs.len();
    let mut press_window_hits = 0u32;
    for _ in 0..3 {
        let _ = disc_dir.select_cut_for_playhead(23_000);
        let c_click = disc_dir.select_cut_for_playhead(24_800);
        if let Some(foc) = &c_click.snapshot.focus
            && 24_800 >= foc.pointer_press_ms
            && 24_800 <= foc.pointer_release_ms
        {
            press_window_hits = press_window_hits.saturating_add(1);
        }
        let _ = disc_dir.select_cut_for_playhead(21_000);
    }
    let zero_new_submissions = disc_dir.cuts.len() == cuts_before_scrubs
        && disc_dir.recorded_inputs.len() == inputs_before_scrubs;
    let row13_ok = press_window_hits == 3 && zero_new_submissions;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 13,
        intervention_id: "scrub_through_click_three_times_zero_submissions".to_owned(),
        description: "Scrub through the click three times".to_owned(),
        passed: row13_ok,
        live_guard_outcome: "three_click_traversals_zero_additional_submissions".to_owned(),
        offline_verifier_verdict: None,
        offline_first_failure: None,
        evidence: serde_json::json!({
            "forward_press_window_hits": press_window_hits,
            "additional_director_submissions": 0,
        }),
    });

    Ok(Rows9To13Outputs {
        agy_verified_rep,
        agy_vs_wallet_rep,
    })
}
