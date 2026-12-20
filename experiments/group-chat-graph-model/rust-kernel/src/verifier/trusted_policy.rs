//! Externally supplied verification policy contract (`TrustedVerificationPolicyV1`) and historical anchor types.

#![deny(clippy::arithmetic_side_effects)]

use serde::{Deserialize, Serialize};
use warp_core::Hash;

use crate::award_law::RoundSelectorV1;
use crate::policy::FloorPolicy;
use crate::portable_bundle::BundleContractIdentityV1;

/// Independently captured historical tip commitment for `W_chat`, minted out of band from a
/// chat-only reference run (never from a bundle manifest or presentation courier!).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectHistoricalAnchorV1 {
    /// Provenance label explaining how this anchor was obtained out of band.
    pub anchor_provenance: String,
    /// Expected `W_chat` frontier tick (`16` at Scene 04 Round 3 resolution).
    pub expected_frontier_tick: u64,
    /// Expected `W_chat` tip `state_root` (`[u8; 32]`).
    pub expected_tip_state_root: Hash,
    /// Expected `W_chat` tip `commit_hash` (`[u8; 32]`).
    pub expected_tip_commit_hash: Hash,
}

/// Externally supplied verification policy (`trusted/run-policy.cbor`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedVerificationPolicyV1 {
    /// Policy schema version (`"desk.exp.verification_policy/v1"`).
    pub schema_version: String,
    /// Pinned Echo revision (`"845b53191fa487233b6e99f51af0c02551cdb06b"`).
    pub expected_echo_revision: String,
    /// Expected room ID (`"synth-lab-123"`).
    pub expected_room_id: String,
    /// Expected subject branch (`"w0"`).
    pub expected_subject_branch: String,
    /// Expected director branch (`"w_director"`).
    pub expected_director_branch: String,
    /// Expected show revision (`"the-message-that-never-appeared@m1"`).
    pub expected_show_revision: String,
    /// Expected Scene 04 cue ID (`"scene-04-arbitration-focus"`).
    pub expected_cue_id: String,
    /// Expected focus due timestamp (`23_600` ms).
    pub expected_due_time_ms: u64,
    /// Pinned `W_chat` contract package identity.
    pub expected_chat_package: BundleContractIdentityV1,
    /// Pinned `W_director` contract package identity.
    pub expected_director_package: BundleContractIdentityV1,
    /// Trusted `W_chat` genesis `state_root` computed from canonical seeds & floor policy.
    pub expected_chat_genesis_root: Hash,
    /// Trusted `W_director` genesis `state_root` computed from canonical cue config.
    pub expected_director_genesis_root: Hash,
    /// Pinned `FloorPolicy` governing `W_chat` arbitration thresholds and recency penalties (`R-2`, `R-6`).
    pub expected_floor_policy: FloorPolicy,
    /// Role-based round selector (`ordinal = 3, expected_consecutive_bots_before = 1`).
    pub selector: RoundSelectorV1,
    /// Optional out-of-band historical tip anchor for `W_chat` (`None` -> `INCOMPLETE` at Check 6).
    pub expected_subject_tip_anchor: Option<SubjectHistoricalAnchorV1>,
}

/// Policy anchor mode when minting an out-of-band [`TrustedVerificationPolicyV1`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorPolicy {
    /// Include an independent chat-only reference historical tip anchor (`Check 6` -> `VERIFIED`).
    Anchored,
    /// Omit the historical tip anchor (`Check 6` -> `INCOMPLETE` control).
    Unanchored,
}

/// Prerequisite arrival order on `W_director` when building an honest Scene 04 bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrerequisiteOrder {
    /// `cmd/director/observe_award` arrives before `cmd/director/advance_time(23_600)`.
    EvidenceFirst,
    /// `cmd/director/advance_time(23_600)` arrives before `cmd/director/observe_award`.
    DueTimeFirst,
}
