//! Message-publishing `cmd/chat/*` rules (`post_human_message` and `post_bot_reply`).

use warp_core::{
    ExecutionGraphView, Footprint, GraphView, NodeId, TickDelta, eint_vars_for_op, matches_eint_op,
    observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use crate::cbor_atoms::{MessageOrigin, RequestNodeState, RoomAtom};
use crate::protocol::{
    OP_POST_BOT_REPLY, OP_POST_HUMAN_MESSAGE, PostBotReplyVars, PostHumanVars, decode_eint_vars,
};
use crate::rules::{
    declare_delete_node_and_outbound, declare_edge_delete, declare_edge_write, declare_read_node,
    declare_read_node_and_atom, declare_upsert_node_and_atom, declare_write_atom, emit_atom,
    emit_delete_edge, emit_delete_node_observed, emit_edge, emit_node_with_atom,
    read_observed_atom, read_view_atom,
};
use crate::schema::{
    EDGE_ACTIVE_LEASE, EDGE_ACTIVE_ROUND, EDGE_AUTHORED_BY, EDGE_HEAD, EDGE_MENTIONS, EDGE_NEXT,
    EDGE_PENDING_REQUEST, EDGE_PREV, EDGE_REQUEST_ORIGIN, EDGE_REQUEST_TARGET, EDGE_TAIL,
    TY_MENTION_REQUEST, TY_MESSAGE, edge_id, floor_node_id, invocation_node_id, lease_node_id,
    message_node_id, participant_node_id, request_node_id, round_node_id, slot_node_id,
    transcript_node_id,
};

/// Matcher for `cmd/chat/post_human_message`.
#[must_use]
pub fn matches_post_human(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_POST_HUMAN_MESSAGE)
}

/// Footprint declaration for `cmd/chat/post_human_message`.
#[must_use]
pub fn footprint_post_human(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_POST_HUMAN_MESSAGE) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<PostHumanVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    let tx_node = transcript_node_id();
    let fl_node = floor_node_id();
    declare_read_node_and_atom(&mut fp, warp_id, tx_node);
    declare_read_node_and_atom(&mut fp, warp_id, fl_node);
    declare_write_atom(&mut fp, warp_id, tx_node);
    declare_write_atom(&mut fp, warp_id, fl_node);

    let mut head_empty = true;
    let mut initial_tail = String::new();
    if let Some(RoomAtom::Transcript {
        head_id, tail_id, ..
    }) = read_view_atom(view, &tx_node)
    {
        head_empty = head_id.is_empty();
        initial_tail = tail_id;
    }

    if !initial_tail.is_empty() && !vars.entries.is_empty() {
        let pnode = message_node_id(&initial_tail);
        declare_read_node(&mut fp, warp_id, pnode);
        declare_edge_delete(
            &mut fp,
            warp_id,
            tx_node,
            edge_id(EDGE_TAIL, "transcript", &initial_tail),
        );
    }

    let mut prev_tail = initial_tail;
    for entry in &vars.entries {
        let mnode = message_node_id(&entry.message_id);
        let anode = participant_node_id(&entry.author_id);
        declare_read_node(&mut fp, warp_id, anode);
        declare_upsert_node_and_atom(&mut fp, warp_id, mnode);
        declare_edge_write(
            &mut fp,
            warp_id,
            mnode,
            edge_id(EDGE_AUTHORED_BY, &entry.message_id, &entry.author_id),
        );

        for target in &entry.mentioned_agents {
            declare_read_node(&mut fp, warp_id, participant_node_id(target));
            declare_edge_write(
                &mut fp,
                warp_id,
                mnode,
                edge_id(EDGE_MENTIONS, &entry.message_id, target),
            );
        }

        for (req_id, _, target) in &entry.new_requests {
            let rnode = request_node_id(req_id);
            declare_read_node(&mut fp, warp_id, participant_node_id(target));
            declare_upsert_node_and_atom(&mut fp, warp_id, rnode);
            declare_edge_write(
                &mut fp,
                warp_id,
                fl_node,
                edge_id(EDGE_PENDING_REQUEST, "floor", req_id),
            );
            declare_edge_write(
                &mut fp,
                warp_id,
                rnode,
                edge_id(EDGE_REQUEST_TARGET, req_id, target),
            );
            declare_edge_write(
                &mut fp,
                warp_id,
                rnode,
                edge_id(EDGE_REQUEST_ORIGIN, req_id, &entry.message_id),
            );
        }

        if head_empty {
            declare_edge_write(
                &mut fp,
                warp_id,
                tx_node,
                edge_id(EDGE_HEAD, "transcript", &entry.message_id),
            );
            head_empty = false;
        } else if !prev_tail.is_empty() {
            let pnode = message_node_id(&prev_tail);
            declare_edge_write(
                &mut fp,
                warp_id,
                pnode,
                edge_id(EDGE_NEXT, &prev_tail, &entry.message_id),
            );
            declare_edge_write(
                &mut fp,
                warp_id,
                mnode,
                edge_id(EDGE_PREV, &entry.message_id, &prev_tail),
            );
        }
        prev_tail.clone_from(&entry.message_id);
    }

    if let Some(last) = vars.entries.last() {
        declare_edge_write(
            &mut fp,
            warp_id,
            tx_node,
            edge_id(EDGE_TAIL, "transcript", &last.message_id),
        );
    }

    if let Some((req_id, _)) = &vars.requeued_front_request {
        let rnode = request_node_id(req_id);
        declare_read_node_and_atom(&mut fp, warp_id, rnode);
        declare_write_atom(&mut fp, warp_id, rnode);
    }
    for req_id in &vars.unsuspended_request_ids {
        let rnode = request_node_id(req_id);
        declare_read_node_and_atom(&mut fp, warp_id, rnode);
        declare_write_atom(&mut fp, warp_id, rnode);
    }

    if let Some(RoomAtom::Floor {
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

    fp
}

/// Observed executor for `cmd/chat/post_human_message`.
pub fn execute_post_human(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_POST_HUMAN_MESSAGE) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<PostHumanVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let tx_node = transcript_node_id();
    let fl_node = floor_node_id();

    let Some(RoomAtom::Transcript {
        count: mut next_count,
        mut head_id,
        tail_id: mut prev_tail,
    }) = read_observed_atom(view, &tx_node)
    else {
        return;
    };
    let Some(RoomAtom::Floor {
        mut epoch,
        active_round_id,
        active_lease_id,
        ..
    }) = read_observed_atom(view, &fl_node)
    else {
        return;
    };

    for entry in &vars.entries {
        let mnode = message_node_id(&entry.message_id);
        let anode = participant_node_id(&entry.author_id);
        let _ = view.node(&anode);

        let atom = RoomAtom::Message {
            message_id: entry.message_id.clone(),
            seq: entry.seq,
            author_id: entry.author_id.clone(),
            text: entry.text.clone(),
            posted_at_ms: vars.batch_time_ms,
            epoch_at_post: entry.epoch_at_post,
            mentioned_agents: entry.mentioned_agents.clone(),
            origin: MessageOrigin::Human {
                submission_id: entry.submission_id.clone(),
            },
        };
        emit_node_with_atom(delta, warp_id, mnode, TY_MESSAGE, &atom);
        emit_edge(
            delta,
            warp_id,
            edge_id(EDGE_AUTHORED_BY, &entry.message_id, &entry.author_id),
            mnode,
            anode,
            EDGE_AUTHORED_BY,
        );

        for target in &entry.mentioned_agents {
            let tnode = participant_node_id(target);
            let _ = view.node(&tnode);
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_MENTIONS, &entry.message_id, target),
                mnode,
                tnode,
                EDGE_MENTIONS,
            );
        }

        for (req_id, order_key, target) in &entry.new_requests {
            let rnode = request_node_id(req_id);
            let tnode = participant_node_id(target);
            let _ = view.node(&tnode);
            emit_node_with_atom(
                delta,
                warp_id,
                rnode,
                TY_MENTION_REQUEST,
                &RoomAtom::MentionRequest {
                    request_id: req_id.clone(),
                    order_key: *order_key,
                    target_agent_id: target.clone(),
                    origin_message_id: entry.message_id.clone(),
                    origin_submission_id: entry.submission_id.clone(),
                    state: RequestNodeState::Pending,
                },
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_PENDING_REQUEST, "floor", req_id),
                fl_node,
                rnode,
                EDGE_PENDING_REQUEST,
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_REQUEST_TARGET, req_id, target),
                rnode,
                tnode,
                EDGE_REQUEST_TARGET,
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_REQUEST_ORIGIN, req_id, &entry.message_id),
                rnode,
                mnode,
                EDGE_REQUEST_ORIGIN,
            );
        }

        if head_id.is_empty() {
            head_id.clone_from(&entry.message_id);
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_HEAD, "transcript", &entry.message_id),
                tx_node,
                mnode,
                EDGE_HEAD,
            );
        } else if !prev_tail.is_empty() {
            let pnode = message_node_id(&prev_tail);
            if entry.message_id == vars.entries[0].message_id {
                let _ = view.node(&pnode);
                emit_delete_edge(
                    delta,
                    warp_id,
                    tx_node,
                    edge_id(EDGE_TAIL, "transcript", &prev_tail),
                );
            }
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_NEXT, &prev_tail, &entry.message_id),
                pnode,
                mnode,
                EDGE_NEXT,
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_PREV, &entry.message_id, &prev_tail),
                mnode,
                pnode,
                EDGE_PREV,
            );
        }
        prev_tail.clone_from(&entry.message_id);
        next_count = entry.seq;
        epoch = entry.epoch_at_post;
    }

    if let Some(last) = vars.entries.last() {
        emit_edge(
            delta,
            warp_id,
            edge_id(EDGE_TAIL, "transcript", &last.message_id),
            tx_node,
            message_node_id(&last.message_id),
            EDGE_TAIL,
        );
    }

    if let Some((req_id, new_key)) = &vars.requeued_front_request {
        let rnode = request_node_id(req_id);
        if let Some(RoomAtom::MentionRequest {
            request_id,
            target_agent_id,
            origin_message_id,
            origin_submission_id,
            ..
        }) = read_observed_atom(view, &rnode)
        {
            emit_atom(
                delta,
                warp_id,
                rnode,
                &RoomAtom::MentionRequest {
                    request_id,
                    order_key: *new_key,
                    target_agent_id,
                    origin_message_id,
                    origin_submission_id,
                    state: RequestNodeState::Pending,
                },
            );
        }
    }

    for req_id in &vars.unsuspended_request_ids {
        let rnode = request_node_id(req_id);
        if let Some(RoomAtom::MentionRequest {
            request_id,
            order_key,
            target_agent_id,
            origin_message_id,
            origin_submission_id,
            ..
        }) = read_observed_atom(view, &rnode)
        {
            emit_atom(
                delta,
                warp_id,
                rnode,
                &RoomAtom::MentionRequest {
                    request_id,
                    order_key,
                    target_agent_id,
                    origin_message_id,
                    origin_submission_id,
                    state: RequestNodeState::Pending,
                },
            );
        }
    }

    if let Some(rid) = active_round_id {
        emit_retire_round_observed(view, delta, warp_id, &rid);
    }
    if let Some(lid) = active_lease_id {
        emit_retire_lease_observed(view, delta, warp_id, &lid);
    }

    emit_atom(
        delta,
        warp_id,
        tx_node,
        &RoomAtom::Transcript {
            count: next_count,
            head_id,
            tail_id: prev_tail,
        },
    );
    emit_atom(
        delta,
        warp_id,
        fl_node,
        &RoomAtom::Floor {
            epoch,
            phase: vars.next_phase,
            consecutive_bots: 0,
            last_logical_time_ms: vars.batch_time_ms,
            deadline_ms: vars.next_deadline_ms,
            active_round_id: None,
            active_lease_id: None,
            request_queue: vars.next_request_queue,
            requests_suspended_at_cap: false,
        },
    );
}

/// Matcher for `cmd/chat/post_bot_reply`.
#[must_use]
pub fn matches_post_bot_reply(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_POST_BOT_REPLY)
}

/// Footprint declaration for `cmd/chat/post_bot_reply`.
#[must_use]
pub fn footprint_post_bot_reply(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_POST_BOT_REPLY) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<PostBotReplyVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    let tx_node = transcript_node_id();
    let fl_node = floor_node_id();
    let mnode = message_node_id(&vars.message_id);
    let anode = participant_node_id(&vars.author_id);

    declare_read_node_and_atom(&mut fp, warp_id, tx_node);
    declare_read_node_and_atom(&mut fp, warp_id, fl_node);
    declare_read_node(&mut fp, warp_id, anode);
    declare_write_atom(&mut fp, warp_id, tx_node);
    declare_write_atom(&mut fp, warp_id, fl_node);
    declare_upsert_node_and_atom(&mut fp, warp_id, mnode);
    declare_edge_write(
        &mut fp,
        warp_id,
        mnode,
        edge_id(EDGE_AUTHORED_BY, &vars.message_id, &vars.author_id),
    );
    for target in &vars.mentioned_agents {
        declare_read_node(&mut fp, warp_id, participant_node_id(target));
        declare_edge_write(
            &mut fp,
            warp_id,
            mnode,
            edge_id(EDGE_MENTIONS, &vars.message_id, target),
        );
    }

    if let Some(RoomAtom::Transcript {
        head_id, tail_id, ..
    }) = read_view_atom(view, &tx_node)
    {
        if head_id.is_empty() {
            declare_edge_write(
                &mut fp,
                warp_id,
                tx_node,
                edge_id(EDGE_HEAD, "transcript", &vars.message_id),
            );
        } else if !tail_id.is_empty() {
            let pnode = message_node_id(&tail_id);
            declare_read_node(&mut fp, warp_id, pnode);
            declare_edge_delete(
                &mut fp,
                warp_id,
                tx_node,
                edge_id(EDGE_TAIL, "transcript", &tail_id),
            );
            declare_edge_write(
                &mut fp,
                warp_id,
                pnode,
                edge_id(EDGE_NEXT, &tail_id, &vars.message_id),
            );
            declare_edge_write(
                &mut fp,
                warp_id,
                mnode,
                edge_id(EDGE_PREV, &vars.message_id, &tail_id),
            );
        }
        declare_edge_write(
            &mut fp,
            warp_id,
            tx_node,
            edge_id(EDGE_TAIL, "transcript", &vars.message_id),
        );
    }

    declare_retire_lease_fp(&mut fp, view, &vars.lease_id);
    if let Some(req_id) = &vars.fulfilled_request_id {
        declare_edge_delete(
            &mut fp,
            warp_id,
            fl_node,
            edge_id(EDGE_PENDING_REQUEST, "floor", req_id),
        );
        declare_delete_node_and_outbound(&mut fp, view, request_node_id(req_id));
    }
    if vars.suspend_remaining_requests {
        for req_id in &vars.remaining_request_queue {
            let rnode = request_node_id(req_id);
            declare_read_node_and_atom(&mut fp, warp_id, rnode);
            declare_write_atom(&mut fp, warp_id, rnode);
        }
    }
    fp
}

/// Observed executor for `cmd/chat/post_bot_reply`.
pub fn execute_post_bot_reply(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_POST_BOT_REPLY) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<PostBotReplyVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let tx_node = transcript_node_id();
    let fl_node = floor_node_id();
    let mnode = message_node_id(&vars.message_id);
    let anode = participant_node_id(&vars.author_id);
    let _ = view.node(&anode);

    let Some(RoomAtom::Transcript {
        mut head_id,
        tail_id: prev_tail,
        ..
    }) = read_observed_atom(view, &tx_node)
    else {
        return;
    };
    let _ = read_observed_atom(view, &fl_node);

    emit_node_with_atom(
        delta,
        warp_id,
        mnode,
        TY_MESSAGE,
        &RoomAtom::Message {
            message_id: vars.message_id.clone(),
            seq: vars.seq,
            author_id: vars.author_id.clone(),
            text: vars.text.clone(),
            posted_at_ms: vars.batch_time_ms,
            epoch_at_post: vars.next_epoch,
            mentioned_agents: vars.mentioned_agents.clone(),
            origin: MessageOrigin::Agent {
                invocation_id: vars.invocation_id.clone(),
                lease_id: vars.lease_id.clone(),
                award_decision_id: vars.award_decision_id,
                generation_observation_id: vars.generation_observation_id,
                fixture_label: vars.fixture_label,
            },
        },
    );
    emit_edge(
        delta,
        warp_id,
        edge_id(EDGE_AUTHORED_BY, &vars.message_id, &vars.author_id),
        mnode,
        anode,
        EDGE_AUTHORED_BY,
    );
    for target in &vars.mentioned_agents {
        let tnode = participant_node_id(target);
        let _ = view.node(&tnode);
        emit_edge(
            delta,
            warp_id,
            edge_id(EDGE_MENTIONS, &vars.message_id, target),
            mnode,
            tnode,
            EDGE_MENTIONS,
        );
    }

    if head_id.is_empty() {
        head_id.clone_from(&vars.message_id);
        emit_edge(
            delta,
            warp_id,
            edge_id(EDGE_HEAD, "transcript", &vars.message_id),
            tx_node,
            mnode,
            EDGE_HEAD,
        );
    } else if !prev_tail.is_empty() {
        let pnode = message_node_id(&prev_tail);
        let _ = view.node(&pnode);
        emit_delete_edge(
            delta,
            warp_id,
            tx_node,
            edge_id(EDGE_TAIL, "transcript", &prev_tail),
        );
        emit_edge(
            delta,
            warp_id,
            edge_id(EDGE_NEXT, &prev_tail, &vars.message_id),
            pnode,
            mnode,
            EDGE_NEXT,
        );
        emit_edge(
            delta,
            warp_id,
            edge_id(EDGE_PREV, &vars.message_id, &prev_tail),
            mnode,
            pnode,
            EDGE_PREV,
        );
    }
    emit_edge(
        delta,
        warp_id,
        edge_id(EDGE_TAIL, "transcript", &vars.message_id),
        tx_node,
        mnode,
        EDGE_TAIL,
    );

    emit_retire_lease_observed(view, delta, warp_id, &vars.lease_id);
    if let Some(req_id) = &vars.fulfilled_request_id {
        emit_delete_edge(
            delta,
            warp_id,
            fl_node,
            edge_id(EDGE_PENDING_REQUEST, "floor", req_id),
        );
        emit_delete_node_observed(view, delta, warp_id, request_node_id(req_id));
    }

    if vars.suspend_remaining_requests {
        for req_id in &vars.remaining_request_queue {
            let rnode = request_node_id(req_id);
            if let Some(RoomAtom::MentionRequest {
                request_id,
                order_key,
                target_agent_id,
                origin_message_id,
                origin_submission_id,
                ..
            }) = read_observed_atom(view, &rnode)
            {
                emit_atom(
                    delta,
                    warp_id,
                    rnode,
                    &RoomAtom::MentionRequest {
                        request_id,
                        order_key,
                        target_agent_id,
                        origin_message_id,
                        origin_submission_id,
                        state: RequestNodeState::Suspended,
                    },
                );
            }
        }
    }

    emit_atom(
        delta,
        warp_id,
        tx_node,
        &RoomAtom::Transcript {
            count: vars.seq,
            head_id,
            tail_id: vars.message_id,
        },
    );
    emit_atom(
        delta,
        warp_id,
        fl_node,
        &RoomAtom::Floor {
            epoch: vars.next_epoch,
            phase: vars.next_phase,
            consecutive_bots: vars.next_consecutive_bots,
            last_logical_time_ms: vars.batch_time_ms,
            deadline_ms: vars.next_deadline_ms,
            active_round_id: None,
            active_lease_id: None,
            request_queue: vars.remaining_request_queue,
            requests_suspended_at_cap: vars.suspend_remaining_requests,
        },
    );
}

pub(crate) fn declare_retire_round_fp(fp: &mut Footprint, view: GraphView<'_>, round_id: &str) {
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    let rnode = round_node_id(round_id);
    declare_edge_delete(
        fp,
        warp_id,
        fl_node,
        edge_id(EDGE_ACTIVE_ROUND, "floor", round_id),
    );
    if let Some(RoomAtom::BidRound { slot_ids, .. }) = read_view_atom(view, &rnode) {
        for sid in &slot_ids {
            declare_delete_node_and_outbound(fp, view, slot_node_id(sid));
        }
    }
    declare_delete_node_and_outbound(fp, view, rnode);
}

pub(crate) fn emit_retire_round_observed(
    view: &mut ExecutionGraphView<'_, '_>,
    delta: &mut TickDelta,
    warp_id: warp_core::WarpId,
    round_id: &str,
) {
    let fl_node = floor_node_id();
    let rnode = round_node_id(round_id);
    emit_delete_edge(
        delta,
        warp_id,
        fl_node,
        edge_id(EDGE_ACTIVE_ROUND, "floor", round_id),
    );
    if let Some(RoomAtom::BidRound { slot_ids, .. }) = read_observed_atom(view, &rnode) {
        for sid in &slot_ids {
            emit_delete_node_observed(view, delta, warp_id, slot_node_id(sid));
        }
    }
    emit_delete_node_observed(view, delta, warp_id, rnode);
}

pub(crate) fn declare_retire_lease_fp(fp: &mut Footprint, view: GraphView<'_>, lease_id: &str) {
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    let lnode = lease_node_id(lease_id);
    declare_edge_delete(
        fp,
        warp_id,
        fl_node,
        edge_id(EDGE_ACTIVE_LEASE, "floor", lease_id),
    );
    if let Some(RoomAtom::FloorLease {
        active_invocation_id: Some(inv_id),
        ..
    }) = read_view_atom(view, &lnode)
    {
        declare_delete_node_and_outbound(fp, view, invocation_node_id(&inv_id));
    }
    declare_delete_node_and_outbound(fp, view, lnode);
}

pub(crate) fn emit_retire_lease_observed(
    view: &mut ExecutionGraphView<'_, '_>,
    delta: &mut TickDelta,
    warp_id: warp_core::WarpId,
    lease_id: &str,
) {
    let fl_node = floor_node_id();
    let lnode = lease_node_id(lease_id);
    emit_delete_edge(
        delta,
        warp_id,
        fl_node,
        edge_id(EDGE_ACTIVE_LEASE, "floor", lease_id),
    );
    if let Some(RoomAtom::FloorLease {
        active_invocation_id: Some(inv_id),
        ..
    }) = read_observed_atom(view, &lnode)
    {
        emit_delete_node_observed(view, delta, warp_id, invocation_node_id(&inv_id));
    }
    emit_delete_node_observed(view, delta, warp_id, lnode);
}
