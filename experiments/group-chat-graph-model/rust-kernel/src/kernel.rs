//! `GroupChatKernel` implementing `echo_wasm_abi::kernel_port::KernelPort` over `ChatUniverse`.

use echo_wasm_abi::kernel_port::{
    ABI_VERSION, AbiError, BuiltinObserverPlan, DispatchResponse, GlobalTick, HeadObservation,
    KernelPort, ObservationArtifact, ObservationAt, ObservationBasisPosture, ObservationFrame,
    ObservationHashInput, ObservationPayload, ObservationProjection, QueryReadingIdentity,
    ReadingBudgetPosture, ReadingEnvelope, ReadingObserverBasis, ReadingObserverPlan,
    ReadingResidualPosture, ReadingRightsPosture, ReadingWitnessRef, RegistryInfo,
    ResolvedObservationCoordinate, RunCompletion, RunId, SchedulerState, SchedulerStatus,
    SnapshotObservation, WorkState, WorldlineId, WorldlineTick, error_codes,
};

use crate::award_law::warp_state_root;
use crate::bridge::GateABridge;
use crate::director::{DirectorConfigV1, DirectorUniverse};
use crate::error::KernelError;
use crate::fixtures::{
    build_duplicate_bid_control_universe, build_empty_universe,
    build_scene_04_rehearsal_chat_universe, build_wallet_walkthrough_universe,
};
use crate::history::ChatUniverse;
use crate::ids::{domain_hash, worldline_bytes};
use crate::observation::evaluate_query_bytes;
use crate::portable_bundle::{
    BridgeDiagnosticsSectionV1, PresentationEvidenceBundleV1, build_honest_scene_04_bundle_bytes,
};
use crate::protocol::{
    APP_OP_FORK_FROM_CUT, APP_OP_LOAD_SCENARIO, APP_OP_REHEARSE_AWARD_ADVANCE_TIME,
    APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, APP_OP_REHEARSE_AWARD_EXIT,
    APP_OP_REHEARSE_AWARD_INJECT_LIE, APP_OP_REHEARSE_AWARD_RECONCILE, APP_OP_REHEARSE_AWARD_SCRUB,
    APP_OP_REHEARSE_AWARD_START, APP_OP_RESET_CURSOR, APP_OP_SEEK_CUT, APP_OP_STEP_BATCH,
    ForkFromCutRequest, LoadScenarioRequest, QUERY_DIRECTOR_COLD_REPLAY, QUERY_DIRECTOR_STATE,
    QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE, QUERY_PRESENT_EXPORT_BUNDLE, QUERY_PRESENT_RECOVER_BUNDLE,
    QUERY_TRUSTED_HOST_A1_CAUSAL_RECOVERY, QUERY_TRUSTED_HOST_A1_SMOKE,
    RehearseAwardDeliverRequest, RehearseAwardReconcileRequest, RehearseAwardStartRequest,
    RehearseAwardTimeRequest, SeekCutRequest, StepBatchRequest,
};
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
            .unwrap_or_else(|| "req-scene-04-award".to_owned());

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

        self.bridge
            .deliver_bound_award_to_director(
                &mut self.director,
                Some(resolved_cut),
                &owned_bytes,
                req.interrupt_before_ack,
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
                delivery_attempt_count: u32::try_from(self.bridge.journal.len()).unwrap_or(u32::MAX),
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

/// Application kernel installed into `warp-wasm` via `warp_wasm::install_kernel` (§1, §7).
pub struct GroupChatKernel {
    interactive_universe: ChatUniverse,
    rehearsal: Option<GateARehearsalSession>,
    dispatch_generation: u64,
    registry: RegistryInfo,
}

impl GroupChatKernel {
    /// Constructs a `GroupChatKernel` initialized with `"wallet"` or `"empty"` scenario.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if universe bootstrap or scenario execution fails.
    pub fn with_scenario(scenario: &str) -> Result<Self, KernelError> {
        let universe = match scenario {
            "empty" => build_empty_universe()?,
            "duplicate_bid_control" => build_duplicate_bid_control_universe()?,
            _ => build_wallet_walkthrough_universe()?,
        };
        Ok(Self {
            interactive_universe: universe,
            rehearsal: None,
            dispatch_generation: 0,
            registry: RegistryInfo {
                codec_id: Some("cbor-canonical-v1".to_owned()),
                registry_version: Some("1".to_owned()),
                schema_sha256_hex: Some(hex::encode(domain_hash(
                    "desk:exp:group-chat-schema:v1",
                    &[b"cmd/chat/*", b"cmd/director/*"],
                ))),
                abi_version: ABI_VERSION,
            },
        })
    }

    /// Borrows the active [`ChatUniverse`] (rehearsal subject when Gate A rehearsal is active, else interactive).
    #[must_use]
    pub fn universe(&self) -> &ChatUniverse {
        self.rehearsal
            .as_ref()
            .map_or(&self.interactive_universe, |r| &r.subject_chat)
    }

    fn active_universe_mut(&mut self) -> &mut ChatUniverse {
        if let Some(r) = &mut self.rehearsal {
            &mut r.subject_chat
        } else {
            &mut self.interactive_universe
        }
    }

    fn resolve_worldline_name(&self, abi_wl: &WorldlineId) -> Option<String> {
        for name in self.universe().branches.keys() {
            if &worldline_bytes(name) == abi_wl.as_bytes() {
                return Some(name.clone());
            }
        }
        None
    }

    fn map_err(err: &KernelError) -> AbiError {
        let code = match err {
            KernelError::UnknownWorldline { .. } => error_codes::INVALID_WORLDLINE,
            KernelError::UnknownCut { .. } => error_codes::INVALID_TICK,
            KernelError::BackwardTimestamp { .. }
            | KernelError::InvalidJitterBounds { .. }
            | KernelError::WireDecode { .. } => error_codes::INVALID_PAYLOAD,
            KernelError::CanonicalAtom { .. }
            | KernelError::EngineFailure { .. }
            | KernelError::FootprintSoundness { .. }
            | KernelError::ArithmeticOverflow { .. } => error_codes::ENGINE_ERROR,
        };
        AbiError {
            code,
            message: err.to_string(),
        }
    }

    fn current_status(&self) -> SchedulerStatus {
        let generation = self.dispatch_generation;
        SchedulerStatus {
            state: SchedulerState::Inactive,
            active_mode: None,
            work_state: WorkState::Quiescent,
            run_id: (generation > 0).then_some(RunId(generation)),
            latest_cycle_global_tick: (generation > 0).then_some(GlobalTick(generation)),
            latest_commit_global_tick: (generation > 0).then_some(GlobalTick(generation)),
            last_quiescent_global_tick: (generation > 0).then_some(GlobalTick(generation)),
            last_run_completion: (generation > 0).then_some(RunCompletion::Quiesced),
        }
    }
}

impl KernelPort for GroupChatKernel {
    fn dispatch_intent(&mut self, intent_bytes: &[u8]) -> Result<DispatchResponse, AbiError> {
        let (op_id, vars_bytes) =
            echo_wasm_abi::unpack_intent_v1(intent_bytes).map_err(|err| AbiError {
                code: error_codes::INVALID_INTENT,
                message: format!("malformed EINT envelope: {err}"),
            })?;

        match op_id {
            APP_OP_STEP_BATCH => {
                let req: StepBatchRequest =
                    echo_wasm_abi::decode_cbor(vars_bytes).map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid StepBatchRequest: {err}"),
                    })?;
                self.active_universe_mut()
                    .step_batch(req.batch, true)
                    .map_err(|e| Self::map_err(&e))?;
            }
            APP_OP_FORK_FROM_CUT => {
                let req: ForkFromCutRequest =
                    echo_wasm_abi::decode_cbor(vars_bytes).map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid ForkFromCutRequest: {err}"),
                    })?;
                self.active_universe_mut()
                    .fork_from_cut(
                        &req.parent_worldline_id,
                        req.parent_cut_index,
                        req.child_worldline_id,
                        req.label,
                    )
                    .map_err(|e| Self::map_err(&e))?;
            }
            APP_OP_SEEK_CUT => {
                let req: SeekCutRequest =
                    echo_wasm_abi::decode_cbor(vars_bytes).map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid SeekCutRequest: {err}"),
                    })?;
                self.active_universe_mut()
                    .seek_cut(&req.worldline_id, req.cut_index)
                    .map_err(|e| Self::map_err(&e))?;
            }
            APP_OP_RESET_CURSOR => {
                self.active_universe_mut().reset_cursor_to_genesis();
            }
            APP_OP_LOAD_SCENARIO => {
                let req: LoadScenarioRequest =
                    echo_wasm_abi::decode_cbor(vars_bytes).map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid LoadScenarioRequest: {err}"),
                    })?;
                self.rehearsal = None;
                self.interactive_universe = match req.scenario.as_str() {
                    "empty" => build_empty_universe().map_err(|e| Self::map_err(&e))?,
                    "duplicate_bid_control" => {
                        build_duplicate_bid_control_universe().map_err(|e| Self::map_err(&e))?
                    }
                    _ => build_wallet_walkthrough_universe().map_err(|e| Self::map_err(&e))?,
                };
            }
            APP_OP_REHEARSE_AWARD_START => {
                let req: RehearseAwardStartRequest = echo_wasm_abi::decode_cbor(vars_bytes)
                    .map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid RehearseAwardStartRequest: {err}"),
                    })?;
                let session = GateARehearsalSession::start(&req).map_err(|e| Self::map_err(&e))?;
                self.rehearsal = Some(session);
            }
            APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE => {
                let req: RehearseAwardDeliverRequest = echo_wasm_abi::decode_cbor(vars_bytes)
                    .map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid RehearseAwardDeliverRequest: {err}"),
                    })?;
                let reh = self.rehearsal.as_mut().ok_or_else(|| AbiError {
                    code: error_codes::INVALID_INTENT,
                    message: "Gate A rehearsal session is not active".to_owned(),
                })?;
                reh.deliver_evidence(&req)?;
            }
            APP_OP_REHEARSE_AWARD_ADVANCE_TIME => {
                let req: RehearseAwardTimeRequest = echo_wasm_abi::decode_cbor(vars_bytes)
                    .map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid RehearseAwardTimeRequest: {err}"),
                    })?;
                let reh = self.rehearsal.as_mut().ok_or_else(|| AbiError {
                    code: error_codes::INVALID_INTENT,
                    message: "Gate A rehearsal session is not active".to_owned(),
                })?;
                reh.advance_time(req.playhead_ms)
                    .map_err(|e| Self::map_err(&e))?;
            }
            APP_OP_REHEARSE_AWARD_SCRUB => {
                let req: RehearseAwardTimeRequest = echo_wasm_abi::decode_cbor(vars_bytes)
                    .map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid RehearseAwardTimeRequest: {err}"),
                    })?;
                let reh = self.rehearsal.as_mut().ok_or_else(|| AbiError {
                    code: error_codes::INVALID_INTENT,
                    message: "Gate A rehearsal session is not active".to_owned(),
                })?;
                let _ = reh.director.select_cut_for_playhead(req.playhead_ms);
            }
            APP_OP_REHEARSE_AWARD_RECONCILE => {
                let req: RehearseAwardReconcileRequest = echo_wasm_abi::decode_cbor(vars_bytes)
                    .map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid RehearseAwardReconcileRequest: {err}"),
                    })?;
                let reh = self.rehearsal.as_mut().ok_or_else(|| AbiError {
                    code: error_codes::INVALID_INTENT,
                    message: "Gate A rehearsal session is not active".to_owned(),
                })?;
                reh.bridge
                    .reconcile_interrupted_action(&reh.director, &req.action_id)
                    .map_err(|e| AbiError {
                        code: error_codes::ENGINE_ERROR,
                        message: e.to_string(),
                    })?;
            }
            APP_OP_REHEARSE_AWARD_EXIT => {
                self.rehearsal = None;
            }
            APP_OP_REHEARSE_AWARD_INJECT_LIE => {
                let reh = self.rehearsal.as_mut().ok_or_else(|| AbiError {
                    code: error_codes::INVALID_INTENT,
                    message: "Gate A rehearsal session is not active".to_owned(),
                })?;
                reh.inject_lying_bridge_attempt()?;
            }
            other => {
                return Err(AbiError {
                    code: error_codes::INVALID_INTENT,
                    message: format!("unsupported application operation id 0x{other:08x}"),
                });
            }
        }

        self.dispatch_generation = self.dispatch_generation.saturating_add(1);
        let intent_id = domain_hash("desk:exp:app-intent:v1", &[intent_bytes]).to_vec();
        let sub_id = domain_hash(
            "desk:exp:app-sub:v1",
            &[intent_bytes, &self.dispatch_generation.to_le_bytes()],
        )
        .to_vec();

        Ok(DispatchResponse {
            accepted: true,
            intent_id,
            submission_id: Some(sub_id),
            submission_generation: Some(self.dispatch_generation),
            scheduler_status: self.current_status(),
        })
    }

    fn observe(
        &self,
        request: echo_wasm_abi::kernel_port::ObservationRequest,
    ) -> Result<ObservationArtifact, AbiError> {
        let active_u = self.universe();
        let wl_name = self
            .resolve_worldline_name(&request.coordinate.worldline_id)
            .unwrap_or_else(|| active_u.cursor.0.clone());
        let branch = active_u.branches.get(&wl_name).ok_or_else(|| AbiError {
            code: error_codes::INVALID_WORLDLINE,
            message: format!("unknown worldline '{wl_name}'"),
        })?;

        let cut_index = match request.coordinate.at {
            ObservationAt::Frontier => {
                if wl_name == active_u.cursor.0 {
                    active_u.cursor.1
                } else {
                    branch.cuts.len().saturating_sub(1)
                }
            }
            ObservationAt::Tick { worldline_tick } => {
                usize::try_from(worldline_tick.0).unwrap_or(usize::MAX)
            }
        };

        let cp = branch.cuts.get(cut_index).ok_or_else(|| AbiError {
            code: error_codes::INVALID_TICK,
            message: format!("unknown cut {cut_index} on '{wl_name}'"),
        })?;

        let state_root = hex::decode(&cp.decision.post_root_hex).unwrap_or_else(|_| vec![0; 32]);
        let commit_hash = cp
            .decision
            .native_echo
            .as_ref()
            .and_then(|n| hex::decode(&n.commit_hash_hex).ok())
            .unwrap_or_else(|| domain_hash("desk:exp:u0-commit:v1", &[&state_root]).to_vec());
        let echo_tick = cp.decision.echo_tick_after.0;
        let commit_global = (echo_tick > 0).then_some(GlobalTick(echo_tick));
        let abi_wl = WorldlineId::from_bytes(worldline_bytes(&wl_name));

        let resolved = ResolvedObservationCoordinate {
            observation_version: 1,
            worldline_id: abi_wl,
            requested_at: request.coordinate.at,
            resolved_worldline_tick: WorldlineTick(echo_tick),
            commit_global_tick: commit_global,
            observed_after_global_tick: (self.dispatch_generation > 0)
                .then_some(GlobalTick(self.dispatch_generation)),
            state_root: state_root.clone(),
            commit_hash: commit_hash.clone(),
        };

        let witness = if echo_tick == 0 {
            ReadingWitnessRef::EmptyFrontier {
                worldline_id: abi_wl,
                state_root: state_root.clone(),
                commit_hash: commit_hash.clone(),
            }
        } else {
            ReadingWitnessRef::ResolvedCommit {
                reference: echo_wasm_abi::kernel_port::ProvenanceRef {
                    worldline_id: abi_wl,
                    worldline_tick: WorldlineTick(echo_tick.saturating_sub(1)),
                    commit_hash: commit_hash.clone(),
                },
            }
        };

        let (observer_basis, observer_plan, query_identity, payload) =
            match (&request.frame, &request.projection) {
                (ObservationFrame::CommitBoundary, ObservationProjection::Head) => (
                    ReadingObserverBasis::CommitBoundary,
                    ReadingObserverPlan::Builtin {
                        plan: BuiltinObserverPlan::CommitBoundaryHead,
                    },
                    None,
                    ObservationPayload::Head {
                        head: HeadObservation {
                            worldline_tick: WorldlineTick(echo_tick),
                            commit_global_tick: commit_global,
                            state_root,
                            commit_id: commit_hash,
                        },
                    },
                ),
                (ObservationFrame::CommitBoundary, ObservationProjection::Snapshot) => (
                    ReadingObserverBasis::CommitBoundary,
                    ReadingObserverPlan::Builtin {
                        plan: BuiltinObserverPlan::CommitBoundarySnapshot,
                    },
                    None,
                    ObservationPayload::Snapshot {
                        snapshot: SnapshotObservation {
                            worldline_tick: WorldlineTick(echo_tick),
                            commit_global_tick: commit_global,
                            state_root,
                            commit_id: commit_hash,
                        },
                    },
                ),
                (
                    ObservationFrame::QueryView,
                    ObservationProjection::Query {
                        query_id,
                        vars_bytes,
                    },
                ) => {
                    let data = match *query_id {
                        QUERY_DIRECTOR_STATE => {
                            let val = self.rehearsal.as_ref().map_or_else(
                                || serde_json::json!({ "active": false }),
                                GateARehearsalSession::to_state_json,
                            );
                            serde_json::to_vec(&val).map_err(|e| AbiError {
                                code: error_codes::CODEC_ERROR,
                                message: e.to_string(),
                            })?
                        }
                        QUERY_DIRECTOR_COLD_REPLAY => {
                            let reh = self.rehearsal.as_ref().ok_or_else(|| AbiError {
                                code: error_codes::INVALID_INTENT,
                                message: "Gate A rehearsal session is not active".to_owned(),
                            })?;
                            let rep = reh
                                .director
                                .cold_replay_disconnected()
                                .map_err(|e| Self::map_err(&e))?;
                            serde_json::to_vec(&rep).map_err(|e| AbiError {
                                code: error_codes::CODEC_ERROR,
                                message: e.to_string(),
                            })?
                        }
                        QUERY_TRUSTED_HOST_A1_SMOKE => {
                            let rep =
                                TrustedGateA1Host::run_a1_0_to_3_self_check().map_err(|e| {
                                    AbiError {
                                        code: error_codes::ENGINE_ERROR,
                                        message: e.to_string(),
                                    }
                                })?;
                            serde_json::to_vec(&rep).map_err(|e| AbiError {
                                code: error_codes::CODEC_ERROR,
                                message: e.to_string(),
                            })?
                        }
                        QUERY_TRUSTED_HOST_A1_CAUSAL_RECOVERY => {
                            let rep =
                                TrustedGateA1Host::run_a1_4_to_5_self_check().map_err(|e| {
                                    AbiError {
                                        code: error_codes::ENGINE_ERROR,
                                        message: e.to_string(),
                                    }
                                })?;
                            serde_json::to_vec(&rep).map_err(|e| AbiError {
                                code: error_codes::CODEC_ERROR,
                                message: e.to_string(),
                            })?
                        }
                        QUERY_PRESENT_EXPORT_BUNDLE => {
                            let cbor_bytes =
                                build_honest_scene_04_bundle_bytes().map_err(|e| AbiError {
                                    code: error_codes::ENGINE_ERROR,
                                    message: e.to_string(),
                                })?;
                            let _ = BridgeDiagnosticsSectionV1 {
                                delivery_summary: String::new(),
                                delivery_attempt_count: 0,
                            };
                            serde_json::to_vec(&serde_json::json!({
                                "bundle_cbor_hex": hex::encode(&cbor_bytes),
                                "bundle_byte_len": cbor_bytes.len(),
                            }))
                            .map_err(|e| AbiError {
                                code: error_codes::CODEC_ERROR,
                                message: e.to_string(),
                            })?
                        }
                        QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE => {
                            let reh = self.rehearsal.as_ref().ok_or_else(|| AbiError {
                                code: error_codes::INVALID_PAYLOAD,
                                message: "no active Gate A/A.1 rehearsal session".to_owned(),
                            })?;
                            let cbor_bytes =
                                reh.export_active_bundle_bytes().map_err(|msg| AbiError {
                                    code: error_codes::INVALID_PAYLOAD,
                                    message: msg,
                                })?;
                            serde_json::to_vec(&serde_json::json!({
                                "session_id": reh.director.config.session_id,
                                "bundle_cbor_hex": hex::encode(&cbor_bytes),
                                "bundle_byte_len": cbor_bytes.len(),
                            }))
                            .map_err(|e| AbiError {
                                code: error_codes::CODEC_ERROR,
                                message: e.to_string(),
                            })?
                        }
                        QUERY_PRESENT_RECOVER_BUNDLE => {
                            let (_, rep) =
                                PresentationEvidenceBundleV1::decode_and_recover_read_only(
                                    vars_bytes,
                                )
                                .map_err(|e| AbiError {
                                    code: error_codes::INVALID_PAYLOAD,
                                    message: e.to_string(),
                                })?;
                            serde_json::to_vec(&rep).map_err(|e| AbiError {
                                code: error_codes::CODEC_ERROR,
                                message: e.to_string(),
                            })?
                        }
                        _ => evaluate_query_bytes(active_u, *query_id, vars_bytes)
                            .map_err(|e| Self::map_err(&e))?,
                    };
                    let vars_digest = echo_wasm_abi::query_vars_digest_v1(vars_bytes);
                    let basis_digest = domain_hash(
                        "desk:exp:query-basis:v1",
                        &[wl_name.as_bytes(), &cut_index.to_le_bytes(), &state_root],
                    )
                    .to_vec();
                    let aperture_digest =
                        domain_hash("desk:exp:aperture:v1", &[b"unbounded-public"]).to_vec();
                    let reading_id = domain_hash(
                        "desk:exp:reading-id:v1",
                        &[
                            &query_id.to_le_bytes(),
                            &vars_digest,
                            &basis_digest,
                            &aperture_digest,
                        ],
                    )
                    .to_vec();
                    (
                        ReadingObserverBasis::QueryView,
                        ReadingObserverPlan::Builtin {
                            plan: BuiltinObserverPlan::QueryBytes,
                        },
                        Some(QueryReadingIdentity {
                            reading_id,
                            query_id: *query_id,
                            vars_digest,
                            basis_digest,
                            aperture_digest,
                        }),
                        ObservationPayload::QueryBytes { data },
                    )
                }
                _ => {
                    return Err(AbiError {
                        code: error_codes::UNSUPPORTED_FRAME_PROJECTION,
                        message: "unsupported frame/projection pairing".to_owned(),
                    });
                }
            };

        let reading = ReadingEnvelope {
            observer_plan,
            observer_instance: None,
            observer_basis,
            contract: None,
            query_identity,
            retained_evidence: Vec::new(),
            witness_refs: vec![witness],
            parent_basis_posture: ObservationBasisPosture::Worldline,
            budget_posture: ReadingBudgetPosture::UnboundedOneShot,
            rights_posture: ReadingRightsPosture::KernelPublic,
            residual_posture: ReadingResidualPosture::Complete,
        };

        let hash_input = ObservationHashInput {
            resolved: resolved.clone(),
            reading: reading.clone(),
            frame: request.frame.clone(),
            projection: request.projection.clone(),
            payload: payload.clone(),
        };
        let hash_bytes = echo_wasm_abi::encode_cbor(&hash_input).map_err(|err| AbiError {
            code: error_codes::CODEC_ERROR,
            message: format!("failed to encode ObservationHashInput: {err}"),
        })?;
        let artifact_hash = blake3::hash(&hash_bytes).as_bytes().to_vec();

        Ok(ObservationArtifact {
            resolved,
            reading,
            frame: request.frame,
            projection: request.projection,
            artifact_hash,
            payload,
        })
    }

    fn registry_info(&self) -> RegistryInfo {
        self.registry.clone()
    }

    fn scheduler_status(&self) -> Result<SchedulerStatus, AbiError> {
        Ok(self.current_status())
    }
}
