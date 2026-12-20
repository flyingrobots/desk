//! Typed read projections and RFC 0007 context assembly over a `warp-core` `GraphStore`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use warp_core::{GraphStore, NodeId};

use crate::cbor_atoms::{
    BidSlotState, FloorPhase, LeaseGrantBasis, ParticipantRole, RequestNodeState, RoomAtom,
};
use crate::error::KernelError;
use crate::evidence::{EvidenceLedger, ObservationPurpose, ObservationRecord};
use crate::ids::{U64Str, domain_hash, hex32};
use crate::policy::FloorPolicy;
use crate::schema::{
    chat_root_node_id, floor_node_id, invocation_node_id, lease_node_id, message_node_id,
    participant_node_id, request_node_id, round_node_id, slot_node_id, transcript_node_id,
};

/// Materialized typed snapshot of the room read from `GraphStore` before or after a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomSnapshot {
    /// Room ID.
    pub room_id: String,
    /// Room title.
    pub title: String,
    /// Policy version.
    pub policy_version: String,
    /// Base bid threshold in integer tenths (`70`).
    pub base_threshold_tenths: u32,
    /// Escalation per consecutive bot turn in integer tenths (`15`).
    pub escalation_per_bot_tenths: u32,
    /// Recency penalty in integer tenths (`20`).
    pub recency_penalty_tenths: u32,
    /// Transcript suffix length checked for recency penalty (`2`).
    pub recency_turn_window: u32,
    /// Maximum consecutive bot turns before requiring human input (`3`).
    pub max_consecutive_bots: u32,
    /// Participants ordered by seat.
    pub participants: Vec<ParticipantInfo>,
    /// Transcript count.
    pub transcript_count: u64,
    /// Head message ID (`""` if empty).
    pub head_id: String,
    /// Tail message ID (`""` if empty).
    pub tail_id: String,
    /// Ordered messages read along `head -> next*`.
    pub messages: Vec<MessageInfo>,
    /// Current floor controller values.
    pub floor: FloorInfo,
    /// Live `MentionRequest` nodes keyed by `request_id`.
    pub requests: BTreeMap<String, RequestInfo>,
    /// Active `BidRound` if `floor.active_round_id` is `Some`.
    pub active_round: Option<RoundInfo>,
    /// Active `BidSlot`s keyed by `slot_id` when a round is active.
    pub active_slots: BTreeMap<String, SlotInfo>,
    /// Active `FloorLease` if `floor.active_lease_id` is `Some`.
    pub active_lease: Option<LeaseInfo>,
    /// Active `GenerationInvocation` if `active_lease` has `active_invocation_id`.
    pub active_invocation: Option<InvocationInfo>,
}

/// Decoded participant metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParticipantInfo {
    /// Participant handle.
    pub participant_id: String,
    /// Display name.
    pub display_name: String,
    /// Human vs Agent role.
    pub role: ParticipantRole,
    /// Seat number.
    pub seat: u32,
    /// Config revision.
    pub config_rev: String,
}

/// Decoded transcript message metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageInfo {
    /// Message ID (`m1`, …).
    pub message_id: String,
    /// 1-based sequence number.
    pub seq: u64,
    /// Author handle.
    pub author_id: String,
    /// Body text.
    pub text: String,
    /// Logical post timestamp.
    pub posted_at_ms: u64,
    /// Epoch at post.
    pub epoch_at_post: u64,
    /// Deduplicated mentioned agents.
    pub mentioned_agents: Vec<String>,
    /// Provenance origin.
    pub origin: crate::cbor_atoms::MessageOrigin,
}

/// Decoded floor controller state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorInfo {
    /// Monotonic epoch.
    pub epoch: u64,
    /// Floor phase.
    pub phase: FloorPhase,
    /// Consecutive bot count.
    pub consecutive_bots: u32,
    /// Last room-mutating logical timestamp.
    pub last_logical_time_ms: u64,
    /// Active deadline in milliseconds.
    pub deadline_ms: Option<u64>,
    /// Active round ID.
    pub active_round_id: Option<String>,
    /// Active lease ID.
    pub active_lease_id: Option<String>,
    /// Ordered live request IDs.
    pub request_queue: Vec<String>,
    /// Whether remaining requests are suspended at the 3-bot ceiling.
    pub requests_suspended_at_cap: bool,
}

/// Decoded live mention request node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestInfo {
    /// Request ID.
    pub request_id: String,
    /// Queue ordering key.
    pub order_key: i64,
    /// Target agent handle.
    pub target_agent_id: String,
    /// Originating human message ID.
    pub origin_message_id: String,
    /// Originating human submission ID.
    pub origin_submission_id: String,
    /// Request state.
    pub state: RequestNodeState,
}

/// Decoded active bid round node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundInfo {
    /// Round ID.
    pub round_id: String,
    /// Epoch.
    pub epoch: u64,
    /// Opened logical timestamp.
    pub opened_at_ms: u64,
    /// Bid deadline timestamp.
    pub bid_deadline_ms: u64,
    /// Qualifying threshold in integer tenths.
    pub threshold_tenths: u32,
    /// Preallocated slot IDs.
    pub slot_ids: Vec<String>,
    /// Parent round ID when reissued on fork.
    pub reissued_from_round_id: Option<String>,
}

/// Decoded active bid slot node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotInfo {
    /// Slot ID.
    pub slot_id: String,
    /// Round ID.
    pub round_id: String,
    /// Epoch.
    pub epoch: u64,
    /// Bidder agent handle.
    pub agent_id: String,
    /// Seat number.
    pub seat: u32,
    /// Bound bid observation ID.
    pub bid_observation_id: String,
    /// Current slot state.
    pub state: BidSlotState,
    /// Parent slot ID when reissued on fork.
    pub reissued_from_slot_id: Option<String>,
}

/// Decoded active floor lease node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseInfo {
    /// Lease ID.
    pub lease_id: String,
    /// Epoch.
    pub epoch: u64,
    /// Holder agent handle.
    pub holder_agent_id: String,
    /// Award decision ID.
    pub award_decision_id: String,
    /// Single grant basis.
    pub basis: LeaseGrantBasis,
    /// Grant timestamp.
    pub granted_at_ms: u64,
    /// Jitter duration.
    pub jitter_ms: u64,
    /// Typing deadline timestamp.
    pub typing_deadline_ms: u64,
    /// Outstanding invocation ID if generating.
    pub active_invocation_id: Option<String>,
    /// Parent lease ID when rebound on fork.
    pub reissued_from_lease_id: Option<String>,
}

/// Decoded active generation invocation node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvocationInfo {
    /// Invocation ID.
    pub invocation_id: String,
    /// Worldline ID.
    pub worldline_id: String,
    /// Lease ID.
    pub lease_id: String,
    /// Epoch.
    pub epoch: u64,
    /// Holder agent handle.
    pub holder_agent_id: String,
    /// Generation observation ID.
    pub generation_observation_id: String,
    /// Issue timestamp.
    pub issued_at_ms: u64,
    /// Generation deadline timestamp.
    pub generation_deadline_ms: u64,
    /// Parent invocation ID when reissued on fork.
    pub reissued_from_invocation_id: Option<String>,
}

impl RoomSnapshot {
    /// Reads and validates the full room projection from `store`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::CanonicalAtom`] if any required room node or attachment is missing or malformed.
    pub fn read_from_store(
        store: &GraphStore,
        known_participant_ids: &[String],
    ) -> Result<Self, KernelError> {
        let (
            room_id,
            title,
            policy_version,
            base_threshold_tenths,
            escalation_per_bot_tenths,
            recency_penalty_tenths,
            recency_turn_window,
            max_consecutive_bots,
        ) = match read_atom(store, &chat_root_node_id(), "chat")? {
            RoomAtom::Chat {
                room_id,
                title,
                policy_version,
                base_threshold_tenths,
                escalation_per_bot_tenths,
                recency_penalty_tenths,
                recency_turn_window,
                max_consecutive_bots,
            } => (
                room_id,
                title,
                policy_version,
                base_threshold_tenths,
                escalation_per_bot_tenths,
                recency_penalty_tenths,
                recency_turn_window,
                max_consecutive_bots,
            ),
            _ => {
                return Err(KernelError::CanonicalAtom {
                    context: "chat_root",
                    detail: "unexpected atom variant".to_owned(),
                });
            }
        };

        let mut participants = Vec::with_capacity(known_participant_ids.len());
        for pid in known_participant_ids {
            if let RoomAtom::Participant {
                participant_id,
                display_name,
                role,
                seat,
                config_rev,
            } = read_atom(store, &participant_node_id(pid), "participant")?
            {
                participants.push(ParticipantInfo {
                    participant_id,
                    display_name,
                    role,
                    seat,
                    config_rev,
                });
            }
        }
        participants.sort_by_key(|p| p.seat);

        let (transcript_count, head_id, tail_id) =
            match read_atom(store, &transcript_node_id(), "transcript")? {
                RoomAtom::Transcript {
                    count,
                    head_id,
                    tail_id,
                } => (count, head_id, tail_id),
                _ => {
                    return Err(KernelError::CanonicalAtom {
                        context: "transcript",
                        detail: "unexpected atom variant".to_owned(),
                    });
                }
            };

        let mut messages = Vec::new();
        for seq in 1..=transcript_count {
            let mid = format!("m{seq}");
            if let RoomAtom::Message {
                message_id,
                seq,
                author_id,
                text,
                posted_at_ms,
                epoch_at_post,
                mentioned_agents,
                origin,
            } = read_atom(store, &message_node_id(&mid), "message")?
            {
                messages.push(MessageInfo {
                    message_id,
                    seq,
                    author_id,
                    text,
                    posted_at_ms,
                    epoch_at_post,
                    mentioned_agents,
                    origin,
                });
            }
        }

        let floor = match read_atom(store, &floor_node_id(), "floor")? {
            RoomAtom::Floor {
                epoch,
                phase,
                consecutive_bots,
                last_logical_time_ms,
                deadline_ms,
                active_round_id,
                active_lease_id,
                request_queue,
                requests_suspended_at_cap,
            } => FloorInfo {
                epoch,
                phase,
                consecutive_bots,
                last_logical_time_ms,
                deadline_ms,
                active_round_id,
                active_lease_id,
                request_queue,
                requests_suspended_at_cap,
            },
            _ => {
                return Err(KernelError::CanonicalAtom {
                    context: "floor",
                    detail: "unexpected atom variant".to_owned(),
                });
            }
        };

        let mut requests = BTreeMap::new();
        for req_id in &floor.request_queue {
            if let RoomAtom::MentionRequest {
                request_id,
                order_key,
                target_agent_id,
                origin_message_id,
                origin_submission_id,
                state,
            } = read_atom(store, &request_node_id(req_id), "mention_request")?
            {
                requests.insert(
                    request_id.clone(),
                    RequestInfo {
                        request_id,
                        order_key,
                        target_agent_id,
                        origin_message_id,
                        origin_submission_id,
                        state,
                    },
                );
            }
        }

        let mut active_round = None;
        let mut active_slots = BTreeMap::new();
        if let Some(rid) = &floor.active_round_id
            && let RoomAtom::BidRound {
                round_id,
                epoch,
                opened_at_ms,
                bid_deadline_ms,
                threshold_tenths,
                slot_ids,
                reissued_from_round_id,
            } = read_atom(store, &round_node_id(rid), "bid_round")?
        {
            for sid in &slot_ids {
                if let RoomAtom::BidSlot {
                    slot_id,
                    round_id,
                    epoch,
                    agent_id,
                    seat,
                    bid_observation_id,
                    state,
                    reissued_from_slot_id,
                } = read_atom(store, &slot_node_id(sid), "bid_slot")?
                {
                    active_slots.insert(
                        slot_id.clone(),
                        SlotInfo {
                            slot_id,
                            round_id,
                            epoch,
                            agent_id,
                            seat,
                            bid_observation_id,
                            state,
                            reissued_from_slot_id,
                        },
                    );
                }
            }
            active_round = Some(RoundInfo {
                round_id,
                epoch,
                opened_at_ms,
                bid_deadline_ms,
                threshold_tenths,
                slot_ids,
                reissued_from_round_id,
            });
        }

        let mut active_lease = None;
        let mut active_invocation = None;
        if let Some(lid) = &floor.active_lease_id
            && let RoomAtom::FloorLease {
                lease_id,
                epoch,
                holder_agent_id,
                award_decision_id,
                basis,
                granted_at_ms,
                jitter_ms,
                typing_deadline_ms,
                active_invocation_id,
                reissued_from_lease_id,
            } = read_atom(store, &lease_node_id(lid), "floor_lease")?
        {
            if let Some(inv_id) = &active_invocation_id
                && let RoomAtom::Invocation {
                    invocation_id,
                    worldline_id,
                    lease_id,
                    epoch,
                    holder_agent_id,
                    generation_observation_id,
                    issued_at_ms,
                    generation_deadline_ms,
                    reissued_from_invocation_id,
                } = read_atom(store, &invocation_node_id(inv_id), "invocation")?
            {
                active_invocation = Some(InvocationInfo {
                    invocation_id,
                    worldline_id,
                    lease_id,
                    epoch,
                    holder_agent_id,
                    generation_observation_id,
                    issued_at_ms,
                    generation_deadline_ms,
                    reissued_from_invocation_id,
                });
            }
            active_lease = Some(LeaseInfo {
                lease_id,
                epoch,
                holder_agent_id,
                award_decision_id,
                basis,
                granted_at_ms,
                jitter_ms,
                typing_deadline_ms,
                active_invocation_id,
                reissued_from_lease_id,
            });
        }

        Ok(Self {
            room_id,
            title,
            policy_version,
            base_threshold_tenths,
            escalation_per_bot_tenths,
            recency_penalty_tenths,
            recency_turn_window,
            max_consecutive_bots,
            participants,
            transcript_count,
            head_id,
            tail_id,
            messages,
            floor,
            requests,
            active_round,
            active_slots,
            active_lease,
            active_invocation,
        })
    }

    /// Recomputes the canonical winning `(winner_agent_id, winning_slot_id)` for the active
    /// `BidRound` directly from room policy parameters, recent transcript authors, slot scores,
    /// and seat tie-breaking (`R-6`).
    ///
    /// # Errors
    ///
    /// Returns an error string if no round is active, if `consecutive_bots >= max_consecutive_bots`,
    /// if `round.threshold_tenths` disagrees with the room's policy parameters, or if any slot is still `Pending`.
    pub fn recompute_round_winner(&self) -> Result<Option<(String, String)>, String> {
        let round = self
            .active_round
            .as_ref()
            .ok_or_else(|| "no active_round in pre-transition room state".to_owned())?;
        if self.floor.consecutive_bots >= self.max_consecutive_bots {
            return Err(format!(
                "consecutive_bots {} reached ceiling {}",
                self.floor.consecutive_bots, self.max_consecutive_bots
            ));
        }
        let expected_threshold = self.base_threshold_tenths.saturating_add(
            self.escalation_per_bot_tenths
                .saturating_mul(self.floor.consecutive_bots),
        );
        if round.threshold_tenths != expected_threshold {
            return Err(format!(
                "round threshold_tenths {} != expected policy threshold {}",
                round.threshold_tenths, expected_threshold
            ));
        }
        let window_len = usize::try_from(self.recency_turn_window).unwrap_or(0);
        let recent_authors: Vec<&str> = self
            .messages
            .iter()
            .rev()
            .take(window_len)
            .map(|m| m.author_id.as_str())
            .collect();

        let mut best: Option<(u32, u32, String, String)> = None;
        for sid in &round.slot_ids {
            let slot = self
                .active_slots
                .get(sid)
                .ok_or_else(|| format!("missing BidSlot '{sid}' in active_slots"))?;
            match &slot.state {
                BidSlotState::Pending => {
                    return Err(format!(
                        "cannot resolve BidRound while slot '{sid}' is still Pending"
                    ));
                }
                BidSlotState::Pass { .. } | BidSlotState::TimedOut => {}
                BidSlotState::Score { score_tenths, .. } => {
                    let pen = if recent_authors.contains(&slot.agent_id.as_str()) {
                        self.recency_penalty_tenths
                    } else {
                        0
                    };
                    let adjusted = score_tenths.saturating_sub(pen);
                    if adjusted >= expected_threshold {
                        let replace = match &best {
                            None => true,
                            Some((b_adj, b_seat, _, _)) => {
                                adjusted > *b_adj || (adjusted == *b_adj && slot.seat < *b_seat)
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
                }
            }
        }
        Ok(best.map(|(_, _, agent_id, slot_id)| (agent_id, slot_id)))
    }

    /// Returns eligible agent participants ordered by seat.
    #[must_use]
    pub fn agents(&self) -> Vec<&ParticipantInfo> {
        self.participants
            .iter()
            .filter(|p| p.role == ParticipantRole::Agent)
            .collect()
    }

    /// Looks up a participant by handle.
    #[must_use]
    pub fn participant(&self, handle: &str) -> Option<&ParticipantInfo> {
        self.participants
            .iter()
            .find(|p| p.participant_id == handle)
    }

    /// Returns the authors of the last `k` transcript messages (most recent last).
    #[must_use]
    pub fn recent_authors(&self, k: usize) -> Vec<String> {
        let start = self.messages.len().saturating_sub(k);
        self.messages
            .get(start..)
            .unwrap_or(&[])
            .iter()
            .map(|m| m.author_id.clone())
            .collect()
    }

    /// Assembles an immutable [`ObservationRecord`] (`Bid` or `Generation`) from the last 15 visible messages,
    /// explicitly pinning the originating direct-request human message if it fell outside the window (§2, §5).
    #[allow(
        clippy::too_many_arguments,
        reason = "pre-Milestone-1 RFC 0007 observation receipt constructor tracked in baseline decomposition issue"
    )]
    #[must_use]
    pub fn assemble_observation(
        &self,
        observation_id: String,
        purpose: ObservationPurpose,
        worldline_id: &str,
        source_cut_id: &str,
        source_cut_index: usize,
        observed_at_ms: u64,
        agent: &ParticipantInfo,
        direct_origin_message_id: Option<&str>,
        policy: &FloorPolicy,
    ) -> ObservationRecord {
        let window_limit = policy.context_message_limit;
        let split_idx = self.messages.len().saturating_sub(window_limit);
        let excluded_slice = self.messages.get(..split_idx).unwrap_or(&[]);
        let window_slice = self.messages.get(split_idx..).unwrap_or(&[]);

        let mut pinned_origin_message_id = None;
        let mut pinned_origin_line = String::new();

        if let Some(origin_id) = direct_origin_message_id
            && !window_slice.iter().any(|m| m.message_id == origin_id)
            && let Some(origin_msg) = self.messages.iter().find(|m| m.message_id == origin_id)
        {
            pinned_origin_message_id = Some(origin_msg.message_id.clone());
            pinned_origin_line = format!(
                "[Pinned Direct-Mention Origin {} @ {}ms] {}: {}\n",
                origin_msg.message_id,
                origin_msg.posted_at_ms,
                origin_msg.author_id,
                origin_msg.text
            );
        }

        let excluded_message_ids: Vec<String> = excluded_slice
            .iter()
            .filter(|m| Some(m.message_id.as_str()) != pinned_origin_message_id.as_deref())
            .map(|m| m.message_id.clone())
            .collect();

        let selected_message_ids: Vec<String> =
            window_slice.iter().map(|m| m.message_id.clone()).collect();

        let purpose_label = match purpose {
            ObservationPurpose::Bid => "bid",
            ObservationPurpose::Generation => "generation",
        };
        let synthetic_instructions = match purpose {
            ObservationPurpose::Bid => format!(
                "role=group_chat_bidder agent={} config={} output=PASS_or_SCORE_0_100",
                agent.participant_id, agent.config_rev
            ),
            ObservationPurpose::Generation => format!(
                "role=group_chat_speaker agent={} config={} direct_origin={}",
                agent.participant_id,
                agent.config_rev,
                direct_origin_message_id.unwrap_or("none")
            ),
        };

        let mut assembled = String::new();
        assembled.push_str(&format!(
            "--- DESK FIXTURE OBSERVATION ({purpose_label}) ---\npolicy: {}\nworldline: {}\nsource_cut: {}\nagent: {} ({})\ninstructions: {}\n",
            policy.assembly_policy_version,
            worldline_id,
            source_cut_id,
            agent.participant_id,
            agent.config_rev,
            synthetic_instructions
        ));
        if !excluded_message_ids.is_empty() {
            assembled.push_str(&format!(
                "omitted_window_prefix: [{}]\n",
                excluded_message_ids.join(", ")
            ));
        }
        if !pinned_origin_line.is_empty() {
            assembled.push_str(&pinned_origin_line);
        }
        assembled.push_str("--- TRANSCRIPT WINDOW ---\n");
        for msg in window_slice {
            assembled.push_str(&format!(
                "[{} #{} @ {}ms] {}: {}\n",
                msg.message_id, msg.seq, msg.posted_at_ms, msg.author_id, msg.text
            ));
        }

        let digest_bytes = domain_hash(
            "desk:exp:observation:v1",
            &[purpose_label.as_bytes(), assembled.as_bytes()],
        );

        ObservationRecord {
            observation_id,
            purpose,
            worldline_id: worldline_id.to_owned(),
            source_cut_id: source_cut_id.to_owned(),
            source_cut_index,
            observed_at_ms: U64Str(observed_at_ms),
            agent_id: agent.participant_id.clone(),
            agent_config_rev: agent.config_rev.clone(),
            assembly_policy_version: policy.assembly_policy_version.clone(),
            transcript_frontier_seq: U64Str(self.transcript_count),
            selected_message_ids,
            pinned_origin_message_id,
            excluded_message_ids,
            synthetic_instructions,
            assembled_input: assembled,
            content_digest: hex32(&digest_bytes),
        }
    }
}

fn read_atom(
    store: &GraphStore,
    id: &NodeId,
    label: &'static str,
) -> Result<RoomAtom, KernelError> {
    let att = store
        .node_attachment(id)
        .ok_or_else(|| KernelError::CanonicalAtom {
            context: label,
            detail: format!("missing attachment for {label}"),
        })?;
    RoomAtom::from_attachment(att)
}

/// Registers human-readable labels for genesis nodes in [`EvidenceLedger::node_labels`].
pub fn register_genesis_labels(ledger: &mut EvidenceLedger, participant_ids: &[String]) {
    ledger
        .node_labels
        .insert(hex32(&chat_root_node_id().0), "chat:root".to_owned());
    ledger.node_labels.insert(
        hex32(&transcript_node_id().0),
        "transcript:index".to_owned(),
    );
    ledger
        .node_labels
        .insert(hex32(&floor_node_id().0), "floor:controller".to_owned());
    for pid in participant_ids {
        ledger.node_labels.insert(
            hex32(&participant_node_id(pid).0),
            format!("participant:{pid}"),
        );
    }
}
