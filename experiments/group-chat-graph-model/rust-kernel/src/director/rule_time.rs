//! `cmd/director/advance_time` rewrite implementation and shared director atom helpers.

use warp_core::{
    AttachmentKey, ExecutionGraphView, Footprint, GraphView, NodeId, NodeKey, TickDelta, WarpId,
    WarpOp, eint_vars_for_op, matches_eint_op, observed_eint_vars_for_op,
    runtime_ingress_eint_read_footprint,
};

use crate::protocol::decode_eint_vars;

use super::atoms::{
    CueObstructionV1, DirectorAdvanceTimeVars, DirectorAtom, FocusLeaseV1, ObservedFloorAwardV1,
    PointerMotionPolicyV1,
};
use super::{
    CMD_DIRECTOR_ADVANCE_TIME, OP_DIRECTOR_ADVANCE_TIME, SCENE_04_PENALTY_REVEAL_MS,
    SCENE_04_THRESHOLD_REVEAL_MS, director_cue_node_id, director_focus_node_id,
    director_obs_node_id, director_root_node_id,
};

/// Matcher for `cmd/director/advance_time`.
#[must_use]
pub fn matches_advance_time(view: GraphView<'_>, scope: &NodeId) -> bool {
    crate::rules::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_DIRECTOR_ADVANCE_TIME)
}

/// Footprint declaration for `cmd/director/advance_time`.
#[must_use]
pub fn footprint_advance_time(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_DIRECTOR_ADVANCE_TIME) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<DirectorAdvanceTimeVars>(vars_bytes) else {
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
    for n in [root_n, cue_n, foc_n] {
        fp.a_write.insert(AttachmentKey::node_alpha(NodeKey {
            warp_id: wid,
            local_id: n,
        }));
    }
    fp
}

/// Observed executor for `cmd/director/advance_time`.
///
/// Processes every crossed Scene 04 sub-boundary in deterministic ascending order (handling dropped
/// frames cleanly!), updates `playhead_ms` and `time_eligible`, records `CueObstructionV1` if
/// `playhead_ms >= due_time_ms` while `ObservationSlot` is still empty, or commits `FocusLeaseV1`
/// by reading `ObservedFloorAwardV1` from `ObservationSlot` when both prerequisites hold!
pub fn execute_advance_time(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    crate::rules::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_DIRECTOR_ADVANCE_TIME) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<DirectorAdvanceTimeVars>(vars_bytes) else {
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
        playhead_ms: prev_playhead_ms,
        mut crossed_markers,
    }) = read_director_atom(view, &root_n)
    else {
        return;
    };
    if vars.playhead_ms < prev_playhead_ms {
        return;
    }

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
        time_eligible: prev_eligible,
        obstruction: prev_obstruction,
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

    // Process every crossed boundary marker in deterministic ascending order (Gate A item 4:
    // "A dropped frame must process every crossed boundary once in deterministic order.")!
    let boundaries = [
        (scene_start_ms, "scene_enter_raw_bids"),
        (SCENE_04_PENALTY_REVEAL_MS, "recency_penalty_revealed"),
        (SCENE_04_THRESHOLD_REVEAL_MS, "threshold_revealed"),
        (due_time_ms, "winner_focus_due"),
        (scene_end_ms, "scene_complete"),
    ];
    for (ts, label) in boundaries {
        if vars.playhead_ms >= ts {
            let marker = format!("{ts}:{label}");
            if !crossed_markers.contains(&marker) {
                crossed_markers.push(marker);
            }
        }
    }

    emit_director_atom(
        delta,
        wid,
        root_n,
        &DirectorAtom::Root {
            show_revision,
            session_id,
            director_worldline_id,
            playhead_ms: vars.playhead_ms,
            crossed_markers,
        },
    );

    let now_eligible = prev_eligible || vars.playhead_ms >= due_time_ms;
    let next_obstruction = if now_eligible && observed.is_none() {
        Some(
            prev_obstruction
                .clone()
                .unwrap_or_else(|| CueObstructionV1 {
                    cue_id: cue_id.clone(),
                    frozen_at_director_cut: vars.director_cut_ordinal,
                    frozen_at_playhead_ms: vars.playhead_ms,
                    missing_predicate: "observed_floor_award".to_owned(),
                }),
        )
    } else {
        None
    };

    if now_eligible != prev_eligible || next_obstruction != prev_obstruction {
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
                time_eligible: now_eligible,
                obstruction: next_obstruction,
            },
        );
    }

    if now_eligible
        && focus.is_none()
        && let Some(obs_record) = &observed
    {
        let new_focus = build_focus_from_observation(
            obs_record,
            vars.playhead_ms,
            due_time_ms,
            &pointer_policy,
            CMD_DIRECTOR_ADVANCE_TIME,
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

pub(super) fn build_focus_from_observation(
    obs: &ObservedFloorAwardV1,
    committed_at_playhead_ms: u64,
    due_time_ms: u64,
    policy: &PointerMotionPolicyV1,
    committed_by_rule: &str,
) -> FocusLeaseV1 {
    // Anchor pointer motion start at `max(due_time_ms, committed_at_playhead_ms) + motion_offset_ms`
    // so normal on-time reveals follow exact cue choreography and late-evidence resumes immediately after arriving!
    let anchor_ms = due_time_ms.max(committed_at_playhead_ms);
    let motion_start = anchor_ms.saturating_add(policy.motion_offset_ms);
    let press_ms = motion_start.saturating_add(policy.motion_duration_ms);
    let release_ms = press_ms.saturating_add(policy.press_duration_ms);

    FocusLeaseV1 {
        cue_id: obs.cue_id.clone(),
        consumed_observation_id: obs.observation_id.clone(),
        request_id: obs.request_id.clone(),
        subject_branch: obs.subject_branch.clone(),
        subject_tick_after: obs.subject_tick_after,
        lease_id: obs.lease_id.clone(),
        target_graph_node_id: format!("lease:{}", obs.lease_id),
        winner_agent_id: obs.winner_agent_id.clone(),
        award_observation_digest_hex: obs.bound_envelope_digest_hex.clone(),
        camera_policy_revision: policy.camera_policy_revision,
        committed_at_playhead_ms,
        pointer_motion_start_ms: motion_start,
        pointer_duration_ms: policy.motion_duration_ms,
        pointer_press_ms: press_ms,
        pointer_release_ms: release_ms,
        pointer_ripple_duration_ms: policy.ripple_duration_ms,
        path_easing_version: policy.path_easing_version.clone(),
        committed_by_rule: committed_by_rule.to_owned(),
    }
}

pub(super) fn read_director_atom(
    view: &mut ExecutionGraphView<'_, '_>,
    node_id: &NodeId,
) -> Option<DirectorAtom> {
    let _ = view.node(node_id);
    let att = view.node_attachment(node_id)?;
    DirectorAtom::from_attachment(att).ok()
}

pub(super) fn emit_director_atom(
    delta: &mut TickDelta,
    warp_id: WarpId,
    node_id: NodeId,
    atom: &DirectorAtom,
) {
    let Ok(att) = atom.to_attachment() else {
        return;
    };
    delta.emit(WarpOp::SetAttachment {
        key: AttachmentKey::node_alpha(NodeKey {
            warp_id,
            local_id: node_id,
        }),
        value: Some(att),
    });
}
