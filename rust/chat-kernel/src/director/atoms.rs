//! Canonical `W_director` node attachment atoms and EINT command variable payloads.

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use serde::{Deserialize, Serialize};
use warp_core::{
    AtomPayload, AttachmentValue, Hash, IngressCausalParent, IngressEnvelope, IngressTarget,
    WorldlineId, make_intent_kind,
};

use crate::award_law::RoundSelectorV1;
use crate::error::KernelError;
use crate::ids::worldline_bytes;
use crate::protocol::{EINT_INTENT_KIND_LABEL, pack_eint_bytes};
use crate::schema::{TY_ATOM_CBOR, ty_id};

use super::{
    DEFAULT_DIRECTOR_WORLDLINE, DEFAULT_SHOW_REVISION, SCENE_04_CUE_ID, SCENE_04_DEFAULT_DUE_MS,
    SCENE_04_END_MS, SCENE_04_START_MS,
};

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
        let bytes =
            encode_canonical_cbor_v1(&canonical).map_err(|e| KernelError::CanonicalAtom {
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
