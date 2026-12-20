//! Independent `W_director` worldline, graph schema, `cmd/director/*` rewrite rules, and
//! disconnected cold replay (`flyingrobots/desk#128`, Gate A / Gate A.1 §4.4).
//!
//! `W_director` has its own `WarpId`, `WorldlineId`, genesis graph, writer head, and rewrite rules
//! registered with `RuleExecutor::observed` and release footprint enforcement. It never reads or
//! writes `W_chat`'s `GraphStore` directly: its only inputs are canonical [`BoundFloorAwardEnvelopeV1`]
//! observations and integer presentation clock steps (`cmd/director/advance_time`).

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use serde::{Deserialize, Serialize};
use warp_core::{
    AtomPayload, AttachmentKey, AttachmentValue, ConflictPolicy, EdgeRecord, Engine, EngineBuilder,
    ExecutionGraphView, Footprint, GraphStore, GraphView, Hash, IngressCausalParent,
    IngressEnvelope, IngressTarget, NodeId, NodeKey, NodeRecord, PatternGraph, RewriteRule,
    RuleExecutor, SchedulerKind, TickDelta, WarpId, WarpOp, WorldlineId, WorldlineState,
    eint_vars_for_op, make_intent_kind, make_node_id, make_warp_id, matches_eint_op,
    observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use crate::award_law::{
    BoundFloorAwardEnvelopeV1, RoundSelectorV1, warp_state_root,
};
use crate::error::KernelError;
use crate::evidence::{NativeEchoCommitEvidence, NativeReceiptEntry};
use crate::ids::{U64Str, hex32, worldline_bytes};
use crate::protocol::{EINT_INTENT_KIND_LABEL, decode_eint_vars, pack_eint_bytes};
use crate::rules::rule_id_for_name;
use crate::schema::{TY_ATOM_CBOR, edge_id, ty_id};

/// Canonical command rule name for ingesting a bound floor-award observation into `W_director`.
pub const CMD_DIRECTOR_OBSERVE_AWARD: &str = "cmd/director/observe_award";
/// Canonical command rule name for advancing integer presentation time on `W_director`.
pub const CMD_DIRECTOR_ADVANCE_TIME: &str = "cmd/director/advance_time";

/// All registered `cmd/director/*` rewrite rule names.
pub const ALL_DIRECTOR_CMD_RULES: [&str; 2] = [
    CMD_DIRECTOR_OBSERVE_AWARD,
    CMD_DIRECTOR_ADVANCE_TIME,
];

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

/// Pointer witness and camera framing policy configured on a director cue (§5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointerMotionPolicyV1 {
    /// Camera policy revision (`1` default; changeable to prove `W_chat` isolation!).
    pub camera_policy_revision: u32,
    /// Pointer travel start offset relative to `due_time_ms` (default `+200` ms -> `23,800` ms).
    pub motion_offset_ms: u64,
    /// Pointer travel duration in integer milliseconds (default `900` ms -> arrives `24,700` ms).
    pub motion_duration_ms: u64,
    /// Pointer button press duration in integer milliseconds (default `280` ms -> releases `24,980` ms).
    pub press_duration_ms: u64,
    /// Click ripple duration from press onset in integer milliseconds (default `720` ms).
    pub ripple_duration_ms: u64,
    /// Deterministic path & easing law identifier (`"cubic-out-arc/v1"`).
    pub path_easing_version: String,
}

impl Default for PointerMotionPolicyV1 {
    fn default() -> Self {
        Self {
            camera_policy_revision: 1,
            motion_offset_ms: 200,
            motion_duration_ms: 900,
            press_duration_ms: 280,
            ripple_duration_ms: 720,
            path_easing_version: "cubic-out-arc/v1".to_owned(),
        }
    }
}

/// Genesis configuration for one `W_director` worldline instance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorConfigV1 {
    /// Show revision (`"the-message-that-never-appeared@m1"`).
    pub show_revision: String,
    /// Presentation session ID (`"gate-a-session-1"`).
    pub session_id: String,
    /// Director branch name (`"w_director"`).
    pub director_worldline_id: String,
    /// Cue ID (`"scene-04-arbitration-focus"`).
    pub cue_id: String,
    /// Expected subject branch (`"w0"`).
    pub subject_branch: String,
    /// Expected subject genesis state root (`[u8; 32]`).
    pub expected_subject_genesis_root: Hash,
    /// Role-based round selector (`ordinal = 2, consecutive_bots_before = 1`).
    pub selector: RoundSelectorV1,
    /// Scene start timestamp (`19,000` ms).
    pub scene_start_ms: u64,
    /// Explicit reveal / focus due timestamp (`23,600` ms default).
    pub due_time_ms: u64,
    /// Scene end timestamp (`27,000` ms).
    pub scene_end_ms: u64,
    /// Camera & pointer witness policy.
    pub pointer_policy: PointerMotionPolicyV1,
}

impl DirectorConfigV1 {
    /// Builds the default Scene 04 (`00:19–00:27`) director configuration anchored to `subject_genesis_root`.
    #[must_use]
    pub fn scene_04_default(session_id: &str, subject_genesis_root: Hash) -> Self {
        Self {
            show_revision: DEFAULT_SHOW_REVISION.to_owned(),
            session_id: session_id.to_owned(),
            director_worldline_id: DEFAULT_DIRECTOR_WORLDLINE.to_owned(),
            cue_id: SCENE_04_CUE_ID.to_owned(),
            subject_branch: "w0".to_owned(),
            expected_subject_genesis_root: subject_genesis_root,
            selector: RoundSelectorV1 {
                room_id: "synth-lab-123".to_owned(),
                resolved_bid_round_ordinal: 3,
                expected_consecutive_bots_before: 1,
            },
            scene_start_ms: SCENE_04_START_MS,
            due_time_ms: SCENE_04_DEFAULT_DUE_MS,
            scene_end_ms: SCENE_04_END_MS,
            pointer_policy: PointerMotionPolicyV1::default(),
        }
    }
}

/// Committed `ObservedFloorAward` atom stored inside `W_director` (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedFloorAwardV1 {
    /// Stable observation ID derived from the canonical bound envelope digest.
    pub observation_id: String,
    /// Bound request ID from `DirectorRequestBindingV1`.
    pub request_id: String,
    /// Target cue ID.
    pub cue_id: String,
    /// Subject branch (`"w0"`).
    pub subject_branch: String,
    /// Subject worldline 32-byte ID in lowercase hex.
    pub subject_worldline_hex: String,
    /// Subject worldline frontier tick after the award commit.
    pub subject_tick_after: u64,
    /// Subject commit hash in 64-char hex.
    pub subject_commit_hash_hex: String,
    /// Subject post-transition state root in 64-char hex.
    pub subject_state_root_hex: String,
    /// Subject `TickReceipt` digest in 64-char hex.
    pub subject_receipt_digest_hex: String,
    /// Subject `WarpTickPatchV1` digest in 64-char hex.
    pub subject_patch_digest_hex: String,
    /// Provenance posture (`"application_witnessed"` in Gate A, `"ticketed_receipt"` in Gate A.1).
    pub source_posture: String,
    /// Resolved room ID (`"synth-lab-123"`).
    pub room_id: String,
    /// Resolved room epoch (`5`).
    pub epoch: u64,
    /// Retired round ID (`"w0-round-3"`).
    pub round_id: String,
    /// Winning slot ID (`"w0-round-3-slot-codex"`).
    pub winning_slot_id: String,
    /// Newly awarded lease ID (`"w0-lease-3"`).
    pub lease_id: String,
    /// Winning agent handle (`"codex"`).
    pub winner_agent_id: String,
    ///BLAKE3 digest of the canonical [`BoundFloorAwardEnvelopeV1`] bytes in 64-char hex.
    pub bound_envelope_digest_hex: String,
    /// Integer presentation playhead when this observation was ingested into `W_director`.
    pub observed_at_playhead_ms: u64,
}

/// Committed `FocusLeaseV1` camera & pointer decision stored inside `W_director` (§4.4, §5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusLeaseV1 {
    /// Cue ID (`"scene-04-arbitration-focus"`).
    pub cue_id: String,
    /// Consumed `ObservedFloorAwardV1::observation_id`.
    pub consumed_observation_id: String,
    /// Consumed `DirectorRequestBindingV1::request_id`.
    pub request_id: String,
    /// Subject branch (`"w0"`).
    pub subject_branch: String,
    /// Subject worldline frontier tick after the award commit.
    pub subject_tick_after: u64,
    /// Focused `FloorLease` identifier (`"w0-lease-3"`).
    pub lease_id: String,
    /// Target DOM/SVG graph node ID (`"lease:w0-lease-3"`).
    pub target_graph_node_id: String,
    /// Winning agent handle (`"codex"`).
    pub winner_agent_id: String,
    /// Canonical bound-envelope digest in 64-char hex.
    pub award_observation_digest_hex: String,
    /// Camera policy revision (`1`).
    pub camera_policy_revision: u32,
    /// Presentation timestamp (`playhead_ms`) at which both prerequisites held and focus committed.
    pub committed_at_playhead_ms: u64,
    /// Pointer travel start timestamp in integer presentation milliseconds.
    pub pointer_motion_start_ms: u64,
    /// Pointer travel duration in integer milliseconds.
    pub pointer_duration_ms: u64,
    /// Pointer press onset timestamp in integer presentation milliseconds.
    pub pointer_press_ms: u64,
    /// Pointer release timestamp in integer presentation milliseconds.
    pub pointer_release_ms: u64,
    /// Click ripple duration in integer milliseconds.
    pub pointer_ripple_duration_ms: u64,
    /// Path & easing law identifier (`"cubic-out-arc/v1"`).
    pub path_easing_version: String,
    /// Rule that committed this focus (`"cmd/director/observe_award"` or `"cmd/director/advance_time"`).
    pub committed_by_rule: String,
}

/// Progressive reveal stage computed deterministically from `W_director`'s committed state
/// over Scene 04 (`19,000–27,000 ms`, Gate A item 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectorRevealPhase {
    /// Before `19,000 ms`: Scene 04 not yet entered; award outcome masked.
    PreSceneMasked,
    /// `19,000..21,500 ms`: Raw bids revealed (`Agy 95`, `Codex 88`, `Local Pass`); winner & lease masked.
    RawBidsOnly,
    /// `21,500..22,700 ms`: Recency penalty revealed (`Agy 95 - 20 = 75`); winner & lease masked.
    PenaltyAppliedMasked,
    /// `22,700..due_time_ms`: Threshold `85` revealed; winner & lease still masked until `due_time_ms` AND observation!
    ThresholdRevealedMasked,
    /// `playhead_ms >= due_time_ms` BUT `ObservedFloorAward` is still missing: reveal freezes with explicit obstruction!
    FrozenAwaitingEvidence,
    /// Both `playhead_ms >= due_time_ms` AND `ObservedFloorAward` committed -> `"Codex wins"` & `FocusLeaseV1` revealed!
    WinnerFocused,
}

/// Explicit late-evidence obstruction recorded on `W_director`'s cue node when `playhead_ms >= due_time_ms`
/// arrives before `ObservedFloorAward` (Gate A item 4: *"Freeze the reveal on late evidence with cue ID,
/// last cut and missing predicate. Resume once on valid evidence."*).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CueObstructionV1 {
    /// Obstructed cue ID.
    pub cue_id: String,
    /// Director cut index where the freeze started.
    pub frozen_at_director_cut: u64,
    /// Playhead timestamp where the cue crossed `due_time_ms` without evidence.
    pub frozen_at_playhead_ms: u64,
    /// Missing predicate identifier (`"observed_floor_award"`).
    pub missing_predicate: String,
}

/// Typed `edict.canonical-cbor/v1` atoms stored inside `W_director`'s `GraphStore`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "director_atom", rename_all = "snake_case")]
pub enum DirectorAtom {
    /// Singleton director clock and show-binding root node.
    Root {
        /// Show revision.
        show_revision: String,
        /// Session ID.
        session_id: String,
        /// Director branch name.
        director_worldline_id: String,
        /// Monotonic integer presentation time (`playhead_ms`).
        playhead_ms: u64,
        /// Crossed boundary markers processed in deterministic order (`"19000:scene_enter"`, `"21500:penalty"`, …).
        crossed_markers: Vec<String>,
    },
    /// Cue waiting slot binding expected subject basis, round selector, due time, and obstruction state.
    Cue {
        /// Cue ID.
        cue_id: String,
        /// Subject branch (`"w0"`).
        subject_branch: String,
        /// Expected subject genesis root (`64`-char hex).
        expected_subject_genesis_root_hex: String,
        /// Expected room ID.
        expected_room_id: String,
        /// Expected 1-based resolved bid-round ordinal (`3` for Scene 04's follow-up bot round after the AirTag round!).
        resolved_bid_round_ordinal: u32,
        /// Expected consecutive bot count entering the round (`1`).
        expected_consecutive_bots_before: u32,
        /// Scene start timestamp (`19,000`).
        scene_start_ms: u64,
        /// Focus & reveal due timestamp (`23,600`).
        due_time_ms: u64,
        /// Scene end timestamp (`27,000`).
        scene_end_ms: u64,
        /// Pointer motion policy.
        pointer_policy: PointerMotionPolicyV1,
        /// Whether `playhead_ms >= due_time_ms` has been reached.
        time_eligible: bool,
        /// Active late-evidence freeze diagnostic (`Some` when `time_eligible && !award_observed`).
        obstruction: Option<CueObstructionV1>,
    },
    /// Slot holding the cue's verified `ObservedFloorAwardV1` (`None` until observed).
    ObservationSlot {
        /// Cue ID.
        cue_id: String,
        /// Committed observation (`None` at genesis).
        observed: Option<ObservedFloorAwardV1>,
    },
    /// Slot holding the cue's committed `FocusLeaseV1` (`None` until both prerequisites hold).
    FocusSlot {
        /// Cue ID.
        cue_id: String,
        /// Committed camera focus (`None` until `time_eligible && observed.is_some()`).
        focus: Option<FocusLeaseV1>,
    },
}

impl DirectorAtom {
    /// Encodes this director atom as an Echo `AttachmentValue::Atom` using `edict.canonical-cbor/v1`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::CanonicalAtom`] if serialization fails.
    pub fn to_attachment(&self) -> Result<AttachmentValue, KernelError> {
        let json_val = serde_json::to_value(self).map_err(|e| KernelError::CanonicalAtom {
            context: "DirectorAtom::to_value",
            detail: e.to_string(),
        })?;
        let canonical = json_to_canonical(&json_val)?;
        let bytes = encode_canonical_cbor_v1(&canonical).map_err(|e| KernelError::CanonicalAtom {
            context: "DirectorAtom::encode_canonical_cbor_v1",
            detail: e.to_string(),
        })?;
        Ok(AttachmentValue::Atom(AtomPayload::new(
            ty_id(TY_ATOM_CBOR),
            bytes.into(),
        )))
    }

    /// Decodes a `DirectorAtom` from an Echo `AttachmentValue`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::CanonicalAtom`] if canonical CBOR decoding fails.
    pub fn from_attachment(att: &AttachmentValue) -> Result<Self, KernelError> {
        let AttachmentValue::Atom(payload) = att else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorAtom::from_attachment",
                detail: "expected AttachmentValue::Atom".to_owned(),
            });
        };
        let canonical = decode_canonical_cbor_v1(payload.bytes.as_ref()).map_err(|e| {
            KernelError::CanonicalAtom {
                context: "DirectorAtom::decode_canonical_cbor_v1",
                detail: e.to_string(),
            }
        })?;
        let json_val = canonical_to_json(&canonical);
        serde_json::from_value(json_val).map_err(|e| KernelError::CanonicalAtom {
            context: "DirectorAtom::from_value",
            detail: e.to_string(),
        })
    }
}

fn json_to_canonical(v: &serde_json::Value) -> Result<CanonicalValueV1, KernelError> {
    match v {
        serde_json::Value::Null => Ok(CanonicalValueV1::Null),
        serde_json::Value::Bool(b) => Ok(CanonicalValueV1::Bool(*b)),
        serde_json::Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                Ok(CanonicalValueV1::Integer(i128::from(u)))
            } else if let Some(i) = n.as_i64() {
                Ok(CanonicalValueV1::Integer(i128::from(i)))
            } else {
                Err(KernelError::CanonicalAtom {
                    context: "json_to_canonical",
                    detail: "floats forbidden in canonical CBOR".to_owned(),
                })
            }
        }
        serde_json::Value::String(s) => Ok(CanonicalValueV1::Text(s.clone())),
        serde_json::Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(json_to_canonical(item)?);
            }
            Ok(CanonicalValueV1::Array(out))
        }
        serde_json::Value::Object(map) => {
            let mut out = Vec::with_capacity(map.len());
            for (k, val) in map {
                out.push((CanonicalValueV1::Text(k.clone()), json_to_canonical(val)?));
            }
            Ok(CanonicalValueV1::Map(out))
        }
    }
}

fn canonical_to_json(v: &CanonicalValueV1) -> serde_json::Value {
    match v {
        CanonicalValueV1::Null => serde_json::Value::Null,
        CanonicalValueV1::Bool(b) => serde_json::Value::Bool(*b),
        CanonicalValueV1::Integer(n) => {
            if let Ok(u) = u64::try_from(*n) {
                serde_json::Value::Number(u.into())
            } else if let Ok(i) = i64::try_from(*n) {
                serde_json::Value::Number(i.into())
            } else {
                serde_json::Value::String(n.to_string())
            }
        }
        CanonicalValueV1::Bytes(b) => serde_json::Value::String(hex::encode(b)),
        CanonicalValueV1::Text(s) => serde_json::Value::String(s.clone()),
        CanonicalValueV1::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(canonical_to_json).collect())
        }
        CanonicalValueV1::Map(entries) => {
            let mut map = serde_json::Map::with_capacity(entries.len());
            for (k, val) in entries {
                if let CanonicalValueV1::Text(ks) = k {
                    map.insert(ks.clone(), canonical_to_json(val));
                }
            }
            serde_json::Value::Object(map)
        }
    }
}

/// Command variables for `cmd/director/observe_award` (`OP_DIRECTOR_OBSERVE_AWARD`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorObserveAwardVars {
    /// Target cue ID (`"scene-04-arbitration-focus"`).
    pub cue_id: String,
    /// Exact canonical CBOR bytes of [`BoundFloorAwardEnvelopeV1`].
    pub bound_envelope_cbor: Vec<u8>,
}

/// Command variables for `cmd/director/advance_time` (`OP_DIRECTOR_ADVANCE_TIME`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorAdvanceTimeVars {
    /// Target cue ID (`"scene-04-arbitration-focus"`).
    pub cue_id: String,
    /// New integer presentation timestamp in milliseconds.
    pub playhead_ms: u64,
    /// Current 1-based director cut ordinal being committed (recorded on any late-evidence freeze).
    pub director_cut_ordinal: u64,
}

/// Packs a `cmd/director/*` EINT command into an Echo [`IngressEnvelope`], optionally attaching
/// native [`IngressCausalParent`] references (used in Gate A.1 `T6`).
///
/// # Errors
///
/// Returns [`KernelError::WireDecode`] if EINT serialization fails.
pub fn make_director_ingress<T: Serialize>(
    director_worldline_id: &str,
    op_id: u32,
    vars: &T,
    causal_parents: Vec<IngressCausalParent>,
) -> Result<IngressEnvelope, KernelError> {
    let eint_bytes = pack_eint_bytes(op_id, vars)?;
    let core_wl = WorldlineId::from_bytes(worldline_bytes(director_worldline_id));
    let target = IngressTarget::DefaultWriter {
        worldline_id: core_wl,
    };
    let kind = make_intent_kind(EINT_INTENT_KIND_LABEL);
    if causal_parents.is_empty() {
        Ok(IngressEnvelope::local_intent(target, kind, eint_bytes))
    } else {
        Ok(IngressEnvelope::local_intent_with_causal_parents(
            target,
            kind,
            eint_bytes,
            causal_parents,
        ))
    }
}

/// Registers `cmd/director/observe_award` and `cmd/director/advance_time` on `engine`
/// using `RuleExecutor::observed`.
///
/// # Errors
///
/// Returns [`KernelError::EngineFailure`] if rule registration fails.
pub fn register_director_rules(engine: &mut Engine) -> Result<(), KernelError> {
    let rules = [
        RewriteRule {
            id: rule_id_for_name(CMD_DIRECTOR_OBSERVE_AWARD),
            name: CMD_DIRECTOR_OBSERVE_AWARD,
            left: PatternGraph { nodes: Vec::new() },
            matcher: matches_observe_award,
            executor: RuleExecutor::observed(execute_observe_award),
            compute_footprint: footprint_observe_award,
            factor_mask: 0,
            conflict_policy: ConflictPolicy::Abort,
            join_fn: None,
        },
        RewriteRule {
            id: rule_id_for_name(CMD_DIRECTOR_ADVANCE_TIME),
            name: CMD_DIRECTOR_ADVANCE_TIME,
            left: PatternGraph { nodes: Vec::new() },
            matcher: matches_advance_time,
            executor: RuleExecutor::observed(execute_advance_time),
            compute_footprint: footprint_advance_time,
            factor_mask: 0,
            conflict_policy: ConflictPolicy::Abort,
            join_fn: None,
        },
    ];
    for rule in rules {
        let name = rule.name;
        engine
            .register_rule(rule)
            .map_err(|err| KernelError::EngineFailure {
                stage: "register_director_rules",
                detail: format!("{name}: {err:?}"),
            })?;
    }
    Ok(())
}

/// Matcher for `cmd/director/observe_award`.
#[must_use]
pub fn matches_observe_award(view: GraphView<'_>, scope: &NodeId) -> bool {
    matches_eint_op(view, scope, OP_DIRECTOR_OBSERVE_AWARD)
}

/// Footprint declaration for `cmd/director/observe_award`.
#[must_use]
pub fn footprint_observe_award(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_DIRECTOR_OBSERVE_AWARD) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes) else {
        return fp;
    };
    let wid = view.warp_id();
    let root_n = director_root_node_id();
    let cue_n = director_cue_node_id(&vars.cue_id);
    let obs_n = director_obs_node_id(&vars.cue_id);
    let foc_n = director_focus_node_id(&vars.cue_id);

    for n in [root_n, cue_n, obs_n, foc_n] {
        fp.n_read.insert_with_warp(wid, n);
        fp.a_read.insert(AttachmentKey::node_alpha(NodeKey {
            warp_id: wid,
            local_id: n,
        }));
    }
    for n in [cue_n, obs_n, foc_n] {
        fp.a_write.insert(AttachmentKey::node_alpha(NodeKey {
            warp_id: wid,
            local_id: n,
        }));
    }
    fp
}

/// Observed executor for `cmd/director/observe_award`.
///
/// Validates the canonical [`BoundFloorAwardEnvelopeV1`] against `Root` and `Cue` bindings,
/// writes `ObservationSlot` once (idempotent on duplicate delivery!), clears any late-evidence
/// `CueObstructionV1`, and commits `FocusLeaseV1` iff `time_eligible` already holds!
pub fn execute_observe_award(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_DIRECTOR_OBSERVE_AWARD) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes) else {
        return;
    };
    let Ok(envelope) = BoundFloorAwardEnvelopeV1::from_canonical_cbor(&vars.bound_envelope_cbor)
    else {
        return;
    };
    let Ok(env_digest) = envelope.canonical_digest() else {
        return;
    };

    let wid = view.warp_id();
    let root_n = director_root_node_id();
    let cue_n = director_cue_node_id(&vars.cue_id);
    let obs_n = director_obs_node_id(&vars.cue_id);
    let foc_n = director_focus_node_id(&vars.cue_id);

    let Some(DirectorAtom::Root {
        show_revision,
        session_id,
        director_worldline_id,
        playhead_ms,
        ..
    }) = read_director_atom(view, &root_n)
    else {
        return;
    };
    let Some(DirectorAtom::Cue {
        cue_id,
        subject_branch,
        expected_subject_genesis_root_hex,
        expected_room_id,
        resolved_bid_round_ordinal,
        expected_consecutive_bots_before,
        scene_start_ms,
        due_time_ms,
        scene_end_ms,
        pointer_policy,
        time_eligible,
        obstruction,
    }) = read_director_atom(view, &cue_n)
    else {
        return;
    };
    let Some(DirectorAtom::ObservationSlot { observed, .. }) = read_director_atom(view, &obs_n)
    else {
        return;
    };
    let Some(DirectorAtom::FocusSlot { focus, .. }) = read_director_atom(view, &foc_n) else {
        return;
    };

    // Idempotence guard: duplicate or second observation never overwrites an existing observation or focus!
    if observed.is_some() {
        return;
    }

    // Binding verification inside the rewrite rule itself!
    let b = &envelope.binding;
    let a = &envelope.award;
    if b.show_revision != show_revision
        || b.session_id != session_id
        || b.director_branch != director_worldline_id
        || b.cue_id != cue_id
        || b.subject_branch != subject_branch
        || hex32(&b.expected_subject_genesis_root) != expected_subject_genesis_root_hex
        || b.selector.room_id != expected_room_id
        || b.selector.resolved_bid_round_ordinal != resolved_bid_round_ordinal
        || b.selector.expected_consecutive_bots_before != expected_consecutive_bots_before
        || a.room_id != expected_room_id
        || a.subject_branch != subject_branch
    {
        return;
    }

    let env_digest_hex = hex32(&env_digest);
    let obs_id = format!("dir-obs-{}", &env_digest_hex[..16]);
    let posture = if a.source_ref.ticketed_receipt_ref().is_some() {
        "ticketed_receipt".to_owned()
    } else {
        "application_witnessed".to_owned()
    };

    let obs_record = ObservedFloorAwardV1 {
        observation_id: obs_id,
        request_id: b.request_id.clone(),
        cue_id: cue_id.clone(),
        subject_branch: a.subject_branch.clone(),
        subject_worldline_hex: hex32(&a.source_ref.subject_worldline_bytes()),
        subject_tick_after: a.source_ref.worldline_tick_after(),
        subject_commit_hash_hex: hex32(&a.source_ref.commit_hash()),
        subject_state_root_hex: hex32(&a.source_ref.state_root()),
        subject_receipt_digest_hex: hex32(&a.source_ref.receipt_digest()),
        subject_patch_digest_hex: hex32(&a.source_ref.patch_digest()),
        source_posture: posture,
        room_id: a.room_id.clone(),
        epoch: a.epoch,
        round_id: a.round_id.clone(),
        winning_slot_id: a.winning_slot_id.clone(),
        lease_id: a.lease_id.clone(),
        winner_agent_id: a.winner_agent_id.clone(),
        bound_envelope_digest_hex: env_digest_hex,
        observed_at_playhead_ms: playhead_ms,
    };

    emit_director_atom(
        delta,
        wid,
        obs_n,
        &DirectorAtom::ObservationSlot {
            cue_id: cue_id.clone(),
            observed: Some(obs_record.clone()),
        },
    );

    if obstruction.is_some() {
        emit_director_atom(
            delta,
            wid,
            cue_n,
            &DirectorAtom::Cue {
                cue_id: cue_id.clone(),
                subject_branch,
                expected_subject_genesis_root_hex,
                expected_room_id,
                resolved_bid_round_ordinal,
                expected_consecutive_bots_before,
                scene_start_ms,
                due_time_ms,
                scene_end_ms,
                pointer_policy: pointer_policy.clone(),
                time_eligible,
                obstruction: None,
            },
        );
    }

    // Commit FocusLeaseV1 ONLY if `time_eligible` is ALREADY true and `focus` is not yet committed!
    if time_eligible && focus.is_none() {
        let new_focus = build_focus_from_observation(
            &obs_record,
            playhead_ms,
            due_time_ms,
            &pointer_policy,
            CMD_DIRECTOR_OBSERVE_AWARD,
        );
        emit_director_atom(
            delta,
            wid,
            foc_n,
            &DirectorAtom::FocusSlot {
                cue_id,
                focus: Some(new_focus),
            },
        );
    }
}

/// Matcher for `cmd/director/advance_time`.
#[must_use]
pub fn matches_advance_time(view: GraphView<'_>, scope: &NodeId) -> bool {
    matches_eint_op(view, scope, OP_DIRECTOR_ADVANCE_TIME)
}

/// Footprint declaration for `cmd/director/advance_time`.
#[must_use]
pub fn footprint_advance_time(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_DIRECTOR_ADVANCE_TIME) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<DirectorAdvanceTimeVars>(vars_bytes) else {
        return fp;
    };
    let wid = view.warp_id();
    let root_n = director_root_node_id();
    let cue_n = director_cue_node_id(&vars.cue_id);
    let obs_n = director_obs_node_id(&vars.cue_id);
    let foc_n = director_focus_node_id(&vars.cue_id);

    for n in [root_n, cue_n, obs_n, foc_n] {
        fp.n_read.insert_with_warp(wid, n);
        fp.a_read.insert(AttachmentKey::node_alpha(NodeKey {
            warp_id: wid,
            local_id: n,
        }));
    }
    for n in [root_n, cue_n, foc_n] {
        fp.a_write.insert(AttachmentKey::node_alpha(NodeKey {
            warp_id: wid,
            local_id: n,
        }));
    }
    fp
}

/// Observed executor for `cmd/director/advance_time`.
///
/// Processes every crossed Scene 04 sub-boundary in deterministic ascending order (handling dropped
/// frames cleanly!), updates `playhead_ms` and `time_eligible`, records `CueObstructionV1` if
/// `playhead_ms >= due_time_ms` while `ObservationSlot` is still empty, or commits `FocusLeaseV1`
/// by reading `ObservedFloorAwardV1` from `ObservationSlot` when both prerequisites hold!
pub fn execute_advance_time(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_DIRECTOR_ADVANCE_TIME) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<DirectorAdvanceTimeVars>(vars_bytes) else {
        return;
    };

    let wid = view.warp_id();
    let root_n = director_root_node_id();
    let cue_n = director_cue_node_id(&vars.cue_id);
    let obs_n = director_obs_node_id(&vars.cue_id);
    let foc_n = director_focus_node_id(&vars.cue_id);

    let Some(DirectorAtom::Root {
        show_revision,
        session_id,
        director_worldline_id,
        playhead_ms: prev_playhead_ms,
        mut crossed_markers,
    }) = read_director_atom(view, &root_n)
    else {
        return;
    };
    if vars.playhead_ms < prev_playhead_ms {
        return;
    }

    let Some(DirectorAtom::Cue {
        cue_id,
        subject_branch,
        expected_subject_genesis_root_hex,
        expected_room_id,
        resolved_bid_round_ordinal,
        expected_consecutive_bots_before,
        scene_start_ms,
        due_time_ms,
        scene_end_ms,
        pointer_policy,
        time_eligible: prev_eligible,
        obstruction: prev_obstruction,
    }) = read_director_atom(view, &cue_n)
    else {
        return;
    };
    let Some(DirectorAtom::ObservationSlot { observed, .. }) = read_director_atom(view, &obs_n)
    else {
        return;
    };
    let Some(DirectorAtom::FocusSlot { focus, .. }) = read_director_atom(view, &foc_n) else {
        return;
    };

    // Process every crossed boundary marker in deterministic ascending order (Gate A item 4:
    // "A dropped frame must process every crossed boundary once in deterministic order.")!
    let boundaries = [
        (scene_start_ms, "scene_enter_raw_bids"),
        (SCENE_04_PENALTY_REVEAL_MS, "recency_penalty_revealed"),
        (SCENE_04_THRESHOLD_REVEAL_MS, "threshold_revealed"),
        (due_time_ms, "winner_focus_due"),
        (scene_end_ms, "scene_complete"),
    ];
    for (ts, label) in boundaries {
        if vars.playhead_ms >= ts {
            let marker = format!("{ts}:{label}");
            if !crossed_markers.contains(&marker) {
                crossed_markers.push(marker);
            }
        }
    }

    emit_director_atom(
        delta,
        wid,
        root_n,
        &DirectorAtom::Root {
            show_revision,
            session_id,
            director_worldline_id,
            playhead_ms: vars.playhead_ms,
            crossed_markers,
        },
    );

    let now_eligible = prev_eligible || vars.playhead_ms >= due_time_ms;
    let next_obstruction = if now_eligible && observed.is_none() {
        Some(prev_obstruction.clone().unwrap_or_else(|| CueObstructionV1 {
            cue_id: cue_id.clone(),
            frozen_at_director_cut: vars.director_cut_ordinal,
            frozen_at_playhead_ms: vars.playhead_ms,
            missing_predicate: "observed_floor_award".to_owned(),
        }))
    } else {
        None
    };

    if now_eligible != prev_eligible || next_obstruction != prev_obstruction {
        emit_director_atom(
            delta,
            wid,
            cue_n,
            &DirectorAtom::Cue {
                cue_id: cue_id.clone(),
                subject_branch,
                expected_subject_genesis_root_hex,
                expected_room_id,
                resolved_bid_round_ordinal,
                expected_consecutive_bots_before,
                scene_start_ms,
                due_time_ms,
                scene_end_ms,
                pointer_policy: pointer_policy.clone(),
                time_eligible: now_eligible,
                obstruction: next_obstruction,
            },
        );
    }

    if now_eligible
        && focus.is_none()
        && let Some(obs_record) = &observed
    {
        let new_focus = build_focus_from_observation(
            obs_record,
            vars.playhead_ms,
            due_time_ms,
            &pointer_policy,
            CMD_DIRECTOR_ADVANCE_TIME,
        );
        emit_director_atom(
            delta,
            wid,
            foc_n,
            &DirectorAtom::FocusSlot {
                cue_id,
                focus: Some(new_focus),
            },
        );
    }
}

fn build_focus_from_observation(
    obs: &ObservedFloorAwardV1,
    committed_at_playhead_ms: u64,
    due_time_ms: u64,
    policy: &PointerMotionPolicyV1,
    committed_by_rule: &str,
) -> FocusLeaseV1 {
    // Anchor pointer motion start at `max(due_time_ms, committed_at_playhead_ms) + motion_offset_ms`
    // so normal on-time reveals follow exact cue choreography and late-evidence resumes immediately after arriving!
    let anchor_ms = due_time_ms.max(committed_at_playhead_ms);
    let motion_start = anchor_ms.saturating_add(policy.motion_offset_ms);
    let press_ms = motion_start.saturating_add(policy.motion_duration_ms);
    let release_ms = press_ms.saturating_add(policy.press_duration_ms);

    FocusLeaseV1 {
        cue_id: obs.cue_id.clone(),
        consumed_observation_id: obs.observation_id.clone(),
        request_id: obs.request_id.clone(),
        subject_branch: obs.subject_branch.clone(),
        subject_tick_after: obs.subject_tick_after,
        lease_id: obs.lease_id.clone(),
        target_graph_node_id: format!("lease:{}", obs.lease_id),
        winner_agent_id: obs.winner_agent_id.clone(),
        award_observation_digest_hex: obs.bound_envelope_digest_hex.clone(),
        camera_policy_revision: policy.camera_policy_revision,
        committed_at_playhead_ms,
        pointer_motion_start_ms: motion_start,
        pointer_duration_ms: policy.motion_duration_ms,
        pointer_press_ms: press_ms,
        pointer_release_ms: release_ms,
        pointer_ripple_duration_ms: policy.ripple_duration_ms,
        path_easing_version: policy.path_easing_version.clone(),
        committed_by_rule: committed_by_rule.to_owned(),
    }
}

fn read_director_atom(
    view: &mut ExecutionGraphView<'_, '_>,
    node_id: &NodeId,
) -> Option<DirectorAtom> {
    let _ = view.node(node_id);
    let att = view.node_attachment(node_id)?;
    DirectorAtom::from_attachment(att).ok()
}

fn emit_director_atom(
    delta: &mut TickDelta,
    warp_id: WarpId,
    node_id: NodeId,
    atom: &DirectorAtom,
) {
    let Ok(att) = atom.to_attachment() else {
        return;
    };
    delta.emit(WarpOp::SetAttachment {
        key: AttachmentKey::node_alpha(NodeKey {
            warp_id,
            local_id: node_id,
        }),
        value: Some(att),
    });
}

/// Builds `W_director`'s genesis `GraphStore` for `config`.
///
/// # Errors
///
/// Returns [`KernelError`] if canonical CBOR atom encoding fails.
pub fn build_director_genesis_store(config: &DirectorConfigV1) -> Result<(WarpId, GraphStore), KernelError> {
    let wid = director_warp_id(&config.session_id);
    let mut store = GraphStore::new(wid);

    let root_n = director_root_node_id();
    let cue_n = director_cue_node_id(&config.cue_id);
    let obs_n = director_obs_node_id(&config.cue_id);
    let foc_n = director_focus_node_id(&config.cue_id);

    store.insert_node(
        root_n,
        NodeRecord {
            ty: ty_id(TY_DIRECTOR_ROOT),
        },
    );
    store.set_node_attachment(
        root_n,
         Some(
            DirectorAtom::Root {
                show_revision: config.show_revision.clone(),
                session_id: config.session_id.clone(),
                director_worldline_id: config.director_worldline_id.clone(),
                playhead_ms: 0,
                crossed_markers: Vec::new(),
            }
            .to_attachment()?,
        ),
    );

    store.insert_node(
        cue_n,
        NodeRecord {
            ty: ty_id(TY_DIRECTOR_CUE),
        },
    );
    store.set_node_attachment(
        cue_n,
        Some(
            DirectorAtom::Cue {
                cue_id: config.cue_id.clone(),
                subject_branch: config.subject_branch.clone(),
                expected_subject_genesis_root_hex: hex32(&config.expected_subject_genesis_root),
                expected_room_id: config.selector.room_id.clone(),
                resolved_bid_round_ordinal: config.selector.resolved_bid_round_ordinal,
                expected_consecutive_bots_before: config.selector.expected_consecutive_bots_before,
                scene_start_ms: config.scene_start_ms,
                due_time_ms: config.due_time_ms,
                scene_end_ms: config.scene_end_ms,
                pointer_policy: config.pointer_policy.clone(),
                time_eligible: false,
                obstruction: None,
            }
            .to_attachment()?,
        ),
    );

    store.insert_node(
        obs_n,
        NodeRecord {
            ty: ty_id(TY_DIRECTOR_OBSERVATION),
        },
    );
    store.set_node_attachment(
        obs_n,
        Some(
            DirectorAtom::ObservationSlot {
                cue_id: config.cue_id.clone(),
                observed: None,
            }
            .to_attachment()?,
        ),
    );

    store.insert_node(
        foc_n,
        NodeRecord {
            ty: ty_id(TY_DIRECTOR_FOCUS),
        },
    );
    store.set_node_attachment(
        foc_n,
        Some(
            DirectorAtom::FocusSlot {
                cue_id: config.cue_id.clone(),
                focus: None,
            }
            .to_attachment()?,
        ),
    );

    store.insert_edge(
        root_n,
        EdgeRecord {
            id: edge_id(EDGE_DIRECTOR_HAS_CUE, "root", &config.cue_id),
            from: root_n,
            to: cue_n,
            ty: ty_id(EDGE_DIRECTOR_HAS_CUE),
        },
    );
    store.insert_edge(
        cue_n,
        EdgeRecord {
            id: edge_id(EDGE_CUE_HAS_OBSERVATION, &config.cue_id, "obs"),
            from: cue_n,
            to: obs_n,
            ty: ty_id(EDGE_CUE_HAS_OBSERVATION),
        },
    );
    store.insert_edge(
        cue_n,
        EdgeRecord {
            id: edge_id(EDGE_CUE_HAS_FOCUS, &config.cue_id, "focus"),
            from: cue_n,
            to: foc_n,
            ty: ty_id(EDGE_CUE_HAS_FOCUS),
        },
    );

    Ok((wid, store))
}

/// Materialized typed snapshot of `W_director`'s `GraphStore` at a director cut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorSnapshotV1 {
    /// Show revision.
    pub show_revision: String,
    /// Session ID.
    pub session_id: String,
    /// Director branch name.
    pub director_worldline_id: String,
    /// Current integer presentation timestamp (`playhead_ms`).
    pub playhead_ms: u64,
    /// Crossed scene sub-markers in deterministic order.
    pub crossed_markers: Vec<String>,
    /// Cue ID.
    pub cue_id: String,
    /// Scene start timestamp.
    pub scene_start_ms: u64,
    /// Focus due timestamp.
    pub due_time_ms: u64,
    /// Scene end timestamp.
    pub scene_end_ms: u64,
    /// True once `playhead_ms >= due_time_ms`.
    pub time_eligible: bool,
    /// Active late-evidence freeze diagnostic (`Some` iff `time_eligible && observed.is_none()`).
    pub obstruction: Option<CueObstructionV1>,
    /// Verified floor-award observation (`Some` once observed).
    pub observed: Option<ObservedFloorAwardV1>,
    /// Committed camera & pointer focus (`Some` once both `time_eligible` and `observed` hold).
    pub focus: Option<FocusLeaseV1>,
    /// Deterministic progressive reveal phase for non-spoiler masking across all panes.
    pub reveal_phase: DirectorRevealPhase,
    /// True when all panes must mask the winning actor & lease (`reveal_phase != WinnerFocused`).
    pub mask_winner_spoilers: bool,
}

impl DirectorSnapshotV1 {
    /// Reads and validates a [`DirectorSnapshotV1`] from `store` for `cue_id`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::CanonicalAtom`] if any director node or atom is missing or invalid.
    pub fn read_from_store(store: &GraphStore, cue_id: &str) -> Result<Self, KernelError> {
        let root_att = store
            .node_attachment(&director_root_node_id())
            .ok_or_else(|| KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::root",
                detail: "missing root attachment".to_owned(),
            })?;
        let DirectorAtom::Root {
            show_revision,
            session_id,
            director_worldline_id,
            playhead_ms,
            crossed_markers,
        } = DirectorAtom::from_attachment(root_att)?
        else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::root",
                detail: "wrong root atom variant".to_owned(),
            });
        };

        let cue_att = store
            .node_attachment(&director_cue_node_id(cue_id))
            .ok_or_else(|| KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::cue",
                detail: "missing cue attachment".to_owned(),
            })?;
        let DirectorAtom::Cue {
            scene_start_ms,
            due_time_ms,
            scene_end_ms,
            time_eligible,
            obstruction,
            ..
        } = DirectorAtom::from_attachment(cue_att)?
        else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::cue",
                detail: "wrong cue atom variant".to_owned(),
            });
        };

        let obs_att = store
            .node_attachment(&director_obs_node_id(cue_id))
            .ok_or_else(|| KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::obs",
                detail: "missing obs attachment".to_owned(),
            })?;
        let DirectorAtom::ObservationSlot { observed, .. } = DirectorAtom::from_attachment(obs_att)?
        else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::obs",
                detail: "wrong obs atom variant".to_owned(),
            });
        };

        let foc_att = store
            .node_attachment(&director_focus_node_id(cue_id))
            .ok_or_else(|| KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::focus",
                detail: "missing focus attachment".to_owned(),
            })?;
        let DirectorAtom::FocusSlot { focus, .. } = DirectorAtom::from_attachment(foc_att)? else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::focus",
                detail: "wrong focus atom variant".to_owned(),
            });
        };

        let reveal_phase = if focus.is_some() {
            DirectorRevealPhase::WinnerFocused
        } else if time_eligible {
            DirectorRevealPhase::FrozenAwaitingEvidence
        } else if playhead_ms < scene_start_ms {
            DirectorRevealPhase::PreSceneMasked
        } else if playhead_ms < SCENE_04_PENALTY_REVEAL_MS {
            DirectorRevealPhase::RawBidsOnly
        } else if playhead_ms < SCENE_04_THRESHOLD_REVEAL_MS {
            DirectorRevealPhase::PenaltyAppliedMasked
        } else {
            DirectorRevealPhase::ThresholdRevealedMasked
        };

        Ok(Self {
            show_revision,
            session_id,
            director_worldline_id,
            playhead_ms,
            crossed_markers,
            cue_id: cue_id.to_owned(),
            scene_start_ms,
            due_time_ms,
            scene_end_ms,
            time_eligible,
            obstruction,
            observed,
            focus,
            reveal_phase,
            mask_winner_spoilers: reveal_phase != DirectorRevealPhase::WinnerFocused,
        })
    }
}

/// Recorded replayable input event for `W_director` (sufficient for disconnected cold replay with
/// `W_chat` completely absent!).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecordedDirectorInputV1 {
    /// Canonical bound floor-award envelope bytes delivered to `cmd/director/observe_award`.
    ObserveAward {
        /// Target cue ID.
        cue_id: String,
        /// Hex-encoded canonical CBOR bytes of [`BoundFloorAwardEnvelopeV1`].
        bound_envelope_cbor_hex: String,
    },
    /// Integer presentation clock advance delivered to `cmd/director/advance_time`.
    AdvanceTime {
        /// Target cue ID.
        cue_id: String,
        /// Playhead timestamp in milliseconds.
        playhead_ms: u64,
    },
}

/// Retained decision & native Echo commit evidence for one cut on `W_director`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorCutRecordV1 {
    /// Cut identifier (`w_director@c1`).
    pub cut_id: String,
    /// 0-based cut index (`0` is genesis).
    pub cut_index: usize,
    /// Echo `WorldlineTick` before this step.
    pub echo_tick_before: U64Str,
    /// Echo `WorldlineTick` after this step.
    pub echo_tick_after: U64Str,
    /// Pre-step `state_root` in 64-char hex.
    pub pre_root_hex: String,
    /// Post-step `state_root` in 64-char hex.
    pub post_root_hex: String,
    /// True iff `pre_root_hex != post_root_hex`.
    pub state_mutated: bool,
    /// Input that triggered this cut (`None` at genesis).
    pub input: Option<RecordedDirectorInputV1>,
    /// Native Echo `CommitOutcome` summary (`None` at genesis or when a no-op/duplicate input produced zero ops).
    pub native_echo: Option<NativeEchoCommitEvidence>,
    /// Observed read resources recorded by `ExecutionGraphView` during this commit.
    pub observed_reads: Vec<String>,
    /// Observed write resources recorded by `ExecutionGraphView` during this commit.
    pub observed_writes: Vec<String>,
    /// Snapshot of `W_director` after this cut.
    pub snapshot: DirectorSnapshotV1,
}

/// Disconnected cold-replay verification report for `W_director`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorColdReplayReportV1 {
    /// Director worldline ID (`"w_director"`).
    pub director_worldline_id: String,
    /// Number of cuts verified (including genesis).
    pub cuts_verified: usize,
    /// Confirming flag that zero `W_chat` reads or writes existed during replay.
    pub subject_access_disabled: bool,
    /// True iff every cut's decision, `state_root`, `TickReceipt` digest, and `WarpTickPatchV1` digest matched bit-for-bit.
    pub passed: bool,
    /// Any mismatches encountered.
    pub mismatches: Vec<String>,
}

/// Independent `W_director` execution universe (Gate A).
pub struct DirectorUniverse {
    /// Genesis configuration.
    pub config: DirectorConfigV1,
    /// Separate `WarpId` for `W_director`.
    pub warp_id: WarpId,
    /// Dedicated `warp-core::Engine` with `cmd/director/*` rules registered.
    pub engine: Engine,
    /// Frontier `WorldlineState` of `W_director`.
    pub frontier_state: WorldlineState,
    /// Append-only director cuts (`0..=tip`).
    pub cuts: Vec<DirectorCutRecordV1>,
    /// Ordered recorded inputs for disconnected cold replay.
    pub recorded_inputs: Vec<RecordedDirectorInputV1>,
    /// Active inspection cut index (`0..=tip`, updated when scrubbing presentation time!).
    pub cursor_cut_index: usize,
}

impl DirectorUniverse {
    /// Bootstraps a fresh `W_director` worldline from `config` at `playhead_ms = 0`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if genesis store construction or rule registration fails.
    pub fn new(config: DirectorConfigV1) -> Result<Self, KernelError> {
        let (wid, store) = build_director_genesis_store(&config)?;
        let root_n = director_root_node_id();
        let frontier_state = WorldlineState::from_root_store(store, root_n).map_err(|e| {
            KernelError::EngineFailure {
                stage: "DirectorUniverse::from_root_store",
                detail: e.to_string(),
            }
        })?;
        let root_key = NodeKey {
            warp_id: wid,
            local_id: root_n,
        };
        let mut engine = EngineBuilder::from_state(frontier_state.warp_state().clone(), root_key)
            .scheduler(SchedulerKind::Radix)
            .workers(1)
            .build()
            .map_err(|e| KernelError::EngineFailure {
                stage: "DirectorUniverse::EngineBuilder::from_state",
                detail: e.to_string(),
            })?;
        register_director_rules(&mut engine)?;

        let root_hex = hex32(&frontier_state.state_root());
        let g_store = frontier_state
            .initial_state()
            .store(&wid)
            .ok_or_else(|| KernelError::EngineFailure {
                stage: "DirectorUniverse::genesis_store",
                detail: "missing director GraphStore".to_owned(),
            })?;
        let snap = DirectorSnapshotV1::read_from_store(g_store, &config.cue_id)?;

        let genesis_cut = DirectorCutRecordV1 {
            cut_id: format!("{}@c0", config.director_worldline_id),
            cut_index: 0,
            echo_tick_before: U64Str(0),
            echo_tick_after: U64Str(0),
            pre_root_hex: root_hex.clone(),
            post_root_hex: root_hex,
            state_mutated: false,
            input: None,
            native_echo: None,
            observed_reads: Vec::new(),
            observed_writes: Vec::new(),
            snapshot: snap,
        };

        Ok(Self {
            config,
            warp_id: wid,
            engine,
            frontier_state,
            cuts: vec![genesis_cut],
            recorded_inputs: Vec::new(),
            cursor_cut_index: 0,
        })
    }

    /// Submits canonical [`BoundFloorAwardEnvelopeV1`] bytes to `cmd/director/observe_award`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if ingress construction or engine commit fails.
    pub fn ingest_bound_award_bytes(
        &mut self,
        bound_envelope_cbor: &[u8],
    ) -> Result<DirectorCutRecordV1, KernelError> {
        let env = make_director_ingress(
            &self.config.director_worldline_id,
            OP_DIRECTOR_OBSERVE_AWARD,
            &DirectorObserveAwardVars {
                cue_id: self.config.cue_id.clone(),
                bound_envelope_cbor: bound_envelope_cbor.to_vec(),
            },
            Vec::new(),
        )?;
        let input = RecordedDirectorInputV1::ObserveAward {
            cue_id: self.config.cue_id.clone(),
            bound_envelope_cbor_hex: hex::encode(bound_envelope_cbor),
        };
        self.commit_director_step(CMD_DIRECTOR_OBSERVE_AWARD, env, input)
    }

    /// Advances `W_director`'s integer presentation clock to `playhead_ms` via `cmd/director/advance_time`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if ingress construction or engine commit fails.
    pub fn advance_playhead_ms(
        &mut self,
        playhead_ms: u64,
    ) -> Result<DirectorCutRecordV1, KernelError> {
        let next_ordinal = u64::try_from(self.cuts.len()).unwrap_or(u64::MAX);
        let env = make_director_ingress(
            &self.config.director_worldline_id,
            OP_DIRECTOR_ADVANCE_TIME,
            &DirectorAdvanceTimeVars {
                cue_id: self.config.cue_id.clone(),
                playhead_ms,
                director_cut_ordinal: next_ordinal,
            },
            Vec::new(),
        )?;
        let input = RecordedDirectorInputV1::AdvanceTime {
            cue_id: self.config.cue_id.clone(),
            playhead_ms,
        };
        self.commit_director_step(CMD_DIRECTOR_ADVANCE_TIME, env, input)
    }

    /// Scrubs the director inspection cursor to the latest committed director cut whose
    /// `playhead_ms <= target_playhead_ms`, without mutating `W_chat` or re-running bridge effects!
    #[must_use]
    pub fn select_cut_for_playhead(&mut self, target_playhead_ms: u64) -> &DirectorCutRecordV1 {
        let mut chosen = 0usize;
        for (idx, cut) in self.cuts.iter().enumerate() {
            if cut.snapshot.playhead_ms <= target_playhead_ms {
                chosen = idx;
            }
        }
        self.cursor_cut_index = chosen;
        &self.cuts[chosen]
    }

    /// Returns the currently selected [`DirectorCutRecordV1`].
    #[must_use]
    pub fn current_cut(&self) -> &DirectorCutRecordV1 {
        &self.cuts[self.cursor_cut_index.min(self.cuts.len().saturating_sub(1))]
    }

    /// Returns the frontier [`DirectorCutRecordV1`].
    #[must_use]
    pub fn tip_cut(&self) -> &DirectorCutRecordV1 {
        self.cuts.last().expect("director always has genesis cut")
    }

    /// Cold-replays `W_director` from `config` + `recorded_inputs` alone with **zero** reference
    /// to `ChatUniverse` (`subject_access_disabled = true`), comparing every cut's decision,
    /// `state_root`, `TickReceipt::digest()`, and `WarpTickPatchV1::digest()` (Gate A item 5).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if fresh bootstrap or replay fails.
    pub fn cold_replay_disconnected(&self) -> Result<DirectorColdReplayReportV1, KernelError> {
        let mut fresh = Self::new(self.config.clone())?;
        for inp in &self.recorded_inputs {
            match inp {
                RecordedDirectorInputV1::ObserveAward {
                    bound_envelope_cbor_hex,
                    ..
                } => {
                    let bytes =
                        hex::decode(bound_envelope_cbor_hex).map_err(|e| KernelError::WireDecode {
                            boundary: "cold_replay_disconnected::hex",
                            detail: e.to_string(),
                        })?;
                    fresh.ingest_bound_award_bytes(&bytes)?;
                }
                RecordedDirectorInputV1::AdvanceTime { playhead_ms, .. } => {
                    fresh.advance_playhead_ms(*playhead_ms)?;
                }
            }
        }

        let mut mismatches = Vec::new();
        if self.cuts.len() != fresh.cuts.len() {
            mismatches.push(format!(
                "director cut count mismatch: expected {}, replayed {}",
                self.cuts.len(),
                fresh.cuts.len()
            ));
        }
        for (idx, (exp, rep)) in self.cuts.iter().zip(fresh.cuts.iter()).enumerate() {
            if exp.post_root_hex != rep.post_root_hex {
                mismatches.push(format!(
                    "cut {idx} post_root mismatch: {} != {}",
                    exp.post_root_hex, rep.post_root_hex
                ));
            }
            if exp.snapshot != rep.snapshot {
                mismatches.push(format!("cut {idx} snapshot mismatch"));
            }
            let exp_rcpt = exp.native_echo.as_ref().map(|n| &n.decision_digest_hex);
            let rep_rcpt = rep.native_echo.as_ref().map(|n| &n.decision_digest_hex);
            if exp_rcpt != rep_rcpt {
                mismatches.push(format!(
                    "cut {idx} receipt digest mismatch: {exp_rcpt:?} != {rep_rcpt:?}"
                ));
            }
            let exp_patch = exp.native_echo.as_ref().map(|n| &n.patch_digest_hex);
            let rep_patch = rep.native_echo.as_ref().map(|n| &n.patch_digest_hex);
            if exp_patch != rep_patch {
                mismatches.push(format!(
                    "cut {idx} patch digest mismatch: {exp_patch:?} != {rep_patch:?}"
                ));
            }
        }

        // Also verify `U0 + forward WarpTickPatchV1` restores every committed state root!
        let mut restored = fresh.frontier_state.initial_state().clone();
        for (t_idx, (snap, _, patch)) in fresh.frontier_state.tick_history().iter().enumerate() {
            patch
                .validate_digest()
                .map_err(|e| KernelError::EngineFailure {
                    stage: "director_patch_validate",
                    detail: e.to_string(),
                })?;
            patch
                .apply_to_state(&mut restored)
                .map_err(|e| KernelError::EngineFailure {
                    stage: "director_patch_apply",
                    detail: e.to_string(),
                })?;
            let actual_root = warp_state_root(&restored).map_err(|e| KernelError::EngineFailure {
                stage: "director_warp_state_root",
                detail: e.to_string(),
            })?;
            if actual_root != snap.state_root {
                mismatches.push(format!(
                    "tick {t_idx} patch-restored root {} != snapshot root {}",
                    hex32(&actual_root),
                    hex32(&snap.state_root)
                ));
            }
        }

        Ok(DirectorColdReplayReportV1 {
            director_worldline_id: self.config.director_worldline_id.clone(),
            cuts_verified: self.cuts.len(),
            subject_access_disabled: true,
            passed: mismatches.is_empty(),
            mismatches,
        })
    }

    fn commit_director_step(
        &mut self,
        rule_name: &'static str,
        env: IngressEnvelope,
        recorded_input: RecordedDirectorInputV1,
    ) -> Result<DirectorCutRecordV1, KernelError> {
        let cut_index = self.cuts.len();
        let cut_id = format!("{}@c{cut_index}", self.config.director_worldline_id);
        let tick_before = self.frontier_state.current_tick().as_u64();
        let pre_root_hex = hex32(&self.frontier_state.state_root());

        let outcome = self
            .engine
            .commit_with_state(&mut self.frontier_state, &[env])
            .map_err(|err| KernelError::EngineFailure {
                stage: "commit_director_step",
                detail: err.to_string(),
            })?;

        let tick_after = self.frontier_state.current_tick().as_u64();
        let post_root_hex = hex32(&self.frontier_state.state_root());

        let mut observed_reads = Vec::new();
        let mut observed_writes = Vec::new();
        let labels = director_label_map(&self.config.cue_id);
        for ef in self.frontier_state.last_execution_footprints() {
            let (r, w) = format_actual_director_accesses(ef.actual(), &labels);
            observed_reads.extend(r);
            observed_writes.extend(w);
        }

        let receipt_entries: Vec<NativeReceiptEntry> = outcome
            .receipt
            .entries()
            .iter()
            .enumerate()
            .map(|(idx, e)| NativeReceiptEntry {
                entry_index: u32::try_from(idx).unwrap_or(u32::MAX),
                rule_name: rule_name.to_owned(),
                scope_hash_hex: hex32(&e.scope_hash),
                scope_label: format!("director:{}", self.config.cue_id),
                disposition: format!("{:?}", e.disposition).to_lowercase(),
                blocked_by: outcome.receipt.blocked_by(idx).to_vec(),
            })
            .collect();

        let native_echo = NativeEchoCommitEvidence {
            tx_id: U64Str(outcome.receipt.tx().value()),
            commit_hash_hex: hex32(&outcome.snapshot.hash),
            state_root_hex: hex32(&outcome.snapshot.state_root),
            patch_digest_hex: hex32(&outcome.patch.digest()),
            plan_digest_hex: hex32(&outcome.snapshot.plan_digest),
            decision_digest_hex: hex32(&outcome.snapshot.decision_digest),
            rewrites_digest_hex: hex32(&outcome.snapshot.rewrites_digest),
            patch_op_count: outcome.patch.ops().len(),
            patch_ops: outcome
                .patch
                .ops()
                .iter()
                .map(|op| format!("{op:?}"))
                .collect(),
            receipt_entries,
        };

        let store = self
            .frontier_state
            .warp_state()
            .store(&self.warp_id)
            .ok_or_else(|| KernelError::EngineFailure {
                stage: "commit_director_step::read_store",
                detail: "missing director GraphStore".to_owned(),
            })?;
        let snapshot = DirectorSnapshotV1::read_from_store(store, &self.config.cue_id)?;

        let rec = DirectorCutRecordV1 {
            cut_id,
            cut_index,
            echo_tick_before: U64Str(tick_before),
            echo_tick_after: U64Str(tick_after),
            pre_root_hex: pre_root_hex.clone(),
            post_root_hex: post_root_hex.clone(),
            state_mutated: pre_root_hex != post_root_hex,
            input: Some(recorded_input.clone()),
            native_echo: Some(native_echo),
            observed_reads,
            observed_writes,
            snapshot,
        };

        self.recorded_inputs.push(recorded_input);
        self.cuts.push(rec.clone());
        self.cursor_cut_index = cut_index;
        Ok(rec)
    }
}

/// Formats `ActualFootprint` reads and writes against `W_director`'s human-readable node labels.
#[must_use]
pub fn director_label_map(cue_id: &str) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    map.insert(hex32(&director_root_node_id().0), "director:root".to_owned());
    map.insert(
        hex32(&director_cue_node_id(cue_id).0),
        format!("director:cue:{cue_id}"),
    );
    map.insert(
        hex32(&director_obs_node_id(cue_id).0),
        format!("director:obs:{cue_id}"),
    );
    map.insert(
        hex32(&director_focus_node_id(cue_id).0),
        format!("director:focus:{cue_id}"),
    );
    map
}

#[must_use]
fn format_actual_director_accesses(
    actual: &warp_core::ActualFootprint,
    labels: &std::collections::BTreeMap<String, String>,
) -> (Vec<String>, Vec<String>) {
    let fmt_node = |id: &NodeId| {
        let h = hex32(&id.0);
        labels
            .get(&h)
            .cloned()
            .unwrap_or_else(|| format!("ingress:{}", &h[..10]))
    };
    let mut reads = std::collections::BTreeSet::new();
    let mut writes = std::collections::BTreeSet::new();
    for nid in actual.nodes_read() {
        reads.insert(format!("node:{}", fmt_node(nid)));
    }
    for nid in actual.nodes_write() {
        writes.insert(format!("node:{}", fmt_node(nid)));
    }
    for ak in actual.attachments_read() {
        if let warp_core::AttachmentOwner::Node(nk) = ak.owner {
            reads.insert(format!("atom:{}", fmt_node(&nk.local_id)));
        }
    }
    for ak in actual.attachments_write() {
        if let warp_core::AttachmentOwner::Node(nk) = ak.owner {
            writes.insert(format!("atom:{}", fmt_node(&nk.local_id)));
        }
    }
    (reads.into_iter().collect(), writes.into_iter().collect())
}
