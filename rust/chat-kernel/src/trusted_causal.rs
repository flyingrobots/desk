//! Cross-worldline `CausalTickReceiptRef` parent attachment, `causal_receipt_history` verification,
//! and fresh-host in-memory WAL recovery (`flyingrobots/desk#131`, Gate A.1 `A.1.4–A.1.5`).

mod parent_guard;
mod self_check;
mod wal_restore;

use serde::{Deserialize, Serialize};
use warp_core::{
    CausalReceiptHistoryCompleteness, CausalReceiptHistoryDirection, CausalReceiptHistoryEntry,
    IngressCausalParent, InstalledInvocationEvidence, TickReceiptDisposition,
};

use crate::award_law::{CONTRACT_CMD_RESOLVE_BIDS, FloorAwardV1};
use crate::cbor_atoms::BidSlotState;
use crate::director::{FocusLeaseV1, ObservedFloorAwardV1};
use crate::ids::{U64Str, hex32};
use crate::room_view::RoomSnapshot;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};
use crate::trusted_host::TrustedGateA1Host;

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

pub(super) fn project_history_entry(
    entry: &CausalReceiptHistoryEntry,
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

pub(super) fn is_applied_resolve_bids_with_floor_mutation(
    receipt: &warp_core::TickReceipt,
    ops: &[warp_core::WarpOp],
) -> bool {
    let resolve_a = rule_id_for_name(CMD_RESOLVE_BIDS);
    let resolve_b = rule_id_for_name(CONTRACT_CMD_RESOLVE_BIDS);
    let rule_applied = receipt.entries().iter().any(|entry| {
        entry.disposition == TickReceiptDisposition::Applied
            && (entry.rule_id == resolve_a || entry.rule_id == resolve_b)
    });
    if !rule_applied {
        return false;
    }
    let fl_node = crate::schema::floor_node_id();
    ops.iter().any(|op| {
        matches!(
            op,
            warp_core::WarpOp::SetAttachment { key, value: Some(_) }
                if matches!(key.owner, warp_core::AttachmentOwner::Node(nk) if nk.local_id == fl_node)
        )
    })
}

pub(super) fn extract_round_bid_scores(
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
