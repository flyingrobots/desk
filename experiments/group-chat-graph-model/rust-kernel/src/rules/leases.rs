//! Lease and invocation `cmd/chat/*` rules (`begin_generation` and `expire_lease`).

use warp_core::{
    ExecutionGraphView, Footprint, GraphView, NodeId, TickDelta, eint_vars_for_op, matches_eint_op,
    observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use crate::cbor_atoms::{FloorPhase, RoomAtom};
use crate::protocol::{
    BeginGenerationVars, ExpireLeaseVars, OP_BEGIN_GENERATION, OP_EXPIRE_LEASE, decode_eint_vars,
};
use crate::rules::messages::{
    declare_retire_lease_fp, declare_retire_round_fp, emit_retire_lease_observed,
    emit_retire_round_observed,
};
use crate::rules::{
    declare_delete_node_and_outbound, declare_edge_delete, declare_edge_write, declare_read_node,
    declare_read_node_and_atom, declare_upsert_node_and_atom, declare_write_atom, emit_atom,
    emit_delete_edge, emit_delete_node_observed, emit_edge, emit_node_with_atom,
    read_observed_atom, read_view_atom,
};
use crate::schema::{
    EDGE_ACTIVE_INVOCATION, EDGE_INVOCATION_AGENT, EDGE_PENDING_REQUEST, TY_INVOCATION, edge_id,
    floor_node_id, invocation_node_id, lease_node_id, participant_node_id, request_node_id,
};

/// Matcher for `cmd/chat/begin_generation`.
#[must_use]
pub fn matches_begin_generation(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_BEGIN_GENERATION)
}

/// Footprint declaration for `cmd/chat/begin_generation`.
#[must_use]
pub fn footprint_begin_generation(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_BEGIN_GENERATION) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<BeginGenerationVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    let lnode = lease_node_id(&vars.lease_id);
    let inode = invocation_node_id(&vars.invocation_id);

    declare_read_node_and_atom(&mut fp, warp_id, fl_node);
    declare_write_atom(&mut fp, warp_id, fl_node);
    declare_read_node_and_atom(&mut fp, warp_id, lnode);
    declare_write_atom(&mut fp, warp_id, lnode);
    declare_upsert_node_and_atom(&mut fp, warp_id, inode);
    declare_edge_write(
        &mut fp,
        warp_id,
        lnode,
        edge_id(EDGE_ACTIVE_INVOCATION, &vars.lease_id, &vars.invocation_id),
    );
    if let Some(RoomAtom::FloorLease {
        holder_agent_id, ..
    }) = read_view_atom(view, &lnode)
    {
        declare_read_node(&mut fp, warp_id, participant_node_id(&holder_agent_id));
        declare_edge_write(
            &mut fp,
            warp_id,
            inode,
            edge_id(EDGE_INVOCATION_AGENT, &vars.invocation_id, &holder_agent_id),
        );
    }
    fp
}

/// Observed executor for `cmd/chat/begin_generation`.
pub fn execute_begin_generation(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_BEGIN_GENERATION) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<BeginGenerationVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    let lnode = lease_node_id(&vars.lease_id);
    let inode = invocation_node_id(&vars.invocation_id);

    let Some(RoomAtom::Floor {
        epoch,
        consecutive_bots,
        request_queue,
        requests_suspended_at_cap,
        ..
    }) = read_observed_atom(view, &fl_node)
    else {
        return;
    };
    let Some(RoomAtom::FloorLease {
        lease_id,
        epoch: l_epoch,
        holder_agent_id,
        award_decision_id,
        basis,
        granted_at_ms,
        jitter_ms,
        typing_deadline_ms,
        reissued_from_lease_id,
        ..
    }) = read_observed_atom(view, &lnode)
    else {
        return;
    };
    let hnode = participant_node_id(&holder_agent_id);
    let _ = view.node(&hnode);

    emit_node_with_atom(
        delta,
        warp_id,
        inode,
        TY_INVOCATION,
        &RoomAtom::Invocation {
            invocation_id: vars.invocation_id.clone(),
            worldline_id: vars.worldline_id,
            lease_id: lease_id.clone(),
            epoch: l_epoch,
            holder_agent_id: holder_agent_id.clone(),
            generation_observation_id: vars.generation_observation_id,
            issued_at_ms: vars.batch_time_ms,
            generation_deadline_ms: vars.generation_deadline_ms,
            reissued_from_invocation_id: None,
        },
    );
    emit_edge(
        delta,
        warp_id,
        edge_id(EDGE_ACTIVE_INVOCATION, &lease_id, &vars.invocation_id),
        lnode,
        inode,
        EDGE_ACTIVE_INVOCATION,
    );
    emit_edge(
        delta,
        warp_id,
        edge_id(EDGE_INVOCATION_AGENT, &vars.invocation_id, &holder_agent_id),
        inode,
        hnode,
        EDGE_INVOCATION_AGENT,
    );

    emit_atom(
        delta,
        warp_id,
        lnode,
        &RoomAtom::FloorLease {
            lease_id: lease_id.clone(),
            epoch: l_epoch,
            holder_agent_id,
            award_decision_id,
            basis,
            granted_at_ms,
            jitter_ms,
            typing_deadline_ms,
            active_invocation_id: Some(vars.invocation_id),
            reissued_from_lease_id,
        },
    );
    emit_atom(
        delta,
        warp_id,
        fl_node,
        &RoomAtom::Floor {
            epoch,
            phase: FloorPhase::Generating,
            consecutive_bots,
            last_logical_time_ms: vars.batch_time_ms,
            deadline_ms: Some(vars.generation_deadline_ms),
            active_round_id: None,
            active_lease_id: Some(lease_id),
            request_queue,
            requests_suspended_at_cap,
        },
    );
}

/// Matcher for `cmd/chat/expire_lease`.
#[must_use]
pub fn matches_expire_lease(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_EXPIRE_LEASE)
}

/// Footprint declaration for `cmd/chat/expire_lease`.
#[must_use]
pub fn footprint_expire_lease(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_EXPIRE_LEASE) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<ExpireLeaseVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    declare_read_node_and_atom(&mut fp, warp_id, fl_node);
    declare_write_atom(&mut fp, warp_id, fl_node);

    if vars.retire_active_work
        && let Some(RoomAtom::Floor {
            active_round_id,
            active_lease_id,
            ..
        }) = read_view_atom(view, &fl_node)
    {
        if let Some(rid) = active_round_id {
            declare_retire_round_fp(&mut fp, view, &rid);
        }
        if let Some(lid) = active_lease_id {
            declare_retire_lease_fp(&mut fp, view, &lid);
        }
    }
    if let Some(req_id) = &vars.cancel_request_id {
        declare_edge_delete(
            &mut fp,
            warp_id,
            fl_node,
            edge_id(EDGE_PENDING_REQUEST, "floor", req_id),
        );
        declare_delete_node_and_outbound(&mut fp, view, request_node_id(req_id));
    }
    fp
}

/// Observed executor for `cmd/chat/expire_lease`.
pub fn execute_expire_lease(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_EXPIRE_LEASE) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<ExpireLeaseVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    let Some(RoomAtom::Floor {
        epoch,
        consecutive_bots,
        active_round_id,
        active_lease_id,
        requests_suspended_at_cap,
        ..
    }) = read_observed_atom(view, &fl_node)
    else {
        return;
    };

    let (next_round, next_lease) = if vars.retire_active_work {
        if let Some(rid) = active_round_id {
            emit_retire_round_observed(view, delta, warp_id, &rid);
        }
        if let Some(lid) = active_lease_id {
            emit_retire_lease_observed(view, delta, warp_id, &lid);
        }
        (None, None)
    } else {
        (active_round_id, active_lease_id)
    };

    if let Some(req_id) = &vars.cancel_request_id {
        emit_delete_edge(
            delta,
            warp_id,
            fl_node,
            edge_id(EDGE_PENDING_REQUEST, "floor", req_id),
        );
        emit_delete_node_observed(view, delta, warp_id, request_node_id(req_id));
    }

    emit_atom(
        delta,
        warp_id,
        fl_node,
        &RoomAtom::Floor {
            epoch,
            phase: vars.next_phase,
            consecutive_bots,
            last_logical_time_ms: vars.batch_time_ms,
            deadline_ms: vars.next_deadline_ms,
            active_round_id: next_round,
            active_lease_id: next_lease,
            request_queue: vars.remaining_request_queue,
            requests_suspended_at_cap,
        },
    );
}
