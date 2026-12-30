//! Isolated Gate A (`DirectorUniverse` + `GateABridge`) and Gate A.1 (`TrustedGateA1Host`) rehearsal session.

use echo_wasm_abi::kernel_port::{AbiError, error_codes};

use crate::award_law::warp_state_root;
use crate::bridge::GateABridge;
use crate::director::{DirectorConfigV1, DirectorUniverse};
use crate::error::KernelError;
use crate::fixtures::build_scene_04_rehearsal_chat_universe;
use crate::history::ChatUniverse;
use crate::portable_bundle::{BridgeDiagnosticsSectionV1, PresentationEvidenceBundleV1};
use crate::protocol::{RehearseAwardDeliverRequest, RehearseAwardStartRequest};
use crate::trusted_causal::{
    LyingBridgeAttemptReportV1, TrustedCausalError, VerifiedCausalFocusChainV1,
    attempt_live_lying_bridge_on_host,
};
use crate::trusted_host::{TrustedGateA1Host, TrustedHostError};

/// Isolated Gate A & Gate A.1 rehearsal session owning its own `W_chat` subject, `W_director` worldline,
/// journaled `GateABridge`, and ticketed two-worldline `TrustedGateA1Host` without touching the user's
/// interactive `ChatUniverse`.
pub struct GateARehearsalSession {
    /// Subject `W_chat` universe stepped through Scene 04's Round 3 resolution (`w0@c16`).
    pub subject_chat: ChatUniverse,
    /// Independent `W_director` universe.
    pub director: DirectorUniverse,
    /// Journaled application-witnessed courier bridge.
    pub bridge: GateABridge,
    /// Real ticketed two-worldline `TrustedRuntimeHost` + in-memory WAL running in lockstep (`A.1.4–A.1.5`).
    pub trusted_a1: TrustedGateA1Host,
    /// Exact 176-byte `CausalTickReceiptRef` of `W_chat`'s Round 3 award commit on `trusted_a1`.
    pub chat_award_receipt_ref: warp_core::CausalTickReceiptRef,
    /// Monotonic playhead watermark committed on `trusted_a1`'s `W_director`.
    pub a1_last_playhead_ms: u64,
    /// Monotonic 1-based director cut ordinal committed on `trusted_a1`'s `W_director`.
    pub a1_director_cut_ordinal: u64,
    /// Cached verified cross-worldline causal chain (`FocusLeaseV1 -> W_director entry -> CausalTickReceiptRef -> W_chat entry -> derive_floor_award`).
    pub latest_a1_causal_chain: Option<VerifiedCausalFocusChainV1>,
    /// Recorded Lying Bridge attempt when the user clicks `"Inject Lying Bridge (agy)"` (green parent check + red `derive_floor_award` check + withheld focus).
    pub latest_lying_bridge_attempt: Option<LyingBridgeAttemptReportV1>,
}

impl GateARehearsalSession {
    /// Starts an isolated Scene 04 rehearsal session.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if subject or director bootstrap fails.
    pub fn start(req: &RehearseAwardStartRequest) -> Result<Self, KernelError> {
        let subject_chat = build_scene_04_rehearsal_chat_universe()?;
        let genesis_root = warp_state_root(
            subject_chat.branches["w0"].frontier_state.initial_state(),
        )
        .map_err(|e| KernelError::EngineFailure {
            stage: "GateARehearsalSession::subject_genesis_root",
            detail: e.to_string(),
        })?;
        let session_id = req
            .session_id
            .clone()
            .unwrap_or_else(|| "gate-a-session-1".to_owned());
        let mut cfg = DirectorConfigV1::scene_04_default(&session_id, genesis_root);
        if let Some(due) = req.due_time_ms {
            cfg.due_time_ms = due;
        }
        if let Some(rev) = req.camera_policy_revision {
            cfg.pointer_policy.camera_policy_revision = rev;
        }
        let bridge = GateABridge::new(&cfg.session_id, &cfg.show_revision);
        let director = DirectorUniverse::new(cfg)?;

        let mut trusted_a1 = TrustedGateA1Host::boot_two_worlds_with_overrides(
            &session_id,
            req.due_time_ms,
            req.camera_policy_revision,
        )
        .map_err(|e| KernelError::EngineFailure {
            stage: "GateARehearsalSession::trusted_a1_boot",
            detail: e.to_string(),
        })?;
        let (_, chat_award_receipt_ref) =
            trusted_a1
                .step_scene_04_chat_award_ticketed()
                .map_err(|e| KernelError::EngineFailure {
                    stage: "GateARehearsalSession::trusted_a1_chat_award",
                    detail: e.to_string(),
                })?;
        let latest_a1_causal_chain = trusted_a1.project_verified_causal_chain().ok();

        Ok(Self {
            subject_chat,
            director,
            bridge,
            trusted_a1,
            chat_award_receipt_ref,
            a1_last_playhead_ms: 0,
            a1_director_cut_ordinal: 0,
            latest_a1_causal_chain,
            latest_lying_bridge_attempt: None,
        })
    }

    /// Exports the selected floor award from `W_chat` (releasing all subject borrows!) and delivers
    /// the owned canonical bytes into `W_director`.
    ///
    /// # Errors
    ///
    /// Returns [`AbiError`] if the bridge rejects or halts.
    pub fn deliver_evidence(&mut self, req: &RehearseAwardDeliverRequest) -> Result<(), AbiError> {
        let action_index = req.action_index.unwrap_or(0);
        let request_id = req
            .request_id
            .clone()
            .unwrap_or_else(|| "req-scene-04-verify".to_owned());

        // Borrow of `self.subject_chat` is confined strictly to this block and dropped before `W_director` dispatch!
        let (resolved_cut, owned_bytes) = {
            let (cut_idx, _env, bytes) = self
                .bridge
                .export_award_from_subject(
                    &self.subject_chat,
                    &self.director.config,
                    action_index,
                    &request_id,
                    None,
                )
                .map_err(|e| AbiError {
                    code: error_codes::INVALID_PAYLOAD,
                    message: e.to_string(),
                })?;
            (cut_idx, bytes)
        };

        let ack_mode = if req.interrupt_before_ack {
            crate::bridge::AckDeliveryMode::InterruptBeforeAck
        } else {
            crate::bridge::AckDeliveryMode::AcknowledgeOnCommit
        };
        self.bridge
            .deliver_bound_award_to_director(
                &mut self.director,
                crate::bridge::SubjectCutBinding::Resolved(resolved_cut),
                &owned_bytes,
                ack_mode,
            )
            .map_err(|e| AbiError {
                code: error_codes::ENGINE_ERROR,
                message: e.to_string(),
            })?;

        let (_, a1_bytes) = self
            .trusted_a1
            .export_ticketed_bound_award(action_index, &request_id, self.chat_award_receipt_ref)
            .map_err(|e| AbiError {
                code: error_codes::ENGINE_ERROR,
                message: e.to_string(),
            })?;
        match self.trusted_a1.observe_director_award_with_verified_parent(
            &a1_bytes,
            vec![warp_core::IngressCausalParent::TickReceipt {
                receipt_ref: self.chat_award_receipt_ref,
            }],
        ) {
            Ok(_) => {
                self.a1_director_cut_ordinal = self.a1_director_cut_ordinal.saturating_add(1);
            }
            Err(TrustedCausalError::DuplicateSubmission { .. }) => {}
            Err(err) => {
                return Err(AbiError {
                    code: error_codes::ENGINE_ERROR,
                    message: err.to_string(),
                });
            }
        }
        self.latest_a1_causal_chain = self.trusted_a1.project_verified_causal_chain().ok();
        self.latest_lying_bridge_attempt = None;
        Ok(())
    }

    /// Simulates a lying courier attempt (genuine Codex `CausalTickReceiptRef` parent + canonical `"agy"` payload)
    /// against the live fail-closed A.1 guard without mutating `W_director` or unlocking focus!
    ///
    /// # Errors
    ///
    /// Returns [`AbiError`] if the guard unexpectedly failed to catch the semantic lie.
    pub fn inject_lying_bridge_attempt(&mut self) -> Result<(), AbiError> {
        let rep =
            attempt_live_lying_bridge_on_host(&mut self.trusted_a1, self.chat_award_receipt_ref)
                .map_err(|msg| AbiError {
                    code: error_codes::ENGINE_ERROR,
                    message: msg,
                })?;
        self.latest_lying_bridge_attempt = Some(rep);
        self.latest_a1_causal_chain = self.trusted_a1.project_verified_causal_chain().ok();
        Ok(())
    }

    /// Advances both `DirectorUniverse` and the ticketed `TrustedGateA1Host` director clock to `playhead_ms`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if `DirectorUniverse` or `TrustedGateA1Host` advancement fails.
    pub fn advance_time(&mut self, playhead_ms: u64) -> Result<(), KernelError> {
        self.director.advance_playhead_ms(playhead_ms)?;
        if playhead_ms > self.a1_last_playhead_ms {
            let next_ord = self.a1_director_cut_ordinal.saturating_add(1);
            match self
                .trusted_a1
                .advance_director_time_ticketed(playhead_ms, next_ord)
            {
                Ok(_) => {
                    self.a1_director_cut_ordinal = next_ord;
                    self.a1_last_playhead_ms = playhead_ms;
                }
                Err(TrustedHostError::DuplicateSubmission { .. }) => {}
                Err(err) => {
                    return Err(KernelError::EngineFailure {
                        stage: "GateARehearsalSession::advance_a1_time",
                        detail: err.to_string(),
                    });
                }
            }
            self.latest_a1_causal_chain = self.trusted_a1.project_verified_causal_chain().ok();
        }
        Ok(())
    }

    /// Exports the live active `trusted_a1` host session into a canonical CBOR
    /// [`PresentationEvidenceBundleV1`] once `W_director` has committed `FocusLeaseV1` at a `Clean`
    /// WAL boundary (`R-18`).
    ///
    /// # Errors
    ///
    /// Returns an error string if `FocusLeaseV1` has not yet committed or WAL export fails.
    pub fn export_active_bundle_bytes(&self) -> Result<Vec<u8>, String> {
        let dir_snap = self
            .trusted_a1
            .current_director_snapshot()
            .map_err(|e| e.to_string())?;
        if dir_snap.focus.is_none() {
            return Err(
                "active rehearsal session has not yet committed FocusLeaseV1 (deliver award evidence and advance clock to 23,600 ms first)"
                    .to_owned(),
            );
        }
        let bundle = PresentationEvidenceBundleV1::export_from_trusted_host(
            &self.trusted_a1,
            Some(BridgeDiagnosticsSectionV1 {
                delivery_summary: format!(
                    "live rehearsal session {}",
                    self.director.config.session_id
                ),
                delivery_attempt_count: u32::try_from(self.bridge.journal.len())
                    .unwrap_or(u32::MAX),
            }),
        )
        .map_err(|e| e.to_string())?;
        bundle.to_canonical_cbor().map_err(|e| e.to_string())
    }

    /// Serializes the active Gate A rehearsal state for `QUERY_DIRECTOR_STATE`.
    #[must_use]
    pub fn to_state_json(&self) -> serde_json::Value {
        let cur = self.director.current_cut();
        let tip = self.director.tip_cut();
        let subject_tip = self.subject_chat.branches["w0"]
            .cuts
            .last()
            .map(|c| &c.decision);
        let a1_focus_ready = self
            .trusted_a1
            .current_director_snapshot()
            .is_ok_and(|snap| snap.focus.is_some());
        serde_json::json!({
            "active": true,
            "provenance_posture": "Gate A control: application_witnessed · Gate A.1 host: ticketed_receipt",
            "gate_a_control_posture": "application_witnessed",
            "gate_a1_host_posture": "ticketed_receipt",
            "active_bundle_export_ready": a1_focus_ready,
            "session_id": self.director.config.session_id,
            "show_revision": self.director.config.show_revision,
            "director_worldline_id": self.director.config.director_worldline_id,
            "director_warp_id_hex": hex::encode(self.director.warp_id.0),
            "subject_warp_id_hex": hex::encode(self.subject_chat.warp_id.0),
            "cursor_cut_index": self.director.cursor_cut_index,
            "tip_cut_index": self.director.cuts.len().saturating_sub(1),
            "current_cut": cur,
            "tip_cut": tip,
            "director_cuts": self.director.cuts,
            "recorded_inputs": self.director.recorded_inputs,
            "bridge": {
                "grants": self.bridge.grants,
                "halted_reason": self.bridge.halted_reason,
                "journal": self.bridge.journal,
                "actions": self.bridge.actions,
            },
            "subject_award_cut": subject_tip,
            "trusted_a1_causal_chain": self.latest_a1_causal_chain,
            "lying_bridge_attempt": self.latest_lying_bridge_attempt,
        })
    }
}
