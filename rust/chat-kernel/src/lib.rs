//! Desk's Echo group-chat graph kernel (`desk-chat-kernel`, promoted from `experiments/group-chat-graph-model/`).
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
/// Application EINT and `ObservationArtifact` CBOR/JSON wire helpers (`demo-kernel`).
#[cfg(feature = "demo-kernel")]
mod wasm_abi_codec;

use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;

#[cfg(feature = "demo-kernel")]
pub use self::wasm_abi_codec::*;
#[cfg(feature = "demo-kernel")]
use crate::kernel::GroupChatKernel;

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
/// (`Uint8Array`) in either prerequisite arrival order (`"evidence-first"`:
/// `observeAward -> advanceTime`; `"time-first"`: `advanceTime -> observeAward`).
///
/// # Errors
///
/// Returns a JS string error if `arrival_order` is unknown or canonical CBOR encoding fails.
#[cfg(feature = "demo-kernel")]
#[wasm_bindgen]
pub fn export_honest_bundle_with_arrival_order_cbor(
    session_id: &str,
    arrival_order: &str,
) -> Result<Uint8Array, JsValue> {
    let order = match arrival_order {
        "evidence-first" => verifier::PrerequisiteOrder::EvidenceFirst,
        "time-first" => verifier::PrerequisiteOrder::DueTimeFirst,
        other => {
            return Err(JsValue::from_str(&format!(
                "invalid arrival_order '{other}' (expected 'evidence-first' or 'time-first')"
            )));
        }
    };
    let bytes = verifier::build_honest_bundle_with_arrival_order(session_id, order)
        .map_err(|e| JsValue::from_str(&e))?;
    Ok(to_uint8array(&bytes))
}

/// Runs all 9 non-suppressing Gate A.1 verification checks inside a clean isolated WASM instance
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

/// Independent rule-execution counter (`INV-27`) exposed to clean browser WASM verification so
/// `verify-browser.mjs` can assert zero rewrite-rule matcher or executor calls during
/// `recover_presentation_bundle_cbor` without trusting self-reported booleans.
#[wasm_bindgen]
#[must_use]
pub fn observed_rule_invocation_total_wasm() -> u32 {
    let (m, e) = rules::current_thread_rule_invocation_counts();
    u32::try_from(m.saturating_add(e)).unwrap_or(u32::MAX)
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

pub(crate) fn to_uint8array(bytes: &[u8]) -> Uint8Array {
    let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    let out = Uint8Array::new_with_length(len);
    out.copy_from(bytes);
    out
}
