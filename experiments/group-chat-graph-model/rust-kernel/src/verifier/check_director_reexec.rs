//! Check 5 (`director_reexecution`) and Check 8 (`focus_dependency`):
//! - Check 5 compares standalone disconnected `W_director` rule reexecution strictly against
//!   recorded `W_director` WAL provenance & snapshot (NEVER conflated with `W_chat` award truth! `P01`, `P02`, `P03`).
//! - Check 8 proves `FocusLeaseV1` causally depended on BOTH `ObservedFloorAwardV1` and `due_time_ms`
//!   under both arrival orders (`obs_t < foc_t` and `obs_t == foc_t` with direct same-step EINT input validation, `INV-15`).

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    AttachmentOwner, Hash, IngressPayload, ProvenanceStore, TrustedRuntimeHost, WorldlineId,
    WorldlineState, WorldlineTick, compute_commit_hash_for_receipt,
};

use crate::award_law::{BoundFloorAwardEnvelopeV1, warp_state_root};
use crate::director::{
    DirectorObserveAwardVars, DirectorSnapshotV1, FocusLeaseV1, OP_DIRECTOR_OBSERVE_AWARD,
    ObservedFloorAwardV1, build_director_genesis_store, director_cue_node_id,
    director_focus_node_id, director_obs_node_id, director_root_node_id,
};
use crate::ids::{U64Str, hex32};
use crate::portable_bundle::PresentationEvidenceBundleV1;
use crate::protocol::decode_eint_vars;
use crate::trusted_host::{
    build_fresh_host_engine, chat_contract_package, director_contract_package,
};

use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{
    DirectorDependencyProofV1, ReplayTickComparisonRowV1, VerificationReportV1, WorldReplayTraceV1,
    push_check_not_run, push_check_pass, record_check_issue,
};

#[cfg(any(test, feature = "test-fault-harness"))]
use super::verification_report::ReplayComparatorControl;

const CHECK_5: &str = "director_reexecution";
const CHECK_8: &str = "focus_dependency";
const DIRECTOR_SCHEDULING_NOTE: &str = "Disconnected W_director re-executes with zero W_chat store access; TickReceipt v4 runtime attribution supplies witnessed envelopes ordered by GlobalTick admission, and compute_commit_hash_for_receipt binds actual_state_root + actual_patch_digest + retained attributed receipt.";

pub(super) struct DirectorReexecVerified {
    pub(super) dir_len: u64,
    pub(super) dir_tip_state_root: Hash,
    pub(super) verified_dir_tip_commit_hash: Hash,
    pub(super) final_obs: Option<ObservedFloorAwardV1>,
    pub(super) final_focus: Option<FocusLeaseV1>,
    pub(super) check_5_passed: bool,
}

/// Captured step-level evidence for validating `W_director` focus dependency in both arrival orders (`INV-15`).
#[derive(Clone, Debug)]
pub struct DirectorFocusStepEvidence {
    /// 1-based `W_director` tick where `ObservationSlot` became `Some`.
    pub obs_write_tick: Option<u64>,
    /// 1-based `W_director` tick where `FocusSlot` became `Some`.
    pub focus_commit_tick: Option<u64>,
    /// Whether the focus-committing step read `obs_node` attachment.
    pub focus_step_read_obs: bool,
    /// Whether the focus-committing step read `cue_node` attachment.
    pub focus_step_read_cue: bool,
    /// Whether the focus-committing step read a runtime EINT ingress event attachment (`scope`).
    pub focus_step_read_ingress_eint: bool,
    /// Whether the focus-committing step wrote `obs_node` attachment.
    pub focus_step_wrote_obs: bool,
    /// Whether the focus-committing step wrote `foc_node` attachment.
    pub focus_step_wrote_focus: bool,
    /// Raw EINT `OP_DIRECTOR_OBSERVE_AWARD` vars bytes delivered in the focus-committing tick when `obs_t == foc_t`.
    pub same_step_observe_vars_bytes: Option<Vec<u8>>,
    /// Counterfactual omission replay result (`FocusSlot == None` when `observeAward` is omitted).
    pub omit_kept_focus_none: bool,
}

/// Validates `W_director`'s `FocusLeaseV1` execution dependency across both prerequisite arrival orders (`INV-15`, §4).
///
/// # Errors
///
/// Returns `(field, expected, observed, detail)` if any footprint, same-step EINT input, or omission check fails.
pub fn validate_director_focus_dependency(
    final_obs: &ObservedFloorAwardV1,
    final_focus: &FocusLeaseV1,
    ev: &DirectorFocusStepEvidence,
) -> Result<DirectorDependencyProofV1, (&'static str, String, String, String)> {
    let (Some(obs_t), Some(foc_t)) = (ev.obs_write_tick, ev.focus_commit_tick) else {
        return Err((
            "dependency_ticks",
            "both observation_write_tick and focus_commit_tick recorded".to_owned(),
            format!(
                "obs={:?}, focus={:?}",
                ev.obs_write_tick, ev.focus_commit_tick
            ),
            "could not establish observation/focus write ticks during W_director reexecution"
                .to_owned(),
        ));
    };

    if obs_t > foc_t {
        return Err((
            "dependency_ticks",
            "observation_write_tick <= focus_commit_tick".to_owned(),
            format!("obs={obs_t} > focus={foc_t}"),
            "FocusLeaseV1 committed before ObservedFloorAwardV1".to_owned(),
        ));
    }

    let (arrival_order, footprint_ok, same_step_or_stored_ok) = if obs_t < foc_t {
        let fp = ev.focus_step_read_obs && ev.focus_step_read_cue && ev.focus_step_wrote_focus;
        let stored_match = final_focus.consumed_observation_id == final_obs.observation_id
            && final_focus.award_observation_digest_hex == final_obs.bound_envelope_digest_hex
            && final_focus.winner_agent_id == final_obs.winner_agent_id
            && final_focus.lease_id == final_obs.lease_id;
        ("evidence_before_due_time".to_owned(), fp, stored_match)
    } else {
        // `obs_t == foc_t` (`DueTimeFirst`): `cmd/director/observe_award` read EINT ingress + cue,
        // and wrote BOTH `obs_node` and `foc_node` in the same step! Validate direct EINT input match (`INV-15`)!
        let fp = ev.focus_step_read_ingress_eint
            && ev.focus_step_read_cue
            && ev.focus_step_wrote_obs
            && ev.focus_step_wrote_focus;
        let direct_eint_ok = ev
            .same_step_observe_vars_bytes
            .as_deref()
            .and_then(decode_eint_vars::<DirectorObserveAwardVars>)
            .and_then(|vars| {
                BoundFloorAwardEnvelopeV1::from_canonical_cbor(&vars.bound_envelope_cbor).ok()
            })
            .and_then(|bound| {
                let digest_hex = hex32(&bound.canonical_digest().ok()?);
                Some(
                    digest_hex == final_obs.bound_envelope_digest_hex
                        && digest_hex == final_focus.award_observation_digest_hex
                        && bound.award.winner_agent_id == final_obs.winner_agent_id
                        && bound.award.winner_agent_id == final_focus.winner_agent_id
                        && bound.award.lease_id == final_obs.lease_id
                        && bound.award.lease_id == final_focus.lease_id
                        && final_focus.consumed_observation_id == final_obs.observation_id,
                )
            })
            .unwrap_or(false);
        ("due_time_before_evidence".to_owned(), fp, direct_eint_ok)
    };

    if !footprint_ok || !same_step_or_stored_ok || !ev.omit_kept_focus_none {
        return Err((
            "director_execution_dependency",
            "footprint_ok=true && input_binding_ok=true && counterfactual_omission_kept_focus_none=true"
                .to_owned(),
            format!(
                "footprint_ok={footprint_ok}, input_binding_ok={same_step_or_stored_ok}, omit_kept_focus_none={}",
                ev.omit_kept_focus_none
            ),
            "W_director focus rewrite lacked verified footprint, same-step/stored EINT input binding, or omission dependency"
                .to_owned(),
        ));
    }

    Ok(DirectorDependencyProofV1 {
        prerequisite_arrival_order: arrival_order,
        observation_write_tick: U64Str(obs_t),
        focus_commit_tick: U64Str(foc_t),
        focus_committing_rule: final_focus.committed_by_rule.clone(),
        observed_footprint_read_write_verified: footprint_ok,
        same_step_or_stored_input_validated: same_step_or_stored_ok,
        counterfactual_omission_kept_focus_none: ev.omit_kept_focus_none,
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "re-executes W_director disconnected from W_chat, builds full replay comparison trace, and evaluates Check 8 focus dependency"
)]
pub(super) fn run_checks_5_and_8(
    policy: &TrustedVerificationPolicyV1,
    bundle: &PresentationEvidenceBundleV1,
    restored_host: &TrustedRuntimeHost,
    #[cfg(any(test, feature = "test-fault-harness"))] control: &ReplayComparatorControl<'_>,
    report: &mut VerificationReportV1,
) -> Option<DirectorReexecVerified> {
    let dir_wl = WorldlineId::from_bytes(bundle.director_worldline.worldline_id);
    let (dir_warp_id, d_genesis_store) = match build_director_genesis_store(&bundle.director_config)
    {
        Ok(pair) => pair,
        Err(err) => {
            record_check_issue(
                report,
                "FAIL",
                5,
                CHECK_5,
                "director_genesis",
                "valid",
                "error",
                err.to_string(),
            );
            push_check_not_run(
                report,
                8,
                CHECK_8,
                "prerequisite director_reexecution failed at genesis",
            );
            return None;
        }
    };
    let d_root_node = director_root_node_id();
    let Ok(mut dir_reexec_state) = WorldlineState::from_root_store(d_genesis_store, d_root_node)
    else {
        record_check_issue(
            report,
            "FAIL",
            5,
            CHECK_5,
            "director_worldline_state",
            "valid",
            "error",
            "failed to build W_director genesis WorldlineState",
        );
        push_check_not_run(
            report,
            8,
            CHECK_8,
            "prerequisite director_reexecution failed at WorldlineState init",
        );
        return None;
    };
    if warp_state_root(dir_reexec_state.initial_state()).ok()
        != Some(policy.expected_director_genesis_root)
    {
        record_check_issue(
            report,
            "FAIL",
            5,
            CHECK_5,
            "director_genesis_root",
            hex32(&policy.expected_director_genesis_root),
            "mismatch",
            "trusted W_director genesis root mismatch",
        );
        push_check_not_run(
            report,
            8,
            CHECK_8,
            "prerequisite director_reexecution failed at genesis root check",
        );
        return None;
    }

    // Disconnected `W_director` state contains ONLY `dir_warp_id` (ZERO `W_chat` graph store!);
    // register both pinned contract packages on the standalone `Engine` so `rule_pack_id` matches the 2-world host's `WarpTickPatchV1::digest()`.
    let mut dir_reexec_engine = build_fresh_host_engine();
    let _ = dir_reexec_engine.register_contract_package(chat_contract_package());
    if let Err(err) = dir_reexec_engine.register_contract_package(director_contract_package()) {
        record_check_issue(
            report,
            "FAIL",
            5,
            CHECK_5,
            "director_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        );
        push_check_not_run(
            report,
            8,
            CHECK_8,
            "prerequisite director_reexecution failed registering contract",
        );
        return None;
    }

    let mut omit_obs_state = dir_reexec_state.clone();
    let mut omit_obs_engine = build_fresh_host_engine();
    let _ = omit_obs_engine.register_contract_package(chat_contract_package());
    let _ = omit_obs_engine.register_contract_package(director_contract_package());

    let dir_len = match restored_host.provenance().len(dir_wl) {
        Ok(n) => n,
        Err(err) => {
            record_check_issue(
                report,
                "FAIL",
                5,
                CHECK_5,
                "director_provenance_len",
                "accessible",
                "error",
                err.to_string(),
            );
            push_check_not_run(
                report,
                8,
                CHECK_8,
                "prerequisite director_reexecution failed reading provenance length",
            );
            return None;
        }
    };
    if dir_len == 0 {
        report.director_replay_trace = Some(WorldReplayTraceV1 {
            branch_name: bundle.director_worldline.branch_name.clone(),
            expected_tick_count: 0,
            actual_tick_count: 0,
            discrepancy_count: 0,
            scheduling_basis_note: DIRECTOR_SCHEDULING_NOTE.to_owned(),
            rows: Vec::new(),
        });
        record_check_issue(
            report,
            "FAIL",
            5,
            CHECK_5,
            "director_provenance_len",
            ">= 1",
            "0",
            "vacuous 0-tick W_director history cannot satisfy non-vacuous director_reexecution",
        );
        push_check_not_run(
            report,
            8,
            CHECK_8,
            "W_director committed 0 ticks (no FocusLeaseV1 to evaluate)",
        );
        return None;
    }

    let cue_id = &policy.expected_cue_id;
    let root_node = director_root_node_id();
    let cue_node = director_cue_node_id(cue_id);
    let obs_node = director_obs_node_id(cue_id);
    let foc_node = director_focus_node_id(cue_id);

    let mut step_ev = DirectorFocusStepEvidence {
        obs_write_tick: None,
        focus_commit_tick: None,
        focus_step_read_obs: false,
        focus_step_read_cue: false,
        focus_step_read_ingress_eint: false,
        focus_step_wrote_obs: false,
        focus_step_wrote_focus: false,
        same_step_observe_vars_bytes: None,
        omit_kept_focus_none: false,
    };

    let cap = usize::try_from(dir_len).unwrap_or(0);
    let mut trace_rows: Vec<ReplayTickComparisonRowV1> = Vec::with_capacity(cap);
    let mut discrepancy_count: usize = 0;
    let mut first_mismatch: Option<(String, String, String, String)> = None;
    let mut last_recomputed_commit_hash: Hash = [0u8; 32];

    let mut dt: u64 = 0;
    while dt < dir_len {
        let tick_raw = WorldlineTick::from_raw(dt);
        let tick_1based = dt.saturating_add(1);
        let entry = match restored_host.provenance().entry(dir_wl, tick_raw) {
            Ok(e) => e,
            Err(err) => {
                record_check_issue(
                    report,
                    "INCOMPLETE",
                    5,
                    CHECK_5,
                    "director_provenance_entry",
                    format!("tick {dt}"),
                    "missing",
                    err.to_string(),
                );
                push_check_not_run(
                    report,
                    8,
                    CHECK_8,
                    "prerequisite director_reexecution incomplete",
                );
                return None;
            }
        };
        let expected_commit_hash = match restored_host.provenance().commit_summary(dir_wl, tick_raw)
        {
            Ok(s) => s.commit.commit_hash,
            Err(err) => {
                record_check_issue(
                    report,
                    "FAIL",
                    5,
                    CHECK_5,
                    "director_commit_summary",
                    format!("tick {dt} commit_summary"),
                    "missing",
                    err.to_string(),
                );
                push_check_not_run(
                    report,
                    8,
                    CHECK_8,
                    "prerequisite director_reexecution failed",
                );
                return None;
            }
        };
        let (Some(tr), Some(wl_patch)) = (entry.tick_receipt.as_ref(), entry.patch.as_ref()) else {
            record_check_issue(
                report,
                "FAIL",
                5,
                CHECK_5,
                "director_receipt_or_patch",
                "present",
                "missing",
                "W_director provenance entry missing receipt or patch",
            );
            push_check_not_run(
                report,
                8,
                CHECK_8,
                "prerequisite director_reexecution failed",
            );
            return None;
        };
        let Some(attribs) = tr.attribution() else {
            record_check_issue(
                report,
                "FAIL",
                5,
                CHECK_5,
                "director_attribution",
                "present",
                "None",
                "W_director receipt missing attribution",
            );
            push_check_not_run(
                report,
                8,
                CHECK_8,
                "prerequisite director_reexecution failed",
            );
            return None;
        };

        let mut tick_envs = Vec::with_capacity(attribs.len());
        let mut non_obs_envs = Vec::new();
        let mut submission_ids_hex = Vec::with_capacity(attribs.len());
        let mut eint_op_ids = Vec::with_capacity(attribs.len());
        let mut tick_observe_vars_bytes: Option<Vec<u8>> = None;

        for attr in attribs {
            let Some(env) = restored_host
                .runtime()
                .witnessed_submission_envelope(&attr.submission_id)
            else {
                record_check_issue(
                    report,
                    "INCOMPLETE",
                    5,
                    CHECK_5,
                    "director_submission_envelope",
                    hex32(&attr.submission_id),
                    "missing",
                    "W_director witnessed envelope missing",
                );
                push_check_not_run(
                    report,
                    8,
                    CHECK_8,
                    "prerequisite director_reexecution incomplete",
                );
                return None;
            };
            submission_ids_hex.push(hex32(&attr.submission_id));
            let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            let unpacked = echo_wasm_abi::unpack_intent_v1(intent_bytes).ok();
            let op_id = unpacked.map_or(0, |(op, _)| op);
            eint_op_ids.push(op_id);
            if let Some((op, vars_slice)) = unpacked
                && op == OP_DIRECTOR_OBSERVE_AWARD
                && decode_eint_vars::<DirectorObserveAwardVars>(vars_slice)
                    .is_some_and(|v| v.cue_id == *cue_id)
            {
                tick_observe_vars_bytes = Some(vars_slice.to_vec());
            } else {
                non_obs_envs.push(env.clone());
            }
            tick_envs.push(env.clone());
        }

        let prev_snap = dir_reexec_state
            .warp_state()
            .store(&dir_warp_id)
            .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok());

        let outcome = match dir_reexec_engine.commit_with_state(&mut dir_reexec_state, &tick_envs) {
            Ok(o) => o,
            Err(err) => {
                record_check_issue(
                    report,
                    "FAIL",
                    5,
                    CHECK_5,
                    "director_commit_with_state",
                    "Ok",
                    format!("{err:?}"),
                    format!("W_director reexecution failed at tick {dt}: {err:?}"),
                );
                push_check_not_run(
                    report,
                    8,
                    CHECK_8,
                    "prerequisite director_reexecution failed",
                );
                return None;
            }
        };

        #[cfg(any(test, feature = "test-fault-harness"))]
        let actual_root = {
            let mut r = dir_reexec_state.state_root();
            if let Some((target_tick, sub_root, hits)) = control.mutate_director_actual_root_at_tick
                && tick_1based == target_tick
            {
                r = sub_root;
                hits.set(hits.get().saturating_add(1));
            }
            r
        };
        #[cfg(not(any(test, feature = "test-fault-harness")))]
        let actual_root = dir_reexec_state.state_root();

        let actual_patch_digest = outcome.patch.digest();
        let parent_hashes: Vec<Hash> = entry.parents.iter().map(|p| p.commit_hash).collect();
        let recomputed_commit_hash = compute_commit_hash_for_receipt(
            &actual_root,
            &parent_hashes,
            &actual_patch_digest,
            outcome.patch.policy_id(),
            Some(tr),
        );
        last_recomputed_commit_hash = recomputed_commit_hash;

        let expected_rule_decisions: Vec<String> = tr
            .entries()
            .iter()
            .map(|e| format!("{}:{:?}", hex32(&e.rule_id), e.disposition))
            .collect();
        let actual_rule_decisions: Vec<String> = outcome
            .receipt
            .entries()
            .iter()
            .map(|e| format!("{}:{:?}", hex32(&e.rule_id), e.disposition))
            .collect();

        let patch_ok = outcome.patch.ops() == wl_patch.ops.as_slice()
            && actual_patch_digest == wl_patch.patch_digest;
        let root_ok = actual_root == entry.expected.state_root;
        let rules_ok = actual_rule_decisions == expected_rule_decisions;
        let commit_ok = recomputed_commit_hash == expected_commit_hash;
        let row_matched = patch_ok && root_ok && rules_ok && commit_ok;

        if !row_matched {
            discrepancy_count = discrepancy_count.saturating_add(1);
            if first_mismatch.is_none() {
                if !patch_ok {
                    first_mismatch = Some((
                        "director_patch_digest".to_owned(),
                        hex32(&wl_patch.patch_digest),
                        hex32(&actual_patch_digest),
                        format!("disconnected W_director patch diverged at tick {tick_1based}"),
                    ));
                } else if !root_ok {
                    first_mismatch = Some((
                        "director_tick_state_root".to_owned(),
                        hex32(&entry.expected.state_root),
                        hex32(&actual_root),
                        format!(
                            "disconnected W_director state_root diverged at tick {tick_1based}"
                        ),
                    ));
                } else if !rules_ok {
                    first_mismatch = Some((
                        "director_tick_receipt_entries".to_owned(),
                        format!("{expected_rule_decisions:?}"),
                        format!("{actual_rule_decisions:?}"),
                        format!(
                            "disconnected W_director rule decisions diverged at tick {tick_1based}"
                        ),
                    ));
                } else {
                    first_mismatch = Some((
                        "director_tick_commit_hash".to_owned(),
                        hex32(&expected_commit_hash),
                        hex32(&recomputed_commit_hash),
                        format!(
                            "disconnected W_director commit_hash diverged at tick {tick_1based}"
                        ),
                    ));
                }
            }
        }

        trace_rows.push(ReplayTickComparisonRowV1 {
            worldline_tick: tick_1based,
            submission_ids_hex,
            eint_op_ids,
            expected_rule_decisions,
            actual_rule_decisions,
            expected_state_root_hex: hex32(&entry.expected.state_root),
            actual_state_root_hex: hex32(&actual_root),
            expected_attributed_receipt_digest_hex: hex32(&tr.digest()),
            standalone_receipt_digest_hex: hex32(&outcome.receipt.digest()),
            expected_patch_digest_hex: hex32(&wl_patch.patch_digest),
            actual_patch_digest_hex: hex32(&actual_patch_digest),
            expected_commit_hash_hex: hex32(&expected_commit_hash),
            recomputed_commit_hash_hex: hex32(&recomputed_commit_hash),
            matched: row_matched,
        });

        if !non_obs_envs.is_empty() {
            let _ = omit_obs_engine.commit_with_state(&mut omit_obs_state, &non_obs_envs);
        }

        let next_snap = dir_reexec_state
            .warp_state()
            .store(&dir_warp_id)
            .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok());

        if prev_snap.as_ref().is_some_and(|p| p.observed.is_none())
            && next_snap.as_ref().is_some_and(|n| n.observed.is_some())
        {
            step_ev.obs_write_tick = Some(tick_1based);
        }
        if prev_snap.as_ref().is_some_and(|p| p.focus.is_none())
            && next_snap.as_ref().is_some_and(|n| n.focus.is_some())
        {
            step_ev.focus_commit_tick = Some(tick_1based);
            step_ev.same_step_observe_vars_bytes = tick_observe_vars_bytes;
            for ef in dir_reexec_state.last_execution_footprints() {
                for ak in ef.actual().attachments_read() {
                    if let AttachmentOwner::Node(nk) = ak.owner {
                        if nk.local_id == obs_node {
                            step_ev.focus_step_read_obs = true;
                        } else if nk.local_id == cue_node {
                            step_ev.focus_step_read_cue = true;
                        } else if nk.local_id != root_node && nk.local_id != foc_node {
                            step_ev.focus_step_read_ingress_eint = true;
                        }
                    }
                }
                for ak in ef.actual().attachments_write() {
                    if let AttachmentOwner::Node(nk) = ak.owner {
                        if nk.local_id == obs_node {
                            step_ev.focus_step_wrote_obs = true;
                        }
                        if nk.local_id == foc_node {
                            step_ev.focus_step_wrote_focus = true;
                        }
                    }
                }
            }
        }

        dt = dt.saturating_add(1);
    }

    report.director_replay_trace = Some(WorldReplayTraceV1 {
        branch_name: bundle.director_worldline.branch_name.clone(),
        expected_tick_count: dir_len,
        actual_tick_count: u64::try_from(trace_rows.len()).unwrap_or(0),
        discrepancy_count,
        scheduling_basis_note: DIRECTOR_SCHEDULING_NOTE.to_owned(),
        rows: trace_rows,
    });

    let reexec_dir_snap = dir_reexec_state
        .warp_state()
        .store(&dir_warp_id)
        .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok());
    let recovered_dir_snap = restored_host
        .runtime()
        .worldlines()
        .get(&dir_wl)
        .and_then(|f| f.state().warp_state().store(&dir_warp_id))
        .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok());

    if let Some(snap) = &reexec_dir_snap {
        report.reexecuted_director_observed_winner =
            snap.observed.as_ref().map(|o| o.winner_agent_id.clone());
        report.reexecuted_director_focus_winner =
            snap.focus.as_ref().map(|f| f.winner_agent_id.clone());
        report.focused_lease_id = snap.focus.as_ref().map(|f| f.lease_id.clone());
    }

    // Evaluate Check 5 (`director_reexecution`) strictly against recorded `W_director` WAL provenance & state!
    let mut check_5_passed = false;
    if let Some((field, exp, obs, det)) = first_mismatch {
        record_check_issue(report, "FAIL", 5, CHECK_5, &field, exp, obs, det);
    } else if dir_reexec_state.state_root() != bundle.director_worldline.tip_state_root {
        record_check_issue(
            report,
            "FAIL",
            5,
            CHECK_5,
            "director_worldline.tip_state_root",
            hex32(&bundle.director_worldline.tip_state_root),
            hex32(&dir_reexec_state.state_root()),
            "disconnected W_director tip state_root disagreed with WAL tip",
        );
    } else if reexec_dir_snap.is_none() || reexec_dir_snap != recovered_dir_snap {
        record_check_issue(
            report,
            "FAIL",
            5,
            CHECK_5,
            "director_snapshot_parity",
            "re-executed DirectorSnapshotV1 == WAL-recovered DirectorSnapshotV1",
            "mismatch",
            "disconnected W_director final snapshot disagreed with WAL-recovered W_director snapshot",
        );
    } else {
        check_5_passed = true;
        push_check_pass(
            report,
            5,
            CHECK_5,
            format!(
                "disconnected W_director re-executed {dir_len} ticks with 100% patch, root, commit_hash, and snapshot parity"
            ),
        );
    }

    // Evaluate Check 8 (`focus_dependency`) independently!
    step_ev.omit_kept_focus_none = omit_obs_state
        .warp_state()
        .store(&dir_warp_id)
        .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok())
        .is_some_and(|s| s.focus.is_none());

    let (final_obs, final_focus) = match reexec_dir_snap {
        Some(snap) => (snap.observed, snap.focus),
        None => (None, None),
    };

    match (final_obs.as_ref(), final_focus.as_ref()) {
        (Some(obs), Some(foc)) => match validate_director_focus_dependency(obs, foc, &step_ev) {
            Ok(proof) => {
                let summary = format!(
                    "verified focus dependency ({}, rule={}, obs_tick={}, focus_tick={})",
                    proof.prerequisite_arrival_order,
                    proof.focus_committing_rule,
                    proof.observation_write_tick.0,
                    proof.focus_commit_tick.0
                );
                report.director_dependency_proof = Some(proof);
                push_check_pass(report, 8, CHECK_8, summary);
            }
            Err((field, exp, obs_v, det)) => {
                record_check_issue(report, "FAIL", 8, CHECK_8, field, exp, obs_v, det);
            }
        },
        (None, Some(_)) => {
            record_check_issue(
                report,
                "FAIL",
                8,
                CHECK_8,
                "director.observed_award",
                "Some(ObservedFloorAwardV1)",
                "None",
                "W_director committed FocusLeaseV1 without ObservedFloorAwardV1",
            );
        }
        _ => {
            push_check_not_run(
                report,
                8,
                CHECK_8,
                "W_director did not commit FocusLeaseV1 (no committed focus decision to evaluate)",
            );
        }
    }

    let dir_tip_state_root = dir_reexec_state.state_root();
    Some(DirectorReexecVerified {
        dir_len,
        dir_tip_state_root,
        verified_dir_tip_commit_hash: last_recomputed_commit_hash,
        final_obs,
        final_focus,
        check_5_passed,
    })
}
