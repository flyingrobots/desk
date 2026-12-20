//! Canonical EINT v1 command variables, operation IDs, and query descriptors.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use warp_core::{IngressEnvelope, IngressTarget, WorldlineId, make_intent_kind};

use crate::cbor_atoms::{BidSlotState, FloorPhase, LeaseGrantBasis};
use crate::error::KernelError;
use crate::evidence::{InputBatch, SubmittedBidValue};
use crate::ids::worldline_bytes;

/// Canonical Echo runtime intent-kind label matched by `Engine::commit_with_state`.
pub const EINT_INTENT_KIND_LABEL: &str = "echo.intent/eint-v1";

// --- Engine-level `cmd/chat/*` EINT operation IDs ---

/// EINT operation ID for `cmd/chat/post_human_message`.
pub const OP_POST_HUMAN_MESSAGE: u32 = 0x4348_0001;
/// EINT operation ID for `cmd/chat/evaluate_debounce`.
pub const OP_EVALUATE_DEBOUNCE: u32 = 0x4348_0002;
/// EINT operation ID for `cmd/chat/record_bid`.
pub const OP_RECORD_BID: u32 = 0x4348_0003;
/// EINT operation ID for `cmd/chat/resolve_bids`.
pub const OP_RESOLVE_BIDS: u32 = 0x4348_0004;
/// EINT operation ID for `cmd/chat/begin_generation`.
pub const OP_BEGIN_GENERATION: u32 = 0x4348_0005;
/// EINT operation ID for `cmd/chat/post_bot_reply`.
pub const OP_POST_BOT_REPLY: u32 = 0x4348_0006;
/// EINT operation ID for `cmd/chat/expire_bids`.
pub const OP_EXPIRE_BIDS: u32 = 0x4348_0007;
/// EINT operation ID for `cmd/chat/expire_lease` (generation expiry & explicit cancellation).
pub const OP_EXPIRE_LEASE: u32 = 0x4348_0008;
/// EINT operation ID for `cmd/chat/activate_branch`.
pub const OP_ACTIVATE_BRANCH: u32 = 0x4348_0009;

// --- Application-level `KernelPort::dispatch_intent` EINT operation IDs ---

/// Host application op: admit and step one [`InputBatch`].
pub const APP_OP_STEP_BATCH: u32 = 0x4341_0001;
/// Host application op: fork a new child worldline from a cut (`ForkFromHereRequest`).
pub const APP_OP_FORK_FROM_CUT: u32 = 0x4341_0002;
/// Host application op: move the active inspection cursor to `(worldline_id, cut_index)`.
pub const APP_OP_SEEK_CUT: u32 = 0x4341_0003;
/// Host application op: return cursor to genesis without deleting branches (§9).
pub const APP_OP_RESET_CURSOR: u32 = 0x4341_0004;
/// Host application op: reset and load a named fixture scenario (`"wallet"`, `"minimal_race"`, `"empty"`).
pub const APP_OP_LOAD_SCENARIO: u32 = 0x4341_0005;
/// Host application op: start or restart an isolated presentation session without touching user branches.
pub const APP_OP_PRESENT_START: u32 = 0x4341_0006;
/// Host application op: synchronize presentation horizon, counterfactual retention, and cursor cut.
pub const APP_OP_PRESENT_SYNC_HORIZON: u32 = 0x4341_0007;
/// Host application op: exit guided presentation into interactive debugging at the current cut, preserving user branches.
pub const APP_OP_PRESENT_TAKE_CONTROL: u32 = 0x4341_0008;
/// Host application op: exit guided presentation and restore the prior interactive session untouched.
pub const APP_OP_PRESENT_EXIT: u32 = 0x4341_0009;
/// Host application op: start or reset an isolated Gate A Scene 04 `"Rehearse Award"` session (`W_chat` + `W_director` + `GateABridge`).
pub const APP_OP_REHEARSE_AWARD_START: u32 = 0x4341_000A;
/// Host application op: export `FloorAwardV1` from `W_chat` via round selector and deliver into `W_director`.
pub const APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE: u32 = 0x4341_000B;
/// Host application op: advance `W_director` integer presentation playhead (`cmd/director/advance_time`).
pub const APP_OP_REHEARSE_AWARD_ADVANCE_TIME: u32 = 0x4341_000C;
/// Host application op: scrub `W_director` inspection cursor to a historical playhead without mutating `W_chat` or re-running effects.
pub const APP_OP_REHEARSE_AWARD_SCRUB: u32 = 0x4341_000D;
/// Host application op: reconcile an interrupted (`PendingAck`) bridge action by `action_id`.
pub const APP_OP_REHEARSE_AWARD_RECONCILE: u32 = 0x4341_000E;
/// Host application op: exit `"Rehearse Award"` mode, leaving interactive `ChatUniverse` untouched.
pub const APP_OP_REHEARSE_AWARD_EXIT: u32 = 0x4341_000F;
/// Host application op: simulate a lying courier delivery (genuine Codex `CausalTickReceiptRef` parent + canonical `agy` payload) against the live fail-closed A.1 guard.
pub const APP_OP_REHEARSE_AWARD_INJECT_LIE: u32 = 0x4341_0010;

// --- Application-level `KernelPort::observe` Query IDs (`ObservationProjection::Query`) ---

/// Query `chat.room`: current transcript, participants, floor, active round/lease, pending/suspended requests.
pub const QUERY_CHAT_ROOM: u32 = 0x4351_0001;
/// Query `chat.graph`: WARP state graph nodes/edges/attachments + causal DAG + submission overlay.
pub const QUERY_CHAT_GRAPH: u32 = 0x4351_0002;
/// Query `chat.decision`: step admission decisions and native `CommitOutcome` evidence.
pub const QUERY_CHAT_DECISION: u32 = 0x4351_0003;
/// Query `chat.footprints`: declared vs observed accesses and pairwise independence matrix.
pub const QUERY_CHAT_FOOTPRINTS: u32 = 0x4351_0004;
/// Query `chat.provenance`: message, refused-completion, observation, award, lease, and invocation evidence.
pub const QUERY_CHAT_PROVENANCE: u32 = 0x4351_0005;
/// Query `chat.history`: all worldlines, parent cuts, navigable cuts, and cursor position.
pub const QUERY_CHAT_HISTORY: u32 = 0x4351_0006;
/// Query `chat.compare`: side-by-side comparison of two worldlines (`first_changed_input`, `decision`, `root`).
pub const QUERY_CHAT_COMPARE: u32 = 0x4351_0007;
/// Query `chat.cold_replay`: runs an independent cold replay of a worldline and returns verification report.
pub const QUERY_CHAT_COLD_REPLAY: u32 = 0x4351_0008;
/// Query `chat.raw_ledger`: returns raw cut-scoped `EvidenceLedger`, `RoomSnapshot`, and non-accepted candidate outcomes without running `build_causal_evidence_dag`.
pub const QUERY_CHAT_RAW_LEDGER: u32 = 0x4351_000A;
/// Query `chat.engine_conflict_control`: runs two overlapping `OP_RECORD_BID` envelopes through Echo's native scheduler on an isolated scratch state and returns `FootprintConflict` + `blocked_by`.
pub const QUERY_CHAT_ENGINE_CONFLICT_CONTROL: u32 = 0x4351_000B;
/// Query `director.state`: returns active Gate A `W_director` state, commits, spoiler-mask posture, and bridge journal.
pub const QUERY_DIRECTOR_STATE: u32 = 0x4351_000C;
/// Query `director.cold_replay`: runs disconnected `W_director` cold replay with `W_chat` access disabled.
pub const QUERY_DIRECTOR_COLD_REPLAY: u32 = 0x4351_000D;
/// Query `trusted_host.a1_smoke`: runs A.1.1–A.1.3 two-worldline `TrustedRuntimeHost` + in-memory WAL ticketed admission and isolation proof inside browser WASM.
pub const QUERY_TRUSTED_HOST_A1_SMOKE: u32 = 0x4351_000E;
/// Query `trusted_host.a1_causal_recovery`: runs A.1.4–A.1.5 cross-worldline `CausalTickReceiptRef` parent resolution, `causal_receipt_history` pagination, and fresh-host in-memory WAL recovery inside browser WASM.
pub const QUERY_TRUSTED_HOST_A1_CAUSAL_RECOVERY: u32 = 0x4351_000F;
/// Query `present.export_bundle`: exports a completed Scene 04 `PresentationEvidenceBundleV1` reference bundle as raw canonical CBOR bytes (`desk.exp.presentation_bundle/v1`).
pub const QUERY_PRESENT_EXPORT_BUNDLE: u32 = 0x4351_0010;
/// Query `present.recover_bundle`: decodes raw `PresentationEvidenceBundleV1` bytes in a fresh read-only recovery pass (`vars_bytes` = raw bundle `.cbor`) and returns the 4-property JSON report.
pub const QUERY_PRESENT_RECOVER_BUNDLE: u32 = 0x4351_0011;
/// Query `present.export_active_bundle`: exports the live active Gate A.1 rehearsal session's `PresentationEvidenceBundleV1` once `W_director` commits `FocusLeaseV1` at a `Clean` WAL boundary (`R-18`).
pub const QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE: u32 = 0x4351_0012;

/// Encodes `vars` as canonical CBOR and wraps it in an EINT v1 byte envelope.
///
/// # Errors
///
/// Returns [`KernelError::WireDecode`] if CBOR encoding or EINT framing fails.
pub fn pack_eint_bytes<T: Serialize>(op_id: u32, vars: &T) -> Result<Vec<u8>, KernelError> {
    let cbor = echo_wasm_abi::encode_cbor(vars).map_err(|err| KernelError::WireDecode {
        boundary: "encode_cbor",
        detail: err.to_string(),
    })?;
    echo_wasm_abi::pack_intent_v1(op_id, &cbor).map_err(|err| KernelError::WireDecode {
        boundary: "pack_intent_v1",
        detail: err.to_string(),
    })
}

/// Decodes canonical CBOR command variables `T` from raw EINT `vars` bytes.
pub fn decode_eint_vars<T: DeserializeOwned>(vars_bytes: &[u8]) -> Option<T> {
    echo_wasm_abi::decode_cbor(vars_bytes).ok()
}

/// Wraps an engine-level `cmd/chat/*` EINT payload into an Echo [`IngressEnvelope`] for `worldline_id`.
///
/// # Errors
///
/// Returns [`KernelError::WireDecode`] if serialization fails.
pub fn make_engine_ingress<T: Serialize>(
    worldline_id: &str,
    op_id: u32,
    vars: &T,
) -> Result<IngressEnvelope, KernelError> {
    let eint_bytes = pack_eint_bytes(op_id, vars)?;
    let core_wl = WorldlineId::from_bytes(worldline_bytes(worldline_id));
    Ok(IngressEnvelope::local_intent(
        IngressTarget::DefaultWriter {
            worldline_id: core_wl,
        },
        make_intent_kind(EINT_INTENT_KIND_LABEL),
        eint_bytes,
    ))
}

// --- Engine `cmd/chat/*` variable structs ---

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

// --- Application `KernelPort` command & query DTOs ---

/// Request payload for `APP_OP_STEP_BATCH`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepBatchRequest {
    /// Batch to admit and step on its target worldline.
    pub batch: InputBatch,
}

/// Request payload for `APP_OP_FORK_FROM_CUT`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkFromCutRequest {
    /// Parent worldline identifier.
    pub parent_worldline_id: String,
    /// Parent cut index to fork from.
    pub parent_cut_index: usize,
    /// Optional requested child worldline ID (allocated deterministically when `None`).
    pub child_worldline_id: Option<String>,
    /// Optional human-readable branch label.
    pub label: Option<String>,
}

/// Request payload for `APP_OP_SEEK_CUT`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeekCutRequest {
    /// Target worldline identifier.
    pub worldline_id: String,
    /// Target cut index (`0..=tip`).
    pub cut_index: usize,
}

/// Request payload for `APP_OP_LOAD_SCENARIO`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadScenarioRequest {
    /// Scenario name (`"wallet"`, `"presentation_w0"`, `"duplicate_bid_control"`, `"empty"`).
    pub scenario: String,
}

/// Request payload for `APP_OP_PRESENT_SYNC_HORIZON`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresentSyncHorizonRequest {
    /// Target worldline identifier (`"w0"` or dynamically forked `"w1"`).
    pub worldline_id: String,
    /// Target cut index (`0..=tip`).
    pub cut_index: usize,
    /// Optional visible horizon cap for `"w0"` so reverse seeks expose zero unearned future cuts.
    pub w0_visible_cut_cap: Option<usize>,
    /// Whether dynamically forked counterfactual branches (`id != "w0"`) should remain materialized.
    pub keep_counterfactual_branches: bool,
}

/// Query vars for `chat.room`, `chat.graph`, `chat.decision`, `chat.footprints`, `chat.provenance`, and `chat.cold_replay`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutQueryVars {
    /// Optional worldline ID (defaults to active cursor worldline).
    pub worldline_id: Option<String>,
    /// Optional cut index (defaults to active cursor cut).
    pub cut_index: Option<usize>,
    /// Optional target entity ID (`message_id`, `invocation_id`, `candidate_id`, `request_id`) for `chat.provenance`.
    pub focus_id: Option<String>,
}

/// Query vars for `chat.compare` (`QUERY_CHAT_COMPARE`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareQueryVars {
    /// Left worldline ID.
    pub left_worldline_id: String,
    /// Right worldline ID.
    pub right_worldline_id: String,
}

/// Request payload for `APP_OP_REHEARSE_AWARD_START`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RehearseAwardStartRequest {
    /// Optional session identifier (defaults to `"gate-a-session-1"`).
    pub session_id: Option<String>,
    /// Optional custom due timestamp in integer presentation milliseconds (defaults to `23,600` ms).
    pub due_time_ms: Option<u64>,
    /// Optional camera policy revision (defaults to `1`).
    pub camera_policy_revision: Option<u32>,
}

/// Request payload for `APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RehearseAwardDeliverRequest {
    /// Optional action index (defaults to `0`).
    pub action_index: Option<u32>,
    /// Optional request ID (defaults to `"req-scene-04-award"`).
    pub request_id: Option<String>,
    /// When `true`, simulates interruption between `W_director` commit and bridge acknowledgment (`PendingAck`).
    #[serde(default)]
    pub interrupt_before_ack: bool,
}

/// Request payload for `APP_OP_REHEARSE_AWARD_ADVANCE_TIME` and `APP_OP_REHEARSE_AWARD_SCRUB`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RehearseAwardTimeRequest {
    /// Target presentation playhead timestamp in integer milliseconds.
    pub playhead_ms: u64,
}

/// Request payload for `APP_OP_REHEARSE_AWARD_RECONCILE`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RehearseAwardReconcileRequest {
    /// Stable `action_id` to reconcile against `W_director`'s committed state.
    pub action_id: String,
}
