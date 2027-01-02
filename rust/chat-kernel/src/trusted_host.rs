//! Private runtime-owner adapter wrapping one real `warp_core::TrustedRuntimeHost` (`workers(1)`)
//! with an in-memory runtime WAL and two registered worldlines (`W_chat` + `W_director`)
//! (`flyingrobots/desk#130`, Gate A.1 `A.1.0–A.1.3`).
//!
//! Enforces strict runtime-owner encapsulation:
//! - `TrustedRuntimeHost` is stored in a **private** struct field; no external caller can obtain
//!   mutable host authority, supply synthetic `OpticAdmissionTicket`s, or invoke unrestricted
//!   host commands.
//! - Both `W_chat` and `W_director` are registered in `WorldlineRuntime` with separate `WarpId`s,
//!   separate genesis `WorldlineState`s, and separate default `WriterHead`s **before** calling
//!   `enable_in_memory_runtime_wal()`.
//! - Both `chat_contract_package()` and `director_contract_package()` are installed through
//!   `register_contract_package(...)`, and every mutation goes strictly through:
//!   `submit_intent_with_runtime_wal_ack` -> `admit_installed_contract_submission` -> `tick_once`.

mod boot;
mod contracts;
mod self_check;
mod stepping;

#[cfg(test)]
mod session_binding;

use serde::{Deserialize, Serialize};
use warp_core::{Hash, InstalledContractPackageRecord, TrustedRuntimeHost, WarpId, WorldlineId};

use crate::bootstrap::IdAllocator;
use crate::director::{DirectorConfigV1, DirectorSnapshotV1};
use crate::evidence::EvidenceLedger;
use crate::ids::{U64Str, hex32};
use crate::policy::FloorPolicy;

pub(crate) use self::contracts::build_fresh_host_engine;
pub use self::contracts::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    CONTRACT_CMD_DIRECTOR_ADVANCE_TIME, CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD,
    DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX, DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX,
    chat_contract_package, director_contract_package,
};

/// Receipt summary for one ticketed submission admitted through [`TrustedGateA1Host`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketedMutationReceiptV1 {
    /// Target human-readable branch (`"w0"` or `"w_director"`).
    pub branch: String,
    /// Target 32-byte `WorldlineId` in 64-char hex.
    pub worldline_id_hex: String,
    /// Witnessed Echo `submission_id` in 64-char hex.
    pub submission_id_hex: String,
    /// Content-addressed `ingress_id` in 64-char hex.
    pub ingress_id_hex: String,
    /// Host-derived admission `ticket_digest` in 64-char hex.
    pub ticket_digest_hex: String,
    /// True if observed `IntentOutcome::Pending { ticketed_ingress_id: None }` BEFORE staging!
    pub pending_before_staging: bool,
    /// True if observed `IntentOutcome::Pending { ticketed_ingress_id: Some(_) }` AFTER staging!
    pub staged_before_tick: bool,
    /// True if observed `IntentOutcome::Applied` AFTER `tick_once()`!
    pub applied_after_tick: bool,
    /// Worldline frontier tick after the commit.
    pub worldline_tick_after: U64Str,
    /// Global runtime commit tick.
    pub commit_global_tick: U64Str,
    /// Snapshot commit hash in 64-char hex.
    pub commit_hash_hex: String,
    /// Post-commit `state_root` in 64-char hex.
    pub post_state_root_hex: String,
    /// `TickReceipt::digest()` in 64-char hex.
    pub receipt_content_digest_hex: String,
    /// Full canonical 176-byte `CausalTickReceiptRef` in 352-char hex.
    pub causal_receipt_ref_hex: String,
}

/// Typed errors emitted by [`TrustedGateA1Host`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrustedHostError {
    /// Host initialization, package installation, or WAL enablement failed.
    Bootstrap(String),
    /// Witnessed submission failed WAL intake.
    SubmissionFailed(String),
    /// Host-derived contract admission refused the submission (e.g. uninstalled `op_id` or wrong `IntentKind`).
    AdmissionRefused(String),
    /// Duplicate submission detected (`handle.duplicate == true`); returned without blind restaging.
    DuplicateSubmission {
        /// Existing `submission_id` in hex.
        submission_id_hex: String,
    },
    /// Scheduler `tick_once` or outcome correlation failed.
    ExecutionFailed(String),
    /// Domain room preparation failed.
    Kernel(String),
}

impl core::fmt::Display for TrustedHostError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Bootstrap(detail) => write!(f, "trusted host bootstrap failed: {detail}"),
            Self::SubmissionFailed(detail) => {
                write!(f, "witnessed wal submission failed: {detail}")
            }
            Self::AdmissionRefused(detail) => write!(f, "contract admission refused: {detail}"),
            Self::DuplicateSubmission { submission_id_hex } => {
                write!(f, "duplicate submission not restaged: {submission_id_hex}")
            }
            Self::ExecutionFailed(detail) => write!(f, "trusted host execution failed: {detail}"),
            Self::Kernel(detail) => write!(f, "domain kernel preparation failed: {detail}"),
        }
    }
}

impl std::error::Error for TrustedHostError {}

/// Encapsulated runtime-owner adapter holding one private [`TrustedRuntimeHost`] (`workers(1)`),
/// an active in-memory runtime WAL, and registered worldlines (`W_chat` and optionally `W_director`).
pub struct TrustedGateA1Host {
    /// Strictly private Echo `TrustedRuntimeHost` — never exposed mutably outside this module!
    pub(super) host: TrustedRuntimeHost,
    pub(super) chat_worldline_id: WorldlineId,
    pub(super) chat_warp_id: WarpId,
    pub(super) chat_branch_name: String,
    pub(super) participant_ids: Vec<String>,
    pub(super) policy: FloorPolicy,
    pub(super) chat_ids: IdAllocator,
    pub(super) chat_ledger: EvidenceLedger,
    pub(super) chat_last_time_ms: u64,
    pub(super) chat_cut_count: usize,
    pub(super) chat_roots_by_cut: Vec<String>,
    pub(super) chat_package_record: InstalledContractPackageRecord,
    pub(super) director_worldline_id: Option<WorldlineId>,
    pub(super) director_warp_id: Option<WarpId>,
    pub(super) director_config: Option<DirectorConfigV1>,
    pub(super) director_package_record: Option<InstalledContractPackageRecord>,
    /// Retained ticketed mutation receipts in global execution order.
    pub(super) ticketed_receipts: Vec<TicketedMutationReceiptV1>,
}

impl TrustedGateA1Host {
    /// Returns `true` iff the in-memory runtime WAL is active on the private `TrustedRuntimeHost`.
    #[must_use]
    pub fn is_in_memory_wal_active(&self) -> bool {
        self.host.runtime_wal().is_some()
    }

    /// Returns the number of WAL frames and committed WAL transactions currently retained in memory.
    #[must_use]
    pub fn wal_frame_and_commit_counts(&self) -> (usize, usize) {
        self.host
            .runtime_wal()
            .map_or((0, 0), |wal| (wal.frames().len(), wal.commits().len()))
    }

    /// Returns `W_chat`'s `WorldlineId`.
    #[must_use]
    pub const fn chat_worldline_id(&self) -> WorldlineId {
        self.chat_worldline_id
    }

    /// Returns `W_chat`'s `WarpId`.
    #[must_use]
    pub const fn chat_warp_id(&self) -> WarpId {
        self.chat_warp_id
    }

    /// Returns `W_director`'s `WorldlineId` when configured.
    #[must_use]
    pub const fn director_worldline_id(&self) -> Option<WorldlineId> {
        self.director_worldline_id
    }

    /// Returns `W_director`'s `WarpId` when configured.
    #[must_use]
    pub const fn director_warp_id(&self) -> Option<WarpId> {
        self.director_warp_id
    }

    /// Returns `W_director`'s configuration when configured.
    #[must_use]
    pub const fn director_config(&self) -> Option<&DirectorConfigV1> {
        self.director_config.as_ref()
    }

    /// Returns installed package IDs `(chat_package_id_hex, director_package_id_hex)`.
    #[must_use]
    pub fn installed_package_ids_hex(&self) -> (String, Option<String>) {
        (
            hex32(self.chat_package_record.package_id.as_bytes()),
            self.director_package_record
                .as_ref()
                .map(|r| hex32(r.package_id.as_bytes())),
        )
    }

    /// Returns all committed `W_chat` per-cut `state_root` hashes in cut order (`0..=tip`).
    #[must_use]
    pub fn chat_roots_by_cut(&self) -> &[String] {
        &self.chat_roots_by_cut
    }

    /// Returns all retained ticketed mutation receipts in execution order.
    #[must_use]
    pub fn ticketed_receipts(&self) -> &[TicketedMutationReceiptV1] {
        &self.ticketed_receipts
    }

    pub(crate) const fn inner_host(&self) -> &TrustedRuntimeHost {
        &self.host
    }

    /// Read-only access to the underlying [`TrustedRuntimeHost`] for `test-fault-harness` provenance audits (`INV-30`).
    #[cfg(feature = "test-fault-harness")]
    #[must_use]
    pub const fn runtime_host(&self) -> &TrustedRuntimeHost {
        &self.host
    }

    pub(crate) fn inner_host_mut(&mut self) -> &mut TrustedRuntimeHost {
        &mut self.host
    }

    pub(crate) fn participant_ids(&self) -> &[String] {
        &self.participant_ids
    }

    pub(crate) fn chat_branch_name(&self) -> &str {
        &self.chat_branch_name
    }

    pub(crate) const fn policy(&self) -> &FloorPolicy {
        &self.policy
    }

    /// Reads `W_chat`'s current `state_root` directly from `WorldlineRuntime`.
    #[must_use]
    pub fn current_chat_state_root(&self) -> Hash {
        self.host
            .runtime()
            .worldlines()
            .get(&self.chat_worldline_id)
            .map_or([0_u8; 32], |rt| rt.state().state_root())
    }

    /// Reads `W_director`'s current `state_root` directly from `WorldlineRuntime`.
    #[must_use]
    pub fn current_director_state_root(&self) -> Option<Hash> {
        let wl = self.director_worldline_id?;
        self.host
            .runtime()
            .worldlines()
            .get(&wl)
            .map(|rt| rt.state().state_root())
    }

    /// Reads `W_director`'s current typed [`DirectorSnapshotV1`] from `WorldlineRuntime`.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if `W_director` is not configured or atom decoding fails.
    pub fn current_director_snapshot(&self) -> Result<DirectorSnapshotV1, TrustedHostError> {
        let wl = self
            .director_worldline_id
            .ok_or_else(|| TrustedHostError::Kernel("W_director not configured".to_owned()))?;
        let wid = self
            .director_warp_id
            .ok_or_else(|| TrustedHostError::Kernel("W_director warp_id missing".to_owned()))?;
        let cfg = self
            .director_config
            .as_ref()
            .ok_or_else(|| TrustedHostError::Kernel("W_director config missing".to_owned()))?;
        let state = self
            .host
            .runtime()
            .worldlines()
            .get(&wl)
            .ok_or_else(|| TrustedHostError::Kernel("W_director frontier missing".to_owned()))?
            .state();
        let store = state
            .warp_state()
            .store(&wid)
            .ok_or_else(|| TrustedHostError::Kernel("W_director store missing".to_owned()))?;
        DirectorSnapshotV1::read_from_store(store, &cfg.cue_id)
            .map_err(|e| TrustedHostError::Kernel(e.to_string()))
    }
}
