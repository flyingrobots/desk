//! Experiment-local WASM and native kernel crate for `"Who gets to speak?"`
//!
//! Under default feature `demo-kernel`, installs [`kernel::GroupChatKernel`] into `warp-wasm` via
//! `warp_wasm::install_kernel`, executing real `cmd/chat/*` rewrite rules on `warp-core::Engine`
//! (`RuleExecutor::observed` + `footprint_enforce_release`). Under `--no-default-features --features verifier-wasm`,
//! builds a clean isolated browser verifier WASM (`pkg-verifier/`) with zero `GroupChatKernel`,
//! zero `GateABridge`, and zero `fault_bridge`.

#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::print_stdout, clippy::print_stderr, clippy::exit)]

/// Room-boundary validation, 5-rank race arbitration, and `Engine::commit_with_state` driver.
pub mod admission;
/// Pure versioned domain observation law `derive_floor_award` and canonical CBOR request bindings.
pub mod award_law;
/// Genesis room graph bootstrap, rule installation, and deterministic ID allocator.
pub mod bootstrap;
/// Gate A application-witnessed presentation bridge and retry-idempotent delivery journal.
#[cfg(feature = "demo-kernel")]
pub mod bridge;
/// Canonical `edict.canonical-cbor/v1` room node attachments.
pub mod cbor_atoms;
/// Independent `W_director` worldline, `cmd/director/*` rules, and disconnected cold replay.
pub mod director;
/// Typed domain and wire errors.
pub mod error;
/// External batch DTOs, immutable evidence records, and decision receipts.
pub mod evidence;
/// Thirteen deterministic Gate A.1 §7 lying-bridge interventions and isolated permissive test harness (`A.1.8`).
///
/// Strictly excluded from shipping `demo-kernel` (`pkg/`) and `verifier-wasm` (`pkg-verifier/`) builds (`R-5`).
#[cfg(feature = "test-fault-harness")]
pub mod fault_bridge;
/// Canonical minimal-race and Wallet Walkthrough fixtures.
pub mod fixtures;
/// Multi-worldline history, `U0 + WarpTickPatchV1` cursor restoration, cold replay, and diffing.
pub mod history;
/// Lossless `U64Str` codecs and hash helpers.
pub mod ids;
/// `KernelPort` implementation installed into `warp-wasm`.
#[cfg(feature = "demo-kernel")]
pub mod kernel;
/// `KernelPort::observe` query evaluators.
#[cfg(feature = "demo-kernel")]
pub mod observation;
/// Versioned floor policy parameters.
pub mod policy;
/// Portable `PresentationEvidenceBundleV1` canonical CBOR exporter and 4-property read-only WAL recovery (`A.1.6`).
pub mod portable_bundle;
/// Canonical EINT v1 operation IDs and CBOR command/query structs.
pub mod protocol;
/// Typed `GraphStore` readers and RFC 0007 observation assembly.
pub mod room_view;
/// Registered `cmd/chat/*` `warp-core` rewrite rules.
pub mod rules;
/// Deterministic `WarpId`, `NodeId`, `EdgeId`, `TypeId` schema and `@mention` parsing.
pub mod schema;
/// Cross-worldline `CausalTickReceiptRef` parent verification and fresh-host in-memory WAL recovery (`A.1.4–A.1.5`).
pub mod trusted_causal;
/// Encapsulated `TrustedRuntimeHost` + in-memory WAL two-worldline adapter (`A.1.1–A.1.5`).
pub mod trusted_host;
/// Pure standalone presentation evidence bundle verifier and out-of-band policy minting (`A.1.7`).
pub mod verifier;

#[cfg(feature = "demo-kernel")]
use echo_wasm_abi::kernel_port::{
    DispatchResponse, ErrEnvelope, ObservationArtifact, ObservationAt, ObservationCoordinate,
    ObservationFrame, ObservationPayload, ObservationProjection, ObservationRequest, OkEnvelope,
    WorldlineId,
};
use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;

#[cfg(feature = "demo-kernel")]
use crate::ids::{hex32, worldline_bytes};
#[cfg(feature = "demo-kernel")]
use crate::kernel::GroupChatKernel;
#[cfg(feature = "demo-kernel")]
use crate::protocol::{
    APP_OP_FORK_FROM_CUT, APP_OP_LOAD_SCENARIO, APP_OP_REHEARSE_AWARD_ADVANCE_TIME,
    APP_OP_REHEARSE_AWARD_DELIVER_EVIDENCE, APP_OP_REHEARSE_AWARD_EXIT,
    APP_OP_REHEARSE_AWARD_INJECT_LIE, APP_OP_REHEARSE_AWARD_RECONCILE, APP_OP_REHEARSE_AWARD_SCRUB,
    APP_OP_REHEARSE_AWARD_START, APP_OP_RESET_CURSOR, APP_OP_SEEK_CUT, APP_OP_STEP_BATCH,
    CompareQueryVars, CutQueryVars, ForkFromCutRequest, LoadScenarioRequest, QUERY_CHAT_COMPARE,
    RehearseAwardDeliverRequest, RehearseAwardReconcileRequest, RehearseAwardStartRequest,
    RehearseAwardTimeRequest, SeekCutRequest, StepBatchRequest, pack_eint_bytes,
};

// Re-export native `warp-wasm` byte entry points so native tests exercise the identical ABI!
#[cfg(feature = "demo-kernel")]
pub use warp_wasm::{
    dispatch_intent, dispatch_intent_cbor, get_registry_info, get_registry_info_cbor, observe,
    observe_cbor, scheduler_status,
};

/// Installs [`GroupChatKernel`] into `warp-wasm` via `warp_wasm::install_kernel`.
///
/// Pass `"empty"` for a fresh genesis room (`w0@c0`) or `"wallet"` (default) for the
/// pre-stepped Wallet Walkthrough with counterfactual forks `w1` and `w2`.
///
/// **Do not call `warp_wasm::init()` after `init_chat`**: that would overwrite the installed chat kernel.
///
/// # Errors
///
/// Returns a JS string error if bootstrap fails.
#[cfg(feature = "demo-kernel")]
#[wasm_bindgen]
pub fn init_chat(scenario: Option<String>) -> Result<(), JsValue> {
    let mode = scenario.unwrap_or_else(|| "wallet".to_owned());
    let kernel =
        GroupChatKernel::with_scenario(&mode).map_err(|err| JsValue::from_str(&err.to_string()))?;
    warp_wasm::install_kernel(Box::new(kernel));
    Ok(())
}

/// Native Rust equivalent of [`init_chat`] for `cargo test` and the headless CLI.
///
/// # Errors
///
/// Returns [`error::KernelError`] if bootstrap fails.
#[cfg(feature = "demo-kernel")]
pub fn init_chat_native(scenario: &str) -> Result<(), error::KernelError> {
    let kernel = GroupChatKernel::with_scenario(scenario)?;
    warp_wasm::install_kernel(Box::new(kernel));
    Ok(())
}

/// Packs an application EINT v1 command envelope (`Uint8Array`) from `(op_id, json_vars)`
/// for passing directly to `warp_wasm::dispatch_intent`.
///
/// # Errors
///
/// Returns a JS string error if `json_vars` does not match `op_id`'s request schema.
#[cfg(feature = "demo-kernel")]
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
#[cfg(feature = "demo-kernel")]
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
#[cfg(feature = "demo-kernel")]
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
#[cfg(feature = "demo-kernel")]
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
#[cfg(feature = "demo-kernel")]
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
#[cfg(feature = "demo-kernel")]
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
#[cfg(feature = "demo-kernel")]
#[wasm_bindgen]
pub fn decode_dispatch_envelope_json(cbor_bytes: &[u8]) -> Result<String, JsValue> {
    decode_dispatch_envelope_json_native(cbor_bytes).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Native helper for [`decode_dispatch_envelope_json`].
///
/// # Errors
///
/// Returns [`error::KernelError`] if decoding fails.
#[cfg(feature = "demo-kernel")]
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
#[cfg(feature = "demo-kernel")]
#[wasm_bindgen]
pub fn decode_observe_envelope_json(cbor_bytes: &[u8]) -> Result<String, JsValue> {
    decode_observe_envelope_json_native(cbor_bytes).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Native helper for [`decode_observe_envelope_json`].
///
/// # Errors
///
/// Returns [`error::KernelError`] if decoding fails.
#[cfg(feature = "demo-kernel")]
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

#[cfg(feature = "demo-kernel")]
fn to_hex_slice(bytes: &[u8]) -> String {
    if let Ok(arr) = <[u8; 32]>::try_from(bytes) {
        hex32(&arr)
    } else {
        hex::encode(bytes)
    }
}

/// Self-contained reference generator exporting a completed honest Scene 04
/// [`portable_bundle::PresentationEvidenceBundleV1`] as raw canonical CBOR bytes (`Uint8Array`)
/// inside browser WASM (`A.1.6`; use `QUERY_PRESENT_EXPORT_ACTIVE_BUNDLE` for live rehearsal export).
///
/// # Errors
///
/// Returns a JS string error if bundle construction or canonical CBOR encoding fails.
#[cfg(feature = "demo-kernel")]
#[wasm_bindgen]
pub fn export_honest_presentation_bundle_cbor() -> Result<Uint8Array, JsValue> {
    let bytes = portable_bundle::build_honest_scene_04_bundle_bytes()
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(to_uint8array(&bytes))
}

/// Strips `optional_bridge_diagnostics` from a canonical CBOR bundle byte slice and returns
/// the re-encoded canonical CBOR bytes (`Uint8Array`) for clean-instance equivalence testing.
///
/// # Errors
///
/// Returns a JS string error if decoding or canonical CBOR re-encoding fails.
#[wasm_bindgen]
pub fn strip_bundle_bridge_diagnostics_cbor(bundle_bytes: &[u8]) -> Result<Uint8Array, JsValue> {
    let parsed = portable_bundle::PresentationEvidenceBundleV1::from_canonical_cbor(bundle_bytes)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let stripped = parsed
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(to_uint8array(&stripped))
}

/// Recovers and evaluates all 4 portability properties on raw `PresentationEvidenceBundleV1` bytes
/// inside an isolated WASM instance **without** requiring `init_chat()` or any live UI/bridge state!
///
/// # Errors
///
/// Returns a JS string error if decoding, WAL structural integrity, ACK coverage, or semantic recovery fails.
#[wasm_bindgen]
pub fn recover_presentation_bundle_cbor(bundle_bytes: &[u8]) -> Result<String, JsValue> {
    let (_, report) =
        portable_bundle::PresentationEvidenceBundleV1::decode_and_recover_read_only(bundle_bytes)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_json::to_string(&report).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Self-contained reference generator exporting an honest Scene 04 `PresentationEvidenceBundleV1`
/// (`Uint8Array`) in either prerequisite arrival order (`evidence_first == true`:
/// `observeAward -> advanceTime`; `false`: `advanceTime -> observeAward`).
///
/// # Errors
///
/// Returns a JS string error if execution or canonical CBOR encoding fails.
#[cfg(feature = "demo-kernel")]
#[wasm_bindgen]
pub fn export_honest_bundle_with_arrival_order_cbor(
    session_id: &str,
    evidence_first: bool,
) -> Result<Uint8Array, JsValue> {
    let order = if evidence_first {
        verifier::PrerequisiteOrder::EvidenceFirst
    } else {
        verifier::PrerequisiteOrder::DueTimeFirst
    };
    let bytes = verifier::build_honest_bundle_with_arrival_order(session_id, order)
        .map_err(|e| JsValue::from_str(&e))?;
    Ok(to_uint8array(&bytes))
}

/// Runs all 6 ordered Gate A.1 §6 verification checks inside a clean isolated WASM instance
/// (**without** `init_chat()`, zero bridge, zero UI!) and returns the canonical `VerificationReportV1` JSON string.
///
/// # Errors
///
/// Returns a JS string error only if JSON report serialization fails.
#[wasm_bindgen]
pub fn verify_presentation_bundle_cbor(
    policy_bytes: &[u8],
    bundle_bytes: &[u8],
) -> Result<String, JsValue> {
    let report = verifier::verify_bundle_against_policy(policy_bytes, bundle_bytes);
    serde_json::to_string(&report).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Executes all 13 Gate A.1 §7 lying-bridge interventions inside the isolated non-demo fault-harness WASM (`pkg-test-harness/`).
///
/// # Errors
///
/// Returns a JS string error if execution fails.
#[cfg(feature = "test-fault-harness")]
#[wasm_bindgen]
pub fn run_all_thirteen_interventions_wasm() -> Result<String, JsValue> {
    let suite = fault_bridge::run_all_thirteen_lying_bridge_interventions()
        .map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&suite).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Standalone non-demo offline test bundle exporter for `lying-permissive` (excluded from shipping `pkg/` and `pkg-verifier/`).
///
/// # Errors
///
/// Returns a JS string error if bundle construction fails.
#[cfg(feature = "test-fault-harness")]
#[wasm_bindgen]
pub fn export_permissive_lying_bundle_cbor(session_id: &str) -> Result<Uint8Array, JsValue> {
    let bytes = fault_bridge::build_permissive_lying_bundle_for_verifier_test(session_id)
        .map_err(|e| JsValue::from_str(&e))?;
    Ok(to_uint8array(&bytes))
}

/// Standalone non-demo offline test bundle exporter for `truncated` retention (`INCOMPLETE` control; excluded from shipping `pkg/`).
///
/// # Errors
///
/// Returns a JS string error if bundle construction fails.
#[cfg(feature = "test-fault-harness")]
#[wasm_bindgen]
pub fn export_truncated_retention_bundle_cbor(session_id: &str) -> Result<Uint8Array, JsValue> {
    let bytes = fault_bridge::build_truncated_retention_bundle_for_verifier_test(session_id)
        .map_err(|e| JsValue::from_str(&e))?;
    Ok(to_uint8array(&bytes))
}

/// Exports the separately anchored `"Agy legally wins Round 3"` control policy and bundle (`{ policy_cbor_hex, bundle_cbor_hex }`).
///
/// # Errors
///
/// Returns a JS string error if control run execution fails.
#[cfg(feature = "test-fault-harness")]
#[wasm_bindgen]
pub fn export_agy_control_policy_and_bundle_json(session_id: &str) -> Result<String, JsValue> {
    let (pol, bun) = fault_bridge::build_agy_legally_wins_control_policy_and_bundle(session_id)
        .map_err(|e| JsValue::from_str(&e))?;
    let pol_bytes = pol.to_canonical_cbor().map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&serde_json::json!({
        "policy_cbor_hex": hex::encode(pol_bytes),
        "bundle_cbor_hex": hex::encode(bun),
    }))
    .map_err(|e| JsValue::from_str(&e.to_string()))
}

fn to_uint8array(bytes: &[u8]) -> Uint8Array {
    let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    let out = Uint8Array::new_with_length(len);
    out.copy_from(bytes);
    out
}
