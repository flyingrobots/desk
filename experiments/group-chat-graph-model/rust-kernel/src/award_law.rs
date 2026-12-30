//! Pure versioned domain observation law `derive_floor_award` (`flyingrobots/desk#127`, Gate A / A.1 §4).
//!
//! Derives canonical [`FloorAwardV1`] bytes strictly from a pre-transition [`WarpState`],
//! an applied [`AppliedAwardTransition`], and a post-transition [`WarpState`] — never from
//! fixture labels, DOM state, or mutable side tables. Keeps show revision, cue ID, and request ID
//! in a separate [`DirectorRequestBindingV1`] envelope so chat domain facts remain decoupled
//! from presentation scheduling.

#![deny(clippy::arithmetic_side_effects)]

use core::fmt;
mod cbor_helpers;
mod derive;
mod floor_award;
mod request_binding;

use warp_core::{
    CausalTickReceiptRef, GlobalTick, Hash, TickReceipt, WarpId, WarpState, WarpTickPatchV1,
    WorldlineId, WorldlineState, WorldlineTick,
};

pub use self::derive::derive_floor_award;
pub use self::floor_award::{AwardSourceRefV1, FloorAwardV1};
pub use self::request_binding::{
    BoundFloorAwardEnvelopeV1, DirectorRequestBindingV1, RoundSelectorV1,
};

/// Canonical schema version string for [`FloorAwardV1`].
pub const FLOOR_AWARD_SCHEMA_V1: &str = "desk.exp.floor_award/v1";
/// Canonical derivation law version string for [`derive_floor_award`].
pub const FLOOR_AWARD_LAW_V1: &str = "desk.exp.derive_floor_award/v1";
/// Canonical schema version string for [`DirectorRequestBindingV1`].
pub const DIRECTOR_REQUEST_BINDING_SCHEMA_V1: &str = "desk.exp.director_request_binding/v1";
/// Canonical schema version string for [`BoundFloorAwardEnvelopeV1`].
pub const BOUND_FLOOR_AWARD_ENVELOPE_SCHEMA_V1: &str = "desk.exp.bound_floor_award_envelope/v1";
/// Canonical generated-contract rule name for `OP_RESOLVE_BIDS` (`0x4348_0004` = `1128792068`)
/// when installed through `TrustedRuntimeHost::register_contract_package` (`A.1.2`).
pub const CONTRACT_CMD_RESOLVE_BIDS: &str = "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792068/resolveBids";

/// Maximum encoded byte length accepted for one [`FloorAwardV1`] or [`BoundFloorAwardEnvelopeV1`].
pub const MAX_AWARD_ENVELOPE_BYTES: usize = 8 * 1024;
/// Maximum byte length of any identifier string inside [`FloorAwardV1`] or [`DirectorRequestBindingV1`].
pub const MAX_AWARD_IDENTIFIER_LEN: usize = 128;

/// Transition evidence passed into [`derive_floor_award`] (§4.1–4.2).
pub struct AppliedAwardTransition<'a> {
    /// Root room `WarpId`.
    pub warp_id: WarpId,
    /// Known room participant handles in seat order.
    pub participant_ids: &'a [String],
    /// Expected subject worldline ID (`WorldlineId`).
    pub expected_worldline_id: WorldlineId,
    /// Expected human-readable subject branch (`"w0"`).
    pub expected_branch: &'a str,
    /// Expected writer tag (`"default"`).
    pub expected_writer_tag: &'a str,
    /// Actual subject worldline ID of the transition.
    pub actual_worldline_id: WorldlineId,
    /// Actual human-readable subject branch of the transition.
    pub actual_branch: &'a str,
    /// Actual writer tag of the transition.
    pub actual_writer_tag: &'a str,
    /// Worldline frontier tick after the transition (`> 0`).
    pub worldline_tick_after: WorldlineTick,
    /// Global commit tick if executed under a runtime coordinator (`None` on direct engine commit).
    pub commit_global_tick: Option<GlobalTick>,
    /// Snapshot commit hash (`[u8; 32]`).
    pub commit_hash: Hash,
    /// Native `TickReceipt` emitted by Echo for this transition.
    pub receipt: &'a TickReceipt,
    /// Native `WarpTickPatchV1` emitted by Echo for this transition.
    pub patch: &'a WarpTickPatchV1,
    /// Optional ticketed `CausalTickReceiptRef` when executed through `TrustedRuntimeHost`.
    pub ticketed_receipt_ref: Option<CausalTickReceiptRef>,
}

/// Typed fail-closed errors returned by [`derive_floor_award`] and canonical codecs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AwardDerivationError {
    /// Subject `WorldlineId` did not match expected branch identity.
    WorldlineMismatch {
        /// Expected 32-byte worldline ID.
        expected: WorldlineId,
        /// Observed 32-byte worldline ID.
        actual: WorldlineId,
    },
    /// Human-readable branch name did not match expected branch.
    BranchMismatch {
        /// Expected branch name.
        expected: String,
        /// Observed branch name.
        actual: String,
    },
    /// Writer head tag did not match expected writer.
    WriterMismatch {
        /// Expected writer tag.
        expected: String,
        /// Observed writer tag.
        actual: String,
    },
    /// Room ID changed across `before`/`after` or disagreed with binding selector.
    RoomMismatch {
        /// Expected room ID.
        expected: String,
        /// Observed room ID.
        actual: String,
    },
    /// Source coordinate or ticketed `CausalTickReceiptRef` disagreed with the transition.
    InvalidSourceCoordinate(String),
    /// `WarpTickPatchV1` failed digest validation or failed to transform `before` into `after`.
    PatchVerificationFailed(String),
    /// `TickReceipt` contained zero applied `cmd/chat/resolve_bids` entries (e.g. `NoMatch` or rejected).
    NoAppliedResolveBids {
        /// Number of receipt entries inspected.
        entry_count: usize,
    },
    /// `TickReceipt` had multiple applied entries, leaving award attribution ambiguous.
    AmbiguousAppliedTransition {
        /// Count of applied entries in the receipt.
        applied_count: usize,
    },
    /// Pre-transition room did not have an active `BidRound` in `Bidding` phase.
    MissingPreTransitionRound,
    /// Completed `BidRound` resolved to `Idle` with no qualifying winner.
    NoLeaseAwarded {
        /// Retired round ID.
        round_id: String,
    },
    /// Post-transition lease already existed in `before` rather than being newly created by `patch`.
    PreexistingLease {
        /// Unchanged lease ID.
        lease_id: String,
    },
    /// Post-transition lease basis, epoch, round, or holder was inconsistent with `before` and `patch`.
    InconsistentLeaseState(String),
    /// Selector ordinal or consecutive-bot precondition did not match.
    SelectorMismatch(String),
    /// Room state reading failed.
    RoomDecode(String),
    /// Unsupported schema version string.
    UnsupportedSchemaVersion(String),
    /// Unsupported derivation law version string.
    UnsupportedLawVersion(String),
    /// Identifier was empty or exceeded [`MAX_AWARD_IDENTIFIER_LEN`].
    InvalidIdentifier {
        /// Field name.
        field: &'static str,
        /// Detail string.
        detail: String,
    },
    /// Canonical CBOR payload exceeded [`MAX_AWARD_ENVELOPE_BYTES`].
    PayloadTooLarge {
        /// Actual byte count.
        actual: usize,
        /// Maximum allowed byte count.
        limit: usize,
    },
    /// Canonical CBOR encoding failed.
    CanonicalEncoding(String),
    /// Canonical CBOR decoding failed (malformed, trailing, duplicate keys, or non-canonical).
    CanonicalDecoding(String),
    /// Structural shape inside canonical CBOR did not match the pinned schema.
    MalformedCanonicalStructure(String),
    /// Decoded value did not re-encode to identical bytes.
    NonCanonicalRoundTrip,
}

impl fmt::Display for AwardDerivationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorldlineMismatch { expected, actual } => {
                write!(
                    f,
                    "subject worldline mismatch: expected {expected:?}, got {actual:?}"
                )
            }
            Self::BranchMismatch { expected, actual } => {
                write!(
                    f,
                    "subject branch mismatch: expected '{expected}', got '{actual}'"
                )
            }
            Self::WriterMismatch { expected, actual } => {
                write!(
                    f,
                    "subject writer mismatch: expected '{expected}', got '{actual}'"
                )
            }
            Self::RoomMismatch { expected, actual } => {
                write!(f, "room id mismatch: expected '{expected}', got '{actual}'")
            }
            Self::InvalidSourceCoordinate(detail) => {
                write!(f, "invalid award source coordinate: {detail}")
            }
            Self::PatchVerificationFailed(detail) => {
                write!(f, "tick patch verification failed: {detail}")
            }
            Self::NoAppliedResolveBids { entry_count } => write!(
                f,
                "tick receipt contained no applied cmd/chat/resolve_bids rule across {entry_count} entries"
            ),
            Self::AmbiguousAppliedTransition { applied_count } => write!(
                f,
                "ambiguous transition with {applied_count} applied receipt entries"
            ),
            Self::MissingPreTransitionRound => {
                write!(f, "pre-transition state lacked an active bidding round")
            }
            Self::NoLeaseAwarded { round_id } => {
                write!(f, "round '{round_id}' resolved without awarding a lease")
            }
            Self::PreexistingLease { lease_id } => write!(
                f,
                "post-transition lease '{lease_id}' already existed before patch"
            ),
            Self::InconsistentLeaseState(detail) => {
                write!(f, "inconsistent post-transition lease state: {detail}")
            }
            Self::SelectorMismatch(detail) => write!(f, "award selector mismatch: {detail}"),
            Self::RoomDecode(detail) => write!(f, "room state decode failed: {detail}"),
            Self::UnsupportedSchemaVersion(ver) => {
                write!(f, "unsupported award schema version: {ver}")
            }
            Self::UnsupportedLawVersion(ver) => {
                write!(f, "unsupported award derivation law version: {ver}")
            }
            Self::InvalidIdentifier { field, detail } => {
                write!(f, "invalid identifier '{field}': {detail}")
            }
            Self::PayloadTooLarge { actual, limit } => {
                write!(f, "award payload {actual} bytes exceeds {limit}-byte limit")
            }
            Self::CanonicalEncoding(detail) => {
                write!(f, "canonical cbor encoding failed: {detail}")
            }
            Self::CanonicalDecoding(detail) => {
                write!(f, "canonical cbor decoding failed: {detail}")
            }
            Self::MalformedCanonicalStructure(detail) => {
                write!(f, "malformed canonical award structure: {detail}")
            }
            Self::NonCanonicalRoundTrip => {
                write!(
                    f,
                    "decoded award payload did not re-encode to identical canonical bytes"
                )
            }
        }
    }
}

impl std::error::Error for AwardDerivationError {}

pub(super) fn check_ident(field: &'static str, val: &str) -> Result<(), AwardDerivationError> {
    if val.is_empty() || val.len() > MAX_AWARD_IDENTIFIER_LEN {
        return Err(AwardDerivationError::InvalidIdentifier {
            field,
            detail: format!(
                "length {} outside 1..={MAX_AWARD_IDENTIFIER_LEN}",
                val.len()
            ),
        });
    }
    Ok(())
}

/// Computes the canonical `WarpState` root hash via `WorldlineState`.
///
/// # Errors
///
/// Returns [`AwardDerivationError::PatchVerificationFailed`] if `WorldlineState::try_from` fails.
pub fn warp_state_root(state: &WarpState) -> Result<Hash, AwardDerivationError> {
    WorldlineState::try_from(state.clone())
        .map(|wl| wl.state_root())
        .map_err(|e| AwardDerivationError::PatchVerificationFailed(e.to_string()))
}
