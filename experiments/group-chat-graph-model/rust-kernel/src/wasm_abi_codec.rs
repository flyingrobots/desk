//! Application EINT packing and `ObservationRequest` / `ObservationArtifact` wire codecs.

use echo_wasm_abi::kernel_port::{
    DispatchResponse, ErrEnvelope, ObservationArtifact, ObservationAt, ObservationCoordinate,
    ObservationFrame, ObservationPayload, ObservationProjection, ObservationRequest, OkEnvelope,
    WorldlineId,
};
use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;

use crate::ids::{self, hex32, worldline_bytes};
use crate::protocol::{
    APP_OP_FORK_FROM_CUT, APP_OP_LOAD_SCENARIO, APP_OP_REHEARSE_AWARD_ADVANCE_TIME,
    APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, APP_OP_REHEARSE_AWARD_EXIT,
    APP_OP_REHEARSE_AWARD_INJECT_LIE, APP_OP_REHEARSE_AWARD_RECONCILE, APP_OP_REHEARSE_AWARD_SCRUB,
    APP_OP_REHEARSE_AWARD_START, APP_OP_RESET_CURSOR, APP_OP_SEEK_CUT, APP_OP_STEP_BATCH,
    CompareQueryVars, CutQueryVars, ForkFromCutRequest, LoadScenarioRequest, QUERY_CHAT_COMPARE,
    RehearseAwardDeliverRequest, RehearseAwardReconcileRequest, RehearseAwardStartRequest,
    RehearseAwardTimeRequest, SeekCutRequest, StepBatchRequest, pack_eint_bytes,
};
use crate::{error, to_uint8array};

/// Packs an application EINT v1 command envelope (`Uint8Array`) from `(op_id, json_vars)`
/// for passing directly to `warp_wasm::dispatch_intent`.
///
/// # Errors
///
/// Returns a JS string error if `json_vars` does not match `op_id`'s request schema.
#[wasm_bindgen]
pub fn pack_app_intent_eint(op_id: u32, json_vars: &str) -> Result<Uint8Array, JsValue> {
    let bytes = pack_app_intent_eint_bytes(op_id, json_vars)
        .map_err(|err| JsValue::from_str(&err.to_string()))?;
    Ok(to_uint8array(&bytes))
}

/// Native byte-packing counterpart to [`pack_app_intent_eint`].
///
/// # Errors
///
/// Returns [`error::KernelError`] on unknown `op_id` or malformed JSON.
pub fn pack_app_intent_eint_bytes(
    op_id: u32,
    json_vars: &str,
) -> Result<Vec<u8>, error::KernelError> {
    match op_id {
        APP_OP_STEP_BATCH => {
            let req: StepBatchRequest =
                serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                    boundary: "StepBatchRequest",
                    detail: e.to_string(),
                })?;
            pack_eint_bytes(op_id, &req)
        }
        APP_OP_FORK_FROM_CUT => {
            let req: ForkFromCutRequest =
                serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                    boundary: "ForkFromCutRequest",
                    detail: e.to_string(),
                })?;
            pack_eint_bytes(op_id, &req)
        }
        APP_OP_SEEK_CUT => {
            let req: SeekCutRequest =
                serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                    boundary: "SeekCutRequest",
                    detail: e.to_string(),
                })?;
            pack_eint_bytes(op_id, &req)
        }
        APP_OP_RESET_CURSOR => pack_eint_bytes(op_id, &()),
        APP_OP_LOAD_SCENARIO => {
            let req: LoadScenarioRequest =
                serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                    boundary: "LoadScenarioRequest",
                    detail: e.to_string(),
                })?;
            pack_eint_bytes(op_id, &req)
        }
        APP_OP_REHEARSE_AWARD_START => {
            let req: RehearseAwardStartRequest = if json_vars.trim().is_empty() {
                RehearseAwardStartRequest {
                    session_id: None,
                    due_time_ms: None,
                    camera_policy_revision: None,
                }
            } else {
                serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                    boundary: "RehearseAwardStartRequest",
                    detail: e.to_string(),
                })?
            };
            pack_eint_bytes(op_id, &req)
        }
        APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE => {
            let req: RehearseAwardDeliverRequest = if json_vars.trim().is_empty() {
                RehearseAwardDeliverRequest::default()
            } else {
                serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                    boundary: "RehearseAwardDeliverRequest",
                    detail: e.to_string(),
                })?
            };
            pack_eint_bytes(op_id, &req)
        }
        APP_OP_REHEARSE_AWARD_ADVANCE_TIME | APP_OP_REHEARSE_AWARD_SCRUB => {
            let req: RehearseAwardTimeRequest =
                serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                    boundary: "RehearseAwardTimeRequest",
                    detail: e.to_string(),
                })?;
            pack_eint_bytes(op_id, &req)
        }
        APP_OP_REHEARSE_AWARD_RECONCILE => {
            let req: RehearseAwardReconcileRequest =
                serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                    boundary: "RehearseAwardReconcileRequest",
                    detail: e.to_string(),
                })?;
            pack_eint_bytes(op_id, &req)
        }
        APP_OP_REHEARSE_AWARD_EXIT | APP_OP_REHEARSE_AWARD_INJECT_LIE => {
            pack_eint_bytes(op_id, &())
        }
        other => Err(error::KernelError::WireDecode {
            boundary: "op_id",
            detail: format!("unknown application op_id 0x{other:08x}"),
        }),
    }
}

/// Packs a canonical-CBOR `ObservationRequest` (`CommitBoundary` + `Head`) for `warp_wasm::observe`.
///
/// # Errors
///
/// Returns a JS error if request construction fails.
#[wasm_bindgen]
pub fn pack_head_observe_cbor(worldline_name: &str) -> Result<Uint8Array, JsValue> {
    let bytes = pack_head_observe_cbor_bytes(worldline_name)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(to_uint8array(&bytes))
}

/// Native byte helper for [`pack_head_observe_cbor`].
///
/// # Errors
///
/// Returns [`error::KernelError`] if CBOR encoding fails.
pub fn pack_head_observe_cbor_bytes(worldline_name: &str) -> Result<Vec<u8>, error::KernelError> {
    let req = ObservationRequest::builtin_one_shot(
        ObservationCoordinate {
            worldline_id: WorldlineId::from_bytes(worldline_bytes(worldline_name)),
            at: ObservationAt::Frontier,
        },
        ObservationFrame::CommitBoundary,
        ObservationProjection::Head,
    )
    .map_err(|e| error::KernelError::WireDecode {
        boundary: "ObservationRequest::Head",
        detail: format!("{e:?}"),
    })?;
    echo_wasm_abi::encode_cbor(&req).map_err(|e| error::KernelError::WireDecode {
        boundary: "encode_cbor(Head)",
        detail: e.to_string(),
    })
}

/// Packs a canonical-CBOR `ObservationRequest` (`QueryView` + `Query`) for `warp_wasm::observe`.
///
/// # Errors
///
/// Returns a JS error if `json_vars` is invalid.
#[wasm_bindgen]
pub fn pack_query_observe_cbor(
    worldline_name: &str,
    query_id: u32,
    json_vars: &str,
) -> Result<Uint8Array, JsValue> {
    let bytes = pack_query_observe_cbor_bytes(worldline_name, query_id, json_vars)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(to_uint8array(&bytes))
}

/// Native byte helper for [`pack_query_observe_cbor`].
///
/// # Errors
///
/// Returns [`error::KernelError`] if vars JSON or CBOR encoding fails.
pub fn pack_query_observe_cbor_bytes(
    worldline_name: &str,
    query_id: u32,
    json_vars: &str,
) -> Result<Vec<u8>, error::KernelError> {
    let vars_bytes = if json_vars.trim().is_empty() {
        Vec::new()
    } else if query_id == QUERY_CHAT_COMPARE {
        let parsed: CompareQueryVars =
            serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                boundary: "CompareQueryVars",
                detail: e.to_string(),
            })?;
        echo_wasm_abi::encode_cbor(&parsed).map_err(|e| error::KernelError::WireDecode {
            boundary: "encode_cbor(CompareQueryVars)",
            detail: e.to_string(),
        })?
    } else {
        let parsed: CutQueryVars =
            serde_json::from_str(json_vars).map_err(|e| error::KernelError::WireDecode {
                boundary: "CutQueryVars",
                detail: e.to_string(),
            })?;
        echo_wasm_abi::encode_cbor(&parsed).map_err(|e| error::KernelError::WireDecode {
            boundary: "encode_cbor(CutQueryVars)",
            detail: e.to_string(),
        })?
    };

    let req = ObservationRequest::builtin_one_shot(
        ObservationCoordinate {
            worldline_id: WorldlineId::from_bytes(worldline_bytes(worldline_name)),
            at: ObservationAt::Frontier,
        },
        ObservationFrame::QueryView,
        ObservationProjection::Query {
            query_id,
            vars_bytes,
        },
    )
    .map_err(|e| error::KernelError::WireDecode {
        boundary: "ObservationRequest::Query",
        detail: format!("{e:?}"),
    })?;
    echo_wasm_abi::encode_cbor(&req).map_err(|e| error::KernelError::WireDecode {
        boundary: "encode_cbor(Query)",
        detail: e.to_string(),
    })
}

/// Decodes a CBOR response envelope returned by `warp_wasm::dispatch_intent` into lossless JSON.
///
/// # Errors
///
/// Returns a JS error if the CBOR bytes cannot be decoded.
#[wasm_bindgen]
pub fn decode_dispatch_envelope_json(cbor_bytes: &[u8]) -> Result<String, JsValue> {
    decode_dispatch_envelope_json_native(cbor_bytes).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Native helper for [`decode_dispatch_envelope_json`].
///
/// # Errors
///
/// Returns [`error::KernelError`] if decoding fails.
pub fn decode_dispatch_envelope_json_native(
    cbor_bytes: &[u8],
) -> Result<String, error::KernelError> {
    if let Ok(ok) = echo_wasm_abi::decode_cbor::<OkEnvelope<DispatchResponse>>(cbor_bytes) {
        let d = ok.data;
        let val = serde_json::json!({
            "ok": true,
            "accepted": d.accepted,
            "intent_id_hex": hex::encode(&d.intent_id),
            "submission_id_hex": d.submission_id.as_ref().map(hex::encode),
            "submission_generation": d.submission_generation.map(ids::U64Str),
        });
        return serde_json::to_string(&val).map_err(|e| error::KernelError::WireDecode {
            boundary: "DispatchResponse->json",
            detail: e.to_string(),
        });
    }
    let err = echo_wasm_abi::decode_cbor::<ErrEnvelope>(cbor_bytes).map_err(|e| {
        error::KernelError::WireDecode {
            boundary: "ErrEnvelope",
            detail: e.to_string(),
        }
    })?;
    serde_json::to_string(&serde_json::json!({
        "ok": false,
        "code": err.code,
        "message": err.message,
    }))
    .map_err(|e| error::KernelError::WireDecode {
        boundary: "ErrEnvelope->json",
        detail: e.to_string(),
    })
}

/// Decodes a CBOR response envelope returned by `warp_wasm::observe` into lossless JSON.
///
/// # Errors
///
/// Returns a JS error if the CBOR bytes cannot be decoded.
#[wasm_bindgen]
pub fn decode_observe_envelope_json(cbor_bytes: &[u8]) -> Result<String, JsValue> {
    decode_observe_envelope_json_native(cbor_bytes).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Native helper for [`decode_observe_envelope_json`].
///
/// # Errors
///
/// Returns [`error::KernelError`] if decoding fails.
pub fn decode_observe_envelope_json_native(
    cbor_bytes: &[u8],
) -> Result<String, error::KernelError> {
    if let Ok(ok) = echo_wasm_abi::decode_cbor::<OkEnvelope<ObservationArtifact>>(cbor_bytes) {
        let art = ok.data;
        let state_root_hex = to_hex_slice(&art.resolved.state_root);
        let commit_hash_hex = to_hex_slice(&art.resolved.commit_hash);
        let artifact_hash_hex = to_hex_slice(&art.artifact_hash);
        let echo_tick = ids::U64Str(art.resolved.resolved_worldline_tick.as_u64());

        let payload_json = match art.payload {
            ObservationPayload::Head { head } => serde_json::json!({
                "kind": "head",
                "worldline_tick": ids::U64Str(head.worldline_tick.as_u64()),
                "state_root_hex": to_hex_slice(&head.state_root),
                "commit_id_hex": to_hex_slice(&head.commit_id),
            }),
            ObservationPayload::Snapshot { snapshot } => serde_json::json!({
                "kind": "snapshot",
                "worldline_tick": ids::U64Str(snapshot.worldline_tick.as_u64()),
                "state_root_hex": to_hex_slice(&snapshot.state_root),
                "commit_id_hex": to_hex_slice(&snapshot.commit_id),
            }),
            ObservationPayload::QueryBytes { data } => {
                let parsed: serde_json::Value =
                    serde_json::from_slice(&data).map_err(|e| error::KernelError::WireDecode {
                        boundary: "QueryBytes JSON",
                        detail: e.to_string(),
                    })?;
                serde_json::json!({
                    "kind": "query_bytes",
                    "data": parsed,
                })
            }
            ObservationPayload::TruthChannels { .. } => serde_json::json!({
                "kind": "truth_channels",
            }),
        };

        return serde_json::to_string(&serde_json::json!({
            "ok": true,
            "resolved": {
                "worldline_tick": echo_tick,
                "state_root_hex": state_root_hex,
                "commit_hash_hex": commit_hash_hex,
            },
            "artifact_hash_hex": artifact_hash_hex,
            "payload": payload_json,
        }))
        .map_err(|e| error::KernelError::WireDecode {
            boundary: "ObservationArtifact->json",
            detail: e.to_string(),
        });
    }

    let err = echo_wasm_abi::decode_cbor::<ErrEnvelope>(cbor_bytes).map_err(|e| {
        error::KernelError::WireDecode {
            boundary: "ErrEnvelope",
            detail: e.to_string(),
        }
    })?;
    serde_json::to_string(&serde_json::json!({
        "ok": false,
        "code": err.code,
        "message": err.message,
    }))
    .map_err(|e| error::KernelError::WireDecode {
        boundary: "ErrEnvelope->json",
        detail: e.to_string(),
    })
}

fn to_hex_slice(bytes: &[u8]) -> String {
    if let Ok(arr) = <[u8; 32]>::try_from(bytes) {
        hex32(&arr)
    } else {
        hex::encode(bytes)
    }
}
