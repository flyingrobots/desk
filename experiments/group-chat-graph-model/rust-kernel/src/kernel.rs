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

use crate::error::KernelError;
use crate::fixtures::{
    build_duplicate_bid_control_universe, build_empty_universe, build_wallet_walkthrough_universe,
};
use crate::history::ChatUniverse;
use crate::ids::{domain_hash, worldline_bytes};
use crate::observation::evaluate_query_bytes;
use crate::protocol::{
    APP_OP_FORK_FROM_CUT, APP_OP_LOAD_SCENARIO, APP_OP_RESET_CURSOR, APP_OP_SEEK_CUT,
    APP_OP_STEP_BATCH, ForkFromCutRequest, LoadScenarioRequest, SeekCutRequest, StepBatchRequest,
};

/// Application kernel installed into `warp-wasm` via `warp_wasm::install_kernel` (§1, §7).
pub struct GroupChatKernel {
    universe: ChatUniverse,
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
            universe,
            dispatch_generation: 0,
            registry: RegistryInfo {
                codec_id: Some("cbor-canonical-v1".to_owned()),
                registry_version: Some("1".to_owned()),
                schema_sha256_hex: Some(hex::encode(domain_hash(
                    "desk:exp:group-chat-schema:v1",
                    &[b"cmd/chat/*"],
                ))),
                abi_version: ABI_VERSION,
            },
        })
    }

    /// Borrows the underlying [`ChatUniverse`] for native Rust differential tests.
    #[must_use]
    pub const fn universe(&self) -> &ChatUniverse {
        &self.universe
    }

    fn resolve_worldline_name(&self, abi_wl: &WorldlineId) -> Option<String> {
        for name in self.universe.branches.keys() {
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
                self.universe
                    .step_batch(req.batch, true)
                    .map_err(|e| Self::map_err(&e))?;
            }
            APP_OP_FORK_FROM_CUT => {
                let req: ForkFromCutRequest =
                    echo_wasm_abi::decode_cbor(vars_bytes).map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid ForkFromCutRequest: {err}"),
                    })?;
                self.universe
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
                self.universe
                    .seek_cut(&req.worldline_id, req.cut_index)
                    .map_err(|e| Self::map_err(&e))?;
            }
            APP_OP_RESET_CURSOR => {
                self.universe.reset_cursor_to_genesis();
            }
            APP_OP_LOAD_SCENARIO => {
                let req: LoadScenarioRequest =
                    echo_wasm_abi::decode_cbor(vars_bytes).map_err(|err| AbiError {
                        code: error_codes::INVALID_PAYLOAD,
                        message: format!("invalid LoadScenarioRequest: {err}"),
                    })?;
                self.universe = match req.scenario.as_str() {
                    "empty" => build_empty_universe().map_err(|e| Self::map_err(&e))?,
                    "duplicate_bid_control" => {
                        build_duplicate_bid_control_universe().map_err(|e| Self::map_err(&e))?
                    }
                    _ => build_wallet_walkthrough_universe().map_err(|e| Self::map_err(&e))?,
                };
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

    fn observe(&self, request: echo_wasm_abi::kernel_port::ObservationRequest) -> Result<ObservationArtifact, AbiError> {
        let wl_name = self
            .resolve_worldline_name(&request.coordinate.worldline_id)
            .unwrap_or_else(|| self.universe.cursor.0.clone());
        let branch = self
            .universe
            .branches
            .get(&wl_name)
            .ok_or_else(|| AbiError {
                code: error_codes::INVALID_WORLDLINE,
                message: format!("unknown worldline '{wl_name}'"),
            })?;

        let cut_index = match request.coordinate.at {
            ObservationAt::Frontier => {
                if wl_name == self.universe.cursor.0 {
                    self.universe.cursor.1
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
            .unwrap_or_else(|| {
                domain_hash("desk:exp:u0-commit:v1", &[&state_root]).to_vec()
            });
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

        let (observer_basis, observer_plan, query_identity, payload) = match (&request.frame, &request.projection) {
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
                let data = evaluate_query_bytes(&self.universe, *query_id, vars_bytes)
                    .map_err(|e| Self::map_err(&e))?;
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
