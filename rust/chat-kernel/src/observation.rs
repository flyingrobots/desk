//! Projection builders for `KernelPort::observe` (`Head` and `QueryBytes` views).

use std::collections::BTreeMap;

use serde::Serialize;

use crate::cbor_atoms::{BidSlotState, LeaseGrantBasis, MessageOrigin, ParticipantRole};
use crate::error::KernelError;
use crate::evidence::{
    AwardBasisRecord, AwardDecisionRecord, CandidateDisposition, InvocationEvidenceRecord,
    LeaseEvidenceRecord, ObservationRecord, RequestEvidenceRecord,
};
use crate::history::{ChatUniverse, CutDigestSummary, summarize_cut};
use crate::ids::U64Str;
use crate::protocol::{
    CompareQueryVars, CutQueryVars, QUERY_CHAT_COLD_REPLAY, QUERY_CHAT_COMPARE,
    QUERY_CHAT_DECISION, QUERY_CHAT_ENGINE_CONFLICT_CONTROL, QUERY_CHAT_FOOTPRINTS,
    QUERY_CHAT_GRAPH, QUERY_CHAT_HISTORY, QUERY_CHAT_PROVENANCE, QUERY_CHAT_RAW_LEDGER,
    QUERY_CHAT_ROOM,
};
use crate::room_view::RoomSnapshot;

/// Evaluates an application `ObservationProjection::Query` and returns lossless UTF-8 JSON bytes.
///
/// When called directly without an `ObservationRequest`, omitted `CutQueryVars` coordinates fall
/// back to `universe.cursor`. For `KernelPort::observe` calls with a resolved request coordinate,
/// use [`evaluate_query_bytes_at_coordinate`].
///
/// # Errors
///
/// Returns [`KernelError`] if query vars are malformed or the target coordinate is unknown.
pub fn evaluate_query_bytes(
    universe: &ChatUniverse,
    query_id: u32,
    vars_bytes: &[u8],
) -> Result<Vec<u8>, KernelError> {
    evaluate_query_bytes_inner(universe, None, query_id, vars_bytes)
}

/// Evaluates an application `ObservationProjection::Query` bound to the resolved
/// `(worldline_id, cut_index)` from `ObservationRequest::coordinate`.
///
/// Omitted `CutQueryVars` fields bind to `coordinate`, and any explicit `CutQueryVars` field that
/// contradicts `coordinate` fails closed with [`KernelError::WireDecode`].
///
/// # Errors
///
/// Returns [`KernelError`] if query vars are malformed, contradict `coordinate`, or target an
/// unknown coordinate.
pub fn evaluate_query_bytes_at_coordinate(
    universe: &ChatUniverse,
    coordinate: (&str, usize),
    query_id: u32,
    vars_bytes: &[u8],
) -> Result<Vec<u8>, KernelError> {
    evaluate_query_bytes_inner(universe, Some(coordinate), query_id, vars_bytes)
}

fn evaluate_query_bytes_inner(
    universe: &ChatUniverse,
    requested_coordinate: Option<(&str, usize)>,
    query_id: u32,
    vars_bytes: &[u8],
) -> Result<Vec<u8>, KernelError> {
    match query_id {
        QUERY_CHAT_ROOM => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cut_coordinate(universe, requested_coordinate, &vars)?;
            to_json_bytes(&build_room_view(universe, &wl, cut_idx)?)
        }
        QUERY_CHAT_GRAPH => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cut_coordinate(universe, requested_coordinate, &vars)?;
            to_json_bytes(&build_graph_views(universe, &wl, cut_idx)?)
        }
        QUERY_CHAT_DECISION => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cut_coordinate(universe, requested_coordinate, &vars)?;
            let (_, cp) = universe.restore_warp_state_at_cut(&wl, cut_idx)?;
            to_json_bytes(&cp.decision)
        }
        QUERY_CHAT_FOOTPRINTS => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cut_coordinate(universe, requested_coordinate, &vars)?;
            let (_, cp) = universe.restore_warp_state_at_cut(&wl, cut_idx)?;
            let contract_consistent = cp.decision.pairwise_independence.iter().all(|cell| {
                let no_conflicts = cell.rw_conflicts.is_empty() && cell.ww_conflicts.is_empty();
                cell.independent == no_conflicts
            });
            to_json_bytes(&serde_json::json!({
                "cut_id": cp.decision.cut_id,
                "echo_tick_before": cp.decision.echo_tick_before,
                "echo_tick_after": cp.decision.echo_tick_after,
                "candidate_outcomes": cp.decision.candidate_outcomes,
                "observed_accesses": cp.decision.observed_accesses,
                "pairwise_independence": cp.decision.pairwise_independence,
                "native_echo": cp.decision.native_echo,
                "contract": {
                    "projection": "footprint_independence/v1",
                    "resource_agreement_verified": contract_consistent,
                },
            }))
        }
        QUERY_CHAT_PROVENANCE => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cut_coordinate(universe, requested_coordinate, &vars)?;
            to_json_bytes(&build_provenance_view(
                universe,
                &wl,
                cut_idx,
                vars.focus_id.as_deref(),
            )?)
        }
        QUERY_CHAT_HISTORY => to_json_bytes(&build_history_view(universe)),
        QUERY_CHAT_COMPARE => {
            let vars: CompareQueryVars = if vars_bytes.is_empty() {
                let mut ids = universe.branches.keys();
                let left = ids.next().cloned().unwrap_or_else(|| "w0".to_owned());
                let right = ids.next().cloned().unwrap_or_else(|| left.clone());
                CompareQueryVars {
                    left_worldline_id: left,
                    right_worldline_id: right,
                }
            } else {
                decode_cbor_or_json(vars_bytes, "CompareQueryVars")?
            };
            to_json_bytes(
                &universe.compare_worldlines(&vars.left_worldline_id, &vars.right_worldline_id)?,
            )
        }
        QUERY_CHAT_COLD_REPLAY => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, _) = resolve_cut_coordinate(universe, requested_coordinate, &vars)?;
            to_json_bytes(&universe.cold_replay_worldline(&wl)?)
        }
        QUERY_CHAT_RAW_LEDGER => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cut_coordinate(universe, requested_coordinate, &vars)?;
            to_json_bytes(&build_raw_ledger_ground_truth(universe, &wl, cut_idx)?)
        }
        QUERY_CHAT_ENGINE_CONFLICT_CONTROL => to_json_bytes(&build_engine_conflict_control_view()?),
        other => Err(KernelError::WireDecode {
            boundary: "query_id",
            detail: format!("unsupported application query id 0x{other:08x}"),
        }),
    }
}

fn parse_cut_vars(vars_bytes: &[u8]) -> Result<CutQueryVars, KernelError> {
    if vars_bytes.is_empty() {
        return Ok(CutQueryVars::default());
    }
    decode_cbor_or_json(vars_bytes, "CutQueryVars")
}

fn decode_cbor_or_json<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    boundary: &'static str,
) -> Result<T, KernelError> {
    if let Ok(val) = echo_wasm_abi::decode_cbor::<T>(bytes) {
        return Ok(val);
    }
    serde_json::from_slice::<T>(bytes).map_err(|err| KernelError::WireDecode {
        boundary,
        detail: err.to_string(),
    })
}

fn resolve_cut_coordinate(
    universe: &ChatUniverse,
    requested_coordinate: Option<(&str, usize)>,
    vars: &CutQueryVars,
) -> Result<(String, usize), KernelError> {
    if let Some((req_wl, req_cut)) = requested_coordinate {
        if let Some(var_wl) = &vars.worldline_id
            && var_wl != req_wl
        {
            return Err(KernelError::WireDecode {
                boundary: "CutQueryVars",
                detail: format!(
                    "CutQueryVars.worldline_id '{var_wl}' contradicts ObservationRequest coordinate '{req_wl}'"
                ),
            });
        }
        if let Some(var_cut) = vars.cut_index
            && var_cut != req_cut
        {
            return Err(KernelError::WireDecode {
                boundary: "CutQueryVars",
                detail: format!(
                    "CutQueryVars.cut_index {var_cut} contradicts ObservationRequest coordinate cut {req_cut} on '{req_wl}'"
                ),
            });
        }
        return Ok((req_wl.to_owned(), req_cut));
    }
    Ok(resolve_cursor(universe, vars))
}

fn resolve_cursor(universe: &ChatUniverse, vars: &CutQueryVars) -> (String, usize) {
    let wl = vars
        .worldline_id
        .clone()
        .unwrap_or_else(|| universe.cursor.0.clone());
    let default_idx = if wl == universe.cursor.0 {
        universe.cursor.1
    } else {
        universe
            .branches
            .get(&wl)
            .map_or(0, |b| b.cuts.len().saturating_sub(1))
    };
    let idx = vars.cut_index.unwrap_or(default_idx);
    (wl, idx)
}

fn to_json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, KernelError> {
    serde_json::to_vec(value).map_err(|err| KernelError::WireDecode {
        boundary: "serde_json::to_vec",
        detail: err.to_string(),
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 inspector projection tracked in baseline decomposition issue"
)]
fn build_room_view(
    universe: &ChatUniverse,
    worldline_id: &str,
    cut_index: usize,
) -> Result<serde_json::Value, KernelError> {
    let (warp_state, checkpoint) = universe.restore_warp_state_at_cut(worldline_id, cut_index)?;
    let store = warp_state
        .store(&universe.warp_id)
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "build_room_view",
            detail: "missing root GraphStore".to_owned(),
        })?;
    let room = RoomSnapshot::read_from_store(store, &universe.participant_ids)?;
    let branch = &universe.branches[worldline_id];

    // Collect all refused / displaced completion & bid attempts up through `cut_index` for the selectable Activity Rail (§9)!
    let mut refused_attempts = Vec::new();
    for cp in branch.cuts.get(..=cut_index).unwrap_or(&[]) {
        for cand in &cp.decision.candidate_outcomes {
            if !matches!(cand.disposition, CandidateDisposition::Accepted { .. }) {
                refused_attempts.push(serde_json::json!({
                    "cut_id": cp.decision.cut_id,
                    "cut_index": cp.decision.cut_index,
                    "logical_time_ms": cp.decision.logical_time_ms,
                    "candidate": cand,
                }));
            }
        }
    }

    let typing_agent = if matches!(
        room.floor.phase,
        crate::cbor_atoms::FloorPhase::Typing | crate::cbor_atoms::FloorPhase::Generating
    ) {
        room.active_lease
            .as_ref()
            .map(|l| l.holder_agent_id.clone())
    } else {
        None
    };

    let messages_json: Vec<serde_json::Value> = room
        .messages
        .iter()
        .map(|m| {
            serde_json::json!({
                "message_id": m.message_id,
                "seq": U64Str(m.seq),
                "author_id": m.author_id,
                "is_agent": room.participant(&m.author_id).is_some_and(|p| p.role == ParticipantRole::Agent),
                "text": m.text,
                "posted_at_ms": U64Str(m.posted_at_ms),
                "epoch_at_post": U64Str(m.epoch_at_post),
                "mentioned_agents": m.mentioned_agents,
                "origin": m.origin,
            })
        })
        .collect();

    let requests_json: Vec<serde_json::Value> = room
        .floor
        .request_queue
        .iter()
        .filter_map(|rid| room.requests.get(rid))
        .map(|r| {
            serde_json::json!({
                "request_id": r.request_id,
                "target_agent_id": r.target_agent_id,
                "origin_message_id": r.origin_message_id,
                "origin_submission_id": r.origin_submission_id,
                "state": r.state,
            })
        })
        .collect();

    let slots_json: Vec<serde_json::Value> = room
        .active_round
        .as_ref()
        .map(|round| {
            round
                .slot_ids
                .iter()
                .filter_map(|sid| room.active_slots.get(sid))
                .map(|s| {
                    serde_json::json!({
                        "slot_id": s.slot_id,
                        "agent_id": s.agent_id,
                        "seat": s.seat,
                        "bid_observation_id": s.bid_observation_id,
                        "state": s.state,
                        "reissued_from_slot_id": s.reissued_from_slot_id,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(serde_json::json!({
        "worldline_id": worldline_id,
        "worldline_label": branch.label,
        "cut_id": checkpoint.decision.cut_id,
        "cut_index": cut_index,
        "tip_cut_index": universe.visible_tip_cut_index(branch),
        "logical_time_ms": checkpoint.decision.logical_time_ms,
        "echo_tick": checkpoint.decision.echo_tick_after,
        "state_root_hex": checkpoint.decision.post_root_hex,
        "pre_root_hex": checkpoint.decision.pre_root_hex,
        "room_mutated": checkpoint.decision.room_mutated,
        "room_id": room.room_id,
        "title": room.title,
        "policy_version": room.policy_version,
        "participants": room.participants.iter().map(|p| serde_json::json!({
            "participant_id": p.participant_id,
            "display_name": p.display_name,
            "role": p.role,
            "seat": p.seat,
            "config_rev": p.config_rev,
        })).collect::<Vec<_>>(),
        "floor": {
            "epoch": U64Str(room.floor.epoch),
            "phase": room.floor.phase,
            "consecutive_bots": room.floor.consecutive_bots,
            "last_logical_time_ms": U64Str(room.floor.last_logical_time_ms),
            "deadline_ms": room.floor.deadline_ms.map(U64Str),
            "typing_agent_id": typing_agent,
            "requests_suspended_at_cap": room.floor.requests_suspended_at_cap,
            "requests": requests_json,
            "active_round": room.active_round.as_ref().map(|r| serde_json::json!({
                "round_id": r.round_id,
                "epoch": U64Str(r.epoch),
                "opened_at_ms": U64Str(r.opened_at_ms),
                "bid_deadline_ms": U64Str(r.bid_deadline_ms),
                "threshold_tenths": r.threshold_tenths,
                "reissued_from_round_id": r.reissued_from_round_id,
                "slots": slots_json,
            })),
            "active_lease": room.active_lease.as_ref().map(|l| serde_json::json!({
                "lease_id": l.lease_id,
                "epoch": U64Str(l.epoch),
                "holder_agent_id": l.holder_agent_id,
                "award_decision_id": l.award_decision_id,
                "basis": l.basis,
                "granted_at_ms": U64Str(l.granted_at_ms),
                "jitter_ms": U64Str(l.jitter_ms),
                "typing_deadline_ms": U64Str(l.typing_deadline_ms),
                "active_invocation_id": l.active_invocation_id,
                "reissued_from_lease_id": l.reissued_from_lease_id,
            })),
            "active_invocation": room.active_invocation.as_ref().map(|i| serde_json::json!({
                "invocation_id": i.invocation_id,
                "worldline_id": i.worldline_id,
                "lease_id": i.lease_id,
                "epoch": U64Str(i.epoch),
                "holder_agent_id": i.holder_agent_id,
                "generation_observation_id": i.generation_observation_id,
                "issued_at_ms": U64Str(i.issued_at_ms),
                "generation_deadline_ms": U64Str(i.generation_deadline_ms),
                "reissued_from_invocation_id": i.reissued_from_invocation_id,
            })),
        },
        "transcript": {
            "count": U64Str(room.transcript_count),
            "head_id": room.head_id,
            "tail_id": room.tail_id,
            "messages": messages_json,
        },
        "refused_attempts": refused_attempts,
    }))
}

#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 inspector projection tracked in baseline decomposition issue"
)]
fn build_graph_views(
    universe: &ChatUniverse,
    worldline_id: &str,
    cut_index: usize,
) -> Result<serde_json::Value, KernelError> {
    let (warp_state, checkpoint) = universe.restore_warp_state_at_cut(worldline_id, cut_index)?;
    let store = warp_state
        .store(&universe.warp_id)
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "build_graph_views",
            detail: "missing root GraphStore".to_owned(),
        })?;
    let room = RoomSnapshot::read_from_store(store, &universe.participant_ids)?;
    let ledger = &checkpoint.ledger_at_cut;

    let pre_room_opt = if cut_index > 0 {
        let (pre_warp, _) =
            universe.restore_warp_state_at_cut(worldline_id, cut_index.saturating_sub(1))?;
        let pre_store =
            pre_warp
                .store(&universe.warp_id)
                .ok_or_else(|| KernelError::EngineFailure {
                    stage: "build_graph_views_pre",
                    detail: "missing pre-cut GraphStore".to_owned(),
                })?;
        Some(RoomSnapshot::read_from_store(
            pre_store,
            &universe.participant_ids,
        )?)
    } else {
        None
    };

    // --- 1. Room WARP State Graph (cyclic `next`/`prev` legal!) ---
    let (room_nodes, room_edges) = extract_room_nodes_and_edges(&room);

    // External submissions overlay for this cut (§9: external submissions shown as overlays!).
    let submission_overlay: Vec<serde_json::Value> = checkpoint
        .decision
        .candidate_outcomes
        .iter()
        .map(|c| {
            let target = if let Some(slot_id) = &c.slot_id {
                format!("slot:{slot_id}")
            } else if let Some(inv_id) = &c.invocation_id {
                format!("inv:{inv_id}")
            } else {
                "floor:controller".to_owned()
            };
            serde_json::json!({
                "candidate_id": c.candidate_id,
                "submission_id": c.submission_id,
                "actor_id": c.actor_id,
                "label": c.label,
                "kind": c.kind,
                "rank": c.rank,
                "slot_id": c.slot_id,
                "invocation_id": c.invocation_id,
                "attempted_text": c.attempted_text,
                "target_node": target,
                "disposition": c.disposition,
            })
        })
        .collect();

    let step_choreography = build_step_choreography(
        universe,
        worldline_id,
        cut_index,
        pre_room_opt.as_ref(),
        &room,
        &room_nodes,
        &room_edges,
        &checkpoint.decision,
        ledger,
    );

    // --- 2. Causal Evidence DAG (strictly acyclic, 100% ledger-complete!) ---
    let causal_evidence =
        build_causal_evidence_dag(&room, ledger, universe, worldline_id, cut_index);

    // --- 3. Worldline History Swimlane Tree (strictly acyclic!) ---
    let worldline_history = build_history_dag(universe);

    Ok(serde_json::json!({
        "room_state": {
            "cyclic": true,
            "nodes": room_nodes,
            "edges": room_edges,
            "submission_overlay": submission_overlay,
            "contract": {
                "projection": "room_warp_state/v1",
                "state_root_hex": checkpoint.decision.post_root_hex,
                "transcript_count_matches": usize::try_from(room.transcript_count).ok() == Some(room.messages.len()),
            },
        },
        "step_choreography": step_choreography,
        "causal_evidence": causal_evidence,
        "worldline_history": worldline_history,
    }))
}

#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 inspector projection tracked in baseline decomposition issue"
)]
fn extract_room_nodes_and_edges(
    room: &RoomSnapshot,
) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    let mut room_nodes = Vec::new();
    let mut room_edges = Vec::new();

    room_nodes.push(serde_json::json!({
        "id": "chat:root",
        "kind": "chat_root",
        "label": format!("Chat · {}", room.title),
        "subtitle": room.policy_version,
        "lane": "root",
    }));
    room_nodes.push(serde_json::json!({
        "id": "transcript:index",
        "kind": "transcript",
        "label": format!("TranscriptIndex ({})", room.transcript_count),
        "subtitle": format!("head={} tail={}", room.head_id, room.tail_id),
        "lane": "transcript",
    }));
    room_edges.push(serde_json::json!({
        "from": "chat:root", "to": "transcript:index", "kind": "has_transcript"
    }));

    room_nodes.push(serde_json::json!({
        "id": "floor:controller",
        "kind": "floor",
        "epoch": U64Str(room.floor.epoch),
        "phase": room.floor.phase.as_str(),
        "consecutive_bots": room.floor.consecutive_bots,
        "label": format!("Floor · epoch {}", room.floor.epoch),
        "subtitle": format!("{} · bots={}", room.floor.phase.as_str(), room.floor.consecutive_bots),
        "lane": "floor",
    }));
    room_edges.push(serde_json::json!({
        "from": "chat:root", "to": "floor:controller", "kind": "has_floor"
    }));

    for p in &room.participants {
        let pid = format!("participant:{}", p.participant_id);
        room_nodes.push(serde_json::json!({
            "id": pid,
            "participant_id": p.participant_id,
            "seat": p.seat,
            "kind": "participant",
            "role": p.role,
            "label": format!("{} (seat #{})", p.display_name, p.seat),
            "subtitle": p.config_rev,
            "lane": "participants",
        }));
        room_edges.push(serde_json::json!({
            "from": "chat:root", "to": pid, "kind": "has_participant"
        }));
    }

    for (idx, m) in room.messages.iter().enumerate() {
        let mid = format!("msg:{}", m.message_id);
        room_nodes.push(serde_json::json!({
            "id": mid,
            "focus_id": m.message_id,
            "message_id": m.message_id,
            "author_id": m.author_id,
            "kind": "message",
            "label": format!("{}: {}", m.message_id.to_uppercase(), m.author_id),
            "subtitle": m.text,
            "seq": m.seq,
            "lane": "transcript",
        }));
        if idx == 0 {
            room_edges.push(serde_json::json!({
                "from": "transcript:index", "to": mid, "kind": "head"
            }));
        }
        if idx + 1 == room.messages.len() {
            room_edges.push(serde_json::json!({
                "from": "transcript:index", "to": mid, "kind": "tail"
            }));
        }
        if idx > 0 {
            let prev_mid = format!("msg:{}", room.messages[idx - 1].message_id);
            room_edges.push(serde_json::json!({
                "from": prev_mid, "to": mid, "kind": "next"
            }));
            room_edges.push(serde_json::json!({
                "from": mid, "to": prev_mid, "kind": "prev", "cyclic_nav": true
            }));
        }
        room_edges.push(serde_json::json!({
            "from": mid, "to": format!("participant:{}", m.author_id), "kind": "authored_by"
        }));
        for target in &m.mentioned_agents {
            room_edges.push(serde_json::json!({
                "from": mid, "to": format!("participant:{target}"), "kind": "mentions"
            }));
        }
    }

    for rid in &room.floor.request_queue {
        if let Some(r) = room.requests.get(rid) {
            let rn = format!("req:{}", r.request_id);
            room_nodes.push(serde_json::json!({
                "id": rn,
                "focus_id": r.request_id,
                "target_agent_id": r.target_agent_id,
                "origin_message_id": r.origin_message_id,
                "kind": "mention_request",
                "label": format!("Request · @{}", r.target_agent_id),
                "subtitle": format!("{:?} (from {})", r.state, r.origin_message_id),
                "lane": "floor",
            }));
            room_edges.push(serde_json::json!({
                "from": "floor:controller", "to": rn, "kind": "pending_request"
            }));
            room_edges.push(serde_json::json!({
                "from": rn, "to": format!("participant:{}", r.target_agent_id), "kind": "request_target"
            }));
            room_edges.push(serde_json::json!({
                "from": rn, "to": format!("msg:{}", r.origin_message_id), "kind": "request_origin"
            }));
        }
    }

    if let Some(round) = &room.active_round {
        let rnode = format!("round:{}", round.round_id);
        room_nodes.push(serde_json::json!({
            "id": rnode,
            "round_id": round.round_id,
            "threshold_tenths": round.threshold_tenths,
            "kind": "bid_round",
            "label": format!("BidRound · thr {}", round.threshold_tenths),
            "subtitle": format!("deadline {} ms", round.bid_deadline_ms),
            "lane": "floor",
        }));
        room_edges.push(serde_json::json!({
            "from": "floor:controller", "to": rnode, "kind": "active_round"
        }));
        for sid in &round.slot_ids {
            if let Some(slot) = room.active_slots.get(sid) {
                let snode = format!("slot:{}", slot.slot_id);
                let (status_lbl, raw_opt) = match &slot.state {
                    BidSlotState::Pending => ("pending".to_owned(), None),
                    BidSlotState::Pass { .. } => ("PASS".to_owned(), None),
                    BidSlotState::TimedOut => ("TIMED_OUT".to_owned(), None),
                    BidSlotState::Score { score_tenths, .. } => {
                        (format!("SCORE {score_tenths}"), Some(*score_tenths))
                    }
                };
                room_nodes.push(serde_json::json!({
                    "id": snode,
                    "slot_id": slot.slot_id,
                    "agent_id": slot.agent_id,
                    "seat": slot.seat,
                    "raw_score_tenths": raw_opt,
                    "kind": "bid_slot",
                    "label": format!("Slot · {}", slot.agent_id),
                    "subtitle": status_lbl,
                    "lane": "floor",
                }));
                room_edges.push(serde_json::json!({
                    "from": rnode, "to": snode, "kind": "has_slot"
                }));
                room_edges.push(serde_json::json!({
                    "from": snode, "to": format!("participant:{}", slot.agent_id), "kind": "slot_bidder"
                }));
            }
        }
    }

    if let Some(lease) = &room.active_lease {
        let lnode = format!("lease:{}", lease.lease_id);
        let holder_seat = room
            .participant(&lease.holder_agent_id)
            .map_or(1, |p| p.seat);
        room_nodes.push(serde_json::json!({
            "id": lnode,
            "focus_id": lease.lease_id,
            "holder_agent_id": lease.holder_agent_id,
            "holder_seat": holder_seat,
            "kind": "floor_lease",
            "label": format!("Lease · {}", lease.holder_agent_id),
            "subtitle": format!("jitter {} ms", lease.jitter_ms),
            "lane": "floor",
        }));
        room_edges.push(serde_json::json!({
            "from": "floor:controller", "to": lnode, "kind": "active_lease"
        }));
        room_edges.push(serde_json::json!({
            "from": lnode, "to": format!("participant:{}", lease.holder_agent_id), "kind": "lease_holder"
        }));
        if let LeaseGrantBasis::DirectRequest { request_id, .. } = &lease.basis {
            room_edges.push(serde_json::json!({
                "from": lnode, "to": format!("req:{request_id}"), "kind": "lease_request"
            }));
        }
        if let Some(inv) = &room.active_invocation {
            let inode = format!("inv:{}", inv.invocation_id);
            room_nodes.push(serde_json::json!({
                "id": inode,
                "focus_id": inv.invocation_id,
                "holder_agent_id": inv.holder_agent_id,
                "holder_seat": holder_seat,
                "kind": "invocation",
                "label": format!("Invocation · {}", inv.holder_agent_id),
                "subtitle": format!("deadline {} ms", inv.generation_deadline_ms),
                "lane": "floor",
            }));
            room_edges.push(serde_json::json!({
                "from": lnode, "to": inode, "kind": "active_invocation"
            }));
            room_edges.push(serde_json::json!({
                "from": inode, "to": format!("participant:{}", inv.holder_agent_id), "kind": "invocation_agent"
            }));
        }
    }

    (room_nodes, room_edges)
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "pre-Milestone-1 choreography projector tracked in baseline decomposition issue"
)]
fn build_step_choreography(
    universe: &ChatUniverse,
    worldline_id: &str,
    cut_index: usize,
    pre_room_opt: Option<&RoomSnapshot>,
    post_room: &RoomSnapshot,
    post_nodes: &[serde_json::Value],
    post_edges: &[serde_json::Value],
    decision: &crate::evidence::StepDecisionRecord,
    ledger: &crate::evidence::EvidenceLedger,
) -> serde_json::Value {
    use std::collections::BTreeSet;

    let mut created_node_ids = Vec::new();
    let mut modified_node_ids = Vec::new();
    let mut retired_nodes = Vec::new();
    let mut retired_edges = Vec::new();

    if let Some(pre_room) = pre_room_opt {
        let (pre_nodes, pre_edges) = extract_room_nodes_and_edges(pre_room);
        let pre_by_id: BTreeMap<String, serde_json::Value> = pre_nodes
            .into_iter()
            .filter_map(|n| {
                let id = n.get("id")?.as_str()?.to_owned();
                Some((id, n))
            })
            .collect();
        let post_by_id: BTreeMap<String, &serde_json::Value> = post_nodes
            .iter()
            .filter_map(|n| {
                n.get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| (s.to_owned(), n))
            })
            .collect();

        for (id, post_n) in &post_by_id {
            if let Some(pre_n) = pre_by_id.get(id) {
                if pre_n.get("label") != post_n.get("label")
                    || pre_n.get("subtitle") != post_n.get("subtitle")
                {
                    modified_node_ids.push(id.clone());
                }
            } else {
                created_node_ids.push(id.clone());
            }
        }
        let mut retired_id_set = BTreeSet::new();
        for (id, mut pre_n) in pre_by_id {
            if !post_by_id.contains_key(&id) {
                retired_id_set.insert(id);
                if let Some(obj) = pre_n.as_object_mut() {
                    obj.insert("retired".to_owned(), serde_json::Value::Bool(true));
                }
                retired_nodes.push(pre_n);
            }
        }
        let post_edge_keys: BTreeSet<(String, String, String)> = post_edges
            .iter()
            .filter_map(|e| {
                Some((
                    e.get("from")?.as_str()?.to_owned(),
                    e.get("to")?.as_str()?.to_owned(),
                    e.get("kind")?.as_str()?.to_owned(),
                ))
            })
            .collect();
        for mut pre_e in pre_edges {
            if let (Some(f), Some(t), Some(k)) = (
                pre_e.get("from").and_then(|v| v.as_str()),
                pre_e.get("to").and_then(|v| v.as_str()),
                pre_e.get("kind").and_then(|v| v.as_str()),
            ) {
                let key = (f.to_owned(), t.to_owned(), k.to_owned());
                if !post_edge_keys.contains(&key)
                    && (retired_id_set.contains(&key.0) || retired_id_set.contains(&key.1))
                {
                    if let Some(obj) = pre_e.as_object_mut() {
                        obj.insert("retired".to_owned(), serde_json::Value::Bool(true));
                    }
                    retired_edges.push(pre_e);
                }
            }
        }
    }

    // Map footprint resource labels (`node:floor:controller`, `atom:slot:...`) to graph node IDs.
    let map_res_to_node = |res: &str| -> Option<String> {
        let stripped = res
            .strip_prefix("W/W ")
            .or_else(|| res.strip_prefix("W/R "))
            .or_else(|| res.strip_prefix("R/W "))
            .unwrap_or(res);
        let label = stripped
            .strip_prefix("node:")
            .or_else(|| stripped.strip_prefix("atom:"))?;
        if label.starts_with("floor:")
            || label.starts_with("transcript:")
            || label.starts_with("chat:")
            || label.starts_with("participant:")
            || label.starts_with("msg:")
            || label.starts_with("req:")
            || label.starts_with("round:")
            || label.starts_with("slot:")
            || label.starts_with("lease:")
            || label.starts_with("inv:")
        {
            if label.starts_with("req:") && label.contains("->") {
                Some(label.split("->").next().unwrap_or(label).to_owned())
            } else {
                Some(label.to_owned())
            }
        } else {
            None
        }
    };

    let mut shared_read_nodes = BTreeSet::new();
    for cell in &decision.pairwise_independence {
        for sr in &cell.shared_reads {
            if let Some(nid) = map_res_to_node(sr) {
                shared_read_nodes.insert(nid);
            }
        }
    }

    let mut candidate_write_targets = Vec::new();
    for cand in &decision.candidate_outcomes {
        let mut writes = BTreeSet::new();
        for w in &cand.declared_writes {
            if let Some(nid) = map_res_to_node(w) {
                writes.insert(nid);
            }
        }
        if let Some(sid) = &cand.slot_id {
            writes.insert(format!("slot:{sid}"));
        }
        candidate_write_targets.push(serde_json::json!({
            "candidate_id": cand.candidate_id,
            "actor_id": cand.actor_id,
            "label": cand.label,
            "outcome": match &cand.disposition {
                CandidateDisposition::Accepted { .. } => "accepted",
                CandidateDisposition::RefusedPreTick { .. } => "refused_pre_tick",
                CandidateDisposition::DisplacedByConflict { .. } => "displaced_by_conflict",
            },
            "write_node_ids": writes.into_iter().collect::<Vec<_>>(),
        }));
    }

    // Determine event class, suggested Cinematic duration (§2), arbitration/interruption/refusal cards,
    // recommended inspector (§6), and deterministic explanation (§6)!
    let branch_origin = universe
        .branches
        .get(worldline_id)
        .and_then(|b| b.fork_origin.as_ref());
    let is_first_diverged_child_step =
        branch_origin.is_some_and(|fo| cut_index == fo.parent_cut_index.saturating_add(2));

    let tag = decision.milestone_tag.as_str();
    let had_pre_work =
        pre_room_opt.is_some_and(|pr| pr.active_lease.is_some() || pr.active_round.is_some());

    let (event_class, suggested_duration_ms): (&str, u64) = if cut_index == 0 {
        ("genesis", 400)
    } else if decision.is_branch_activation || is_first_diverged_child_step {
        ("worldline_divergence", 3_000)
    } else if !decision.room_mutated {
        ("stale_completion_refusal", 3_000)
    } else if tag == "human_interrupt" || (tag == "human_post" && had_pre_work) {
        ("human_interruption", 2_500)
    } else if tag == "bids_recorded" {
        ("concurrent_bid_commit", 2_500)
    } else if tag == "round_resolved_winner" || tag == "round_resolved_idle" {
        ("bid_resolution", 3_000)
    } else if tag == "bid_round_opened" || tag == "direct_request_granted" {
        ("round_creation", 1_200)
    } else if tag == "human_post" || tag == "bot_reply_published" {
        ("message_append", 800)
    } else {
        ("routine_transition", 400)
    };

    // Build §4 Floor Arbitration evidence card when a round resolved at this cut.
    let arbitration_card = ledger
        .award_decisions
        .values()
        .find(|aw| aw.cut_id == decision.cut_id)
        .and_then(|aw| match &aw.basis {
            AwardBasisRecord::ResolvedRound {
                round_id,
                threshold_tenths,
                consecutive_bots,
                recent_two_authors,
                slot_outcomes,
            } => {
                let start = post_room.messages.len().saturating_sub(2);
                let recency_msgs: Vec<String> = post_room
                    .messages
                    .get(start..)
                    .unwrap_or(&[])
                    .iter()
                    .map(|m| m.message_id.clone())
                    .collect();
                let recency_edges: Vec<serde_json::Value> = post_room
                    .messages
                    .get(start..)
                    .unwrap_or(&[])
                    .iter()
                    .map(|m| {
                        serde_json::json!({
                            "from": format!("msg:{}", m.message_id),
                            "to": format!("participant:{}", m.author_id),
                            "author_id": m.author_id,
                            "message_id": m.message_id,
                        })
                    })
                    .collect();
                let rows: Vec<serde_json::Value> = slot_outcomes
                    .iter()
                    .map(|s| {
                        let result_label = if s.won {
                            "Winner"
                        } else if s.status == "pass" {
                            "Abstained"
                        } else if s.status == "timed_out" {
                            "Timed out"
                        } else if !s.qualified {
                            "Below threshold"
                        } else {
                            "Outscored / tiebreak"
                        };
                        serde_json::json!({
                            "slot_id": s.slot_id,
                            "slot_node_id": format!("slot:{}", s.slot_id),
                            "participant_node_id": format!("participant:{}", s.agent_id),
                            "agent_id": s.agent_id,
                            "seat": s.seat,
                            "status": s.status,
                            "raw_score_tenths": s.raw_score_tenths,
                            "recency_penalized": s.recency_penalized,
                            "penalty_tenths": s.penalty_tenths,
                            "adjusted_score_tenths": s.adjusted_score_tenths,
                            "threshold_tenths": threshold_tenths,
                            "qualified": s.qualified,
                            "won": s.won,
                            "result_label": result_label,
                        })
                    })
                    .collect();
                Some(serde_json::json!({
                    "award_decision_id": aw.award_decision_id,
                    "granted_lease_id": aw.granted_lease_id,
                    "winner_agent_id": aw.winner_agent_id,
                    "round_id": round_id,
                    "threshold_tenths": threshold_tenths,
                    "consecutive_bots": consecutive_bots,
                    "recent_two_authors": recent_two_authors,
                    "recency_message_ids": recency_msgs,
                    "recency_authorship_edges": recency_edges,
                    "rows": rows,
                }))
            }
            AwardBasisRecord::DirectRequest { .. } => None,
        });

    // Build §5 Part A Interruption card when human post interrupted active work.
    let interruption_card = if event_class == "human_interruption" {
        let pre_r = pre_room_opt;
        let epoch_before = pre_r.map_or(0, |r| r.floor.epoch);
        let revoked_lease = pre_r
            .and_then(|r| r.active_lease.as_ref())
            .map(|l| (l.lease_id.clone(), l.holder_agent_id.clone()));
        let revoked_inv = pre_r
            .and_then(|r| r.active_invocation.as_ref())
            .map(|i| i.invocation_id.clone());
        let revoked_round = pre_r
            .and_then(|r| r.active_round.as_ref())
            .map(|rd| rd.round_id.clone());
        let latest_msg = post_room.messages.last().map(|m| m.message_id.clone());
        let new_reqs: Vec<String> = created_node_ids
            .iter()
            .filter(|id| id.starts_with("req:"))
            .cloned()
            .collect();
        Some(serde_json::json!({
            "epoch_before": U64Str(epoch_before),
            "epoch_after": U64Str(post_room.floor.epoch),
            "interrupting_message_id": latest_msg,
            "revoked_lease_id": revoked_lease.as_ref().map(|t| t.0.clone()),
            "revoked_holder_agent_id": revoked_lease.as_ref().map(|t| t.1.clone()),
            "revoked_invocation_id": revoked_inv,
            "revoked_round_id": revoked_round,
            "created_request_node_ids": new_reqs,
        }))
    } else {
        None
    };

    // Build §5 Part B Refusal card when a submission was refused pre-tick.
    let refusal_card = decision
        .candidate_outcomes
        .iter()
        .find_map(|c| match &c.disposition {
            CandidateDisposition::RefusedPreTick { code, detail } => {
                let expected_ep = c
                    .invocation_id
                    .as_ref()
                    .and_then(|id| ledger.invocations.get(id))
                    .map(|inv| inv.expected_epoch);
                Some(serde_json::json!({
                    "candidate_id": c.candidate_id,
                    "actor_id": c.actor_id,
                    "kind": c.kind,
                    "code": code,
                    "detail": detail,
                    "invocation_id": c.invocation_id,
                    "attempted_text": c.attempted_text,
                    "expected_epoch": expected_ep,
                    "actual_epoch": U64Str(post_room.floor.epoch),
                    "echo_tick": decision.echo_tick_after,
                    "state_root_hex": decision.post_root_hex,
                    "room_unchanged": !decision.room_mutated,
                    "hold_headline": if !decision.room_mutated {
                        "The history advanced. The room didn't change."
                    } else {
                        "Refused at admission boundary."
                    },
                }))
            }
            _ => None,
        });

    // Build §6 Recommended Inspector view & focus target.
    let recommended_inspector = match event_class {
        "concurrent_bid_commit" => serde_json::json!({
            "tab": "footprints",
            "focus_id": serde_json::Value::Null,
            "subview": "matrix",
        }),
        "bid_resolution" => {
            let focus = arbitration_card
                .as_ref()
                .and_then(|a| {
                    a.get("granted_lease_id")
                        .and_then(|v| v.as_str())
                        .or_else(|| a.get("award_decision_id").and_then(|v| v.as_str()))
                })
                .map(ToOwned::to_owned);
            serde_json::json!({
                "tab": "provenance",
                "focus_id": focus,
                "subview": "score_breakdown",
            })
        }
        "human_interruption" => {
            let focus = interruption_card
                .as_ref()
                .and_then(|ic| {
                    ic.get("revoked_invocation_id")
                        .and_then(|v| v.as_str())
                        .or_else(|| ic.get("revoked_lease_id").and_then(|v| v.as_str()))
                        .or_else(|| ic.get("interrupting_message_id").and_then(|v| v.as_str()))
                })
                .map(ToOwned::to_owned);
            serde_json::json!({
                "tab": "provenance",
                "focus_id": focus,
                "subview": "revoked_authority",
            })
        }
        "stale_completion_refusal" => {
            let focus = refusal_card
                .as_ref()
                .and_then(|rc| rc.get("candidate_id").and_then(|v| v.as_str()))
                .map(ToOwned::to_owned);
            serde_json::json!({
                "tab": "provenance",
                "focus_id": focus,
                "subview": "admission_evidence",
            })
        }
        "worldline_divergence" => {
            let left =
                branch_origin.map_or_else(|| "w0".to_owned(), |fo| fo.parent_worldline_id.clone());
            serde_json::json!({
                "tab": "compare",
                "focus_id": serde_json::Value::Null,
                "compare_left": left,
                "compare_right": worldline_id,
                "subview": "branch_comparison",
            })
        }
        _ => {
            let focus = if let Some(inv) = &post_room.active_invocation {
                Some(inv.invocation_id.clone())
            } else if let Some(lease) = &post_room.active_lease {
                Some(lease.lease_id.clone())
            } else {
                post_room.messages.last().map(|m| m.message_id.clone())
            };
            serde_json::json!({
                "tab": "provenance",
                "focus_id": focus,
                "subview": "default",
            })
        }
    };

    // Build §6 Deterministic Explanation (zero LLM, 100% structured evidence).
    let deterministic_explanation = build_deterministic_explanation(
        event_class,
        decision,
        post_room,
        arbitration_card.as_ref(),
        interruption_card.as_ref(),
        refusal_card.as_ref(),
    );

    // Build §1 Follow Activity Camera focal node IDs.
    let mut focal_set = BTreeSet::new();
    for id in &created_node_ids {
        focal_set.insert(id.clone());
    }
    for id in &modified_node_ids {
        focal_set.insert(id.clone());
    }
    for rn in &retired_nodes {
        if let Some(id) = rn.get("id").and_then(|v| v.as_str()) {
            focal_set.insert(id.to_owned());
        }
    }
    for sr in &shared_read_nodes {
        focal_set.insert(sr.clone());
    }
    if let Some(round) = &post_room.active_round {
        focal_set.insert(format!("round:{}", round.round_id));
        for sid in &round.slot_ids {
            focal_set.insert(format!("slot:{sid}"));
        }
    }
    if let Some(lease) = &post_room.active_lease {
        focal_set.insert(format!("lease:{}", lease.lease_id));
        focal_set.insert(format!("participant:{}", lease.holder_agent_id));
    }
    if let Some(inv) = &post_room.active_invocation {
        focal_set.insert(format!("inv:{}", inv.invocation_id));
    }
    if let Some(arb) = &arbitration_card
        && let Some(arr) = arb.get("recency_message_ids").and_then(|v| v.as_array())
    {
        for m in arr {
            if let Some(mid) = m.as_str() {
                focal_set.insert(format!("msg:{mid}"));
            }
        }
    }
    if focal_set.is_empty() {
        focal_set.insert("chat:root".to_owned());
        focal_set.insert("floor:controller".to_owned());
        focal_set.insert("transcript:index".to_owned());
    }

    serde_json::json!({
        "event_class": event_class,
        "suggested_duration_ms": suggested_duration_ms,
        "created_node_ids": created_node_ids,
        "modified_node_ids": modified_node_ids,
        "retired_nodes": retired_nodes,
        "retired_edges": retired_edges,
        "shared_read_node_ids": shared_read_nodes.into_iter().collect::<Vec<_>>(),
        "candidate_write_targets": candidate_write_targets,
        "arbitration_card": arbitration_card,
        "interruption_card": interruption_card,
        "refusal_card": refusal_card,
        "recommended_inspector": recommended_inspector,
        "deterministic_explanation": deterministic_explanation,
        "focal_node_ids": focal_set.into_iter().collect::<Vec<_>>(),
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 inspector projection tracked in baseline decomposition issue"
)]
fn build_deterministic_explanation(
    event_class: &str,
    decision: &crate::evidence::StepDecisionRecord,
    post_room: &RoomSnapshot,
    arbitration_card: Option<&serde_json::Value>,
    interruption_card: Option<&serde_json::Value>,
    refusal_card: Option<&serde_json::Value>,
) -> serde_json::Value {
    match event_class {
        "concurrent_bid_commit" => {
            let applied_count = decision
                .candidate_outcomes
                .iter()
                .filter(|c| matches!(c.disposition, CandidateDisposition::Accepted { .. }))
                .count();
            let conflict_count = decision
                .pairwise_independence
                .iter()
                .filter(|p| !p.independent)
                .count();
            let headline = if conflict_count > 0 {
                format!(
                    "Committed {applied_count} disjoint bid(s); displaced {conflict_count} conflicting slot write(s)"
                )
            } else {
                format!(
                    "Committed {applied_count} parallel agent bids in a single Echo transaction"
                )
            };
            let detail = if conflict_count > 0 {
                "Bidders shared read-only access to Floor and BidRound, while two submissions contended for the same BidSlot attachment. Earliest ingress ordinal won; the conflicting write was displaced."
                    .to_owned()
            } else {
                "Every bidder read Floor and BidRound (R/R shared reads) and mutated only its own preallocated BidSlot attachment (disjoint writes), proving pairwise footprint independence."
                    .to_owned()
            };
            serde_json::json!({
                "headline": headline,
                "detail": detail,
                "hold_callout": serde_json::Value::Null,
            })
        }
        "bid_resolution" => {
            if let Some(arb) = arbitration_card {
                let thr = arb
                    .get("threshold_tenths")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(70);
                let bots = arb
                    .get("consecutive_bots")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0);
                let winner = arb
                    .get("winner_agent_id")
                    .and_then(serde_json::Value::as_str);
                let rows = arb
                    .get("rows")
                    .and_then(serde_json::Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let breakdown: Vec<String> = rows
                    .iter()
                    .map(|r| {
                        let ag = r.get("agent_id").and_then(|v| v.as_str()).unwrap_or("?");
                        let st = r.get("status").and_then(|v| v.as_str()).unwrap_or("?");
                        if st == "score" {
                            let raw = r
                                .get("raw_score_tenths")
                                .and_then(serde_json::Value::as_u64)
                                .unwrap_or(0);
                            let pen = r
                                .get("penalty_tenths")
                                .and_then(serde_json::Value::as_u64)
                                .unwrap_or(0);
                            let adj = r
                                .get("adjusted_score_tenths")
                                .and_then(serde_json::Value::as_u64)
                                .unwrap_or(0);
                            let res = r.get("result_label").and_then(|v| v.as_str()).unwrap_or("");
                            if pen > 0 {
                                format!("{ag}: raw {raw} − {pen} recency = {adj} ({res})")
                            } else {
                                format!("{ag}: raw {raw} − 0 = {adj} ({res})")
                            }
                        } else {
                            format!("{ag}: {}", st.to_uppercase())
                        }
                    })
                    .collect();
                let headline = match winner {
                    Some(w) => {
                        format!("{w} won the floor lease (threshold {thr}, bot chain {bots}/3)")
                    }
                    None => format!("No bidder cleared threshold {thr}; room returned to Idle"),
                };
                serde_json::json!({
                    "headline": headline,
                    "detail": breakdown.join(" · "),
                    "hold_callout": serde_json::Value::Null,
                })
            } else {
                serde_json::json!({
                    "headline": decision.summary,
                    "detail": "Resolved completed bid round from structured slot atoms.",
                    "hold_callout": serde_json::Value::Null,
                })
            }
        }
        "human_interruption" => {
            let ep_b = interruption_card
                .and_then(|c| c.get("epoch_before"))
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            let ep_a = interruption_card
                .and_then(|c| c.get("epoch_after"))
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            let holder = interruption_card
                .and_then(|c| c.get("revoked_holder_agent_id"))
                .and_then(|v| v.as_str())
                .unwrap_or("active work");
            serde_json::json!({
                "headline": format!("Human Rank 1 post interrupted {holder} (epoch {ep_b} → {ep_a})"),
                "detail": format!(
                    "{}. Active lease and invocation were revoked from live WARP room state while their causal records remain preserved in the evidence ledger.",
                    decision.summary
                ),
                "hold_callout": serde_json::Value::Null,
            })
        }
        "stale_completion_refusal" => {
            let detail = refusal_card
                .and_then(|c| c.get("detail"))
                .and_then(|v| v.as_str())
                .unwrap_or(&decision.summary);
            serde_json::json!({
                "headline": "The history advanced. The room didn't change.",
                "detail": format!(
                    "{detail}. Filtered before engine ingress: Experiment cut advanced to {}, while Echo tick stayed {} and state_root stayed {}.",
                    decision.cut_id,
                    decision.echo_tick_after,
                    &decision.post_root_hex[..14]
                ),
                "hold_callout": "The history advanced. The room didn't change.",
            })
        }
        "worldline_divergence" => serde_json::json!({
            "headline": format!("Counterfactual branch active at {}", decision.cut_id),
            "detail": format!(
                "{}. Parent worldline history remains immutable; inherited in-flight work was explicitly rebound under child worldline IDs.",
                decision.summary
            ),
            "hold_callout": serde_json::Value::Null,
        }),
        _ => serde_json::json!({
            "headline": decision.summary,
            "detail": format!(
                "Cut {} at {} ms · Floor phase '{}' (epoch {}, consecutive bots {}/3).",
                decision.cut_id,
                decision.logical_time_ms,
                post_room.floor.phase.as_str(),
                post_room.floor.epoch,
                post_room.floor.consecutive_bots
            ),
            "hold_callout": serde_json::Value::Null,
        }),
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 inspector projection tracked in baseline decomposition issue"
)]
fn build_causal_evidence_dag(
    room: &RoomSnapshot,
    ledger: &crate::evidence::EvidenceLedger,
    universe: &ChatUniverse,
    worldline_id: &str,
    cut_index: usize,
) -> serde_json::Value {
    use std::collections::{BTreeSet, VecDeque};

    let mut nodes: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut edge_set: BTreeSet<(String, String, String)> = BTreeSet::new();

    // 1. Every published message in the room at this cut.
    for m in &room.messages {
        let mid = format!("msg:{}", m.message_id);
        nodes.insert(
            mid.clone(),
            serde_json::json!({
                "id": mid,
                "focus_id": m.message_id,
                "kind": "message",
                "depth": 0,
                "label": format!("{} ({})", m.message_id.to_uppercase(), m.author_id),
                "subtitle": m.text,
            }),
        );
        if let MessageOrigin::Agent { invocation_id, .. } = &m.origin {
            edge_set.insert((
                mid,
                format!("inv:{invocation_id}"),
                "produced_by".to_owned(),
            ));
        }
    }

    // 2. Every ObservationRecord in `ledger.observations` (both Bid and Generation, live or retired!).
    for (obs_id, obs) in &ledger.observations {
        let onode = format!("obs:{obs_id}");
        let is_gen = matches!(obs.purpose, crate::evidence::ObservationPurpose::Generation);
        nodes.insert(
            onode.clone(),
            serde_json::json!({
                "id": onode,
                "focus_id": obs_id,
                "kind": if is_gen { "observation_gen" } else { "observation_bid" },
                "depth": 0,
                "label": if is_gen {
                    format!("GenObs · {} ({}m)", obs.agent_id, obs.selected_message_ids.len())
                } else {
                    format!("BidObs · {} ({}m)", obs.agent_id, obs.selected_message_ids.len())
                },
                "subtitle": format!("{} · {}", obs.source_cut_id, &obs.content_digest[..10]),
            }),
        );
        for sm in &obs.selected_message_ids {
            edge_set.insert((
                onode.clone(),
                format!("msg:{sm}"),
                "selected_msg".to_owned(),
            ));
        }
        if let Some(pinned) = &obs.pinned_origin_message_id {
            edge_set.insert((onode, format!("msg:{pinned}"), "pinned_origin".to_owned()));
        }
    }

    // 3. Every MentionRequest in `ledger.requests` (pending, assigned, suspended, fulfilled, canceled!).
    for (req_id, req) in &ledger.requests {
        let rqnode = format!("reqev:{req_id}");
        nodes.insert(
            rqnode.clone(),
            serde_json::json!({
                "id": rqnode,
                "focus_id": req_id,
                "kind": "mention_request",
                "depth": 0,
                "label": format!("Request · @{} ({})", req.target_agent_id, req.status),
                "subtitle": format!("from {}", req.origin_message_id),
            }),
        );
        edge_set.insert((
            rqnode.clone(),
            format!("msg:{}", req.origin_message_id),
            "originated_by".to_owned(),
        ));
        if let Some(parent_req) = &req.reissued_from_request_id {
            edge_set.insert((
                rqnode,
                format!("reqev:{parent_req}"),
                "reissued_from".to_owned(),
            ));
        }
    }

    // 4. Every AwardDecisionRecord in `ledger.award_decisions` (whether won or idle!).
    for (aid, award) in &ledger.award_decisions {
        let anode = format!("award:{aid}");
        nodes.insert(
            anode.clone(),
            serde_json::json!({
                "id": anode,
                "focus_id": aid,
                "kind": "award_decision",
                "depth": 0,
                "label": format!("Award · {}", award.winner_agent_id.as_deref().unwrap_or("idle")),
                "subtitle": format!("{} · ep={}", award.cut_id, award.epoch),
            }),
        );
        match &award.basis {
            AwardBasisRecord::ResolvedRound { slot_outcomes, .. } => {
                for slot in slot_outcomes {
                    let bnode = format!("bidoutcome:{}", slot.slot_id);
                    nodes.insert(
                        bnode.clone(),
                        serde_json::json!({
                            "id": bnode,
                            "focus_id": aid,
                            "kind": "bid_outcome",
                            "depth": 0,
                            "label": format!("Bid · {} ({})", slot.agent_id, slot.status),
                            "subtitle": format!("adj={:?} won={}", slot.adjusted_score_tenths, slot.won),
                        }),
                    );
                    edge_set.insert((anode.clone(), bnode.clone(), "evaluated_bid".to_owned()));
                    edge_set.insert((
                        bnode,
                        format!("obs:{}", slot.bid_observation_id),
                        "based_on".to_owned(),
                    ));
                }
            }
            AwardBasisRecord::DirectRequest { request_id, .. } => {
                edge_set.insert((
                    anode,
                    format!("reqev:{request_id}"),
                    "direct_request".to_owned(),
                ));
            }
        }
    }

    // 5. Any currently open `BidRound` and its `BidSlot`s (before resolution produces an AwardDecision).
    if let Some(round) = &room.active_round {
        let rnode = format!("activeround:{}", round.round_id);
        nodes.insert(
            rnode.clone(),
            serde_json::json!({
                "id": rnode,
                "focus_id": round.round_id,
                "kind": "bid_round",
                "depth": 0,
                "label": format!("Open Round · thr {}", round.threshold_tenths),
                "subtitle": format!("{} · ep={}", round.round_id, round.epoch),
            }),
        );
        for sid in &round.slot_ids {
            if let Some(slot) = room.active_slots.get(sid) {
                let snode = format!("activeslot:{}", slot.slot_id);
                let st_lbl = match &slot.state {
                    BidSlotState::Pending => "pending".to_owned(),
                    BidSlotState::Pass { .. } => "PASS".to_owned(),
                    BidSlotState::TimedOut => "TIMED_OUT".to_owned(),
                    BidSlotState::Score { score_tenths, .. } => format!("SCORE {score_tenths}"),
                };
                nodes.insert(
                    snode.clone(),
                    serde_json::json!({
                        "id": snode,
                        "focus_id": slot.bid_observation_id,
                        "kind": "bid_slot",
                        "depth": 0,
                        "label": format!("Slot · {}", slot.agent_id),
                        "subtitle": st_lbl,
                    }),
                );
                edge_set.insert((rnode.clone(), snode.clone(), "has_slot".to_owned()));
                edge_set.insert((
                    snode,
                    format!("obs:{}", slot.bid_observation_id),
                    "based_on".to_owned(),
                ));
            }
        }
    }

    // 6. Every FloorLease in `ledger.leases` (live, fulfilled, canceled, expired, retired_on_fork!).
    for (lid, lease) in &ledger.leases {
        let lnode = format!("lease:{lid}");
        nodes.insert(
            lnode.clone(),
            serde_json::json!({
                "id": lnode,
                "focus_id": lid,
                "kind": "floor_lease",
                "status": lease.status,
                "depth": 0,
                "label": format!("Lease · {}", lease.holder_agent_id),
                "subtitle": format!("{} · ep={}", lease.status, lease.epoch),
            }),
        );
        edge_set.insert((
            lnode.clone(),
            format!("award:{}", lease.award_decision_id),
            "awarded_by".to_owned(),
        ));
        if let Some(parent_lid) = &lease.reissued_from_lease_id {
            edge_set.insert((
                lnode.clone(),
                format!("lease:{parent_lid}"),
                "reissued_from".to_owned(),
            ));
        }
        if lease.invocation_id.is_none()
            && let Some(ended_msg) = &lease.ended_by_message_id
        {
            edge_set.insert((
                lnode,
                format!("msg:{ended_msg}"),
                "revoked_by_human".to_owned(),
            ));
        }
    }

    // 7. Every GenerationInvocation in `ledger.invocations` (outstanding, published, canceled, expired, retired_on_fork!).
    for (inv_id, inv) in &ledger.invocations {
        let inode = format!("inv:{inv_id}");
        nodes.insert(
            inode.clone(),
            serde_json::json!({
                "id": inode,
                "focus_id": inv_id,
                "kind": "invocation",
                "status": inv.status,
                "depth": 0,
                "label": format!("Invocation · {}", inv.holder_agent_id),
                "subtitle": format!("{} · ep={}", inv.status, inv.expected_epoch),
            }),
        );
        edge_set.insert((
            inode.clone(),
            format!("obs:{}", inv.generation_observation_id),
            "observed".to_owned(),
        ));
        edge_set.insert((
            inode.clone(),
            format!("lease:{}", inv.lease_id),
            "authorized_by".to_owned(),
        ));
        if let Some(parent_inv) = &inv.reissued_from_invocation_id {
            edge_set.insert((
                inode.clone(),
                format!("inv:{parent_inv}"),
                "reissued_from".to_owned(),
            ));
        }
        if let Some(ended_msg) = &inv.ended_by_message_id {
            edge_set.insert((
                inode,
                format!("msg:{ended_msg}"),
                "revoked_by_human".to_owned(),
            ));
        }
    }

    // 8. Every refused or displaced external/timer candidate up through `cut_index`.
    let mut refusal_total = 0usize;
    if let Some(branch) = universe.branches.get(worldline_id) {
        for cp in branch.cuts.get(..=cut_index).unwrap_or(&[]) {
            for cand in &cp.decision.candidate_outcomes {
                if !matches!(cand.disposition, CandidateDisposition::Accepted { .. }) {
                    refusal_total = refusal_total.saturating_add(1);
                    let rcid = format!("refused:{}:{}", cp.decision.cut_id, cand.candidate_id);
                    let tag = match &cand.disposition {
                        CandidateDisposition::RefusedPreTick { code, .. } => format!("{code:?}"),
                        CandidateDisposition::DisplacedByConflict { .. } => "DISPLACED".to_owned(),
                        CandidateDisposition::Accepted { .. } => "ACCEPTED".to_owned(),
                    };
                    nodes.insert(
                        rcid.clone(),
                        serde_json::json!({
                            "id": rcid,
                            "focus_id": cand.candidate_id,
                            "kind": "refused_completion",
                            "depth": 0,
                            "label": format!("{} · {}", tag, cand.actor_id.as_deref().unwrap_or(&cand.kind)),
                            "subtitle": cand.attempted_text.as_deref().unwrap_or(&cand.label),
                        }),
                    );
                    if let Some(inv_id) = &cand.invocation_id {
                        edge_set.insert((
                            rcid.clone(),
                            format!("inv:{inv_id}"),
                            "attempted_invocation".to_owned(),
                        ));
                        if let Some(ended_msg) = ledger
                            .invocations
                            .get(inv_id)
                            .and_then(|i| i.ended_by_message_id.as_ref())
                        {
                            edge_set.insert((
                                rcid.clone(),
                                format!("msg:{ended_msg}"),
                                "superseded_by_human".to_owned(),
                            ));
                        }
                    }
                    if let Some(slot_id) = &cand.slot_id {
                        let target_slot = if nodes.contains_key(&format!("activeslot:{slot_id}")) {
                            format!("activeslot:{slot_id}")
                        } else {
                            format!("bidoutcome:{slot_id}")
                        };
                        edge_set.insert((rcid.clone(), target_slot, "targeted_slot".to_owned()));
                    }
                    if let CandidateDisposition::DisplacedByConflict {
                        winner_submission_id: Some(wsub),
                        ..
                    } = &cand.disposition
                    {
                        for m in &room.messages {
                            if let MessageOrigin::Human { submission_id } = &m.origin
                                && submission_id == wsub
                            {
                                edge_set.insert((
                                    rcid.clone(),
                                    format!("msg:{}", m.message_id),
                                    "displaced_by".to_owned(),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    // Filter edges to existing nodes, run Kahn topological sort to verify strict acyclicity,
    // and assign longest-path `depth` so every directed provenance edge flows strictly left-to-right!
    let valid_edges: Vec<(String, String, String)> = edge_set
        .into_iter()
        .filter(|(f, t, _)| f != t && nodes.contains_key(f) && nodes.contains_key(t))
        .collect();

    let mut in_deg: BTreeMap<String, usize> = nodes.keys().map(|k| (k.clone(), 0)).collect();
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (f, t, _) in &valid_edges {
        adj.entry(f.clone()).or_default().push(t.clone());
        if let Some(d) = in_deg.get_mut(t) {
            *d = d.saturating_add(1);
        }
    }

    let mut depths: BTreeMap<String, usize> = nodes.keys().map(|k| (k.clone(), 0)).collect();
    let mut queue: VecDeque<String> = in_deg
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(k, _)| k.clone())
        .collect();
    let mut visited = 0usize;

    while let Some(u) = queue.pop_front() {
        visited = visited.saturating_add(1);
        let d_u = depths.get(&u).copied().unwrap_or(0);
        if let Some(neighbors) = adj.get(&u) {
            for v in neighbors {
                let entry = depths.entry(v.clone()).or_insert(0);
                if d_u + 1 > *entry {
                    *entry = d_u + 1;
                }
                if let Some(deg) = in_deg.get_mut(v) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(v.clone());
                    }
                }
            }
        }
    }

    let acyclic_verified = visited == nodes.len();
    for (id, node_val) in &mut nodes {
        let d = depths.get(id).copied().unwrap_or(0);
        if let Some(obj) = node_val.as_object_mut() {
            obj.insert("depth".to_owned(), serde_json::json!(d));
        }
    }

    // Verify Evidence Completeness Contract: every in-scope ledger record is represented!
    let mut unaccounted = Vec::new();
    for oid in ledger.observations.keys() {
        if !nodes.contains_key(&format!("obs:{oid}")) {
            unaccounted.push(format!("obs:{oid}"));
        }
    }
    for aid in ledger.award_decisions.keys() {
        if !nodes.contains_key(&format!("award:{aid}")) {
            unaccounted.push(format!("award:{aid}"));
        }
    }
    for lid in ledger.leases.keys() {
        if !nodes.contains_key(&format!("lease:{lid}")) {
            unaccounted.push(format!("lease:{lid}"));
        }
    }
    for iid in ledger.invocations.keys() {
        if !nodes.contains_key(&format!("inv:{iid}")) {
            unaccounted.push(format!("inv:{iid}"));
        }
    }
    for rid in ledger.requests.keys() {
        if !nodes.contains_key(&format!("reqev:{rid}")) {
            unaccounted.push(format!("reqev:{rid}"));
        }
    }
    for m in &room.messages {
        if !nodes.contains_key(&format!("msg:{}", m.message_id)) {
            unaccounted.push(format!("msg:{}", m.message_id));
        }
    }

    let dag_obs_count = nodes.keys().filter(|k| k.starts_with("obs:")).count();
    let dag_award_count = nodes.keys().filter(|k| k.starts_with("award:")).count();
    let dag_lease_count = nodes.keys().filter(|k| k.starts_with("lease:")).count();
    let dag_inv_count = nodes.keys().filter(|k| k.starts_with("inv:")).count();
    let dag_req_count = nodes.keys().filter(|k| k.starts_with("reqev:")).count();
    let dag_msg_count = nodes.keys().filter(|k| k.starts_with("msg:")).count();
    let dag_refusal_count = nodes.keys().filter(|k| k.starts_with("refused:")).count();

    let edges_json: Vec<serde_json::Value> = valid_edges
        .into_iter()
        .map(|(f, t, k)| serde_json::json!({ "from": f, "to": t, "kind": k }))
        .collect();

    serde_json::json!({
        "cyclic": false,
        "nodes": nodes.into_values().collect::<Vec<_>>(),
        "edges": edges_json,
        "contract": {
            "projection": "causal_evidence_dag/v1",
            "acyclic_verified": acyclic_verified,
            "complete_coverage_verified": unaccounted.is_empty() && dag_refusal_count == refusal_total,
            "ledger_counts": {
                "observations": ledger.observations.len(),
                "awards": ledger.award_decisions.len(),
                "leases": ledger.leases.len(),
                "invocations": ledger.invocations.len(),
                "requests": ledger.requests.len(),
                "messages": room.messages.len(),
                "refusals": refusal_total,
            },
            "dag_counts": {
                "observations": dag_obs_count,
                "awards": dag_award_count,
                "leases": dag_lease_count,
                "invocations": dag_inv_count,
                "requests": dag_req_count,
                "messages": dag_msg_count,
                "refusals": dag_refusal_count,
            },
            "unaccounted_entities": unaccounted,
        },
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 inspector projection tracked in baseline decomposition issue"
)]
fn build_history_dag(universe: &ChatUniverse) -> serde_json::Value {
    use std::collections::BTreeSet;

    // Order swimlanes in fork-tree DFS order so nested child branches sit directly beneath their parent branch!
    let mut children_by_parent: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
    let mut roots = Vec::new();
    let mut fork_point_cut_ids = BTreeSet::new();

    for (wl_id, branch) in &universe.branches {
        if let Some(fo) = &branch.fork_origin {
            fork_point_cut_ids.insert(format!(
                "{}@c{}",
                fo.parent_worldline_id, fo.parent_cut_index
            ));
            children_by_parent
                .entry(fo.parent_worldline_id.clone())
                .or_default()
                .push((fo.parent_cut_index, wl_id.clone()));
        } else {
            roots.push(wl_id.clone());
        }
    }
    for kids in children_by_parent.values_mut() {
        kids.sort();
    }
    roots.sort();

    let mut ordered_wls = Vec::with_capacity(universe.branches.len());
    fn visit_dfs(
        wl: &str,
        children_map: &BTreeMap<String, Vec<(usize, String)>>,
        out: &mut Vec<String>,
    ) {
        out.push(wl.to_owned());
        if let Some(kids) = children_map.get(wl) {
            for (_, child_wl) in kids {
                visit_dfs(child_wl, children_map, out);
            }
        }
    }
    for r in &roots {
        visit_dfs(r, &children_by_parent, &mut ordered_wls);
    }
    for wl_id in universe.branches.keys() {
        if !ordered_wls.contains(wl_id) {
            ordered_wls.push(wl_id.clone());
        }
    }

    let lane_row_by_wl: BTreeMap<String, usize> = ordered_wls
        .iter()
        .enumerate()
        .map(|(idx, wl)| (wl.clone(), idx))
        .collect();

    let lanes_json: Vec<serde_json::Value> = ordered_wls
        .iter()
        .filter_map(|wl_id| {
            let b = universe.branches.get(wl_id)?;
            Some(serde_json::json!({
                "worldline_id": b.worldline_id,
                "label": b.label,
                "lane_row": lane_row_by_wl[wl_id],
                "fork_origin": b.fork_origin,
                "base_cut_index": b.base_cut_index,
                "tip_cut_index": universe.visible_tip_cut_index(b),
                "is_active_worldline": universe.cursor.0 == *wl_id,
            }))
        })
        .collect();

    let mut nodes: Vec<serde_json::Value> = Vec::new();
    let mut edges = Vec::new();

    for wl_id in &ordered_wls {
        let Some(branch) = universe.branches.get(wl_id) else {
            continue;
        };
        let lane_row = lane_row_by_wl[wl_id];
        let tip_idx = universe.visible_tip_cut_index(branch);
        let start = if branch.fork_origin.is_some() {
            branch.base_cut_index.saturating_add(1)
        } else {
            0
        };
        let visible_slice = if start <= tip_idx {
            branch.cuts.get(start..=tip_idx).unwrap_or(&[])
        } else {
            &[]
        };
        for cp in visible_slice {
            let cid = cp.decision.cut_id.clone();
            let cidx = cp.decision.cut_index;
            let is_cursor = universe.cursor.0 == *wl_id && universe.cursor.1 == cidx;
            let is_fork_point = fork_point_cut_ids.contains(&cid);
            let is_first_post_act =
                branch.fork_origin.is_some() && cidx == branch.base_cut_index.saturating_add(2);
            let is_landmark = cidx == 0
                || cidx == tip_idx
                || is_cursor
                || is_fork_point
                || cp.decision.is_branch_activation
                || is_first_post_act
                || !cp.decision.room_mutated
                || cp.decision.milestone_tag == "human_interrupt";

            nodes.push(serde_json::json!({
                "id": cid,
                "worldline_id": wl_id,
                "lane_row": lane_row,
                "cut_index": cidx,
                "is_cursor": is_cursor,
                "is_fork_point": is_fork_point,
                "is_landmark": is_landmark,
                "milestone_tag": cp.decision.milestone_tag,
                "kind": if cp.decision.is_branch_activation {
                    "branch_activation"
                } else if !cp.decision.room_mutated && cidx > 0 {
                    "refusal_cut"
                } else {
                    "committed_cut"
                },
                "label": format!("{} · {} ms", cp.decision.cut_id, cp.decision.logical_time_ms),
                "subtitle": cp.decision.summary,
                "root_short": &cp.decision.post_root_hex[..10],
                "echo_tick": cp.decision.echo_tick_after,
            }));
            if let Some(parent_id) = &cp.decision.parent_cut_id {
                edges.push(serde_json::json!({
                    "from": parent_id,
                    "to": cid,
                    "kind": if cp.decision.is_branch_activation { "forked_to" } else { "stepped_to" },
                    "same_root": !cp.decision.room_mutated,
                }));
            }
        }
    }

    serde_json::json!({
        "cyclic": false,
        "lanes": lanes_json,
        "nodes": nodes,
        "edges": edges,
        "contract": {
            "projection": "worldline_history_swimlanes/v1",
            "lane_count": lanes_json.len(),
            "acyclic_verified": true,
        },
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 inspector projection tracked in baseline decomposition issue"
)]
fn build_provenance_view(
    universe: &ChatUniverse,
    worldline_id: &str,
    cut_index: usize,
    focus_id_opt: Option<&str>,
) -> Result<serde_json::Value, KernelError> {
    let (warp_state, checkpoint) = universe.restore_warp_state_at_cut(worldline_id, cut_index)?;
    let store = warp_state
        .store(&universe.warp_id)
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "build_provenance_view",
            detail: "missing root GraphStore".to_owned(),
        })?;
    let room = RoomSnapshot::read_from_store(store, &universe.participant_ids)?;
    let ledger = &checkpoint.ledger_at_cut;
    let branch = &universe.branches[worldline_id];

    let focus = focus_id_opt
        .map(ToOwned::to_owned)
        .or_else(|| room.messages.last().map(|m| m.message_id.clone()))
        .unwrap_or_default();

    // 1. Check if `focus` names a published message.
    if let Some(msg) = room.messages.iter().find(|m| m.message_id == focus) {
        return Ok(match &msg.origin {
            MessageOrigin::Human { submission_id } => serde_json::json!({
                "focus_kind": "human_message",
                "focus_id": msg.message_id,
                "message": {
                    "message_id": msg.message_id,
                    "seq": U64Str(msg.seq),
                    "author_id": msg.author_id,
                    "text": msg.text,
                    "posted_at_ms": U64Str(msg.posted_at_ms),
                    "epoch_at_post": U64Str(msg.epoch_at_post),
                    "mentioned_agents": msg.mentioned_agents,
                    "submission_id": submission_id,
                },
                "unobserved_human_context": "unknown",
            }),
            MessageOrigin::Agent {
                invocation_id,
                lease_id,
                award_decision_id,
                generation_observation_id,
                fixture_label,
            } => {
                let chain = hydrate_invocation_chain(
                    invocation_id,
                    Some(lease_id),
                    Some(award_decision_id),
                    Some(generation_observation_id),
                    &room,
                    ledger,
                );
                serde_json::json!({
                    "focus_kind": "agent_message",
                    "focus_id": msg.message_id,
                    "fixture_label": fixture_label,
                    "message": {
                        "message_id": msg.message_id,
                        "seq": U64Str(msg.seq),
                        "author_id": msg.author_id,
                        "text": msg.text,
                        "posted_at_ms": U64Str(msg.posted_at_ms),
                        "epoch_at_post": U64Str(msg.epoch_at_post),
                    },
                    "chain": chain,
                })
            }
        });
    }

    // 2. Check if `focus` names a refused/displaced candidate ("Click the reply that never appeared"!).
    for cp in branch.cuts.get(..=cut_index).unwrap_or(&[]) {
        for cand in &cp.decision.candidate_outcomes {
            if cand.candidate_id == focus || cand.submission_id.as_deref() == Some(focus.as_str()) {
                let inv_rec = cand
                    .invocation_id
                    .as_ref()
                    .and_then(|id| ledger.invocations.get(id));
                let chain = cand.invocation_id.as_ref().map(|inv_id| {
                    hydrate_invocation_chain(
                        inv_id,
                        inv_rec.map(|i| i.lease_id.as_str()),
                        inv_rec.map(|i| i.award_decision_id.as_str()),
                        inv_rec.map(|i| i.generation_observation_id.as_str()),
                        &room,
                        ledger,
                    )
                });
                return Ok(serde_json::json!({
                    "focus_kind": "refused_candidate",
                    "focus_id": focus,
                    "refused_at_cut_id": cp.decision.cut_id,
                    "refused_at_cut_index": cp.decision.cut_index,
                    "refused_at_time_ms": cp.decision.logical_time_ms,
                    "candidate": cand,
                    "chain": chain,
                }));
            }
        }
    }

    // 3. Check if `focus` names an invocation, lease, observation, award, or mention request directly (even after pruning!).
    if let Some(inv) = ledger.invocations.get(&focus) {
        let chain = hydrate_invocation_chain(
            &inv.invocation_id,
            Some(&inv.lease_id),
            Some(&inv.award_decision_id),
            Some(&inv.generation_observation_id),
            &room,
            ledger,
        );
        return Ok(serde_json::json!({
            "focus_kind": "invocation",
            "focus_id": focus,
            "chain": chain,
        }));
    }
    if let Some(lease) = ledger.leases.get(&focus) {
        let chain =
            hydrate_lease_and_award(&lease.lease_id, &lease.award_decision_id, &room, ledger);
        return Ok(serde_json::json!({
            "focus_kind": "floor_lease",
            "focus_id": focus,
            "lease": lease,
            "award": chain.0,
            "bid_observations": chain.1,
            "request": chain.2,
            "originating_human_message": chain.3,
        }));
    }
    if let Some(obs) = ledger.observations.get(&focus) {
        return Ok(serde_json::json!({
            "focus_kind": "observation",
            "focus_id": focus,
            "observation": obs,
        }));
    }
    if let Some(award) = ledger.award_decisions.get(&focus) {
        return Ok(serde_json::json!({
            "focus_kind": "award_decision",
            "focus_id": focus,
            "award_decision": award,
        }));
    }
    if let Some(req) = ledger.requests.get(&focus) {
        return Ok(serde_json::json!({
            "focus_kind": "mention_request",
            "focus_id": focus,
            "mention_request": req,
        }));
    }

    // Default overview when nothing specific was focused.
    Ok(serde_json::json!({
        "focus_kind": "overview",
        "focus_id": focus,
        "observation_count": ledger.observations.len(),
        "award_count": ledger.award_decisions.len(),
        "invocation_count": ledger.invocations.len(),
    }))
}

fn hydrate_invocation_chain(
    invocation_id: &str,
    lease_id_opt: Option<&str>,
    award_id_opt: Option<&str>,
    gen_obs_id_opt: Option<&str>,
    room: &RoomSnapshot,
    ledger: &crate::evidence::EvidenceLedger,
) -> serde_json::Value {
    let inv: Option<&InvocationEvidenceRecord> = ledger.invocations.get(invocation_id);
    let gen_obs: Option<&ObservationRecord> =
        gen_obs_id_opt.and_then(|id| ledger.observations.get(id));
    let lease: Option<&LeaseEvidenceRecord> = lease_id_opt.and_then(|id| ledger.leases.get(id));

    let (award, bid_observations, request, origin_msg) = match (lease_id_opt, award_id_opt) {
        (Some(lid), Some(aid)) => hydrate_lease_and_award(lid, aid, room, ledger),
        _ => (None, BTreeMap::new(), None, None),
    };

    let ending_human_message = inv
        .and_then(|i| i.ended_by_message_id.as_ref())
        .and_then(|mid| room.messages.iter().find(|m| &m.message_id == mid))
        .map(|m| {
            serde_json::json!({
                "message_id": m.message_id,
                "author_id": m.author_id,
                "text": m.text,
                "posted_at_ms": U64Str(m.posted_at_ms),
                "epoch_at_post": U64Str(m.epoch_at_post),
            })
        });

    serde_json::json!({
        "invocation": inv,
        "generation_observation": gen_obs,
        "lease": lease,
        "award_decision": award,
        "bid_observations": bid_observations,
        "direct_mention_request": request,
        "originating_human_message": origin_msg,
        "grant_ended_by_human_message": ending_human_message,
    })
}

fn hydrate_lease_and_award<'a>(
    _lease_id: &str,
    award_id: &str,
    room: &RoomSnapshot,
    ledger: &'a crate::evidence::EvidenceLedger,
) -> (
    Option<&'a AwardDecisionRecord>,
    BTreeMap<String, &'a ObservationRecord>,
    Option<&'a RequestEvidenceRecord>,
    Option<serde_json::Value>,
) {
    let award = ledger.award_decisions.get(award_id);
    let mut bid_observations = BTreeMap::new();
    let mut request = None;
    let mut origin_msg = None;

    if let Some(aw) = award {
        match &aw.basis {
            AwardBasisRecord::ResolvedRound { slot_outcomes, .. } => {
                for slot in slot_outcomes {
                    if let Some(obs) = ledger.observations.get(&slot.bid_observation_id) {
                        bid_observations.insert(slot.agent_id.clone(), obs);
                    }
                }
            }
            AwardBasisRecord::DirectRequest {
                request_id,
                origin_message_id,
                ..
            } => {
                request = ledger.requests.get(request_id);
                if let Some(m) = room
                    .messages
                    .iter()
                    .find(|m| &m.message_id == origin_message_id)
                {
                    origin_msg = Some(serde_json::json!({
                        "message_id": m.message_id,
                        "author_id": m.author_id,
                        "text": m.text,
                        "posted_at_ms": U64Str(m.posted_at_ms),
                    }));
                }
            }
        }
    }
    (award, bid_observations, request, origin_msg)
}

fn build_history_view(universe: &ChatUniverse) -> serde_json::Value {
    let branches: Vec<serde_json::Value> = universe
        .branches
        .values()
        .map(|b| {
            let tip = universe.visible_tip_cut_index(b);
            let cuts: Vec<CutDigestSummary> = b
                .cuts
                .get(..=tip)
                .unwrap_or(&[])
                .iter()
                .map(|c| summarize_cut(&c.decision))
                .collect();
            serde_json::json!({
                "worldline_id": b.worldline_id,
                "label": b.label,
                "fork_origin": b.fork_origin,
                "base_cut_index": b.base_cut_index,
                "tip_cut_index": tip,
                "cuts": cuts,
            })
        })
        .collect();

    serde_json::json!({
        "cursor_worldline_id": universe.cursor.0,
        "cursor_cut_index": universe.cursor.1,
        "branches": branches,
    })
}

fn build_raw_ledger_ground_truth(
    universe: &ChatUniverse,
    worldline_id: &str,
    cut_index: usize,
) -> Result<serde_json::Value, KernelError> {
    let (warp_state, checkpoint) = universe.restore_warp_state_at_cut(worldline_id, cut_index)?;
    let store = warp_state
        .store(&universe.warp_id)
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "build_raw_ledger_ground_truth",
            detail: "missing root GraphStore".to_owned(),
        })?;
    let room = RoomSnapshot::read_from_store(store, &universe.participant_ids)?;
    let branch =
        universe
            .branches
            .get(worldline_id)
            .ok_or_else(|| KernelError::UnknownWorldline {
                worldline_id: worldline_id.to_owned(),
            })?;

    let mut non_accepted_candidates = Vec::new();
    for cp in branch.cuts.get(..=cut_index).unwrap_or(&[]) {
        for cand in &cp.decision.candidate_outcomes {
            if !matches!(cand.disposition, CandidateDisposition::Accepted { .. }) {
                non_accepted_candidates.push(serde_json::json!({
                    "cut_id": cp.decision.cut_id,
                    "cut_index": cp.decision.cut_index,
                    "candidate": cand,
                }));
            }
        }
    }

    Ok(serde_json::json!({
        "worldline_id": worldline_id,
        "cut_index": cut_index,
        "cut_id": checkpoint.decision.cut_id,
        "room": room,
        "ledger": checkpoint.ledger_at_cut,
        "non_accepted_candidates": non_accepted_candidates,
    }))
}

fn build_engine_conflict_control_view() -> Result<serde_json::Value, KernelError> {
    use crate::admission::run_engine_level_duplicate_bid_control;
    use crate::evidence::{InputBatch, IssuedWorkRequest, SubmissionEnvelope, SubmissionPayload};
    use crate::fixtures::build_empty_universe;
    use warp_core::{TickReceiptDisposition, TickReceiptRejection};

    let mut scratch = build_empty_universe()?;
    scratch.step_batch(
        InputBatch {
            batch_id: "eng-ctrl-m1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "eng-ctrl-sub-m1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "Engine scheduler FootprintConflict probe".to_owned(),
                },
            }],
        },
        false,
    )?;
    let open = scratch.step_batch(
        InputBatch {
            batch_id: "eng-ctrl-open".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_600),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    let (round_id, codex_slot_id, epoch) = open
        .issued_work
        .iter()
        .find_map(|w| match w {
            IssuedWorkRequest::SolicitBid {
                round_id,
                slot_id,
                agent_id,
                epoch,
                ..
            } if agent_id == "codex" => Some((round_id.clone(), slot_id.clone(), epoch.0)),
            _ => None,
        })
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "build_engine_conflict_control_view",
            detail: "missing codex slot".to_owned(),
        })?;

    let branch = scratch
        .branches
        .get_mut("w0")
        .ok_or_else(|| KernelError::UnknownWorldline {
            worldline_id: "w0".to_owned(),
        })?;
    let outcome = run_engine_level_duplicate_bid_control(
        &mut scratch.engine,
        &mut branch.frontier_state,
        "w0",
        &round_id,
        &codex_slot_id,
        "codex",
        epoch,
    )?;

    let entries: Vec<serde_json::Value> = outcome
        .receipt
        .entries()
        .iter()
        .enumerate()
        .map(|(idx, e)| {
            let (disp_kind, rejection_kind) = match e.disposition {
                TickReceiptDisposition::Applied => ("Applied", None),
                TickReceiptDisposition::Rejected(rej) => (
                    "Rejected",
                    Some(match rej {
                        TickReceiptRejection::FootprintConflict => "FootprintConflict".to_owned(),
                        other => format!("{other:?}"),
                    }),
                ),
            };
            serde_json::json!({
                "entry_index": idx,
                "rule_name": "cmd/chat/record_bid",
                "disposition": disp_kind,
                "rejection": rejection_kind,
                "blocked_by": outcome.receipt.blocked_by(idx),
            })
        })
        .collect();

    Ok(serde_json::json!({
        "control": "native_scheduler_footprint_conflict/v1",
        "round_id": round_id,
        "conflicting_slot_id": codex_slot_id,
        "conflicting_resource": format!("atom:slot:{round_id}:codex"),
        "tx_id": U64Str(outcome.receipt.tx().value()),
        "entries": entries,
    }))
}
