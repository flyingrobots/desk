//! Check 5: Disconnected `W_director` cold re-execution and dual-order footprint dependency proof.

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    AttachmentOwner, IngressPayload, ProvenanceStore, TrustedRuntimeHost, WorldlineState,
    WorldlineTick,
};

use crate::award_law::warp_state_root;
use crate::director::{
    DirectorSnapshotV1, OP_DIRECTOR_OBSERVE_AWARD, build_director_genesis_store,
    director_cue_node_id, director_focus_node_id, director_obs_node_id, director_root_node_id,
};
use crate::ids::{U64Str, hex32};
use crate::portable_bundle::PresentationEvidenceBundleV1;
use crate::trusted_host::{
    build_fresh_host_engine, chat_contract_package, director_contract_package,
};

use super::check_award_law::ParentAwardVerified;
use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{
    DirectorDependencyProofV1, VerificationCheckResultV1, VerificationReportV1,
    VerificationVerdict, fail_report,
};

#[expect(
    clippy::too_many_lines,
    reason = "re-executes W_director disconnected from W_chat, checks observed footprints, and runs omission replay"
)]
pub(super) fn run_check_5(
    policy: &TrustedVerificationPolicyV1,
    bundle: &PresentationEvidenceBundleV1,
    restored_host: &TrustedRuntimeHost,
    parent_verified: &ParentAwardVerified,
    report: &mut VerificationReportV1,
) -> Result<(), Box<VerificationReportV1>> {
    let dir_wl = parent_verified.dir_wl;
    let verified_bound_digest_hex = &parent_verified.verified_bound_digest_hex;
    let rederived_award = &parent_verified.rederived_award;
    // =========================================================================
    // CHECK 5: Disconnected `W_director` Cold Reexecution & Dual-Order Dependency Proof
    // =========================================================================
    let (dir_warp_id, d_genesis_store) = match build_director_genesis_store(&bundle.director_config)
    {
        Ok(pair) => pair,
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_genesis",
                "valid",
                "error",
                err.to_string(),
            ));
        }
    };
    let d_root_node = director_root_node_id();
    let Ok(mut dir_reexec_state) = WorldlineState::from_root_store(d_genesis_store, d_root_node)
    else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_worldline_state",
            "valid",
            "error",
            "failed to build W_director genesis WorldlineState",
        ));
    };
    if warp_state_root(dir_reexec_state.initial_state()).ok()
        != Some(policy.expected_director_genesis_root)
    {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_genesis_root",
            hex32(&policy.expected_director_genesis_root),
            "mismatch",
            "trusted W_director genesis root mismatch",
        ));
    }

    let mut dir_reexec_engine = build_fresh_host_engine();
    let _ = dir_reexec_engine.register_contract_package(chat_contract_package());
    if let Err(err) = dir_reexec_engine.register_contract_package(director_contract_package()) {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        ));
    }

    let mut omit_obs_state = dir_reexec_state.clone();
    let mut omit_obs_engine = build_fresh_host_engine();
    let _ = omit_obs_engine.register_contract_package(chat_contract_package());
    let _ = omit_obs_engine.register_contract_package(director_contract_package());

    let dir_len = match restored_host.provenance().len(dir_wl) {
        Ok(n) => n,
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_provenance_len",
                "accessible",
                "error",
                err.to_string(),
            ));
        }
    };

    let cue_id = &policy.expected_cue_id;
    let cue_node = director_cue_node_id(cue_id);
    let obs_node = director_obs_node_id(cue_id);
    let foc_node = director_focus_node_id(cue_id);

    let mut obs_write_tick: Option<u64> = None;
    let mut focus_commit_tick: Option<u64> = None;
    let mut focus_step_read_obs = false;
    let mut focus_step_read_cue = false;
    let mut focus_step_wrote_focus = false;

    let mut dt: u64 = 0;
    while dt < dir_len {
        let entry = match restored_host
            .provenance()
            .entry(dir_wl, WorldlineTick::from_raw(dt))
        {
            Ok(e) => e,
            Err(err) => {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    5,
                    "independent_director_reexecution_and_dependency",
                    "director_provenance_entry",
                    format!("tick {dt}"),
                    "missing",
                    err.to_string(),
                ));
            }
        };
        let (Some(tr), Some(wl_patch)) = (entry.tick_receipt.as_ref(), entry.patch.as_ref()) else {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_receipt_or_patch",
                "present",
                "missing",
                "W_director provenance entry missing receipt or patch",
            ));
        };
        let Some(attribs) = tr.attribution() else {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_attribution",
                "present",
                "None",
                "W_director receipt missing attribution",
            ));
        };

        let mut tick_envs = Vec::with_capacity(attribs.len());
        let mut non_obs_envs = Vec::new();
        for attr in attribs {
            let Some(env) = restored_host
                .runtime()
                .witnessed_submission_envelope(&attr.submission_id)
            else {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    5,
                    "independent_director_reexecution_and_dependency",
                    "director_submission_envelope",
                    hex32(&attr.submission_id),
                    "missing",
                    "W_director witnessed envelope missing",
                ));
            };
            let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            let is_obs = echo_wasm_abi::unpack_intent_v1(intent_bytes)
                .is_ok_and(|(op_id, _)| op_id == OP_DIRECTOR_OBSERVE_AWARD);
            if !is_obs {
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
                return Err(fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    5,
                    "independent_director_reexecution_and_dependency",
                    "director_commit_with_state",
                    "Ok",
                    format!("{err:?}"),
                    format!("W_director reexecution failed at tick {dt}: {err:?}"),
                ));
            }
        };
        if outcome.patch.ops() != wl_patch.ops.as_slice()
            || outcome.patch.digest() != wl_patch.patch_digest
        {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_patch_digest",
                hex32(&wl_patch.patch_digest),
                hex32(&outcome.patch.digest()),
                format!("disconnected W_director reexecution diverged at tick {dt}"),
            ));
        }
        if dir_reexec_state.state_root() != entry.expected.state_root {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_tick_state_root",
                hex32(&entry.expected.state_root),
                hex32(&dir_reexec_state.state_root()),
                format!("disconnected W_director state_root diverged at tick {dt}"),
            ));
        }
        let dir_receipt_matches = outcome.receipt.entries().len() == tr.entries().len()
            && outcome
                .receipt
                .entries()
                .iter()
                .zip(tr.entries().iter())
                .all(|(a, b)| a.rule_id == b.rule_id && a.disposition == b.disposition);
        if !dir_receipt_matches {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_tick_receipt_entries",
                format!("{} matching rule dispositions", tr.entries().len()),
                format!("{} reexecuted entries", outcome.receipt.entries().len()),
                format!("disconnected W_director receipt entries diverged at tick {dt}"),
            ));
        }

        if !non_obs_envs.is_empty() {
            let _ = omit_obs_engine.commit_with_state(&mut omit_obs_state, &non_obs_envs);
        }

        let next_snap = dir_reexec_state
            .warp_state()
            .store(&dir_warp_id)
            .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok());
        let tick_1based = dt.saturating_add(1);

        if prev_snap.as_ref().is_some_and(|p| p.observed.is_none())
            && next_snap.as_ref().is_some_and(|n| n.observed.is_some())
        {
            obs_write_tick = Some(tick_1based);
        }
        if prev_snap.as_ref().is_some_and(|p| p.focus.is_none())
            && next_snap.as_ref().is_some_and(|n| n.focus.is_some())
        {
            focus_commit_tick = Some(tick_1based);
            for ef in dir_reexec_state.last_execution_footprints() {
                for ak in ef.actual().attachments_read() {
                    if let AttachmentOwner::Node(nk) = ak.owner {
                        if nk.local_id == obs_node {
                            focus_step_read_obs = true;
                        }
                        if nk.local_id == cue_node {
                            focus_step_read_cue = true;
                        }
                    }
                }
                for ak in ef.actual().attachments_write() {
                    if let AttachmentOwner::Node(nk) = ak.owner
                        && nk.local_id == foc_node
                    {
                        focus_step_wrote_focus = true;
                    }
                }
            }
        }

        dt = dt.saturating_add(1);
    }

    if dir_reexec_state.state_root() != bundle.director_worldline.tip_state_root {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_worldline.tip_state_root",
            hex32(&bundle.director_worldline.tip_state_root),
            hex32(&dir_reexec_state.state_root()),
            "disconnected W_director tip state_root disagreed with WAL tip",
        ));
    }

    let Some(final_dir_snap) = dir_reexec_state
        .warp_state()
        .store(&dir_warp_id)
        .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok())
    else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "final_director_snapshot",
            "decodable",
            "error",
            "failed to read final W_director snapshot",
        ));
    };
    let Some(final_focus) = final_dir_snap.focus else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director.focus_lease",
            "Some(FocusLeaseV1)",
            "None",
            "W_director never committed FocusLeaseV1",
        ));
    };
    let Some(final_obs) = final_dir_snap.observed else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director.observed_award",
            "Some(ObservedFloorAwardV1)",
            "None",
            "W_director FocusLeaseV1 committed without ObservedFloorAwardV1",
        ));
    };
    report.focused_lease_id = Some(final_focus.lease_id.clone());

    if final_obs.source_posture != "ticketed_receipt"
        || final_obs.bound_envelope_digest_hex != *verified_bound_digest_hex
    {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "observed_award.bound_envelope_digest_hex",
            verified_bound_digest_hex,
            format!(
                "{}:{}",
                final_obs.source_posture, final_obs.bound_envelope_digest_hex
            ),
            "W_director ObservedFloorAwardV1 did not originate from Check 4's parent-verified ticketed envelope",
        ));
    }

    if final_focus.winner_agent_id != rederived_award.winner_agent_id
        || final_focus.lease_id != rederived_award.lease_id
        || final_focus.consumed_observation_id != final_obs.observation_id
        || final_focus.award_observation_digest_hex != *verified_bound_digest_hex
    {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "focus_lease.binding",
            format!(
                "{}:{}",
                rederived_award.winner_agent_id, rederived_award.lease_id
            ),
            format!("{}:{}", final_focus.winner_agent_id, final_focus.lease_id),
            "FocusLeaseV1 did not bind to the verified ObservedFloorAwardV1 and derived winner",
        ));
    }

    let omit_kept_focus_none = omit_obs_state
        .warp_state()
        .store(&dir_warp_id)
        .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok())
        .is_some_and(|s| s.focus.is_none());

    let (Some(obs_t), Some(foc_t)) = (obs_write_tick, focus_commit_tick) else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "dependency_ticks",
            "both observation_write_tick and focus_commit_tick recorded",
            format!("obs={obs_write_tick:?}, focus={focus_commit_tick:?}"),
            "could not establish observation/focus write ticks during W_director reexecution",
        ));
    };

    let (arrival_order, footprint_dep_ok) = if obs_t < foc_t {
        (
            "evidence_before_due_time".to_owned(),
            focus_step_read_obs && focus_step_read_cue && focus_step_wrote_focus,
        )
    } else if obs_t == foc_t {
        (
            "due_time_before_evidence".to_owned(),
            focus_step_read_cue && focus_step_wrote_focus,
        )
    } else {
        ("invalid_focus_before_evidence".to_owned(), false)
    };

    if !footprint_dep_ok || !omit_kept_focus_none {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_execution_dependency",
            "footprint_dep_ok=true && counterfactual_omission_kept_focus_none=true",
            format!(
                "footprint_dep_ok={footprint_dep_ok}, omit_kept_focus_none={omit_kept_focus_none}"
            ),
            "W_director focus rewrite lacked verified read/write dependency on ObservedFloorAward and cue due-time slot",
        ));
    }

    report.independent_reexecution_passed = true;
    report.replay_self_consistent = true;
    report.director_dependency_proof = Some(DirectorDependencyProofV1 {
        prerequisite_arrival_order: arrival_order.clone(),
        observation_write_tick: U64Str(obs_t),
        focus_commit_tick: U64Str(foc_t),
        focus_committing_rule: final_focus.committed_by_rule.clone(),
        observed_footprint_read_write_verified: footprint_dep_ok,
        counterfactual_omission_kept_focus_none: omit_kept_focus_none,
    });
    report.checks.push(VerificationCheckResultV1 {
        ordinal: 5,
        check_id: "independent_director_reexecution_and_dependency".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "disconnected W_director reexecution verified ({arrival_order}, rule={})",
            final_focus.committed_by_rule
        ),
    });
    Ok(())
}
