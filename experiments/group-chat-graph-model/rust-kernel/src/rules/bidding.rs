//! Bidding and debounce `cmd/chat/*` rules (`evaluate_debounce`, `record_bid`, `resolve_bids`, `expire_bids`).

use warp_core::{
    ExecutionGraphView, Footprint, GraphView, NodeId, TickDelta, eint_vars_for_op, matches_eint_op,
    observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use crate::cbor_atoms::{BidSlotState, FloorPhase, LeaseGrantBasis, RequestNodeState, RoomAtom};
use crate::evidence::SubmittedBidValue;
use crate::protocol::{
    EvaluateDebounceVars, ExpireBidsVars, OP_EVALUATE_DEBOUNCE, OP_EXPIRE_BIDS, OP_RECORD_BID,
    OP_RESOLVE_BIDS, RecordBidVars, ResolveBidsVars, decode_eint_vars,
};
use crate::rules::messages::{declare_retire_round_fp, emit_retire_round_observed};
use crate::rules::{
    declare_edge_write, declare_read_node, declare_read_node_and_atom,
    declare_upsert_node_and_atom, declare_write_atom, emit_atom, emit_edge, emit_node_with_atom,
    read_observed_atom, read_view_atom,
};
use crate::schema::{
    EDGE_ACTIVE_LEASE, EDGE_ACTIVE_ROUND, EDGE_HAS_SLOT, EDGE_LEASE_HOLDER, EDGE_LEASE_REQUEST,
    EDGE_SLOT_BIDDER, TY_BID_ROUND, TY_BID_SLOT, TY_FLOOR_LEASE, chat_root_node_id, edge_id,
    floor_node_id, lease_node_id, message_node_id, participant_node_id, request_node_id,
    round_node_id, slot_node_id, transcript_node_id, ty_id,
};

/// Matcher for `cmd/chat/evaluate_debounce`.
#[must_use]
pub fn matches_evaluate_debounce(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_EVALUATE_DEBOUNCE)
}

/// Footprint declaration for `cmd/chat/evaluate_debounce`.
#[must_use]
pub fn footprint_evaluate_debounce(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_EVALUATE_DEBOUNCE) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<EvaluateDebounceVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    declare_read_node_and_atom(&mut fp, warp_id, fl_node);
    declare_write_atom(&mut fp, warp_id, fl_node);

    match vars {
        EvaluateDebounceVars::GrantDirectRequest {
            request_id,
            target_agent_id,
            lease_id,
            ..
        } => {
            let rnode = request_node_id(&request_id);
            let lnode = lease_node_id(&lease_id);
            declare_read_node_and_atom(&mut fp, warp_id, rnode);
            declare_write_atom(&mut fp, warp_id, rnode);
            declare_read_node(&mut fp, warp_id, participant_node_id(&target_agent_id));
            declare_upsert_node_and_atom(&mut fp, warp_id, lnode);
            declare_edge_write(
                &mut fp,
                warp_id,
                fl_node,
                edge_id(EDGE_ACTIVE_LEASE, "floor", &lease_id),
            );
            declare_edge_write(
                &mut fp,
                warp_id,
                lnode,
                edge_id(EDGE_LEASE_HOLDER, &lease_id, &target_agent_id),
            );
            declare_edge_write(
                &mut fp,
                warp_id,
                lnode,
                edge_id(EDGE_LEASE_REQUEST, &lease_id, &request_id),
            );
        }
        EvaluateDebounceVars::OpenBidRound {
            round_id, slots, ..
        } => {
            let rnode = round_node_id(&round_id);
            declare_upsert_node_and_atom(&mut fp, warp_id, rnode);
            declare_edge_write(
                &mut fp,
                warp_id,
                fl_node,
                edge_id(EDGE_ACTIVE_ROUND, "floor", &round_id),
            );
            for slot in &slots {
                let snode = slot_node_id(&slot.slot_id);
                declare_read_node(&mut fp, warp_id, participant_node_id(&slot.agent_id));
                declare_upsert_node_and_atom(&mut fp, warp_id, snode);
                declare_edge_write(
                    &mut fp,
                    warp_id,
                    rnode,
                    edge_id(EDGE_HAS_SLOT, &round_id, &slot.slot_id),
                );
                declare_edge_write(
                    &mut fp,
                    warp_id,
                    snode,
                    edge_id(EDGE_SLOT_BIDDER, &slot.slot_id, &slot.agent_id),
                );
            }
        }
    }
    fp
}

/// Observed executor for `cmd/chat/evaluate_debounce`.
pub fn execute_evaluate_debounce(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_EVALUATE_DEBOUNCE) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<EvaluateDebounceVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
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

    match vars {
        EvaluateDebounceVars::GrantDirectRequest {
            batch_time_ms,
            request_id,
            target_agent_id,
            origin_message_id,
            award_decision_id,
            lease_id,
            jitter_ms,
            typing_deadline_ms,
        } => {
            let rnode = request_node_id(&request_id);
            let hnode = participant_node_id(&target_agent_id);
            let lnode = lease_node_id(&lease_id);
            let _ = view.node(&hnode);
            if let Some(RoomAtom::MentionRequest {
                order_key,
                origin_submission_id,
                ..
            }) = read_observed_atom(view, &rnode)
            {
                emit_atom(
                    delta,
                    warp_id,
                    rnode,
                    &RoomAtom::MentionRequest {
                        request_id: request_id.clone(),
                        order_key,
                        target_agent_id: target_agent_id.clone(),
                        origin_message_id: origin_message_id.clone(),
                        origin_submission_id,
                        state: RequestNodeState::Assigned,
                    },
                );
            }
            emit_node_with_atom(
                delta,
                warp_id,
                lnode,
                TY_FLOOR_LEASE,
                &RoomAtom::FloorLease {
                    lease_id: lease_id.clone(),
                    epoch,
                    holder_agent_id: target_agent_id.clone(),
                    award_decision_id,
                    basis: LeaseGrantBasis::DirectRequest {
                        request_id: request_id.clone(),
                        origin_message_id,
                    },
                    granted_at_ms: batch_time_ms,
                    jitter_ms,
                    typing_deadline_ms,
                    active_invocation_id: None,
                    reissued_from_lease_id: None,
                },
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_ACTIVE_LEASE, "floor", &lease_id),
                fl_node,
                lnode,
                EDGE_ACTIVE_LEASE,
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_LEASE_HOLDER, &lease_id, &target_agent_id),
                lnode,
                hnode,
                EDGE_LEASE_HOLDER,
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_LEASE_REQUEST, &lease_id, &request_id),
                lnode,
                rnode,
                EDGE_LEASE_REQUEST,
            );
            emit_atom(
                delta,
                warp_id,
                fl_node,
                &RoomAtom::Floor {
                    epoch,
                    phase: FloorPhase::Typing,
                    consecutive_bots,
                    last_logical_time_ms: batch_time_ms,
                    deadline_ms: Some(typing_deadline_ms),
                    active_round_id: None,
                    active_lease_id: Some(lease_id),
                    request_queue,
                    requests_suspended_at_cap: false,
                },
            );
        }
        EvaluateDebounceVars::OpenBidRound {
            batch_time_ms,
            round_id,
            bid_deadline_ms,
            threshold_tenths,
            slots,
        } => {
            let rnode = round_node_id(&round_id);
            let slot_ids: Vec<String> = slots.iter().map(|s| s.slot_id.clone()).collect();
            for slot in &slots {
                let snode = slot_node_id(&slot.slot_id);
                let pnode = participant_node_id(&slot.agent_id);
                let _ = view.node(&pnode);
                emit_node_with_atom(
                    delta,
                    warp_id,
                    snode,
                    TY_BID_SLOT,
                    &RoomAtom::BidSlot {
                        slot_id: slot.slot_id.clone(),
                        round_id: round_id.clone(),
                        epoch,
                        agent_id: slot.agent_id.clone(),
                        seat: slot.seat,
                        bid_observation_id: slot.bid_observation_id.clone(),
                        state: BidSlotState::Pending,
                        reissued_from_slot_id: None,
                    },
                );
                emit_edge(
                    delta,
                    warp_id,
                    edge_id(EDGE_SLOT_BIDDER, &slot.slot_id, &slot.agent_id),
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
                    round_id: round_id.clone(),
                    epoch,
                    opened_at_ms: batch_time_ms,
                    bid_deadline_ms,
                    threshold_tenths,
                    slot_ids: slot_ids.clone(),
                    reissued_from_round_id: None,
                },
            );
            emit_edge(
                delta,
                warp_id,
                edge_id(EDGE_ACTIVE_ROUND, "floor", &round_id),
                fl_node,
                rnode,
                EDGE_ACTIVE_ROUND,
            );
            for sid in &slot_ids {
                emit_edge(
                    delta,
                    warp_id,
                    edge_id(EDGE_HAS_SLOT, &round_id, sid),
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
                    last_logical_time_ms: batch_time_ms,
                    deadline_ms: Some(bid_deadline_ms),
                    active_round_id: Some(round_id),
                    active_lease_id: None,
                    request_queue,
                    requests_suspended_at_cap,
                },
            );
        }
    }
}

/// Matcher for `cmd/chat/record_bid` — minimal EINT op check (§3, §9).
#[must_use]
pub fn matches_record_bid(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_RECORD_BID)
}

/// Footprint declaration for `cmd/chat/record_bid` (§6: disjoint write per `BidSlot`!).
#[must_use]
pub fn footprint_record_bid(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_RECORD_BID) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<RecordBidVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    declare_read_node_and_atom(&mut fp, warp_id, floor_node_id());
    declare_read_node_and_atom(&mut fp, warp_id, round_node_id(&vars.round_id));
    declare_read_node(&mut fp, warp_id, participant_node_id(&vars.agent_id));
    let snode = slot_node_id(&vars.slot_id);
    declare_read_node_and_atom(&mut fp, warp_id, snode);
    declare_write_atom(&mut fp, warp_id, snode);
    fp
}

/// Observed executor for `cmd/chat/record_bid`.
///
/// Reads floor, active round, actor membership, and pending slot, then writes **only** `NodeAlpha(BidSlot)` (§6).
pub fn execute_record_bid(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_RECORD_BID) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<RecordBidVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    let rnode = round_node_id(&vars.round_id);
    let pnode = participant_node_id(&vars.agent_id);
    let snode = slot_node_id(&vars.slot_id);

    let Some(RoomAtom::Floor {
        epoch: floor_epoch,
        phase: FloorPhase::Bidding,
        active_round_id: Some(active_round),
        ..
    }) = read_observed_atom(view, &fl_node)
    else {
        return;
    };
    if floor_epoch != vars.expected_epoch || active_round != vars.round_id {
        return;
    }

    let Some(RoomAtom::BidRound {
        round_id,
        epoch: round_epoch,
        ..
    }) = read_observed_atom(view, &rnode)
    else {
        return;
    };
    if round_id != vars.round_id || round_epoch != vars.expected_epoch {
        return;
    }

    let _ = view.node(&pnode);
    let Some(RoomAtom::BidSlot {
        slot_id,
        round_id: slot_round,
        epoch: slot_epoch,
        agent_id,
        seat,
        bid_observation_id,
        state: BidSlotState::Pending,
        reissued_from_slot_id,
    }) = read_observed_atom(view, &snode)
    else {
        return;
    };
    if slot_round != vars.round_id || agent_id != vars.agent_id {
        return;
    }
    let bidder_edge_ty = ty_id(EDGE_SLOT_BIDDER);
    if !view
        .edges_from(&snode)
        .any(|e| e.ty == bidder_edge_ty && e.to == pnode)
    {
        return;
    }

    let next_state = match vars.bid {
        SubmittedBidValue::Pass => BidSlotState::Pass {
            submission_id: vars.submission_id,
        },
        SubmittedBidValue::Score { score_tenths } => BidSlotState::Score {
            score_tenths,
            submission_id: vars.submission_id,
        },
    };
    emit_atom(
        delta,
        warp_id,
        snode,
        &RoomAtom::BidSlot {
            slot_id,
            round_id: slot_round,
            epoch: slot_epoch,
            agent_id,
            seat,
            bid_observation_id,
            state: next_state,
            reissued_from_slot_id,
        },
    );
}

/// Matcher for `cmd/chat/resolve_bids`.
#[must_use]
pub fn matches_resolve_bids(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_RESOLVE_BIDS)
}

/// Footprint declaration for `cmd/chat/resolve_bids`.
#[must_use]
pub fn footprint_resolve_bids(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_RESOLVE_BIDS) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<ResolveBidsVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    let chat_node = chat_root_node_id();
    let tx_node = transcript_node_id();
    let fl_node = floor_node_id();
    declare_read_node_and_atom(&mut fp, warp_id, chat_node);
    declare_read_node_and_atom(&mut fp, warp_id, tx_node);
    declare_read_node_and_atom(&mut fp, warp_id, fl_node);
    declare_write_atom(&mut fp, warp_id, fl_node);

    if let (
        Some(RoomAtom::Chat {
            recency_turn_window,
            ..
        }),
        Some(RoomAtom::Transcript { count, .. }),
    ) = (
        read_view_atom(view, &chat_node),
        read_view_atom(view, &tx_node),
    ) && recency_turn_window > 0
        && count > 0
    {
        let win = u64::from(recency_turn_window);
        let start_seq = count.saturating_sub(win.saturating_sub(1)).max(1);
        for seq in start_seq..=count {
            declare_read_node_and_atom(&mut fp, warp_id, message_node_id(&format!("m{seq}")));
        }
    }
    for mid in &vars.recent_message_ids {
        declare_read_node_and_atom(&mut fp, warp_id, message_node_id(mid));
    }
    let rnode = round_node_id(&vars.round_id);
    declare_read_node_and_atom(&mut fp, warp_id, rnode);
    if let Some(RoomAtom::BidRound { slot_ids, .. }) = read_view_atom(view, &rnode) {
        for sid in &slot_ids {
            declare_read_node_and_atom(&mut fp, warp_id, slot_node_id(sid));
        }
    }
    declare_retire_round_fp(&mut fp, view, &vars.round_id);

    if let Some((lease_id, winner_agent, _, _, _)) = &vars.winner_lease {
        let lnode = lease_node_id(lease_id);
        declare_read_node(&mut fp, warp_id, participant_node_id(winner_agent));
        declare_upsert_node_and_atom(&mut fp, warp_id, lnode);
        declare_edge_write(
            &mut fp,
            warp_id,
            fl_node,
            edge_id(EDGE_ACTIVE_LEASE, "floor", lease_id),
        );
        declare_edge_write(
            &mut fp,
            warp_id,
            lnode,
            edge_id(EDGE_LEASE_HOLDER, lease_id, winner_agent),
        );
    }
    fp
}

/// Observed executor for `cmd/chat/resolve_bids`.
pub fn execute_resolve_bids(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_RESOLVE_BIDS) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<ResolveBidsVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let chat_node = chat_root_node_id();
    let tx_node = transcript_node_id();
    let fl_node = floor_node_id();
    let Some(RoomAtom::Chat {
        base_threshold_tenths,
        escalation_per_bot_tenths,
        recency_penalty_tenths,
        recency_turn_window,
        max_consecutive_bots,
        ..
    }) = read_observed_atom(view, &chat_node)
    else {
        return;
    };
    let Some(RoomAtom::Transcript { count, .. }) = read_observed_atom(view, &tx_node) else {
        return;
    };
    let Some(RoomAtom::Floor {
        epoch,
        phase,
        consecutive_bots,
        active_round_id,
        active_lease_id,
        request_queue,
        requests_suspended_at_cap,
        ..
    }) = read_observed_atom(view, &fl_node)
    else {
        return;
    };

    if phase != FloorPhase::Bidding
        || active_round_id.as_deref() != Some(vars.round_id.as_str())
        || active_lease_id.is_some()
        || consecutive_bots >= max_consecutive_bots
    {
        return;
    }

    let mut recent_authors: Vec<String> = Vec::new();
    if recency_turn_window > 0 && count > 0 {
        let win = u64::from(recency_turn_window);
        let start_seq = count.saturating_sub(win.saturating_sub(1)).max(1);
        for seq in start_seq..=count {
            let Some(RoomAtom::Message { author_id, .. }) =
                read_observed_atom(view, &message_node_id(&format!("m{seq}")))
            else {
                return;
            };
            recent_authors.push(author_id);
        }
    }
    for mid in &vars.recent_message_ids {
        let _ = read_observed_atom(view, &message_node_id(mid));
    }

    let rnode = round_node_id(&vars.round_id);
    let Some(RoomAtom::BidRound {
        epoch: round_epoch,
        threshold_tenths,
        slot_ids,
        ..
    }) = read_observed_atom(view, &rnode)
    else {
        return;
    };
    let expected_threshold = base_threshold_tenths
        .saturating_add(escalation_per_bot_tenths.saturating_mul(consecutive_bots));
    if round_epoch != epoch || threshold_tenths != expected_threshold {
        return;
    }

    let mut best: Option<(u32, u32, String, String)> = None;
    for sid in &slot_ids {
        let Some(RoomAtom::BidSlot {
            slot_id,
            agent_id,
            seat,
            state,
            ..
        }) = read_observed_atom(view, &slot_node_id(sid))
        else {
            return;
        };
        match state {
            BidSlotState::Pending => return,
            BidSlotState::Pass { .. } | BidSlotState::TimedOut => {}
            BidSlotState::Score { score_tenths, .. } => {
                let pen = if recent_authors.iter().any(|a| a == &agent_id) {
                    recency_penalty_tenths
                } else {
                    0
                };
                let adjusted = score_tenths.saturating_sub(pen);
                if adjusted >= expected_threshold {
                    let replace = match &best {
                        None => true,
                        Some((b_adj, b_seat, _, _)) => {
                            adjusted > *b_adj || (adjusted == *b_adj && seat < *b_seat)
                        }
                    };
                    if replace {
                        best = Some((adjusted, seat, agent_id, slot_id));
                    }
                }
            }
        }
    }

    let expected_winner = best.map(|(_, _, agent, slot)| (agent, slot));
    let claimed_winner = vars
        .winner_lease
        .as_ref()
        .map(|(_, agent, slot, _, _)| (agent.clone(), slot.clone()));
    if claimed_winner != expected_winner {
        return;
    }

    emit_retire_round_observed(view, delta, warp_id, &vars.round_id);

    if let Some((lease_id, winner_agent, winning_slot_id, jitter_ms, typing_deadline_ms)) =
        vars.winner_lease
    {
        let lnode = lease_node_id(&lease_id);
        let hnode = participant_node_id(&winner_agent);
        let _ = view.node(&hnode);
        emit_node_with_atom(
            delta,
            warp_id,
            lnode,
            TY_FLOOR_LEASE,
            &RoomAtom::FloorLease {
                lease_id: lease_id.clone(),
                epoch,
                holder_agent_id: winner_agent.clone(),
                award_decision_id: vars.award_decision_id,
                basis: LeaseGrantBasis::ResolvedRound {
                    round_id: vars.round_id,
                    winning_slot_id,
                },
                granted_at_ms: vars.batch_time_ms,
                jitter_ms,
                typing_deadline_ms,
                active_invocation_id: None,
                reissued_from_lease_id: None,
            },
        );
        emit_edge(
            delta,
            warp_id,
            edge_id(EDGE_ACTIVE_LEASE, "floor", &lease_id),
            fl_node,
            lnode,
            EDGE_ACTIVE_LEASE,
        );
        emit_edge(
            delta,
            warp_id,
            edge_id(EDGE_LEASE_HOLDER, &lease_id, &winner_agent),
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
                phase: FloorPhase::Typing,
                consecutive_bots,
                last_logical_time_ms: vars.batch_time_ms,
                deadline_ms: Some(typing_deadline_ms),
                active_round_id: None,
                active_lease_id: Some(lease_id),
                request_queue,
                requests_suspended_at_cap,
            },
        );
    } else {
        emit_atom(
            delta,
            warp_id,
            fl_node,
            &RoomAtom::Floor {
                epoch,
                phase: FloorPhase::Idle,
                consecutive_bots,
                last_logical_time_ms: vars.batch_time_ms,
                deadline_ms: None,
                active_round_id: None,
                active_lease_id: None,
                request_queue,
                requests_suspended_at_cap,
            },
        );
    }
}

/// Matcher for `cmd/chat/expire_bids`.
#[must_use]
pub fn matches_expire_bids(view: GraphView<'_>, scope: &NodeId) -> bool {
    super::record_rule_matcher_invocation();
    matches_eint_op(view, scope, OP_EXPIRE_BIDS)
}

/// Footprint declaration for `cmd/chat/expire_bids`.
#[must_use]
pub fn footprint_expire_bids(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_EXPIRE_BIDS) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<ExpireBidsVars>(vars_bytes) else {
        return fp;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    declare_read_node_and_atom(&mut fp, warp_id, fl_node);
    declare_write_atom(&mut fp, warp_id, fl_node);
    declare_read_node_and_atom(&mut fp, warp_id, round_node_id(&vars.round_id));
    for sid in &vars.timed_out_slot_ids {
        let snode = slot_node_id(sid);
        declare_read_node_and_atom(&mut fp, warp_id, snode);
        declare_write_atom(&mut fp, warp_id, snode);
    }
    fp
}

/// Observed executor for `cmd/chat/expire_bids`.
pub fn execute_expire_bids(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    super::record_rule_executor_invocation();
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_EXPIRE_BIDS) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<ExpireBidsVars>(vars_bytes) else {
        return;
    };
    let warp_id = view.warp_id();
    let fl_node = floor_node_id();
    let _ = read_observed_atom(view, &round_node_id(&vars.round_id));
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

    for sid in &vars.timed_out_slot_ids {
        let snode = slot_node_id(sid);
        if let Some(RoomAtom::BidSlot {
            slot_id,
            round_id,
            epoch: s_epoch,
            agent_id,
            seat,
            bid_observation_id,
            state: BidSlotState::Pending,
            reissued_from_slot_id,
        }) = read_observed_atom(view, &snode)
        {
            emit_atom(
                delta,
                warp_id,
                snode,
                &RoomAtom::BidSlot {
                    slot_id,
                    round_id,
                    epoch: s_epoch,
                    agent_id,
                    seat,
                    bid_observation_id,
                    state: BidSlotState::TimedOut,
                    reissued_from_slot_id,
                },
            );
        }
    }

    emit_atom(
        delta,
        warp_id,
        fl_node,
        &RoomAtom::Floor {
            epoch,
            phase: FloorPhase::Bidding,
            consecutive_bots,
            last_logical_time_ms: vars.batch_time_ms,
            deadline_ms: None,
            active_round_id: Some(vars.round_id),
            active_lease_id: None,
            request_queue,
            requests_suspended_at_cap,
        },
    );
}
