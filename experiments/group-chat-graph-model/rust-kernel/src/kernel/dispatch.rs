//! `KernelPort::dispatch_intent` handler for `GroupChatKernel`.

use echo_wasm_abi::kernel_port::{AbiError, DispatchResponse, error_codes};

use crate::fixtures::{
    build_duplicate_bid_control_universe, build_empty_universe, build_wallet_walkthrough_universe,
};
use crate::ids::domain_hash;
use crate::protocol::{
    APP_OP_FORK_FROM_CUT, APP_OP_LOAD_SCENARIO, APP_OP_REHEARSE_AWARD_ADVANCE_TIME,
    APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, APP_OP_REHEARSE_AWARD_EXIT,
    APP_OP_REHEARSE_AWARD_INJECT_LIE, APP_OP_REHEARSE_AWARD_RECONCILE, APP_OP_REHEARSE_AWARD_SCRUB,
    APP_OP_REHEARSE_AWARD_START, APP_OP_RESET_CURSOR, APP_OP_SEEK_CUT, APP_OP_STEP_BATCH,
    ForkFromCutRequest, LoadScenarioRequest, RehearseAwardDeliverRequest,
    RehearseAwardReconcileRequest, RehearseAwardStartRequest, RehearseAwardTimeRequest,
    SeekCutRequest, StepBatchRequest,
};

use super::{GateARehearsalSession, GroupChatKernel};

impl GroupChatKernel {
    pub(super) fn handle_dispatch_intent(
        &mut self,
        intent_bytes: &[u8],
    ) -> Result<DispatchResponse, AbiError> {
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
}
