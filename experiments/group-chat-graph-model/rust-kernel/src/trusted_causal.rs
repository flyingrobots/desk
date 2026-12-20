//! Cross-worldline `CausalTickReceiptRef` parent attachment, `causal_receipt_history` verification,
//! and fresh-host in-memory WAL recovery (`flyingrobots/desk#131`, Gate A.1 `A.1.4–A.1.5`).

use serde::{Deserialize, Serialize};
use warp_core::{
    CausalReceiptHistoryCompleteness, CausalReceiptHistoryCursor, CausalReceiptHistoryDirection,
    CausalReceiptHistoryEntry, CausalReceiptHistoryObstruction, CausalReceiptHistoryPage,
    CausalReceiptHistoryRequest, CausalTickReceiptRef, GlobalTick, InboxPolicy,
    IngressCausalParent, IngressIdentityVersion, InstalledInvocationEvidence, PlaybackMode,
    ProvenanceStore, TickCommitStatus, TickReceiptDisposition, TrustedRuntimeHost,
    TrustedRuntimeWalRecovery, WarpTickPatchV1, WorldlineId, WorldlineRuntime, WorldlineState,
    WorldlineTick, WriterHead, WriterHeadKey,
    causal_wal::{
        AffectedFrontier, AffectedFrontierKind, Lsn, PayloadCodecId, PayloadSchemaId,
        RecoveredReceiptIndex, RecoveryAccessMode, RecoveryTailPosture, SubmissionAcceptanceRecord,
        TickReceiptRecord, WalAppendAuthority, WalDurabilityMode, WalReceiptCorrelationRecord,
        WalRecordKind, WalRecoveryIndexError, WalRuntimeStateDeltaRecord, WalSegmentId,
        WalTickDecision, WalTransactionBuilder, WalTransactionId, WalTransactionKind,
        WriterEpochId, build_submission_acceptance_transaction, build_tick_transaction,
        recover_from_frames_and_commits, recover_receipt_index, recover_submission_index,
    },
    make_head_id,
};

use crate::award_law::{
    AppliedAwardTransition, BoundFloorAwardEnvelopeV1, CONTRACT_CMD_RESOLVE_BIDS,
    DIRECTOR_REQUEST_BINDING_SCHEMA_V1, DirectorRequestBindingV1, FloorAwardV1, derive_floor_award,
};
use crate::bootstrap::{bootstrap_room_engine, default_room_participants};
use crate::cbor_atoms::BidSlotState;
use crate::director::{
    DirectorObserveAwardVars, FocusLeaseV1, OP_DIRECTOR_OBSERVE_AWARD, ObservedFloorAwardV1,
    build_director_genesis_store, director_root_node_id, make_director_ingress,
};
use crate::fixtures::build_wallet_walkthrough_universe;
use crate::ids::{U64Str, hex32};
use crate::room_view::RoomSnapshot;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};
use crate::trusted_host::{
    TicketedMutationReceiptV1, TrustedGateA1Host, build_fresh_host_engine, chat_contract_package,
    director_contract_package,
};

/// Typed errors emitted during cross-worldline `CausalTickReceiptRef` verification and WAL recovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrustedCausalError {
    /// Missing or invalid `W_director` worldline configuration.
    DirectorUnavailable(String),
    /// Missing or inactive in-memory runtime WAL.
    RuntimeWalUnavailable,
    /// `TrustedRuntimeWal::recover_read_only()` failed or left uncommitted/missing material.
    WalRecoveryFailed(String),
    /// Accepted submission lacked canonical witnessed envelope material (`missing_submission_envelopes`).
    MissingSubmissionEnvelopes {
        /// Count of submissions missing canonical envelope bytes.
        missing_count: usize,
    },
    /// Decided receipt lacked replayable runtime state delta (`missing_runtime_state_deltas`).
    MissingRuntimeStateDeltas {
        /// Count of receipts missing replayable state delta bytes.
        missing_count: usize,
    },
    /// Cited `CausalTickReceiptRef` parent was absent, non-unique, or unresolved on `W_chat`.
    InvalidCausalParent(String),
    /// `TrustedRuntimeApp::causal_receipt_history` returned a typed obstruction or incomplete page.
    ReceiptHistoryObstructed(String),
    /// Retained `W_chat` provenance replay or `derive_floor_award` failed.
    ParentAwardDerivationFailed(String),
    /// Payload `FloorAwardV1` disagreed with `derive_floor_award` re-evaluated on the cited parent transition.
    SemanticParentMismatch {
        /// Field that disagreed (`"winner_agent_id"`, `"canonical_cbor"`, `"round_ordinal"`, etc.).
        field: &'static str,
        /// Expected value derived from retained `W_chat` parent transition.
        expected: String,
        /// Claimed value inside submitted `BoundFloorAwardEnvelopeV1`.
        observed: String,
    },
    /// Fresh-host restoration failed or diverged from live host evidence.
    FreshHostRestoreFailed(String),
    /// Duplicate witnessed submission detected without blind restaging.
    DuplicateSubmission {
        /// Existing `submission_id` in hex.
        submission_id_hex: String,
    },
    /// Underlying `TrustedGateA1Host` admission/execution failed.
    HostExecution(String),
}

impl core::fmt::Display for TrustedCausalError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::DirectorUnavailable(detail) => {
                write!(f, "director worldline unavailable: {detail}")
            }
            Self::RuntimeWalUnavailable => write!(f, "in-memory runtime wal unavailable"),
            Self::WalRecoveryFailed(detail) => write!(f, "wal recovery failed: {detail}"),
            Self::MissingSubmissionEnvelopes { missing_count } => write!(
                f,
                "wal recovery missing {missing_count} witnessed submission envelopes"
            ),
            Self::MissingRuntimeStateDeltas { missing_count } => write!(
                f,
                "wal recovery missing {missing_count} replayable runtime state deltas"
            ),
            Self::InvalidCausalParent(detail) => write!(f, "invalid causal parent: {detail}"),
            Self::ReceiptHistoryObstructed(detail) => {
                write!(f, "causal receipt history obstructed: {detail}")
            }
            Self::ParentAwardDerivationFailed(detail) => {
                write!(f, "parent floor award derivation failed: {detail}")
            }
            Self::SemanticParentMismatch {
                field,
                expected,
                observed,
            } => write!(
                f,
                "semantic parent mismatch on '{field}': expected '{expected}', observed '{observed}'"
            ),
            Self::FreshHostRestoreFailed(detail) => {
                write!(f, "fresh-host wal restoration failed: {detail}")
            }
            Self::DuplicateSubmission { submission_id_hex } => {
                write!(f, "duplicate submission not restaged: {submission_id_hex}")
            }
            Self::HostExecution(detail) => write!(f, "trusted host execution failed: {detail}"),
        }
    }
}

impl std::error::Error for TrustedCausalError {}

/// Live inspection record captured when the interactive Lying Bridge control attempts to deliver
/// a genuine Codex `CausalTickReceiptRef` parent paired with a canonical payload naming `"agy"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyingBridgeAttemptReportV1 {
    /// True iff the cited 176-byte `CausalTickReceiptRef` resolved cleanly in `W_chat`'s `causal_receipt_history` (GREEN check).
    pub native_parent_resolved_green: bool,
    /// Resolved 176-byte `CausalTickReceiptRef` in 352-char hex.
    pub cited_parent_receipt_ref_hex: String,
    /// `W_chat` frontier tick of the cited parent (`16`).
    pub cited_parent_chat_tick_after: u64,
    /// `W_chat` commit hash of the cited parent in 64-char hex.
    pub cited_parent_commit_hash_hex: String,
    /// True iff `derive_floor_award` on the cited parent disagreed with the courier payload (RED check).
    pub semantic_award_mismatch_red: bool,
    /// Actual winner re-derived by `derive_floor_award` on `W_chat` (`"codex"`).
    pub derived_expected_winner: String,
    /// Actual lease ID re-derived by `derive_floor_award` on `W_chat` (`"w0-lease-3"`).
    pub derived_expected_lease_id: String,
    /// False winner claimed inside the lying courier's canonical CBOR payload (`"agy"`).
    pub claimed_payload_winner: String,
    /// True iff the live `W_director` guard withheld focus (`FocusLease == None`) and created zero consumer commit!
    pub live_focus_withheld: bool,
    /// `W_director` frontier tick before and after the rejected lying delivery (must be equal!).
    pub director_tick_unchanged: u64,
    /// Typed error message returned by the live receiving guard.
    pub guard_rejection_reason: String,
}

/// Evaluates a headline lying courier attempt (`winner_agent_id = "agy"`) against `host`'s live
/// fail-closed receiving boundary (`observe_director_award_with_verified_parent`) and returns the
/// structured green-parent / red-award / withheld-focus report without mutating `W_director`.
///
/// # Errors
///
/// Returns an error string only if exporting the baseline honest award fails.
pub fn attempt_live_lying_bridge_on_host(
    host: &mut TrustedGateA1Host,
    codex_award_ref: warp_core::CausalTickReceiptRef,
) -> Result<LyingBridgeAttemptReportV1, String> {
    let dir_wl = host
        .director_worldline_id()
        .ok_or_else(|| "W_director not configured".to_owned())?;
    let dir_tick_before = host
        .inner_host()
        .runtime()
        .worldlines()
        .get(&dir_wl)
        .ok_or_else(|| "missing W_director frontier".to_owned())?
        .frontier_tick()
        .as_u64();

    let chat_page = host
        .query_causal_receipt_history(
            host.chat_worldline_id(),
            codex_award_ref.worldline_tick_after,
            CausalReceiptHistoryDirection::NewestFirst,
            16,
            None,
        )
        .map_err(|e| e.to_string())?;
    let parent_green = chat_page.completeness == CausalReceiptHistoryCompleteness::Established
        && chat_page
            .entries
            .iter()
            .any(|e| e.receipt_ref == codex_award_ref);

    let (honest_bound, _) = host
        .export_ticketed_bound_award(0, "req-lying-bridge-live", codex_award_ref)
        .map_err(|e| e.to_string())?;
    let expected_winner = honest_bound.award.winner_agent_id.clone();
    let expected_lease = honest_bound.award.lease_id.clone();

    let mut lying_bound = honest_bound;
    lying_bound.award.winner_agent_id = "agy".to_owned();
    let lying_cbor = lying_bound.to_canonical_cbor().map_err(|e| e.to_string())?;

    let res = host.observe_director_award_with_verified_parent(
        &lying_cbor,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_award_ref,
        }],
    );
    let (mismatch_red, rejection_reason) = match res {
        Err(TrustedCausalError::SemanticParentMismatch {
            field: "winner_agent_id",
            ref expected,
            ref observed,
        }) if expected == "codex" && observed == "agy" => (
            true,
            format!(
                "SemanticParentMismatch(winner_agent_id: expected '{expected}', observed '{observed}')"
            ),
        ),
        other => {
            return Err(format!(
                "expected SemanticParentMismatch(codex vs agy), got {other:?}"
            ));
        }
    };

    let dir_tick_after = host
        .inner_host()
        .runtime()
        .worldlines()
        .get(&dir_wl)
        .ok_or_else(|| "missing W_director frontier".to_owned())?
        .frontier_tick()
        .as_u64();
    let dir_snap = host
        .current_director_snapshot()
        .map_err(|e| e.to_string())?;
    let withheld = dir_tick_before == dir_tick_after
        && dir_snap.observed.is_none()
        && dir_snap.focus.is_none();

    Ok(LyingBridgeAttemptReportV1 {
        native_parent_resolved_green: parent_green,
        cited_parent_receipt_ref_hex: hex::encode(codex_award_ref.to_canonical_bytes()),
        cited_parent_chat_tick_after: codex_award_ref.worldline_tick_after.as_u64(),
        cited_parent_commit_hash_hex: hex32(&codex_award_ref.commit_hash),
        semantic_award_mismatch_red: mismatch_red,
        derived_expected_winner: expected_winner,
        derived_expected_lease_id: expected_lease,
        claimed_payload_winner: "agy".to_owned(),
        live_focus_withheld: withheld,
        director_tick_unchanged: dir_tick_after,
        guard_rejection_reason: rejection_reason,
    })
}

/// Per-agent bid scoring breakdown reconstructed from `W_chat`'s pre-award room state for Scene 04 inspection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundBidScoreSummaryV1 {
    /// Slot ID (`"w0-round-3-slot-codex"`).
    pub slot_id: String,
    /// Agent ID (`"agy"`, `"codex"`, `"local"`).
    pub agent_id: String,
    /// Raw submitted score in integer tenths (`95`, `88`) or `None` on `Pass`.
    pub raw_score_tenths: Option<u32>,
    /// Applied recency penalty in integer tenths (`20` if spoke in last 2 messages, else `0`).
    pub recency_penalty_tenths: u32,
    /// Final penalized score (`75`, `88`) or `None` on `Pass`.
    pub final_score_tenths: Option<u32>,
    /// Qualifying threshold (`85`).
    pub threshold_tenths: u32,
    /// Whether this slot won the round.
    pub is_winner: bool,
}

/// Serializable projection of one Echo `CausalReceiptHistoryEntry` for inspector & trace artifacts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedCausalHistoryEntryV1 {
    /// Target worldline ID in 64-char hex.
    pub worldline_id_hex: String,
    /// Decided witnessed `submission_id` in 64-char hex.
    pub submission_id_hex: String,
    /// `worldline_tick_after` from `receipt_ref`.
    pub worldline_tick_after: U64Str,
    /// `commit_global_tick` from `receipt_ref`.
    pub commit_global_tick: U64Str,
    /// `commit_hash` in 64-char hex.
    pub commit_hash_hex: String,
    /// `receipt_content_digest` in 64-char hex.
    pub receipt_content_digest_hex: String,
    /// Canonical 176-byte `CausalTickReceiptRef` in 352-char hex.
    pub receipt_ref_hex: String,
    /// Installed contract operation ID, if any.
    pub contract_op_id: Option<u32>,
    /// Canonical cited `CausalTickReceiptRef` parents in 352-char hex.
    pub causal_parent_receipt_refs_hex: Vec<String>,
}

/// End-to-end verified Scene 04 causal provenance chain (`FocusLeaseV1 -> W_director entry -> CausalTickReceiptRef -> W_chat entry -> derive_floor_award -> Codex lease -> Round 3 bids`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedCausalFocusChainV1 {
    /// Committed `FocusLeaseV1` on `W_director` (`None` before both prerequisites hold).
    pub focus: Option<FocusLeaseV1>,
    /// Committed `ObservedFloorAwardV1` on `W_director` (`None` before `observeAward`).
    pub observed_award: Option<ObservedFloorAwardV1>,
    /// Consumer `CausalReceiptHistoryEntry` on `W_director` carrying `IngressCausalParent::TickReceipt`.
    pub director_consumer_entry: Option<ProjectedCausalHistoryEntryV1>,
    /// Canonical 176-byte `CausalTickReceiptRef` parent linking `W_director` -> `W_chat` in 352-char hex.
    pub cited_chat_parent_ref_hex: Option<String>,
    /// Resolved producer `CausalReceiptHistoryEntry` on `W_chat` (`resolveBids` at `worldline_tick_after = 16`).
    pub chat_producer_entry: Option<ProjectedCausalHistoryEntryV1>,
    /// `FloorAwardV1` re-derived directly from `W_chat`'s retained pre/post provenance states.
    pub rederived_chat_award: Option<FloorAwardV1>,
    /// 1-based resolved bid-round ordinal counted from `W_chat`'s retained provenance (`3`).
    pub resolved_bid_round_ordinal: Option<u32>,
    /// Consecutive bot turns in `W_chat`'s pre-award state (`1`).
    pub consecutive_bots_before: Option<u32>,
    /// Round 3 recency-penalized bid breakdown (`Agy 95 - 20 = 75`, `Codex 88 >= 85`, `Local Pass`).
    pub round_bid_scores: Vec<RoundBidScoreSummaryV1>,
    /// Completeness posture reported by `TrustedRuntimeApp::causal_receipt_history` (`"Established"`).
    pub history_completeness: String,
    /// True iff `recover_read_only()` + fresh-host restoration reproduced identical causal history & state roots!
    pub in_memory_wal_fresh_restore_verified: bool,
}

fn project_history_entry(entry: &CausalReceiptHistoryEntry) -> ProjectedCausalHistoryEntryV1 {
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

fn is_applied_resolve_bids(receipt: &warp_core::TickReceipt) -> bool {
    let resolve_a = rule_id_for_name(CMD_RESOLVE_BIDS);
    let resolve_b = rule_id_for_name(CONTRACT_CMD_RESOLVE_BIDS);
    receipt.entries().iter().any(|entry| {
        entry.disposition == TickReceiptDisposition::Applied
            && (entry.rule_id == resolve_a || entry.rule_id == resolve_b)
    })
}

fn extract_round_bid_scores(
    before_room: &RoomSnapshot,
    recency_window: usize,
    recency_penalty_tenths: u32,
    winning_slot_id: &str,
) -> Vec<RoundBidScoreSummaryV1> {
    let Some(round) = &before_room.active_round else {
        return Vec::new();
    };
    let recent_authors: Vec<&str> = before_room
        .messages
        .iter()
        .rev()
        .take(recency_window)
        .map(|m| m.author_id.as_str())
        .collect();

    let mut out = Vec::with_capacity(round.slot_ids.len());
    for slot_id in &round.slot_ids {
        let Some(slot) = before_room.active_slots.get(slot_id) else {
            continue;
        };
        let spoke_recently = recent_authors.contains(&slot.agent_id.as_str());
        let penalty = if spoke_recently {
            recency_penalty_tenths
        } else {
            0
        };
        let (raw_opt, final_opt) = match &slot.state {
            BidSlotState::Score { score_tenths, .. } => (
                Some(*score_tenths),
                Some(score_tenths.saturating_sub(penalty)),
            ),
            BidSlotState::Pass { .. } | BidSlotState::Pending | BidSlotState::TimedOut => {
                (None, None)
            }
        };
        out.push(RoundBidScoreSummaryV1 {
            slot_id: slot.slot_id.clone(),
            agent_id: slot.agent_id.clone(),
            raw_score_tenths: raw_opt,
            recency_penalty_tenths: if raw_opt.is_some() { penalty } else { 0 },
            final_score_tenths: final_opt,
            threshold_tenths: round.threshold_tenths,
            is_winner: slot.slot_id == winning_slot_id,
        });
    }
    out
}

impl TrustedGateA1Host {
    /// Derives [`FloorAwardV1`] (`AwardSourceRefV1::TicketedReceipt`) plus `(resolved_round_ordinal, consecutive_bots_before)`
    /// directly from `W_chat`'s retained provenance and receipt correlation for `award_receipt_ref`.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if `award_receipt_ref` is unindexed, provenance is missing, or `derive_floor_award` rejects.
    pub fn derive_ticketed_floor_award_at_ref(
        &self,
        award_receipt_ref: CausalTickReceiptRef,
    ) -> Result<(FloorAwardV1, u32, u32, Vec<RoundBidScoreSummaryV1>), TrustedCausalError> {
        let chat_wl = self.chat_worldline_id();
        if award_receipt_ref.worldline_id != chat_wl {
            return Err(TrustedCausalError::InvalidCausalParent(
                "cited parent receipt does not target W_chat".to_owned(),
            ));
        }
        let prov_tick = award_receipt_ref
            .worldline_tick_after
            .checked_sub(1)
            .ok_or_else(|| {
                TrustedCausalError::InvalidCausalParent(
                    "worldline_tick_after must be >= 1".to_owned(),
                )
            })?;

        let corr = self
            .inner_host()
            .runtime()
            .receipt_correlation_for_receipt_ref(&award_receipt_ref)
            .ok_or_else(|| {
                TrustedCausalError::InvalidCausalParent(
                    "CausalTickReceiptRef not indexed in runtime correlations".to_owned(),
                )
            })?;
        if corr.causal_receipt_ref != award_receipt_ref {
            return Err(TrustedCausalError::InvalidCausalParent(
                "correlation CausalTickReceiptRef mismatch".to_owned(),
            ));
        }

        let prov = self.inner_host().provenance();
        let entry = prov.entry(chat_wl, prov_tick).map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("provenance entry: {e}"))
        })?;
        if entry.expected.commit_hash != award_receipt_ref.commit_hash
            || entry.commit_global_tick != award_receipt_ref.commit_global_tick
        {
            return Err(TrustedCausalError::InvalidCausalParent(
                "provenance entry commit_hash / commit_global_tick mismatch".to_owned(),
            ));
        }
        let tick_receipt = entry.tick_receipt.as_ref().ok_or_else(|| {
            TrustedCausalError::ParentAwardDerivationFailed(
                "missing TickReceipt on retained provenance entry".to_owned(),
            )
        })?;
        if tick_receipt.digest() != award_receipt_ref.receipt_content_digest {
            return Err(TrustedCausalError::InvalidCausalParent(
                "retained TickReceipt digest mismatch".to_owned(),
            ));
        }
        let wl_patch = entry.patch.as_ref().ok_or_else(|| {
            TrustedCausalError::ParentAwardDerivationFailed(
                "missing WorldlineTickPatchV1 on retained provenance entry".to_owned(),
            )
        })?;
        let warp_patch = WarpTickPatchV1::new(
            wl_patch.policy_id(),
            wl_patch.rule_pack_id(),
            TickCommitStatus::Committed,
            wl_patch.in_slots.clone(),
            wl_patch.out_slots.clone(),
            wl_patch.ops.clone(),
        );
        if warp_patch.digest() != wl_patch.patch_digest {
            return Err(TrustedCausalError::ParentAwardDerivationFailed(
                "reconstructed WarpTickPatchV1 digest differed from WorldlineTickPatchV1"
                    .to_owned(),
            ));
        }

        let base_state = self
            .inner_host()
            .runtime()
            .worldlines()
            .get(&chat_wl)
            .ok_or_else(|| {
                TrustedCausalError::ParentAwardDerivationFailed("W_chat missing".to_owned())
            })?
            .state();
        let before_state = prov
            .replay_worldline_state_at(chat_wl, base_state, prov_tick)
            .map_err(|e| {
                TrustedCausalError::ParentAwardDerivationFailed(format!("replay before: {e}"))
            })?;
        let after_state = prov
            .replay_worldline_state_at(chat_wl, base_state, award_receipt_ref.worldline_tick_after)
            .map_err(|e| {
                TrustedCausalError::ParentAwardDerivationFailed(format!("replay after: {e}"))
            })?;

        let before_store = before_state
            .warp_state()
            .store(&self.chat_warp_id())
            .ok_or_else(|| {
                TrustedCausalError::ParentAwardDerivationFailed("missing before store".to_owned())
            })?;
        let before_room = RoomSnapshot::read_from_store(before_store, self.participant_ids())
            .map_err(|e| TrustedCausalError::ParentAwardDerivationFailed(e.to_string()))?;
        let consecutive_bots_before = before_room.floor.consecutive_bots;

        // Count 1-based resolved bid-round ordinal strictly from retained W_chat provenance entries `0..=prov_tick`!
        let mut resolved_ordinal: u32 = 0;
        for t in 0..=prov_tick.as_u64() {
            let e = prov
                .entry(chat_wl, WorldlineTick::from_raw(t))
                .map_err(|err| {
                    TrustedCausalError::ParentAwardDerivationFailed(format!(
                        "ordinal scan tick {t}: {err}"
                    ))
                })?;
            if e.tick_receipt.as_ref().is_some_and(is_applied_resolve_bids) {
                resolved_ordinal = resolved_ordinal.saturating_add(1);
            }
        }

        let transition = AppliedAwardTransition {
            warp_id: self.chat_warp_id(),
            participant_ids: self.participant_ids(),
            expected_worldline_id: chat_wl,
            expected_branch: self.chat_branch_name(),
            expected_writer_tag: "default",
            actual_worldline_id: chat_wl,
            actual_branch: self.chat_branch_name(),
            actual_writer_tag: "default",
            worldline_tick_after: award_receipt_ref.worldline_tick_after,
            commit_global_tick: Some(award_receipt_ref.commit_global_tick),
            commit_hash: award_receipt_ref.commit_hash,
            receipt: tick_receipt,
            patch: &warp_patch,
            ticketed_receipt_ref: Some(award_receipt_ref),
        };

        let award = derive_floor_award(
            before_state.warp_state(),
            &transition,
            after_state.warp_state(),
        )
        .map_err(|e| TrustedCausalError::ParentAwardDerivationFailed(e.to_string()))?;

        let bid_scores = extract_round_bid_scores(
            &before_room,
            self.policy().recency_turn_window,
            self.policy().recency_penalty_tenths,
            &award.winning_slot_id,
        );

        Ok((award, resolved_ordinal, consecutive_bots_before, bid_scores))
    }

    /// Exports a canonical [`BoundFloorAwardEnvelopeV1`] (`AwardSourceRefV1::TicketedReceipt`) from `W_chat`
    /// at `award_receipt_ref`, enforcing `W_director`'s round selector (`ordinal == 3, consecutive_bots_before == 1`).
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if selector verification or canonical CBOR encoding fails.
    pub fn export_ticketed_bound_award(
        &self,
        action_index: u32,
        request_id: &str,
        award_receipt_ref: CausalTickReceiptRef,
    ) -> Result<(BoundFloorAwardEnvelopeV1, Vec<u8>), TrustedCausalError> {
        let cfg = self.director_config().cloned().ok_or_else(|| {
            TrustedCausalError::DirectorUnavailable("W_director not configured".to_owned())
        })?;
        let (award, actual_ordinal, actual_consec, _) =
            self.derive_ticketed_floor_award_at_ref(award_receipt_ref)?;
        if actual_ordinal != cfg.selector.resolved_bid_round_ordinal {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "resolved_bid_round_ordinal",
                expected: cfg.selector.resolved_bid_round_ordinal.to_string(),
                observed: actual_ordinal.to_string(),
            });
        }
        if actual_consec != cfg.selector.expected_consecutive_bots_before {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "expected_consecutive_bots_before",
                expected: cfg.selector.expected_consecutive_bots_before.to_string(),
                observed: actual_consec.to_string(),
            });
        }
        let binding = DirectorRequestBindingV1 {
            schema_version: DIRECTOR_REQUEST_BINDING_SCHEMA_V1.to_owned(),
            show_revision: cfg.show_revision,
            session_id: cfg.session_id,
            director_branch: cfg.director_worldline_id,
            cue_id: cfg.cue_id,
            action_index,
            request_id: request_id.to_owned(),
            subject_branch: cfg.subject_branch,
            expected_subject_genesis_root: cfg.expected_subject_genesis_root,
            selector: cfg.selector,
        };
        let bound = BoundFloorAwardEnvelopeV1::new(binding, award);
        let bytes = bound.to_canonical_cbor().map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("canonical CBOR encode: {e}"))
        })?;
        Ok((bound, bytes))
    }

    /// Queries `TrustedRuntimeApp::causal_receipt_history` at an explicit `basis_frontier_tick`.
    ///
    /// # Errors
    ///
    /// Returns [`CausalReceiptHistoryObstruction`] if out of bounds, cursor-mismatched, or obstructed.
    pub fn query_causal_receipt_history(
        &mut self,
        worldline_id: WorldlineId,
        basis_frontier_tick: WorldlineTick,
        direction: CausalReceiptHistoryDirection,
        page_size: usize,
        cursor: Option<CausalReceiptHistoryCursor>,
    ) -> Result<CausalReceiptHistoryPage, CausalReceiptHistoryObstruction> {
        self.inner_host_mut()
            .app()
            .causal_receipt_history(CausalReceiptHistoryRequest {
                worldline_id,
                basis_frontier_tick,
                direction,
                page_size,
                cursor,
            })
    }

    /// Admits `cmd/director/observe_award` onto `W_director` with `IngressCausalParent::TickReceipt`,
    /// verifying at the receiving boundary that:
    /// 1. Exactly one `IngressCausalParent::TickReceipt` parent is supplied (`SeparatedCausal`).
    /// 2. `parent_ref` resolves in `W_chat`'s `causal_receipt_history` with `Established` completeness.
    /// 3. Re-evaluating `derive_floor_award` on `W_chat`'s retained parent transition produces bytes
    ///    identical to the submitted `BoundFloorAwardEnvelopeV1::award`!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] on missing/invalid parent, history obstruction, or semantic mismatch.
    pub fn observe_director_award_with_verified_parent(
        &mut self,
        bound_envelope_cbor: &[u8],
        causal_parents: Vec<IngressCausalParent>,
    ) -> Result<(TicketedMutationReceiptV1, CausalTickReceiptRef), TrustedCausalError> {
        let cfg = self.director_config().cloned().ok_or_else(|| {
            TrustedCausalError::DirectorUnavailable("W_director not configured".to_owned())
        })?;
        if causal_parents.len() != 1 {
            return Err(TrustedCausalError::InvalidCausalParent(format!(
                "expected exactly 1 IngressCausalParent::TickReceipt, got {}",
                causal_parents.len()
            )));
        }
        let parent_ref = causal_parents[0].receipt_ref();
        let envelope = BoundFloorAwardEnvelopeV1::from_canonical_cbor(bound_envelope_cbor)
            .map_err(|e| {
                TrustedCausalError::ParentAwardDerivationFailed(format!(
                    "canonical CBOR decode: {e}"
                ))
            })?;
        if envelope.award.source_ref.ticketed_receipt_ref() != Some(parent_ref) {
            return Err(TrustedCausalError::InvalidCausalParent(
                "BoundFloorAwardEnvelopeV1 source_ref does not match IngressCausalParent::TickReceipt"
                    .to_owned(),
            ));
        }

        // Verify parent resolves in W_chat's retained causal receipt history with Established completeness!
        let chat_wl = self.chat_worldline_id();
        let parent_page = self
            .query_causal_receipt_history(
                chat_wl,
                parent_ref.worldline_tick_after,
                CausalReceiptHistoryDirection::NewestFirst,
                16,
                None,
            )
            .map_err(|e| TrustedCausalError::ReceiptHistoryObstructed(e.to_string()))?;
        if parent_page.completeness != CausalReceiptHistoryCompleteness::Established {
            return Err(TrustedCausalError::ReceiptHistoryObstructed(format!(
                "expected Established completeness on W_chat, got {:?}",
                parent_page.completeness
            )));
        }
        if !parent_page
            .entries
            .iter()
            .any(|entry| entry.receipt_ref == parent_ref)
        {
            return Err(TrustedCausalError::InvalidCausalParent(
                "cited parent receipt absent from W_chat causal_receipt_history".to_owned(),
            ));
        }

        // Re-evaluate `derive_floor_award` on W_chat's retained parent transition!
        let (rederived_award, actual_ordinal, actual_consec, _) =
            self.derive_ticketed_floor_award_at_ref(parent_ref)?;
        if actual_ordinal != envelope.binding.selector.resolved_bid_round_ordinal {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "resolved_bid_round_ordinal",
                expected: actual_ordinal.to_string(),
                observed: envelope
                    .binding
                    .selector
                    .resolved_bid_round_ordinal
                    .to_string(),
            });
        }
        if actual_consec != envelope.binding.selector.expected_consecutive_bots_before {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "expected_consecutive_bots_before",
                expected: actual_consec.to_string(),
                observed: envelope
                    .binding
                    .selector
                    .expected_consecutive_bots_before
                    .to_string(),
            });
        }
        if envelope.award.winner_agent_id != rederived_award.winner_agent_id {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "winner_agent_id",
                expected: rederived_award.winner_agent_id,
                observed: envelope.award.winner_agent_id,
            });
        }
        let expected_award_cbor = rederived_award.to_canonical_cbor().map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("re-encode award: {e}"))
        })?;
        let observed_award_cbor = envelope.award.to_canonical_cbor().map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("encode observed award: {e}"))
        })?;
        if expected_award_cbor != observed_award_cbor {
            return Err(TrustedCausalError::SemanticParentMismatch {
                field: "award_canonical_cbor",
                expected: hex::encode(expected_award_cbor),
                observed: hex::encode(observed_award_cbor),
            });
        }

        let dir_env = make_director_ingress(
            &cfg.director_worldline_id,
            OP_DIRECTOR_OBSERVE_AWARD,
            &DirectorObserveAwardVars {
                cue_id: cfg.cue_id.clone(),
                bound_envelope_cbor: bound_envelope_cbor.to_vec(),
            },
            causal_parents,
        )
        .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;

        if dir_env.identity_version() != IngressIdentityVersion::SeparatedCausal {
            return Err(TrustedCausalError::InvalidCausalParent(format!(
                "expected SeparatedCausal identity version on parent-bearing envelope, got {:?}",
                dir_env.identity_version()
            )));
        }

        self.submit_admit_and_tick_one(&cfg.director_worldline_id, dir_env)
            .map_err(|e| match e {
                crate::trusted_host::TrustedHostError::DuplicateSubmission {
                    submission_id_hex,
                } => TrustedCausalError::DuplicateSubmission { submission_id_hex },
                other => TrustedCausalError::HostExecution(other.to_string()),
            })
    }

    /// Runs `TrustedRuntimeWal::recover_read_only()` and restores all witnessed submissions,
    /// provenance commits, and receipt correlations into a **brand-new** `TrustedRuntimeHost`
    /// initialized only from genesis worldlines and installed contract packages (zero shared live indexes),
    /// asserting 1:1 parity of frontiers, correlations, outcomes, and `causal_receipt_history` across both worlds!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if WAL recovery fails, material is missing, or fresh-host state diverges.
    #[expect(
        clippy::too_many_lines,
        reason = "restores witnessed submissions, provenance commits, correlations, and compares receipt history"
    )]
    pub fn recover_and_verify_fresh_host_from_wal(
        &mut self,
    ) -> Result<(TrustedRuntimeHost, TrustedRuntimeWalRecovery), TrustedCausalError> {
        let recovery = self
            .inner_host()
            .runtime_wal()
            .ok_or(TrustedCausalError::RuntimeWalUnavailable)?
            .recover_read_only()
            .map_err(|e| TrustedCausalError::WalRecoveryFailed(e.to_string()))?;

        if recovery.certificate.tail_posture != RecoveryTailPosture::Clean {
            return Err(TrustedCausalError::WalRecoveryFailed(format!(
                "expected RecoveryTailPosture::Clean, got {:?}",
                recovery.certificate.tail_posture
            )));
        }
        if !recovery.missing_submission_envelopes.is_empty() {
            return Err(TrustedCausalError::MissingSubmissionEnvelopes {
                missing_count: recovery.missing_submission_envelopes.len(),
            });
        }
        if !recovery.missing_runtime_state_deltas.is_empty() {
            return Err(TrustedCausalError::MissingRuntimeStateDeltas {
                missing_count: recovery.missing_runtime_state_deltas.len(),
            });
        }

        // Build a brand-new `TrustedRuntimeHost` from fresh genesis worldlines and installed contract packages!
        let mut sorted_p = default_room_participants();
        sorted_p.sort_by_key(|p| p.seat);
        let (_, _, chat_genesis_state, _) = bootstrap_room_engine(
            "synth-lab-123",
            "Synth Lab Group Chat",
            &sorted_p,
            self.policy(),
        )
        .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        let chat_wl = self.chat_worldline_id();

        let mut fresh_runtime = WorldlineRuntime::new();
        fresh_runtime
            .register_worldline(chat_wl, chat_genesis_state)
            .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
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
            .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;

        if let (Some(dir_wl), Some(cfg)) = (self.director_worldline_id(), self.director_config()) {
            let (_, d_store) = build_director_genesis_store(cfg)
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
            let d_state = WorldlineState::from_root_store(d_store, director_root_node_id())
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
            fresh_runtime
                .register_worldline(dir_wl, d_state)
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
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
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        }

        let mut fresh_host = TrustedRuntimeHost::new(fresh_runtime, build_fresh_host_engine())
            .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        fresh_host
            .register_contract_package(chat_contract_package())
            .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        if self.director_worldline_id().is_some() {
            fresh_host
                .register_contract_package(director_contract_package())
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
        }

        let mut parts = fresh_host.into_parts();
        parts
            .runtime_mut()
            .restore_witnessed_submission_persistence(recovery.witnessed_submissions.clone())
            .map_err(|e| {
                TrustedCausalError::FreshHostRestoreFailed(format!("restore submissions: {e}"))
            })?;
        for entry in &recovery.provenance_entries {
            parts
                .provenance_mut()
                .append_local_commit(entry.clone())
                .map_err(|e| {
                    TrustedCausalError::FreshHostRestoreFailed(format!("append_local_commit: {e}"))
                })?;
        }
        let mut restored_rt = parts.runtime().clone();
        restored_rt
            .restore_causal_runtime_history(
                parts.provenance(),
                &recovery.provenance_entries,
                &recovery.receipt_correlations,
            )
            .map_err(|e| {
                TrustedCausalError::FreshHostRestoreFailed(format!("restore causal history: {e}"))
            })?;
        *parts.runtime_mut() = restored_rt;
        let mut restored_host = TrustedRuntimeHost::from_parts(parts);

        // Verify 1:1 parity across live host and fresh restored host!
        let mut worlds_to_check = vec![chat_wl];
        if let Some(dir_wl) = self.director_worldline_id() {
            worlds_to_check.push(dir_wl);
        }

        for wl in &worlds_to_check {
            let live_frontier = self
                .inner_host()
                .runtime()
                .worldlines()
                .get(wl)
                .ok_or_else(|| TrustedCausalError::FreshHostRestoreFailed("live wl".to_owned()))?;
            let rest_frontier = restored_host
                .runtime()
                .worldlines()
                .get(wl)
                .ok_or_else(|| TrustedCausalError::FreshHostRestoreFailed("rest wl".to_owned()))?;
            if live_frontier.frontier_tick() != rest_frontier.frontier_tick()
                || live_frontier.state().state_root() != rest_frontier.state().state_root()
            {
                return Err(TrustedCausalError::FreshHostRestoreFailed(
                    "restored frontier tick or state_root diverged from live host".to_owned(),
                ));
            }
        }

        // Compare all ticketed submission records, envelopes, outcomes, and correlations!
        for rec in self.ticketed_receipts().to_vec() {
            let sub_bytes = hex::decode(&rec.submission_id_hex)
                .map_err(|e| TrustedCausalError::FreshHostRestoreFailed(e.to_string()))?;
            let sub_id: [u8; 32] = sub_bytes.try_into().map_err(|_| {
                TrustedCausalError::FreshHostRestoreFailed("bad submission_id len".to_owned())
            })?;
            let live_sub = self.inner_host().runtime().witnessed_submission(&sub_id);
            let rest_sub = restored_host.runtime().witnessed_submission(&sub_id);
            let live_env = self
                .inner_host()
                .runtime()
                .witnessed_submission_envelope(&sub_id);
            let rest_env = restored_host
                .runtime()
                .witnessed_submission_envelope(&sub_id);
            let live_corr = self
                .inner_host()
                .runtime()
                .receipt_correlation_for_submission(&sub_id);
            let rest_corr = restored_host
                .runtime()
                .receipt_correlation_for_submission(&sub_id);
            if live_sub != rest_sub || live_env != rest_env || live_corr != rest_corr {
                return Err(TrustedCausalError::FreshHostRestoreFailed(format!(
                    "restored submission/envelope/correlation diverged for {}",
                    rec.submission_id_hex
                )));
            }
            let live_outcome = self.inner_host_mut().app().observe_intent_outcome(&sub_id);
            let rest_outcome = restored_host.app().observe_intent_outcome(&sub_id);
            if live_outcome != rest_outcome {
                return Err(TrustedCausalError::FreshHostRestoreFailed(format!(
                    "restored IntentOutcome diverged for {}",
                    rec.submission_id_hex
                )));
            }
        }

        // Compare `causal_receipt_history` across both traversal directions on every registered worldline!
        for wl in worlds_to_check {
            let basis = restored_host
                .runtime()
                .worldlines()
                .get(&wl)
                .ok_or_else(|| {
                    TrustedCausalError::FreshHostRestoreFailed(
                        "restored host missing checked worldline".to_owned(),
                    )
                })?
                .frontier_tick();
            for dir in [
                CausalReceiptHistoryDirection::OldestFirst,
                CausalReceiptHistoryDirection::NewestFirst,
            ] {
                let live_page = self
                    .query_causal_receipt_history(wl, basis, dir, 64, None)
                    .map_err(|e| {
                        TrustedCausalError::FreshHostRestoreFailed(format!(
                            "live causal_receipt_history: {e}"
                        ))
                    })?;
                let rest_page = restored_host
                    .app()
                    .causal_receipt_history(CausalReceiptHistoryRequest {
                        worldline_id: wl,
                        basis_frontier_tick: basis,
                        direction: dir,
                        page_size: 64,
                        cursor: None,
                    })
                    .map_err(|e| {
                        TrustedCausalError::FreshHostRestoreFailed(format!(
                            "restored causal_receipt_history: {e}"
                        ))
                    })?;
                if live_page != rest_page {
                    return Err(TrustedCausalError::FreshHostRestoreFailed(
                        "restored causal_receipt_history page differed from live host".to_owned(),
                    ));
                }
            }
        }

        Ok((restored_host, recovery))
    }

    /// Projects the full verified Scene 04 causal focus chain (`FocusLeaseV1 -> W_director entry -> CausalTickReceiptRef -> W_chat entry -> derive_floor_award -> Round 3 bids`).
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if projection or WAL verification fails.
    pub fn project_verified_causal_chain(
        &mut self,
    ) -> Result<VerifiedCausalFocusChainV1, TrustedCausalError> {
        let dir_wl = self.director_worldline_id().ok_or_else(|| {
            TrustedCausalError::DirectorUnavailable("W_director not configured".to_owned())
        })?;
        let snap = self
            .current_director_snapshot()
            .map_err(|e| TrustedCausalError::DirectorUnavailable(e.to_string()))?;

        let dir_basis = self
            .inner_host()
            .runtime()
            .worldlines()
            .get(&dir_wl)
            .ok_or_else(|| {
                TrustedCausalError::DirectorUnavailable("W_director frontier missing".to_owned())
            })?
            .frontier_tick();
        let dir_page = self
            .query_causal_receipt_history(
                dir_wl,
                dir_basis,
                CausalReceiptHistoryDirection::OldestFirst,
                32,
                None,
            )
            .map_err(|e| TrustedCausalError::ReceiptHistoryObstructed(e.to_string()))?;

        let completeness_label = format!("{:?}", dir_page.completeness);
        let consumer_entry = dir_page
            .entries
            .iter()
            .find(|e| !e.causal_parent_receipts.is_empty());

        let (
            projected_consumer,
            cited_parent_hex,
            projected_producer,
            rederived_award,
            round_ordinal,
            consec_bots,
            bid_scores,
        ) = if let Some(ce) = consumer_entry {
            let parent_ref = ce.causal_parent_receipts[0];
            let chat_wl = self.chat_worldline_id();
            let chat_page = self
                .query_causal_receipt_history(
                    chat_wl,
                    parent_ref.worldline_tick_after,
                    CausalReceiptHistoryDirection::NewestFirst,
                    16,
                    None,
                )
                .map_err(|e| TrustedCausalError::ReceiptHistoryObstructed(e.to_string()))?;
            let prod = chat_page
                .entries
                .iter()
                .find(|e| e.receipt_ref == parent_ref)
                .ok_or_else(|| {
                    TrustedCausalError::InvalidCausalParent(
                        "cited W_chat parent absent in history".to_owned(),
                    )
                })?;
            let (award, ord, consec, scores) =
                self.derive_ticketed_floor_award_at_ref(parent_ref)?;
            (
                Some(project_history_entry(ce)),
                Some(hex::encode(parent_ref.to_canonical_bytes())),
                Some(project_history_entry(prod)),
                Some(award),
                Some(ord),
                Some(consec),
                scores,
            )
        } else {
            (None, None, None, None, None, None, Vec::new())
        };

        let (_, _) = self.recover_and_verify_fresh_host_from_wal()?;

        Ok(VerifiedCausalFocusChainV1 {
            focus: snap.focus,
            observed_award: snap.observed,
            director_consumer_entry: projected_consumer,
            cited_chat_parent_ref_hex: cited_parent_hex,
            chat_producer_entry: projected_producer,
            rederived_chat_award: rederived_award,
            resolved_bid_round_ordinal: round_ordinal,
            consecutive_bots_before: consec_bots,
            round_bid_scores: bid_scores,
            history_completeness: completeness_label,
            in_memory_wal_fresh_restore_verified: true,
        })
    }

    /// Executes the full self-contained `A.1.4–A.1.5` native + WASM verification suite and returns a structured JSON report.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedCausalError`] if any positive check or negative control fails.
    #[expect(
        clippy::too_many_lines,
        reason = "executes positive cross-worldline causal recovery plus 6 negative controls"
    )]
    pub fn run_a1_4_to_5_self_check() -> Result<serde_json::Value, TrustedCausalError> {
        // 1. Positive end-to-end A.1.4 + A.1.5 run + intermediate-tick WAL recovery sweep!
        let ref_u = build_wallet_walkthrough_universe()
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let batches = ref_u.branches["w0"].own_batches[..16].to_vec();

        let mut host = Self::boot_default_two_worlds("a1-4-to-5-self-check")
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;

        let mut award_ref_opt = None;
        for b in &batches {
            let emitted = host
                .step_chat_batch_ticketed(b)
                .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
            if b.batch_id == "w0-b16-resolve3" {
                award_ref_opt = emitted.into_iter().next().map(|pair| pair.1);
            }
            // Intermediate-tick recovery sweep: verify fresh-host WAL recovery at EVERY step!
            let _ = host.recover_and_verify_fresh_host_from_wal()?;
        }
        let award_ref = award_ref_opt.ok_or_else(|| {
            TrustedCausalError::HostExecution("missing Round 3 award ref".to_owned())
        })?;

        let (honest_bound, honest_bytes) =
            host.export_ticketed_bound_award(0, "req-scene-04-a1", award_ref)?;

        // Negative Control 1: Lying payload naming `"agy"` paired with Codex's genuine `CausalTickReceiptRef`
        // MUST fail closed at `observe_director_award_with_verified_parent` BEFORE unlocking focus!
        let mut lying_bound = honest_bound;
        lying_bound.award.winner_agent_id = "agy".to_owned();
        let lying_bytes = lying_bound.to_canonical_cbor().map_err(|e| {
            TrustedCausalError::ParentAwardDerivationFailed(format!("lying cbor: {e}"))
        })?;
        let lying_rejected = matches!(
            host.observe_director_award_with_verified_parent(
                &lying_bytes,
                vec![IngressCausalParent::TickReceipt {
                    receipt_ref: award_ref
                }],
            ),
            Err(TrustedCausalError::SemanticParentMismatch {
                field: "winner_agent_id",
                ref expected,
                ref observed,
            }) if expected == "codex" && observed == "agy"
        );
        if !lying_rejected {
            return Err(TrustedCausalError::HostExecution(
                "lying payload naming agy was not rejected at receiving boundary".to_owned(),
            ));
        }

        // Admit honest parent-bearing observation + advance time to 23,600 ms -> commit FocusLeaseV1!
        let _ = host.observe_director_award_with_verified_parent(
            &honest_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )?;
        let _ = host.recover_and_verify_fresh_host_from_wal()?;
        let _ = host
            .advance_director_time_ticketed(23_600, 2)
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let (_, recovery) = host.recover_and_verify_fresh_host_from_wal()?;
        let verified_chain = host.project_verified_causal_chain()?;

        // Negative Control 2: Invented / unresolved `CausalTickReceiptRef` parent -> `CausalParentUnavailable`!
        let mut bad_parent_host = Self::boot_default_two_worlds("a1-invented-parent")
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let dir_wl_bad = bad_parent_host
            .director_worldline_id()
            .ok_or_else(|| TrustedCausalError::DirectorUnavailable("missing dir wl".to_owned()))?;
        let dir_cfg_bad = bad_parent_host
            .director_config()
            .cloned()
            .ok_or_else(|| TrustedCausalError::DirectorUnavailable("missing dir cfg".to_owned()))?;
        let mut invented_ref = award_ref;
        invented_ref.commit_hash = [0xEE; 32];
        let invented_env = make_director_ingress(
            &dir_cfg_bad.director_worldline_id,
            OP_DIRECTOR_OBSERVE_AWARD,
            &DirectorObserveAwardVars {
                cue_id: dir_cfg_bad.cue_id,
                bound_envelope_cbor: honest_bytes.clone(),
            },
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: invented_ref,
            }],
        )
        .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let _ = bad_parent_host
            .submit_admit_and_tick_one(&dir_cfg_bad.director_worldline_id, invented_env)
            .map_err(|e| TrustedCausalError::HostExecution(e.to_string()))?;
        let invented_parent_obstructed = matches!(
            bad_parent_host.query_causal_receipt_history(
                dir_wl_bad,
                WorldlineTick::from_raw(1),
                CausalReceiptHistoryDirection::OldestFirst,
                16,
                None,
            ),
            Err(CausalReceiptHistoryObstruction::CausalParentUnavailable { .. })
        );
        if !invented_parent_obstructed {
            return Err(TrustedCausalError::HostExecution(
                "invented parent did not trigger CausalParentUnavailable".to_owned(),
            ));
        }

        // Negative Control 3: Missing submission envelope (`build_submission_acceptance_transaction` without envelope frame)
        let dummy_epoch = WriterEpochId::from_hash([0x11; 32]);
        let dummy_seg = WalSegmentId::from_raw(1);
        let dummy_codec = PayloadCodecId::from_hash([0x22; 32]);
        let dummy_schema = PayloadSchemaId::from_hash([0x33; 32]);
        let dummy_domain = [0x44; 32];
        let sub_no_env_tx = build_submission_acceptance_transaction(
            WalTransactionBuilder::new(
                dummy_epoch,
                dummy_seg,
                WalTransactionId::from_hash([0x55; 32]),
                WalTransactionKind::SubmissionIntake,
                WalAppendAuthority::SubmissionIntake,
                Lsn::from_raw(1),
                [0; 32],
                [0; 32],
                WalDurabilityMode::Buffered,
                dummy_codec,
                dummy_schema,
                1,
                1,
                dummy_domain,
            ),
            SubmissionAcceptanceRecord {
                submission_id: [0x66; 32],
                canonical_envelope_digest: [0x77; 32],
                idempotency_key_digest: None,
                acceptance_evidence_digest: [0x88; 32],
            },
            vec![AffectedFrontier {
                kind: AffectedFrontierKind::SubmissionQueue,
                before_digest: [0; 32],
                after_digest: [0x99; 32],
            }],
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let no_env_scan = recover_from_frames_and_commits(
            &sub_no_env_tx.frames,
            core::slice::from_ref(&sub_no_env_tx.commit),
            RecoveryAccessMode::ReadOnly,
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let no_env_subs = recover_submission_index(&no_env_scan)
            .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let has_retained_env_frame = no_env_scan.transactions[0]
            .frames
            .iter()
            .any(|f| f.header.record_kind == WalRecordKind::SubmissionEnvelopeRetained);
        let missing_submission_envelope_detected =
            no_env_subs.get(&[0x66; 32]).is_some() && !has_retained_env_frame;

        // Negative Control 4: Missing runtime state delta (`build_tick_transaction` digest-only without replayable state delta)
        let digest_only_tick_tx = build_tick_transaction(
            WalTransactionBuilder::new(
                dummy_epoch,
                dummy_seg,
                WalTransactionId::from_hash([0xAA; 32]),
                WalTransactionKind::SchedulerTick,
                WalAppendAuthority::TrustedScheduler,
                Lsn::from_raw(1),
                [0; 32],
                [0; 32],
                WalDurabilityMode::Buffered,
                dummy_codec,
                dummy_schema,
                1,
                1,
                dummy_domain,
            ),
            TickReceiptRecord {
                receipt_ref: award_ref,
                decision: WalTickDecision::Applied,
            },
            WalReceiptCorrelationRecord {
                receipt_ref: award_ref,
                causal_parent_receipts: Vec::new(),
            },
            [0xBB; 32],
            vec![AffectedFrontier {
                kind: AffectedFrontierKind::ReceiptIndex,
                before_digest: [0; 32],
                after_digest: [0xCC; 32],
            }],
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let digest_only_scan = recover_from_frames_and_commits(
            &digest_only_tick_tx.frames,
            core::slice::from_ref(&digest_only_tick_tx.commit),
            RecoveryAccessMode::ReadOnly,
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let digest_only_receipts = recover_receipt_index(&digest_only_scan)
            .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let has_replayable_delta_frame = digest_only_scan.transactions[0]
            .frames
            .iter()
            .filter(|f| f.header.record_kind == WalRecordKind::RuntimeStateDeltaRecorded)
            .any(|f| {
                WalRuntimeStateDeltaRecord::from_payload_bytes(&f.payload.canonical_bytes).is_ok()
            });
        let missing_runtime_state_delta_detected = digest_only_receipts
            .receipt_by_submission
            .get(&award_ref.submission_id)
            == Some(&award_ref)
            && !has_replayable_delta_frame;

        // Negative Control 5: Conflicting receipt correlation (`ConflictingReceiptForSubmission`)
        let mut conflicting_ref = award_ref;
        conflicting_ref.commit_global_tick = GlobalTick::from_raw(999);
        let conflicting_receipt_correlation_rejected = matches!(
            RecoveredReceiptIndex::from_receipt_correlation_records(
                [
                    TickReceiptRecord {
                        receipt_ref: award_ref,
                        decision: WalTickDecision::Applied,
                    },
                    TickReceiptRecord {
                        receipt_ref: conflicting_ref,
                        decision: WalTickDecision::Applied,
                    },
                ],
                Vec::new(),
            ),
            Err(WalRecoveryIndexError::ConflictingReceiptForSubmission { .. })
        );

        // Negative Control 6: Uncommitted tail frames (`WouldTruncateAfter` in ReadOnly mode)
        let wal = host
            .inner_host()
            .runtime_wal()
            .ok_or(TrustedCausalError::RuntimeWalUnavailable)?;
        let all_frames = wal.frames();
        let all_commits = wal.commits();
        let truncated_commits = &all_commits[..all_commits.len().saturating_sub(1)];
        let last_committed_lsn = truncated_commits
            .last()
            .ok_or_else(|| {
                TrustedCausalError::WalRecoveryFailed("expected non-empty truncated commits".to_owned())
            })?
            .last_lsn;
        let tail_scan = recover_from_frames_and_commits(
            &all_frames,
            truncated_commits,
            RecoveryAccessMode::ReadOnly,
        )
        .map_err(|e| TrustedCausalError::WalRecoveryFailed(format!("{e:?}")))?;
        let uncommitted_tail_frames_quarantined = tail_scan.tail_posture
            == RecoveryTailPosture::WouldTruncateAfter(last_committed_lsn)
            && tail_scan.transactions.len() == truncated_commits.len();

        if !missing_submission_envelope_detected
            || !missing_runtime_state_delta_detected
            || !conflicting_receipt_correlation_rejected
            || !uncommitted_tail_frames_quarantined
        {
            return Err(TrustedCausalError::WalRecoveryFailed(
                "one or more WAL negative controls did not fail closed".to_owned(),
            ));
        }

        Ok(serde_json::json!({
            "live_parent_resolution_verified": true,
            "fresh_host_wal_recovery_verified": true,
            "intermediate_tick_recovery_sweeps_verified": true,
            "recovered_provenance_entry_count": recovery.provenance_entries.len(),
            "recovered_correlation_count": recovery.receipt_correlations.len(),
            "recovery_tail_posture": format!("{:?}", recovery.certificate.tail_posture),
            "verified_causal_chain": verified_chain,
            "negative_controls": {
                "lying_payload_rejected_at_receiving_boundary": lying_rejected,
                "invented_parent_obstructs_causal_history": invented_parent_obstructed,
                "missing_submission_envelope_detected": missing_submission_envelope_detected,
                "missing_runtime_state_delta_detected": missing_runtime_state_delta_detected,
                "conflicting_receipt_correlation_rejected": conflicting_receipt_correlation_rejected,
                "uncommitted_tail_frames_quarantined": uncommitted_tail_frames_quarantined,
            }
        }))
    }
}
