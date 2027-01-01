//! Canonical manifest, WAL frame/commit, and acknowledgment boundary structures for `PresentationEvidenceBundleV1`.

#![deny(clippy::arithmetic_side_effects)]

use serde::{Deserialize, Serialize};
use warp_core::Hash;

use crate::bootstrap::ParticipantSeed;
use crate::director::DirectorConfigV1;
use crate::policy::FloorPolicy;

/// Installed contract package identity recorded in the bundle manifest (carries zero authority).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleContractIdentityV1 {
    /// Package name (`"desk-exp-group-chat"` or `"desk-exp-presentation-director"`).
    pub package_name: String,
    /// Package version (`"0.1.0"`).
    pub package_version: String,
    /// 64-char schema SHA-256 hex.
    pub schema_sha256_hex: String,
    /// 64-char artifact hash hex.
    pub artifact_hash_hex: String,
    /// 64-char installed `package_id` hex.
    pub package_id_hex: String,
}

/// Worldline genesis & tip summary recorded in the bundle manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleWorldlineManifestV1 {
    /// Human-readable branch name (`"w0"` or `"w_director"`).
    pub branch_name: String,
    /// 32-byte `WorldlineId`.
    pub worldline_id: [u8; 32],
    /// 32-byte `WarpId`.
    pub warp_id: [u8; 32],
    /// 32-byte genesis `state_root`.
    pub genesis_state_root: Hash,
    /// Committed frontier tick (`WorldlineTick` raw `u64`).
    pub tip_frontier_tick: u64,
    /// 32-byte tip `state_root`.
    pub tip_state_root: Hash,
    /// 32-byte tip `commit_hash` (`[0; 32]` at genesis `frontier_tick == 0`).
    pub tip_commit_hash: Hash,
}

/// Explicit host WAL acknowledgment boundary exported separately from `wal_commits` (`A.1.6` Amendment 3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcknowledgmentBoundaryV1 {
    /// Backing WAL store kind (`"in_memory"`).
    pub wal_store_kind: String,
    /// Whether OS filesystem `fsync` durability is claimed (`false` for `InMemoryWalStore`).
    pub strict_filesystem_sync_claimed: bool,
    /// Ordered 32-byte `submission_id`s acknowledged by `submit_intent_with_runtime_wal_ack`.
    pub acknowledged_submission_ids: Vec<Hash>,
    /// Ordered 176-byte canonical `CausalTickReceiptRef`s acknowledged on completed `tick_once` passes.
    pub acknowledged_receipt_refs: Vec<Vec<u8>>,
    /// Ordered 32-byte `commit_digest`s acknowledged at the quiescent export boundary.
    pub acknowledged_commit_digests: Vec<Hash>,
}

/// Verbatim serialized `WalFrame` preserving original header/frame checksums (`A.1.6`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableWalFrameV1 {
    /// WAL version.
    pub wal_version: u16,
    /// Writer epoch 32-byte hash.
    pub writer_epoch: Hash,
    /// Segment ID.
    pub segment_id: u64,
    /// 1-based monotonic LSN.
    pub lsn: u64,
    /// Transaction ID 32-byte hash.
    pub transaction_id: Hash,
    /// 0-based frame index inside transaction.
    pub transaction_local_index: u32,
    /// Stable numeric `WalRecordKind` code (`1..=34`).
    pub header_record_kind_code: u8,
    /// Header payload byte length.
    pub payload_len: u64,
    /// Header 32-byte payload digest.
    pub payload_digest: Hash,
    /// Payload codec ID 32-byte hash.
    pub payload_codec_id: Hash,
    /// Payload schema ID 32-byte hash.
    pub payload_schema_id: Hash,
    /// Header payload schema version.
    pub header_payload_schema_version: u16,
    /// Canonical encoding version.
    pub canonical_encoding_version: u16,
    /// Digest domain 32-byte hash.
    pub digest_domain: Hash,
    /// Compression kind numeric code (`0` = `None`).
    pub compression_kind_code: u8,
    /// Redaction posture numeric code (`1..=5`).
    pub redaction_posture_code: u8,
    /// Previous frame 32-byte digest.
    pub previous_frame_digest: Hash,
    /// Original producer `header_checksum` (verified, never silently recomputed!).
    pub header_checksum: u32,
    /// Payload `WalRecordKind` code (`1..=34`).
    pub payload_record_kind_code: u8,
    /// Payload schema version.
    pub payload_schema_version: u16,
    /// Canonical payload bytes.
    pub payload_canonical_bytes: Vec<u8>,
    /// Original producer `frame_checksum` (verified, never silently recomputed!).
    pub frame_checksum: u32,
}

/// Verbatim serialized `WalTransactionCommit` preserving original `commit_digest` and `durability_mode`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableWalCommitV1 {
    /// Writer epoch 32-byte hash.
    pub writer_epoch: Hash,
    /// Transaction ID 32-byte hash.
    pub transaction_id: Hash,
    /// Stable numeric `WalTransactionKind` code (`1..=12`).
    pub transaction_kind_code: u8,
    /// First LSN in transaction.
    pub first_lsn: u64,
    /// Last LSN in transaction.
    pub last_lsn: u64,
    /// Frame count in transaction.
    pub record_count: u64,
    /// 32-byte Merkle/chain root over transaction frame digests.
    pub records_root: Hash,
    /// 32-byte root over affected frontiers.
    pub affected_frontiers_root: Hash,
    /// 32-byte digest of previous committed transaction.
    pub previous_committed_transaction_digest: Hash,
    /// Numeric `WalDurabilityMode` code (`1..=5`).
    pub durability_mode_code: u8,
    /// Commit schema version.
    pub schema_version: u16,
    /// Original producer `commit_digest` (verified against `expected_digest()`!).
    pub commit_digest: Hash,
}

/// Optional separable bridge diagnostics section (verifier must succeed identically when deleted!).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeDiagnosticsSectionV1 {
    /// Human-readable bridge note or delivery log summary.
    pub delivery_summary: String,
    /// Number of courier deliveries recorded by the UI session.
    pub delivery_attempt_count: u32,
}

/// Canonical portable evidence bundle (`desk.exp.presentation_bundle/v1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresentationEvidenceBundleV1 {
    /// Schema version (`"desk.exp.presentation_bundle/v1"`).
    pub schema_version: String,
    /// Pinned Echo commit hash (`"845b53191fa487233b6e99f51af0c02551cdb06b"`).
    pub echo_revision: String,
    /// Room ID (`"synth-lab-123"`).
    pub room_id: String,
    /// Room title (`"Synth Lab Group Chat"`).
    pub room_title: String,
    /// Deterministic participant seeds for genesis replay base construction.
    pub participant_seeds: Vec<ParticipantSeed>,
    /// Deterministic floor policy for genesis replay base construction.
    pub floor_policy: FloorPolicy,
    /// Deterministic `W_director` genesis configuration.
    pub director_config: DirectorConfigV1,
    /// Installed `W_chat` contract identity.
    pub chat_package: BundleContractIdentityV1,
    /// Installed `W_director` contract identity.
    pub director_package: BundleContractIdentityV1,
    /// `W_chat` genesis and tip summary.
    pub chat_worldline: BundleWorldlineManifestV1,
    /// `W_director` genesis and tip summary.
    pub director_worldline: BundleWorldlineManifestV1,
    /// Verbatim WAL frames in LSN order.
    pub wal_frames: Vec<PortableWalFrameV1>,
    /// Verbatim WAL transaction commit markers in commit order.
    pub wal_commits: Vec<PortableWalCommitV1>,
    /// Explicit host acknowledgment boundary (`A.1.6` Property 2).
    pub acknowledgment_boundary: AcknowledgmentBoundaryV1,
    /// Optional bridge diagnostics (can be stripped via [`Self::without_bridge_diagnostics`]).
    pub optional_bridge_diagnostics: Option<BridgeDiagnosticsSectionV1>,
}
