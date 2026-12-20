//! Child worldline activation rule (`cmd/chat/activate_branch`, §7).

use warp_core::{
    ExecutionGraphView, Footprint, GraphView, NodeId, TickDelta, eint_vars_for_op, matches_eint_op,
    observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use crate::cbor_atoms::{FloorPhase, LeaseGrantBasis, RoomAtom};
use crate::protocol::{ActivateBranchVars, OP_ACTIVATE_BRANCH, decode_eint_vars};
use crate::rules::messages::{
    declare_retire_lease_fp, declare_retire_round_fp, emit_retire_lease_observed,
    emit_retire_round_observed,
};
use crate::rules::{
    declare_edge_write, declare_read_node, declare_read_node_and_atom,
    declare_upsert_node_and_atom, declare_write_atom, emit_atom, emit_edge, emit_node_with_atom,
    read_observed_atom,
};
use crate::schema::{
    EDGE_ACTIVE_INVOCATION, EDGE_ACTIVE_LEASE, EDGE_ACTIVE_ROUND, EDGE_HAS_SLOT,
    EDGE_INVOCATION_AGENT, EDGE_LEASE_HOLDER, EDGE_LEASE_REQUEST, EDGE_SLOT_BIDDER, TY_BID_ROUND,
    TY_BID_SLOT, TY_FLOOR_LEASE, TY_INVOCATION, edge_id, floor_node_id, invocation_node_id,
    lease_node_id, participant_node_id, request_node_id, round_node_id, slot_node_id,
};

/// Matcher for `cmd/chat/activate_branch`.
#[must_use]
pub fn matches_activate_branch(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_ACTIVATE_BRANCH)
}

/// Footprint declaration for `cmd/chat/activate_branch`.
#[must_use]
pub fn footprint_activate_branch(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_ACTIVATE_BRANCH) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<ActivateBranchVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    declare_read_node_and_atom(&mut fp, warp_id, fl_node);
    declare_write_atom(&mut fp, warp_id, fl_node);

    match vars {
        ActivateBranchVars::ReissueRound {
            parent_round_id,
            child_round_id,
            slots,
            ..
        } => {
            declare_retire_round_fp(&mut fp, view, &parent_round_id);
            let rnode = round_node_id(&child_round_id);
            declare_upsert_node_and_atom(&mut fp, warp_id, rnode);
            declare_edge_write(
                &mut fp,
                warp_id,
                fl_node,
                edge_id(EDGE_ACTIVE_ROUND, "floor", &child_round_id),
            );
            for s in &slots {
                let snode = slot_node_id(&s.child_slot_id);
                declare_read_node(&mut fp, warp_id, participant_node_id(&s.agent_id));
                declare_upsert_node_and_atom(&mut fp, warp_id, snode);
                declare_edge_write(
                    &mut fp,
                    warp_id,
                    rnode,
                    edge_id(EDGE_HAS_SLOT, &child_round_id, &s.child_slot_id),
                );
                declare_edge_write(
                    &mut fp,
                    warp_id,
                    snode,
                    edge_id(EDGE_SLOT_BIDDER, &s.child_slot_id, &s.agent_id),
                );
            }
        }
        ActivateBranchVars::ReissueLease {
            parent_lease_id,
            child_lease_id,
            holder_agent_id,
            basis,
            reissued_invocation,
            ..
        } => {
            declare_retire_lease_fp(&mut fp, view, &parent_lease_id);
            let lnode = lease_node_id(&child_lease_id);
            declare_read_node(&mut fp, warp_id, participant_node_id(&holder_agent_id));
            declare_upsert_node_and_atom(&mut fp, warp_id, lnode);
            declare_edge_write(
                &mut fp,
                warp_id,
                fl_node,
                edge_id(EDGE_ACTIVE_LEASE, "floor", &child_lease_id),
            );
            declare_edge_write(
                &mut fp,
                warp_id,
                lnode,
                edge_id(EDGE_LEASE_HOLDER, &child_lease_id, &holder_agent_id),
            );
            if let LeaseGrantBasis::DirectRequest { request_id, .. } = &basis {
                declare_read_node(&mut fp, warp_id, request_node_id(request_id));
                declare_edge_write(
                    &mut fp,
                    warp_id,
                    lnode,
                    edge_id(EDGE_LEASE_REQUEST, &child_lease_id, request_id),
                );
            }
            if let Some((_, child_inv_id, _, _, _)) = &reissued_invocation {
                let inode = invocation_node_id(child_inv_id);
                declare_upsert_node_and_atom(&mut fp, warp_id, inode);
                declare_edge_write(
                    &mut fp,
                    warp_id,
                    lnode,
                    edge_id(EDGE_ACTIVE_INVOCATION, &child_lease_id, child_inv_id),
                );
                declare_edge_write(
                    &mut fp,
                    warp_id,
                    inode,
                    edge_id(EDGE_INVOCATION_AGENT, child_inv_id, &holder_agent_id),
                );
            }
        }
    }
    fp
}

/// Observed executor for `cmd/chat/activate_branch`.
pub fn execute_activate_branch(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_ACTIVATE_BRANCH) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<ActivateBranchVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    let Some(RoomAtom::Floor {
        epoch,
        phase,
        consecutive_bots,
        request_queue,
        requests_suspended_at_cap,
        ..
    }) = read_observed_atom(view, &fl_node)
    else {
        return;
    };

    match vars {
        ActivateBranchVars::ReissueRound {
            parent_time_ms,
            parent_round_id,
            child_round_id,
            opened_at_ms,
            bid_deadline_ms,
            threshold_tenths,
            slots,
            next_deadline_ms,
        } => {
            emit_retire_round_observed(view, delta, warp_id, &parent_round_id);
            let rnode = round_node_id(&child_round_id);
            let slot_ids: Vec<String> = slots.iter().map(|s| s.child_slot_id.clone()).collect();
            for s in &slots {
                let snode = slot_node_id(&s.child_slot_id);
                let pnode = participant_node_id(&s.agent_id);
                let _ = view.node(&pnode);
                emit_node_with_atom(
                    delta,
                    warp_id,
                    snode,
                    TY_BID_SLOT,
                    &RoomAtom::BidSlot {
                        slot_id: s.child_slot_id.clone(),
                        round_id: child_round_id.clone(),
                        epoch,
                        agent_id: s.agent_id.clone(),
                        seat: s.seat,
                        bid_observation_id: s.bid_observation_id.clone(),
                        state: s.state.clone(),
                        reissued_from_slot_id: Some(s.parent_slot_id.clone()),
                    },
                );
                emit_edge(
                    delta,
                    warp_id,
                    edge_id(EDGE_SLOT_BIDDER, &s.child_slot_id, &s.agent_id),
                    snode,
                    pnode,
                    EDGE_SLOT_BIDDER,
                );
            }
            emit_node_with_atom(
                delta,
                warp_id,
                rnode,
                TY_BID_ROUND,
                &RoomAtom::BidRound {
                    round_id: child_round_id.clone(),
                    epoch,
                    opened_at_ms,
                    bid_deadline_ms,
                    threshold_tenths,
                    slot_ids: slot_ids.clone(),
                    reissued_from_round_id: Some(parent_round_id),
                },
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_ACTIVE_ROUND, "floor", &child_round_id),
                fl_node,
                rnode,
                EDGE_ACTIVE_ROUND,
            );
            for sid in &slot_ids {
                emit_edge(
                    delta,
                    warp_id,
                    edge_id(EDGE_HAS_SLOT, &child_round_id, sid),
                    rnode,
                    slot_node_id(sid),
                    EDGE_HAS_SLOT,
                );
            }
            emit_atom(
                delta,
                warp_id,
                fl_node,
                &RoomAtom::Floor {
                    epoch,
                    phase: FloorPhase::Bidding,
                    consecutive_bots,
                    last_logical_time_ms: parent_time_ms,
                    deadline_ms: next_deadline_ms,
                    active_round_id: Some(child_round_id),
                    active_lease_id: None,
                    request_queue,
                    requests_suspended_at_cap,
                },
            );
        }
        ActivateBranchVars::ReissueLease {
            parent_time_ms,
            child_worldline_id,
            parent_lease_id,
            child_lease_id,
            holder_agent_id,
            award_decision_id,
            basis,
            granted_at_ms,
            jitter_ms,
            typing_deadline_ms,
            reissued_invocation,
        } => {
            emit_retire_lease_observed(view, delta, warp_id, &parent_lease_id);
            let lnode = lease_node_id(&child_lease_id);
            let hnode = participant_node_id(&holder_agent_id);
            let _ = view.node(&hnode);

            if let LeaseGrantBasis::DirectRequest { request_id, .. } = &basis {
                let rnode = request_node_id(request_id);
                let _ = view.node(&rnode);
                emit_edge(
                    delta,
                    warp_id,
                    edge_id(EDGE_LEASE_REQUEST, &child_lease_id, request_id),
                    lnode,
                    rnode,
                    EDGE_LEASE_REQUEST,
                );
            }

            let (active_inv_opt, next_deadline) = if let Some((
                parent_inv_id,
                child_inv_id,
                child_gen_obs_id,
                issued_at_ms,
                gen_deadline_ms,
            )) = reissued_invocation
            {
                let inode = invocation_node_id(&child_inv_id);
                emit_node_with_atom(
                    delta,
                    warp_id,
                    inode,
                    TY_INVOCATION,
                    &RoomAtom::Invocation {
                        invocation_id: child_inv_id.clone(),
                        worldline_id: child_worldline_id,
                        lease_id: child_lease_id.clone(),
                        epoch,
                        holder_agent_id: holder_agent_id.clone(),
                        generation_observation_id: child_gen_obs_id,
                        issued_at_ms,
                        generation_deadline_ms: gen_deadline_ms,
                        reissued_from_invocation_id: Some(parent_inv_id),
                    },
                );
                emit_edge(
                    delta,
                    warp_id,
                    edge_id(EDGE_ACTIVE_INVOCATION, &child_lease_id, &child_inv_id),
                    lnode,
                    inode,
                    EDGE_ACTIVE_INVOCATION,
                );
                emit_edge(
                    delta,
                    warp_id,
                    edge_id(EDGE_INVOCATION_AGENT, &child_inv_id, &holder_agent_id),
                    inode,
                    hnode,
                    EDGE_INVOCATION_AGENT,
                );
                (Some(child_inv_id), Some(gen_deadline_ms))
            } else {
                (None, Some(typing_deadline_ms))
            };

            emit_node_with_atom(
                delta,
                warp_id,
                lnode,
                TY_FLOOR_LEASE,
                &RoomAtom::FloorLease {
                    lease_id: child_lease_id.clone(),
                    epoch,
                    holder_agent_id: holder_agent_id.clone(),
                    award_decision_id,
                    basis,
                    granted_at_ms,
                    jitter_ms,
                    typing_deadline_ms,
                    active_invocation_id: active_inv_opt,
                    reissued_from_lease_id: Some(parent_lease_id),
                },
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_ACTIVE_LEASE, "floor", &child_lease_id),
                fl_node,
                lnode,
                EDGE_ACTIVE_LEASE,
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_LEASE_HOLDER, &child_lease_id, &holder_agent_id),
                lnode,
                hnode,
                EDGE_LEASE_HOLDER,
            );
            emit_atom(
                delta,
                warp_id,
                fl_node,
                &RoomAtom::Floor {
                    epoch,
                    phase,
                    consecutive_bots,
                    last_logical_time_ms: parent_time_ms,
                    deadline_ms: next_deadline,
                    active_round_id: None,
                    active_lease_id: Some(child_lease_id),
                    request_queue,
                    requests_suspended_at_cap,
                },
            );
        }
    }
}
