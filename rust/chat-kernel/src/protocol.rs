//! Canonical EINT v1 command variables, operation IDs, and query descriptors.

mod app_requests;
mod engine_vars;

use serde::{Serialize, de::DeserializeOwned};
use warp_core::{IngressEnvelope, IngressTarget, WorldlineId, make_intent_kind};

use crate::error::KernelError;
use crate::ids::worldline_bytes;

pub use self::app_requests::*;
pub use self::engine_vars::*;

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
