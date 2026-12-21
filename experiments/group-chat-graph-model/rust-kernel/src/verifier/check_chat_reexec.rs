//! Check 4 (`chat_reexecution`): Independent `W_chat` cold re-execution from trusted genesis
//! with full per-tick comparison trace (`WorldReplayTraceV1`, `INV-19`, `INV-30`).

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    Hash, IngressPayload, ProvenanceStore, TrustedRuntimeHost, WarpId, WorldlineId, WorldlineState,
    WorldlineTick, compute_commit_hash_for_receipt,
};

use crate::bootstrap::bootstrap_room_engine;
use crate::ids::hex32;
use crate::portable_bundle::PresentationEvidenceBundleV1;
use crate::trusted_host::{
    build_fresh_host_engine, chat_contract_package, director_contract_package,
};

use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{
    ReplayTickComparisonRowV1, VerificationReportV1, WorldReplayTraceV1, push_check_pass,
    record_check_issue,
};

const CHECK_4: &str = "chat_reexecution";
const SCHEDULING_BASIS_NOTE: &str = "TickReceipt v4 runtime attribution supplies per-tick witnessed envelopes ordered by runtime GlobalTick admission; standalone Engine::commit_with_state re-executes rule matching, footprints, patches, and state_root, and compute_commit_hash_for_receipt binds actual_state_root + actual_patch_digest + retained attributed receipt.";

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
    reason = "re-executes every W_chat tick dynamically from genesis and records complete ReplayTickComparisonRowV1 trace"
)]
pub(super) fn run_check_4(
    policy: &TrustedVerificationPolicyV1,
    bundle: &PresentationEvidenceBundleV1,
    restored_host: &TrustedRuntimeHost,
    report: &mut VerificationReportV1,
) -> Option<ChatReexecVerified> {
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
            record_check_issue(
                report,
                "FAIL",
                4,
                CHECK_4,
                "chat_bootstrap",
                "canonical W_chat bootstrap",
                "error",
                err.to_string(),
            );
            return None;
        }
    };
    let mut chat_reexec_engine = build_fresh_host_engine();
    if let Err(err) = chat_reexec_engine.register_contract_package(chat_contract_package()) {
        record_check_issue(
            report,
            "FAIL",
            4,
            CHECK_4,
            "chat_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        );
        return None;
    }
    if let Err(err) = chat_reexec_engine.register_contract_package(director_contract_package()) {
        record_check_issue(
            report,
            "FAIL",
            4,
            CHECK_4,
            "director_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        );
        return None;
    }

    let chat_wl = WorldlineId::from_bytes(bundle.chat_worldline.worldline_id);
    let chat_len = match restored_host.provenance().len(chat_wl) {
        Ok(n) => n,
        Err(err) => {
            record_check_issue(
                report,
                "FAIL",
                4,
                CHECK_4,
                "chat_provenance_len",
                "accessible",
                "error",
                err.to_string(),
            );
            return None;
        }
    };
    if chat_len == 0 {
        report.chat_replay_trace = Some(WorldReplayTraceV1 {
            branch_name: bundle.chat_worldline.branch_name.clone(),
            expected_tick_count: 0,
            actual_tick_count: 0,
            discrepancy_count: 0,
            scheduling_basis_note: SCHEDULING_BASIS_NOTE.to_owned(),
            rows: Vec::new(),
        });
        record_check_issue(
            report,
            "FAIL",
            4,
            CHECK_4,
            "chat_provenance_len",
            ">= 1",
            "0",
            "vacuous 0-tick W_chat history cannot satisfy non-vacuous chat_reexecution",
        );
        return None;
    }

    let cap = usize::try_from(chat_len).unwrap_or(0);
    let mut reexec_chat_states: Vec<WorldlineState> = Vec::with_capacity(cap.saturating_add(1));
    reexec_chat_states.push(chat_reexec_state.clone());
    let mut trace_rows: Vec<ReplayTickComparisonRowV1> = Vec::with_capacity(cap);
    let mut discrepancy_count: usize = 0;
    let mut first_mismatch: Option<(String, String, String, String)> = None;
    let mut last_recomputed_commit_hash: Hash = [0u8; 32];

    let mut t: u64 = 0;
    while t < chat_len {
        let tick_raw = WorldlineTick::from_raw(t);
        let entry = match restored_host.provenance().entry(chat_wl, tick_raw) {
            Ok(e) => e,
            Err(err) => {
                record_check_issue(
                    report,
                    "INCOMPLETE",
                    4,
                    CHECK_4,
                    "chat_provenance_entry",
                    format!("tick {t} retained"),
                    "missing",
                    err.to_string(),
                );
                return None;
            }
        };
        let expected_commit_hash =
            match restored_host.provenance().commit_summary(chat_wl, tick_raw) {
                Ok(s) => s.commit.commit_hash,
                Err(err) => {
                    record_check_issue(
                        report,
                        "FAIL",
                        4,
                        CHECK_4,
                        "chat_commit_summary",
                        format!("tick {t} commit_summary"),
                        "missing",
                        err.to_string(),
                    );
                    return None;
                }
            };
        let Some(tr) = entry.tick_receipt.as_ref() else {
            record_check_issue(
                report,
                "FAIL",
                4,
                CHECK_4,
                "chat_tick_receipt",
                "Some(TickReceipt)",
                "None",
                format!("W_chat tick {t} missing TickReceipt"),
            );
            return None;
        };
        let Some(wl_patch) = entry.patch.as_ref() else {
            record_check_issue(
                report,
                "INCOMPLETE",
                4,
                CHECK_4,
                "chat_tick_patch",
                "Some(WorldlineTickPatchV1)",
                "None",
                format!("W_chat tick {t} missing patch"),
            );
            return None;
        };
        let Some(attribs) = tr.attribution() else {
            record_check_issue(
                report,
                "FAIL",
                4,
                CHECK_4,
                "chat_tick_attribution",
                "Some(attribution)",
                "None",
                format!("W_chat tick {t} missing attribution"),
            );
            return None;
        };

        let mut tick_envs = Vec::with_capacity(attribs.len());
        let mut submission_ids_hex = Vec::with_capacity(attribs.len());
        let mut eint_op_ids = Vec::with_capacity(attribs.len());
        for attr in attribs {
            let Some(env) = restored_host
                .runtime()
                .witnessed_submission_envelope(&attr.submission_id)
            else {
                record_check_issue(
                    report,
                    "INCOMPLETE",
                    4,
                    CHECK_4,
                    "witnessed_submission_envelope",
                    hex32(&attr.submission_id),
                    "missing",
                    "attributed W_chat submission envelope unavailable",
                );
                return None;
            };
            submission_ids_hex.push(hex32(&attr.submission_id));
            let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            let op_id = echo_wasm_abi::unpack_intent_v1(intent_bytes).map_or(0, |(op, _)| op);
            eint_op_ids.push(op_id);
            tick_envs.push(env.clone());
        }

        let outcome = match chat_reexec_engine.commit_with_state(&mut chat_reexec_state, &tick_envs)
        {
            Ok(o) => o,
            Err(err) => {
                record_check_issue(
                    report,
                    "FAIL",
                    4,
                    CHECK_4,
                    "chat_commit_with_state",
                    "Ok(CommitOutcome)",
                    format!("{err:?}"),
                    format!("standalone W_chat reexecution failed at tick {t}: {err:?}"),
                );
                return None;
            }
        };

        let actual_root = chat_reexec_state.state_root();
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
                        "chat_patch_digest".to_owned(),
                        hex32(&wl_patch.patch_digest),
                        hex32(&actual_patch_digest),
                        format!(
                            "standalone W_chat reexecution patch diverged at tick {}",
                            t.saturating_add(1)
                        ),
                    ));
                } else if !root_ok {
                    first_mismatch = Some((
                        "chat_tick_state_root".to_owned(),
                        hex32(&entry.expected.state_root),
                        hex32(&actual_root),
                        format!(
                            "standalone W_chat reexecution state_root diverged at tick {}",
                            t.saturating_add(1)
                        ),
                    ));
                } else if !rules_ok {
                    first_mismatch = Some((
                        "chat_tick_receipt_entries".to_owned(),
                        format!("{expected_rule_decisions:?}"),
                        format!("{actual_rule_decisions:?}"),
                        format!(
                            "standalone W_chat rule decisions diverged at tick {}",
                            t.saturating_add(1)
                        ),
                    ));
                } else {
                    first_mismatch = Some((
                        "chat_tick_commit_hash".to_owned(),
                        hex32(&expected_commit_hash),
                        hex32(&recomputed_commit_hash),
                        format!(
                            "standalone W_chat commit_hash diverged at tick {}",
                            t.saturating_add(1)
                        ),
                    ));
                }
            }
        }

        trace_rows.push(ReplayTickComparisonRowV1 {
            worldline_tick: t.saturating_add(1),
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

        reexec_chat_states.push(chat_reexec_state.clone());
        t = t.saturating_add(1);
    }

    report.chat_replay_trace = Some(WorldReplayTraceV1 {
        branch_name: bundle.chat_worldline.branch_name.clone(),
        expected_tick_count: chat_len,
        actual_tick_count: u64::try_from(trace_rows.len()).unwrap_or(0),
        discrepancy_count,
        scheduling_basis_note: SCHEDULING_BASIS_NOTE.to_owned(),
        rows: trace_rows,
    });

    if let Some((field, exp, obs, det)) = first_mismatch {
        record_check_issue(report, "FAIL", 4, CHECK_4, &field, exp, obs, det);
        return None;
    }

    if chat_reexec_state.state_root() != bundle.chat_worldline.tip_state_root {
        record_check_issue(
            report,
            "FAIL",
            4,
            CHECK_4,
            "chat_worldline.tip_state_root",
            hex32(&bundle.chat_worldline.tip_state_root),
            hex32(&chat_reexec_state.state_root()),
            "re-executed W_chat tip state_root disagreed with recovered WAL tip",
        );
        return None;
    }

    push_check_pass(
        report,
        4,
        CHECK_4,
        format!(
            "independently re-executed {chat_len} W_chat ticks from trusted genesis with 100% patch, root, and commit_hash parity"
        ),
    );
    let chat_tip_state_root = chat_reexec_state.state_root();
    Some(ChatReexecVerified {
        chat_wl,
        chat_warp_id,
        participant_ids,
        chat_len,
        reexec_chat_states,
        chat_tip_state_root,
        verified_chat_tip_commit_hash: last_recomputed_commit_hash,
    })
}
