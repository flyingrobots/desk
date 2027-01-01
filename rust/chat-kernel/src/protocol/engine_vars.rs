//! Engine-level `cmd/chat/*` EINT v1 command variable payloads.

use serde::{Deserialize, Serialize};

use crate::cbor_atoms::{BidSlotState, FloorPhase, LeaseGrantBasis};
use crate::evidence::SubmittedBidValue;

/// One human message entry inside [`PostHumanVars`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdmittedHumanEntry {
    /// Assigned message ID (`m1`, `m2`, …).
    pub message_id: String,
    /// Assigned 1-based transcript sequence number.
    pub seq: u64,
    /// Assigned room epoch at post.
    pub epoch_at_post: u64,
    /// Author participant ID.
    pub author_id: String,
    /// Raw text.
    pub text: String,
    /// Submission ID.
    pub submission_id: String,
    /// Deduplicated mentioned agent handles in textual order.
    pub mentioned_agents: Vec<String>,
    /// Newly allocated mention request records `(request_id, order_key, target_agent_id)`.
    pub new_requests: Vec<(String, i64, String)>,
}

/// Command variables for `cmd/chat/post_human_message` (`OP_POST_HUMAN_MESSAGE`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostHumanVars {
    /// Logical batch timestamp.
    pub batch_time_ms: u64,
    /// Folded human posts in ingress order.
    pub entries: Vec<AdmittedHumanEntry>,
    /// Request ID returned to front due to interrupting a direct answer, with new `order_key`.
    pub requeued_front_request: Option<(String, i64)>,
    /// Existing suspended request IDs unsuspended by this human post.
    pub unsuspended_request_ids: Vec<String>,
    /// Final ordered `request_queue` IDs on `Floor`.
    pub next_request_queue: Vec<String>,
    /// Next floor phase (`Debouncing` or `Idle` if zero agents).
    pub next_phase: FloorPhase,
    /// Next debounce deadline (`300` ms with pending requests, else `1500` ms).
    pub next_deadline_ms: Option<u64>,
}

/// Preallocated slot spec when opening a `BidRound` in [`EvaluateDebounceVars`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewBidSlotSpec {
    /// Preallocated slot ID.
    pub slot_id: String,
    /// Bidder agent handle.
    pub agent_id: String,
    /// Bidder seat number.
    pub seat: u32,
    /// Bound bid observation ID.
    pub bid_observation_id: String,
}

/// Command variables for `cmd/chat/evaluate_debounce` (`OP_EVALUATE_DEBOUNCE`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum EvaluateDebounceVars {
    /// Grant oldest pending `MentionRequest` directly without opening a bid round.
    GrantDirectRequest {
        /// Logical batch timestamp.
        batch_time_ms: u64,
        /// Request ID being assigned.
        request_id: String,
        /// Target agent handle.
        target_agent_id: String,
        /// Originating human message ID.
        origin_message_id: String,
        /// Award decision ID.
        award_decision_id: String,
        /// Allocated lease ID.
        lease_id: String,
        /// Recorded jitter (`800..=2500` ms).
        jitter_ms: u64,
        /// Typing completion deadline (`batch_time_ms + jitter_ms`).
        typing_deadline_ms: u64,
    },
    /// Open a parallel `BidRound` with preallocated per-agent `BidSlot`s.
    OpenBidRound {
        /// Logical batch timestamp.
        batch_time_ms: u64,
        /// Allocated round ID.
        round_id: String,
        /// Bid collection deadline (`batch_time_ms + 2000`).
        bid_deadline_ms: u64,
        /// Qualifying threshold (`70 + 15 * consecutive_bots`).
        threshold_tenths: u32,
        /// Preallocated slots in seat order.
        slots: Vec<NewBidSlotSpec>,
    },
}

/// Command variables for `cmd/chat/record_bid` (`OP_RECORD_BID`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordBidVars {
    /// Submission ID (ensures distinct `IngressEnvelope::ingress_id()` across duplicate bids!).
    pub submission_id: String,
    /// Target `BidRound` ID.
    pub round_id: String,
    /// Target `BidSlot` ID.
    pub slot_id: String,
    /// Bidder agent handle.
    pub agent_id: String,
    /// Expected room epoch.
    pub expected_epoch: u64,
    /// Submitted pass or `0..=100` integer-tenths score.
    pub bid: SubmittedBidValue,
}

/// Command variables for `cmd/chat/resolve_bids` (`OP_RESOLVE_BIDS`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveBidsVars {
    /// Logical batch timestamp.
    pub batch_time_ms: u64,
    /// Round ID being retired.
    pub round_id: String,
    /// Recent message IDs read for recency penalty (`0..=2`).
    pub recent_message_ids: Vec<String>,
    /// Award decision ID.
    pub award_decision_id: String,
    /// Winning grant `(lease_id, winner_agent_id, winning_slot_id, jitter_ms, typing_deadline_ms)` or `None` -> `Idle`.
    pub winner_lease: Option<(String, String, String, u64, u64)>,
}

/// Command variables for `cmd/chat/begin_generation` (`OP_BEGIN_GENERATION`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeginGenerationVars {
    /// Logical batch timestamp.
    pub batch_time_ms: u64,
    /// Active lease ID transitioning from `Typing` to `Generating`.
    pub lease_id: String,
    /// Allocated generation invocation ID.
    pub invocation_id: String,
    /// Worldline ID bound into the invocation.
    pub worldline_id: String,
    /// Bound generation observation ID.
    pub generation_observation_id: String,
    /// Absolute generation deadline (`batch_time_ms + 10000`).
    pub generation_deadline_ms: u64,
}

/// Command variables for `cmd/chat/post_bot_reply` (`OP_POST_BOT_REPLY`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostBotReplyVars {
    /// Logical batch timestamp.
    pub batch_time_ms: u64,
    /// Submission ID.
    pub submission_id: String,
    /// Consumed invocation ID.
    pub invocation_id: String,
    /// Authorizing lease ID.
    pub lease_id: String,
    /// Award decision ID.
    pub award_decision_id: String,
    /// Generation observation ID.
    pub generation_observation_id: String,
    /// Assigned message ID.
    pub message_id: String,
    /// Assigned 1-based transcript sequence number.
    pub seq: u64,
    /// Assigned new room epoch.
    pub next_epoch: u64,
    /// Bot author handle.
    pub author_id: String,
    /// Reply text.
    pub text: String,
    /// Fixture provenance label.
    pub fixture_label: String,
    /// Mentioned agent handles in the reply.
    pub mentioned_agents: Vec<String>,
    /// Fulfilled direct request ID, if any.
    pub fulfilled_request_id: Option<String>,
    /// Remaining request queue IDs.
    pub remaining_request_queue: Vec<String>,
    /// New consecutive bot count (`1..=3`).
    pub next_consecutive_bots: u32,
    /// Whether remaining requests must be marked `Suspended` at the 3-bot ceiling.
    pub suspend_remaining_requests: bool,
    /// Next floor phase (`Idle` at 3 bots, else `Debouncing`).
    pub next_phase: FloorPhase,
    /// Next floor deadline (`None` at 3 bots, else `Some(batch_time_ms + 400)`).
    pub next_deadline_ms: Option<u64>,
}

/// Command variables for `cmd/chat/expire_bids` (`OP_EXPIRE_BIDS`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpireBidsVars {
    /// Logical batch timestamp.
    pub batch_time_ms: u64,
    /// Active round ID whose pending slots are timing out.
    pub round_id: String,
    /// Slot IDs currently `Pending` that transition to `TimedOut`.
    pub timed_out_slot_ids: Vec<String>,
}

/// Command variables for `cmd/chat/expire_lease` (`OP_EXPIRE_LEASE`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpireLeaseVars {
    /// Logical batch timestamp.
    pub batch_time_ms: u64,
    /// Whether active round/lease work should be retired (`false` when canceling only a queued request).
    pub retire_active_work: bool,
    /// Request ID to cancel and remove from `Floor`, if any.
    pub cancel_request_id: Option<String>,
    /// Updated request queue IDs after removal.
    pub remaining_request_queue: Vec<String>,
    /// Next floor phase.
    pub next_phase: FloorPhase,
    /// Next floor deadline.
    pub next_deadline_ms: Option<u64>,
}

/// Reissued slot descriptor inside [`ActivateBranchVars`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReissuedSlotSpec {
    /// Fresh child slot ID.
    pub child_slot_id: String,
    /// Parent slot ID recorded in `reissued_from_slot_id`.
    pub parent_slot_id: String,
    /// Bidder agent handle.
    pub agent_id: String,
    /// Seat number.
    pub seat: u32,
    /// Bound bid observation ID (fresh child obs for pending slots; preserved parent obs for completed slots).
    pub bid_observation_id: String,
    /// Preserved completed state or `Pending`.
    pub state: BidSlotState,
}

/// Command variables for `cmd/chat/activate_branch` (`OP_ACTIVATE_BRANCH`, §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActivateBranchVars {
    /// Reissue an inherited active `BidRound` under child IDs while preserving completed slots and deadline.
    ReissueRound {
        /// Logical time inherited from parent cut.
        parent_time_ms: u64,
        /// Parent round ID being retired on child.
        parent_round_id: String,
        /// Fresh child round ID.
        child_round_id: String,
        /// Preserved opened timestamp.
        opened_at_ms: u64,
        /// Preserved absolute bid deadline.
        bid_deadline_ms: u64,
        /// Preserved threshold.
        threshold_tenths: u32,
        /// Reissued slots.
        slots: Vec<ReissuedSlotSpec>,
        /// Next floor deadline (`Some(bid_deadline_ms)` if any slot is pending, else `None`).
        next_deadline_ms: Option<u64>,
    },
    /// Rebind an inherited `Typing` or `Generating` `FloorLease` (and `GenerationInvocation`) under fresh child IDs.
    ReissueLease {
        /// Logical time inherited from parent cut.
        parent_time_ms: u64,
        /// Child worldline ID.
        child_worldline_id: String,
        /// Parent lease ID being retired on child.
        parent_lease_id: String,
        /// Fresh child lease ID.
        child_lease_id: String,
        /// Holder agent handle.
        holder_agent_id: String,
        /// Preserved award decision ID.
        award_decision_id: String,
        /// Preserved grant basis.
        basis: LeaseGrantBasis,
        /// Preserved grant timestamp.
        granted_at_ms: u64,
        /// Preserved jitter.
        jitter_ms: u64,
        /// Preserved typing deadline.
        typing_deadline_ms: u64,
        /// Optional reissued generation invocation `(parent_inv_id, child_inv_id, child_gen_obs_id, issued_at_ms, gen_deadline_ms)`.
        reissued_invocation: Option<(String, String, String, u64, u64)>,
    },
}
