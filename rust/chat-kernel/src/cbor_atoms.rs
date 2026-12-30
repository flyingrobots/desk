//! Canonical CBOR (`edict.canonical-cbor/v1`) room node attachments (zero floats).

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use serde::{Deserialize, Serialize};
use warp_core::{AtomPayload, AttachmentValue};

use crate::error::KernelError;
use crate::schema::{TY_ATOM_CBOR, ty_id};

/// Participant role in the room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantRole {
    /// Human participant (Rank 1 speech priority).
    Human,
    /// Configured AI fixture agent eligible to bid and answer mentions.
    Agent,
}

/// Floor lifecycle phase (§§2–5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FloorPhase {
    /// Quiet room waiting for human speech.
    Idle,
    /// Waiting for debounce deadline (`1500` ms human, `300` ms request, `400` ms bot).
    Debouncing,
    /// Active `BidRound` collecting per-agent slot responses before `bid_deadline_ms`.
    Bidding,
    /// Active `FloorLease` waiting out typing jitter before generation begins.
    Typing,
    /// Active `FloorLease` with one outstanding `GenerationInvocation`.
    Generating,
}

impl FloorPhase {
    /// Returns the canonical lowercase snake-case label stored in CBOR room attachments.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Debouncing => "debouncing",
            Self::Bidding => "bidding",
            Self::Typing => "typing",
            Self::Generating => "generating",
        }
    }

    fn from_str(raw: &str) -> Result<Self, KernelError> {
        match raw {
            "idle" => Ok(Self::Idle),
            "debouncing" => Ok(Self::Debouncing),
            "bidding" => Ok(Self::Bidding),
            "typing" => Ok(Self::Typing),
            "generating" => Ok(Self::Generating),
            other => Err(KernelError::CanonicalAtom {
                context: "FloorPhase",
                detail: format!("unknown phase {other}"),
            }),
        }
    }
}

/// Provenance tag stored on a published `Message` atom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MessageOrigin {
    /// Published directly from a human submission.
    Human {
        /// Recorded host submission identifier.
        submission_id: String,
    },
    /// Published by admitting an agent `GenerationCompletion`.
    Agent {
        /// Consumed `GenerationInvocation` identifier.
        invocation_id: String,
        /// `FloorLease` identifier that authorized generation.
        lease_id: String,
        /// `AwardDecision` identifier explaining how the lease was won.
        award_decision_id: String,
        /// `Observation` identifier supplied to generation.
        generation_observation_id: String,
        /// Explicit fixture provenance label (§1).
        fixture_label: String,
    },
}

/// Queue state of an active `MentionRequest` node in room state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestNodeState {
    /// Waiting in queue for floor grant.
    Pending,
    /// Currently granted to an active direct-answer `FloorLease`.
    Assigned,
    /// Suspended because `consecutive_bots` reached the 3-bot ceiling (§5).
    Suspended,
}

/// Mutually exclusive state of a preallocated `BidSlot` (§5, §6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BidSlotState {
    /// Preallocated slot awaiting bidder response or deadline.
    Pending,
    /// Bidder explicitly declined to speak (carries no score).
    Pass {
        /// Accepted bid submission identifier.
        submission_id: String,
    },
    /// Bidder submitted a score in `0..=100` integer tenths.
    Score {
        /// Raw score in `0..=100` integer tenths.
        score_tenths: u32,
        /// Accepted bid submission identifier.
        submission_id: String,
    },
    /// Bid deadline elapsed with no valid submission (distinct from `Pass`).
    TimedOut,
}

/// Award basis for a `FloorLease` (§2: either a resolved round or a direct request).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LeaseGrantBasis {
    /// Won a completed `BidRound`.
    ResolvedRound {
        /// Retired `BidRound` identifier.
        round_id: String,
        /// Winning `BidSlot` identifier.
        winning_slot_id: String,
    },
    /// Granted directly from the oldest pending `MentionRequest`.
    DirectRequest {
        /// `MentionRequest` identifier being answered.
        request_id: String,
        /// Originating human `Message` identifier.
        origin_message_id: String,
    },
}

/// Typed room atom stored inside `warp-core` node attachments as `edict.canonical-cbor/v1`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "atom_type", rename_all = "snake_case")]
pub enum RoomAtom {
    /// Root `Chat` node payload.
    Chat {
        /// Stable room identifier.
        room_id: String,
        /// Human-readable title.
        title: String,
        /// Policy version governing this room.
        policy_version: String,
        /// Base bid threshold in integer tenths (`70`).
        base_threshold_tenths: u32,
        /// Escalation per consecutive bot turn in integer tenths (`15`).
        escalation_per_bot_tenths: u32,
        /// Recency penalty in integer tenths (`20`).
        recency_penalty_tenths: u32,
        /// Transcript suffix length checked for recency penalty (`2`).
        recency_turn_window: u32,
        /// Maximum consecutive bot turns before requiring human input (`3`).
        max_consecutive_bots: u32,
    },
    /// `Participant` node payload.
    Participant {
        /// Stable handle (`james`, `agy`, `codex`, `local`).
        participant_id: String,
        /// Display name.
        display_name: String,
        /// Human vs Agent role.
        role: ParticipantRole,
        /// Unique seat number (`0..N`, used for score ties).
        seat: u32,
        /// Agent configuration revision (`RFC 0007`).
        config_rev: String,
    },
    /// `TranscriptIndex` node payload.
    Transcript {
        /// Total published messages (`0..`).
        count: u64,
        /// Head message ID (`""` when empty).
        head_id: String,
        /// Tail message ID (`""` when empty).
        tail_id: String,
    },
    /// Immutable `Message` node payload.
    Message {
        /// Stable message ID (`m1`, `m2`, …).
        message_id: String,
        /// 1-based transcript sequence number.
        seq: u64,
        /// Author participant handle.
        author_id: String,
        /// Message body text.
        text: String,
        /// Logical batch time when published.
        posted_at_ms: u64,
        /// Room epoch after this message was appended.
        epoch_at_post: u64,
        /// Deduplicated mentioned agent handles in textual order.
        mentioned_agents: Vec<String>,
        /// Human submission or agent invocation provenance.
        origin: MessageOrigin,
    },
    /// `Floor` controller node payload.
    Floor {
        /// Monotonic room epoch counter.
        epoch: u64,
        /// Current floor phase.
        phase: FloorPhase,
        /// Consecutive bot replies since last human post (`0..=3`).
        consecutive_bots: u32,
        /// Logical time of the most recent room-mutating batch.
        last_logical_time_ms: u64,
        /// Applicable absolute deadline (`None` when `Idle` or round awaits immediate resolution).
        deadline_ms: Option<u64>,
        /// Active `BidRound` ID when `phase == Bidding`.
        active_round_id: Option<String>,
        /// Active `FloorLease` ID when `phase == Typing | Generating`.
        active_lease_id: Option<String>,
        /// Ordered queue of live `MentionRequest` IDs (front to back).
        request_queue: Vec<String>,
        /// True when remaining requests are suspended at the 3-bot cap.
        requests_suspended_at_cap: bool,
    },
    /// Live `MentionRequest` node payload.
    MentionRequest {
        /// Stable request ID (`req-1`, …).
        request_id: String,
        /// Queue sort key (supports O(1) return-to-front on interrupted direct answer).
        order_key: i64,
        /// Addressed agent handle.
        target_agent_id: String,
        /// Originating human message ID.
        origin_message_id: String,
        /// Originating human submission ID.
        origin_submission_id: String,
        /// Current request state (`Pending`, `Assigned`, `Suspended`).
        state: RequestNodeState,
    },
    /// Active `BidRound` node payload.
    BidRound {
        /// Stable round ID.
        round_id: String,
        /// Room epoch for this round.
        epoch: u64,
        /// Logical time when opened.
        opened_at_ms: u64,
        /// Absolute bid collection deadline (`opened_at_ms + 2000`).
        bid_deadline_ms: u64,
        /// Required qualifying threshold in integer tenths (`70`, `85`, `100`).
        threshold_tenths: u32,
        /// Preallocated `BidSlot` IDs in seat order.
        slot_ids: Vec<String>,
        /// Parent round ID when reissued during Branch Activation (§7).
        reissued_from_round_id: Option<String>,
    },
    /// Preallocated per-agent `BidSlot` node payload.
    BidSlot {
        /// Stable slot ID.
        slot_id: String,
        /// Owning `BidRound` ID.
        round_id: String,
        /// Room epoch.
        epoch: u64,
        /// Bidder agent handle.
        agent_id: String,
        /// Bidder seat index.
        seat: u32,
        /// Bound `BidObservation` ID supplied to the agent.
        bid_observation_id: String,
        /// Current slot disposition (`Pending`, `Pass`, `Score`, `TimedOut`).
        state: BidSlotState,
        /// Parent slot ID when reissued during Branch Activation (§7).
        reissued_from_slot_id: Option<String>,
    },
    /// Active `FloorLease` node payload.
    FloorLease {
        /// Stable lease ID.
        lease_id: String,
        /// Room epoch.
        epoch: u64,
        /// Holder agent handle.
        holder_agent_id: String,
        /// Associated `AwardDecision` record ID.
        award_decision_id: String,
        /// Single award basis (`ResolvedRound` or `DirectRequest`).
        basis: LeaseGrantBasis,
        /// Logical time when granted.
        granted_at_ms: u64,
        /// Recorded jitter duration (`800..=2500` ms).
        jitter_ms: u64,
        /// Absolute typing completion deadline (`granted_at_ms + jitter_ms`).
        typing_deadline_ms: u64,
        /// Outstanding `GenerationInvocation` ID once typing completes.
        active_invocation_id: Option<String>,
        /// Parent lease ID when rebound during Branch Activation (§7).
        reissued_from_lease_id: Option<String>,
    },
    /// Active `GenerationInvocation` node payload.
    Invocation {
        /// Stable invocation ID.
        invocation_id: String,
        /// Owning worldline ID (`w0`, `w1`, …).
        worldline_id: String,
        /// Authorizing `FloorLease` ID.
        lease_id: String,
        /// Expected room epoch.
        epoch: u64,
        /// Holder agent handle.
        holder_agent_id: String,
        /// Bound `GenerationObservation` ID supplied to generation.
        generation_observation_id: String,
        /// Logical time when issued.
        issued_at_ms: u64,
        /// Absolute generation deadline (`issued_at_ms + 10000`).
        generation_deadline_ms: u64,
        /// Parent invocation ID when reissued during Branch Activation (§7).
        reissued_from_invocation_id: Option<String>,
    },
}

impl RoomAtom {
    /// Encodes this room atom into an Echo `AttachmentValue::Atom` using canonical CBOR v1.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::CanonicalAtom`] if canonical CBOR encoding fails.
    pub fn to_attachment(&self) -> Result<AttachmentValue, KernelError> {
        let canonical = self.to_canonical_value();
        let bytes =
            encode_canonical_cbor_v1(&canonical).map_err(|err| KernelError::CanonicalAtom {
                context: "encode_canonical_cbor_v1",
                detail: err.to_string(),
            })?;
        Ok(AttachmentValue::Atom(AtomPayload::new(
            ty_id(TY_ATOM_CBOR),
            bytes.into(),
        )))
    }

    /// Decodes a `RoomAtom` from an Echo `AttachmentValue`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::CanonicalAtom`] if the attachment is not a valid canonical CBOR room atom.
    pub fn from_attachment(value: &AttachmentValue) -> Result<Self, KernelError> {
        let AttachmentValue::Atom(payload) = value else {
            return Err(KernelError::CanonicalAtom {
                context: "from_attachment",
                detail: "expected AttachmentValue::Atom".to_owned(),
            });
        };
        let canonical = decode_canonical_cbor_v1(payload.bytes.as_ref()).map_err(|err| {
            KernelError::CanonicalAtom {
                context: "decode_canonical_cbor_v1",
                detail: err.to_string(),
            }
        })?;
        Self::from_canonical_value(&canonical)
    }

    fn to_canonical_value(&self) -> CanonicalValueV1 {
        match self {
            Self::Chat {
                room_id,
                title,
                policy_version,
                base_threshold_tenths,
                escalation_per_bot_tenths,
                recency_penalty_tenths,
                recency_turn_window,
                max_consecutive_bots,
            } => cmap(vec![
                ("base_threshold_tenths", cu32(*base_threshold_tenths)),
                (
                    "escalation_per_bot_tenths",
                    cu32(*escalation_per_bot_tenths),
                ),
                ("k", ctext("chat")),
                ("max_consecutive_bots", cu32(*max_consecutive_bots)),
                ("policy_version", ctext(policy_version)),
                ("recency_penalty_tenths", cu32(*recency_penalty_tenths)),
                ("recency_turn_window", cu32(*recency_turn_window)),
                ("room_id", ctext(room_id)),
                ("title", ctext(title)),
            ]),
            Self::Participant {
                participant_id,
                display_name,
                role,
                seat,
                config_rev,
            } => cmap(vec![
                ("config_rev", ctext(config_rev)),
                ("display_name", ctext(display_name)),
                ("k", ctext("participant")),
                ("participant_id", ctext(participant_id)),
                (
                    "role",
                    ctext(match role {
                        ParticipantRole::Human => "human",
                        ParticipantRole::Agent => "agent",
                    }),
                ),
                ("seat", cu32(*seat)),
            ]),
            Self::Transcript {
                count,
                head_id,
                tail_id,
            } => cmap(vec![
                ("count", cu64(*count)),
                ("head_id", ctext(head_id)),
                ("k", ctext("transcript")),
                ("tail_id", ctext(tail_id)),
            ]),
            Self::Message {
                message_id,
                seq,
                author_id,
                text,
                posted_at_ms,
                epoch_at_post,
                mentioned_agents,
                origin,
            } => {
                let origin_val = match origin {
                    MessageOrigin::Human { submission_id } => cmap(vec![
                        ("kind", ctext("human")),
                        ("submission_id", ctext(submission_id)),
                    ]),
                    MessageOrigin::Agent {
                        invocation_id,
                        lease_id,
                        award_decision_id,
                        generation_observation_id,
                        fixture_label,
                    } => cmap(vec![
                        ("award_decision_id", ctext(award_decision_id)),
                        ("fixture_label", ctext(fixture_label)),
                        (
                            "generation_observation_id",
                            ctext(generation_observation_id),
                        ),
                        ("invocation_id", ctext(invocation_id)),
                        ("kind", ctext("agent")),
                        ("lease_id", ctext(lease_id)),
                    ]),
                };
                cmap(vec![
                    ("author_id", ctext(author_id)),
                    ("epoch_at_post", cu64(*epoch_at_post)),
                    ("k", ctext("message")),
                    (
                        "mentioned_agents",
                        CanonicalValueV1::Array(
                            mentioned_agents.iter().map(|s| ctext(s)).collect(),
                        ),
                    ),
                    ("message_id", ctext(message_id)),
                    ("origin", origin_val),
                    ("posted_at_ms", cu64(*posted_at_ms)),
                    ("seq", cu64(*seq)),
                    ("text", ctext(text)),
                ])
            }
            Self::Floor {
                epoch,
                phase,
                consecutive_bots,
                last_logical_time_ms,
                deadline_ms,
                active_round_id,
                active_lease_id,
                request_queue,
                requests_suspended_at_cap,
            } => cmap(vec![
                ("active_lease_id", copt_text(active_lease_id.as_deref())),
                ("active_round_id", copt_text(active_round_id.as_deref())),
                ("consecutive_bots", cu32(*consecutive_bots)),
                ("deadline_ms", copt_u64(*deadline_ms)),
                ("epoch", cu64(*epoch)),
                ("k", ctext("floor")),
                ("last_logical_time_ms", cu64(*last_logical_time_ms)),
                ("phase", ctext(phase.as_str())),
                (
                    "request_queue",
                    CanonicalValueV1::Array(request_queue.iter().map(|s| ctext(s)).collect()),
                ),
                (
                    "requests_suspended_at_cap",
                    CanonicalValueV1::Bool(*requests_suspended_at_cap),
                ),
            ]),
            Self::MentionRequest {
                request_id,
                order_key,
                target_agent_id,
                origin_message_id,
                origin_submission_id,
                state,
            } => cmap(vec![
                ("k", ctext("mention_request")),
                (
                    "order_key",
                    CanonicalValueV1::Integer(i128::from(*order_key)),
                ),
                ("origin_message_id", ctext(origin_message_id)),
                ("origin_submission_id", ctext(origin_submission_id)),
                ("request_id", ctext(request_id)),
                (
                    "state",
                    ctext(match state {
                        RequestNodeState::Pending => "pending",
                        RequestNodeState::Assigned => "assigned",
                        RequestNodeState::Suspended => "suspended",
                    }),
                ),
                ("target_agent_id", ctext(target_agent_id)),
            ]),
            Self::BidRound {
                round_id,
                epoch,
                opened_at_ms,
                bid_deadline_ms,
                threshold_tenths,
                slot_ids,
                reissued_from_round_id,
            } => cmap(vec![
                ("bid_deadline_ms", cu64(*bid_deadline_ms)),
                ("epoch", cu64(*epoch)),
                ("k", ctext("bid_round")),
                ("opened_at_ms", cu64(*opened_at_ms)),
                (
                    "reissued_from_round_id",
                    copt_text(reissued_from_round_id.as_deref()),
                ),
                ("round_id", ctext(round_id)),
                (
                    "slot_ids",
                    CanonicalValueV1::Array(slot_ids.iter().map(|s| ctext(s)).collect()),
                ),
                ("threshold_tenths", cu32(*threshold_tenths)),
            ]),
            Self::BidSlot {
                slot_id,
                round_id,
                epoch,
                agent_id,
                seat,
                bid_observation_id,
                state,
                reissued_from_slot_id,
            } => {
                let state_val = match state {
                    BidSlotState::Pending => cmap(vec![("status", ctext("pending"))]),
                    BidSlotState::Pass { submission_id } => cmap(vec![
                        ("status", ctext("pass")),
                        ("submission_id", ctext(submission_id)),
                    ]),
                    BidSlotState::Score {
                        score_tenths,
                        submission_id,
                    } => cmap(vec![
                        ("score_tenths", cu32(*score_tenths)),
                        ("status", ctext("score")),
                        ("submission_id", ctext(submission_id)),
                    ]),
                    BidSlotState::TimedOut => cmap(vec![("status", ctext("timed_out"))]),
                };
                cmap(vec![
                    ("agent_id", ctext(agent_id)),
                    ("bid_observation_id", ctext(bid_observation_id)),
                    ("epoch", cu64(*epoch)),
                    ("k", ctext("bid_slot")),
                    (
                        "reissued_from_slot_id",
                        copt_text(reissued_from_slot_id.as_deref()),
                    ),
                    ("round_id", ctext(round_id)),
                    ("seat", cu32(*seat)),
                    ("slot_id", ctext(slot_id)),
                    ("state", state_val),
                ])
            }
            Self::FloorLease {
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
            } => {
                let basis_val = match basis {
                    LeaseGrantBasis::ResolvedRound {
                        round_id,
                        winning_slot_id,
                    } => cmap(vec![
                        ("kind", ctext("resolved_round")),
                        ("round_id", ctext(round_id)),
                        ("winning_slot_id", ctext(winning_slot_id)),
                    ]),
                    LeaseGrantBasis::DirectRequest {
                        request_id,
                        origin_message_id,
                    } => cmap(vec![
                        ("kind", ctext("direct_request")),
                        ("origin_message_id", ctext(origin_message_id)),
                        ("request_id", ctext(request_id)),
                    ]),
                };
                cmap(vec![
                    (
                        "active_invocation_id",
                        copt_text(active_invocation_id.as_deref()),
                    ),
                    ("award_decision_id", ctext(award_decision_id)),
                    ("basis", basis_val),
                    ("epoch", cu64(*epoch)),
                    ("granted_at_ms", cu64(*granted_at_ms)),
                    ("holder_agent_id", ctext(holder_agent_id)),
                    ("jitter_ms", cu64(*jitter_ms)),
                    ("k", ctext("floor_lease")),
                    ("lease_id", ctext(lease_id)),
                    (
                        "reissued_from_lease_id",
                        copt_text(reissued_from_lease_id.as_deref()),
                    ),
                    ("typing_deadline_ms", cu64(*typing_deadline_ms)),
                ])
            }
            Self::Invocation {
                invocation_id,
                worldline_id,
                lease_id,
                epoch,
                holder_agent_id,
                generation_observation_id,
                issued_at_ms,
                generation_deadline_ms,
                reissued_from_invocation_id,
            } => cmap(vec![
                ("epoch", cu64(*epoch)),
                ("generation_deadline_ms", cu64(*generation_deadline_ms)),
                (
                    "generation_observation_id",
                    ctext(generation_observation_id),
                ),
                ("holder_agent_id", ctext(holder_agent_id)),
                ("invocation_id", ctext(invocation_id)),
                ("issued_at_ms", cu64(*issued_at_ms)),
                ("k", ctext("invocation")),
                ("lease_id", ctext(lease_id)),
                (
                    "reissued_from_invocation_id",
                    copt_text(reissued_from_invocation_id.as_deref()),
                ),
                ("worldline_id", ctext(worldline_id)),
            ]),
        }
    }

    fn from_canonical_value(val: &CanonicalValueV1) -> Result<Self, KernelError> {
        let entries = as_map(val, "RoomAtom")?;
        let kind = req_text(entries, "k")?;
        match kind {
            "chat" => Ok(Self::Chat {
                room_id: req_text(entries, "room_id")?.to_owned(),
                title: req_text(entries, "title")?.to_owned(),
                policy_version: req_text(entries, "policy_version")?.to_owned(),
                base_threshold_tenths: req_u32(entries, "base_threshold_tenths")?,
                escalation_per_bot_tenths: req_u32(entries, "escalation_per_bot_tenths")?,
                recency_penalty_tenths: req_u32(entries, "recency_penalty_tenths")?,
                recency_turn_window: req_u32(entries, "recency_turn_window")?,
                max_consecutive_bots: req_u32(entries, "max_consecutive_bots")?,
            }),
            "participant" => Ok(Self::Participant {
                participant_id: req_text(entries, "participant_id")?.to_owned(),
                display_name: req_text(entries, "display_name")?.to_owned(),
                role: match req_text(entries, "role")? {
                    "human" => ParticipantRole::Human,
                    "agent" => ParticipantRole::Agent,
                    other => {
                        return Err(KernelError::CanonicalAtom {
                            context: "ParticipantRole",
                            detail: format!("unknown role {other}"),
                        });
                    }
                },
                seat: req_u32(entries, "seat")?,
                config_rev: req_text(entries, "config_rev")?.to_owned(),
            }),
            "transcript" => Ok(Self::Transcript {
                count: req_u64(entries, "count")?,
                head_id: req_text(entries, "head_id")?.to_owned(),
                tail_id: req_text(entries, "tail_id")?.to_owned(),
            }),
            "message" => {
                let origin_map = as_map(req_val(entries, "origin")?, "MessageOrigin")?;
                let origin = match req_text(origin_map, "kind")? {
                    "human" => MessageOrigin::Human {
                        submission_id: req_text(origin_map, "submission_id")?.to_owned(),
                    },
                    "agent" => MessageOrigin::Agent {
                        invocation_id: req_text(origin_map, "invocation_id")?.to_owned(),
                        lease_id: req_text(origin_map, "lease_id")?.to_owned(),
                        award_decision_id: req_text(origin_map, "award_decision_id")?.to_owned(),
                        generation_observation_id: req_text(
                            origin_map,
                            "generation_observation_id",
                        )?
                        .to_owned(),
                        fixture_label: req_text(origin_map, "fixture_label")?.to_owned(),
                    },
                    other => {
                        return Err(KernelError::CanonicalAtom {
                            context: "MessageOrigin",
                            detail: format!("unknown origin kind {other}"),
                        });
                    }
                };
                Ok(Self::Message {
                    message_id: req_text(entries, "message_id")?.to_owned(),
                    seq: req_u64(entries, "seq")?,
                    author_id: req_text(entries, "author_id")?.to_owned(),
                    text: req_text(entries, "text")?.to_owned(),
                    posted_at_ms: req_u64(entries, "posted_at_ms")?,
                    epoch_at_post: req_u64(entries, "epoch_at_post")?,
                    mentioned_agents: req_text_vec(entries, "mentioned_agents")?,
                    origin,
                })
            }
            "floor" => Ok(Self::Floor {
                epoch: req_u64(entries, "epoch")?,
                phase: FloorPhase::from_str(req_text(entries, "phase")?)?,
                consecutive_bots: req_u32(entries, "consecutive_bots")?,
                last_logical_time_ms: req_u64(entries, "last_logical_time_ms")?,
                deadline_ms: opt_u64(entries, "deadline_ms")?,
                active_round_id: opt_text(entries, "active_round_id")?,
                active_lease_id: opt_text(entries, "active_lease_id")?,
                request_queue: req_text_vec(entries, "request_queue")?,
                requests_suspended_at_cap: req_bool(entries, "requests_suspended_at_cap")?,
            }),
            "mention_request" => Ok(Self::MentionRequest {
                request_id: req_text(entries, "request_id")?.to_owned(),
                order_key: req_i64(entries, "order_key")?,
                target_agent_id: req_text(entries, "target_agent_id")?.to_owned(),
                origin_message_id: req_text(entries, "origin_message_id")?.to_owned(),
                origin_submission_id: req_text(entries, "origin_submission_id")?.to_owned(),
                state: match req_text(entries, "state")? {
                    "pending" => RequestNodeState::Pending,
                    "assigned" => RequestNodeState::Assigned,
                    "suspended" => RequestNodeState::Suspended,
                    other => {
                        return Err(KernelError::CanonicalAtom {
                            context: "RequestNodeState",
                            detail: format!("unknown state {other}"),
                        });
                    }
                },
            }),
            "bid_round" => Ok(Self::BidRound {
                round_id: req_text(entries, "round_id")?.to_owned(),
                epoch: req_u64(entries, "epoch")?,
                opened_at_ms: req_u64(entries, "opened_at_ms")?,
                bid_deadline_ms: req_u64(entries, "bid_deadline_ms")?,
                threshold_tenths: req_u32(entries, "threshold_tenths")?,
                slot_ids: req_text_vec(entries, "slot_ids")?,
                reissued_from_round_id: opt_text(entries, "reissued_from_round_id")?,
            }),
            "bid_slot" => {
                let state_map = as_map(req_val(entries, "state")?, "BidSlotState")?;
                let state = match req_text(state_map, "status")? {
                    "pending" => BidSlotState::Pending,
                    "pass" => BidSlotState::Pass {
                        submission_id: req_text(state_map, "submission_id")?.to_owned(),
                    },
                    "score" => BidSlotState::Score {
                        score_tenths: req_u32(state_map, "score_tenths")?,
                        submission_id: req_text(state_map, "submission_id")?.to_owned(),
                    },
                    "timed_out" => BidSlotState::TimedOut,
                    other => {
                        return Err(KernelError::CanonicalAtom {
                            context: "BidSlotState",
                            detail: format!("unknown status {other}"),
                        });
                    }
                };
                Ok(Self::BidSlot {
                    slot_id: req_text(entries, "slot_id")?.to_owned(),
                    round_id: req_text(entries, "round_id")?.to_owned(),
                    epoch: req_u64(entries, "epoch")?,
                    agent_id: req_text(entries, "agent_id")?.to_owned(),
                    seat: req_u32(entries, "seat")?,
                    bid_observation_id: req_text(entries, "bid_observation_id")?.to_owned(),
                    state,
                    reissued_from_slot_id: opt_text(entries, "reissued_from_slot_id")?,
                })
            }
            "floor_lease" => {
                let basis_map = as_map(req_val(entries, "basis")?, "LeaseGrantBasis")?;
                let basis = match req_text(basis_map, "kind")? {
                    "resolved_round" => LeaseGrantBasis::ResolvedRound {
                        round_id: req_text(basis_map, "round_id")?.to_owned(),
                        winning_slot_id: req_text(basis_map, "winning_slot_id")?.to_owned(),
                    },
                    "direct_request" => LeaseGrantBasis::DirectRequest {
                        request_id: req_text(basis_map, "request_id")?.to_owned(),
                        origin_message_id: req_text(basis_map, "origin_message_id")?.to_owned(),
                    },
                    other => {
                        return Err(KernelError::CanonicalAtom {
                            context: "LeaseGrantBasis",
                            detail: format!("unknown basis {other}"),
                        });
                    }
                };
                Ok(Self::FloorLease {
                    lease_id: req_text(entries, "lease_id")?.to_owned(),
                    epoch: req_u64(entries, "epoch")?,
                    holder_agent_id: req_text(entries, "holder_agent_id")?.to_owned(),
                    award_decision_id: req_text(entries, "award_decision_id")?.to_owned(),
                    basis,
                    granted_at_ms: req_u64(entries, "granted_at_ms")?,
                    jitter_ms: req_u64(entries, "jitter_ms")?,
                    typing_deadline_ms: req_u64(entries, "typing_deadline_ms")?,
                    active_invocation_id: opt_text(entries, "active_invocation_id")?,
                    reissued_from_lease_id: opt_text(entries, "reissued_from_lease_id")?,
                })
            }
            "invocation" => Ok(Self::Invocation {
                invocation_id: req_text(entries, "invocation_id")?.to_owned(),
                worldline_id: req_text(entries, "worldline_id")?.to_owned(),
                lease_id: req_text(entries, "lease_id")?.to_owned(),
                epoch: req_u64(entries, "epoch")?,
                holder_agent_id: req_text(entries, "holder_agent_id")?.to_owned(),
                generation_observation_id: req_text(entries, "generation_observation_id")?
                    .to_owned(),
                issued_at_ms: req_u64(entries, "issued_at_ms")?,
                generation_deadline_ms: req_u64(entries, "generation_deadline_ms")?,
                reissued_from_invocation_id: opt_text(entries, "reissued_from_invocation_id")?,
            }),
            other => Err(KernelError::CanonicalAtom {
                context: "RoomAtom",
                detail: format!("unknown atom kind {other}"),
            }),
        }
    }
}

fn ctext(s: &str) -> CanonicalValueV1 {
    CanonicalValueV1::Text(s.to_owned())
}

fn copt_text(s: Option<&str>) -> CanonicalValueV1 {
    match s {
        Some(v) => CanonicalValueV1::Text(v.to_owned()),
        None => CanonicalValueV1::Null,
    }
}

fn cu64(n: u64) -> CanonicalValueV1 {
    CanonicalValueV1::Integer(i128::from(n))
}

fn copt_u64(n: Option<u64>) -> CanonicalValueV1 {
    match n {
        Some(v) => CanonicalValueV1::Integer(i128::from(v)),
        None => CanonicalValueV1::Null,
    }
}

fn cu32(n: u32) -> CanonicalValueV1 {
    CanonicalValueV1::Integer(i128::from(n))
}

fn cmap(mut pairs: Vec<(&str, CanonicalValueV1)>) -> CanonicalValueV1 {
    pairs.sort_by(|(ka, _), (kb, _)| {
        ka.len()
            .cmp(&kb.len())
            .then_with(|| ka.as_bytes().cmp(kb.as_bytes()))
    });
    CanonicalValueV1::Map(
        pairs
            .into_iter()
            .map(|(k, v)| (CanonicalValueV1::Text(k.to_owned()), v))
            .collect(),
    )
}

fn as_map<'a>(
    val: &'a CanonicalValueV1,
    context: &'static str,
) -> Result<&'a [(CanonicalValueV1, CanonicalValueV1)], KernelError> {
    match val {
        CanonicalValueV1::Map(entries) => Ok(entries.as_slice()),
        _ => Err(KernelError::CanonicalAtom {
            context,
            detail: "expected CBOR map".to_owned(),
        }),
    }
}

fn req_val<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<&'a CanonicalValueV1, KernelError> {
    for (k, v) in entries {
        if let CanonicalValueV1::Text(name) = k
            && name == key
        {
            return Ok(v);
        }
    }
    Err(KernelError::CanonicalAtom {
        context: "req_val",
        detail: format!("missing required CBOR map key {key}"),
    })
}

fn req_text<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<&'a str, KernelError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Text(s) => Ok(s.as_str()),
        _ => Err(KernelError::CanonicalAtom {
            context: "req_text",
            detail: format!("expected UTF-8 string for key {key}"),
        }),
    }
}

fn opt_text(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<Option<String>, KernelError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Null => Ok(None),
        CanonicalValueV1::Text(s) => Ok(Some(s.clone())),
        _ => Err(KernelError::CanonicalAtom {
            context: "opt_text",
            detail: format!("expected string or null for key {key}"),
        }),
    }
}

fn req_text_vec(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<Vec<String>, KernelError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    CanonicalValueV1::Text(s) => out.push(s.clone()),
                    _ => {
                        return Err(KernelError::CanonicalAtom {
                            context: "req_text_vec",
                            detail: format!("expected text array item in {key}"),
                        });
                    }
                }
            }
            Ok(out)
        }
        _ => Err(KernelError::CanonicalAtom {
            context: "req_text_vec",
            detail: format!("expected array for key {key}"),
        }),
    }
}

fn req_bool(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<bool, KernelError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Bool(b) => Ok(*b),
        _ => Err(KernelError::CanonicalAtom {
            context: "req_bool",
            detail: format!("expected bool for key {key}"),
        }),
    }
}

fn req_u64(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<u64, KernelError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Integer(n) => u64::try_from(*n).map_err(|_| KernelError::CanonicalAtom {
            context: "req_u64",
            detail: format!("out-of-range u64 for key {key}"),
        }),
        _ => Err(KernelError::CanonicalAtom {
            context: "req_u64",
            detail: format!("expected integer for key {key}"),
        }),
    }
}

fn opt_u64(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<Option<u64>, KernelError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Null => Ok(None),
        CanonicalValueV1::Integer(n) => {
            u64::try_from(*n)
                .map(Some)
                .map_err(|_| KernelError::CanonicalAtom {
                    context: "opt_u64",
                    detail: format!("out-of-range u64 for key {key}"),
                })
        }
        _ => Err(KernelError::CanonicalAtom {
            context: "opt_u64",
            detail: format!("expected integer or null for key {key}"),
        }),
    }
}

fn req_u32(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<u32, KernelError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Integer(n) => u32::try_from(*n).map_err(|_| KernelError::CanonicalAtom {
            context: "req_u32",
            detail: format!("out-of-range u32 for key {key}"),
        }),
        _ => Err(KernelError::CanonicalAtom {
            context: "req_u32",
            detail: format!("expected u32 integer for key {key}"),
        }),
    }
}

fn req_i64(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<i64, KernelError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Integer(n) => i64::try_from(*n).map_err(|_| KernelError::CanonicalAtom {
            context: "req_i64",
            detail: format!("out-of-range i64 for key {key}"),
        }),
        _ => Err(KernelError::CanonicalAtom {
            context: "req_i64",
            detail: format!("expected i64 integer for key {key}"),
        }),
    }
}
