//! Check 6 (`exact_parent_resolution`): Paginated `W_director` receipt scan across all cursor pages,
//! unapplied decoy skip (`P06`), ticketed `CausalTickReceiptRef` binding, and exact parent resolution
//! in `W_chat`'s paginated `causal_receipt_history`.

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    AttachmentOwner, CausalTickReceiptRef, IngressPayload, ProvenanceStore, TickReceiptDisposition,
    TrustedRuntimeHost, WarpOp, WorldlineId, WorldlineTick,
};

use crate::award_law::{BoundFloorAwardEnvelopeV1, DIRECTOR_REQUEST_BINDING_SCHEMA_V1};
use crate::director::{DirectorObserveAwardVars, OP_DIRECTOR_OBSERVE_AWARD, director_obs_node_id};
use crate::ids::hex32;
use crate::portable_bundle::{
    MAX_BUNDLE_WAL_COMMITS, PresentationEvidenceBundleV1, collect_all_causal_receipt_entries,
};
use crate::protocol::decode_eint_vars;
use crate::rules::rule_id_for_name;
use crate::trusted_host::CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD;

use super::check_director_reexec::DirectorReexecVerified;
use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{VerificationReportV1, push_check_pass, record_check_issue};

const CHECK_6: &str = "exact_parent_resolution";

pub(super) struct ResolvedParentObservation {
    pub(super) parent_ref: CausalTickReceiptRef,
    pub(super) claimed_bound: BoundFloorAwardEnvelopeV1,
}

/// Selects the unique state-mutating applied `observeAward` candidate (`P06`), rejecting `0` or `> 1` applied candidates.
///
/// # Errors
///
/// Returns `(field, expected, observed, detail)` when zero or multiple applied candidates exist.
pub fn select_unique_applied_observation<T>(
    applied_candidates: Vec<T>,
    total_observe_submissions: usize,
) -> Result<T, (&'static str, String, String, String)> {
    let count = applied_candidates.len();
    if count == 0 {
        if total_observe_submissions > 0 {
            return Err((
                "director.observe_award_applied",
                "1 applied state-mutating observeAward submission".to_owned(),
                format!("0 applied (out of {total_observe_submissions} unapplied submissions)"),
                "observeAward submissions were recorded, but none applied a state-mutating director observation rewrite"
                    .to_owned(),
            ));
        }
        return Err((
            "director.observe_award_entry",
            "1 applied observeAward submission".to_owned(),
            "0".to_owned(),
            "W_director committed no observeAward submission (observation dropped or omitted)"
                .to_owned(),
        ));
    }
    if count > 1 {
        return Err((
            "director.observe_award_entry.applied_count",
            "1".to_owned(),
            count.to_string(),
            format!(
                "W_director committed {count} state-mutating applied observeAward observations (ambiguous applied observation candidates forbidden)"
            ),
        ));
    }
    applied_candidates.into_iter().next().ok_or_else(|| {
        (
            "director.observe_award_entry",
            "1".to_owned(),
            "0".to_owned(),
            "missing applied observeAward entry".to_owned(),
        )
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "scans all paginated director entries, skips unapplied decoys, validates ticketed binding, and resolves parent in W_chat"
)]
pub(super) fn run_check_6(
    policy: &TrustedVerificationPolicyV1,
    bundle: &PresentationEvidenceBundleV1,
    restored_host: &mut TrustedRuntimeHost,
    director_verified: Option<&DirectorReexecVerified>,
    page_size_override: Option<usize>,
    report: &mut VerificationReportV1,
) -> Option<ResolvedParentObservation> {
    let page_size = page_size_override.unwrap_or(32).max(1);
    let chat_wl = WorldlineId::from_bytes(bundle.chat_worldline.worldline_id);
    let dir_wl = WorldlineId::from_bytes(bundle.director_worldline.worldline_id);
    let dir_tip_tick = WorldlineTick::from_raw(bundle.director_worldline.tip_frontier_tick);
    let dir_entries = match collect_all_causal_receipt_entries(
        restored_host,
        dir_wl,
        dir_tip_tick,
        page_size,
        MAX_BUNDLE_WAL_COMMITS,
    ) {
        Ok(entries) => entries,
        Err(msg) => {
            let status = if msg.contains("completeness not Established") {
                "INCOMPLETE"
            } else {
                "FAIL"
            };
            record_check_issue(
                report,
                status,
                6,
                CHECK_6,
                "director.causal_receipt_history",
                "Established",
                "pagination_or_completeness_error",
                msg,
            );
            return None;
        }
    };

    let obs_rule_a = rule_id_for_name("cmd/director/observe_award");
    let obs_rule_b = rule_id_for_name(CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD);
    let obs_node = director_obs_node_id(&policy.expected_cue_id);

    // Scan ALL `W_director` entries across all cursor pages (`R-1`, `R-7`, `P06`)!
    // Unapplied or no-op decoy submissions (which only emit runtime ingress cleanup ops, never writing `obs_node`)
    // do NOT mask a single valid applied `ObservationSlot` write (`P06`).
    let mut total_observe_submissions: usize = 0;
    let mut applied_matches: Vec<(
        warp_core::CausalReceiptHistoryEntry,
        Option<DirectorObserveAwardVars>,
    )> = Vec::new();

    for entry in &dir_entries {
        if let Some(env) = restored_host
            .runtime()
            .witnessed_submission_envelope(&entry.submission_id)
        {
            let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            if let Ok((op_id, vars_bytes)) = echo_wasm_abi::unpack_intent_v1(intent_bytes)
                && op_id == OP_DIRECTOR_OBSERVE_AWARD
            {
                total_observe_submissions = total_observe_submissions.saturating_add(1);
                let decoded_vars = decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes);
                let targets_expected_cue = decoded_vars
                    .as_ref()
                    .is_some_and(|v| v.cue_id == policy.expected_cue_id);
                let applied_with_obs_write = targets_expected_cue
                    && entry
                        .receipt_ref
                        .worldline_tick_after
                        .checked_sub(1)
                        .and_then(|prov_tick| restored_host.provenance().entry(dir_wl, prov_tick).ok())
                        .is_some_and(|e| {
                            let applied = e.tick_receipt.as_ref().is_some_and(|tr| {
                                tr.entries().iter().any(|re| {
                                    re.disposition == TickReceiptDisposition::Applied
                                        && (re.rule_id == obs_rule_a || re.rule_id == obs_rule_b)
                                })
                            });
                            let wrote_obs_slot = e.patch.as_ref().is_some_and(|p| {
                                p.ops.iter().any(|op| {
                                    matches!(
                                        op,
                                        WarpOp::SetAttachment { key, value: Some(_) }
                                            if matches!(key.owner, AttachmentOwner::Node(nk) if nk.local_id == obs_node)
                                    )
                                })
                            });
                            applied && wrote_obs_slot
                        });
                if applied_with_obs_write {
                    applied_matches.push((entry.clone(), decoded_vars));
                }
            }
        }
    }

    let (observe_entry, observe_envelope_opt) =
        match select_unique_applied_observation(applied_matches, total_observe_submissions) {
            Ok(pair) => pair,
            Err((field, exp, obs, det)) => {
                record_check_issue(report, "FAIL", 6, CHECK_6, field, exp, obs, det);
                return None;
            }
        };

    let Some(observe_vars) = observe_envelope_opt else {
        record_check_issue(
            report,
            "FAIL",
            6,
            CHECK_6,
            "director.observe_award_vars",
            "valid DirectorObserveAwardVars",
            "malformed",
            "failed to decode DirectorObserveAwardVars from applied witnessed envelope",
        );
        return None;
    };

    if observe_entry.causal_parent_receipts.len() != 1 {
        record_check_issue(
            report,
            "FAIL",
            6,
            CHECK_6,
            "director.causal_parent_receipts.len",
            "1",
            observe_entry.causal_parent_receipts.len().to_string(),
            "applied observeAward must carry exactly 1 native IngressCausalParent::TickReceipt",
        );
        return None;
    }
    let parent_ref = observe_entry.causal_parent_receipts[0];
    if parent_ref.worldline_id != chat_wl {
        record_check_issue(
            report,
            "FAIL",
            6,
            CHECK_6,
            "parent_ref.worldline_id",
            hex32(chat_wl.as_bytes()),
            hex32(parent_ref.worldline_id.as_bytes()),
            "cited CausalTickReceiptRef parent does not target W_chat",
        );
        return None;
    }

    let claimed_bound =
        match BoundFloorAwardEnvelopeV1::from_canonical_cbor(&observe_vars.bound_envelope_cbor) {
            Ok(b) => b,
            Err(err) => {
                record_check_issue(
                    report,
                    "FAIL",
                    6,
                    CHECK_6,
                    "bound_envelope_cbor",
                    "canonical BoundFloorAwardEnvelopeV1",
                    format!("{err:?}"),
                    err.to_string(),
                );
                return None;
            }
        };
    report.claimed_winner_agent_id = Some(claimed_bound.award.winner_agent_id.clone());

    if claimed_bound.award.source_ref.ticketed_receipt_ref() != Some(parent_ref) {
        record_check_issue(
            report,
            "FAIL",
            6,
            CHECK_6,
            "award.source_ref",
            hex::encode(parent_ref.to_canonical_bytes()),
            format!(
                "{:?}",
                claimed_bound.award.source_ref.ticketed_receipt_ref()
            ),
            "BoundFloorAwardEnvelopeV1 source_ref disagreed with native CausalTickReceiptRef parent",
        );
        return None;
    }

    if claimed_bound.binding.schema_version != DIRECTOR_REQUEST_BINDING_SCHEMA_V1
        || claimed_bound.binding.show_revision != policy.expected_show_revision
        || claimed_bound.binding.session_id != bundle.director_config.session_id
        || claimed_bound.binding.director_branch != policy.expected_director_branch
        || claimed_bound.binding.cue_id != policy.expected_cue_id
        || claimed_bound.binding.subject_branch != policy.expected_subject_branch
        || claimed_bound.binding.expected_subject_genesis_root != policy.expected_chat_genesis_root
        || claimed_bound.binding.selector != policy.selector
    {
        record_check_issue(
            report,
            "FAIL",
            6,
            CHECK_6,
            "bound_envelope.binding",
            "matches TrustedVerificationPolicyV1",
            format!("{:?}", claimed_bound.binding),
            "BoundFloorAwardEnvelopeV1 request binding disagreed with TrustedVerificationPolicyV1",
        );
        return None;
    }

    let verified_bound_digest_hex = match claimed_bound.canonical_digest() {
        Ok(d) => hex32(&d),
        Err(err) => {
            record_check_issue(
                report,
                "FAIL",
                6,
                CHECK_6,
                "bound_envelope.canonical_digest",
                "canonical BoundFloorAwardEnvelopeV1 digest",
                format!("{err:?}"),
                err.to_string(),
            );
            return None;
        }
    };

    // Verify that `W_director`'s committed `ObservedFloorAwardV1` (and `FocusLeaseV1` when present)
    // bound to this exact parent-citing ticketed envelope!
    if let Some(dir_v) = director_verified {
        let Some(final_obs) = dir_v.final_obs.as_ref() else {
            record_check_issue(
                report,
                "FAIL",
                6,
                CHECK_6,
                "director.observed_award",
                "Some(ObservedFloorAwardV1)",
                "None",
                "applied observeAward entry did not produce ObservedFloorAwardV1 in W_director",
            );
            return None;
        };
        if final_obs.source_posture != "ticketed_receipt"
            || final_obs.bound_envelope_digest_hex != verified_bound_digest_hex
        {
            record_check_issue(
                report,
                "FAIL",
                6,
                CHECK_6,
                "observed_award.bound_envelope_digest_hex",
                &verified_bound_digest_hex,
                format!(
                    "{}:{}",
                    final_obs.source_posture, final_obs.bound_envelope_digest_hex
                ),
                "W_director ObservedFloorAwardV1 did not originate from the parent-citing ticketed envelope",
            );
            return None;
        }
        if let Some(final_focus) = dir_v.final_focus.as_ref()
            && (final_focus.consumed_observation_id != final_obs.observation_id
                || final_focus.award_observation_digest_hex != verified_bound_digest_hex)
        {
            record_check_issue(
                report,
                "FAIL",
                6,
                CHECK_6,
                "focus_lease.award_observation_digest_hex",
                &verified_bound_digest_hex,
                &final_focus.award_observation_digest_hex,
                "W_director FocusLeaseV1 did not bind to the parent-citing ObservedFloorAwardV1",
            );
            return None;
        }
    }

    // Resolve `parent_ref` directly inside `W_chat`'s paginated `causal_receipt_history`!
    let chat_tip_tick = WorldlineTick::from_raw(bundle.chat_worldline.tip_frontier_tick);
    let chat_entries = match collect_all_causal_receipt_entries(
        restored_host,
        chat_wl,
        chat_tip_tick,
        page_size,
        MAX_BUNDLE_WAL_COMMITS,
    ) {
        Ok(entries) => entries,
        Err(msg) => {
            let status = if msg.contains("completeness not Established") {
                "INCOMPLETE"
            } else {
                "FAIL"
            };
            record_check_issue(
                report,
                status,
                6,
                CHECK_6,
                "chat.causal_receipt_history",
                "Established",
                "pagination_or_completeness_error",
                msg,
            );
            return None;
        }
    };
    if !chat_entries.iter().any(|e| e.receipt_ref == parent_ref) {
        record_check_issue(
            report,
            "FAIL",
            6,
            CHECK_6,
            "parent_ref.chat_receipt_resolution",
            hex::encode(parent_ref.to_canonical_bytes()),
            "missing_in_chat_causal_receipt_history",
            "cited 176-byte CausalTickReceiptRef was not found in W_chat causal_receipt_history",
        );
        return None;
    }

    push_check_pass(
        report,
        6,
        CHECK_6,
        format!(
            "resolved unique applied observeAward -> 176-byte CausalTickReceiptRef at W_chat tick {} (page_size={page_size})",
            parent_ref.worldline_tick_after.as_u64()
        ),
    );
    Some(ResolvedParentObservation {
        parent_ref,
        claimed_bound,
    })
}
