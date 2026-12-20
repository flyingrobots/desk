//! Portable canonical CBOR evidence bundle (`desk.exp.presentation_bundle/v1`) and 4-property
//! cross-instance read-only WAL recovery (`flyingrobots/desk#132`, Gate A.1 `A.1.6`).
//!
//! Separately evaluates and reports four distinct portability properties across process / WASM
//! instance boundaries:
//! 1. **WAL structural validity** (`recover_from_frames_and_commits`, frame/header checksums, LSN continuity, commit digest chain, tail posture).
//! 2. **Acknowledgment coverage** (explicitly distinguishing `RecoveryTailPosture::Clean` — absence of trailing uncommitted frames — from host WAL ACK coverage and `WalDurabilityMode`).
//! 3. **Semantic evidence recovery** (reconstructing original witnessed envelopes, submission attribution, receipt correlations, provenance commits, `CausalTickReceiptRef` parents, and `derive_floor_award` in a fresh host directly from exported WAL records with zero rule re-execution).
//! 4. **Resumable writer recovery posture** (explicitly reported as out-of-scope for the read-only verifier, documenting crate-private `WorldlineRuntime::attest_complete_witnessed_submissions` and `TrustedRuntimeWal::last_synced_commit_digest`).

#![deny(clippy::arithmetic_side_effects)]

use std::collections::{BTreeMap, BTreeSet};

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use serde::{Deserialize, Serialize};
use warp_core::{
    CAUSAL_TICK_RECEIPT_REF_LEN, CausalReceiptHistoryCompleteness, CausalReceiptHistoryDirection,
    CausalReceiptHistoryEntry, CausalReceiptHistoryRequest, CausalTickReceiptRef, Hash, InboxPolicy,
    IngressCausalParent, IngressEnvelope, IngressPayload, IngressSubmissionGeneration,
    InstalledInvocationEvidence, IntentSubmissionRecord, PlaybackMode, ProvenanceEntry,
    ProvenanceStore, ReceiptCorrelationPersistenceRecord, TickCommitStatus, TickReceiptDisposition,
    TrustedRuntimeHost, WarpTickPatchV1, WitnessedSubmissionPersistenceRecord,
    WitnessedSubmissionPersistenceSnapshot, WorldlineId, WorldlineRuntime, WorldlineState,
    WorldlineTick, WriterHead, WriterHeadKey,
    causal_wal::{
        Lsn, PayloadCodecId, PayloadSchemaId, RecoveryAccessMode, RecoveryTailPosture,
        TickReceiptRecord, TransactionLocalIndex, WalCompressionKind, WalDurabilityMode, WalFrame,
        WalFrameHeader, WalFrameTrailer, WalReceiptCorrelationRecord, WalRecordKind,
        WalRecordPayload, WalRedactionPosture, WalRuntimeStateDeltaRecord, WalSegmentId,
        WalSubmissionEnvelopeRecord, WalTransactionCommit, WalTransactionId, WalTransactionKind,
        WriterEpochId, recover_from_frames_and_commits, recover_receipt_index,
        recover_submission_index,
    },
    make_head_id,
};

use crate::award_law::{
    AppliedAwardTransition, CONTRACT_CMD_RESOLVE_BIDS, derive_floor_award, warp_state_root,
};
use crate::bootstrap::{ParticipantSeed, bootstrap_room_engine, default_room_participants};
use crate::cbor_atoms::BidSlotState;
use crate::director::{
    DirectorConfigV1, DirectorSnapshotV1, FocusLeaseV1, OP_DIRECTOR_OBSERVE_AWARD,
    ObservedFloorAwardV1, build_director_genesis_store, director_root_node_id,
};
use crate::ids::{U64Str, hex32};
use crate::policy::FloorPolicy;
use crate::room_view::RoomSnapshot;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};
use crate::trusted_causal::{ProjectedCausalHistoryEntryV1, RoundBidScoreSummaryV1};
use crate::trusted_host::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX, DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX, TrustedGateA1Host,
    build_fresh_host_engine, chat_contract_package, director_contract_package,
};

/// Canonical schema identifier for [`PresentationEvidenceBundleV1`].
pub const PRESENTATION_BUNDLE_SCHEMA_V1: &str = "desk.exp.presentation_bundle/v1";
/// Canonical default `session_id` shared across `echo-presentation-verify`, bundle export, and `README.md` (`R-11`).
pub const DEFAULT_VERIFY_SESSION_ID: &str = "a1-7-browser-dual-order";
/// Pinned `flyingrobots/echo` commit hash expected by Milestone 1 bundles.
pub const PINNED_ECHO_REVISION_HEX: &str = "845b53191fa487233b6e99f51af0c02551cdb06b";
/// Hard upper bound (`4 MiB`) enforced before decoding any untrusted bundle byte slice.
pub const MAX_PRESENTATION_BUNDLE_BYTES: usize = 4 * 1024 * 1024;
/// Hard upper bound on `wal_frames` count in one bundle.
pub const MAX_BUNDLE_WAL_FRAMES: usize = 4096;
/// Hard upper bound on `wal_commits` count in one bundle.
pub const MAX_BUNDLE_WAL_COMMITS: usize = 2048;

/// Typed fail-closed errors returned when encoding, decoding, or recovering a [`PresentationEvidenceBundleV1`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortableBundleError {
    /// Input byte slice exceeded [`MAX_PRESENTATION_BUNDLE_BYTES`].
    BundleTooLarge {
        /// Observed byte count.
        actual: usize,
        /// Allowed byte ceiling.
        limit: usize,
    },
    /// A vector inside the bundle exceeded its fixed element cap.
    CollectionExceedsCap {
        /// Field name.
        field: &'static str,
        /// Observed count.
        actual: usize,
        /// Allowed count ceiling.
        limit: usize,
    },
    /// Canonical CBOR decoding, non-canonical encoding, or missing/extra map field.
    CanonicalCodec(String),
    /// Unsupported `schema_version` or `echo_revision`.
    UnsupportedSchemaVersion(String),
    /// Runtime WAL was unavailable or non-quiescent at export time.
    ExportPreconditionFailed(String),
    /// Property 1 failure: `recover_from_frames_and_commits`, frame checksum, LSN continuity, commit chain, or non-clean tail failed.
    WalStructuralInvalid(String),
    /// Property 2 failure: `WalTransactionCommit` lacked host acknowledgment coverage (`RecoveryTailPosture::Clean` alone is insufficient!).
    UnacknowledgedCommitMarker {
        /// 0-based commit index in `wal_commits`.
        commit_index: usize,
        /// Unacknowledged `commit_digest` in 64-char hex.
        commit_digest_hex: String,
    },
    /// Property 2 failure: accepted submission or receipt was outside the acknowledged boundary.
    UnacknowledgedSubmissionOrReceipt(String),
    /// Property 3 failure: original WAL frames lacked witnessed envelopes or state deltas, or fresh-host causal restoration failed.
    SemanticRecoveryFailed(String),
}

impl core::fmt::Display for PortableBundleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::BundleTooLarge { actual, limit } => {
                write!(f, "bundle size {actual} bytes exceeds {limit}-byte limit")
            }
            Self::CollectionExceedsCap {
                field,
                actual,
                limit,
            } => write!(f, "bundle collection '{field}' length {actual} exceeds {limit}"),
            Self::CanonicalCodec(detail) => {
                write!(f, "canonical cbor bundle codec failure: {detail}")
            }
            Self::UnsupportedSchemaVersion(ver) => {
                write!(f, "unsupported presentation bundle schema or echo revision: {ver}")
            }
            Self::ExportPreconditionFailed(detail) => {
                write!(f, "bundle export precondition failed: {detail}")
            }
            Self::WalStructuralInvalid(detail) => {
                write!(f, "wal structural validation failed: {detail}")
            }
            Self::UnacknowledgedCommitMarker {
                commit_index,
                commit_digest_hex,
            } => write!(
                f,
                "unacknowledged wal commit marker #{commit_index} ({commit_digest_hex})"
            ),
            Self::UnacknowledgedSubmissionOrReceipt(detail) => {
                write!(f, "unacknowledged submission or receipt: {detail}")
            }
            Self::SemanticRecoveryFailed(detail) => {
                write!(f, "semantic wal recovery failed: {detail}")
            }
        }
    }
}

impl std::error::Error for PortableBundleError {}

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

/// Property 1 report: WAL structural validity (`recover_from_frames_and_commits`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalStructuralValidityReportV1 {
    /// True iff all frame checksums, LSN continuity, commit digests, commit chain, and clean tail passed.
    pub valid: bool,
    /// Total validated `WalFrame`s.
    pub frame_count: usize,
    /// Total validated `WalTransactionCommit`s.
    pub committed_transaction_count: usize,
    /// Last committed LSN (`0` if empty).
    pub last_committed_lsn: U64Str,
    /// Observed `RecoveryTailPosture` (`"Clean"`).
    pub tail_posture: String,
}

/// Property 2 report: Acknowledgment coverage (kept explicitly separate from `RecoveryTailPosture::Clean`!).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcknowledgmentCoverageReportV1 {
    /// True iff every `WalTransactionCommit`, accepted submission, and decided receipt is covered by host WAL ACKs.
    pub all_commits_acknowledged: bool,
    /// Always `true`: documents that `RecoveryTailPosture::Clean` only proves absence of uncommitted tail frames.
    pub tail_posture_alone_insufficient: bool,
    /// Backing WAL store kind (`"in_memory"`).
    pub wal_store_kind: String,
    /// Observed `WalDurabilityMode`s on commits (`["Buffered"]` for `InMemoryWalStore`).
    pub observed_durability_modes: Vec<String>,
    /// False for `InMemoryWalStore` (proves ACK ordering, not OS `fsync` disk persistence).
    pub strict_filesystem_sync_claimed: bool,
    /// Count of acknowledged commits verified against `wal_commits`.
    pub acknowledged_commit_count: usize,
    /// Count of acknowledged submissions verified against `RecoveredSubmissionIndex`.
    pub acknowledged_submission_count: usize,
    /// Count of acknowledged receipts verified against `RecoveredReceiptIndex`.
    pub acknowledged_receipt_count: usize,
    /// Documented private host sync watermark field in `warp-core` `845b531`.
    pub private_sync_watermark_seam: String,
}

/// Cross-worldline causal focus chain reconstructed from original WAL records (`R-8`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveredCausalFocusChainV1 {
    /// Committed `FocusLeaseV1` read from `W_director` when present.
    pub focus: Option<FocusLeaseV1>,
    /// Committed `ObservedFloorAwardV1` read from `W_director` when present.
    pub observed_award: Option<ObservedFloorAwardV1>,
    /// Consumer entry in `W_director`'s `causal_receipt_history` when present.
    pub director_consumer_entry: Option<ProjectedCausalHistoryEntryV1>,
    /// Cited 176-byte `CausalTickReceiptRef` in 352-char hex when present.
    pub cited_chat_parent_ref_hex: Option<String>,
    /// Matching producer entry in `W_chat`'s `causal_receipt_history` when present.
    pub chat_producer_entry: Option<ProjectedCausalHistoryEntryV1>,
    /// `FloorAwardV1` re-derived directly from `W_chat`'s pre/post states, receipt, and patch.
    pub rederived_chat_award: Option<crate::award_law::FloorAwardV1>,
    /// 1-based ordinal of `cmd/chat/resolve_bids` commits up to the cited `W_chat` tick.
    pub resolved_bid_round_ordinal: Option<u32>,
    /// `consecutive_bots` before the cited `W_chat` round resolved.
    pub consecutive_bots_before: Option<u32>,
    /// Per-agent bid score breakdown read from `W_chat`'s pre-transition room state.
    pub round_bid_scores: Vec<RoundBidScoreSummaryV1>,
    /// Completeness status (`"Established"`).
    pub history_completeness: String,
    /// True iff WAL restoration succeeded in a fresh host.
    pub in_memory_wal_fresh_restore_verified: bool,
    /// True iff `focus` and `observed_award` match `rederived_chat_award` field-for-field (`R-8`).
    pub semantic_award_matches_rederived_parent: bool,
}

/// Property 3 report: Cross-instance semantic evidence recovery directly from WAL frames (zero rule re-execution).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticEvidenceRecoveryReportV1 {
    /// True iff witnessed envelopes, attribution, correlations, provenance, `CausalTickReceiptRef` parents, and `derive_floor_award` all recovered and verified in a fresh host.
    pub recovered_from_original_wal: bool,
    /// Always `false`: recovery applied retained WAL patches without running scheduler ticks or rewrite rules!
    pub simulation_rules_reexecuted: bool,
    /// Count of witnessed `IngressEnvelope`s decoded from `SubmissionEnvelopeRetained` frames.
    pub recovered_submission_envelope_count: usize,
    /// Count of replayable `ProvenanceEntry`s decoded from `RuntimeStateDeltaRecorded` frames.
    pub recovered_provenance_entry_count: usize,
    /// Count of `ReceiptCorrelationPersistenceRecord`s reconstructed from `TickReceiptRecorded` + `ReceiptCorrelationRecorded` frames.
    pub recovered_receipt_correlation_count: usize,
    /// Reconstructed `W_chat` frontier tick (`16`).
    pub recovered_chat_frontier_tick: U64Str,
    /// Reconstructed `W_chat` tip `state_root` in 64-char hex.
    pub recovered_chat_state_root_hex: String,
    /// Reconstructed `W_director` frontier tick (`2`).
    pub recovered_director_frontier_tick: U64Str,
    /// Reconstructed `W_director` tip `state_root` in 64-char hex.
    pub recovered_director_state_root_hex: String,
    /// `CausalReceiptHistoryCompleteness` observed on both worlds (`"Established"`).
    pub causal_history_completeness: String,
    /// Reconstructed cross-worldline causal chain recovered in the fresh instance.
    pub recovered_causal_chain: RecoveredCausalFocusChainV1,
}

/// Property 4 report: Resumable writer recovery posture (explicitly separated from read-only verification).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumableWriterPostureReportV1 {
    /// Explicit scope status (`"out_of_scope_read_only_verifier"`).
    pub posture: String,
    /// Count of worldlines in `restored_host.runtime().admission_coverage_unestablished()` (`2`).
    pub unestablished_writer_worldline_count: usize,
    /// Exact crate-private `warp-core` `845b531` symbols that gate writer resumption outside `enable_runtime_wal`.
    pub crate_private_seams: Vec<String>,
}

/// Complete 4-property cross-instance portability report (`A.1.6` Amendment 3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FourPropertyPortabilityReportV1 {
    /// Canonical BLAKE3 digest of the verified bundle bytes in 64-char hex.
    pub bundle_digest_hex: String,
    /// Byte length of the canonical CBOR bundle.
    pub bundle_byte_len: usize,
    /// Whether `optional_bridge_diagnostics` was present on the input bundle.
    pub bridge_diagnostics_present: bool,
    /// Property 1: WAL structural validity.
    pub wal_structural_validity: WalStructuralValidityReportV1,
    /// Property 2: Acknowledgment coverage.
    pub acknowledgment_coverage: AcknowledgmentCoverageReportV1,
    /// Property 3: Original-WAL semantic evidence recovery.
    pub semantic_evidence_recovery: SemanticEvidenceRecoveryReportV1,
    /// Property 4: Resumable writer recovery posture.
    pub resumable_writer_recovery: ResumableWriterPostureReportV1,
}

fn record_kind_to_code(k: WalRecordKind) -> u8 {
    k.stable_code()
}

fn record_kind_from_code(code: u8) -> Result<WalRecordKind, PortableBundleError> {
    match code {
        1 => Ok(WalRecordKind::SubmissionAcceptedRecorded),
        2 => Ok(WalRecordKind::SubmissionAcceptanceEvidenceRecorded),
        3 => Ok(WalRecordKind::RuntimeLawWitnessRecorded),
        4 => Ok(WalRecordKind::RuntimeAdmissionTicketIssued),
        5 => Ok(WalRecordKind::TicketedRuntimeIngressRecorded),
        6 => Ok(WalRecordKind::TickReceiptRecorded),
        7 => Ok(WalRecordKind::RuntimeStateDeltaRecorded),
        8 => Ok(WalRecordKind::ReceiptCorrelationRecorded),
        9 => Ok(WalRecordKind::ReadingEnvelopeRetained),
        10 => Ok(WalRecordKind::RetainedMaterialRefRecorded),
        11 => Ok(WalRecordKind::SchedulerFaultQuarantined),
        12 => Ok(WalRecordKind::TrustedRuntimeControlRecorded),
        13 => Ok(WalRecordKind::CheckpointPublicationRecorded),
        14 => Ok(WalRecordKind::MaterializationIntentRecorded),
        15 => Ok(WalRecordKind::MaterializationEffectObserved),
        16 => Ok(WalRecordKind::RecoveryPostureRecorded),
        17 => Ok(WalRecordKind::TopologyStrandForkRecorded),
        18 => Ok(WalRecordKind::TopologyStrandDropRecorded),
        19 => Ok(WalRecordKind::TopologyBraidEventRecorded),
        20 => Ok(WalRecordKind::TopologyBraidShellRetained),
        21 => Ok(WalRecordKind::TopologySuffixImportRecorded),
        22 => Ok(WalRecordKind::SubmissionEnvelopeRetained),
        23 => Ok(WalRecordKind::CausalAnchorFactRecorded),
        24 => Ok(WalRecordKind::CausalAnchorAdmissionReceiptRecorded),
        25 => Ok(WalRecordKind::ExecutableOperationPackageInstalled),
        26 => Ok(WalRecordKind::ExecutableOperationExecutionRecorded),
        27 => Ok(WalRecordKind::ExecutableOperationStateDeltaRecorded),
        28 => Ok(WalRecordKind::ExecutableOperationActionOutcomeRecorded),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unsupported WalRecordKind code {code}"
        ))),
    }
}

fn tx_kind_to_code(k: WalTransactionKind) -> u8 {
    k.stable_code()
}

fn tx_kind_from_code(code: u8) -> Result<WalTransactionKind, PortableBundleError> {
    match code {
        1 => Ok(WalTransactionKind::SubmissionIntake),
        2 => Ok(WalTransactionKind::SchedulerTick),
        3 => Ok(WalTransactionKind::RuntimePosture),
        4 => Ok(WalTransactionKind::Checkpoint),
        5 => Ok(WalTransactionKind::MaterializationOutbox),
        6 => Ok(WalTransactionKind::TopologyIntent),
        7 => Ok(WalTransactionKind::CausalAnchorAdmission),
        8 => Ok(WalTransactionKind::ExecutableOperationInstallation),
        9 => Ok(WalTransactionKind::ExecutableOperationTick),
        10 => Ok(WalTransactionKind::ExternalActionRequest),
        11 => Ok(WalTransactionKind::ExternalActionClaim),
        12 => Ok(WalTransactionKind::ExternalActionSettlement),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unsupported WalTransactionKind code {code}"
        ))),
    }
}

fn durability_to_code(d: WalDurabilityMode) -> u8 {
    match d {
        WalDurabilityMode::StrictFilesystem => 1,
        WalDurabilityMode::StrictObjectStore => 2,
        WalDurabilityMode::Buffered => 3,
        WalDurabilityMode::ReadOnlyRecovery => 4,
        WalDurabilityMode::Disabled => 5,
    }
}

fn durability_from_code(code: u8) -> Result<WalDurabilityMode, PortableBundleError> {
    match code {
        1 => Ok(WalDurabilityMode::StrictFilesystem),
        2 => Ok(WalDurabilityMode::StrictObjectStore),
        3 => Ok(WalDurabilityMode::Buffered),
        4 => Ok(WalDurabilityMode::ReadOnlyRecovery),
        5 => Ok(WalDurabilityMode::Disabled),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unknown WalDurabilityMode code {code}"
        ))),
    }
}

fn compression_to_code(c: WalCompressionKind) -> u8 {
    match c {
        WalCompressionKind::None => 0,
    }
}

fn compression_from_code(code: u8) -> Result<WalCompressionKind, PortableBundleError> {
    match code {
        0 => Ok(WalCompressionKind::None),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unknown WalCompressionKind code {code}"
        ))),
    }
}

fn redaction_to_code(r: WalRedactionPosture) -> u8 {
    match r {
        WalRedactionPosture::Present => 1,
        WalRedactionPosture::DigestOnly => 2,
        WalRedactionPosture::RetainedRef => 3,
        WalRedactionPosture::Encrypted => 4,
        WalRedactionPosture::RedactedByPolicy => 5,
    }
}

fn redaction_from_code(code: u8) -> Result<WalRedactionPosture, PortableBundleError> {
    match code {
        1 => Ok(WalRedactionPosture::Present),
        2 => Ok(WalRedactionPosture::DigestOnly),
        3 => Ok(WalRedactionPosture::RetainedRef),
        4 => Ok(WalRedactionPosture::Encrypted),
        5 => Ok(WalRedactionPosture::RedactedByPolicy),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unknown WalRedactionPosture code {code}"
        ))),
    }
}

impl PortableWalFrameV1 {
    #[must_use]
    pub(crate) fn from_wal_frame(f: &WalFrame) -> Self {
        Self {
            wal_version: f.header.wal_version,
            writer_epoch: f.header.writer_epoch.as_hash(),
            segment_id: f.header.segment_id.as_u64(),
            lsn: f.header.lsn.as_u64(),
            transaction_id: f.header.transaction_id.as_hash(),
            transaction_local_index: f.header.transaction_local_index.as_u32(),
            header_record_kind_code: record_kind_to_code(f.header.record_kind),
            payload_len: f.header.payload_len,
            payload_digest: f.header.payload_digest,
            payload_codec_id: f.header.payload_codec_id.as_hash(),
            payload_schema_id: f.header.payload_schema_id.as_hash(),
            header_payload_schema_version: f.header.payload_schema_version,
            canonical_encoding_version: f.header.canonical_encoding_version,
            digest_domain: f.header.digest_domain,
            compression_kind_code: compression_to_code(f.header.compression_kind),
            redaction_posture_code: redaction_to_code(f.header.encryption_or_redaction_posture),
            previous_frame_digest: f.header.previous_frame_digest,
            header_checksum: f.header.header_checksum,
            payload_record_kind_code: record_kind_to_code(f.payload.kind),
            payload_schema_version: f.payload.schema_version,
            payload_canonical_bytes: f.payload.canonical_bytes.clone(),
            frame_checksum: f.trailer.frame_checksum,
        }
    }

    pub(crate) fn to_wal_frame(&self) -> Result<WalFrame, PortableBundleError> {
        // Construct `WalFrame { header, payload, trailer }` directly (NOT `WalFrame::new`)
        // so `frame.validate_integrity()` verifies the ORIGINAL producer checksums!
        Ok(WalFrame {
            header: WalFrameHeader {
                wal_version: self.wal_version,
                writer_epoch: WriterEpochId::from_hash(self.writer_epoch),
                segment_id: WalSegmentId::from_raw(self.segment_id),
                lsn: Lsn::from_raw(self.lsn),
                transaction_id: WalTransactionId::from_hash(self.transaction_id),
                transaction_local_index: TransactionLocalIndex::from_raw(
                    self.transaction_local_index,
                ),
                record_kind: record_kind_from_code(self.header_record_kind_code)?,
                payload_len: self.payload_len,
                payload_digest: self.payload_digest,
                payload_codec_id: PayloadCodecId::from_hash(self.payload_codec_id),
                payload_schema_id: PayloadSchemaId::from_hash(self.payload_schema_id),
                payload_schema_version: self.header_payload_schema_version,
                canonical_encoding_version: self.canonical_encoding_version,
                digest_domain: self.digest_domain,
                compression_kind: compression_from_code(self.compression_kind_code)?,
                encryption_or_redaction_posture: redaction_from_code(self.redaction_posture_code)?,
                previous_frame_digest: self.previous_frame_digest,
                header_checksum: self.header_checksum,
            },
            payload: WalRecordPayload {
                kind: record_kind_from_code(self.payload_record_kind_code)?,
                schema_version: self.payload_schema_version,
                canonical_bytes: self.payload_canonical_bytes.clone(),
            },
            trailer: WalFrameTrailer {
                frame_checksum: self.frame_checksum,
            },
        })
    }
}

impl PortableWalCommitV1 {
    #[must_use]
    pub(crate) fn from_wal_commit(c: &WalTransactionCommit) -> Self {
        Self {
            writer_epoch: c.writer_epoch.as_hash(),
            transaction_id: c.transaction_id.as_hash(),
            transaction_kind_code: tx_kind_to_code(c.transaction_kind),
            first_lsn: c.first_lsn.as_u64(),
            last_lsn: c.last_lsn.as_u64(),
            record_count: c.record_count,
            records_root: c.records_root,
            affected_frontiers_root: c.affected_frontiers_root,
            previous_committed_transaction_digest: c.previous_committed_transaction_digest,
            durability_mode_code: durability_to_code(c.durability_mode),
            schema_version: c.schema_version,
            commit_digest: c.commit_digest,
        }
    }

    pub(crate) fn to_wal_commit(&self) -> Result<WalTransactionCommit, PortableBundleError> {
        Ok(WalTransactionCommit {
            writer_epoch: WriterEpochId::from_hash(self.writer_epoch),
            transaction_id: WalTransactionId::from_hash(self.transaction_id),
            transaction_kind: tx_kind_from_code(self.transaction_kind_code)?,
            first_lsn: Lsn::from_raw(self.first_lsn),
            last_lsn: Lsn::from_raw(self.last_lsn),
            record_count: self.record_count,
            records_root: self.records_root,
            affected_frontiers_root: self.affected_frontiers_root,
            previous_committed_transaction_digest: self.previous_committed_transaction_digest,
            durability_mode: durability_from_code(self.durability_mode_code)?,
            schema_version: self.schema_version,
            commit_digest: self.commit_digest,
        })
    }
}

fn json_to_canonical(v: &serde_json::Value) -> Result<CanonicalValueV1, PortableBundleError> {
    match v {
        serde_json::Value::Null => Ok(CanonicalValueV1::Null),
        serde_json::Value::Bool(b) => Ok(CanonicalValueV1::Bool(*b)),
        serde_json::Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                Ok(CanonicalValueV1::Integer(i128::from(u)))
            } else if let Some(i) = n.as_i64() {
                Ok(CanonicalValueV1::Integer(i128::from(i)))
            } else {
                Err(PortableBundleError::CanonicalCodec(
                    "floats forbidden in canonical CBOR".to_owned(),
                ))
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
        CanonicalValueV1::Bytes(b) => {
            serde_json::Value::Array(b.iter().copied().map(serde_json::Value::from).collect())
        }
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

fn tip_commit_hash_for(
    host: &TrustedRuntimeHost,
    wl: WorldlineId,
    frontier_tick: WorldlineTick,
) -> Result<Hash, PortableBundleError> {
    if frontier_tick == WorldlineTick::ZERO {
        return Ok([0; 32]);
    }
    let last_tick = frontier_tick.checked_sub(1).ok_or_else(|| {
        PortableBundleError::ExportPreconditionFailed("frontier_tick underflow".to_owned())
    })?;
    let summary = host
        .provenance()
        .commit_summary(wl, last_tick)
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    Ok(summary.commit.commit_hash)
}

fn is_applied_resolve_bids(receipt: &warp_core::TickReceipt) -> bool {
    let resolve_a = rule_id_for_name(CMD_RESOLVE_BIDS);
    let resolve_b = rule_id_for_name(CONTRACT_CMD_RESOLVE_BIDS);
    receipt.entries().iter().any(|entry| {
        entry.disposition == TickReceiptDisposition::Applied
            && (entry.rule_id == resolve_a || entry.rule_id == resolve_b)
    })
}

fn project_recovered_history_entry(
    entry: &warp_core::CausalReceiptHistoryEntry,
) -> ProjectedCausalHistoryEntryV1 {
    let op_id = entry.contract.as_ref().and_then(|ev| match ev {
        InstalledInvocationEvidence::LegacyContract(rec) => Some(rec.op_id),
        _ => None,
    });
    ProjectedCausalHistoryEntryV1 {
        worldline_id_hex: hex32(entry.receipt_ref.worldline_id.as_bytes()),
        submission_id_hex: hex32(&entry.submission_id),
        worldline_tick_after: U64Str(entry.receipt_ref.worldline_tick_after.as_u64()),
        commit_global_tick: U64Str(entry.receipt_ref.commit_global_tick.as_u64()),
        commit_hash_hex: hex32(&entry.receipt_ref.commit_hash),
        receipt_content_digest_hex: hex32(&entry.receipt_ref.receipt_content_digest),
        receipt_ref_hex: hex::encode(entry.receipt_ref.to_canonical_bytes()),
        contract_op_id: op_id,
        causal_parent_receipt_refs_hex: entry
            .causal_parent_receipts
            .iter()
            .map(|r| hex::encode(r.to_canonical_bytes()))
            .collect(),
    }
}

impl PresentationEvidenceBundleV1 {
    /// Exports a completed [`TrustedGateA1Host`] session into a canonical [`PresentationEvidenceBundleV1`].
    ///
    /// # Errors
    ///
    /// Returns [`PortableBundleError`] if `W_director` or the in-memory runtime WAL is inactive or non-quiescent.
    #[expect(
        clippy::too_many_lines,
        reason = "validates clean WAL boundary and serializes frames, commits, and acknowledgment set"
    )]
    pub fn export_from_trusted_host(
        host: &TrustedGateA1Host,
        bridge_diagnostics: Option<BridgeDiagnosticsSectionV1>,
    ) -> Result<Self, PortableBundleError> {
        let dir_wl = host.director_worldline_id().ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("W_director not configured".to_owned())
        })?;
        let dir_wid = host.director_warp_id().ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("W_director warp_id missing".to_owned())
        })?;
        let dir_cfg = host.director_config().cloned().ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("W_director config missing".to_owned())
        })?;
        let wal = host.inner_host().runtime_wal().ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("in-memory WAL not active".to_owned())
        })?;

        // Verify read-only WAL recovery is healthy & clean before exporting!
        let live_recovery = wal
            .recover_read_only()
            .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
        if live_recovery.certificate.tail_posture != RecoveryTailPosture::Clean {
            return Err(PortableBundleError::ExportPreconditionFailed(format!(
                "cannot export bundle with non-clean WAL tail {:?}",
                live_recovery.certificate.tail_posture
            )));
        }

        let frames = wal.frames();
        let commits = wal.commits();
        if frames.len() > MAX_BUNDLE_WAL_FRAMES {
            return Err(PortableBundleError::CollectionExceedsCap {
                field: "wal_frames",
                actual: frames.len(),
                limit: MAX_BUNDLE_WAL_FRAMES,
            });
        }
        if commits.len() > MAX_BUNDLE_WAL_COMMITS {
            return Err(PortableBundleError::CollectionExceedsCap {
                field: "wal_commits",
                actual: commits.len(),
                limit: MAX_BUNDLE_WAL_COMMITS,
            });
        }

        let chat_wl = host.chat_worldline_id();
        let chat_frontier = host
            .inner_host()
            .runtime()
            .worldlines()
            .get(&chat_wl)
            .ok_or_else(|| {
                PortableBundleError::ExportPreconditionFailed("missing W_chat".to_owned())
            })?;
        let dir_frontier = host
            .inner_host()
            .runtime()
            .worldlines()
            .get(&dir_wl)
            .ok_or_else(|| {
                PortableBundleError::ExportPreconditionFailed("missing W_director".to_owned())
            })?;

        let chat_genesis_root = warp_state_root(chat_frontier.state().initial_state())
            .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
        let dir_genesis_root = warp_state_root(dir_frontier.state().initial_state())
            .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;

        let chat_tip_tick = chat_frontier.frontier_tick();
        let dir_tip_tick = dir_frontier.frontier_tick();
        let chat_tip_commit = tip_commit_hash_for(host.inner_host(), chat_wl, chat_tip_tick)?;
        let dir_tip_commit = tip_commit_hash_for(host.inner_host(), dir_wl, dir_tip_tick)?;

        let (chat_pkg_id_hex, dir_pkg_id_opt) = host.installed_package_ids_hex();
        let dir_pkg_id_hex = dir_pkg_id_opt.ok_or_else(|| {
            PortableBundleError::ExportPreconditionFailed("missing director package id".to_owned())
        })?;

        let mut ack_subs = Vec::with_capacity(host.ticketed_receipts().len());
        let mut ack_refs = Vec::with_capacity(host.ticketed_receipts().len());
        for rec in host.ticketed_receipts() {
            let sub_vec = hex::decode(&rec.submission_id_hex)
                .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
            let sub_hash: Hash = sub_vec.try_into().map_err(|_| {
                PortableBundleError::ExportPreconditionFailed("bad submission_id hex".to_owned())
            })?;
            let ref_bytes = hex::decode(&rec.causal_receipt_ref_hex)
                .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
            ack_subs.push(sub_hash);
            ack_refs.push(ref_bytes);
        }
        let ack_commits: Vec<Hash> = commits.iter().map(|c| c.commit_digest).collect();

        Ok(Self {
            schema_version: PRESENTATION_BUNDLE_SCHEMA_V1.to_owned(),
            echo_revision: PINNED_ECHO_REVISION_HEX.to_owned(),
            room_id: "synth-lab-123".to_owned(),
            room_title: "Synth Lab Group Chat".to_owned(),
            participant_seeds: default_room_participants(),
            floor_policy: host.policy().clone(),
            director_config: dir_cfg.clone(),
            chat_package: BundleContractIdentityV1 {
                package_name: "desk-exp-group-chat".to_owned(),
                package_version: "0.1.0".to_owned(),
                schema_sha256_hex: CHAT_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
                artifact_hash_hex: CHAT_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
                package_id_hex: chat_pkg_id_hex,
            },
            director_package: BundleContractIdentityV1 {
                package_name: "desk-exp-presentation-director".to_owned(),
                package_version: "0.1.0".to_owned(),
                schema_sha256_hex: DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
                artifact_hash_hex: DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
                package_id_hex: dir_pkg_id_hex,
            },
            chat_worldline: BundleWorldlineManifestV1 {
                branch_name: host.chat_branch_name().to_owned(),
                worldline_id: *chat_wl.as_bytes(),
                warp_id: host.chat_warp_id().0,
                genesis_state_root: chat_genesis_root,
                tip_frontier_tick: chat_tip_tick.as_u64(),
                tip_state_root: chat_frontier.state().state_root(),
                tip_commit_hash: chat_tip_commit,
            },
            director_worldline: BundleWorldlineManifestV1 {
                branch_name: dir_cfg.director_worldline_id,
                worldline_id: *dir_wl.as_bytes(),
                warp_id: dir_wid.0,
                genesis_state_root: dir_genesis_root,
                tip_frontier_tick: dir_tip_tick.as_u64(),
                tip_state_root: dir_frontier.state().state_root(),
                tip_commit_hash: dir_tip_commit,
            },
            wal_frames: frames
                .iter()
                .map(PortableWalFrameV1::from_wal_frame)
                .collect(),
            wal_commits: commits
                .iter()
                .map(PortableWalCommitV1::from_wal_commit)
                .collect(),
            acknowledgment_boundary: AcknowledgmentBoundaryV1 {
                wal_store_kind: "in_memory".to_owned(),
                strict_filesystem_sync_claimed: false,
                acknowledged_submission_ids: ack_subs,
                acknowledged_receipt_refs: ack_refs,
                acknowledged_commit_digests: ack_commits,
            },
            optional_bridge_diagnostics: bridge_diagnostics,
        })
    }

    /// Returns a clone of this bundle with `optional_bridge_diagnostics` stripped (`None`).
    #[must_use]
    pub fn without_bridge_diagnostics(&self) -> Self {
        let mut copy = self.clone();
        copy.optional_bridge_diagnostics = None;
        copy
    }

    fn validate_caps(&self) -> Result<(), PortableBundleError> {
        if self.wal_frames.len() > MAX_BUNDLE_WAL_FRAMES {
            return Err(PortableBundleError::CollectionExceedsCap {
                field: "wal_frames",
                actual: self.wal_frames.len(),
                limit: MAX_BUNDLE_WAL_FRAMES,
            });
        }
        if self.wal_commits.len() > MAX_BUNDLE_WAL_COMMITS {
            return Err(PortableBundleError::CollectionExceedsCap {
                field: "wal_commits",
                actual: self.wal_commits.len(),
                limit: MAX_BUNDLE_WAL_COMMITS,
            });
        }
        Ok(())
    }

    /// Encodes this bundle into strict deterministic `edict.canonical-cbor/v1` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`PortableBundleError`] if field bounds or canonical CBOR encoding fail.
    pub fn to_canonical_cbor(&self) -> Result<Vec<u8>, PortableBundleError> {
        self.validate_caps()?;
        let json_val = serde_json::to_value(self)
            .map_err(|e| PortableBundleError::CanonicalCodec(e.to_string()))?;
        let canonical = json_to_canonical(&json_val)?;
        let bytes = encode_canonical_cbor_v1(&canonical)
            .map_err(|e| PortableBundleError::CanonicalCodec(e.to_string()))?;
        if bytes.len() > MAX_PRESENTATION_BUNDLE_BYTES {
            return Err(PortableBundleError::BundleTooLarge {
                actual: bytes.len(),
                limit: MAX_PRESENTATION_BUNDLE_BYTES,
            });
        }
        Ok(bytes)
    }

    /// Decodes and validates a [`PresentationEvidenceBundleV1`] from canonical CBOR bytes, enforcing
    /// size/count bounds before allocation and strict canonical round-trip byte equality.
    ///
    /// # Errors
    ///
    /// Returns [`PortableBundleError`] on oversized, truncated, non-canonical, or schema-mismatched bytes.
    pub fn from_canonical_cbor(bytes: &[u8]) -> Result<Self, PortableBundleError> {
        if bytes.len() > MAX_PRESENTATION_BUNDLE_BYTES {
            return Err(PortableBundleError::BundleTooLarge {
                actual: bytes.len(),
                limit: MAX_PRESENTATION_BUNDLE_BYTES,
            });
        }
        let canonical = decode_canonical_cbor_v1(bytes)
            .map_err(|e| PortableBundleError::CanonicalCodec(e.to_string()))?;
        let json_val = canonical_to_json(&canonical);
        let parsed: Self = serde_json::from_value(json_val)
            .map_err(|e| PortableBundleError::CanonicalCodec(e.to_string()))?;
        parsed.validate_caps()?;
        let reencoded = parsed.to_canonical_cbor()?;
        if reencoded != bytes {
            return Err(PortableBundleError::CanonicalCodec(
                "non-canonical CBOR byte encoding".to_owned(),
            ));
        }
        Ok(parsed)
    }

    /// Decodes `bytes` in a fresh context with zero shared state and evaluates all four portability
    /// properties separately, failing closed if `W_director`'s observed award or focus contradicts
    /// the parent-derived `W_chat` award (`R-8`).
    ///
    /// # Errors
    ///
    /// Returns [`PortableBundleError`] if decoding, structural WAL validation, acknowledgment coverage,
    /// or semantic evidence recovery fails, or if `W_director` focus contradicts `W_chat`'s derived award.
    pub fn decode_and_recover_read_only(
        bytes: &[u8],
    ) -> Result<(TrustedRuntimeHost, FourPropertyPortabilityReportV1), PortableBundleError> {
        let (host, report) = Self::decode_and_recover_read_only_unchecked_semantics(bytes)?;
        if !report
            .semantic_evidence_recovery
            .recovered_causal_chain
            .semantic_award_matches_rederived_parent
        {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "recovered W_director ObservedFloorAward / FocusLease contradicted rederived W_chat FloorAwardV1".to_owned(),
            ));
        }
        Ok((host, report))
    }

    /// Internal WAL recovery entry point used by `verifier.rs` Check 2 so Check 4 can pinpoint the
    /// exact semantic field mismatch (`award.winner_agent_id`) on permissive-lying test bundles (`R-8`).
    #[expect(
        clippy::too_many_lines,
        reason = "validates all 4 WAL portability properties and reconstructs fresh-host causal history"
    )]
    pub(crate) fn decode_and_recover_read_only_unchecked_semantics(
        bytes: &[u8],
    ) -> Result<(TrustedRuntimeHost, FourPropertyPortabilityReportV1), PortableBundleError> {
        let bundle = Self::from_canonical_cbor(bytes)?;
        if bundle.schema_version != PRESENTATION_BUNDLE_SCHEMA_V1 {
            return Err(PortableBundleError::UnsupportedSchemaVersion(
                bundle.schema_version,
            ));
        }
        if bundle.echo_revision != PINNED_ECHO_REVISION_HEX {
            return Err(PortableBundleError::UnsupportedSchemaVersion(format!(
                "echo_revision {}",
                bundle.echo_revision
            )));
        }

        let bundle_digest = blake3::hash(bytes);
        let frames: Vec<WalFrame> = bundle
            .wal_frames
            .iter()
            .map(PortableWalFrameV1::to_wal_frame)
            .collect::<Result<Vec<_>, _>>()?;
        let commits: Vec<WalTransactionCommit> = bundle
            .wal_commits
            .iter()
            .map(PortableWalCommitV1::to_wal_commit)
            .collect::<Result<Vec<_>, _>>()?;

        // ---------------------------------------------------------------------
        // PROPERTY 1: WAL Structural Validity (`recover_from_frames_and_commits`)
        // ---------------------------------------------------------------------
        if !frames
            .windows(2)
            .all(|pair| pair[0].header.lsn < pair[1].header.lsn)
        {
            return Err(PortableBundleError::WalStructuralInvalid(
                "wal_frames must be in strictly increasing LSN order".to_owned(),
            ));
        }
        let mut prev_commit_digest: Option<Hash> = None;
        for (idx, commit) in commits.iter().enumerate() {
            if commit.expected_digest() != commit.commit_digest {
                return Err(PortableBundleError::WalStructuralInvalid(format!(
                    "commit[{idx}] digest mismatch"
                )));
            }
            if let Some(expected_prev) = prev_commit_digest
                && commit.previous_committed_transaction_digest != expected_prev
            {
                return Err(PortableBundleError::WalStructuralInvalid(format!(
                    "commit[{idx}] previous_committed_transaction_digest chain broken"
                )));
            }
            prev_commit_digest = Some(commit.commit_digest);
        }

        let scan = recover_from_frames_and_commits(&frames, &commits, RecoveryAccessMode::ReadOnly)
            .map_err(|e| PortableBundleError::WalStructuralInvalid(format!("{e:?}")))?;
        if scan.tail_posture != RecoveryTailPosture::Clean {
            return Err(PortableBundleError::WalStructuralInvalid(format!(
                "uncommitted WAL tail frames detected: {:?}",
                scan.tail_posture
            )));
        }
        let last_committed_lsn = commits.last().map_or(0, |c| c.last_lsn.as_u64());
        let structural_report = WalStructuralValidityReportV1 {
            valid: true,
            frame_count: frames.len(),
            committed_transaction_count: scan.transactions.len(),
            last_committed_lsn: U64Str(last_committed_lsn),
            tail_posture: format!("{:?}", scan.tail_posture),
        };

        // ---------------------------------------------------------------------
        // PROPERTY 2: Acknowledgment Coverage (distinct from `RecoveryTailPosture::Clean`!)
        // ---------------------------------------------------------------------
        if bundle.acknowledgment_boundary.wal_store_kind != "in_memory" {
            return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                format!(
                    "unsupported wal_store_kind '{}': expected 'in_memory'",
                    bundle.acknowledgment_boundary.wal_store_kind
                ),
            ));
        }
        if bundle.acknowledgment_boundary.strict_filesystem_sync_claimed {
            return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                "in_memory Buffered WAL cannot claim strict_filesystem_sync_claimed=true"
                    .to_owned(),
            ));
        }
        for (idx, commit) in commits.iter().enumerate() {
            if matches!(
                commit.durability_mode,
                WalDurabilityMode::StrictFilesystem | WalDurabilityMode::StrictObjectStore
            ) {
                return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                    format!(
                        "commit[{idx}] claimed filesystem durability {:?} on in_memory WAL",
                        commit.durability_mode
                    ),
                ));
            }
        }

        let ack_commit_set: BTreeSet<Hash> = bundle
            .acknowledgment_boundary
            .acknowledged_commit_digests
            .iter()
            .copied()
            .collect();
        for (idx, tx) in scan.transactions.iter().enumerate() {
            if !ack_commit_set.contains(&tx.commit.commit_digest) {
                return Err(PortableBundleError::UnacknowledgedCommitMarker {
                    commit_index: idx,
                    commit_digest_hex: hex32(&tx.commit.commit_digest),
                });
            }
        }
        if bundle
            .acknowledgment_boundary
            .acknowledged_commit_digests
            .len()
            != scan.transactions.len()
            || ack_commit_set.len() != scan.transactions.len()
        {
            return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                "acknowledged_commit_digests contained duplicate or phantom superset digests"
                    .to_owned(),
            ));
        }

        let submissions_idx = recover_submission_index(&scan)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(format!("{e:?}")))?;
        let receipts_idx = recover_receipt_index(&scan)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(format!("{e:?}")))?;

        let ack_sub_set: BTreeSet<Hash> = bundle
            .acknowledgment_boundary
            .acknowledged_submission_ids
            .iter()
            .copied()
            .collect();
        for (sub_id, _) in submissions_idx.entries() {
            if !ack_sub_set.contains(sub_id) {
                return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                    format!("accepted submission {} lacks host ACK", hex32(sub_id)),
                ));
            }
        }
        if bundle
            .acknowledgment_boundary
            .acknowledged_submission_ids
            .len()
            != submissions_idx.len()
            || ack_sub_set.len() != submissions_idx.len()
        {
            return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                "acknowledged_submission_ids contained duplicate or phantom superset IDs"
                    .to_owned(),
            ));
        }
        let ack_ref_set: BTreeSet<Vec<u8>> = bundle
            .acknowledgment_boundary
            .acknowledged_receipt_refs
            .iter()
            .cloned()
            .collect();
        for rref in receipts_idx.receipt_by_submission.values() {
            if !ack_ref_set.contains(rref.to_canonical_bytes().as_slice()) {
                return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                    format!(
                        "decided receipt for {} lacks host ACK",
                        hex32(&rref.submission_id)
                    ),
                ));
            }
        }
        if bundle
            .acknowledgment_boundary
            .acknowledged_receipt_refs
            .len()
            != receipts_idx.receipt_by_submission.len()
            || ack_ref_set.len() != receipts_idx.receipt_by_submission.len()
        {
            return Err(PortableBundleError::UnacknowledgedSubmissionOrReceipt(
                "acknowledged_receipt_refs contained duplicate or phantom superset refs".to_owned(),
            ));
        }

        let durability_modes: Vec<String> = commits
            .iter()
            .map(|c| format!("{:?}", c.durability_mode))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let ack_report = AcknowledgmentCoverageReportV1 {
            all_commits_acknowledged: true,
            tail_posture_alone_insufficient: true,
            wal_store_kind: bundle.acknowledgment_boundary.wal_store_kind.clone(),
            observed_durability_modes: durability_modes,
            strict_filesystem_sync_claimed: bundle
                .acknowledgment_boundary
                .strict_filesystem_sync_claimed,
            acknowledged_commit_count: commits.len(),
            acknowledged_submission_count: submissions_idx.len(),
            acknowledged_receipt_count: receipts_idx.receipt_by_submission.len(),
            private_sync_watermark_seam:
                "TrustedRuntimeWal::last_synced_commit_digest (private in warp-core 845b531)"
                    .to_owned(),
        };

        // ---------------------------------------------------------------------
        // PROPERTY 3: Semantic Evidence Recovery Directly From WAL Frames
        //             (ZERO scheduler ticks, ZERO rewrite rule execution!)
        // ---------------------------------------------------------------------
        let mut env_by_sub: BTreeMap<Hash, WalSubmissionEnvelopeRecord> = BTreeMap::new();
        for tx in &scan.transactions {
            for frame in &tx.frames {
                if frame.header.record_kind == WalRecordKind::SubmissionEnvelopeRetained {
                    let mat = WalSubmissionEnvelopeRecord::from_payload_bytes(
                        &frame.payload.canonical_bytes,
                    )
                    .map_err(|e| {
                        PortableBundleError::SemanticRecoveryFailed(format!(
                            "decode SubmissionEnvelopeRetained: {e:?}"
                        ))
                    })?;
                    if env_by_sub.insert(mat.submission_id, mat).is_some() {
                        return Err(PortableBundleError::SemanticRecoveryFailed(
                            "duplicate SubmissionEnvelopeRetained for submission_id".to_owned(),
                        ));
                    }
                }
            }
        }

        let mut witnessed_records = Vec::with_capacity(submissions_idx.len());
        for (sub_id, sub_entry) in submissions_idx.entries() {
            let mat = env_by_sub.remove(sub_id).ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed(format!(
                    "missing SubmissionEnvelopeRetained for {}",
                    hex32(sub_id)
                ))
            })?;
            if mat.canonical_envelope_digest != sub_entry.acceptance.canonical_envelope_digest
                || mat.submission_generation == 0
            {
                return Err(PortableBundleError::SemanticRecoveryFailed(
                    "SubmissionEnvelopeRetained digest/generation mismatch".to_owned(),
                ));
            }
            let envelope = IngressEnvelope::from_retained_bytes(&mat.retained_envelope_bytes)
                .map_err(|e| {
                    PortableBundleError::SemanticRecoveryFailed(format!(
                        "IngressEnvelope::from_retained_bytes: {e}"
                    ))
                })?;
            if envelope.ingress_id() != sub_entry.acceptance.canonical_envelope_digest {
                return Err(PortableBundleError::SemanticRecoveryFailed(
                    "decoded IngressEnvelope::ingress_id mismatch".to_owned(),
                ));
            }
            witnessed_records.push(WitnessedSubmissionPersistenceRecord {
                submission: IntentSubmissionRecord {
                    submission_id: *sub_id,
                    ingress_id: sub_entry.acceptance.canonical_envelope_digest,
                    head_key: mat.head_key,
                    submission_generation: IngressSubmissionGeneration::from_raw(
                        mat.submission_generation,
                    ),
                },
                envelope,
            });
        }
        if !env_by_sub.is_empty() {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "orphan SubmissionEnvelopeRetained frame lacked accepted submission entry"
                    .to_owned(),
            ));
        }
        let recovered_envelope_count = witnessed_records.len();
        let witnessed_snapshot = WitnessedSubmissionPersistenceSnapshot::new(witnessed_records);

        let mut provenance_entries: Vec<ProvenanceEntry> = Vec::new();
        let mut receipt_correlations: Vec<ReceiptCorrelationPersistenceRecord> = Vec::new();

        for tx in &scan.transactions {
            if tx.commit.transaction_kind != WalTransactionKind::SchedulerTick {
                continue;
            }
            let state_delta_idx = tx
                .frames
                .iter()
                .position(|f| f.header.record_kind == WalRecordKind::RuntimeStateDeltaRecorded)
                .ok_or_else(|| {
                    PortableBundleError::SemanticRecoveryFailed(
                        "SchedulerTick missing RuntimeStateDeltaRecorded frame".to_owned(),
                    )
                })?;
            let state_delta_frame = &tx.frames[state_delta_idx];
            let state_delta = WalRuntimeStateDeltaRecord::from_payload_bytes(
                &state_delta_frame.payload.canonical_bytes,
            )
            .map_err(|e| {
                PortableBundleError::SemanticRecoveryFailed(format!(
                    "missing or corrupt replayable WalRuntimeStateDeltaRecord: {e}"
                ))
            })?;
            let entry = state_delta.provenance_entry().clone();
            let head_key = entry.head_key.ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed(
                    "ProvenanceEntry missing head_key".to_owned(),
                )
            })?;

            let mut idx: usize = 0;
            while idx < state_delta_idx {
                let next_idx = idx.checked_add(1).ok_or_else(|| {
                    PortableBundleError::SemanticRecoveryFailed("index overflow".to_owned())
                })?;
                let rf = tx.frames.get(idx).ok_or_else(|| {
                    PortableBundleError::SemanticRecoveryFailed("missing receipt frame".to_owned())
                })?;
                let cf = tx.frames.get(next_idx).ok_or_else(|| {
                    PortableBundleError::SemanticRecoveryFailed(
                        "missing correlation frame".to_owned(),
                    )
                })?;
                if rf.header.record_kind != WalRecordKind::TickReceiptRecorded
                    || cf.header.record_kind != WalRecordKind::ReceiptCorrelationRecorded
                {
                    return Err(PortableBundleError::SemanticRecoveryFailed(
                        "unexpected frame layout inside SchedulerTick".to_owned(),
                    ));
                }
                let tick_rec = TickReceiptRecord::from_payload_bytes(&rf.payload.canonical_bytes)
                    .map_err(|e| {
                    PortableBundleError::SemanticRecoveryFailed(format!(
                        "decode TickReceiptRecord: {e:?}"
                    ))
                })?;
                let corr_rec =
                    WalReceiptCorrelationRecord::from_payload_bytes(&cf.payload.canonical_bytes)
                        .map_err(|e| {
                            PortableBundleError::SemanticRecoveryFailed(format!(
                                "decode WalReceiptCorrelationRecord: {e:?}"
                            ))
                        })?;
                if tick_rec.receipt_ref != corr_rec.receipt_ref
                    || tick_rec.receipt_ref.receipt_content_digest != state_delta.receipt_digest()
                {
                    return Err(PortableBundleError::SemanticRecoveryFailed(
                        "TickReceiptRecord / WalReceiptCorrelationRecord / state_delta mismatch"
                            .to_owned(),
                    ));
                }
                receipt_correlations.push(ReceiptCorrelationPersistenceRecord {
                    submission_id: tick_rec.receipt_ref.submission_id,
                    ticket_digest: tick_rec.receipt_ref.ticket_digest,
                    causal_receipt_ref: tick_rec.receipt_ref,
                    head_key,
                    commit_global_tick: entry.commit_global_tick,
                    worldline_tick_after: tick_rec.receipt_ref.worldline_tick_after,
                    tick_receipt_digest: tick_rec.receipt_ref.receipt_content_digest,
                    commit_hash: entry.expected.commit_hash,
                    contract: state_delta.contract().cloned(),
                    causal_parent_receipts: corr_rec.causal_parent_receipts,
                });
                idx = idx.checked_add(2).ok_or_else(|| {
                    PortableBundleError::SemanticRecoveryFailed("index step overflow".to_owned())
                })?;
            }
            provenance_entries.push(entry);
        }

        // Construct fresh genesis runtime & host with ZERO shared state and ZERO rule execution!
        let mut sorted_seeds = bundle.participant_seeds.clone();
        sorted_seeds.sort_by_key(|p| p.seat);
        let participant_ids: Vec<String> = sorted_seeds
            .iter()
            .map(|p| p.participant_id.clone())
            .collect();
        let (chat_warp_id, _, chat_genesis_state, _) = bootstrap_room_engine(
            &bundle.room_id,
            &bundle.room_title,
            &sorted_seeds,
            &bundle.floor_policy,
        )
        .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        let chat_wl = WorldlineId::from_bytes(bundle.chat_worldline.worldline_id);
        let (dir_warp_id, d_store) = build_director_genesis_store(&bundle.director_config)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        let dir_genesis_state =
            WorldlineState::from_root_store(d_store, director_root_node_id())
                .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        let dir_wl = WorldlineId::from_bytes(bundle.director_worldline.worldline_id);

        if chat_genesis_state.state_root() != bundle.chat_worldline.genesis_state_root {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "W_chat genesis state_root mismatch".to_owned(),
            ));
        }
        if dir_genesis_state.state_root() != bundle.director_worldline.genesis_state_root {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "W_director genesis state_root mismatch".to_owned(),
            ));
        }

        let mut fresh_runtime = WorldlineRuntime::new();
        fresh_runtime
            .register_worldline(chat_wl, chat_genesis_state)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        fresh_runtime
            .register_writer_head(WriterHead::with_routing(
                WriterHeadKey {
                    worldline_id: chat_wl,
                    head_id: make_head_id("default"),
                },
                PlaybackMode::Play,
                InboxPolicy::AcceptAll,
                None,
                true,
            ))
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        fresh_runtime
            .register_worldline(dir_wl, dir_genesis_state)
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        fresh_runtime
            .register_writer_head(WriterHead::with_routing(
                WriterHeadKey {
                    worldline_id: dir_wl,
                    head_id: make_head_id("default"),
                },
                PlaybackMode::Play,
                InboxPolicy::AcceptAll,
                None,
                true,
            ))
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

        let mut fresh_host = TrustedRuntimeHost::new(fresh_runtime, build_fresh_host_engine())
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        fresh_host
            .register_contract_package(chat_contract_package())
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
        fresh_host
            .register_contract_package(director_contract_package())
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

        let mut parts = fresh_host.into_parts();
        parts
            .runtime_mut()
            .restore_witnessed_submission_persistence(witnessed_snapshot)
            .map_err(|e| {
                PortableBundleError::SemanticRecoveryFailed(format!(
                    "restore_witnessed_submission_persistence: {e}"
                ))
            })?;
        for entry in &provenance_entries {
            parts
                .provenance_mut()
                .append_local_commit(entry.clone())
                .map_err(|e| {
                    PortableBundleError::SemanticRecoveryFailed(format!("append_local_commit: {e}"))
                })?;
        }
        let mut restored_rt = parts.runtime().clone();
        restored_rt
            .restore_causal_runtime_history(
                parts.provenance(),
                &provenance_entries,
                &receipt_correlations,
            )
            .map_err(|e| {
                PortableBundleError::SemanticRecoveryFailed(format!(
                    "restore_causal_runtime_history: {e}"
                ))
            })?;
        *parts.runtime_mut() = restored_rt;
        let mut restored_host = TrustedRuntimeHost::from_parts(parts);

        let rec_chat_frontier = restored_host
            .runtime()
            .worldlines()
            .get(&chat_wl)
            .ok_or_else(|| PortableBundleError::SemanticRecoveryFailed("chat wl".to_owned()))?;
        let rec_dir_frontier = restored_host
            .runtime()
            .worldlines()
            .get(&dir_wl)
            .ok_or_else(|| PortableBundleError::SemanticRecoveryFailed("dir wl".to_owned()))?;
        let rec_chat_tick = rec_chat_frontier.frontier_tick();
        let rec_dir_tick = rec_dir_frontier.frontier_tick();
        let rec_chat_root = rec_chat_frontier.state().state_root();
        let rec_dir_root = rec_dir_frontier.state().state_root();

        let rec_chat_commit = tip_commit_hash_for(&restored_host, chat_wl, rec_chat_tick)?;
        let rec_dir_commit = tip_commit_hash_for(&restored_host, dir_wl, rec_dir_tick)?;

        if rec_chat_tick.as_u64() != bundle.chat_worldline.tip_frontier_tick
            || rec_chat_root != bundle.chat_worldline.tip_state_root
            || rec_chat_commit != bundle.chat_worldline.tip_commit_hash
        {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "recovered W_chat tip tick/state_root/commit_hash disagreed with bundle manifest"
                    .to_owned(),
            ));
        }
        if rec_dir_tick.as_u64() != bundle.director_worldline.tip_frontier_tick
            || rec_dir_root != bundle.director_worldline.tip_state_root
            || rec_dir_commit != bundle.director_worldline.tip_commit_hash
        {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "recovered W_director tip tick/state_root/commit_hash disagreed with bundle manifest"
                    .to_owned(),
            ));
        }

        // Read recovered `W_director` snapshot & query paginated `causal_receipt_history` across both worlds (`R-7`)!
        let dir_store = restored_host
            .runtime()
            .worldlines()
            .get(&dir_wl)
            .ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("missing W_director frontier".to_owned())
            })?
            .state()
            .warp_state()
            .store(&dir_warp_id)
            .ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("missing dir store".to_owned())
            })?;
        let dir_snap =
            DirectorSnapshotV1::read_from_store(dir_store, &bundle.director_config.cue_id)
                .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

        let dir_entries = collect_all_causal_receipt_entries(
            &mut restored_host,
            dir_wl,
            rec_dir_tick,
            32,
            MAX_BUNDLE_WAL_COMMITS,
        )
        .map_err(PortableBundleError::SemanticRecoveryFailed)?;
        let chat_entries = collect_all_causal_receipt_entries(
            &mut restored_host,
            chat_wl,
            rec_chat_tick,
            64,
            MAX_BUNDLE_WAL_COMMITS,
        )
        .map_err(PortableBundleError::SemanticRecoveryFailed)?;

        let mut observe_entries: Vec<&CausalReceiptHistoryEntry> = Vec::new();
        for entry in &dir_entries {
            if let Some(env) = restored_host
                .runtime()
                .witnessed_submission_envelope(&entry.submission_id)
            {
                let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
                if let Ok((op_id, _)) = echo_wasm_abi::unpack_intent_v1(intent_bytes)
                    && op_id == OP_DIRECTOR_OBSERVE_AWARD
                {
                    observe_entries.push(entry);
                }
            }
        }
        let consumer_opt = if observe_entries.len() == 1 && observe_entries[0].causal_parent_receipts.len() == 1 {
            Some(observe_entries[0])
        } else {
            None
        };

        let (
            proj_consumer,
            cited_hex,
            proj_producer,
            rederived_award,
            ord_opt,
            consec_opt,
            bid_scores,
        ) = if let Some(ce) = consumer_opt {
            let parent_ref: CausalTickReceiptRef = ce.causal_parent_receipts[0];
            let prod = chat_entries
                .iter()
                .find(|e| e.receipt_ref == parent_ref)
                .ok_or_else(|| {
                    PortableBundleError::SemanticRecoveryFailed(
                        "cited parent absent in recovered W_chat causal_receipt_history".to_owned(),
                    )
                })?;
            let prov_tick = parent_ref
                .worldline_tick_after
                .checked_sub(1)
                .ok_or_else(|| {
                    PortableBundleError::SemanticRecoveryFailed("parent tick 0".to_owned())
                })?;
            let prov = restored_host.provenance();
            let p_entry = prov
                .entry(chat_wl, prov_tick)
                .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
            let p_receipt = p_entry.tick_receipt.as_ref().ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("missing parent receipt".to_owned())
            })?;
            let p_wl_patch = p_entry.patch.as_ref().ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("missing parent patch".to_owned())
            })?;
            let warp_patch = WarpTickPatchV1::new(
                p_wl_patch.policy_id(),
                p_wl_patch.rule_pack_id(),
                TickCommitStatus::Committed,
                p_wl_patch.in_slots.clone(),
                p_wl_patch.out_slots.clone(),
                p_wl_patch.ops.clone(),
            );
            let base_chat_state = restored_host
                .runtime()
                .worldlines()
                .get(&chat_wl)
                .ok_or_else(|| {
                    PortableBundleError::SemanticRecoveryFailed("missing W_chat frontier".to_owned())
                })?
                .state();
            let before_st = prov
                .replay_worldline_state_at(chat_wl, base_chat_state, prov_tick)
                .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
            let after_st = prov
                .replay_worldline_state_at(
                    chat_wl,
                    base_chat_state,
                    parent_ref.worldline_tick_after,
                )
                .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;
            let before_store = before_st.warp_state().store(&chat_warp_id).ok_or_else(|| {
                PortableBundleError::SemanticRecoveryFailed("before store".to_owned())
            })?;
            let before_room = RoomSnapshot::read_from_store(before_store, &participant_ids)
                .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

            let mut ord_count: u32 = 0;
            let mut t: u64 = 0;
            while t <= prov_tick.as_u64() {
                let e = prov
                    .entry(chat_wl, WorldlineTick::from_raw(t))
                    .map_err(|err| PortableBundleError::SemanticRecoveryFailed(err.to_string()))?;
                if e.tick_receipt.as_ref().is_some_and(is_applied_resolve_bids) {
                    ord_count = ord_count.saturating_add(1);
                }
                t = t.saturating_add(1);
            }

            let award = derive_floor_award(
                before_st.warp_state(),
                &AppliedAwardTransition {
                    warp_id: chat_warp_id,
                    participant_ids: &participant_ids,
                    expected_worldline_id: chat_wl,
                    expected_branch: &bundle.chat_worldline.branch_name,
                    expected_writer_tag: "default",
                    actual_worldline_id: chat_wl,
                    actual_branch: &bundle.chat_worldline.branch_name,
                    actual_writer_tag: "default",
                    worldline_tick_after: parent_ref.worldline_tick_after,
                    commit_global_tick: Some(parent_ref.commit_global_tick),
                    commit_hash: parent_ref.commit_hash,
                    receipt: p_receipt,
                    patch: &warp_patch,
                    ticketed_receipt_ref: Some(parent_ref),
                },
                after_st.warp_state(),
            )
            .map_err(|e| PortableBundleError::SemanticRecoveryFailed(e.to_string()))?;

            let scores = if let Some(round) = &before_room.active_round {
                let recent_authors: Vec<&str> = before_room
                    .messages
                    .iter()
                    .rev()
                    .take(bundle.floor_policy.recency_turn_window)
                    .map(|m| m.author_id.as_str())
                    .collect();
                let mut rows = Vec::with_capacity(round.slot_ids.len());
                for sid in &round.slot_ids {
                    if let Some(slot) = before_room.active_slots.get(sid) {
                        let pen = if recent_authors.contains(&slot.agent_id.as_str()) {
                            bundle.floor_policy.recency_penalty_tenths
                        } else {
                            0
                        };
                        let (raw_s, fin_s) = match &slot.state {
                            BidSlotState::Score { score_tenths, .. } => {
                                (Some(*score_tenths), Some(score_tenths.saturating_sub(pen)))
                            }
                            _ => (None, None),
                        };
                        rows.push(RoundBidScoreSummaryV1 {
                            slot_id: slot.slot_id.clone(),
                            agent_id: slot.agent_id.clone(),
                            raw_score_tenths: raw_s,
                            recency_penalty_tenths: if raw_s.is_some() { pen } else { 0 },
                            final_score_tenths: fin_s,
                            threshold_tenths: round.threshold_tenths,
                            is_winner: slot.slot_id == award.winning_slot_id,
                        });
                    }
                }
                rows
            } else {
                Vec::new()
            };

            (
                Some(project_recovered_history_entry(ce)),
                Some(hex::encode(parent_ref.to_canonical_bytes())),
                Some(project_recovered_history_entry(prod)),
                Some(award),
                Some(ord_count),
                Some(before_room.floor.consecutive_bots),
                scores,
            )
        } else {
            (None, None, None, None, None, None, Vec::new())
        };

        let semantic_matches = match (&dir_snap.observed, &dir_snap.focus, &rederived_award) {
            (None, None, None) => observe_entries.is_empty(),
            (Some(obs), focus_opt, Some(award)) => {
                let obs_ok = obs.source_posture == "ticketed_receipt"
                    && obs.winner_agent_id == award.winner_agent_id
                    && obs.lease_id == award.lease_id
                    && obs.round_id == award.round_id
                    && obs.winning_slot_id == award.winning_slot_id
                    && obs.epoch == award.epoch;
                let foc_ok = focus_opt.as_ref().is_none_or(|f| {
                    f.winner_agent_id == award.winner_agent_id
                        && f.lease_id == award.lease_id
                        && f.consumed_observation_id == obs.observation_id
                        && f.award_observation_digest_hex == obs.bound_envelope_digest_hex
                });
                obs_ok && foc_ok && observe_entries.len() == 1
            }
            _ => false,
        };

        let semantic_report = SemanticEvidenceRecoveryReportV1 {
            recovered_from_original_wal: true,
            simulation_rules_reexecuted: false,
            recovered_submission_envelope_count: recovered_envelope_count,
            recovered_provenance_entry_count: provenance_entries.len(),
            recovered_receipt_correlation_count: receipt_correlations.len(),
            recovered_chat_frontier_tick: U64Str(rec_chat_tick.as_u64()),
            recovered_chat_state_root_hex: hex32(&rec_chat_root),
            recovered_director_frontier_tick: U64Str(rec_dir_tick.as_u64()),
            recovered_director_state_root_hex: hex32(&rec_dir_root),
            causal_history_completeness: "Established".to_owned(),
            recovered_causal_chain: RecoveredCausalFocusChainV1 {
                focus: dir_snap.focus,
                observed_award: dir_snap.observed,
                director_consumer_entry: proj_consumer,
                cited_chat_parent_ref_hex: cited_hex,
                chat_producer_entry: proj_producer,
                rederived_chat_award: rederived_award,
                resolved_bid_round_ordinal: ord_opt,
                consecutive_bots_before: consec_opt,
                round_bid_scores: bid_scores,
                history_completeness: "Established".to_owned(),
                in_memory_wal_fresh_restore_verified: true,
                semantic_award_matches_rederived_parent: semantic_matches,
            },
        };

        // ---------------------------------------------------------------------
        // PROPERTY 4: Resumable Writer Recovery Posture (explicitly separate!)
        // ---------------------------------------------------------------------
        let unestablished_count = restored_host
            .runtime()
            .admission_coverage_unestablished()
            .len();
        let writer_report = ResumableWriterPostureReportV1 {
            posture: "out_of_scope_read_only_verifier".to_owned(),
            unestablished_writer_worldline_count: unestablished_count,
            crate_private_seams: vec![
                "WorldlineRuntime::attest_complete_witnessed_submissions (pub(crate) in warp-core 845b531)".to_owned(),
                "TrustedRuntimeWal::last_synced_commit_digest (private in warp-core 845b531)".to_owned(),
                "TrustedRuntimeWalConfig::from_in_memory_store (absent; in_memory() starts empty, filesystem() requires std::fs)".to_owned(),
            ],
        };

        let _ = CAUSAL_TICK_RECEIPT_REF_LEN;
        let full_report = FourPropertyPortabilityReportV1 {
            bundle_digest_hex: hex32(bundle_digest.as_bytes()),
            bundle_byte_len: bytes.len(),
            bridge_diagnostics_present: bundle.optional_bridge_diagnostics.is_some(),
            wal_structural_validity: structural_report,
            acknowledgment_coverage: ack_report,
            semantic_evidence_recovery: semantic_report,
            resumable_writer_recovery: writer_report,
        };

        Ok((restored_host, full_report))
    }
}

/// Paginates `causal_receipt_history` across all cursor pages at a fixed `basis_frontier_tick` (`R-7`).
///
/// # Errors
///
/// Returns an error string if any page fails, is not `Established`, stalls on `next_cursor`, or exceeds `max_entries`.
pub fn collect_all_causal_receipt_entries(
    host: &mut TrustedRuntimeHost,
    worldline_id: WorldlineId,
    basis_frontier_tick: WorldlineTick,
    page_size: usize,
    max_entries: usize,
) -> Result<Vec<CausalReceiptHistoryEntry>, String> {
    let mut all_entries: Vec<CausalReceiptHistoryEntry> = Vec::new();
    let mut cursor = None;
    let mut pages_fetched: usize = 0;
    loop {
        pages_fetched = pages_fetched.saturating_add(1);
        if pages_fetched > max_entries.saturating_add(2) {
            return Err("causal_receipt_history pagination exceeded max page bound".to_owned());
        }
        let page = host
            .app()
            .causal_receipt_history(CausalReceiptHistoryRequest {
                worldline_id,
                basis_frontier_tick,
                direction: CausalReceiptHistoryDirection::OldestFirst,
                page_size,
                cursor: cursor.clone(),
            })
            .map_err(|e| e.to_string())?;
        if page.completeness != CausalReceiptHistoryCompleteness::Established {
            return Err(format!(
                "causal_receipt_history completeness not Established: {:?}",
                page.completeness
            ));
        }
        if page.entries.is_empty() && page.next_cursor.is_some() {
            return Err("causal_receipt_history returned empty page with Some(next_cursor)".to_owned());
        }
        if all_entries.len().saturating_add(page.entries.len()) > max_entries {
            return Err(format!(
                "causal_receipt_history entries exceeded limit {max_entries}"
            ));
        }
        all_entries.extend(page.entries);
        match page.next_cursor {
            None => break,
            Some(next) => {
                if cursor.as_ref() == Some(&next) {
                    return Err("causal_receipt_history cursor stalled without advancing".to_owned());
                }
                cursor = Some(next);
            }
        }
    }
    Ok(all_entries)
}

/// Runs a self-contained Scene 04 honest export and returns canonical CBOR bundle bytes.
///
/// # Errors
///
/// Returns [`PortableBundleError`] if export fails.
pub fn build_honest_scene_04_bundle_bytes() -> Result<Vec<u8>, PortableBundleError> {
    let mut producer = TrustedGateA1Host::boot_default_two_worlds(DEFAULT_VERIFY_SESSION_ID)
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    let (_, award_ref) = producer
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    let (_, award_bytes) = producer
        .export_ticketed_bound_award(0, "req-scene-04-export", award_ref)
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    producer
        .observe_director_award_with_verified_parent(
            &award_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    producer
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    let bundle = PresentationEvidenceBundleV1::export_from_trusted_host(
        &producer,
        Some(BridgeDiagnosticsSectionV1 {
            delivery_summary: "honest Scene 04 ticketed courier delivery".to_owned(),
            delivery_attempt_count: 1,
        }),
    )?;
    bundle.to_canonical_cbor()
}
