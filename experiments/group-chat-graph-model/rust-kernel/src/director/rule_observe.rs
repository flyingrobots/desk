//! Rule registration and `cmd/director/observe_award` rewrite implementation.

use warp_core::{
    AttachmentKey, ConflictPolicy, Engine, ExecutionGraphView, Footprint, GraphView, NodeId,
    NodeKey, PatternGraph, RewriteRule, RuleExecutor, TickDelta, eint_vars_for_op, matches_eint_op,
    observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use crate::award_law::BoundFloorAwardEnvelopeV1;
use crate::error::KernelError;
use crate::ids::hex32;
use crate::protocol::decode_eint_vars;
use crate::rules::rule_id_for_name;

use super::atoms::{DirectorAtom, DirectorObserveAwardVars, ObservedFloorAwardV1};
use super::rule_time::{
    build_focus_from_observation, emit_director_atom, execute_advance_time, footprint_advance_time,
    matches_advance_time, read_director_atom,
};
use super::{
    CMD_DIRECTOR_ADVANCE_TIME, CMD_DIRECTOR_OBSERVE_AWARD, OP_DIRECTOR_OBSERVE_AWARD,
    director_cue_node_id, director_focus_node_id, director_obs_node_id, director_root_node_id,
};

/// Registers `cmd/director/observe_award` and `cmd/director/advance_time` on `engine`
/// using `RuleExecutor::observed`.
///
/// # Errors
///
/// Returns [`KernelError::EngineFailure`] if rule registration fails.
pub fn register_director_rules(engine: &mut Engine) -> Result<(), KernelError> {
    let rules = [
        RewriteRule {
            id: rule_id_for_name(CMD_DIRECTOR_OBSERVE_AWARD),
            name: CMD_DIRECTOR_OBSERVE_AWARD,
            left: PatternGraph { nodes: Vec::new() },
            matcher: matches_observe_award,
            executor: RuleExecutor::observed(execute_observe_award),
            compute_footprint: footprint_observe_award,
            factor_mask: 0,
            conflict_policy: ConflictPolicy::Abort,
            join_fn: None,
        },
        RewriteRule {
            id: rule_id_for_name(CMD_DIRECTOR_ADVANCE_TIME),
            name: CMD_DIRECTOR_ADVANCE_TIME,
            left: PatternGraph { nodes: Vec::new() },
            matcher: matches_advance_time,
            executor: RuleExecutor::observed(execute_advance_time),
            compute_footprint: footprint_advance_time,
            factor_mask: 0,
            conflict_policy: ConflictPolicy::Abort,
            join_fn: None,
        },
    ];
    for rule in rules {
        let name = rule.name;
        engine
            .register_rule(rule)
            .map_err(|err| KernelError::EngineFailure {
                stage: "register_director_rules",
                detail: format!("{name}: {err:?}"),
            })?;
    }
    Ok(())
}

/// Matcher for `cmd/director/observe_award`.
#[must_use]
pub fn matches_observe_award(view: GraphView<'_>, scope: &NodeId) -> bool {
    crate::rules::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_DIRECTOR_OBSERVE_AWARD)
}

/// Footprint declaration for `cmd/director/observe_award`.
#[must_use]
pub fn footprint_observe_award(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_DIRECTOR_OBSERVE_AWARD) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes) else {
        return fp;
    };
    let wid = view.warp_id();
    let root_n = director_root_node_id();
    let cue_n = director_cue_node_id(&vars.cue_id);
    let obs_n = director_obs_node_id(&vars.cue_id);
    let foc_n = director_focus_node_id(&vars.cue_id);

    for n in [root_n, cue_n, obs_n, foc_n] {
        fp.n_read.insert_with_warp(wid, n);
        fp.a_read.insert(AttachmentKey::node_alpha(NodeKey {
            warp_id: wid,
            local_id: n,
        }));
    }
    for n in [cue_n, obs_n, foc_n] {
        fp.a_write.insert(AttachmentKey::node_alpha(NodeKey {
            warp_id: wid,
            local_id: n,
        }));
    }
    fp
}

/// Observed executor for `cmd/director/observe_award`.
///
/// Validates the canonical [`BoundFloorAwardEnvelopeV1`] against `Root` and `Cue` bindings,
/// writes `ObservationSlot` once (idempotent on duplicate delivery!), clears any late-evidence
/// `CueObstructionV1`, and commits `FocusLeaseV1` iff `time_eligible` already holds!
pub fn execute_observe_award(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    crate::rules::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_DIRECTOR_OBSERVE_AWARD) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes) else {
        return;
    };
    let Ok(envelope) = BoundFloorAwardEnvelopeV1::from_canonical_cbor(&vars.bound_envelope_cbor)
    else {
        return;
    };
    let Ok(env_digest) = envelope.canonical_digest() else {
        return;
    };

    let wid = view.warp_id();
    let root_n = director_root_node_id();
    let cue_n = director_cue_node_id(&vars.cue_id);
    let obs_n = director_obs_node_id(&vars.cue_id);
    let foc_n = director_focus_node_id(&vars.cue_id);

    let Some(DirectorAtom::Root {
        show_revision,
        session_id,
        director_worldline_id,
        playhead_ms,
        ..
    }) = read_director_atom(view, &root_n)
    else {
        return;
    };
    let Some(DirectorAtom::Cue {
        cue_id,
        subject_branch,
        expected_subject_genesis_root_hex,
        expected_room_id,
        resolved_bid_round_ordinal,
        expected_consecutive_bots_before,
        scene_start_ms,
        due_time_ms,
        scene_end_ms,
        pointer_policy,
        time_eligible,
        obstruction,
    }) = read_director_atom(view, &cue_n)
    else {
        return;
    };
    let Some(DirectorAtom::ObservationSlot { observed, .. }) = read_director_atom(view, &obs_n)
    else {
        return;
    };
    let Some(DirectorAtom::FocusSlot { focus, .. }) = read_director_atom(view, &foc_n) else {
        return;
    };

    // Idempotence guard: duplicate or second observation never overwrites an existing observation or focus!
    if observed.is_some() {
        return;
    }

    // Binding verification inside the rewrite rule itself!
    let b = &envelope.binding;
    let a = &envelope.award;
    if b.show_revision != show_revision
        || b.session_id != session_id
        || b.director_branch != director_worldline_id
        || b.cue_id != cue_id
        || b.subject_branch != subject_branch
        || hex32(&b.expected_subject_genesis_root) != expected_subject_genesis_root_hex
        || b.selector.room_id != expected_room_id
        || b.selector.resolved_bid_round_ordinal != resolved_bid_round_ordinal
        || b.selector.expected_consecutive_bots_before != expected_consecutive_bots_before
        || a.room_id != expected_room_id
        || a.subject_branch != subject_branch
    {
        return;
    }

    let env_digest_hex = hex32(&env_digest);
    let obs_id = format!("dir-obs-{}", &env_digest_hex[..16]);
    let posture = if a.source_ref.ticketed_receipt_ref().is_some() {
        "ticketed_receipt".to_owned()
    } else {
        "application_witnessed".to_owned()
    };

    let obs_record = ObservedFloorAwardV1 {
        observation_id: obs_id,
        request_id: b.request_id.clone(),
        cue_id: cue_id.clone(),
        subject_branch: a.subject_branch.clone(),
        subject_worldline_hex: hex32(&a.source_ref.subject_worldline_bytes()),
        subject_tick_after: a.source_ref.worldline_tick_after(),
        subject_commit_hash_hex: hex32(&a.source_ref.commit_hash()),
        subject_state_root_hex: hex32(&a.source_ref.state_root()),
        subject_receipt_digest_hex: hex32(&a.source_ref.receipt_digest()),
        subject_patch_digest_hex: hex32(&a.source_ref.patch_digest()),
        source_posture: posture,
        room_id: a.room_id.clone(),
        epoch: a.epoch,
        round_id: a.round_id.clone(),
        winning_slot_id: a.winning_slot_id.clone(),
        lease_id: a.lease_id.clone(),
        winner_agent_id: a.winner_agent_id.clone(),
        bound_envelope_digest_hex: env_digest_hex,
        observed_at_playhead_ms: playhead_ms,
    };

    emit_director_atom(
        delta,
        wid,
        obs_n,
        &DirectorAtom::ObservationSlot {
            cue_id: cue_id.clone(),
            observed: Some(obs_record.clone()),
        },
    );

    if obstruction.is_some() {
        emit_director_atom(
            delta,
            wid,
            cue_n,
            &DirectorAtom::Cue {
                cue_id: cue_id.clone(),
                subject_branch,
                expected_subject_genesis_root_hex,
                expected_room_id,
                resolved_bid_round_ordinal,
                expected_consecutive_bots_before,
                scene_start_ms,
                due_time_ms,
                scene_end_ms,
                pointer_policy: pointer_policy.clone(),
                time_eligible,
                obstruction: None,
            },
        );
    }

    // Commit FocusLeaseV1 ONLY if `time_eligible` is ALREADY true and `focus` is not yet committed!
    if time_eligible && focus.is_none() {
        let new_focus = build_focus_from_observation(
            &obs_record,
            playhead_ms,
            due_time_ms,
            &pointer_policy,
            CMD_DIRECTOR_OBSERVE_AWARD,
        );
        emit_director_atom(
            delta,
            wid,
            foc_n,
            &DirectorAtom::FocusSlot {
                cue_id,
                focus: Some(new_focus),
            },
        );
    }
}
