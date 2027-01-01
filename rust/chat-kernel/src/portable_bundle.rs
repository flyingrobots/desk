//! Portable canonical CBOR evidence bundle (`desk.exp.presentation_bundle/v1`) and 4-property
//! cross-instance read-only WAL recovery (`flyingrobots/desk#132`, Gate A.1 `A.1.6`).

#![deny(clippy::arithmetic_side_effects)]

mod bundle_manifest;
mod cbor_bounds;
mod cbor_codec;
mod export;
mod portability_report;
mod recover_chain;
mod recover_structural;
mod restore_host;

use warp_core::{
    CausalReceiptHistoryCompleteness, CausalReceiptHistoryDirection, CausalReceiptHistoryEntry,
    CausalReceiptHistoryRequest, TrustedRuntimeHost, WorldlineId, WorldlineTick,
};

#[cfg(feature = "demo-kernel")]
use crate::trusted_host::TrustedGateA1Host;
#[cfg(feature = "demo-kernel")]
use warp_core::IngressCausalParent;

pub use self::bundle_manifest::{
    AcknowledgmentBoundaryV1, BridgeDiagnosticsSectionV1, BundleContractIdentityV1,
    BundleWorldlineManifestV1, PortableWalCommitV1, PortableWalFrameV1,
    PresentationEvidenceBundleV1,
};
pub use self::portability_report::{
    AcknowledgmentCoverageReportV1, FourPropertyPortabilityReportV1, RecoveredCausalFocusChainV1,
    ResumableWriterPostureReportV1, SemanticEvidenceRecoveryReportV1,
    WalStructuralValidityReportV1,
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
    /// Required retained WAL material was omitted or digest-truncated (`INCOMPLETE`, `P04`).
    MissingRetainedMaterial {
        /// Exact missing WAL coordinate (`submission:<hex>` or `tx:<hex>/lsn:<n>`).
        coordinate: String,
        /// Actionable explanation of the missing retained transition or envelope.
        detail: String,
    },
    /// Exported manifest frontier/root/commit disagreed with WAL-recovered provenance (`P07`).
    ManifestTipMismatch {
        /// Worldline label (`"chat_worldline"` or `"director_worldline"`).
        worldline: &'static str,
        /// Mismatched manifest field (`"tip_frontier_tick"`, `"tip_state_root"`, `"tip_commit_hash"`).
        field: &'static str,
        /// Value claimed in the exported bundle manifest.
        manifest_value: String,
        /// Value reconstructed directly from WAL provenance.
        recovered_value: String,
    },
    /// Producer omitted acknowledgment handle/receipt testimony on a non-empty clean WAL (`INCOMPLETE`, `P08`).
    AbsentAcknowledgmentTestimony(String),
    /// Property 2 failure: producer-supplied `acknowledged_commit_digests` omitted a committed WAL marker (`P08`).
    UnacknowledgedCommitMarker {
        /// 0-based commit index in `wal_commits`.
        commit_index: usize,
        /// Unacknowledged `commit_digest` in 64-char hex.
        commit_digest_hex: String,
    },
    /// Property 2 failure: accepted submission or receipt was outside the acknowledged boundary or ACK testimony was contradictory.
    UnacknowledgedSubmissionOrReceipt(String),
    /// Property 3 failure: fresh-host causal restoration or semantic parent derivation failed.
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
            } => write!(
                f,
                "bundle collection '{field}' length {actual} exceeds {limit}"
            ),
            Self::CanonicalCodec(detail) => {
                write!(f, "canonical cbor bundle codec failure: {detail}")
            }
            Self::UnsupportedSchemaVersion(ver) => {
                write!(
                    f,
                    "unsupported presentation bundle schema or echo revision: {ver}"
                )
            }
            Self::ExportPreconditionFailed(detail) => {
                write!(f, "bundle export precondition failed: {detail}")
            }
            Self::WalStructuralInvalid(detail) => {
                write!(f, "wal structural validation failed: {detail}")
            }
            Self::MissingRetainedMaterial { coordinate, detail } => {
                write!(f, "missing retained wal material at {coordinate}: {detail}")
            }
            Self::ManifestTipMismatch {
                worldline,
                field,
                manifest_value,
                recovered_value,
            } => write!(
                f,
                "manifest {worldline}.{field} ({manifest_value}) disagreed with recovered wal provenance ({recovered_value})"
            ),
            Self::AbsentAcknowledgmentTestimony(detail) => {
                write!(f, "absent producer acknowledgment testimony: {detail}")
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

pub(crate) struct StructuralWalRecoveryOutcome {
    pub(crate) restored_host: TrustedRuntimeHost,
    pub(crate) portability_report: FourPropertyPortabilityReportV1,
    pub(crate) ack_issue: Option<PortableBundleError>,
}

pub(crate) struct VerifierWalRecoveryOutcome {
    pub(crate) restored_host: TrustedRuntimeHost,
    pub(crate) structural_report: WalStructuralValidityReportV1,
    pub(crate) ack_report: AcknowledgmentCoverageReportV1,
    pub(crate) ack_issue: Option<PortableBundleError>,
}

impl PresentationEvidenceBundleV1 {
    /// Decodes `bytes`, verifies all 4 cross-instance WAL portability properties, and fails closed
    /// on missing ACK testimony or if recovered `W_director` state contradicts `derive_floor_award`.
    ///
    /// # Errors
    ///
    /// Returns [`PortableBundleError`] on schema, structural WAL, ACK, or semantic mismatch.
    pub fn decode_and_recover_read_only(
        bytes: &[u8],
    ) -> Result<(TrustedRuntimeHost, FourPropertyPortabilityReportV1), PortableBundleError> {
        let outcome = Self::decode_and_recover_split_ack(bytes)?;
        if let Some(ack_err) = outcome.ack_issue {
            return Err(ack_err);
        }
        if !outcome
            .portability_report
            .semantic_evidence_recovery
            .recovered_causal_chain
            .semantic_award_matches_rederived_parent
        {
            return Err(PortableBundleError::SemanticRecoveryFailed(
                "recovered W_director ObservedFloorAward / FocusLease contradicted rederived W_chat FloorAwardV1".to_owned(),
            ));
        }
        Ok((outcome.restored_host, outcome.portability_report))
    }

    /// Pure structural WAL + manifest-tip recovery entry point used by `verifier` Check 2 (`R2-1`, `F-1`).
    ///
    /// Strictly omits cross-worldline parent lookup and `derive_floor_award` so semantic contradictions
    /// (non-award `W_chat` ticks, invented parent refs, or `W_director` self-parents on a `Clean` WAL)
    /// never fail Check 2 or suppress Check 4/5 replay (`INV-09`, `INV-10`, `INV-16`).
    pub(crate) fn decode_and_recover_structural_for_verifier(
        bytes: &[u8],
    ) -> Result<VerifierWalRecoveryOutcome, PortableBundleError> {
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
        let (scan, submissions_idx, structural_report, ack_report, ack_issue) =
            recover_structural::verify_structural_and_ack(&bundle)?;
        let restored = restore_host::restore_fresh_host_from_wal(&bundle, &scan, &submissions_idx)?;
        recover_chain::verify_manifest_tips_against_restored_host(&bundle, &restored)?;
        Ok(VerifierWalRecoveryOutcome {
            restored_host: restored.restored_host,
            structural_report,
            ack_report,
            ack_issue,
        })
    }

    /// Internal WAL recovery entry point assembling all 4 portability properties while keeping
    /// acknowledgment evidence non-fatal until inspected (`P08`).
    pub(crate) fn decode_and_recover_split_ack(
        bytes: &[u8],
    ) -> Result<StructuralWalRecoveryOutcome, PortableBundleError> {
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
        let (scan, submissions_idx, structural_report, ack_report, ack_issue) =
            recover_structural::verify_structural_and_ack(&bundle)?;
        let restored = restore_host::restore_fresh_host_from_wal(&bundle, &scan, &submissions_idx)?;
        let (restored_host, portability_report) = recover_chain::assemble_four_property_report(
            &bundle,
            bytes,
            structural_report,
            ack_report,
            restored,
        )?;
        Ok(StructuralWalRecoveryOutcome {
            restored_host,
            portability_report,
            ack_issue,
        })
    }
}

/// Paginates `causal_receipt_history` across all cursor pages at a fixed `basis_frontier_tick` (`R-7`, `P06`).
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
    let effective_page_size = page_size.max(1);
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
                page_size: effective_page_size,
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
            return Err(
                "causal_receipt_history returned empty page with Some(next_cursor)".to_owned(),
            );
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
                    return Err(
                        "causal_receipt_history cursor stalled without advancing".to_owned()
                    );
                }
                cursor = Some(next);
            }
        }
    }
    Ok(all_entries)
}

/// Runs a self-contained Scene 04 honest export and returns canonical CBOR bundle bytes (`demo-kernel` only; excluded from `pkg-verifier` per `P10`).
///
/// # Errors
///
/// Returns [`PortableBundleError`] if export fails.
#[cfg(feature = "demo-kernel")]
pub fn build_honest_scene_04_bundle_bytes() -> Result<Vec<u8>, PortableBundleError> {
    let mut producer = TrustedGateA1Host::boot_default_two_worlds(DEFAULT_VERIFY_SESSION_ID)
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    let (_, award_ref) = producer
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| PortableBundleError::ExportPreconditionFailed(e.to_string()))?;
    let (_, award_bytes) = producer
        .export_ticketed_bound_award(0, "req-scene-04-verify", award_ref)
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
            delivery_summary: "honest_scene_04_reference_export".to_owned(),
            delivery_attempt_count: 1,
        }),
    )?;
    bundle.to_canonical_cbor()
}
