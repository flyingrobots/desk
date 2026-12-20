//! Externally supplied verification policy contract (`TrustedVerificationPolicyV1`) and historical anchor types.

#![deny(clippy::arithmetic_side_effects)]

use serde::{Deserialize, Serialize};
use warp_core::Hash;

use crate::award_law::RoundSelectorV1;
use crate::policy::FloorPolicy;
use crate::portable_bundle::BundleContractIdentityV1;

/// Epistemological origin of a worldline tip anchor (`INV-25`, §5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorOriginKind {
    /// Minted by deterministically regenerating the reference fixture (`mint-policy` default; establishes fixture conformance).
    #[default]
    RegeneratedReferenceFixture,
    /// Supplied from an independently recorded out-of-band historical commitment (establishes authenticated historical performance).
    ExternalHistoricalCommitment,
}

/// Independently captured historical tip commitment for a worldline (`W_chat` or `W_director`),
/// minted out of band from a clean reference run or supplied from an external historical commitment (never from a bundle manifest or courier!).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectHistoricalAnchorV1 {
    /// Provenance label explaining how this anchor was obtained out of band.
    pub anchor_provenance: String,
    /// Epistemological origin (`regenerated_reference_fixture` vs `external_historical_commitment`).
    #[serde(default)]
    pub anchor_origin: AnchorOriginKind,
    /// Expected worldline frontier tick (`16` on `W_chat`, `2` on canonical Scene 04 `W_director`).
    pub expected_frontier_tick: u64,
    /// Expected worldline tip `state_root` (`[u8; 32]`).
    pub expected_tip_state_root: Hash,
    /// Expected worldline tip `commit_hash` (`[u8; 32]`).
    pub expected_tip_commit_hash: Hash,
}

/// Alias used when referencing either `W_chat` or `W_director` tip anchors (`P07`).
pub type WorldlineHistoricalAnchorV1 = SubjectHistoricalAnchorV1;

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
    /// Optional out-of-band historical tip anchor for `W_chat` (`None` -> `INCOMPLETE` for authenticated historical performance).
    pub expected_subject_tip_anchor: Option<SubjectHistoricalAnchorV1>,
    /// Optional out-of-band historical tip anchor for `W_director` (`P07`: both chat and director anchors required to claim authenticated historical performance!).
    #[serde(default)]
    pub expected_director_tip_anchor: Option<WorldlineHistoricalAnchorV1>,
}

/// Prerequisite arrival order on `W_director` when building an honest Scene 04 bundle or minting its reference policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrerequisiteOrder {
    /// `cmd/director/observe_award` arrives before `cmd/director/advance_time(23_600)`.
    EvidenceFirst,
    /// `cmd/director/advance_time(23_600)` arrives before `cmd/director/observe_award`.
    DueTimeFirst,
}

/// Policy anchor mode when minting an out-of-band [`TrustedVerificationPolicyV1`] (`P07`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorPolicy {
    /// Independent out-of-band tip anchors covering BOTH `W_chat` and `W_director` (`EvidenceFirst` canonical performance).
    Anchored,
    /// Independent out-of-band tip anchors covering BOTH `W_chat` and `W_director` for the specified [`PrerequisiteOrder`].
    AnchoredWithOrder(PrerequisiteOrder),
    /// Independent out-of-band tip anchor for `W_chat` only (`expected_director_tip_anchor = None` -> `INCOMPLETE` for full historical performance, preserving `"subject_anchored_causal_focus"`).
    SubjectOnly,
    /// Omit both historical tip anchors (`INCOMPLETE` for historical performance, preserving `"unanchored_causal_protocol"`).
    Unanchored,
}
