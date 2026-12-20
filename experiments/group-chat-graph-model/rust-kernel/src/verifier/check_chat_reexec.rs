//! Check 3: Independent `W_chat` cold re-execution from trusted genesis.

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    Hash, ProvenanceStore, TrustedRuntimeHost, WarpId, WorldlineId, WorldlineState, WorldlineTick,
};

use crate::bootstrap::bootstrap_room_engine;
use crate::ids::hex32;
use crate::portable_bundle::PresentationEvidenceBundleV1;
use crate::trusted_host::{
    build_fresh_host_engine, chat_contract_package, director_contract_package,
};

use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{
    VerificationCheckResultV1, VerificationReportV1, VerificationVerdict, fail_report,
};

pub(super) struct ChatReexecVerified {
    pub(super) chat_wl: WorldlineId,
    pub(super) chat_warp_id: WarpId,
    pub(super) participant_ids: Vec<String>,
    pub(super) chat_len: u64,
    pub(super) reexec_chat_states: Vec<WorldlineState>,
    pub(super) chat_tip_state_root: Hash,
    pub(super) verified_chat_tip_commit_hash: Hash,
}

#[expect(
    clippy::too_many_lines,
    reason = "re-executes every W_chat tick from genesis and verifies patch, receipt, and root parity"
)]
pub(super) fn run_check_3(
    policy: &TrustedVerificationPolicyV1,
    bundle: &PresentationEvidenceBundleV1,
    restored_host: &TrustedRuntimeHost,
    report: &mut VerificationReportV1,
) -> Result<ChatReexecVerified, Box<VerificationReportV1>> {
    // =========================================================================
    // CHECK 3: Independent `W_chat` Cold Reexecution From Trusted Genesis
    // =========================================================================
    let mut sorted_seeds = bundle.participant_seeds.clone();
    sorted_seeds.sort_by_key(|p| p.seat);
    let participant_ids: Vec<String> = sorted_seeds
        .iter()
        .map(|p| p.participant_id.clone())
        .collect();

    let (chat_warp_id, _, mut chat_reexec_state, _) = match bootstrap_room_engine(
        &policy.expected_room_id,
        &bundle.room_title,
        &sorted_seeds,
        &bundle.floor_policy,
    ) {
        Ok(t) => t,
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_bootstrap",
                "canonical W_chat bootstrap",
                "error",
                err.to_string(),
            ));
        }
    };
    let mut chat_reexec_engine = build_fresh_host_engine();
    if let Err(err) = chat_reexec_engine.register_contract_package(chat_contract_package()) {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            3,
            "independent_chat_cold_reexecution",
            "chat_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        ));
    }
    if let Err(err) = chat_reexec_engine.register_contract_package(director_contract_package()) {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            3,
            "independent_chat_cold_reexecution",
            "director_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        ));
    }

    let chat_wl = WorldlineId::from_bytes(bundle.chat_worldline.worldline_id);
    let chat_len = match restored_host.provenance().len(chat_wl) {
        Ok(n) => n,
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_provenance_len",
                "accessible",
                "error",
                err.to_string(),
            ));
        }
    };

    let mut reexec_chat_states: Vec<WorldlineState> =
        Vec::with_capacity(usize::try_from(chat_len).unwrap_or(0).saturating_add(1));
    reexec_chat_states.push(chat_reexec_state.clone());

    let mut t: u64 = 0;
    while t < chat_len {
        let entry = match restored_host
            .provenance()
            .entry(chat_wl, WorldlineTick::from_raw(t))
        {
            Ok(e) => e,
            Err(err) => {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    3,
                    "independent_chat_cold_reexecution",
                    "chat_provenance_entry",
                    format!("tick {t} retained"),
                    "missing",
                    err.to_string(),
                ));
            }
        };
        let Some(tr) = entry.tick_receipt.as_ref() else {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_receipt",
                "Some(TickReceipt)",
                "None",
                format!("W_chat tick {t} missing TickReceipt"),
            ));
        };
        let Some(wl_patch) = entry.patch.as_ref() else {
            return Err(fail_report(
                report,
                VerificationVerdict::Incomplete,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_patch",
                "Some(WorldlineTickPatchV1)",
                "None",
                format!("W_chat tick {t} missing patch"),
            ));
        };
        let Some(attribs) = tr.attribution() else {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_attribution",
                "Some(attribution)",
                "None",
                format!("W_chat tick {t} missing attribution"),
            ));
        };

        let mut tick_envs = Vec::with_capacity(attribs.len());
        for attr in attribs {
            let Some(env) = restored_host
                .runtime()
                .witnessed_submission_envelope(&attr.submission_id)
            else {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    3,
                    "independent_chat_cold_reexecution",
                    "witnessed_submission_envelope",
                    hex32(&attr.submission_id),
                    "missing",
                    "attributed submission envelope unavailable",
                ));
            };
            tick_envs.push(env.clone());
        }

        let outcome = match chat_reexec_engine.commit_with_state(&mut chat_reexec_state, &tick_envs)
        {
            Ok(o) => o,
            Err(err) => {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    3,
                    "independent_chat_cold_reexecution",
                    "chat_commit_with_state",
                    "Ok(CommitOutcome)",
                    format!("{err:?}"),
                    format!("standalone W_chat reexecution failed at tick {t}: {err:?}"),
                ));
            }
        };
        if outcome.patch.ops() != wl_patch.ops.as_slice()
            || outcome.patch.digest() != wl_patch.patch_digest
        {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_patch_digest",
                hex32(&wl_patch.patch_digest),
                hex32(&outcome.patch.digest()),
                format!("standalone W_chat reexecution diverged from WAL patch at tick {t}"),
            ));
        }
        if chat_reexec_state.state_root() != entry.expected.state_root {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_state_root",
                hex32(&entry.expected.state_root),
                hex32(&chat_reexec_state.state_root()),
                format!("standalone W_chat reexecution state_root diverged from WAL at tick {t}"),
            ));
        }
        let receipt_matches = outcome.receipt.entries().len() == tr.entries().len()
            && outcome
                .receipt
                .entries()
                .iter()
                .zip(tr.entries().iter())
                .all(|(a, b)| a.rule_id == b.rule_id && a.disposition == b.disposition);
        if !receipt_matches {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_receipt_entries",
                format!("{} matching rule dispositions", tr.entries().len()),
                format!("{} reexecuted entries", outcome.receipt.entries().len()),
                format!("standalone W_chat reexecution receipt entries diverged at tick {t}"),
            ));
        }
        reexec_chat_states.push(chat_reexec_state.clone());
        t = t.saturating_add(1);
    }

    let verified_chat_tip_commit_hash = if chat_len == 0 {
        [0u8; 32]
    } else {
        match restored_host
            .provenance()
            .commit_summary(chat_wl, WorldlineTick::from_raw(chat_len.saturating_sub(1)))
        {
            Ok(summary) => summary.commit.commit_hash,
            Err(err) => {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    3,
                    "independent_chat_cold_reexecution",
                    "chat_tip_commit_summary",
                    "retained commit_summary",
                    "missing",
                    err.to_string(),
                ));
            }
        }
    };

    if chat_reexec_state.state_root() != bundle.chat_worldline.tip_state_root {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            3,
            "independent_chat_cold_reexecution",
            "chat_worldline.tip_state_root",
            hex32(&bundle.chat_worldline.tip_state_root),
            hex32(&chat_reexec_state.state_root()),
            "re-executed W_chat tip state_root disagreed with recovered WAL tip",
        ));
    }

    report.checks.push(VerificationCheckResultV1 {
        ordinal: 3,
        check_id: "independent_chat_cold_reexecution".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "independently re-executed {chat_len} W_chat ticks from trusted genesis with 100% patch and root parity"
        ),
    });
    let chat_tip_state_root = chat_reexec_state.state_root();
    Ok(ChatReexecVerified {
        chat_wl,
        chat_warp_id,
        participant_ids,
        chat_len,
        reexec_chat_states,
        chat_tip_state_root,
        verified_chat_tip_commit_hash,
    })
}
