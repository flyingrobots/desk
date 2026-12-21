//! Four-property cross-instance WAL portability report structures (`FourPropertyPortabilityReportV1`).

#![deny(clippy::arithmetic_side_effects)]

use serde::{Deserialize, Serialize};

use crate::director::{FocusLeaseV1, ObservedFloorAwardV1};
use crate::ids::U64Str;
use crate::trusted_causal::{ProjectedCausalHistoryEntryV1, RoundBidScoreSummaryV1};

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

/// Property 2 report: Acknowledgment evidence separated into submission coverage, receipt coverage,
/// producer testimony, independent storage ACK, and durable storage posture (`P08`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcknowledgmentCoverageReportV1 {
    /// False under `warp-core` `845b531` public API: a clean scan and producer-supplied commit list cannot independently establish commit sync ACK (`P08`).
    pub independent_commit_ack_established: bool,
    /// True iff producer-recorded handles and outcomes cover every WAL-recovered accepted submission and decided receipt.
    pub producer_handles_cover_submissions_and_receipts: bool,
    /// Submission coverage classification (`"all_wal_submissions_covered_by_producer_handles"`, `"absent_producer_testimony"`, `"unacknowledged_wal_submissions_present"`, `"contradictory_extra_or_duplicate"`).
    pub submission_coverage: String,
    /// Receipt coverage classification (`"all_wal_receipts_covered_by_producer_outcomes"`, `"absent_producer_testimony"`, `"unacknowledged_wal_receipts_present"`, `"contradictory_extra_or_duplicate"`).
    pub receipt_coverage: String,
    /// Producer testimony status (`"consistent"`, `"absent"`, `"unacknowledged_gap"`, `"contradictory"`).
    pub producer_testimony_status: String,
    /// Independent storage commit acknowledgment status (`"unknown_in_public_api"` or `"producer_self_reported_only_not_independent"`).
    pub independent_commit_ack_status: String,
    /// Durable storage posture (`"in_memory_only_no_filesystem_durability"`).
    pub durable_storage_posture: String,
    /// Always `true`: documents that `RecoveryTailPosture::Clean` only proves absence of uncommitted tail frames.
    pub tail_posture_alone_insufficient: bool,
    /// Backing WAL store kind (`"in_memory"`).
    pub wal_store_kind: String,
    /// Observed `WalDurabilityMode`s on commits (`["Buffered"]` for `InMemoryWalStore`).
    pub observed_durability_modes: Vec<String>,
    /// False for `InMemoryWalStore` (proves in-memory ordering, never OS `fsync` disk persistence).
    pub strict_filesystem_sync_claimed: bool,
    /// Count of WAL-committed transactions scanned.
    pub committed_transaction_count: usize,
    /// Count of producer-reported commit digests in `acknowledgment_boundary.acknowledged_commit_digests` (`0` in honest exports).
    pub producer_reported_commit_digest_count: usize,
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
