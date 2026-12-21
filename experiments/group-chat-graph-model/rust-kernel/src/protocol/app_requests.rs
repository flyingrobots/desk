//! Application-level `KernelPort` command and query request payloads.

use serde::{Deserialize, Serialize};

use crate::evidence::InputBatch;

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
