//! External host input batches, immutable provenance records, and step decision receipts.

use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

use crate::ids::U64Str;

/// External batch submitted across the host boundary for one worldline step (§3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputBatch {
    /// Stable batch identifier.
    pub batch_id: String,
    /// Target worldline identifier.
    pub worldline_id: String,
    /// Monotonic logical batch timestamp in integer milliseconds.
    pub logical_time_ms: U64Str,
    /// Recorded typing-lease jitter in `800..=2500` ms when this batch grants a lease (§3).
    pub lease_jitter_ms: Option<U64Str>,
    /// External submissions arriving in this batch (empty for pure timer wakes).
    pub submissions: Vec<SubmissionEnvelope>,
}

/// One external submission envelope inside an [`InputBatch`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmissionEnvelope {
    /// Stable submission identifier.
    pub submission_id: String,
    /// Recorded ingress ordinal (authoritative order for human speech and residual ties; array order has none).
    pub ingress_ordinal: U64Str,
    /// Typed submission payload.
    pub payload: SubmissionPayload,
}

/// Value submitted by an agent for a preallocated `BidSlot`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SubmittedBidValue {
    /// Explicit pass (carries no numeric score).
    Pass,
    /// Numeric bid in `0..=100` integer tenths.
    Score {
        /// Score in `0..=100` integer tenths.
        score_tenths: u32,
    },
}

/// Target of an explicit host cancellation submission.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CancelTarget {
    /// Cancel currently active round, typing lease, or generation invocation (and any active request).
    ActiveWork,
    /// Cancel a specific queued or active mention request by ID.
    MentionRequest {
        /// Target mention request identifier.
        request_id: String,
    },
}

/// Payload variants crossing the external room boundary (§3, §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SubmissionPayload {
    /// Human chat message submission (Rank 1).
    HumanPost {
        /// Author participant handle (`james`).
        author_id: String,
        /// Raw message text.
        text: String,
    },
    /// Explicit host cancellation of pending work or a mention request (Rank 2).
    ExplicitCancel {
        /// Cancellation target.
        target: CancelTarget,
        /// Recorded reason label.
        reason: String,
    },
    /// Agent generation completion candidate (Rank 3).
    GenerationCompletion {
        /// Bound worldline identifier.
        worldline_id: String,
        /// Bound outstanding invocation identifier.
        invocation_id: String,
        /// Bound active floor lease identifier.
        lease_id: String,
        /// Bound expected room epoch.
        expected_epoch: U64Str,
        /// Bound generation observation identifier.
        generation_observation_id: String,
        /// Submitting agent handle.
        actor_id: String,
        /// Generated reply body.
        text: String,
        /// Explicit fixture provenance label (§1).
        fixture_label: String,
    },
    /// Agent bid submission for a preallocated slot (Rank 5).
    BidResult {
        /// Bound worldline identifier.
        worldline_id: String,
        /// Bound active bid round identifier.
        round_id: String,
        /// Bound preallocated bid slot identifier.
        slot_id: String,
        /// Submitting agent handle.
        actor_id: String,
        /// Bound expected room epoch.
        expected_epoch: U64Str,
        /// Bound bid observation identifier.
        bid_observation_id: String,
        /// Pass or `0..=100` integer-tenths score.
        bid: SubmittedBidValue,
        /// Explicit fixture provenance label.
        fixture_label: String,
    },
}

/// Purpose of an assembled agent observation (§2: separate records for bidding and generation).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationPurpose {
    /// Context supplied to decide a bid.
    Bid,
    /// Context supplied to generate a reply.
    Generation,
}

/// Immutable record of exact context supplied to an agent (`RFC 0007`, §2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservationRecord {
    /// Stable observation identifier.
    pub observation_id: String,
    /// Bidding vs Generation purpose.
    pub purpose: ObservationPurpose,
    /// Worldline identifier where assembled.
    pub worldline_id: String,
    /// Source cut identifier (`w0@c2`).
    pub source_cut_id: String,
    /// Source cut index.
    pub source_cut_index: usize,
    /// Logical timestamp when assembled.
    pub observed_at_ms: U64Str,
    /// Receiving agent handle.
    pub agent_id: String,
    /// Agent configuration revision.
    pub agent_config_rev: String,
    /// Context assembly policy version (`last-15@v1`).
    pub assembly_policy_version: String,
    /// Transcript frontier sequence number at assembly.
    pub transcript_frontier_seq: U64Str,
    /// Ordered selected message IDs from the visible transcript window.
    pub selected_message_ids: Vec<String>,
    /// Originating human message explicitly pinned into direct-answer context when outside the 15-message window (§5).
    pub pinned_origin_message_id: Option<String>,
    /// Transcript message IDs excluded by the window cap.
    pub excluded_message_ids: Vec<String>,
    /// Synthetic fixture instructions supplied outside transcript history.
    pub synthetic_instructions: String,
    /// Exact assembled input UTF-8 text (reopenable even after active work is pruned).
    pub assembled_input: String,
    /// BLAKE3 hex digest of `assembled_input`.
    pub content_digest: String,
}

/// Per-slot scoring record preserved in a resolved round's [`AwardDecisionRecord`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSlotOutcome {
    /// Preallocated slot identifier.
    pub slot_id: String,
    /// Agent handle.
    pub agent_id: String,
    /// Agent seat number.
    pub seat: u32,
    /// Bid observation identifier supplied for this slot.
    pub bid_observation_id: String,
    /// Accepted submission identifier (`None` on `TimedOut`).
    pub submission_id: Option<String>,
    /// Terminal slot status (`pass`, `score`, `timed_out`).
    pub status: String,
    /// Raw score in `0..=100` integer tenths (`None` for `pass` or `timed_out`).
    pub raw_score_tenths: Option<u32>,
    /// Whether the bidder authored either of the last two transcript messages.
    pub recency_penalized: bool,
    /// Subtracted recency penalty (`20` when penalized, `0` otherwise).
    pub penalty_tenths: u32,
    /// Saturating adjusted score (`raw.saturating_sub(penalty)`).
    pub adjusted_score_tenths: Option<u32>,
    /// Whether `adjusted_score_tenths >= threshold_tenths`.
    pub qualified: bool,
    /// Whether this slot won the round.
    pub won: bool,
}

/// Applicable single basis for an [`AwardDecisionRecord`] (§2: never invents bids for direct requests).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AwardBasisRecord {
    /// Lease awarded (or idle transition) from a completed bidding round.
    ResolvedRound {
        /// Retired round identifier.
        round_id: String,
        /// Qualifying threshold (`70 + 15 * consecutive_bots`).
        threshold_tenths: u32,
        /// Consecutive bot count at evaluation.
        consecutive_bots: u32,
        /// Authors of the last two transcript messages used for recency checking.
        recent_two_authors: Vec<String>,
        /// Complete per-slot outcomes and arithmetic.
        slot_outcomes: Vec<RoundSlotOutcome>,
    },
    /// Lease awarded directly from the oldest pending `@mention` request.
    DirectRequest {
        /// Mention request identifier.
        request_id: String,
        /// Target agent handle.
        target_agent_id: String,
        /// Originating human message identifier.
        origin_message_id: String,
        /// Originating human submission identifier.
        origin_submission_id: String,
    },
}

/// Immutable floor-award decision record (§2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwardDecisionRecord {
    /// Stable award decision identifier.
    pub award_decision_id: String,
    /// Worldline identifier.
    pub worldline_id: String,
    /// Cut identifier where decided.
    pub cut_id: String,
    /// Room epoch at award.
    pub epoch: U64Str,
    /// Logical timestamp at award.
    pub decided_at_ms: U64Str,
    /// Winning agent handle (`None` when nobody qualified in a round).
    pub winner_agent_id: Option<String>,
    /// Granted `FloorLease` identifier (`None` when nobody qualified).
    pub granted_lease_id: Option<String>,
    /// Single award basis (`ResolvedRound` or `DirectRequest`).
    pub basis: AwardBasisRecord,
}

/// Terminal or live disposition of a `FloorLease` retained for post-pruning inspection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseEvidenceRecord {
    /// Lease identifier.
    pub lease_id: String,
    /// Worldline identifier.
    pub worldline_id: String,
    /// Epoch when granted.
    pub epoch: U64Str,
    /// Holder agent handle.
    pub holder_agent_id: String,
    /// Award decision identifier.
    pub award_decision_id: String,
    /// Associated mention request ID if granted directly.
    pub request_id: Option<String>,
    /// Associated bid round ID if granted from bidding.
    pub round_id: Option<String>,
    /// Logical time when granted.
    pub granted_at_ms: U64Str,
    /// Recorded jitter (`800..=2500` ms).
    pub jitter_ms: U64Str,
    /// Typing deadline (`granted_at_ms + jitter_ms`).
    pub typing_deadline_ms: U64Str,
    /// Issued generation invocation ID once typing finished.
    pub invocation_id: Option<String>,
    /// Parent lease ID when rebound on Branch Activation (§7).
    pub reissued_from_lease_id: Option<String>,
    /// Current or terminal status (`typing`, `generating`, `fulfilled`, `canceled_by_human`, `canceled_explicitly`, `expired`, `retired_on_fork`).
    pub status: String,
    /// Cut ID that retired this lease, if retired.
    pub ended_at_cut_id: Option<String>,
    /// Human submission ID that ended this lease on interruption, if any.
    pub ended_by_submission_id: Option<String>,
    /// Human message ID that ended this lease on interruption, if any.
    pub ended_by_message_id: Option<String>,
}

/// Terminal or live disposition of a `GenerationInvocation` retained after pruning (§2, §4, §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvocationEvidenceRecord {
    /// Invocation identifier.
    pub invocation_id: String,
    /// Worldline identifier.
    pub worldline_id: String,
    /// Authorizing lease identifier.
    pub lease_id: String,
    /// Award decision identifier behind the lease.
    pub award_decision_id: String,
    /// Expected room epoch.
    pub expected_epoch: U64Str,
    /// Holder agent handle.
    pub holder_agent_id: String,
    /// Generation observation identifier.
    pub generation_observation_id: String,
    /// Logical time when issued.
    pub issued_at_ms: U64Str,
    /// Generation deadline (`issued_at_ms + 10000`).
    pub generation_deadline_ms: U64Str,
    /// Parent invocation ID when reissued on Branch Activation (§7).
    pub reissued_from_invocation_id: Option<String>,
    /// Current or terminal status (`outstanding`, `published`, `canceled_by_human`, `canceled_explicitly`, `expired`, `retired_on_fork`).
    pub status: String,
    /// Published message ID if accepted.
    pub published_message_id: Option<String>,
    /// Cut ID where retired or completed.
    pub ended_at_cut_id: Option<String>,
    /// Displacing or superseding human submission ID if interrupted.
    pub ended_by_submission_id: Option<String>,
    /// Displacing or superseding human message ID if interrupted.
    pub ended_by_message_id: Option<String>,
}

/// Lifecycle evidence for a `MentionRequest` retained across completion or cancellation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestEvidenceRecord {
    /// Mention request identifier.
    pub request_id: String,
    /// Worldline identifier.
    pub worldline_id: String,
    /// Addressed agent handle.
    pub target_agent_id: String,
    /// Originating human message ID.
    pub origin_message_id: String,
    /// Originating human submission ID.
    pub origin_submission_id: String,
    /// Parent request ID if reissued on Branch Activation.
    pub reissued_from_request_id: Option<String>,
    /// Current or terminal status (`pending`, `assigned`, `suspended`, `fulfilled`, `canceled`).
    pub status: String,
    /// Reply message ID that fulfilled this request, if fulfilled.
    pub fulfilled_by_message_id: Option<String>,
    /// Cut ID where fulfilled or canceled.
    pub ended_at_cut_id: Option<String>,
}

/// Machine-readable pre-tick validation failure classification (§4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum RefusalCode {
    /// Submission targeted a different worldline (e.g. parent result delivered to child fork).
    InvalidWorldline,
    /// Submission expected an already-obsolete room epoch (`expected_epoch < floor.epoch`).
    StaleEpoch,
    /// Submission expected a future room epoch (`expected_epoch > floor.epoch`).
    InvalidEpoch,
    /// Completion named an unknown, retired, or already-consumed invocation ID.
    InvalidInvocation,
    /// Completion named a mismatched lease ID.
    InvalidLease,
    /// Bid named a mismatched or inactive round ID.
    InvalidRound,
    /// Bid named an unknown, mismatched, or already-filled slot ID.
    InvalidSlot,
    /// Bid or completion named a mismatched observation ID.
    InvalidObservation,
    /// Submitting actor did not match the lease holder or slot bidder.
    InvalidActor,
    /// Room floor was not in the required phase (`Generating` or `Bidding`).
    InvalidPhase,
    /// Cancellation named an inactive work item or unknown request ID.
    NothingToCancel,
}

/// Disposition recorded for one candidate evaluated during a step (§3, §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum CandidateDisposition {
    /// Candidate was admitted and committed in this step.
    Accepted {
        /// Resulting message, round, lease, invocation, or slot summary.
        effect_summary: String,
    },
    /// External submission failed pre-tick room validation and did not enter arbitration.
    RefusedPreTick {
        /// Exact mismatched field/classification (`StaleEpoch`, `InvalidWorldline`, …).
        code: RefusalCode,
        /// Human-readable explanation with expected vs observed values.
        detail: String,
    },
    /// Candidate matched the pre-tick room but lost conflict resolution to a higher-rank or earlier-ingress winner.
    DisplacedByConflict {
        /// Candidate ID of the winning mutation that blocked this candidate.
        winner_candidate_id: String,
        /// Winning submission ID when displaced by an external submission.
        winner_submission_id: Option<String>,
        /// Concrete intersecting graph/floor resources.
        intersecting_resources: Vec<String>,
        /// Explanation of why the winner took precedence.
        detail: String,
    },
}

/// Record of one external submission, due timer transition, or branch activation evaluated at a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateOutcomeRecord {
    /// Deterministic candidate ID within the step.
    pub candidate_id: String,
    /// Originating external submission ID (`None` for due timer transitions and branch activation).
    pub submission_id: Option<String>,
    /// Recorded ingress ordinal (`None` for internal due transitions).
    pub ingress_ordinal: Option<U64Str>,
    /// Priority rank (`0` for branch activation, `1..=5` per §4 table).
    pub rank: u8,
    /// Candidate category (`human_post`, `cancel_or_expiry`, `generation_completion`, `due_floor_transition`, `bid_result`, `branch_activation`).
    pub kind: String,
    /// Actor handle if associated with a participant.
    pub actor_id: Option<String>,
    /// Short label for UI lists and trace output.
    pub label: String,
    /// Referenced invocation ID (enables clicking a refused completion in the activity rail!).
    pub invocation_id: Option<String>,
    /// Referenced round/slot ID for bid candidates.
    pub slot_id: Option<String>,
    /// Attempted reply text when this candidate was a `GenerationCompletion` (published or refused!).
    pub attempted_text: Option<String>,
    /// Fixture provenance label when applicable.
    pub fixture_label: Option<String>,
    /// Pre-declared graph read resources for footprint inspection (§3).
    #[serde(default)]
    pub declared_reads: Vec<String>,
    /// Pre-declared graph write resources for footprint inspection (§3).
    #[serde(default)]
    pub declared_writes: Vec<String>,
    /// Accepted, refused pre-tick, or displaced by conflict.
    pub disposition: CandidateDisposition,
}

/// Declared vs observed graph resource accesses for one rule execution (§6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleAccessRecord {
    /// Candidate ID that triggered this rule.
    pub candidate_id: String,
    /// Registered `warp-core` rule name.
    pub rule_name: String,
    /// Human-readable scope node label.
    pub scope_label: String,
    /// Enforcement posture reported by `warp-core` (`RecordedAndEnforced`).
    pub posture: String,
    /// Declared read resources (`node:*`, `edge:*`, `range:*`, `atom:*`).
    pub declared_reads: Vec<String>,
    /// Declared write resources.
    pub declared_writes: Vec<String>,
    /// Observed reads during matching (`ExecutionGraphView` probe).
    pub observed_match_reads: Vec<String>,
    /// Observed reads during `ObservedExecuteFn` execution.
    pub observed_exec_reads: Vec<String>,
    /// Observed writes emitted in `TickDelta`.
    pub observed_exec_writes: Vec<String>,
    /// Undeclared accesses (`empty` iff `(observed_match ∪ observed_exec) ⊆ declared`).
    pub undeclared_accesses: Vec<String>,
    /// True iff `undeclared_accesses.is_empty()` and posture is `RecordedAndEnforced`.
    pub sound: bool,
}

/// One cell of the pairwise candidate independence matrix (§6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairwiseIndependenceCell {
    /// First candidate ID.
    pub candidate_a: String,
    /// Second candidate ID.
    pub candidate_b: String,
    /// True iff RW/WR/WW intersections across all declared resources are empty.
    pub independent: bool,
    /// Matrix cell classification (`shared_reads`, `read_write_conflict`, `write_write_conflict`, `independent`, `unavailable_evidence`).
    #[serde(default)]
    pub classification: String,
    /// Graph resources read concurrently by both candidates (`R/R`).
    #[serde(default)]
    pub shared_reads: Vec<String>,
    /// Read/write and write/read conflict resources (`R/W`, `W/R`).
    #[serde(default)]
    pub rw_conflicts: Vec<String>,
    /// Write/write conflict resources (`W/W`).
    #[serde(default)]
    pub ww_conflicts: Vec<String>,
    /// Concrete intersecting resources (`atom:room/slot/...`, `atom:room/floor`, …).
    pub intersecting_resources: Vec<String>,
    /// Evidence backing posture (`declared_and_observed`, `declared_pre_arbitration`, `unavailable_evidence`).
    #[serde(default)]
    pub evidence_posture: String,
}

/// Native `warp-core` `TickReceipt` entry mirrored into lossless display evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeReceiptEntry {
    /// 0-based index in `TickReceipt::entries()`.
    pub entry_index: u32,
    /// Rule name resolved from `rule_id`.
    pub rule_name: String,
    /// Hex `scope_hash` used by `RadixScheduler`.
    pub scope_hash_hex: String,
    /// Human-readable scope label.
    pub scope_label: String,
    /// `"applied"` or `"rejected_footprint_conflict"`.
    pub disposition: String,
    /// Indices of earlier applied entries that blocked this entry (`Paper II`).
    pub blocked_by: Vec<u32>,
}

/// Summary of the native `warp-core` commit (`Snapshot`, `TickReceipt`, `WarpTickPatchV1`) when a kernel transaction ran (§3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeEchoCommitEvidence {
    /// `warp-core` `TxId` as lossless string.
    pub tx_id: U64Str,
    /// Snapshot `commit_id` (`Snapshot::hash`) in 64-char hex.
    pub commit_hash_hex: String,
    /// Snapshot `state_root` in 64-char hex.
    pub state_root_hex: String,
    /// `WarpTickPatchV1::digest()` in 64-char hex.
    pub patch_digest_hex: String,
    /// `Snapshot::plan_digest` in 64-char hex.
    pub plan_digest_hex: String,
    /// `Snapshot::decision_digest` (`TickReceipt::digest()`) in 64-char hex.
    pub decision_digest_hex: String,
    /// `Snapshot::rewrites_digest` in 64-char hex.
    pub rewrites_digest_hex: String,
    /// Number of `WarpOp`s in `WarpTickPatchV1`.
    pub patch_op_count: usize,
    /// Human-readable canonical `WarpOp` descriptions.
    pub patch_ops: Vec<String>,
    /// Native `TickReceipt` entries in `RadixScheduler` canonical plan order.
    pub receipt_entries: Vec<NativeReceiptEntry>,
}

/// External work request issued by a committed step (§3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IssuedWorkRequest {
    /// Request an agent bid for a preallocated slot.
    SolicitBid {
        /// Round identifier.
        round_id: String,
        /// Preallocated slot identifier.
        slot_id: String,
        /// Agent handle.
        agent_id: String,
        /// Expected room epoch.
        epoch: U64Str,
        /// Bid observation identifier.
        bid_observation_id: String,
        /// Absolute bid deadline in milliseconds.
        deadline_ms: U64Str,
    },
    /// Request a reply generation for an outstanding invocation.
    InvokeGeneration {
        /// Outstanding invocation identifier.
        invocation_id: String,
        /// Authorizing floor lease identifier.
        lease_id: String,
        /// Agent handle.
        agent_id: String,
        /// Expected room epoch.
        epoch: U64Str,
        /// Generation observation identifier.
        generation_observation_id: String,
        /// Absolute generation deadline in milliseconds.
        deadline_ms: U64Str,
    },
    /// Schedule a host wake timer at an absolute logical deadline.
    ScheduleWake {
        /// Reason (`debounce`, `bid_deadline`, `typing_deadline`, `generation_deadline`, `round_ready`).
        reason: String,
        /// Target logical wake timestamp (`batch_time` if immediately eligible on next step).
        wake_at_ms: U64Str,
    },
}

/// Complete retained decision & evidence record for one cut transition on a worldline (§3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepDecisionRecord {
    /// Resulting cut identifier (`w0@c1`).
    pub cut_id: String,
    /// Resulting cut index (`0` is genesis).
    pub cut_index: usize,
    /// Parent cut identifier (`None` only at genesis).
    pub parent_cut_id: Option<String>,
    /// Worldline identifier.
    pub worldline_id: String,
    /// Input batch ID (`"genesis"`, `"branch-activate:w1"`, or host `batch_id`).
    pub batch_id: String,
    /// Policy version governing this step.
    pub policy_version: String,
    /// Logical timestamp at this cut in milliseconds.
    pub logical_time_ms: U64Str,
    /// Echo `WorldlineTick` before this step.
    pub echo_tick_before: U64Str,
    /// Echo `WorldlineTick` after this step (equals `echo_tick_before` on stale-only/refusal-only steps).
    pub echo_tick_after: U64Str,
    /// True when this step is an explicit §7 child Branch Activation step.
    pub is_branch_activation: bool,
    /// Room `state_root` before this step (equals `post_root_hex` at genesis or on refusal-only steps).
    pub pre_root_hex: String,
    /// Room `state_root` after this step.
    pub post_root_hex: String,
    /// True iff `pre_root_hex != post_root_hex`.
    pub room_mutated: bool,
    /// Short act/narrative milestone tag derived from actual executed events (§9).
    pub milestone_tag: String,
    /// Human-readable one-line summary of what happened at this cut.
    pub summary: String,
    /// Ordered candidate outcomes (accepted, refused pre-tick, displaced by conflict).
    pub candidate_outcomes: Vec<CandidateOutcomeRecord>,
    /// Declared vs observed access transcripts for executed rules.
    pub observed_accesses: Vec<RuleAccessRecord>,
    /// Pairwise independence matrix over pre-valid candidates considered in this step.
    pub pairwise_independence: Vec<PairwiseIndependenceCell>,
    /// Native `warp-core` commit evidence (`None` when no kernel transaction ran, e.g. stale-only refusal).
    pub native_echo: Option<NativeEchoCommitEvidence>,
    /// External work and timer wakes issued by this step.
    pub issued_work: Vec<IssuedWorkRequest>,
}

/// Immutable per-worldline evidence store retained across pruning of active room nodes (§2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceLedger {
    /// Observations keyed by `observation_id`.
    pub observations: BTreeMap<String, ObservationRecord>,
    /// Floor award decisions keyed by `award_decision_id`.
    pub award_decisions: BTreeMap<String, AwardDecisionRecord>,
    /// Leases (live and retired) keyed by `lease_id`.
    pub leases: BTreeMap<String, LeaseEvidenceRecord>,
    /// Generation invocations (live and retired) keyed by `invocation_id`.
    pub invocations: BTreeMap<String, InvocationEvidenceRecord>,
    /// Mention requests (live and retired) keyed by `request_id`.
    pub requests: BTreeMap<String, RequestEvidenceRecord>,
    /// Human-readable node labels keyed by hex `NodeId` for clear footprint diagnostics.
    pub node_labels: BTreeMap<String, String>,
}
