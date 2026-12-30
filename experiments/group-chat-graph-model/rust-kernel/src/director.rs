//! Independent `W_director` worldline, graph schema, `cmd/director/*` rewrite rules, and
//! disconnected cold replay (`flyingrobots/desk#128`, Gate A / Gate A.1 §4.4).
//!
//! `W_director` has its own `WarpId`, `WorldlineId`, genesis graph, writer head, and rewrite rules
//! registered with `RuleExecutor::observed` and release footprint enforcement. It never reads or
//! writes `W_chat`'s `GraphStore` directly: its only inputs are canonical [`BoundFloorAwardEnvelopeV1`]
//! observations and integer presentation clock steps (`cmd/director/advance_time`).

mod atoms;
mod rule_observe;
mod rule_time;
mod snapshot;
mod universe;

use warp_core::{NodeId, WarpId, make_node_id, make_warp_id};

pub use self::atoms::{
    CueObstructionV1, DirectorAdvanceTimeVars, DirectorAtom, DirectorConfigV1,
    DirectorObserveAwardVars, DirectorRevealPhase, FocusLeaseV1, ObservedFloorAwardV1,
    PointerMotionPolicyV1, make_director_ingress,
};
pub use self::rule_observe::{
    execute_observe_award, footprint_observe_award, matches_observe_award, register_director_rules,
};
pub use self::rule_time::{execute_advance_time, footprint_advance_time, matches_advance_time};
pub use self::snapshot::{DirectorSnapshotV1, build_director_genesis_store, director_label_map};
pub use self::universe::{
    DirectorColdReplayReportV1, DirectorCutRecordV1, DirectorUniverse, RecordedDirectorInputV1,
};

/// Canonical command rule name for ingesting a bound floor-award observation into `W_director`.
pub const CMD_DIRECTOR_OBSERVE_AWARD: &str = "cmd/director/observe_award";
/// Canonical command rule name for advancing integer presentation time on `W_director`.
pub const CMD_DIRECTOR_ADVANCE_TIME: &str = "cmd/director/advance_time";

/// All registered `cmd/director/*` rewrite rule names.
pub const ALL_DIRECTOR_CMD_RULES: [&str; 2] =
    [CMD_DIRECTOR_OBSERVE_AWARD, CMD_DIRECTOR_ADVANCE_TIME];

/// EINT operation ID for `cmd/director/observe_award`.
pub const OP_DIRECTOR_OBSERVE_AWARD: u32 = 0x4452_0001;
/// EINT operation ID for `cmd/director/advance_time`.
pub const OP_DIRECTOR_ADVANCE_TIME: u32 = 0x4452_0002;

/// Default human-readable branch name for the director worldline.
pub const DEFAULT_DIRECTOR_WORLDLINE: &str = "w_director";
/// Default storyboard Scene 04 cue ID (`00:19–00:27`).
pub const SCENE_04_CUE_ID: &str = "scene-04-arbitration-focus";
/// Default show revision string for Milestone 1.
pub const DEFAULT_SHOW_REVISION: &str = "the-message-that-never-appeared@m1";

/// Scene 04 start timestamp in integer presentation milliseconds (`00:19.000`).
pub const SCENE_04_START_MS: u64 = 19_000;
/// Scene 04 penalty reveal sub-marker (`00:21.500`).
pub const SCENE_04_PENALTY_REVEAL_MS: u64 = 21_500;
/// Scene 04 threshold reveal sub-marker (`00:22.700`).
pub const SCENE_04_THRESHOLD_REVEAL_MS: u64 = 22_700;
/// Default Scene 04 `"Codex wins"` / camera focus due timestamp (`00:23.600`).
pub const SCENE_04_DEFAULT_DUE_MS: u64 = 23_600;
/// Default Scene 04 end timestamp (`00:27.000`).
pub const SCENE_04_END_MS: u64 = 27_000;

const TY_DIRECTOR_ROOT: &str = "director/root";
const TY_DIRECTOR_CUE: &str = "director/cue";
const TY_DIRECTOR_OBSERVATION: &str = "director/observed_award";
const TY_DIRECTOR_FOCUS: &str = "director/focus_lease";

const EDGE_DIRECTOR_HAS_CUE: &str = "director/has_cue";
const EDGE_CUE_HAS_OBSERVATION: &str = "director/has_observation";
const EDGE_CUE_HAS_FOCUS: &str = "director/has_focus";

/// Separate `WarpId` for `W_director` (distinct from `W_chat`'s `room_warp_id`).
#[must_use]
pub fn director_warp_id(session_id: &str) -> WarpId {
    make_warp_id(&format!("director/show/{session_id}"))
}

/// Deterministic `NodeId` of `W_director`'s root controller node.
#[must_use]
pub fn director_root_node_id() -> NodeId {
    make_node_id("director/root/singleton")
}

/// Deterministic `NodeId` for a cue waiting slot inside `W_director`.
#[must_use]
pub fn director_cue_node_id(cue_id: &str) -> NodeId {
    make_node_id(&format!("director/cue/{cue_id}"))
}

/// Deterministic `NodeId` for a cue's observed floor-award slot inside `W_director`.
#[must_use]
pub fn director_obs_node_id(cue_id: &str) -> NodeId {
    make_node_id(&format!("director/obs_slot/{cue_id}"))
}

/// Deterministic `NodeId` for a cue's committed camera focus slot inside `W_director`.
#[must_use]
pub fn director_focus_node_id(cue_id: &str) -> NodeId {
    make_node_id(&format!("director/focus_slot/{cue_id}"))
}
