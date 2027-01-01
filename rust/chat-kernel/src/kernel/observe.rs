//! `KernelPort::observe` handler for `GroupChatKernel`.

use echo_wasm_abi::kernel_port::{
    AbiError, BuiltinObserverPlan, GlobalTick, HeadObservation, ObservationArtifact, ObservationAt,
    ObservationBasisPosture, ObservationFrame, ObservationHashInput, ObservationPayload,
    ObservationProjection, QueryReadingIdentity, ReadingBudgetPosture, ReadingEnvelope,
    ReadingObserverBasis, ReadingObserverPlan, ReadingResidualPosture, ReadingRightsPosture,
    ReadingWitnessRef, ResolvedObservationCoordinate, SnapshotObservation, WorldlineId,
    WorldlineTick, error_codes,
};

use crate::ids::{domain_hash, worldline_bytes};
use crate::observation::evaluate_query_bytes_at_coordinate;
use crate::portable_bundle::{
    BridgeDiagnosticsSectionV1, PresentationEvidenceBundleV1, build_honest_scene_04_bundle_bytes,
};
use crate::protocol::{
    QUERY_DIRECTOR_COLD_REPLAY, QUERY_DIRECTOR_STATE, QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE,
    QUERY_PRESENT_EXPORT_BUNDLE, QUERY_PRESENT_RECOVER_BUNDLE,
    QUERY_TRUSTED_HOST_A1_CAUSAL_RECOVERY, QUERY_TRUSTED_HOST_A1_SMOKE,
};
use crate::trusted_host::TrustedGateA1Host;

use super::{GateARehearsalSession, GroupChatKernel};

impl GroupChatKernel {
    pub(super) fn handle_observe(
        &self,
        request: echo_wasm_abi::kernel_port::ObservationRequest,
    ) -> Result<ObservationArtifact, AbiError> {
        let active_u = self.universe();
        let wl_name = self
            .resolve_worldline_name(&request.coordinate.worldline_id)
            .ok_or_else(|| AbiError {
                code: error_codes::INVALID_WORLDLINE,
                message: format!(
                    "unknown worldline '{}'",
                    hex::encode(request.coordinate.worldline_id.as_bytes())
                ),
            })?;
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
            ObservationAt::Tick { worldline_tick } => branch
                .cuts
                .iter()
                .position(|c| c.decision.echo_tick_after.0 == worldline_tick.0)
                .ok_or_else(|| AbiError {
                    code: error_codes::INVALID_TICK,
                    message: format!("unknown echo tick {} on '{wl_name}'", worldline_tick.0),
                })?,
        };

        let cp = branch.cuts.get(cut_index).ok_or_else(|| AbiError {
            code: error_codes::INVALID_TICK,
            message: format!("unknown cut {cut_index} on '{wl_name}'"),
        })?;

        let state_root = hex::decode(&cp.decision.post_root_hex).unwrap_or_else(|_| vec![0; 32]);
        let commit_hash = branch
            .cuts
            .get(..=cut_index)
            .and_then(|slice| {
                slice
                    .iter()
                    .rev()
                    .find_map(|c| c.decision.native_echo.as_ref())
            })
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
                        _ => evaluate_query_bytes_at_coordinate(
                            active_u,
                            (&wl_name, cut_index),
                            *query_id,
                            vars_bytes,
                        )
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
}
