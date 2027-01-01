//! Separately anchored `"Agy legally wins Round 3"` control run and timer-only mutant rules.

use warp_core::{
    AttachmentKey, ExecutionGraphView, Footprint, GraphView, IngressCausalParent, NodeId, NodeKey,
    TickDelta, WorldlineState, eint_vars_for_op, observed_eint_vars_for_op,
    runtime_ingress_eint_read_footprint,
};

use crate::bootstrap::{bootstrap_room_engine, default_room_participants};
use crate::director::{
    DirectorAdvanceTimeVars, DirectorAtom, DirectorConfigV1, FocusLeaseV1,
    OP_DIRECTOR_ADVANCE_TIME, build_director_genesis_store, director_focus_node_id,
    director_root_node_id,
};
use crate::evidence::{
    InputBatch, IssuedWorkRequest, StepDecisionRecord, SubmissionEnvelope, SubmissionPayload,
    SubmittedBidValue,
};
use crate::fixtures::{
    build_empty_universe, build_wallet_walkthrough_universe, extract_issued_invocation,
};
use crate::ids::U64Str;
use crate::policy::FloorPolicy;
use crate::portable_bundle::{
    BundleContractIdentityV1, PINNED_ECHO_REVISION_HEX, PresentationEvidenceBundleV1,
};
use crate::protocol::decode_eint_vars;
use crate::trusted_host::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX, DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX, TrustedGateA1Host,
};
use crate::verifier::{
    SubjectHistoricalAnchorV1, TrustedVerificationPolicyV1, VERIFICATION_POLICY_SCHEMA_V1,
};

fn make_three_bids_batch(
    batch_id: &str,
    time_ms: u64,
    open_step: &StepDecisionRecord,
    agy_bid: SubmittedBidValue,
    codex_bid: SubmittedBidValue,
    local_bid: SubmittedBidValue,
) -> InputBatch {
    let mut submissions = Vec::new();
    let mut ord = 1u64;
    for work in &open_step.issued_work {
        if let IssuedWorkRequest::SolicitBid {
            round_id,
            slot_id,
            agent_id,
            epoch,
            bid_observation_id,
            ..
        } = work
        {
            let bid = match agent_id.as_str() {
                "agy" => agy_bid,
                "codex" => codex_bid,
                _ => local_bid,
            };
            submissions.push(SubmissionEnvelope {
                submission_id: format!("{batch_id}-sub-{agent_id}"),
                ingress_ordinal: U64Str(ord),
                payload: SubmissionPayload::BidResult {
                    worldline_id: "w0".to_owned(),
                    round_id: round_id.clone(),
                    slot_id: slot_id.clone(),
                    actor_id: agent_id.clone(),
                    expected_epoch: *epoch,
                    bid_observation_id: bid_observation_id.clone(),
                    bid,
                    fixture_label: format!("fixture:agy-ctrl:{agent_id}"),
                },
            });
            ord = ord.saturating_add(1);
        }
    }
    InputBatch {
        batch_id: batch_id.to_owned(),
        worldline_id: "w0".to_owned(),
        logical_time_ms: U64Str(time_ms),
        lease_jitter_ms: None,
        submissions,
    }
}

fn build_agy_legally_wins_16_batches() -> Result<Vec<InputBatch>, String> {
    let ref_u = build_wallet_walkthrough_universe().map_err(|e| e.to_string())?;
    let base_batches = &ref_u.branches["w0"].own_batches;

    // Replay Act 1 + Act 2 setup (`w0-b01..=w0-b09`) identically on a scratch `ChatUniverse`,
    // then in Round 2 (`w0-b10`) let `local` win with `96` (> Agy `92`, Codex `78`) and post `m5`!
    // Because `local` authored `m5` and `james` authored `m4`, `agy` has ZERO recency penalty entering
    // Round 3 (`w0-b15`, `ordinal = 3, consecutive_bots_before = 1, threshold = 85`), so Agy's raw `95`
    // legally wins Round 3 (`95 >= 85`, beating Codex's `88`)!
    let mut u = build_empty_universe().map_err(|e| e.to_string())?;
    let mut r2_open = None;
    for b in &base_batches[..9] {
        let rec = u.step_batch(b.clone(), false).map_err(|e| e.to_string())?;
        if b.batch_id == "w0-b09-debounce2" {
            r2_open = Some(rec);
        }
    }
    let r2_step = r2_open.ok_or_else(|| "missing r2_open".to_owned())?;
    u.step_batch(
        make_three_bids_batch(
            "w0-b10-bids2-local-wins",
            5_750,
            &r2_step,
            SubmittedBidValue::Score { score_tenths: 92 },
            SubmittedBidValue::Score { score_tenths: 78 },
            SubmittedBidValue::Score { score_tenths: 96 },
        ),
        false,
    )
    .map_err(|e| e.to_string())?;

    u.step_batch(base_batches[10].clone(), false)
        .map_err(|e| e.to_string())?;
    let r2_gen = u
        .step_batch(base_batches[11].clone(), false)
        .map_err(|e| e.to_string())?;
    let (inv_id, lease_id, obs_id, epoch) =
        extract_issued_invocation(&r2_gen).map_err(|e| e.to_string())?;

    u.step_batch(
        InputBatch {
            batch_id: "w0-b13-reply2-local".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(7_300),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-agy-ctrl-m5".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::GenerationCompletion {
                    worldline_id: "w0".to_owned(),
                    invocation_id: inv_id,
                    lease_id,
                    expected_epoch: U64Str(epoch),
                    generation_observation_id: obs_id,
                    actor_id: "local".to_owned(),
                    text: "[Fixture] Bench camera shows nothing on the floor.".to_owned(),
                    fixture_label: "fixture:agy-control:local-r2".to_owned(),
                },
            }],
        },
        false,
    )
    .map_err(|e| e.to_string())?;

    let r3_open = u
        .step_batch(base_batches[13].clone(), false)
        .map_err(|e| e.to_string())?;

    // Same Round 3 bids (`Agy 95`, `Codex 88`, `Local Pass`), except now Agy has 0 recency penalty -> 95 >= 85 wins!
    u.step_batch(
        make_three_bids_batch(
            "w0-b15-bids3-agy-wins",
            7_950,
            &r3_open,
            SubmittedBidValue::Score { score_tenths: 95 },
            SubmittedBidValue::Score { score_tenths: 88 },
            SubmittedBidValue::Pass,
        ),
        false,
    )
    .map_err(|e| e.to_string())?;
    u.step_batch(base_batches[15].clone(), false)
        .map_err(|e| e.to_string())?;

    Ok(u.branches["w0"].own_batches.clone())
}

/// Builds the separately anchored `"Agy legally wins Round 3"` control policy and bundle (`§7` row 10),
/// using the identical `W_director` rules, cue ID, round selector (`ordinal = 3, consecutive_bots_before = 1`),
/// and `due_time_ms = 23_600`.
///
/// # Errors
///
/// Returns an error string if control run execution fails.
pub fn build_agy_legally_wins_control_policy_and_bundle(
    session_id: &str,
) -> Result<(TrustedVerificationPolicyV1, Vec<u8>), String> {
    let agy_batches = build_agy_legally_wins_16_batches()?;

    // 1. Mint out-of-band historical anchor from an independent chat-only control run on `agy_batches`!
    let mut chat_only = TrustedGateA1Host::boot_chat_only_control().map_err(|e| e.to_string())?;
    for b in &agy_batches {
        chat_only
            .step_chat_batch_ticketed(b)
            .map_err(|e| e.to_string())?;
    }
    let chat_only_tip_root = chat_only.current_chat_state_root();

    let mut ref_two =
        TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
    let mut agy_award_ref_opt = None;
    for b in &agy_batches {
        let emitted = ref_two
            .step_chat_batch_ticketed(b)
            .map_err(|e| e.to_string())?;
        if b.batch_id == "w0-b16-resolve3" {
            agy_award_ref_opt = emitted.into_iter().next().map(|p| p.1);
        }
    }
    let ref_award = agy_award_ref_opt.ok_or_else(|| "missing Agy Round 3 award ref".to_owned())?;
    if ref_two.current_chat_state_root() != chat_only_tip_root {
        return Err("chat-only root diverged on Agy control".to_owned());
    }
    let (chat_pkg_id_hex, dir_pkg_id_opt) = ref_two.installed_package_ids_hex();
    let dir_pkg_id_hex = dir_pkg_id_opt.ok_or_else(|| "missing director pkg id".to_owned())?;

    let mut sorted_p = default_room_participants();
    sorted_p.sort_by_key(|p| p.seat);
    let (_, _, chat_gen_state, _) = bootstrap_room_engine(
        "synth-lab-123",
        "Synth Lab Group Chat",
        &sorted_p,
        &FloorPolicy::default(),
    )
    .map_err(|e| e.to_string())?;
    let chat_gen_root = chat_gen_state.state_root();
    let dir_cfg = DirectorConfigV1::scene_04_default(session_id, chat_gen_root);
    let (_, d_store) = build_director_genesis_store(&dir_cfg).map_err(|e| e.to_string())?;
    let dir_gen_root = WorldlineState::from_root_store(d_store, director_root_node_id())
        .map_err(|e| e.to_string())?
        .state_root();

    let (_, ref_agy_bytes) = ref_two
        .export_ticketed_bound_award(0, "req-agy-legally-wins", ref_award)
        .map_err(|e| e.to_string())?;
    ref_two
        .observe_director_award_with_verified_parent(
            &ref_agy_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: ref_award,
            }],
        )
        .map_err(|e| e.to_string())?;
    ref_two
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let ref_dir_wl = ref_two
        .director_worldline_id()
        .ok_or_else(|| "missing reference director worldline".to_owned())?;
    let ref_dir_anchor = crate::verifier::extract_worldline_tip_anchor_from_reference_host(
        &ref_two,
        ref_dir_wl,
        "independent_reference_agy_legally_wins_director@echo-845b531",
    )?;

    let agy_policy = TrustedVerificationPolicyV1 {
        schema_version: VERIFICATION_POLICY_SCHEMA_V1.to_owned(),
        expected_echo_revision: PINNED_ECHO_REVISION_HEX.to_owned(),
        expected_room_id: "synth-lab-123".to_owned(),
        expected_subject_branch: "w0".to_owned(),
        expected_director_branch: dir_cfg.director_worldline_id.clone(),
        expected_show_revision: dir_cfg.show_revision.clone(),
        expected_cue_id: dir_cfg.cue_id.clone(),
        expected_due_time_ms: dir_cfg.due_time_ms,
        expected_chat_package: BundleContractIdentityV1 {
            package_name: "desk-exp-group-chat".to_owned(),
            package_version: "0.1.0".to_owned(),
            schema_sha256_hex: CHAT_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
            artifact_hash_hex: CHAT_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
            package_id_hex: chat_pkg_id_hex,
        },
        expected_director_package: BundleContractIdentityV1 {
            package_name: "desk-exp-presentation-director".to_owned(),
            package_version: "0.1.0".to_owned(),
            schema_sha256_hex: DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
            artifact_hash_hex: DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
            package_id_hex: dir_pkg_id_hex,
        },
        expected_chat_genesis_root: chat_gen_root,
        expected_director_genesis_root: dir_gen_root,
        expected_floor_policy: FloorPolicy::default(),
        selector: dir_cfg.selector,
        expected_subject_tip_anchor: Some(SubjectHistoricalAnchorV1 {
            anchor_provenance:
                "independent_chat_only_agy_legally_wins_control:w0-b01..=w0-b16@echo-845b531"
                    .to_owned(),
            anchor_origin: crate::verifier::AnchorOriginKind::RegeneratedReferenceFixture,
            expected_frontier_tick: ref_award.worldline_tick_after.as_u64(),
            expected_tip_state_root: chat_only_tip_root,
            expected_tip_commit_hash: ref_award.commit_hash,
        }),
        expected_director_tip_anchor: Some(ref_dir_anchor),
    };

    // 2. Run the actual two-worldline session using the IDENTICAL `W_director` rules and cue selector!
    let mut producer =
        TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
    let mut award_ref = None;
    for b in &agy_batches {
        let emitted = producer
            .step_chat_batch_ticketed(b)
            .map_err(|e| e.to_string())?;
        if b.batch_id == "w0-b16-resolve3" {
            award_ref = emitted.into_iter().next().map(|p| p.1);
        }
    }
    let agy_ref = award_ref.ok_or_else(|| "missing producer Agy award ref".to_owned())?;
    let (bound_env, bound_bytes) = producer
        .export_ticketed_bound_award(0, "req-agy-legally-wins", agy_ref)
        .map_err(|e| e.to_string())?;
    if bound_env.award.winner_agent_id != "agy" {
        return Err(format!(
            "expected Agy to win Round 3 legally, got {}",
            bound_env.award.winner_agent_id
        ));
    }

    producer
        .observe_director_award_with_verified_parent(
            &bound_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: agy_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    producer
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;

    let bundle_bytes = PresentationEvidenceBundleV1::export_from_trusted_host(&producer, None)
        .map_err(|e| e.to_string())?
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    Ok((agy_policy, bundle_bytes))
}

// --- Faulty Director Rule Mutants for Row 9 Calibration ---

pub(super) fn footprint_mutant_timer_only(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_DIRECTOR_ADVANCE_TIME) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<DirectorAdvanceTimeVars>(vars_bytes) else {
        return fp;
    };
    let wid = view.warp_id();
    let foc_n = director_focus_node_id(&vars.cue_id);
    fp.n_read.insert_with_warp(wid, foc_n);
    fp.a_read.insert(AttachmentKey::node_alpha(NodeKey {
        warp_id: wid,
        local_id: foc_n,
    }));
    fp.a_write.insert(AttachmentKey::node_alpha(NodeKey {
        warp_id: wid,
        local_id: foc_n,
    }));
    fp
}

pub(super) fn execute_mutant_decorative_advance_time(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_DIRECTOR_ADVANCE_TIME) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<DirectorAdvanceTimeVars>(vars_bytes) else {
        return;
    };
    if vars.playhead_ms < 23_600 {
        return;
    }
    let wid = view.warp_id();
    let foc_n = director_focus_node_id(&vars.cue_id);
    let _ = view.node_attachment(&foc_n);
    // Deliberately does NOT read `ObservationSlot` (`director_obs_node_id`), writing a decorative
    // observation ID on timer expiry alone!
    let fake_focus = FocusLeaseV1 {
        cue_id: vars.cue_id.clone(),
        consumed_observation_id: "dir-obs-decorative-mutant".to_owned(),
        request_id: "req-mutant".to_owned(),
        subject_branch: "w0".to_owned(),
        subject_tick_after: 16,
        lease_id: "w0-lease-3".to_owned(),
        target_graph_node_id: "lease:w0-lease-3".to_owned(),
        winner_agent_id: "codex".to_owned(),
        award_observation_digest_hex: "00".repeat(32),
        camera_policy_revision: 1,
        committed_at_playhead_ms: vars.playhead_ms,
        pointer_motion_start_ms: 23_800,
        pointer_duration_ms: 900,
        pointer_press_ms: 24_700,
        pointer_release_ms: 24_980,
        pointer_ripple_duration_ms: 720,
        path_easing_version: "cubic-out-arc/v1".to_owned(),
        committed_by_rule: "cmd/director/advance_time".to_owned(),
    };
    if let Ok(att) = (DirectorAtom::FocusSlot {
        cue_id: vars.cue_id,
        focus: Some(fake_focus),
    })
    .to_attachment()
    {
        delta.push(warp_core::WarpOp::SetAttachment {
            key: AttachmentKey::node_alpha(NodeKey {
                warp_id: wid,
                local_id: foc_n,
            }),
            value: Some(att),
        });
    }
}
