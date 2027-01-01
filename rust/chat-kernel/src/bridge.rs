//! Gate A application-witnessed presentation bridge (`flyingrobots/desk#128`, Gate A item 3).
//!
//! Connects `W_chat` (producer) to `W_director` (consumer) through an explicit, retry-idempotent
//! delivery journal with:
//! - read/camera-only grant enforcement (`BridgeGrant::InspectSubject` & `BridgeGrant::SubmitDirectorCamera`),
//! - role-based round selector matching (never reading winner identity from fixture labels or DOM),
//! - subject borrow release BEFORE packaging or dispatching to `W_director`,
//! - interrupted-acknowledgment simulation, reconciliation by stable `action_id`, and fail-closed
//!   halting on ambiguous/conflicting action outcomes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use warp_core::{WorldlineId, WorldlineTick};

use crate::award_law::{
    AppliedAwardTransition, AwardDerivationError, BoundFloorAwardEnvelopeV1,
    DIRECTOR_REQUEST_BINDING_SCHEMA_V1, DirectorRequestBindingV1, FloorAwardV1, RoundSelectorV1,
    derive_floor_award, warp_state_root,
};
use crate::cbor_atoms::FloorPhase;
use crate::director::{DirectorConfigV1, DirectorUniverse};
use crate::error::KernelError;
use crate::history::ChatUniverse;
use crate::ids::{hex32, worldline_bytes};
use crate::room_view::RoomSnapshot;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};

/// Explicit permission capability checked by [`GateABridge`] before any action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgeGrant {
    /// Read-only inspection of committed `W_chat` cuts and transitions.
    InspectSubject,
    /// Delivery of observation and integer clock inputs to `W_director`.
    SubmitDirectorCamera,
    /// Forbidden capability: mutating `W_chat` room state from the presentation bridge!
    MutateSubjectForbidden,
}

/// Disposition of a journaled bridge action attempt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BridgeActionStatus {
    /// Action applied on `W_director`, but interrupted before acknowledgment was recorded!
    PendingAck {
        /// Resulting director cut ID (`w_director@c1`).
        applied_director_cut_id: String,
        /// Resulting director post-commit state root (`64`-char hex).
        applied_director_root_hex: String,
    },
    /// Action applied AND acknowledged cleanly.
    Acknowledged {
        /// Resulting director cut ID (`w_director@c1`).
        applied_director_cut_id: String,
        /// Resulting director post-commit state root (`64`-char hex).
        applied_director_root_hex: String,
    },
    /// Action rejected fail-closed at the bridge or receiving boundary without mutating `W_director`.
    Rejected {
        /// Stable machine-readable rejection code.
        code: String,
        /// Diagnostic detail.
        detail: String,
    },
    /// Ambiguous outcome after interrupted acknowledgment -> bridge halted fail-closed!
    HaltedUncertain {
        /// Reason outcome could not be reconciled safely.
        detail: String,
    },
}

/// Explicit subject-cut binding supplied to [`GateABridge::deliver_bound_award_to_director`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectCutBinding {
    /// No subject cut index attached (e.g. raw malformed/untrusted delivery test).
    Unspecified,
    /// Concrete 0-based `W_chat` cut index discovered by the round selector.
    Resolved(usize),
}

impl SubjectCutBinding {
    /// Converts into `Option<usize>` for serialized journal entries.
    #[must_use]
    pub const fn as_option(self) -> Option<usize> {
        match self {
            Self::Unspecified => None,
            Self::Resolved(idx) => Some(idx),
        }
    }
}

/// Acknowledgment recording mode for [`GateABridge::deliver_bound_award_to_director`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AckDeliveryMode {
    /// Record `Acknowledged` immediately after `W_director` commits.
    AcknowledgeOnCommit,
    /// Simulate courier crash/interruption after `W_director` commits (`PendingAck`), requiring reconciliation.
    InterruptBeforeAck,
}

/// One immutable record in [`GateABridge`]'s delivery journal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeJournalEntryV1 {
    /// Stable retry-idempotent action ID (`<session>:<cue>:act-<action_index>`).
    pub action_id: String,
    /// 1-based attempt number for this `action_id`.
    pub attempt: u32,
    /// Bound request ID.
    pub request_id: String,
    /// Provenance posture (`"application_witnessed"` in Gate A).
    pub provenance_posture: String,
    /// Resolved subject cut index (`16` for Scene 04 on baseline `w0`, discovered via round selector!).
    pub resolved_subject_cut_index: Option<usize>,
    /// Hex-encoded exact canonical CBOR response bytes of [`BoundFloorAwardEnvelopeV1`].
    pub response_bytes_hex: String,
    /// BLAKE3 digest of `response_bytes` in 64-char hex.
    pub response_digest_hex: String,
    /// Current status (`pending_ack`, `acknowledged`, `rejected`, or `halted_uncertain`).
    pub status: BridgeActionStatus,
}

/// Typed errors emitted by [`GateABridge`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeError {
    /// Bridge lacks required read/camera capability or attempted a forbidden subject write.
    UnauthorizedGrant(&'static str),
    /// Bridge is halted due to an uncertain unacknowledged action that could not be reconciled.
    BridgeHalted(String),
    /// Action is still unacknowledged (`PendingAck`); caller must reconcile by `action_id` first.
    UnreconciledPendingAction {
        /// Unacknowledged `action_id`.
        action_id: String,
    },
    /// Stale response from an older session, show revision, or director branch.
    StaleSessionOrBinding(String),
    /// Subject branch or genesis root did not match expected basis.
    SubjectBasisMismatch(String),
    /// Requested round selector has not yet occurred up through the inspected subject horizon.
    RoundNotYetResolved {
        /// Requested 1-based ordinal.
        requested_ordinal: u32,
        /// Count of resolved bid rounds found so far.
        observed_ordinals: u32,
    },
    /// Underlying `derive_floor_award` or `KernelError` failure.
    DerivationFailed(String),
}

impl core::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnauthorizedGrant(grant) => {
                write!(f, "bridge lacks required capability grant: {grant}")
            }
            Self::BridgeHalted(reason) => write!(f, "bridge halted: {reason}"),
            Self::UnreconciledPendingAction { action_id } => {
                write!(f, "unreconciled pending bridge action: {action_id}")
            }
            Self::StaleSessionOrBinding(detail) => {
                write!(f, "stale session or director binding: {detail}")
            }
            Self::SubjectBasisMismatch(detail) => write!(f, "subject basis mismatch: {detail}"),
            Self::RoundNotYetResolved {
                requested_ordinal,
                observed_ordinals,
            } => write!(
                f,
                "requested round ordinal {requested_ordinal} not yet resolved (observed {observed_ordinals})"
            ),
            Self::DerivationFailed(detail) => write!(f, "floor award derivation failed: {detail}"),
        }
    }
}

impl std::error::Error for BridgeError {}

/// Gate A journaled observation bridge pairing one read-only `ChatUniverse` view with one
/// `DirectorUniverse` consumer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GateABridge {
    /// Session ID bound at bridge creation.
    pub session_id: String,
    /// Show revision bound at bridge creation.
    pub show_revision: String,
    /// Granted capabilities (strictly `[InspectSubject, SubmitDirectorCamera]`!).
    pub grants: Vec<BridgeGrant>,
    /// Append-only attempt & acknowledgment journal.
    pub journal: Vec<BridgeJournalEntryV1>,
    /// Latest state per `action_id` for retry idempotence and interrupted-ack reconciliation.
    pub actions: BTreeMap<String, BridgeJournalEntryV1>,
    /// True if an ambiguous interrupted acknowledgment permanently halted further bridge actions.
    pub halted_reason: Option<String>,
}

impl GateABridge {
    /// Creates a new Gate A bridge holding **only** `InspectSubject` and `SubmitDirectorCamera` grants.
    #[must_use]
    pub fn new(session_id: &str, show_revision: &str) -> Self {
        Self {
            session_id: session_id.to_owned(),
            show_revision: show_revision.to_owned(),
            grants: vec![
                BridgeGrant::InspectSubject,
                BridgeGrant::SubmitDirectorCamera,
            ],
            journal: Vec::new(),
            actions: BTreeMap::new(),
            halted_reason: None,
        }
    }

    /// Explicitly refuses any attempt to mutate `W_chat` through the presentation bridge (Gate A item 3).
    ///
    /// # Errors
    ///
    /// Always returns [`BridgeError::UnauthorizedGrant`] unless `MutateSubjectForbidden` was somehow granted
    /// (which `GateABridge::new` never grants).
    pub fn check_subject_mutation_forbidden(&self) -> Result<(), BridgeError> {
        Err(BridgeError::UnauthorizedGrant(
            "presentation bridge is forbidden from mutating W_chat subject state",
        ))
    }

    fn require_read_and_camera_grants(&self) -> Result<(), BridgeError> {
        if let Some(reason) = &self.halted_reason {
            return Err(BridgeError::BridgeHalted(reason.clone()));
        }
        if !self.grants.contains(&BridgeGrant::InspectSubject)
            || !self.grants.contains(&BridgeGrant::SubmitDirectorCamera)
        {
            return Err(BridgeError::UnauthorizedGrant(
                "missing InspectSubject or SubmitDirectorCamera grant",
            ));
        }
        if self.grants.contains(&BridgeGrant::MutateSubjectForbidden) {
            return Err(BridgeError::UnauthorizedGrant(
                "invalid bridge configuration: MutateSubjectForbidden must never be enabled",
            ));
        }
        Ok(())
    }

    /// Builds a stable retry-idempotent `action_id` for `(cue_id, action_index)`.
    #[must_use]
    pub fn action_id_for(&self, cue_id: &str, action_index: u32) -> String {
        format!("{}:{cue_id}:act-{action_index}", self.session_id)
    }

    /// Produces a versioned [`BoundFloorAwardEnvelopeV1`] from `chat` up to `max_subject_cut_index`
    /// by scanning applied `cmd/chat/resolve_bids` transitions matching `selector` — **never**
    /// reading winner names from fixture text, hardcoded cut numbers, or hardcoded lease IDs!
    ///
    /// All borrows of `chat` end before this function returns owned bytes.
    ///
    /// # Errors
    ///
    /// Returns [`BridgeError`] if subject basis mismatches, the selected round has not yet resolved,
    /// or `derive_floor_award` rejects the transition.
    #[expect(
        clippy::too_many_lines,
        reason = "validates subject basis, scans resolved round ordinal, and binds canonical envelope"
    )]
    pub fn export_award_from_subject(
        &self,
        chat: &ChatUniverse,
        director_cfg: &DirectorConfigV1,
        action_index: u32,
        request_id: &str,
        max_subject_cut_index: Option<usize>,
    ) -> Result<(usize, BoundFloorAwardEnvelopeV1, Vec<u8>), BridgeError> {
        self.require_read_and_camera_grants()?;

        let branch = chat
            .branches
            .get(&director_cfg.subject_branch)
            .ok_or_else(|| {
                BridgeError::SubjectBasisMismatch(format!(
                    "unknown subject branch '{}'",
                    director_cfg.subject_branch
                ))
            })?;

        let actual_genesis_root = warp_state_root(branch.frontier_state.initial_state())
            .map_err(|e| BridgeError::SubjectBasisMismatch(e.to_string()))?;
        if actual_genesis_root != director_cfg.expected_subject_genesis_root {
            return Err(BridgeError::SubjectBasisMismatch(format!(
                "subject genesis root {} != expected {}",
                hex32(&actual_genesis_root),
                hex32(&director_cfg.expected_subject_genesis_root)
            )));
        }

        let tip = max_subject_cut_index
            .unwrap_or_else(|| chat.visible_tip_cut_index(branch))
            .min(branch.cuts.len().saturating_sub(1));

        let resolve_rule_id = rule_id_for_name(CMD_RESOLVE_BIDS);
        let wl_id = WorldlineId::from_bytes(worldline_bytes(&director_cfg.subject_branch));

        let mut observed_resolved_rounds = 0u32;
        for cut_idx in 1..=tip {
            let prev_cp = &branch.cuts[cut_idx - 1];
            let cur_cp = &branch.cuts[cut_idx];
            if cur_cp.echo_tick_count != prev_cp.echo_tick_count + 1 {
                continue;
            }
            let (snap, receipt, patch) =
                &branch.frontier_state.tick_history()[cur_cp.echo_tick_count - 1];
            let fl_node = crate::schema::floor_node_id();
            let mutated_floor = patch.ops().iter().any(|op| {
                matches!(
                    op,
                    warp_core::WarpOp::SetAttachment { key, value: Some(_) }
                        if matches!(key.owner, warp_core::AttachmentOwner::Node(nk) if nk.local_id == fl_node)
                )
            });
            let is_applied_resolve = receipt.entries().len() == 1
                && receipt.entries()[0].rule_id == resolve_rule_id
                && matches!(
                    receipt.entries()[0].disposition,
                    warp_core::TickReceiptDisposition::Applied
                )
                && mutated_floor;
            if !is_applied_resolve {
                continue;
            }

            let (before_state, _) = chat
                .restore_warp_state_at_cut(&director_cfg.subject_branch, cut_idx - 1)
                .map_err(|e| BridgeError::DerivationFailed(e.to_string()))?;
            let (after_state, _) = chat
                .restore_warp_state_at_cut(&director_cfg.subject_branch, cut_idx)
                .map_err(|e| BridgeError::DerivationFailed(e.to_string()))?;

            let before_store = before_state
                .store(&chat.warp_id)
                .ok_or_else(|| BridgeError::DerivationFailed("missing before store".to_owned()))?;
            let pre_room = RoomSnapshot::read_from_store(before_store, &chat.participant_ids)
                .map_err(|e| BridgeError::DerivationFailed(e.to_string()))?;
            if pre_room.floor.phase != FloorPhase::Bidding || pre_room.active_round.is_none() {
                continue;
            }

            observed_resolved_rounds = observed_resolved_rounds.saturating_add(1);
            if observed_resolved_rounds != director_cfg.selector.resolved_bid_round_ordinal {
                continue;
            }

            if pre_room.room_id != director_cfg.selector.room_id {
                return Err(BridgeError::DerivationFailed(format!(
                    "selector room_id '{}' != pre_room '{}'",
                    director_cfg.selector.room_id, pre_room.room_id
                )));
            }
            if pre_room.floor.consecutive_bots
                != director_cfg.selector.expected_consecutive_bots_before
            {
                return Err(BridgeError::DerivationFailed(format!(
                    "selector expected consecutive_bots_before={}, found {}",
                    director_cfg.selector.expected_consecutive_bots_before,
                    pre_room.floor.consecutive_bots
                )));
            }

            let award: FloorAwardV1 = derive_floor_award(
                &before_state,
                &AppliedAwardTransition {
                    warp_id: chat.warp_id,
                    participant_ids: &chat.participant_ids,
                    expected_worldline_id: wl_id,
                    expected_branch: &director_cfg.subject_branch,
                    expected_writer_tag: "default",
                    actual_worldline_id: wl_id,
                    actual_branch: &director_cfg.subject_branch,
                    actual_writer_tag: "default",
                    worldline_tick_after: WorldlineTick::from_raw(
                        cur_cp.decision.echo_tick_after.0,
                    ),
                    commit_global_tick: None,
                    commit_hash: snap.hash,
                    receipt,
                    patch,
                    ticketed_receipt_ref: None,
                },
                &after_state,
            )
            .map_err(|e: AwardDerivationError| BridgeError::DerivationFailed(e.to_string()))?;

            let binding = DirectorRequestBindingV1 {
                schema_version: DIRECTOR_REQUEST_BINDING_SCHEMA_V1.to_owned(),
                show_revision: self.show_revision.clone(),
                session_id: self.session_id.clone(),
                director_branch: director_cfg.director_worldline_id.clone(),
                cue_id: director_cfg.cue_id.clone(),
                action_index,
                request_id: request_id.to_owned(),
                subject_branch: director_cfg.subject_branch.clone(),
                expected_subject_genesis_root: director_cfg.expected_subject_genesis_root,
                selector: RoundSelectorV1 {
                    room_id: director_cfg.selector.room_id.clone(),
                    resolved_bid_round_ordinal: director_cfg.selector.resolved_bid_round_ordinal,
                    expected_consecutive_bots_before: director_cfg
                        .selector
                        .expected_consecutive_bots_before,
                },
            };
            let envelope = BoundFloorAwardEnvelopeV1::new(binding, award);
            let bytes = envelope
                .to_canonical_cbor()
                .map_err(|e| BridgeError::DerivationFailed(e.to_string()))?;
            return Ok((cut_idx, envelope, bytes));
        }

        Err(BridgeError::RoundNotYetResolved {
            requested_ordinal: director_cfg.selector.resolved_bid_round_ordinal,
            observed_ordinals: observed_resolved_rounds,
        })
    }

    /// Delivers `response_bytes` (`BoundFloorAwardEnvelopeV1` canonical CBOR) into `director` with
    /// retry idempotence, session/basis checks, and explicit [`AckDeliveryMode`]!
    ///
    /// - If `action_id` is already `Acknowledged` with the same `response_digest_hex`, returns
    ///   idempotently without submitting a duplicate rewrite to `W_director`.
    /// - Under [`AckDeliveryMode::InterruptBeforeAck`], commits on `W_director` and records `PendingAck` in
    ///   the journal so [`Self::reconcile_interrupted_action`] must reconcile before further delivery!
    ///
    /// # Errors
    ///
    /// Returns [`BridgeError`] on unauthorized grant, halted bridge, unreconciled `PendingAck`,
    /// stale session/binding, or malformed bytes.
    pub fn deliver_bound_award_to_director(
        &mut self,
        director: &mut DirectorUniverse,
        subject_cut: SubjectCutBinding,
        response_bytes: &[u8],
        ack_mode: AckDeliveryMode,
    ) -> Result<BridgeJournalEntryV1, BridgeError> {
        let resolved_subject_cut_index = subject_cut.as_option();
        let interrupt_before_ack = matches!(ack_mode, AckDeliveryMode::InterruptBeforeAck);
        self.require_read_and_camera_grants()?;

        let decoded = match BoundFloorAwardEnvelopeV1::from_canonical_cbor(response_bytes) {
            Ok(env) => env,
            Err(err) => {
                let entry = BridgeJournalEntryV1 {
                    action_id: format!("{}:malformed", self.session_id),
                    attempt: 1,
                    request_id: "malformed".to_owned(),
                    provenance_posture: "application_witnessed".to_owned(),
                    resolved_subject_cut_index,
                    response_bytes_hex: hex::encode(response_bytes),
                    response_digest_hex: String::new(),
                    status: BridgeActionStatus::Rejected {
                        code: "MalformedEnvelope".to_owned(),
                        detail: err.to_string(),
                    },
                };
                self.journal.push(entry);
                return Err(BridgeError::DerivationFailed(err.to_string()));
            }
        };

        let digest_hex = hex32(
            &decoded
                .canonical_digest()
                .map_err(|e| BridgeError::DerivationFailed(e.to_string()))?,
        );
        let action_id = self.action_id_for(&decoded.binding.cue_id, decoded.binding.action_index);
        let prev_attempt = self.actions.get(&action_id).map_or(0, |e| e.attempt);

        // Reject stale responses from old sessions, wrong show revision, or wrong basis!
        if decoded.binding.session_id != self.session_id
            || decoded.binding.show_revision != self.show_revision
            || decoded.binding.session_id != director.config.session_id
            || decoded.binding.director_branch != director.config.director_worldline_id
            || decoded.binding.cue_id != director.config.cue_id
        {
            let detail = format!(
                "stale or mismatched session/cue binding (got session='{}', expected='{}')",
                decoded.binding.session_id, self.session_id
            );
            let entry = BridgeJournalEntryV1 {
                action_id,
                attempt: prev_attempt.saturating_add(1),
                request_id: decoded.binding.request_id,
                provenance_posture: "application_witnessed".to_owned(),
                resolved_subject_cut_index,
                response_bytes_hex: hex::encode(response_bytes),
                response_digest_hex: digest_hex,
                status: BridgeActionStatus::Rejected {
                    code: "StaleSessionBinding".to_owned(),
                    detail: detail.clone(),
                },
            };
            self.journal.push(entry);
            return Err(BridgeError::StaleSessionOrBinding(detail));
        }

        if decoded.binding.expected_subject_genesis_root
            != director.config.expected_subject_genesis_root
            || decoded.binding.selector != director.config.selector
        {
            let detail =
                "subject genesis basis or round selector disagreed with director cue".to_owned();
            let entry = BridgeJournalEntryV1 {
                action_id,
                attempt: prev_attempt.saturating_add(1),
                request_id: decoded.binding.request_id,
                provenance_posture: "application_witnessed".to_owned(),
                resolved_subject_cut_index,
                response_bytes_hex: hex::encode(response_bytes),
                response_digest_hex: digest_hex,
                status: BridgeActionStatus::Rejected {
                    code: "BasisOrSelectorMismatch".to_owned(),
                    detail: detail.clone(),
                },
            };
            self.journal.push(entry);
            return Err(BridgeError::SubjectBasisMismatch(detail));
        }

        // Check existing action state for idempotence or unreconciled interruption!
        if let Some(existing) = self.actions.get(&action_id).cloned() {
            match &existing.status {
                BridgeActionStatus::PendingAck { .. } => {
                    return Err(BridgeError::UnreconciledPendingAction { action_id });
                }
                BridgeActionStatus::Acknowledged {
                    applied_director_cut_id,
                    applied_director_root_hex,
                } => {
                    if existing.response_digest_hex == digest_hex {
                        // Retry-idempotent duplicate delivery: return acknowledged outcome without second commit!
                        let dup_entry = BridgeJournalEntryV1 {
                            action_id: action_id.clone(),
                            attempt: existing.attempt.saturating_add(1),
                            request_id: decoded.binding.request_id,
                            provenance_posture: existing.provenance_posture.clone(),
                            resolved_subject_cut_index,
                            response_bytes_hex: existing.response_bytes_hex.clone(),
                            response_digest_hex: digest_hex,
                            status: BridgeActionStatus::Acknowledged {
                                applied_director_cut_id: applied_director_cut_id.clone(),
                                applied_director_root_hex: applied_director_root_hex.clone(),
                            },
                        };
                        self.journal.push(dup_entry.clone());
                        self.actions.insert(action_id, dup_entry.clone());
                        return Ok(dup_entry);
                    }
                    let reason = format!(
                        "conflicting payload digest for already-acknowledged action '{action_id}'"
                    );
                    self.halted_reason = Some(reason.clone());
                    return Err(BridgeError::BridgeHalted(reason));
                }
                BridgeActionStatus::HaltedUncertain { detail } => {
                    return Err(BridgeError::BridgeHalted(detail.clone()));
                }
                BridgeActionStatus::Rejected { .. } => {}
            }
        }

        let dir_cut = director
            .ingest_bound_award_bytes(response_bytes)
            .map_err(|e: KernelError| BridgeError::DerivationFailed(e.to_string()))?;

        let posture = if decoded.award.source_ref.ticketed_receipt_ref().is_some() {
            "ticketed_receipt".to_owned()
        } else {
            "application_witnessed".to_owned()
        };

        let status = if interrupt_before_ack {
            BridgeActionStatus::PendingAck {
                applied_director_cut_id: dir_cut.cut_id,
                applied_director_root_hex: dir_cut.post_root_hex,
            }
        } else {
            BridgeActionStatus::Acknowledged {
                applied_director_cut_id: dir_cut.cut_id,
                applied_director_root_hex: dir_cut.post_root_hex,
            }
        };

        let entry = BridgeJournalEntryV1 {
            action_id: action_id.clone(),
            attempt: prev_attempt.saturating_add(1),
            request_id: decoded.binding.request_id,
            provenance_posture: posture,
            resolved_subject_cut_index,
            response_bytes_hex: hex::encode(response_bytes),
            response_digest_hex: digest_hex,
            status,
        };
        self.journal.push(entry.clone());
        self.actions.insert(action_id, entry.clone());
        Ok(entry)
    }

    /// Reconciles an interrupted (`PendingAck`) action by `action_id` against `W_director`'s actual
    /// committed state (Gate A item 3: *"Interrupt between action and acknowledgment, reconcile by
    /// action ID and stop on uncertain outcome."*).
    ///
    /// - If `W_director`'s committed `ObservationSlot` holds the exact `bound_envelope_digest_hex`
    ///   matching the journaled `PendingAck` entry, promotes the action to `Acknowledged` without
    ///   re-submitting!
    /// - Otherwise, marks the action `HaltedUncertain` and halts the bridge fail-closed!
    ///
    /// # Errors
    ///
    /// Returns [`BridgeError::BridgeHalted`] if `action_id` is unknown or `W_director`'s state is uncertain.
    pub fn reconcile_interrupted_action(
        &mut self,
        director: &DirectorUniverse,
        action_id: &str,
    ) -> Result<BridgeJournalEntryV1, BridgeError> {
        self.require_read_and_camera_grants()?;

        let Some(existing) = self.actions.get(action_id).cloned() else {
            let reason = format!("cannot reconcile unknown action_id '{action_id}'");
            self.halted_reason = Some(reason.clone());
            return Err(BridgeError::BridgeHalted(reason));
        };

        let BridgeActionStatus::PendingAck {
            applied_director_cut_id,
            applied_director_root_hex,
        } = &existing.status
        else {
            return Ok(existing);
        };

        let tip_obs = director.tip_cut().snapshot.observed.as_ref();
        let matches_committed = tip_obs.is_some_and(|obs| {
            obs.bound_envelope_digest_hex == existing.response_digest_hex
                && obs.request_id == existing.request_id
        }) && director.cuts.iter().any(|c| {
            &c.cut_id == applied_director_cut_id && &c.post_root_hex == applied_director_root_hex
        });

        if matches_committed {
            let reconciled = BridgeJournalEntryV1 {
                attempt: existing.attempt.saturating_add(1),
                status: BridgeActionStatus::Acknowledged {
                    applied_director_cut_id: applied_director_cut_id.clone(),
                    applied_director_root_hex: applied_director_root_hex.clone(),
                },
                ..existing
            };
            self.journal.push(reconciled.clone());
            self.actions
                .insert(action_id.to_owned(), reconciled.clone());
            Ok(reconciled)
        } else {
            let detail = format!(
                "uncertain outcome for interrupted action '{action_id}': director state does not match journaled PendingAck"
            );
            let halted_entry = BridgeJournalEntryV1 {
                attempt: existing.attempt.saturating_add(1),
                status: BridgeActionStatus::HaltedUncertain {
                    detail: detail.clone(),
                },
                ..existing
            };
            self.halted_reason = Some(detail.clone());
            self.journal.push(halted_entry.clone());
            self.actions.insert(action_id.to_owned(), halted_entry);
            Err(BridgeError::BridgeHalted(detail))
        }
    }
}
