//! Room-boundary validation, 5-rank race arbitration, and `Engine::commit_with_state` execution (§§3–7).

use std::collections::BTreeMap;

use warp_core::{
    ActualFootprintPosture, CommitOutcome, Engine, Footprint, GraphView, IngressEnvelope, NodeId,
    TickReceiptDisposition, WarpId, WarpOp, WorldlineState,
};

use crate::bootstrap::IdAllocator;
use crate::cbor_atoms::{
    BidSlotState, FloorPhase, LeaseGrantBasis, ParticipantRole, RequestNodeState,
};
use crate::error::KernelError;
use crate::evidence::{
    AwardBasisRecord, AwardDecisionRecord, CancelTarget, CandidateDisposition,
    CandidateOutcomeRecord, EvidenceLedger, InputBatch, InvocationEvidenceRecord,
    IssuedWorkRequest, LeaseEvidenceRecord, NativeEchoCommitEvidence, NativeReceiptEntry,
    ObservationPurpose, PairwiseIndependenceCell, RefusalCode, RequestEvidenceRecord,
    RoundSlotOutcome, StepDecisionRecord, SubmissionEnvelope, SubmissionPayload, SubmittedBidValue,
};
use crate::ids::{U64Str, format_cut_id, hex32};
use crate::policy::FloorPolicy;
use crate::protocol::{
    ActivateBranchVars, AdmittedHumanEntry, BeginGenerationVars, EvaluateDebounceVars,
    ExpireBidsVars, ExpireLeaseVars, NewBidSlotSpec, OP_ACTIVATE_BRANCH, OP_BEGIN_GENERATION,
    OP_EVALUATE_DEBOUNCE, OP_EXPIRE_BIDS, OP_EXPIRE_LEASE, OP_POST_BOT_REPLY,
    OP_POST_HUMAN_MESSAGE, OP_RECORD_BID, OP_RESOLVE_BIDS, PostBotReplyVars, PostHumanVars,
    RecordBidVars, ReissuedSlotSpec, ResolveBidsVars, make_engine_ingress,
};
use crate::room_view::RoomSnapshot;
use crate::rules::{
    CMD_ACTIVATE_BRANCH, CMD_BEGIN_GENERATION, CMD_EVALUATE_DEBOUNCE, CMD_EXPIRE_BIDS,
    CMD_EXPIRE_LEASE, CMD_POST_BOT_REPLY, CMD_POST_HUMAN_MESSAGE, CMD_RECORD_BID, CMD_RESOLVE_BIDS,
    build_access_record, conflicting_resources, label_node, rule_name_for_id,
};
use crate::schema::{
    extract_agent_mentions, floor_node_id, invocation_node_id, lease_node_id, message_node_id,
    request_node_id, round_node_id, slot_node_id, transcript_node_id,
};

#[derive(Clone, Debug)]
struct PreValidCandidate {
    candidate_id: String,
    submission_id: Option<String>,
    ingress_ordinal: Option<u64>,
    rank: u8,
    subrank: u8,
    kind: String,
    actor_id: Option<String>,
    label: String,
    invocation_id: Option<String>,
    slot_id: Option<String>,
    attempted_text: Option<String>,
    fixture_label: Option<String>,
    action: ValidAction,
    approx_footprint: Footprint,
}

#[derive(Clone, Debug)]
enum ValidAction {
    HumanPost {
        author_id: String,
        text: String,
    },
    ExplicitCancel {
        target: CancelTarget,
        reason: String,
    },
    ExpireBids,
    ExpireGeneration,
    AcceptReply {
        actor_id: String,
        text: String,
        fixture_label: String,
    },
    DebounceDue,
    CompleteRound,
    TypingDue,
    RecordBid {
        round_id: String,
        slot_id: String,
        actor_id: String,
        expected_epoch: u64,
        bid: SubmittedBidValue,
    },
}

/// Prepared admitted envelopes and pre-commit decision metadata produced by [`prepare_worldline_batch`]
/// so both direct `Engine::commit_with_state` (`ChatUniverse`) and ticketed `TrustedRuntimeHost`
/// (`TrustedGateA1Host`) run the exact same room arbitration and `IngressEnvelope` stream!
pub struct PreparedBatchEnvelopes {
    /// Target cut ID (`w0@c16`).
    pub cut_id: String,
    /// Batch timestamp in milliseconds.
    pub batch_time_ms: u64,
    /// Pre-step `state_root` hex.
    pub pre_root_hex: String,
    /// Pre-step `WorldlineTick`.
    pub echo_tick_before: u64,
    /// Milestone tag.
    pub milestone_tag: String,
    /// Summary string.
    pub summary: String,
    /// Candidate dispositions.
    pub candidate_outcomes: Vec<CandidateOutcomeRecord>,
    /// Pairwise matrix cells.
    pub pairwise_independence: Vec<PairwiseIndependenceCell>,
    /// Issued work requests.
    pub issued_work: Vec<IssuedWorkRequest>,
    /// Ordered `(candidate_id, canonical_rule_name, IngressEnvelope)` tuples ready for engine or runtime admission.
    pub admitted_envelopes: Vec<(String, &'static str, IngressEnvelope)>,
}

/// Validates and arbitrates one [`InputBatch`] against `state` without executing the commit yet.
///
/// # Errors
///
/// Returns [`KernelError`] on backward timestamps, invalid jitter bounds, or room atom read failures.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "pre-Milestone-1 room admission pipeline tracked in baseline decomposition issue"
)]
pub fn prepare_worldline_batch(
    warp_id: WarpId,
    state: &WorldlineState,
    worldline_id: &str,
    next_cut_index: usize,
    last_logical_time_ms: u64,
    participant_ids: &[String],
    batch: &InputBatch,
    policy: &FloorPolicy,
    ids: &mut IdAllocator,
    ledger: &mut EvidenceLedger,
) -> Result<PreparedBatchEnvelopes, KernelError> {
    let batch_time_ms = batch.logical_time_ms.0;
    if batch_time_ms < last_logical_time_ms {
        return Err(KernelError::BackwardTimestamp {
            worldline_id: worldline_id.to_owned(),
            previous_ms: last_logical_time_ms,
            attempted_ms: batch_time_ms,
        });
    }
    let jitter_ms = match batch.lease_jitter_ms {
        Some(raw) => policy.validate_jitter(raw.0)?,
        None => policy.default_jitter_ms.0,
    };

    let cut_id = format_cut_id(worldline_id, next_cut_index);
    let pre_root_hex = hex32(&state.state_root());
    let echo_tick_before = state.current_tick().as_u64();

    let pre_room = {
        let store = state
            .store(&warp_id)
            .ok_or_else(|| KernelError::EngineFailure {
                stage: "read_pre_room",
                detail: "missing root GraphStore".to_owned(),
            })?;
        RoomSnapshot::read_from_store(store, participant_ids)?
    };

    let mut outcomes: Vec<CandidateOutcomeRecord> = Vec::new();
    let mut pre_valid: Vec<PreValidCandidate> = Vec::new();

    // 1. Validate external submissions against the same pre-tick room (§4.1).
    let mut indexed_subs: Vec<(usize, &SubmissionEnvelope)> =
        batch.submissions.iter().enumerate().collect();
    indexed_subs.sort_by(|(ia, a), (ib, b)| {
        a.ingress_ordinal
            .0
            .cmp(&b.ingress_ordinal.0)
            .then_with(|| a.submission_id.cmp(&b.submission_id))
            .then_with(|| ia.cmp(ib))
    });

    for (_, env) in indexed_subs {
        let cid = format!("cand-sub-{}", env.submission_id);
        match validate_submission(&cid, env, worldline_id, warp_id, &pre_room) {
            Ok(valid) => pre_valid.push(valid),
            Err(refused) => outcomes.push(refused),
        }
    }

    // 2. Construct due timer / floor transitions from the SAME pre-tick room (§4.2).
    append_due_candidates(&pre_room, batch_time_ms, warp_id, &mut pre_valid);

    // 3. Build pairwise independence matrix over all pre-valid candidates (§6).
    let pairwise_independence = compute_pairwise_matrix(&pre_valid, &ledger.node_labels);

    // 4. Arbitrate conflicts in strict Rank 1..=5 order (§4.3).
    let mut admitted_envelopes: Vec<(String, &'static str, IngressEnvelope)> = Vec::new();
    let mut issued_work: Vec<IssuedWorkRequest> = Vec::new();
    let mut milestone_tag = "noop_step".to_owned();
    let mut summary = format!("no eligible mutation at {batch_time_ms} ms");

    if !pre_valid.is_empty() {
        let top_rank = pre_valid.iter().map(|c| c.rank).min().unwrap_or(5);

        match top_rank {
            1 => {
                let mut winners: Vec<PreValidCandidate> = pre_valid
                    .iter()
                    .filter(|c| c.rank == 1)
                    .cloned()
                    .collect();
                winners.sort_by(|a, b| {
                    a.ingress_ordinal
                        .cmp(&b.ingress_ordinal)
                        .then_with(|| a.submission_id.cmp(&b.submission_id))
                });
                let primary_winner = winners[0].clone();

                let (env, work, ms_tag, sum, effects) = prepare_human_envelope(
                    worldline_id,
                    &cut_id,
                    batch_time_ms,
                    &pre_room,
                    &winners,
                    policy,
                    ids,
                    ledger,
                )?;
                admitted_envelopes.push((
                    primary_winner.candidate_id.clone(),
                    CMD_POST_HUMAN_MESSAGE,
                    env,
                ));
                issued_work = work;
                milestone_tag = ms_tag;
                summary = sum;

                for cand in &pre_valid {
                    if cand.rank == 1 {
                        let eff = effects
                            .get(&cand.candidate_id)
                            .cloned()
                            .unwrap_or_else(|| "published human post".to_owned());
                        outcomes.push(to_accepted_outcome(cand, eff, &ledger.node_labels));
                    } else {
                        outcomes.push(to_displaced_outcome(
                            cand,
                            &primary_winner,
                            &ledger.node_labels,
                            "superseded by Rank 1 human post",
                        ));
                    }
                }
            }
            2 => {
                let mut r2: Vec<PreValidCandidate> = pre_valid
                    .iter()
                    .filter(|c| c.rank == 2)
                    .cloned()
                    .collect();
                r2.sort_by(|a, b| {
                    a.subrank
                        .cmp(&b.subrank)
                        .then_with(|| a.ingress_ordinal.cmp(&b.ingress_ordinal))
                        .then_with(|| a.candidate_id.cmp(&b.candidate_id))
                });
                let winner = r2[0].clone();
                let (rule_name, env, work, ms_tag, sum) = prepare_rank2_envelope(
                    worldline_id,
                    &cut_id,
                    batch_time_ms,
                    &pre_room,
                    &winner,
                    policy,
                    ledger,
                )?;
                admitted_envelopes.push((winner.candidate_id.clone(), rule_name, env));
                issued_work = work;
                milestone_tag = ms_tag;
                summary.clone_from(&sum);

                for cand in &pre_valid {
                    if cand.candidate_id == winner.candidate_id {
                        outcomes.push(to_accepted_outcome(cand, sum.clone(), &ledger.node_labels));
                    } else {
                        outcomes.push(to_displaced_outcome(
                            cand,
                            &winner,
                            &ledger.node_labels,
                            "displaced by Rank 2 cancellation/deadline expiry",
                        ));
                    }
                }
            }
            3 => {
                let mut r3: Vec<PreValidCandidate> = pre_valid
                    .iter()
                    .filter(|c| c.rank == 3)
                    .cloned()
                    .collect();
                r3.sort_by(|a, b| {
                    a.ingress_ordinal
                        .cmp(&b.ingress_ordinal)
                        .then_with(|| a.submission_id.cmp(&b.submission_id))
                });
                let winner = r3[0].clone();
                let (env, work, ms_tag, sum) = prepare_rank3_envelope(
                    worldline_id,
                    &cut_id,
                    batch_time_ms,
                    &pre_room,
                    &winner,
                    policy,
                    ledger,
                )?;
                admitted_envelopes.push((winner.candidate_id.clone(), CMD_POST_BOT_REPLY, env));
                issued_work = work;
                milestone_tag = ms_tag;
                summary.clone_from(&sum);

                for cand in &pre_valid {
                    if cand.candidate_id == winner.candidate_id {
                        outcomes.push(to_accepted_outcome(cand, sum.clone(), &ledger.node_labels));
                    } else {
                        outcomes.push(to_displaced_outcome(
                            cand,
                            &winner,
                            &ledger.node_labels,
                            "displaced by winning Rank 3 generation completion",
                        ));
                    }
                }
            }
            4 => {
                let mut r4: Vec<PreValidCandidate> = pre_valid
                    .iter()
                    .filter(|c| c.rank == 4)
                    .cloned()
                    .collect();
                r4.sort_by_key(|a| a.subrank);
                let winner = r4[0].clone();
                let (rule_name, env, work, ms_tag, sum) = prepare_rank4_envelope(
                    worldline_id,
                    &cut_id,
                    next_cut_index.saturating_sub(1),
                    batch_time_ms,
                    jitter_ms,
                    &pre_room,
                    &winner,
                    policy,
                    ids,
                    ledger,
                )?;
                admitted_envelopes.push((winner.candidate_id.clone(), rule_name, env));
                issued_work = work;
                milestone_tag = ms_tag;
                summary.clone_from(&sum);

                for cand in &pre_valid {
                    if cand.candidate_id == winner.candidate_id {
                        outcomes.push(to_accepted_outcome(cand, sum.clone(), &ledger.node_labels));
                    } else {
                        outcomes.push(to_displaced_outcome(
                            cand,
                            &winner,
                            &ledger.node_labels,
                            "displaced by Rank 4 due floor transition",
                        ));
                    }
                }
            }
            _ => {
                let mut r5: Vec<PreValidCandidate> = pre_valid
                    .iter()
                    .filter(|c| c.rank == 5)
                    .cloned()
                    .collect();
                r5.sort_by(|a, b| {
                    a.ingress_ordinal
                        .cmp(&b.ingress_ordinal)
                        .then_with(|| a.submission_id.cmp(&b.submission_id))
                });

                let mut slot_winners: BTreeMap<String, PreValidCandidate> = BTreeMap::new();
                for cand in &r5 {
                    if let ValidAction::RecordBid {
                        round_id,
                        slot_id,
                        actor_id,
                        expected_epoch,
                        bid,
                    } = &cand.action
                    {
                        if let Some(existing_winner) = slot_winners.get(slot_id) {
                            outcomes.push(to_displaced_outcome(
                                cand,
                                existing_winner,
                                &ledger.node_labels,
                                "duplicate submission for same BidSlot; earliest ingress ordinal won",
                            ));
                        } else {
                            let sub_id = cand
                                .submission_id
                                .clone()
                                .unwrap_or_else(|| cand.candidate_id.clone());
                            let env = make_engine_ingress(
                                worldline_id,
                                OP_RECORD_BID,
                                &RecordBidVars {
                                    submission_id: sub_id,
                                    round_id: round_id.clone(),
                                    slot_id: slot_id.clone(),
                                    agent_id: actor_id.clone(),
                                    expected_epoch: *expected_epoch,
                                    bid: *bid,
                                },
                            )?;
                            admitted_envelopes.push((
                                cand.candidate_id.clone(),
                                CMD_RECORD_BID,
                                env,
                            ));
                            let bid_desc = match bid {
                                SubmittedBidValue::Pass => "PASS".to_owned(),
                                SubmittedBidValue::Score { score_tenths } => {
                                    format!("SCORE {score_tenths}")
                                }
                            };
                            outcomes.push(to_accepted_outcome(
                                cand,
                                format!("recorded {bid_desc} on {slot_id}"),
                                &ledger.node_labels,
                            ));
                            slot_winners.insert(slot_id.clone(), cand.clone());
                        }
                    }
                }

                if let Some(round) = &pre_room.active_round {
                    let all_filled_after = round.slot_ids.iter().all(|sid| {
                        slot_winners.contains_key(sid)
                            || pre_room
                                .active_slots
                                .get(sid)
                                .is_some_and(|s| s.state != BidSlotState::Pending)
                    });
                    if all_filled_after {
                        issued_work.push(IssuedWorkRequest::ScheduleWake {
                            reason: "round_ready".to_owned(),
                            wake_at_ms: U64Str(batch_time_ms),
                        });
                    }
                }

                milestone_tag = "bids_recorded".to_owned();
                summary = format!(
                    "committed {} independent bid slot rewrite(s) in one Echo transaction",
                    admitted_envelopes.len()
                );
            }
        }
    } else if !outcomes.is_empty() {
        milestone_tag = "refusal_only".to_owned();
        summary = format!(
            "refused {} submission(s); Echo state root and tick unchanged",
            outcomes.len()
        );
    }

    Ok(PreparedBatchEnvelopes {
        cut_id,
        batch_time_ms,
        pre_root_hex,
        echo_tick_before,
        milestone_tag,
        summary,
        candidate_outcomes: outcomes,
        pairwise_independence,
        issued_work,
        admitted_envelopes,
    })
}

/// Admits and executes one recorded [`InputBatch`] against `state` via `Engine::commit_with_state`.
///
/// # Errors
///
/// Returns [`KernelError`] on backward timestamps, invalid jitter bounds, footprint violations, or engine errors.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "pre-Milestone-1 room admission pipeline tracked in baseline decomposition issue"
)]
pub fn step_worldline_batch(
    warp_id: WarpId,
    engine: &mut Engine,
    state: &mut WorldlineState,
    worldline_id: &str,
    next_cut_index: usize,
    parent_cut_id: &str,
    last_logical_time_ms: u64,
    participant_ids: &[String],
    batch: &InputBatch,
    policy: &FloorPolicy,
    ids: &mut IdAllocator,
    ledger: &mut EvidenceLedger,
) -> Result<StepDecisionRecord, KernelError> {
    let PreparedBatchEnvelopes {
        cut_id,
        batch_time_ms,
        pre_root_hex,
        echo_tick_before,
        milestone_tag,
        summary,
        candidate_outcomes: outcomes,
        mut pairwise_independence,
        issued_work,
        admitted_envelopes,
    } = prepare_worldline_batch(
        warp_id,
        state,
        worldline_id,
        next_cut_index,
        last_logical_time_ms,
        participant_ids,
        batch,
        policy,
        ids,
        ledger,
    )?;

    // 5. Execute through `Engine::commit_with_state` ONLY when admitted envelopes exist (§6).
    let (post_root_hex, echo_tick_after, observed_accesses, native_echo) =
        if admitted_envelopes.is_empty() {
            (
                pre_root_hex.clone(),
                echo_tick_before,
                Vec::new(),
                None,
            )
        } else {
            commit_admitted_envelopes(warp_id, engine, state, &admitted_envelopes, ledger)?
        };

    for cell in &mut pairwise_independence {
        if cell.classification != "unavailable_evidence" {
            let a_displaced = outcomes.iter().any(|o| {
                o.candidate_id == cell.candidate_a
                    && matches!(o.disposition, CandidateDisposition::DisplacedByConflict { .. })
            });
            let b_displaced = outcomes.iter().any(|o| {
                o.candidate_id == cell.candidate_b
                    && matches!(o.disposition, CandidateDisposition::DisplacedByConflict { .. })
            });
            let a_obs = observed_accesses
                .iter()
                .any(|r| r.candidate_id == cell.candidate_a && r.sound);
            let b_obs = observed_accesses
                .iter()
                .any(|r| r.candidate_id == cell.candidate_b && r.sound);
            if a_obs && b_obs {
                cell.evidence_posture = "declared_and_observed".to_owned();
            } else if a_displaced || b_displaced {
                cell.evidence_posture = "pre_admission_displacement".to_owned();
            }
        }
    }

    Ok(StepDecisionRecord {
        cut_id,
        cut_index: next_cut_index,
        parent_cut_id: Some(parent_cut_id.to_owned()),
        worldline_id: worldline_id.to_owned(),
        batch_id: batch.batch_id.clone(),
        policy_version: policy.policy_version.clone(),
        logical_time_ms: U64Str(batch_time_ms),
        echo_tick_before: U64Str(echo_tick_before),
        echo_tick_after: U64Str(echo_tick_after),
        is_branch_activation: false,
        pre_root_hex: pre_root_hex.clone(),
        post_root_hex: post_root_hex.clone(),
        room_mutated: pre_root_hex != post_root_hex,
        milestone_tag,
        summary,
        candidate_outcomes: outcomes,
        observed_accesses,
        pairwise_independence,
        native_echo,
        issued_work,
    })
}

/// Runs the explicit §7 child Branch Activation step at `parent_time_ms` before admitting child input.
///
/// # Errors
///
/// Returns [`KernelError`] if state reading or `Engine::commit_with_state` fails.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "pre-Milestone-1 room admission pipeline tracked in baseline decomposition issue"
)]
pub fn run_branch_activation_step(
    warp_id: WarpId,
    engine: &mut Engine,
    state: &mut WorldlineState,
    child_worldline_id: &str,
    next_cut_index: usize,
    parent_cut_id: &str,
    parent_time_ms: u64,
    participant_ids: &[String],
    policy: &FloorPolicy,
    ids: &mut IdAllocator,
    ledger: &mut EvidenceLedger,
) -> Result<StepDecisionRecord, KernelError> {
    let cut_id = format_cut_id(child_worldline_id, next_cut_index);
    let pre_root_hex = hex32(&state.state_root());
    let echo_tick_before = state.current_tick().as_u64();

    let pre_room = {
        let store = state
            .store(&warp_id)
            .ok_or_else(|| KernelError::EngineFailure {
                stage: "branch_activation_read",
                detail: "missing root GraphStore".to_owned(),
            })?;
        RoomSnapshot::read_from_store(store, participant_ids)?
    };

    let mut admitted_envelopes = Vec::new();
    let mut issued_work = Vec::new();
    let mut summary = format!(
        "activated child branch {child_worldline_id} from {parent_cut_id} (quiescent prefix)"
    );

    if let Some(parent_round) = &pre_room.active_round {
        let child_round_id = ids.alloc_round(child_worldline_id);
        ledger.node_labels.insert(
            hex32(&round_node_id(&child_round_id).0),
            format!("round:{child_round_id}"),
        );
        let mut slots = Vec::with_capacity(parent_round.slot_ids.len());
        let mut any_pending = false;

        for parent_sid in &parent_round.slot_ids {
            if let Some(pslot) = pre_room.active_slots.get(parent_sid) {
                let child_sid = format!("{child_round_id}-slot-{}", pslot.agent_id);
                ledger.node_labels.insert(
                    hex32(&slot_node_id(&child_sid).0),
                    format!("slot:{child_round_id}:{}", pslot.agent_id),
                );
                let obs_id = if pslot.state == BidSlotState::Pending {
                    any_pending = true;
                    let oid = ids.alloc_observation(child_worldline_id, "bid");
                    if let Some(agent_info) = pre_room.participant(&pslot.agent_id) {
                        let obs = pre_room.assemble_observation(
                            oid.clone(),
                            ObservationPurpose::Bid,
                            child_worldline_id,
                            &cut_id,
                            next_cut_index.saturating_sub(1),
                            parent_time_ms,
                            agent_info,
                            None,
                            policy,
                        );
                        ledger.observations.insert(oid.clone(), obs);
                    }
                    issued_work.push(IssuedWorkRequest::SolicitBid {
                        round_id: child_round_id.clone(),
                        slot_id: child_sid.clone(),
                        agent_id: pslot.agent_id.clone(),
                        epoch: U64Str(parent_round.epoch),
                        bid_observation_id: oid.clone(),
                        deadline_ms: U64Str(parent_round.bid_deadline_ms),
                    });
                    oid
                } else {
                    pslot.bid_observation_id.clone()
                };
                slots.push(ReissuedSlotSpec {
                    child_slot_id: child_sid,
                    parent_slot_id: pslot.slot_id.clone(),
                    agent_id: pslot.agent_id.clone(),
                    seat: pslot.seat,
                    bid_observation_id: obs_id,
                    state: pslot.state.clone(),
                });
            }
        }

        let next_deadline_ms = if any_pending {
            Some(parent_round.bid_deadline_ms)
        } else {
            None
        };
        issued_work.push(IssuedWorkRequest::ScheduleWake {
            reason: if any_pending {
                "bid_deadline".to_owned()
            } else {
                "round_ready".to_owned()
            },
            wake_at_ms: U64Str(next_deadline_ms.unwrap_or(parent_time_ms)),
        });

        let env = make_engine_ingress(
            child_worldline_id,
            OP_ACTIVATE_BRANCH,
            &ActivateBranchVars::ReissueRound {
                parent_time_ms,
                parent_round_id: parent_round.round_id.clone(),
                child_round_id: child_round_id.clone(),
                opened_at_ms: parent_round.opened_at_ms,
                bid_deadline_ms: parent_round.bid_deadline_ms,
                threshold_tenths: parent_round.threshold_tenths,
                slots,
                next_deadline_ms,
            },
        )?;
        admitted_envelopes.push(("cand-branch-activate".to_owned(), CMD_ACTIVATE_BRANCH, env));
        summary = format!(
            "activated {child_worldline_id}: retired parent round {} & reissued {child_round_id}",
            parent_round.round_id
        );
    } else if let Some(parent_lease) = &pre_room.active_lease {
        if let Some(le) = ledger.leases.get_mut(&parent_lease.lease_id) {
            le.status = "retired_on_fork".to_owned();
            le.ended_at_cut_id = Some(cut_id.clone());
        }
        if let Some(pinv) = &pre_room.active_invocation
            && let Some(ie) = ledger.invocations.get_mut(&pinv.invocation_id)
        {
            ie.status = "retired_on_fork".to_owned();
            ie.ended_at_cut_id = Some(cut_id.clone());
        }

        let child_lease_id = ids.alloc_lease(child_worldline_id);
        ledger.node_labels.insert(
            hex32(&lease_node_id(&child_lease_id).0),
            format!("lease:{child_lease_id}"),
        );

        let reissued_invocation = if let Some(pinv) = &pre_room.active_invocation {
            let child_inv_id = ids.alloc_invocation(child_worldline_id);
            ledger.node_labels.insert(
                hex32(&invocation_node_id(&child_inv_id).0),
                format!("inv:{child_inv_id}"),
            );
            let direct_origin = match &parent_lease.basis {
                LeaseGrantBasis::DirectRequest {
                    origin_message_id, ..
                } => Some(origin_message_id.as_str()),
                LeaseGrantBasis::ResolvedRound { .. } => None,
            };
            let child_obs_id = ids.alloc_observation(child_worldline_id, "gen");
            if let Some(holder_info) = pre_room.participant(&parent_lease.holder_agent_id) {
                let obs = pre_room.assemble_observation(
                    child_obs_id.clone(),
                    ObservationPurpose::Generation,
                    child_worldline_id,
                    &cut_id,
                    next_cut_index.saturating_sub(1),
                    parent_time_ms,
                    holder_info,
                    direct_origin,
                    policy,
                );
                ledger.observations.insert(child_obs_id.clone(), obs);
            }
            ledger.invocations.insert(
                child_inv_id.clone(),
                InvocationEvidenceRecord {
                    invocation_id: child_inv_id.clone(),
                    worldline_id: child_worldline_id.to_owned(),
                    lease_id: child_lease_id.clone(),
                    award_decision_id: parent_lease.award_decision_id.clone(),
                    expected_epoch: U64Str(pinv.epoch),
                    holder_agent_id: pinv.holder_agent_id.clone(),
                    generation_observation_id: child_obs_id.clone(),
                    issued_at_ms: U64Str(pinv.issued_at_ms),
                    generation_deadline_ms: U64Str(pinv.generation_deadline_ms),
                    reissued_from_invocation_id: Some(pinv.invocation_id.clone()),
                    status: "outstanding".to_owned(),
                    published_message_id: None,
                    ended_at_cut_id: None,
                    ended_by_submission_id: None,
                    ended_by_message_id: None,
                },
            );
            issued_work.push(IssuedWorkRequest::InvokeGeneration {
                invocation_id: child_inv_id.clone(),
                lease_id: child_lease_id.clone(),
                agent_id: pinv.holder_agent_id.clone(),
                epoch: U64Str(pinv.epoch),
                generation_observation_id: child_obs_id.clone(),
                deadline_ms: U64Str(pinv.generation_deadline_ms),
            });
            issued_work.push(IssuedWorkRequest::ScheduleWake {
                reason: "generation_deadline".to_owned(),
                wake_at_ms: U64Str(pinv.generation_deadline_ms),
            });
            Some((
                pinv.invocation_id.clone(),
                child_inv_id,
                child_obs_id,
                pinv.issued_at_ms,
                pinv.generation_deadline_ms,
            ))
        } else {
            issued_work.push(IssuedWorkRequest::ScheduleWake {
                reason: "typing_deadline".to_owned(),
                wake_at_ms: U64Str(parent_lease.typing_deadline_ms),
            });
            None
        };

        let child_inv_for_lease = reissued_invocation.as_ref().map(|t| t.1.clone());
        ledger.leases.insert(
            child_lease_id.clone(),
            LeaseEvidenceRecord {
                lease_id: child_lease_id.clone(),
                worldline_id: child_worldline_id.to_owned(),
                epoch: U64Str(parent_lease.epoch),
                holder_agent_id: parent_lease.holder_agent_id.clone(),
                award_decision_id: parent_lease.award_decision_id.clone(),
                request_id: match &parent_lease.basis {
                    LeaseGrantBasis::DirectRequest { request_id, .. } => Some(request_id.clone()),
                    LeaseGrantBasis::ResolvedRound { .. } => None,
                },
                round_id: match &parent_lease.basis {
                    LeaseGrantBasis::ResolvedRound { round_id, .. } => Some(round_id.clone()),
                    LeaseGrantBasis::DirectRequest { .. } => None,
                },
                granted_at_ms: U64Str(parent_lease.granted_at_ms),
                jitter_ms: U64Str(parent_lease.jitter_ms),
                typing_deadline_ms: U64Str(parent_lease.typing_deadline_ms),
                invocation_id: child_inv_for_lease.clone(),
                reissued_from_lease_id: Some(parent_lease.lease_id.clone()),
                status: pre_room.floor.phase.as_str().to_owned(),
                ended_at_cut_id: None,
                ended_by_submission_id: None,
                ended_by_message_id: None,
            },
        );

        let env = make_engine_ingress(
            child_worldline_id,
            OP_ACTIVATE_BRANCH,
            &ActivateBranchVars::ReissueLease {
                parent_time_ms,
                child_worldline_id: child_worldline_id.to_owned(),
                parent_lease_id: parent_lease.lease_id.clone(),
                child_lease_id: child_lease_id.clone(),
                holder_agent_id: parent_lease.holder_agent_id.clone(),
                award_decision_id: parent_lease.award_decision_id.clone(),
                basis: parent_lease.basis.clone(),
                granted_at_ms: parent_lease.granted_at_ms,
                jitter_ms: parent_lease.jitter_ms,
                typing_deadline_ms: parent_lease.typing_deadline_ms,
                reissued_invocation,
            },
        )?;
        admitted_envelopes.push(("cand-branch-activate".to_owned(), CMD_ACTIVATE_BRANCH, env));
        summary = match child_inv_for_lease {
            Some(cid) => format!(
                "activated {child_worldline_id}: retired parent invocation & reissued {child_lease_id} + {cid}"
            ),
            None => format!(
                "activated {child_worldline_id}: rebound parent typing lease {} -> {child_lease_id}",
                parent_lease.lease_id
            ),
        };
    }

    let outcomes = vec![CandidateOutcomeRecord {
        candidate_id: "cand-branch-activate".to_owned(),
        submission_id: None,
        ingress_ordinal: None,
        rank: 0,
        kind: "branch_activation".to_owned(),
        actor_id: None,
        label: format!("activate {child_worldline_id} @ {parent_cut_id}"),
        invocation_id: None,
        slot_id: None,
        attempted_text: None,
        fixture_label: None,
        declared_reads: Vec::new(),
        declared_writes: Vec::new(),
        disposition: CandidateDisposition::Accepted {
            effect_summary: summary.clone(),
        },
    }];

    let (post_root_hex, echo_tick_after, observed_accesses, native_echo) =
        if admitted_envelopes.is_empty() {
            (pre_root_hex.clone(), echo_tick_before, Vec::new(), None)
        } else {
            commit_admitted_envelopes(warp_id, engine, state, &admitted_envelopes, ledger)?
        };

    Ok(StepDecisionRecord {
        cut_id,
        cut_index: next_cut_index,
        parent_cut_id: Some(parent_cut_id.to_owned()),
        worldline_id: child_worldline_id.to_owned(),
        batch_id: format!("branch-activate:{child_worldline_id}"),
        policy_version: policy.policy_version.clone(),
        logical_time_ms: U64Str(parent_time_ms),
        echo_tick_before: U64Str(echo_tick_before),
        echo_tick_after: U64Str(echo_tick_after),
        is_branch_activation: true,
        pre_root_hex: pre_root_hex.clone(),
        post_root_hex: post_root_hex.clone(),
        room_mutated: pre_root_hex != post_root_hex,
        milestone_tag: "branch_activated".to_owned(),
        summary,
        candidate_outcomes: outcomes,
        observed_accesses,
        pairwise_independence: Vec::new(),
        native_echo,
        issued_work,
    })
}

fn commit_admitted_envelopes(
    warp_id: WarpId,
    engine: &mut Engine,
    state: &mut WorldlineState,
    admitted: &[(String, &'static str, IngressEnvelope)],
    ledger: &mut EvidenceLedger,
) -> Result<
    (
        String,
        u64,
        Vec<crate::evidence::RuleAccessRecord>,
        Option<NativeEchoCommitEvidence>,
    ),
    KernelError,
> {
    let raw_envelopes: Vec<IngressEnvelope> = admitted.iter().map(|(_, _, e)| e.clone()).collect();
    for (cid, _, env) in admitted {
        let ev_node = NodeId(env.ingress_id());
        ledger
            .node_labels
            .insert(hex32(&ev_node.0), format!("ingress:{cid}"));
    }

    // Compute pre-commit declared footprints for each admitted envelope against the pre-commit store
    // after simulating the runtime ingress event attachment read!
    let mut pre_declared_by_scope: BTreeMap<NodeId, (String, &'static str, Footprint)> =
        BTreeMap::new();
    {
        let mut preview_store = state
            .store(&warp_id)
            .cloned()
            .ok_or_else(|| KernelError::EngineFailure {
                stage: "preview_store",
                detail: "missing root GraphStore".to_owned(),
            })?;
        for (cid, rule_name, env) in admitted {
            let ev_node = NodeId(env.ingress_id());
            preview_store.insert_node(
                ev_node,
                warp_core::NodeRecord {
                    ty: crate::schema::ty_id("runtime/ingress/event"),
                },
            );
            let warp_core::IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            preview_store.set_node_attachment(
                ev_node,
                Some(warp_core::AttachmentValue::Atom(
                    warp_core::AtomPayload::new(
                        crate::schema::ty_id(warp_core::inbox::INTENT_ATTACHMENT_TYPE),
                        intent_bytes.clone().into(),
                    ),
                )),
            );
            let view = GraphView::new(&preview_store);
            let fp = compute_rule_footprint(rule_name, view, &ev_node);
            pre_declared_by_scope.insert(ev_node, (cid.clone(), *rule_name, fp));
        }
    }

    let CommitOutcome {
        snapshot,
        receipt,
        patch,
    } = engine
        .commit_with_state(state, &raw_envelopes)
        .map_err(|err| KernelError::EngineFailure {
            stage: "Engine::commit_with_state",
            detail: err.to_string(),
        })?;

    // Read execution footprints from the committed WorldlineState (`worldline_state.rs:741`)!
    let exec_footprints = state.last_execution_footprints();
    let mut access_records = Vec::with_capacity(exec_footprints.len());
    for ef in exec_footprints {
        let posture_str = match ef.posture() {
            ActualFootprintPosture::RecordedAndEnforced => "RecordedAndEnforced",
            ActualFootprintPosture::RecordedWithoutEnforcement => "RecordedWithoutEnforcement",
            ActualFootprintPosture::UnavailableLegacyExecutor => "UnavailableLegacyExecutor",
            ActualFootprintPosture::UnavailableBuildProfile => "UnavailableBuildProfile",
        }
        .to_owned();
        let scope = ef.scope();
        if let Some((cid, rule_name, declared)) = pre_declared_by_scope.get(&scope) {
            let record = build_access_record(
                cid.clone(),
                rule_name,
                &scope,
                posture_str,
                declared,
                ef.actual(),
                &ledger.node_labels,
            );
            if !record.sound {
                return Err(KernelError::FootprintSoundness {
                    rule_name,
                    detail: format!("undeclared accesses: {:?}", record.undeclared_accesses),
                });
            }
            access_records.push(record);
        }
    }

    let mut receipt_entries = Vec::with_capacity(receipt.entries().len());
    for (idx, entry) in receipt.entries().iter().enumerate() {
        let idx_u32 = u32::try_from(idx).unwrap_or(u32::MAX);
        let disp = match entry.disposition {
            TickReceiptDisposition::Applied => "applied".to_owned(),
            TickReceiptDisposition::Rejected(_) => "rejected_footprint_conflict".to_owned(),
        };
        let blockers = receipt.blocked_by(idx).to_vec();
        receipt_entries.push(NativeReceiptEntry {
            entry_index: idx_u32,
            rule_name: rule_name_for_id(&entry.rule_id).to_owned(),
            scope_hash_hex: hex32(&entry.scope_hash),
            scope_label: label_node(&entry.scope.local_id, &ledger.node_labels),
            disposition: disp,
            blocked_by: blockers,
        });
    }

    let patch_ops: Vec<String> = patch
        .ops()
        .iter()
        .map(|op| describe_warp_op(op, &ledger.node_labels))
        .collect();

    let post_root_hex = hex32(&snapshot.state_root);
    let echo_tick_after = state.current_tick().as_u64();
    let native = NativeEchoCommitEvidence {
        tx_id: U64Str(snapshot.tx.value()),
        commit_hash_hex: hex32(&snapshot.hash),
        state_root_hex: post_root_hex.clone(),
        patch_digest_hex: hex32(&patch.digest()),
        plan_digest_hex: hex32(&snapshot.plan_digest),
        decision_digest_hex: hex32(&snapshot.decision_digest),
        rewrites_digest_hex: hex32(&snapshot.rewrites_digest),
        patch_op_count: patch.ops().len(),
        patch_ops,
        receipt_entries,
    };

    Ok((post_root_hex, echo_tick_after, access_records, Some(native)))
}

fn compute_rule_footprint(rule_name: &str, view: GraphView<'_>, scope: &NodeId) -> Footprint {
    match rule_name {
        CMD_POST_HUMAN_MESSAGE => crate::rules::messages::footprint_post_human(view, scope),
        CMD_EVALUATE_DEBOUNCE => crate::rules::bidding::footprint_evaluate_debounce(view, scope),
        CMD_RECORD_BID => crate::rules::bidding::footprint_record_bid(view, scope),
        CMD_RESOLVE_BIDS => crate::rules::bidding::footprint_resolve_bids(view, scope),
        CMD_BEGIN_GENERATION => crate::rules::leases::footprint_begin_generation(view, scope),
        CMD_POST_BOT_REPLY => crate::rules::messages::footprint_post_bot_reply(view, scope),
        CMD_EXPIRE_BIDS => crate::rules::bidding::footprint_expire_bids(view, scope),
        CMD_EXPIRE_LEASE => crate::rules::leases::footprint_expire_lease(view, scope),
        CMD_ACTIVATE_BRANCH => crate::rules::branches::footprint_activate_branch(view, scope),
        _ => Footprint::default(),
    }
}

fn describe_warp_op(op: &WarpOp, node_labels: &BTreeMap<String, String>) -> String {
    match op {
        WarpOp::UpsertNode { node, .. } => {
            format!("UpsertNode({})", label_node(&node.local_id, node_labels))
        }
        WarpOp::DeleteNode { node } => {
            format!("DeleteNode({})", label_node(&node.local_id, node_labels))
        }
        WarpOp::UpsertEdge { record, .. } => format!(
            "UpsertEdge({} -> {})",
            label_node(&record.from, node_labels),
            label_node(&record.to, node_labels)
        ),
        WarpOp::DeleteEdge { from, edge_id, .. } => format!(
            "DeleteEdge(from={}, id={})",
            label_node(from, node_labels),
            &hex32(&edge_id.0)[..10]
        ),
        WarpOp::SetAttachment { key, value } => {
            let verb = if value.is_some() {
                "SetAttachment"
            } else {
                "ClearAttachment"
            };
            match key.owner {
                warp_core::AttachmentOwner::Node(n) => {
                    format!("{verb}({})", label_node(&n.local_id, node_labels))
                }
                warp_core::AttachmentOwner::Edge(e) => {
                    format!("{verb}(edge:{})", &hex32(&e.local_id.0)[..10])
                }
            }
        }
        _ => "WarpInstanceOp".to_owned(),
    }
}

#[allow(
    clippy::result_large_err,
    reason = "RefusalRecord carries complete audit receipt without heap indirection"
)]
fn validate_submission(
    candidate_id: &str,
    env: &SubmissionEnvelope,
    active_worldline_id: &str,
    warp_id: WarpId,
    room: &RoomSnapshot,
) -> Result<PreValidCandidate, CandidateOutcomeRecord> {
    let ordinal = env.ingress_ordinal.0;
    match &env.payload {
        SubmissionPayload::HumanPost { author_id, text } => {
            let is_human = room
                .participant(author_id)
                .is_some_and(|p| p.role == ParticipantRole::Human);
            if !is_human {
                return Err(refusal_record(
                    candidate_id,
                    env,
                    1,
                    "human_post",
                    Some(author_id.clone()),
                    format!("human post by {author_id}"),
                    None,
                    None,
                    None,
                    None,
                    RefusalCode::InvalidActor,
                    format!("participant '{author_id}' is not a registered human speaker"),
                ));
            }
            let mut fp = Footprint::default();
            crate::rules::declare_read_node_and_atom(&mut fp, warp_id, floor_node_id());
            crate::rules::declare_read_node_and_atom(&mut fp, warp_id, transcript_node_id());
            crate::rules::declare_write_atom(&mut fp, warp_id, floor_node_id());
            crate::rules::declare_write_atom(&mut fp, warp_id, transcript_node_id());
            Ok(PreValidCandidate {
                candidate_id: candidate_id.to_owned(),
                submission_id: Some(env.submission_id.clone()),
                ingress_ordinal: Some(ordinal),
                rank: 1,
                subrank: 0,
                kind: "human_post".to_owned(),
                actor_id: Some(author_id.clone()),
                label: format!("{author_id}: \"{}\"", truncate_preview(text, 36)),
                invocation_id: None,
                slot_id: None,
                attempted_text: Some(text.clone()),
                fixture_label: None,
                action: ValidAction::HumanPost {
                    author_id: author_id.clone(),
                    text: text.clone(),
                },
                approx_footprint: fp,
            })
        }
        SubmissionPayload::ExplicitCancel { target, reason } => {
            let valid = match target {
                CancelTarget::ActiveWork => {
                    room.active_round.is_some() || room.active_lease.is_some()
                }
                CancelTarget::MentionRequest { request_id } => {
                    room.requests.contains_key(request_id)
                }
            };
            if !valid {
                return Err(refusal_record(
                    candidate_id,
                    env,
                    2,
                    "cancel_or_expiry",
                    None,
                    format!("explicit cancel ({reason})"),
                    None,
                    None,
                    None,
                    None,
                    RefusalCode::NothingToCancel,
                    "no matching active work or pending mention request to cancel".to_owned(),
                ));
            }
            let mut fp = Footprint::default();
            crate::rules::declare_read_node_and_atom(&mut fp, warp_id, floor_node_id());
            crate::rules::declare_write_atom(&mut fp, warp_id, floor_node_id());
            Ok(PreValidCandidate {
                candidate_id: candidate_id.to_owned(),
                submission_id: Some(env.submission_id.clone()),
                ingress_ordinal: Some(ordinal),
                rank: 2,
                subrank: 0,
                kind: "cancel_or_expiry".to_owned(),
                actor_id: None,
                label: format!("cancel ({reason})"),
                invocation_id: None,
                slot_id: None,
                attempted_text: None,
                fixture_label: None,
                action: ValidAction::ExplicitCancel {
                    target: target.clone(),
                    reason: reason.clone(),
                },
                approx_footprint: fp,
            })
        }
        SubmissionPayload::GenerationCompletion {
            worldline_id,
            invocation_id,
            lease_id,
            expected_epoch,
            generation_observation_id,
            actor_id,
            text,
            fixture_label,
        } => {
            let mk_err = |code: RefusalCode, detail: String| {
                refusal_record(
                    candidate_id,
                    env,
                    3,
                    "generation_completion",
                    Some(actor_id.clone()),
                    format!("{actor_id} completion ({invocation_id})"),
                    Some(invocation_id.clone()),
                    None,
                    Some(text.clone()),
                    Some(fixture_label.clone()),
                    code,
                    detail,
                )
            };

            if worldline_id != active_worldline_id {
                return Err(mk_err(
                    RefusalCode::InvalidWorldline,
                    format!(
                        "completion bound to worldline '{worldline_id}', active worldline is '{active_worldline_id}'"
                    ),
                ));
            }
            if expected_epoch.0 < room.floor.epoch {
                return Err(mk_err(
                    RefusalCode::StaleEpoch,
                    format!(
                        "completion expected epoch {}, room moved on to epoch {}",
                        expected_epoch.0, room.floor.epoch
                    ),
                ));
            }
            if expected_epoch.0 > room.floor.epoch {
                return Err(mk_err(
                    RefusalCode::InvalidEpoch,
                    format!(
                        "completion expected future epoch {}, room is at epoch {}",
                        expected_epoch.0, room.floor.epoch
                    ),
                ));
            }
            if room.floor.phase != FloorPhase::Generating {
                return Err(mk_err(
                    RefusalCode::InvalidPhase,
                    format!(
                        "completion requires generating phase, room is in '{}'",
                        room.floor.phase.as_str()
                    ),
                ));
            }
            let Some(active_inv) = &room.active_invocation else {
                return Err(mk_err(
                    RefusalCode::InvalidInvocation,
                    format!("no active invocation owns the floor (attempted '{invocation_id}')"),
                ));
            };
            if &active_inv.invocation_id != invocation_id {
                return Err(mk_err(
                    RefusalCode::InvalidInvocation,
                    format!(
                        "invocation mismatch: expected '{}', received '{invocation_id}'",
                        active_inv.invocation_id
                    ),
                ));
            }
            if &active_inv.lease_id != lease_id {
                return Err(mk_err(
                    RefusalCode::InvalidLease,
                    format!(
                        "lease mismatch: expected '{}', received '{lease_id}'",
                        active_inv.lease_id
                    ),
                ));
            }
            if &active_inv.generation_observation_id != generation_observation_id {
                return Err(mk_err(
                    RefusalCode::InvalidObservation,
                    format!(
                        "observation mismatch: expected '{}', received '{generation_observation_id}'",
                        active_inv.generation_observation_id
                    ),
                ));
            }
            if &active_inv.holder_agent_id != actor_id {
                return Err(mk_err(
                    RefusalCode::InvalidActor,
                    format!(
                        "actor mismatch: lease held by '{}', submitted by '{actor_id}'",
                        active_inv.holder_agent_id
                    ),
                ));
            }

            let mut fp = Footprint::default();
            crate::rules::declare_read_node_and_atom(&mut fp, warp_id, floor_node_id());
            crate::rules::declare_read_node_and_atom(&mut fp, warp_id, transcript_node_id());
            crate::rules::declare_read_node_and_atom(
                &mut fp,
                warp_id,
                invocation_node_id(&active_inv.invocation_id),
            );
            crate::rules::declare_write_atom(&mut fp, warp_id, floor_node_id());
            crate::rules::declare_write_atom(&mut fp, warp_id, transcript_node_id());
            crate::rules::declare_write_atom(
                &mut fp,
                warp_id,
                invocation_node_id(&active_inv.invocation_id),
            );
            Ok(PreValidCandidate {
                candidate_id: candidate_id.to_owned(),
                submission_id: Some(env.submission_id.clone()),
                ingress_ordinal: Some(ordinal),
                rank: 3,
                subrank: 0,
                kind: "generation_completion".to_owned(),
                actor_id: Some(actor_id.clone()),
                label: format!("{actor_id} reply: \"{}\"", truncate_preview(text, 34)),
                invocation_id: Some(invocation_id.clone()),
                slot_id: None,
                attempted_text: Some(text.clone()),
                fixture_label: Some(fixture_label.clone()),
                action: ValidAction::AcceptReply {
                    actor_id: actor_id.clone(),
                    text: text.clone(),
                    fixture_label: fixture_label.clone(),
                },
                approx_footprint: fp,
            })
        }
        SubmissionPayload::BidResult {
            worldline_id,
            round_id,
            slot_id,
            actor_id,
            expected_epoch,
            bid_observation_id,
            bid,
            fixture_label,
        } => {
            let mk_err = |code: RefusalCode, detail: String| {
                refusal_record(
                    candidate_id,
                    env,
                    5,
                    "bid_result",
                    Some(actor_id.clone()),
                    format!("{actor_id} bid on {slot_id}"),
                    None,
                    Some(slot_id.clone()),
                    None,
                    Some(fixture_label.clone()),
                    code,
                    detail,
                )
            };

            if worldline_id != active_worldline_id {
                return Err(mk_err(
                    RefusalCode::InvalidWorldline,
                    format!(
                        "bid bound to worldline '{worldline_id}', active worldline is '{active_worldline_id}'"
                    ),
                ));
            }
            if expected_epoch.0 < room.floor.epoch {
                return Err(mk_err(
                    RefusalCode::StaleEpoch,
                    format!(
                        "bid expected epoch {}, room moved on to epoch {}",
                        expected_epoch.0, room.floor.epoch
                    ),
                ));
            }
            if expected_epoch.0 > room.floor.epoch {
                return Err(mk_err(
                    RefusalCode::InvalidEpoch,
                    format!(
                        "bid expected future epoch {}, room is at epoch {}",
                        expected_epoch.0, room.floor.epoch
                    ),
                ));
            }
            if room.floor.phase != FloorPhase::Bidding {
                return Err(mk_err(
                    RefusalCode::InvalidPhase,
                    format!(
                        "bid requires bidding phase, room is in '{}'",
                        room.floor.phase.as_str()
                    ),
                ));
            }
            let Some(active_round) = &room.active_round else {
                return Err(mk_err(
                    RefusalCode::InvalidRound,
                    "no active bid round on floor".to_owned(),
                ));
            };
            if &active_round.round_id != round_id {
                return Err(mk_err(
                    RefusalCode::InvalidRound,
                    format!(
                        "round mismatch: active '{}', received '{round_id}'",
                        active_round.round_id
                    ),
                ));
            }
            let Some(slot) = room.active_slots.get(slot_id) else {
                return Err(mk_err(
                    RefusalCode::InvalidSlot,
                    format!("unknown slot '{slot_id}' in round '{round_id}'"),
                ));
            };
            if slot.state != BidSlotState::Pending {
                return Err(mk_err(
                    RefusalCode::InvalidSlot,
                    format!("slot '{slot_id}' is already settled ({:?})", slot.state),
                ));
            }
            if let SubmittedBidValue::Score { score_tenths } = bid
                && *score_tenths > 100
            {
                return Err(mk_err(
                    RefusalCode::InvalidSlot,
                    format!("bid score {score_tenths} exceeds maximum 100 tenths"),
                ));
            }
            if &slot.bid_observation_id != bid_observation_id {
                return Err(mk_err(
                    RefusalCode::InvalidObservation,
                    format!(
                        "bid observation mismatch: expected '{}', received '{bid_observation_id}'",
                        slot.bid_observation_id
                    ),
                ));
            }
            if &slot.agent_id != actor_id {
                return Err(mk_err(
                    RefusalCode::InvalidActor,
                    format!(
                        "slot '{slot_id}' belongs to '{}', submitted by '{actor_id}'",
                        slot.agent_id
                    ),
                ));
            }

            let mut fp = Footprint::default();
            let fl_node = floor_node_id();
            let rnode = round_node_id(round_id);
            let snode = slot_node_id(slot_id);
            crate::rules::declare_read_node_and_atom(&mut fp, warp_id, fl_node);
            crate::rules::declare_read_node_and_atom(&mut fp, warp_id, rnode);
            crate::rules::declare_read_node_and_atom(&mut fp, warp_id, snode);
            crate::rules::declare_write_atom(&mut fp, warp_id, snode);

            let bid_lbl = match bid {
                SubmittedBidValue::Pass => format!("{actor_id}: PASS"),
                SubmittedBidValue::Score { score_tenths } => {
                    format!("{actor_id}: SCORE {score_tenths}")
                }
            };
            Ok(PreValidCandidate {
                candidate_id: candidate_id.to_owned(),
                submission_id: Some(env.submission_id.clone()),
                ingress_ordinal: Some(ordinal),
                rank: 5,
                subrank: 0,
                kind: "bid_result".to_owned(),
                actor_id: Some(actor_id.clone()),
                label: bid_lbl,
                invocation_id: None,
                slot_id: Some(slot_id.clone()),
                attempted_text: None,
                fixture_label: Some(fixture_label.clone()),
                action: ValidAction::RecordBid {
                    round_id: round_id.clone(),
                    slot_id: slot_id.clone(),
                    actor_id: actor_id.clone(),
                    expected_epoch: expected_epoch.0,
                    bid: *bid,
                },
                approx_footprint: fp,
            })
        }
    }
}

fn append_due_candidates(
    room: &RoomSnapshot,
    batch_time_ms: u64,
    warp_id: WarpId,
    pre_valid: &mut Vec<PreValidCandidate>,
) {
    let fl_node = floor_node_id();
    match room.floor.phase {
        FloorPhase::Debouncing => {
            if room.floor.deadline_ms.is_some_and(|d| batch_time_ms >= d) {
                let mut fp = Footprint::default();
                crate::rules::declare_read_node_and_atom(&mut fp, warp_id, fl_node);
                crate::rules::declare_write_atom(&mut fp, warp_id, fl_node);
                pre_valid.push(PreValidCandidate {
                    candidate_id: "cand-due-debounce".to_owned(),
                    submission_id: None,
                    ingress_ordinal: None,
                    rank: 4,
                    subrank: 0,
                    kind: "due_floor_transition".to_owned(),
                    actor_id: None,
                    label: "debounce deadline due".to_owned(),
                    invocation_id: None,
                    slot_id: None,
                    attempted_text: None,
                    fixture_label: None,
                    action: ValidAction::DebounceDue,
                    approx_footprint: fp,
                });
            }
        }
        FloorPhase::Bidding => {
            if let Some(round) = &room.active_round {
                let pending_slots: Vec<String> = round
                    .slot_ids
                    .iter()
                    .filter(|sid| {
                        room.active_slots
                            .get(*sid)
                            .is_some_and(|s| s.state == BidSlotState::Pending)
                    })
                    .cloned()
                    .collect();

                if pending_slots.is_empty() {
                    let mut fp = Footprint::default();
                    crate::rules::declare_read_node_and_atom(&mut fp, warp_id, fl_node);
                    crate::rules::declare_write_atom(&mut fp, warp_id, fl_node);
                    pre_valid.push(PreValidCandidate {
                        candidate_id: "cand-due-resolve-round".to_owned(),
                        submission_id: None,
                        ingress_ordinal: None,
                        rank: 4,
                        subrank: 1,
                        kind: "due_floor_transition".to_owned(),
                        actor_id: None,
                        label: format!("resolve complete round {}", round.round_id),
                        invocation_id: None,
                        slot_id: None,
                        attempted_text: None,
                        fixture_label: None,
                        action: ValidAction::CompleteRound,
                        approx_footprint: fp,
                    });
                } else if batch_time_ms >= round.bid_deadline_ms {
                    let mut fp = Footprint::default();
                    crate::rules::declare_read_node_and_atom(&mut fp, warp_id, fl_node);
                    crate::rules::declare_write_atom(&mut fp, warp_id, fl_node);
                    for sid in &pending_slots {
                        let snode = slot_node_id(sid);
                        crate::rules::declare_read_node_and_atom(&mut fp, warp_id, snode);
                        crate::rules::declare_write_atom(&mut fp, warp_id, snode);
                    }
                    pre_valid.push(PreValidCandidate {
                        candidate_id: "cand-due-bid-expiry".to_owned(),
                        submission_id: None,
                        ingress_ordinal: None,
                        rank: 2,
                        subrank: 1,
                        kind: "cancel_or_expiry".to_owned(),
                        actor_id: None,
                        label: format!("bid deadline due ({} ms)", round.bid_deadline_ms),
                        invocation_id: None,
                        slot_id: None,
                        attempted_text: None,
                        fixture_label: None,
                        action: ValidAction::ExpireBids,
                        approx_footprint: fp,
                    });
                }
            }
        }
        FloorPhase::Typing => {
            if let Some(lease) = &room.active_lease
                && batch_time_ms >= lease.typing_deadline_ms
            {
                let mut fp = Footprint::default();
                crate::rules::declare_read_node_and_atom(&mut fp, warp_id, fl_node);
                crate::rules::declare_write_atom(&mut fp, warp_id, fl_node);
                pre_valid.push(PreValidCandidate {
                    candidate_id: "cand-due-typing".to_owned(),
                    submission_id: None,
                    ingress_ordinal: None,
                    rank: 4,
                    subrank: 2,
                    kind: "due_floor_transition".to_owned(),
                    actor_id: Some(lease.holder_agent_id.clone()),
                    label: format!("typing deadline due ({})", lease.holder_agent_id),
                    invocation_id: None,
                    slot_id: None,
                    attempted_text: None,
                    fixture_label: None,
                    action: ValidAction::TypingDue,
                    approx_footprint: fp,
                });
            }
        }
        FloorPhase::Generating => {
            if let Some(inv) = &room.active_invocation
                && batch_time_ms >= inv.generation_deadline_ms
            {
                let mut fp = Footprint::default();
                crate::rules::declare_read_node_and_atom(&mut fp, warp_id, fl_node);
                crate::rules::declare_write_atom(&mut fp, warp_id, fl_node);
                crate::rules::declare_write_atom(
                    &mut fp,
                    warp_id,
                    invocation_node_id(&inv.invocation_id),
                );
                pre_valid.push(PreValidCandidate {
                    candidate_id: "cand-due-gen-expiry".to_owned(),
                    submission_id: None,
                    ingress_ordinal: None,
                    rank: 2,
                    subrank: 2,
                    kind: "cancel_or_expiry".to_owned(),
                    actor_id: Some(inv.holder_agent_id.clone()),
                    label: format!(
                        "generation deadline due ({} @ {} ms)",
                        inv.invocation_id, inv.generation_deadline_ms
                    ),
                    invocation_id: Some(inv.invocation_id.clone()),
                    slot_id: None,
                    attempted_text: None,
                    fixture_label: None,
                    action: ValidAction::ExpireGeneration,
                    approx_footprint: fp,
                });
            }
        }
        FloorPhase::Idle => {}
    }
}

type PreparedHumanEnvelope = (
    IngressEnvelope,
    Vec<IssuedWorkRequest>,
    String,
    String,
    BTreeMap<String, String>,
);

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "pre-Milestone-1 room admission pipeline tracked in baseline decomposition issue"
)]
fn prepare_human_envelope(
    worldline_id: &str,
    cut_id: &str,
    batch_time_ms: u64,
    pre_room: &RoomSnapshot,
    winners: &[PreValidCandidate],
    policy: &FloorPolicy,
    ids: &mut IdAllocator,
    ledger: &mut EvidenceLedger,
) -> Result<PreparedHumanEnvelope, KernelError> {
    let known_agents: Vec<String> = pre_room
        .agents()
        .into_iter()
        .map(|p| p.participant_id.clone())
        .collect();

    let mut next_seq = pre_room.transcript_count;
    let mut next_epoch = pre_room.floor.epoch;
    let mut entries = Vec::with_capacity(winners.len());
    let mut effects = BTreeMap::new();

    // Carry over live request queue, unsuspending any suspended requests.
    let mut unsuspended_ids = Vec::new();
    let mut queue_items: Vec<(String, i64, RequestNodeState)> = pre_room
        .floor
        .request_queue
        .iter()
        .filter_map(|rid| pre_room.requests.get(rid))
        .map(|r| {
            let st = if r.state == RequestNodeState::Suspended {
                unsuspended_ids.push(r.request_id.clone());
                if let Some(ev) = ledger.requests.get_mut(&r.request_id) {
                    ev.status = "pending".to_owned();
                }
                RequestNodeState::Pending
            } else {
                r.state
            };
            (r.request_id.clone(), r.order_key, st)
        })
        .collect();

    let mut requeued_front_request = None;
    if let Some(lease) = &pre_room.active_lease
        && let LeaseGrantBasis::DirectRequest { request_id, .. } = &lease.basis
    {
        let front_key = queue_items
            .iter()
            .map(|(_, k, _)| *k)
            .min()
            .unwrap_or(0)
            .saturating_sub(1);
        for item in &mut queue_items {
            if &item.0 == request_id {
                item.1 = front_key;
                item.2 = RequestNodeState::Pending;
            }
        }
        if let Some(ev) = ledger.requests.get_mut(request_id) {
            ev.status = "pending".to_owned();
        }
        requeued_front_request = Some((request_id.clone(), front_key));
    }

    let mut first_msg_id = String::new();
    let mut first_sub_id = String::new();

    for (idx, cand) in winners.iter().enumerate() {
        if let ValidAction::HumanPost { author_id, text } = &cand.action {
            next_seq = next_seq
                .checked_add(1)
                .ok_or(KernelError::ArithmeticOverflow {
                    field: "transcript_count",
                })?;
            next_epoch = next_epoch
                .checked_add(1)
                .ok_or(KernelError::ArithmeticOverflow {
                    field: "floor.epoch",
                })?;
            let msg_id = format!("m{next_seq}");
            let sub_id = cand
                .submission_id
                .clone()
                .unwrap_or_else(|| cand.candidate_id.clone());
            if idx == 0 {
                first_msg_id.clone_from(&msg_id);
                first_sub_id.clone_from(&sub_id);
            }
            ledger.node_labels.insert(
                hex32(&message_node_id(&msg_id).0),
                format!("msg:{msg_id}"),
            );

            let mentions = extract_agent_mentions(text, &known_agents);
            let mut new_requests = Vec::with_capacity(mentions.len());
            for target in &mentions {
                let req_id = ids.alloc_request(worldline_id);
                let order_key = ids.alloc_back_order_key();
                ledger.node_labels.insert(
                    hex32(&request_node_id(&req_id).0),
                    format!("req:{req_id}->{target}"),
                );
                ledger.requests.insert(
                    req_id.clone(),
                    RequestEvidenceRecord {
                        request_id: req_id.clone(),
                        worldline_id: worldline_id.to_owned(),
                        target_agent_id: target.clone(),
                        origin_message_id: msg_id.clone(),
                        origin_submission_id: sub_id.clone(),
                        reissued_from_request_id: None,
                        status: "pending".to_owned(),
                        fulfilled_by_message_id: None,
                        ended_at_cut_id: None,
                    },
                );
                queue_items.push((req_id.clone(), order_key, RequestNodeState::Pending));
                new_requests.push((req_id, order_key, target.clone()));
            }

            effects.insert(
                cand.candidate_id.clone(),
                format!("published {msg_id} at epoch {next_epoch}"),
            );
            entries.push(AdmittedHumanEntry {
                message_id: msg_id,
                seq: next_seq,
                epoch_at_post: next_epoch,
                author_id: author_id.clone(),
                text: text.clone(),
                submission_id: sub_id,
                mentioned_agents: mentions,
                new_requests,
            });
        }
    }

    // Record retirement of interrupted active lease / invocation in EvidenceLedger!
    if let Some(lease) = &pre_room.active_lease {
        if let Some(le) = ledger.leases.get_mut(&lease.lease_id) {
            le.status = "canceled_by_human".to_owned();
            le.ended_at_cut_id = Some(cut_id.to_owned());
            le.ended_by_submission_id = Some(first_sub_id.clone());
            le.ended_by_message_id = Some(first_msg_id.clone());
        }
        if let Some(inv) = &pre_room.active_invocation
            && let Some(ie) = ledger.invocations.get_mut(&inv.invocation_id)
        {
            ie.status = "canceled_by_human".to_owned();
            ie.ended_at_cut_id = Some(cut_id.to_owned());
            ie.ended_by_submission_id = Some(first_sub_id);
            ie.ended_by_message_id = Some(first_msg_id);
        }
    }

    queue_items.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let next_request_queue: Vec<String> = queue_items.iter().map(|i| i.0.clone()).collect();
    let has_pending = queue_items
        .iter()
        .any(|(_, _, st)| *st == RequestNodeState::Pending);

    let (next_phase, next_deadline_ms, work) = if known_agents.is_empty() {
        (FloorPhase::Idle, None, Vec::new())
    } else {
        let dur = if has_pending {
            policy.request_debounce_ms.0
        } else {
            policy.human_debounce_ms.0
        };
        let wake = batch_time_ms
            .checked_add(dur)
            .ok_or(KernelError::ArithmeticOverflow {
                field: "human_debounce_deadline",
            })?;
        (
            FloorPhase::Debouncing,
            Some(wake),
            vec![IssuedWorkRequest::ScheduleWake {
                reason: "debounce".to_owned(),
                wake_at_ms: U64Str(wake),
            }],
        )
    };

    let last_msg_id = entries
        .last()
        .map_or_else(String::new, |e| e.message_id.clone());
    let summary = if entries.len() == 1 {
        format!(
            "{} posted {} (epoch -> {next_epoch})",
            entries[0].author_id, last_msg_id
        )
    } else {
        format!(
            "folded {} human posts ending at {last_msg_id} (epoch -> {next_epoch})",
            entries.len()
        )
    };
    let ms_tag = if pre_room.active_invocation.is_some() {
        "human_interrupt".to_owned()
    } else {
        "human_post".to_owned()
    };

    let env = make_engine_ingress(
        worldline_id,
        OP_POST_HUMAN_MESSAGE,
        &PostHumanVars {
            batch_time_ms,
            entries,
            requeued_front_request,
            unsuspended_request_ids: unsuspended_ids,
            next_request_queue,
            next_phase,
            next_deadline_ms,
        },
    )?;
    Ok((env, work, ms_tag, summary, effects))
}

fn prepare_rank2_envelope(
    worldline_id: &str,
    cut_id: &str,
    batch_time_ms: u64,
    pre_room: &RoomSnapshot,
    winner: &PreValidCandidate,
    policy: &FloorPolicy,
    ledger: &mut EvidenceLedger,
) -> Result<
    (
        &'static str,
        IngressEnvelope,
        Vec<IssuedWorkRequest>,
        String,
        String,
    ),
    KernelError,
> {
    match &winner.action {
        ValidAction::ExpireBids => {
            let round = pre_room
                .active_round
                .as_ref()
                .ok_or_else(|| KernelError::EngineFailure {
                    stage: "prepare_expire_bids",
                    detail: "missing active round".to_owned(),
                })?;
            let mut timed_out_slot_ids = Vec::new();
            let mut timed_out_agents = Vec::new();
            for sid in &round.slot_ids {
                if let Some(s) = pre_room.active_slots.get(sid)
                    && s.state == BidSlotState::Pending
                {
                    timed_out_slot_ids.push(sid.clone());
                    timed_out_agents.push(s.agent_id.clone());
                }
            }
            let env = make_engine_ingress(
                worldline_id,
                OP_EXPIRE_BIDS,
                &ExpireBidsVars {
                    batch_time_ms,
                    round_id: round.round_id.clone(),
                    timed_out_slot_ids,
                },
            )?;
            let summary = format!(
                "bid deadline elapsed for {}; timed out [{}]",
                round.round_id,
                timed_out_agents.join(", ")
            );
            Ok((
                CMD_EXPIRE_BIDS,
                env,
                vec![IssuedWorkRequest::ScheduleWake {
                    reason: "round_ready".to_owned(),
                    wake_at_ms: U64Str(batch_time_ms),
                }],
                "bid_timeout".to_owned(),
                summary,
            ))
        }
        ValidAction::ExpireGeneration => {
            prepare_retire_work_envelope(
                worldline_id,
                cut_id,
                batch_time_ms,
                pre_room,
                "expired",
                true,
                None,
                policy,
                ledger,
            )
        }
        ValidAction::ExplicitCancel { target, reason } => match target {
            CancelTarget::ActiveWork => {
                let (rule, env, work, tag, base_summary) = prepare_retire_work_envelope(
                    worldline_id,
                    cut_id,
                    batch_time_ms,
                    pre_room,
                    "canceled_explicitly",
                    true,
                    None,
                    policy,
                    ledger,
                )?;
                Ok((rule, env, work, tag, format!("{base_summary} ({reason})")))
            }
            CancelTarget::MentionRequest { request_id } => {
                let owns_active = pre_room.active_lease.as_ref().is_some_and(|l| {
                    matches!(&l.basis, LeaseGrantBasis::DirectRequest { request_id: rid, .. } if rid == request_id)
                });
                if owns_active {
                    let (rule, env, work, tag, base_summary) = prepare_retire_work_envelope(
                        worldline_id,
                        cut_id,
                        batch_time_ms,
                        pre_room,
                        "canceled_explicitly",
                        true,
                        Some(request_id.as_str()),
                        policy,
                        ledger,
                    )?;
                    Ok((rule, env, work, tag, format!("{base_summary} ({reason})")))
                } else {
                    if let Some(ev) = ledger.requests.get_mut(request_id) {
                        ev.status = "canceled".to_owned();
                        ev.ended_at_cut_id = Some(cut_id.to_owned());
                    }
                    let remaining: Vec<String> = pre_room
                        .floor
                        .request_queue
                        .iter()
                        .filter(|id| *id != request_id)
                        .cloned()
                        .collect();
                    let env = make_engine_ingress(
                        worldline_id,
                        OP_EXPIRE_LEASE,
                        &ExpireLeaseVars {
                            batch_time_ms,
                            retire_active_work: false,
                            cancel_request_id: Some(request_id.clone()),
                            remaining_request_queue: remaining,
                            next_phase: pre_room.floor.phase,
                            next_deadline_ms: pre_room.floor.deadline_ms,
                        },
                    )?;
                    Ok((
                        CMD_EXPIRE_LEASE,
                        env,
                        Vec::new(),
                        "request_canceled".to_owned(),
                        format!("explicitly canceled queued request {request_id} ({reason})"),
                    ))
                }
            }
        },
        _ => Err(KernelError::EngineFailure {
            stage: "prepare_rank2_envelope",
            detail: "unexpected non-Rank2 action".to_owned(),
        }),
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "pre-Milestone-1 envelope builder tracked in baseline decomposition issue"
)]
fn prepare_retire_work_envelope(
    worldline_id: &str,
    cut_id: &str,
    batch_time_ms: u64,
    pre_room: &RoomSnapshot,
    terminal_status: &str,
    retire_active_work: bool,
    explicit_req: Option<&str>,
    policy: &FloorPolicy,
    ledger: &mut EvidenceLedger,
) -> Result<
    (
        &'static str,
        IngressEnvelope,
        Vec<IssuedWorkRequest>,
        String,
        String,
    ),
    KernelError,
> {
    let mut cancel_req_id = explicit_req.map(ToOwned::to_owned);
    if let Some(lease) = &pre_room.active_lease {
        if let LeaseGrantBasis::DirectRequest { request_id, .. } = &lease.basis {
            cancel_req_id = Some(request_id.clone());
        }
        if let Some(le) = ledger.leases.get_mut(&lease.lease_id) {
            le.status = terminal_status.to_owned();
            le.ended_at_cut_id = Some(cut_id.to_owned());
        }
        if let Some(inv) = &pre_room.active_invocation
            && let Some(ie) = ledger.invocations.get_mut(&inv.invocation_id)
        {
            ie.status = terminal_status.to_owned();
            ie.ended_at_cut_id = Some(cut_id.to_owned());
        }
    }

    let mut remaining = pre_room.floor.request_queue.clone();
    if let Some(rid) = &cancel_req_id {
        if let Some(ev) = ledger.requests.get_mut(rid) {
            ev.status = "canceled".to_owned();
            ev.ended_at_cut_id = Some(cut_id.to_owned());
        }
        remaining.retain(|id| id != rid);
    }

    let another_eligible = pre_room.floor.consecutive_bots < policy.max_consecutive_bots
        && remaining.iter().any(|rid| {
            pre_room
                .requests
                .get(rid)
                .is_some_and(|r| r.state == RequestNodeState::Pending)
        });

    let (next_phase, next_deadline_ms, work) = if another_eligible {
        let wake = batch_time_ms
            .checked_add(policy.bot_debounce_ms.0)
            .ok_or(KernelError::ArithmeticOverflow {
                field: "retire_bot_debounce",
            })?;
        (
            FloorPhase::Debouncing,
            Some(wake),
            vec![IssuedWorkRequest::ScheduleWake {
                reason: "debounce".to_owned(),
                wake_at_ms: U64Str(wake),
            }],
        )
    } else {
        (FloorPhase::Idle, None, Vec::new())
    };

    let env = make_engine_ingress(
        worldline_id,
        OP_EXPIRE_LEASE,
        &ExpireLeaseVars {
            batch_time_ms,
            retire_active_work,
            cancel_request_id: cancel_req_id,
            remaining_request_queue: remaining,
            next_phase,
            next_deadline_ms,
        },
    )?;
    let tag = if terminal_status == "expired" {
        "generation_expired"
    } else {
        "work_canceled"
    };
    let summary = format!(
        "retired active work ({terminal_status}) -> {}",
        next_phase.as_str()
    );
    Ok((CMD_EXPIRE_LEASE, env, work, tag.to_owned(), summary))
}

fn prepare_rank3_envelope(
    worldline_id: &str,
    cut_id: &str,
    batch_time_ms: u64,
    pre_room: &RoomSnapshot,
    winner: &PreValidCandidate,
    policy: &FloorPolicy,
    ledger: &mut EvidenceLedger,
) -> Result<(IngressEnvelope, Vec<IssuedWorkRequest>, String, String), KernelError> {
    let ValidAction::AcceptReply {
        actor_id,
        text,
        fixture_label,
    } = &winner.action
    else {
        return Err(KernelError::EngineFailure {
            stage: "prepare_rank3_envelope",
            detail: "expected AcceptReply action".to_owned(),
        });
    };
    let lease = pre_room
        .active_lease
        .as_ref()
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "prepare_rank3",
            detail: "missing active lease".to_owned(),
        })?;
    let inv = pre_room
        .active_invocation
        .as_ref()
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "prepare_rank3",
            detail: "missing active invocation".to_owned(),
        })?;

    let seq = pre_room
        .transcript_count
        .checked_add(1)
        .ok_or(KernelError::ArithmeticOverflow {
            field: "transcript_count",
        })?;
    let next_epoch = pre_room
        .floor
        .epoch
        .checked_add(1)
        .ok_or(KernelError::ArithmeticOverflow {
            field: "floor.epoch",
        })?;
    let msg_id = format!("m{seq}");
    ledger.node_labels.insert(
        hex32(&message_node_id(&msg_id).0),
        format!("msg:{msg_id}"),
    );

    let known_agents: Vec<String> = pre_room
        .agents()
        .into_iter()
        .map(|p| p.participant_id.clone())
        .collect();
    let mentioned_agents = extract_agent_mentions(text, &known_agents);

    let mut remaining_queue = pre_room.floor.request_queue.clone();
    let fulfilled_request_id = match &lease.basis {
        LeaseGrantBasis::DirectRequest { request_id, .. } => {
            if let Some(ev) = ledger.requests.get_mut(request_id) {
                ev.status = "fulfilled".to_owned();
                ev.fulfilled_by_message_id = Some(msg_id.clone());
                ev.ended_at_cut_id = Some(cut_id.to_owned());
            }
            remaining_queue.retain(|id| id != request_id);
            Some(request_id.clone())
        }
        LeaseGrantBasis::ResolvedRound { .. } => None,
    };

    if let Some(le) = ledger.leases.get_mut(&lease.lease_id) {
        le.status = "fulfilled".to_owned();
        le.ended_at_cut_id = Some(cut_id.to_owned());
        le.ended_by_message_id = Some(msg_id.clone());
    }
    if let Some(ie) = ledger.invocations.get_mut(&inv.invocation_id) {
        ie.status = "published".to_owned();
        ie.published_message_id = Some(msg_id.clone());
        ie.ended_at_cut_id = Some(cut_id.to_owned());
    }

    let next_bots = pre_room.floor.consecutive_bots.saturating_add(1);
    let hit_cap = next_bots >= policy.max_consecutive_bots;
    let suspend_remaining = hit_cap && !remaining_queue.is_empty();
    if suspend_remaining {
        for rid in &remaining_queue {
            if let Some(ev) = ledger.requests.get_mut(rid) {
                ev.status = "suspended".to_owned();
            }
        }
    }

    let (next_phase, next_deadline_ms, work) = if hit_cap {
        (FloorPhase::Idle, None, Vec::new())
    } else {
        let wake = batch_time_ms
            .checked_add(policy.bot_debounce_ms.0)
            .ok_or(KernelError::ArithmeticOverflow {
                field: "bot_debounce_deadline",
            })?;
        (
            FloorPhase::Debouncing,
            Some(wake),
            vec![IssuedWorkRequest::ScheduleWake {
                reason: "debounce".to_owned(),
                wake_at_ms: U64Str(wake),
            }],
        )
    };

    let sub_id = winner
        .submission_id
        .clone()
        .unwrap_or_else(|| winner.candidate_id.clone());
    let env = make_engine_ingress(
        worldline_id,
        OP_POST_BOT_REPLY,
        &PostBotReplyVars {
            batch_time_ms,
            submission_id: sub_id,
            invocation_id: inv.invocation_id.clone(),
            lease_id: lease.lease_id.clone(),
            award_decision_id: lease.award_decision_id.clone(),
            generation_observation_id: inv.generation_observation_id.clone(),
            message_id: msg_id.clone(),
            seq,
            next_epoch,
            author_id: actor_id.clone(),
            text: text.clone(),
            fixture_label: fixture_label.clone(),
            mentioned_agents,
            fulfilled_request_id,
            remaining_request_queue: remaining_queue,
            next_consecutive_bots: next_bots,
            suspend_remaining_requests: suspend_remaining,
            next_phase,
            next_deadline_ms,
        },
    )?;
    let ms_tag = if hit_cap {
        "bot_reply_ceiling_reached"
    } else {
        "bot_reply_published"
    };
    let summary = format!(
        "{actor_id} published {msg_id} (consecutive_bots={next_bots}, next={})",
        next_phase.as_str()
    );
    Ok((env, work, ms_tag.to_owned(), summary))
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "pre-Milestone-1 room admission pipeline tracked in baseline decomposition issue"
)]
fn prepare_rank4_envelope(
    worldline_id: &str,
    cut_id: &str,
    source_cut_index: usize,
    batch_time_ms: u64,
    jitter_ms: u64,
    pre_room: &RoomSnapshot,
    winner: &PreValidCandidate,
    policy: &FloorPolicy,
    ids: &mut IdAllocator,
    ledger: &mut EvidenceLedger,
) -> Result<
    (
        &'static str,
        IngressEnvelope,
        Vec<IssuedWorkRequest>,
        String,
        String,
    ),
    KernelError,
> {
    let source_cut_id = format_cut_id(worldline_id, source_cut_index);
    match &winner.action {
        ValidAction::DebounceDue => {
            let oldest_pending = pre_room
                .floor
                .request_queue
                .iter()
                .filter_map(|rid| pre_room.requests.get(rid))
                .find(|r| r.state == RequestNodeState::Pending);

            if let Some(req) = oldest_pending {
                let award_id = ids.alloc_award(worldline_id);
                let lease_id = ids.alloc_lease(worldline_id);
                ledger.node_labels.insert(
                    hex32(&lease_node_id(&lease_id).0),
                    format!("lease:{lease_id}"),
                );
                let typing_deadline_ms = batch_time_ms.checked_add(jitter_ms).ok_or(
                    KernelError::ArithmeticOverflow {
                        field: "typing_deadline_ms",
                    },
                )?;
                if let Some(ev) = ledger.requests.get_mut(&req.request_id) {
                    ev.status = "assigned".to_owned();
                }
                ledger.award_decisions.insert(
                    award_id.clone(),
                    AwardDecisionRecord {
                        award_decision_id: award_id.clone(),
                        worldline_id: worldline_id.to_owned(),
                        cut_id: cut_id.to_owned(),
                        epoch: U64Str(pre_room.floor.epoch),
                        decided_at_ms: U64Str(batch_time_ms),
                        winner_agent_id: Some(req.target_agent_id.clone()),
                        granted_lease_id: Some(lease_id.clone()),
                        basis: AwardBasisRecord::DirectRequest {
                            request_id: req.request_id.clone(),
                            target_agent_id: req.target_agent_id.clone(),
                            origin_message_id: req.origin_message_id.clone(),
                            origin_submission_id: req.origin_submission_id.clone(),
                        },
                    },
                );
                ledger.leases.insert(
                    lease_id.clone(),
                    LeaseEvidenceRecord {
                        lease_id: lease_id.clone(),
                        worldline_id: worldline_id.to_owned(),
                        epoch: U64Str(pre_room.floor.epoch),
                        holder_agent_id: req.target_agent_id.clone(),
                        award_decision_id: award_id.clone(),
                        request_id: Some(req.request_id.clone()),
                        round_id: None,
                        granted_at_ms: U64Str(batch_time_ms),
                        jitter_ms: U64Str(jitter_ms),
                        typing_deadline_ms: U64Str(typing_deadline_ms),
                        invocation_id: None,
                        reissued_from_lease_id: None,
                        status: "typing".to_owned(),
                        ended_at_cut_id: None,
                        ended_by_submission_id: None,
                        ended_by_message_id: None,
                    },
                );

                let env = make_engine_ingress(
                    worldline_id,
                    OP_EVALUATE_DEBOUNCE,
                    &EvaluateDebounceVars::GrantDirectRequest {
                        batch_time_ms,
                        request_id: req.request_id.clone(),
                        target_agent_id: req.target_agent_id.clone(),
                        origin_message_id: req.origin_message_id.clone(),
                        award_decision_id: award_id,
                        lease_id: lease_id.clone(),
                        jitter_ms,
                        typing_deadline_ms,
                    },
                )?;
                let summary = format!(
                    "granted direct request {} -> {} ({lease_id})",
                    req.request_id, req.target_agent_id
                );
                Ok((
                    CMD_EVALUATE_DEBOUNCE,
                    env,
                    vec![IssuedWorkRequest::ScheduleWake {
                        reason: "typing_deadline".to_owned(),
                        wake_at_ms: U64Str(typing_deadline_ms),
                    }],
                    "direct_request_granted".to_owned(),
                    summary,
                ))
            } else {
                let round_id = ids.alloc_round(worldline_id);
                ledger.node_labels.insert(
                    hex32(&round_node_id(&round_id).0),
                    format!("round:{round_id}"),
                );
                let bid_deadline_ms = batch_time_ms
                    .checked_add(policy.bid_timeout_ms.0)
                    .ok_or(KernelError::ArithmeticOverflow {
                        field: "bid_deadline_ms",
                    })?;
                let threshold_tenths = policy.threshold_tenths(pre_room.floor.consecutive_bots);

                let agents = pre_room.agents();
                let mut slots = Vec::with_capacity(agents.len());
                let mut work = Vec::with_capacity(agents.len() + 1);
                for agent in &agents {
                    let slot_id = format!("{round_id}-slot-{}", agent.participant_id);
                    ledger.node_labels.insert(
                        hex32(&slot_node_id(&slot_id).0),
                        format!("slot:{round_id}:{}", agent.participant_id),
                    );
                    let obs_id = ids.alloc_observation(worldline_id, "bid");
                    let obs = pre_room.assemble_observation(
                        obs_id.clone(),
                        ObservationPurpose::Bid,
                        worldline_id,
                        &source_cut_id,
                        source_cut_index,
                        batch_time_ms,
                        agent,
                        None,
                        policy,
                    );
                    ledger.observations.insert(obs_id.clone(), obs);
                    work.push(IssuedWorkRequest::SolicitBid {
                        round_id: round_id.clone(),
                        slot_id: slot_id.clone(),
                        agent_id: agent.participant_id.clone(),
                        epoch: U64Str(pre_room.floor.epoch),
                        bid_observation_id: obs_id.clone(),
                        deadline_ms: U64Str(bid_deadline_ms),
                    });
                    slots.push(NewBidSlotSpec {
                        slot_id,
                        agent_id: agent.participant_id.clone(),
                        seat: agent.seat,
                        bid_observation_id: obs_id,
                    });
                }
                work.push(IssuedWorkRequest::ScheduleWake {
                    reason: "bid_deadline".to_owned(),
                    wake_at_ms: U64Str(bid_deadline_ms),
                });
                let slot_count = slots.len();
                let env = make_engine_ingress(
                    worldline_id,
                    OP_EVALUATE_DEBOUNCE,
                    &EvaluateDebounceVars::OpenBidRound {
                        batch_time_ms,
                        round_id: round_id.clone(),
                        bid_deadline_ms,
                        threshold_tenths,
                        slots,
                    },
                )?;
                let summary = format!(
                    "opened {round_id} (threshold={threshold_tenths}, slots={slot_count})"
                );
                Ok((
                    CMD_EVALUATE_DEBOUNCE,
                    env,
                    work,
                    "bid_round_opened".to_owned(),
                    summary,
                ))
            }
        }
        ValidAction::CompleteRound => {
            let round = pre_room
                .active_round
                .as_ref()
                .ok_or_else(|| KernelError::EngineFailure {
                    stage: "prepare_complete_round",
                    detail: "missing active round".to_owned(),
                })?;
            let start_rec = pre_room
                .messages
                .len()
                .saturating_sub(policy.recency_turn_window);
            let recent_msgs = pre_room.messages.get(start_rec..).unwrap_or(&[]);
            let recent_message_ids: Vec<String> =
                recent_msgs.iter().map(|m| m.message_id.clone()).collect();
            let recent_two_authors: Vec<String> =
                recent_msgs.iter().map(|m| m.author_id.clone()).collect();

            let mut evaluations = Vec::with_capacity(round.slot_ids.len());
            let mut best: Option<(u32, u32, String, String)> = None;

            for sid in &round.slot_ids {
                if let Some(slot) = pre_room.active_slots.get(sid) {
                    let penalized = recent_two_authors.iter().any(|a| a == &slot.agent_id);
                    let penalty = if penalized {
                        policy.recency_penalty_tenths
                    } else {
                        0
                    };
                    let (status, sub_id, raw, adj, qual) = match &slot.state {
                        BidSlotState::Pass { submission_id } => (
                            "pass".to_owned(),
                            Some(submission_id.clone()),
                            None,
                            None,
                            false,
                        ),
                        BidSlotState::TimedOut => ("timed_out".to_owned(), None, None, None, false),
                        BidSlotState::Pending => ("pending".to_owned(), None, None, None, false),
                        BidSlotState::Score {
                            score_tenths,
                            submission_id,
                        } => {
                            let adjusted = score_tenths.saturating_sub(penalty);
                            let qualified = adjusted >= round.threshold_tenths;
                            if qualified {
                                let replace = match &best {
                                    None => true,
                                    Some((b_adj, b_seat, _, _)) => {
                                        adjusted > *b_adj
                                            || (adjusted == *b_adj && slot.seat < *b_seat)
                                    }
                                };
                                if replace {
                                    best = Some((
                                        adjusted,
                                        slot.seat,
                                        slot.agent_id.clone(),
                                        slot.slot_id.clone(),
                                    ));
                                }
                            }
                            (
                                "score".to_owned(),
                                Some(submission_id.clone()),
                                Some(*score_tenths),
                                Some(adjusted),
                                qualified,
                            )
                        }
                    };
                    evaluations.push(RoundSlotOutcome {
                        slot_id: slot.slot_id.clone(),
                        agent_id: slot.agent_id.clone(),
                        seat: slot.seat,
                        bid_observation_id: slot.bid_observation_id.clone(),
                        submission_id: sub_id,
                        status,
                        raw_score_tenths: raw,
                        recency_penalized: penalized,
                        penalty_tenths: penalty,
                        adjusted_score_tenths: adj,
                        qualified: qual,
                        won: false,
                    });
                }
            }

            if let Some((_, _, _, ref wslot)) = best {
                for ev in &mut evaluations {
                    if &ev.slot_id == wslot {
                        ev.won = true;
                    }
                }
            }

            let award_id = ids.alloc_award(worldline_id);
            if let Some((win_adj, _, winner_agent, winning_slot_id)) = best {
                let lease_id = ids.alloc_lease(worldline_id);
                ledger.node_labels.insert(
                    hex32(&lease_node_id(&lease_id).0),
                    format!("lease:{lease_id}"),
                );
                let typing_deadline_ms = batch_time_ms.checked_add(jitter_ms).ok_or(
                    KernelError::ArithmeticOverflow {
                        field: "typing_deadline_ms",
                    },
                )?;
                ledger.award_decisions.insert(
                    award_id.clone(),
                    AwardDecisionRecord {
                        award_decision_id: award_id.clone(),
                        worldline_id: worldline_id.to_owned(),
                        cut_id: cut_id.to_owned(),
                        epoch: U64Str(pre_room.floor.epoch),
                        decided_at_ms: U64Str(batch_time_ms),
                        winner_agent_id: Some(winner_agent.clone()),
                        granted_lease_id: Some(lease_id.clone()),
                        basis: AwardBasisRecord::ResolvedRound {
                            round_id: round.round_id.clone(),
                            threshold_tenths: round.threshold_tenths,
                            consecutive_bots: pre_room.floor.consecutive_bots,
                            recent_two_authors,
                            slot_outcomes: evaluations,
                        },
                    },
                );
                ledger.leases.insert(
                    lease_id.clone(),
                    LeaseEvidenceRecord {
                        lease_id: lease_id.clone(),
                        worldline_id: worldline_id.to_owned(),
                        epoch: U64Str(pre_room.floor.epoch),
                        holder_agent_id: winner_agent.clone(),
                        award_decision_id: award_id.clone(),
                        request_id: None,
                        round_id: Some(round.round_id.clone()),
                        granted_at_ms: U64Str(batch_time_ms),
                        jitter_ms: U64Str(jitter_ms),
                        typing_deadline_ms: U64Str(typing_deadline_ms),
                        invocation_id: None,
                        reissued_from_lease_id: None,
                        status: "typing".to_owned(),
                        ended_at_cut_id: None,
                        ended_by_submission_id: None,
                        ended_by_message_id: None,
                    },
                );

                let env = make_engine_ingress(
                    worldline_id,
                    OP_RESOLVE_BIDS,
                    &ResolveBidsVars {
                        batch_time_ms,
                        round_id: round.round_id.clone(),
                        recent_message_ids,
                        award_decision_id: award_id,
                        winner_lease: Some((
                            lease_id.clone(),
                            winner_agent.clone(),
                            winning_slot_id,
                            jitter_ms,
                            typing_deadline_ms,
                        )),
                    },
                )?;
                let summary = format!(
                    "{winner_agent} won {} ({win_adj} >= {}) -> {lease_id}",
                    round.round_id, round.threshold_tenths
                );
                Ok((
                    CMD_RESOLVE_BIDS,
                    env,
                    vec![IssuedWorkRequest::ScheduleWake {
                        reason: "typing_deadline".to_owned(),
                        wake_at_ms: U64Str(typing_deadline_ms),
                    }],
                    "round_resolved_winner".to_owned(),
                    summary,
                ))
            } else {
                ledger.award_decisions.insert(
                    award_id.clone(),
                    AwardDecisionRecord {
                        award_decision_id: award_id.clone(),
                        worldline_id: worldline_id.to_owned(),
                        cut_id: cut_id.to_owned(),
                        epoch: U64Str(pre_room.floor.epoch),
                        decided_at_ms: U64Str(batch_time_ms),
                        winner_agent_id: None,
                        granted_lease_id: None,
                        basis: AwardBasisRecord::ResolvedRound {
                            round_id: round.round_id.clone(),
                            threshold_tenths: round.threshold_tenths,
                            consecutive_bots: pre_room.floor.consecutive_bots,
                            recent_two_authors,
                            slot_outcomes: evaluations,
                        },
                    },
                );
                let env = make_engine_ingress(
                    worldline_id,
                    OP_RESOLVE_BIDS,
                    &ResolveBidsVars {
                        batch_time_ms,
                        round_id: round.round_id.clone(),
                        recent_message_ids,
                        award_decision_id: award_id,
                        winner_lease: None,
                    },
                )?;
                let summary = format!(
                    "no qualifying bid in {} (threshold={}) -> idle",
                    round.round_id, round.threshold_tenths
                );
                Ok((
                    CMD_RESOLVE_BIDS,
                    env,
                    Vec::new(),
                    "round_resolved_idle".to_owned(),
                    summary,
                ))
            }
        }
        ValidAction::TypingDue => {
            let lease = pre_room
                .active_lease
                .as_ref()
                .ok_or_else(|| KernelError::EngineFailure {
                    stage: "prepare_typing_due",
                    detail: "missing active lease".to_owned(),
                })?;
            let holder = pre_room
                .participant(&lease.holder_agent_id)
                .ok_or_else(|| KernelError::EngineFailure {
                    stage: "prepare_typing_due",
                    detail: "missing lease holder".to_owned(),
                })?;

            let direct_origin = match &lease.basis {
                LeaseGrantBasis::DirectRequest {
                    origin_message_id, ..
                } => Some(origin_message_id.as_str()),
                LeaseGrantBasis::ResolvedRound { .. } => None,
            };
            let gen_obs_id = ids.alloc_observation(worldline_id, "gen");
            let gen_obs = pre_room.assemble_observation(
                gen_obs_id.clone(),
                ObservationPurpose::Generation,
                worldline_id,
                &source_cut_id,
                source_cut_index,
                batch_time_ms,
                holder,
                direct_origin,
                policy,
            );
            ledger.observations.insert(gen_obs_id.clone(), gen_obs);

            let inv_id = ids.alloc_invocation(worldline_id);
            ledger.node_labels.insert(
                hex32(&invocation_node_id(&inv_id).0),
                format!("inv:{inv_id}"),
            );
            let gen_deadline_ms = batch_time_ms
                .checked_add(policy.generation_timeout_ms.0)
                .ok_or(KernelError::ArithmeticOverflow {
                    field: "generation_deadline_ms",
                })?;

            if let Some(le) = ledger.leases.get_mut(&lease.lease_id) {
                le.invocation_id = Some(inv_id.clone());
                le.status = "generating".to_owned();
            }
            ledger.invocations.insert(
                inv_id.clone(),
                InvocationEvidenceRecord {
                    invocation_id: inv_id.clone(),
                    worldline_id: worldline_id.to_owned(),
                    lease_id: lease.lease_id.clone(),
                    award_decision_id: lease.award_decision_id.clone(),
                    expected_epoch: U64Str(lease.epoch),
                    holder_agent_id: holder.participant_id.clone(),
                    generation_observation_id: gen_obs_id.clone(),
                    issued_at_ms: U64Str(batch_time_ms),
                    generation_deadline_ms: U64Str(gen_deadline_ms),
                    reissued_from_invocation_id: None,
                    status: "outstanding".to_owned(),
                    published_message_id: None,
                    ended_at_cut_id: None,
                    ended_by_submission_id: None,
                    ended_by_message_id: None,
                },
            );

            let env = make_engine_ingress(
                worldline_id,
                OP_BEGIN_GENERATION,
                &BeginGenerationVars {
                    batch_time_ms,
                    lease_id: lease.lease_id.clone(),
                    invocation_id: inv_id.clone(),
                    worldline_id: worldline_id.to_owned(),
                    generation_observation_id: gen_obs_id.clone(),
                    generation_deadline_ms: gen_deadline_ms,
                },
            )?;
            let summary = format!(
                "{} began generation ({inv_id}, deadline={gen_deadline_ms}ms)",
                holder.participant_id
            );
            Ok((
                CMD_BEGIN_GENERATION,
                env,
                vec![
                    IssuedWorkRequest::InvokeGeneration {
                        invocation_id: inv_id,
                        lease_id: lease.lease_id.clone(),
                        agent_id: holder.participant_id.clone(),
                        epoch: U64Str(lease.epoch),
                        generation_observation_id: gen_obs_id,
                        deadline_ms: U64Str(gen_deadline_ms),
                    },
                    IssuedWorkRequest::ScheduleWake {
                        reason: "generation_deadline".to_owned(),
                        wake_at_ms: U64Str(gen_deadline_ms),
                    },
                ],
                "generation_started".to_owned(),
                summary,
            ))
        }
        _ => Err(KernelError::EngineFailure {
            stage: "prepare_rank4_envelope",
            detail: "expected Rank 4 action".to_owned(),
        }),
    }
}

fn compute_pairwise_matrix(
    candidates: &[PreValidCandidate],
    node_labels: &BTreeMap<String, String>,
) -> Vec<PairwiseIndependenceCell> {
    let mut cells = Vec::new();
    for i in 0..candidates.len() {
        for j in (i + 1)..candidates.len() {
            let (reads_a, writes_a) = crate::rules::resource_sets_for_footprint(
                &candidates[i].approx_footprint,
                node_labels,
            );
            let (reads_b, writes_b) = crate::rules::resource_sets_for_footprint(
                &candidates[j].approx_footprint,
                node_labels,
            );
            let shared_reads: Vec<String> = reads_a.intersection(&reads_b).cloned().collect();
            let ww_conflicts: Vec<String> = writes_a
                .intersection(&writes_b)
                .map(|item| format!("W/W {item}"))
                .collect();
            let mut rw_set = std::collections::BTreeSet::new();
            for item in writes_a.intersection(&reads_b) {
                rw_set.insert(format!("W/R {item}"));
            }
            for item in reads_a.intersection(&writes_b) {
                rw_set.insert(format!("R/W {item}"));
            }
            let rw_conflicts: Vec<String> = rw_set.into_iter().collect();
            let conflicts = conflicting_resources(
                &candidates[i].approx_footprint,
                &candidates[j].approx_footprint,
                node_labels,
            );
            let has_evidence = !(reads_a.is_empty() && writes_a.is_empty())
                && !(reads_b.is_empty() && writes_b.is_empty());
            let (classification, posture) = if !has_evidence {
                (
                    "unavailable_evidence".to_owned(),
                    "unavailable_evidence".to_owned(),
                )
            } else if !ww_conflicts.is_empty() {
                (
                    "write_write_conflict".to_owned(),
                    "declared_pre_arbitration".to_owned(),
                )
            } else if !rw_conflicts.is_empty() {
                (
                    "read_write_conflict".to_owned(),
                    "declared_pre_arbitration".to_owned(),
                )
            } else if !shared_reads.is_empty() {
                (
                    "shared_reads".to_owned(),
                    "declared_pre_arbitration".to_owned(),
                )
            } else {
                (
                    "independent".to_owned(),
                    "declared_pre_arbitration".to_owned(),
                )
            };

            cells.push(PairwiseIndependenceCell {
                candidate_a: candidates[i].candidate_id.clone(),
                candidate_b: candidates[j].candidate_id.clone(),
                independent: conflicts.is_empty(),
                classification,
                shared_reads,
                rw_conflicts,
                ww_conflicts,
                intersecting_resources: conflicts,
                evidence_posture: posture,
            });
        }
    }
    cells
}

fn to_accepted_outcome(
    cand: &PreValidCandidate,
    effect_summary: String,
    node_labels: &BTreeMap<String, String>,
) -> CandidateOutcomeRecord {
    let (dec_r, dec_w) =
        crate::rules::resource_sets_for_footprint(&cand.approx_footprint, node_labels);
    CandidateOutcomeRecord {
        candidate_id: cand.candidate_id.clone(),
        submission_id: cand.submission_id.clone(),
        ingress_ordinal: cand.ingress_ordinal.map(U64Str),
        rank: cand.rank,
        kind: cand.kind.clone(),
        actor_id: cand.actor_id.clone(),
        label: cand.label.clone(),
        invocation_id: cand.invocation_id.clone(),
        slot_id: cand.slot_id.clone(),
        attempted_text: cand.attempted_text.clone(),
        fixture_label: cand.fixture_label.clone(),
        declared_reads: dec_r.into_iter().collect(),
        declared_writes: dec_w.into_iter().collect(),
        disposition: CandidateDisposition::Accepted { effect_summary },
    }
}

fn to_displaced_outcome(
    cand: &PreValidCandidate,
    winner: &PreValidCandidate,
    node_labels: &BTreeMap<String, String>,
    reason: &str,
) -> CandidateOutcomeRecord {
    let (dec_r, dec_w) =
        crate::rules::resource_sets_for_footprint(&cand.approx_footprint, node_labels);
    let mut intersecting =
        conflicting_resources(&winner.approx_footprint, &cand.approx_footprint, node_labels);
    if intersecting.is_empty() {
        intersecting.push("W/W atom:floor:controller".to_owned());
    }
    CandidateOutcomeRecord {
        candidate_id: cand.candidate_id.clone(),
        submission_id: cand.submission_id.clone(),
        ingress_ordinal: cand.ingress_ordinal.map(U64Str),
        rank: cand.rank,
        kind: cand.kind.clone(),
        actor_id: cand.actor_id.clone(),
        label: cand.label.clone(),
        invocation_id: cand.invocation_id.clone(),
        slot_id: cand.slot_id.clone(),
        attempted_text: cand.attempted_text.clone(),
        fixture_label: cand.fixture_label.clone(),
        declared_reads: dec_r.into_iter().collect(),
        declared_writes: dec_w.into_iter().collect(),
        disposition: CandidateDisposition::DisplacedByConflict {
            winner_candidate_id: winner.candidate_id.clone(),
            winner_submission_id: winner.submission_id.clone(),
            intersecting_resources: intersecting,
            detail: format!("{reason} (winner: {})", winner.candidate_id),
        },
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "pre-Milestone-1 envelope builder tracked in baseline decomposition issue"
)]
fn refusal_record(
    candidate_id: &str,
    env: &SubmissionEnvelope,
    rank: u8,
    kind: &str,
    actor_id: Option<String>,
    label: String,
    invocation_id: Option<String>,
    slot_id: Option<String>,
    attempted_text: Option<String>,
    fixture_label: Option<String>,
    code: RefusalCode,
    detail: String,
) -> CandidateOutcomeRecord {
    CandidateOutcomeRecord {
        candidate_id: candidate_id.to_owned(),
        submission_id: Some(env.submission_id.clone()),
        ingress_ordinal: Some(env.ingress_ordinal),
        rank,
        kind: kind.to_owned(),
        actor_id,
        label,
        invocation_id,
        slot_id,
        attempted_text,
        fixture_label,
        declared_reads: Vec::new(),
        declared_writes: Vec::new(),
        disposition: CandidateDisposition::RefusedPreTick { code, detail },
    }
}

fn truncate_preview(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

/// Engine-level duplicate-bid negative control (§6, §9): submits two distinct `OP_RECORD_BID`
/// `IngressEnvelope`s targeting the exact same `BidSlot` directly to `Engine::commit_with_state`,
/// demonstrating native `warp-core` `TickReceiptRejection::FootprintConflict` (`blocked_by`).
///
/// # Errors
///
/// Returns [`KernelError`] if envelope encoding or `commit_with_state` fails.
pub fn run_engine_level_duplicate_bid_control(
    engine: &mut Engine,
    state: &mut WorldlineState,
    worldline_id: &str,
    round_id: &str,
    slot_id: &str,
    agent_id: &str,
    expected_epoch: u64,
) -> Result<CommitOutcome, KernelError> {
    let env_a = make_engine_ingress(
        worldline_id,
        OP_RECORD_BID,
        &RecordBidVars {
            submission_id: "engine-dup-control-a".to_owned(),
            round_id: round_id.to_owned(),
            slot_id: slot_id.to_owned(),
            agent_id: agent_id.to_owned(),
            expected_epoch,
            bid: SubmittedBidValue::Score { score_tenths: 85 },
        },
    )?;
    let env_b = make_engine_ingress(
        worldline_id,
        OP_RECORD_BID,
        &RecordBidVars {
            submission_id: "engine-dup-control-b".to_owned(),
            round_id: round_id.to_owned(),
            slot_id: slot_id.to_owned(),
            agent_id: agent_id.to_owned(),
            expected_epoch,
            bid: SubmittedBidValue::Score { score_tenths: 40 },
        },
    )?;
    engine
        .commit_with_state(state, &[env_a, env_b])
        .map_err(|err| KernelError::EngineFailure {
            stage: "run_engine_level_duplicate_bid_control",
            detail: err.to_string(),
        })
}
