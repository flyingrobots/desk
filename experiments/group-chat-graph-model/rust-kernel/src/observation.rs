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
    QUERY_CHAT_DECISION, QUERY_CHAT_FOOTPRINTS, QUERY_CHAT_GRAPH, QUERY_CHAT_HISTORY,
    QUERY_CHAT_PROVENANCE, QUERY_CHAT_ROOM,
};
use crate::room_view::RoomSnapshot;

/// Evaluates an application `ObservationProjection::Query` and returns lossless UTF-8 JSON bytes.
///
/// # Errors
///
/// Returns [`KernelError`] if query vars are malformed or the target coordinate is unknown.
pub fn evaluate_query_bytes(
    universe: &ChatUniverse,
    query_id: u32,
    vars_bytes: &[u8],
) -> Result<Vec<u8>, KernelError> {
    match query_id {
        QUERY_CHAT_ROOM => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cursor(universe, &vars);
            to_json_bytes(&build_room_view(universe, &wl, cut_idx)?)
        }
        QUERY_CHAT_GRAPH => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cursor(universe, &vars);
            to_json_bytes(&build_graph_views(universe, &wl, cut_idx)?)
        }
        QUERY_CHAT_DECISION => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cursor(universe, &vars);
            let (_, cp) = universe.restore_warp_state_at_cut(&wl, cut_idx)?;
            to_json_bytes(&cp.decision)
        }
        QUERY_CHAT_FOOTPRINTS => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cursor(universe, &vars);
            let (_, cp) = universe.restore_warp_state_at_cut(&wl, cut_idx)?;
            to_json_bytes(&serde_json::json!({
                "cut_id": cp.decision.cut_id,
                "echo_tick_before": cp.decision.echo_tick_before,
                "echo_tick_after": cp.decision.echo_tick_after,
                "candidate_outcomes": cp.decision.candidate_outcomes,
                "observed_accesses": cp.decision.observed_accesses,
                "pairwise_independence": cp.decision.pairwise_independence,
                "native_echo": cp.decision.native_echo,
            }))
        }
        QUERY_CHAT_PROVENANCE => {
            let vars = parse_cut_vars(vars_bytes)?;
            let (wl, cut_idx) = resolve_cursor(universe, &vars);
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
            let (wl, _) = resolve_cursor(universe, &vars);
            to_json_bytes(&universe.cold_replay_worldline(&wl)?)
        }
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

#[allow(clippy::too_many_lines)]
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
        "tip_cut_index": branch.cuts.len().saturating_sub(1),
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

#[allow(clippy::too_many_lines)]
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

    // --- 2. Causal Evidence DAG (strictly acyclic!) ---
    let (causal_nodes, causal_edges) =
        build_causal_evidence_dag(&room, ledger, universe, worldline_id, cut_index);

    // --- 3. Worldline History Tree (strictly acyclic!) ---
    let (history_nodes, history_edges) = build_history_dag(universe);

    Ok(serde_json::json!({
        "room_state": {
            "cyclic": true,
            "nodes": room_nodes,
            "edges": room_edges,
            "submission_overlay": submission_overlay,
        },
        "step_choreography": step_choreography,
        "causal_evidence": {
            "cyclic": false,
            "nodes": causal_nodes,
            "edges": causal_edges,
        },
        "worldline_history": {
            "cyclic": false,
            "nodes": history_nodes,
            "edges": history_edges,
        }
    }))
}

#[allow(clippy::too_many_lines)]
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

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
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
            .filter_map(|n| n.get("id").and_then(|v| v.as_str()).map(|s| (s.to_owned(), n)))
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
    let is_first_diverged_child_step = branch_origin
        .is_some_and(|fo| cut_index == fo.parent_cut_index.saturating_add(2));

    let tag = decision.milestone_tag.as_str();
    let had_pre_work = pre_room_opt
        .is_some_and(|pr| pr.active_lease.is_some() || pr.active_round.is_some());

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
            let left = branch_origin
                .map_or_else(|| "w0".to_owned(), |fo| fo.parent_worldline_id.clone());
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

#[allow(clippy::too_many_lines)]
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
                            let res = r
                                .get("result_label")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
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
                    Some(w) => format!("{w} won the floor lease (threshold {thr}, bot chain {bots}/3)"),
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

#[allow(clippy::too_many_lines)]
fn build_causal_evidence_dag(
    room: &RoomSnapshot,
    ledger: &crate::evidence::EvidenceLedger,
    universe: &ChatUniverse,
    worldline_id: &str,
    cut_index: usize,
) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    let mut nodes: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut edges: Vec<serde_json::Value> = Vec::new();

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

        if let MessageOrigin::Agent {
            invocation_id,
            lease_id,
            award_decision_id,
            generation_observation_id,
            ..
        } = &m.origin
        {
            add_invocation_evidence_chain(
                &mid,
                "produced_by",
                invocation_id,
                Some(lease_id.as_str()),
                Some(award_decision_id.as_str()),
                Some(generation_observation_id.as_str()),
                ledger,
                &mut nodes,
                &mut edges,
            );
        }
    }

    // Also include refused completion attempts up to `cut_index` so clicking "the reply that never appeared" works directly on the Causal DAG!
    if let Some(branch) = universe.branches.get(worldline_id) {
        for cp in branch.cuts.get(..=cut_index).unwrap_or(&[]) {
            for cand in &cp.decision.candidate_outcomes {
                if cand.kind == "generation_completion"
                    && !matches!(cand.disposition, CandidateDisposition::Accepted { .. })
                {
                    let rcid = format!("refused:{}", cand.candidate_id);
                    nodes.insert(
                        rcid.clone(),
                        serde_json::json!({
                            "id": rcid,
                            "focus_id": cand.candidate_id,
                            "kind": "refused_completion",
                            "depth": 0,
                            "label": format!("REFUSED · {}", cand.actor_id.as_deref().unwrap_or("agent")),
                            "subtitle": cand.attempted_text.as_deref().unwrap_or(""),
                        }),
                    );
                    if let Some(inv_id) = &cand.invocation_id {
                        let inv_rec = ledger.invocations.get(inv_id);
                        add_invocation_evidence_chain(
                            &rcid,
                            "attempted_invocation",
                            inv_id,
                            inv_rec.map(|i| i.lease_id.as_str()),
                            inv_rec.map(|i| i.award_decision_id.as_str()),
                            inv_rec.map(|i| i.generation_observation_id.as_str()),
                            ledger,
                            &mut nodes,
                            &mut edges,
                        );
                        if let Some(ended_msg) = inv_rec.and_then(|i| i.ended_by_message_id.as_ref()) {
                            edges.push(serde_json::json!({
                                "from": rcid,
                                "to": format!("msg:{ended_msg}"),
                                "kind": "superseded_by_human",
                            }));
                        }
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
                                edges.push(serde_json::json!({
                                    "from": rcid,
                                    "to": format!("msg:{}", m.message_id),
                                    "kind": "displaced_by",
                                }));
                            }
                        }
                    }
                }
            }
        }
    }

    (nodes.into_values().collect(), edges)
}

#[allow(clippy::too_many_arguments)]
fn add_invocation_evidence_chain(
    source_node_id: &str,
    source_edge_kind: &str,
    invocation_id: &str,
    lease_id_opt: Option<&str>,
    award_id_opt: Option<&str>,
    gen_obs_id_opt: Option<&str>,
    ledger: &crate::evidence::EvidenceLedger,
    nodes: &mut BTreeMap<String, serde_json::Value>,
    edges: &mut Vec<serde_json::Value>,
) {
    let inode = format!("inv:{invocation_id}");
    if let Some(inv) = ledger.invocations.get(invocation_id) {
        nodes.entry(inode.clone()).or_insert_with(|| {
            serde_json::json!({
                "id": inode,
                "focus_id": invocation_id,
                "kind": "invocation",
                "depth": 1,
                "label": format!("Invocation · {}", inv.holder_agent_id),
                "subtitle": format!("status={} epoch={}", inv.status, inv.expected_epoch),
            })
        });
    } else {
        nodes.entry(inode.clone()).or_insert_with(|| {
            serde_json::json!({
                "id": inode,
                "focus_id": invocation_id,
                "kind": "invocation",
                "depth": 1,
                "label": format!("Unknown Invocation ({invocation_id})"),
                "subtitle": "unmatched ID",
            })
        });
    }
    edges.push(serde_json::json!({
        "from": source_node_id, "to": inode, "kind": source_edge_kind
    }));

    if let Some(gobs_id) = gen_obs_id_opt
        && let Some(obs) = ledger.observations.get(gobs_id)
    {
        let onode = format!("obs:{gobs_id}");
        nodes.entry(onode.clone()).or_insert_with(|| {
            serde_json::json!({
                "id": onode,
                "focus_id": gobs_id,
                "kind": "observation_gen",
                "depth": 2,
                "label": format!("GenObs · {} msgs", obs.selected_message_ids.len()),
                "subtitle": format!("{} · {}", obs.source_cut_id, &obs.content_digest[..10]),
            })
        });
        edges.push(serde_json::json!({
            "from": inode, "to": onode, "kind": "observed"
        }));
        for sm in &obs.selected_message_ids {
            edges.push(serde_json::json!({
                "from": onode, "to": format!("msg:{sm}"), "kind": "selected_msg"
            }));
        }
        if let Some(pinned) = &obs.pinned_origin_message_id {
            edges.push(serde_json::json!({
                "from": onode, "to": format!("msg:{pinned}"), "kind": "pinned_origin"
            }));
        }
    }

    if let Some(lid) = lease_id_opt
        && let Some(lease) = ledger.leases.get(lid)
    {
        let lnode = format!("lease:{lid}");
        nodes.entry(lnode.clone()).or_insert_with(|| {
            serde_json::json!({
                "id": lnode,
                "focus_id": lid,
                "kind": "floor_lease",
                "depth": 2,
                "label": format!("Lease · {}", lease.holder_agent_id),
                "subtitle": format!("status={}", lease.status),
            })
        });
        edges.push(serde_json::json!({
            "from": inode, "to": lnode, "kind": "authorized_by"
        }));

        if let Some(aid) = award_id_opt
            && let Some(award) = ledger.award_decisions.get(aid)
        {
            let anode = format!("award:{aid}");
            nodes.entry(anode.clone()).or_insert_with(|| {
                serde_json::json!({
                    "id": anode,
                    "focus_id": aid,
                    "kind": "award_decision",
                    "depth": 3,
                    "label": format!("Award · {}", award.winner_agent_id.as_deref().unwrap_or("idle")),
                    "subtitle": award.cut_id,
                })
            });
            edges.push(serde_json::json!({
                "from": lnode, "to": anode, "kind": "awarded_by"
            }));

            match &award.basis {
                AwardBasisRecord::ResolvedRound { slot_outcomes, .. } => {
                    for slot in slot_outcomes {
                        let bnode = format!("bidoutcome:{}", slot.slot_id);
                        nodes.entry(bnode.clone()).or_insert_with(|| {
                            serde_json::json!({
                                "id": bnode,
                                "focus_id": aid,
                                "kind": "bid_outcome",
                                "depth": 4,
                                "label": format!("Bid · {} ({})", slot.agent_id, slot.status),
                                "subtitle": format!("adj={:?} won={}", slot.adjusted_score_tenths, slot.won),
                            })
                        });
                        edges.push(serde_json::json!({
                            "from": anode, "to": bnode, "kind": "evaluated_bid"
                        }));
                        if let Some(bobs) = ledger.observations.get(&slot.bid_observation_id) {
                            let bonode = format!("obs:{}", bobs.observation_id);
                            nodes.entry(bonode.clone()).or_insert_with(|| {
                                serde_json::json!({
                                    "id": bonode,
                                    "focus_id": bobs.observation_id,
                                    "kind": "observation_bid",
                                    "depth": 5,
                                    "label": format!("BidObs · {}", bobs.agent_id),
                                    "subtitle": format!("{} msgs", bobs.selected_message_ids.len()),
                                })
                            });
                            edges.push(serde_json::json!({
                                "from": bnode, "to": bonode, "kind": "based_on"
                            }));
                            for sm in &bobs.selected_message_ids {
                                edges.push(serde_json::json!({
                                    "from": bonode, "to": format!("msg:{sm}"), "kind": "selected_msg"
                                }));
                            }
                        }
                    }
                }
                AwardBasisRecord::DirectRequest {
                    request_id,
                    target_agent_id,
                    origin_message_id,
                    ..
                } => {
                    let rqnode = format!("reqev:{request_id}");
                    nodes.entry(rqnode.clone()).or_insert_with(|| {
                        serde_json::json!({
                            "id": rqnode,
                            "focus_id": request_id,
                            "kind": "mention_request",
                            "depth": 4,
                            "label": format!("DirectRequest · @{target_agent_id}"),
                            "subtitle": format!("from {origin_message_id}"),
                        })
                    });
                    edges.push(serde_json::json!({
                        "from": anode, "to": rqnode, "kind": "direct_request"
                    }));
                    edges.push(serde_json::json!({
                        "from": rqnode, "to": format!("msg:{origin_message_id}"), "kind": "originated_by"
                    }));
                }
            }
        }
    }
}

fn build_history_dag(universe: &ChatUniverse) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    let mut nodes: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut edges = Vec::new();

    for (wl_id, branch) in &universe.branches {
        let start = if branch.fork_origin.is_some() {
            branch.base_cut_index.saturating_add(1)
        } else {
            0
        };
        for cp in branch.cuts.get(start..).unwrap_or(&[]) {
            let cid = cp.decision.cut_id.clone();
            let is_cursor = universe.cursor.0 == *wl_id && universe.cursor.1 == cp.decision.cut_index;
            nodes.insert(
                cid.clone(),
                serde_json::json!({
                    "id": cid,
                    "worldline_id": wl_id,
                    "cut_index": cp.decision.cut_index,
                    "is_cursor": is_cursor,
                    "kind": if cp.decision.is_branch_activation {
                        "branch_activation"
                    } else if !cp.decision.room_mutated && cp.decision.cut_index > 0 {
                        "refusal_cut"
                    } else {
                        "committed_cut"
                    },
                    "label": format!("{} · {} ms", cp.decision.cut_id, cp.decision.logical_time_ms),
                    "subtitle": cp.decision.summary,
                    "root_short": &cp.decision.post_root_hex[..10],
                    "echo_tick": cp.decision.echo_tick_after,
                }),
            );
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

    (nodes.into_values().collect(), edges)
}

#[allow(clippy::too_many_lines)]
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
        let chain = hydrate_lease_and_award(&lease.lease_id, &lease.award_decision_id, &room, ledger);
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
                if let Some(m) = room.messages.iter().find(|m| &m.message_id == origin_message_id) {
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
            let cuts: Vec<CutDigestSummary> =
                b.cuts.iter().map(|c| summarize_cut(&c.decision)).collect();
            serde_json::json!({
                "worldline_id": b.worldline_id,
                "label": b.label,
                "fork_origin": b.fork_origin,
                "base_cut_index": b.base_cut_index,
                "tip_cut_index": b.cuts.len().saturating_sub(1),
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
