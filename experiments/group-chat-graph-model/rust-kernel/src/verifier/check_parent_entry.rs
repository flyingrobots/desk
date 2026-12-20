//! Check 4a: Paginated `W_director` receipt scan, decoy rejection, and `CausalTickReceiptRef` parent resolution.

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    CausalTickReceiptRef, IngressPayload, ProvenanceStore, TickReceiptDisposition,
    TrustedRuntimeHost, WorldlineId, WorldlineTick,
};

use crate::award_law::{BoundFloorAwardEnvelopeV1, DIRECTOR_REQUEST_BINDING_SCHEMA_V1};
use crate::director::{DirectorObserveAwardVars, OP_DIRECTOR_OBSERVE_AWARD};
use crate::ids::hex32;
use crate::portable_bundle::{
    MAX_BUNDLE_WAL_COMMITS, PresentationEvidenceBundleV1, collect_all_causal_receipt_entries,
};
use crate::protocol::decode_eint_vars;
use crate::rules::rule_id_for_name;
use crate::trusted_host::CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD;

use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{VerificationReportV1, VerificationVerdict, fail_report};

pub(super) struct ResolvedParentObservation {
    pub(super) dir_wl: WorldlineId,
    pub(super) parent_ref: CausalTickReceiptRef,
    pub(super) claimed_bound: BoundFloorAwardEnvelopeV1,
    pub(super) verified_bound_digest_hex: String,
}

#[expect(
    clippy::too_many_lines,
    reason = "scans all paginated director entries, rejects decoys and ApplicationWitnessed forgeries, and resolves parent"
)]
pub(super) fn resolve_director_parent_entry(
    policy: &TrustedVerificationPolicyV1,
    bundle: &PresentationEvidenceBundleV1,
    restored_host: &mut TrustedRuntimeHost,
    chat_wl: WorldlineId,
    report: &mut VerificationReportV1,
) -> Result<ResolvedParentObservation, Box<VerificationReportV1>> {
    // =========================================================================
    // CHECK 4: Cross-Worldline `CausalTickReceiptRef` Parent & `derive_floor_award` Law
    // =========================================================================
    let dir_wl = WorldlineId::from_bytes(bundle.director_worldline.worldline_id);
    let dir_tip_tick = WorldlineTick::from_raw(bundle.director_worldline.tip_frontier_tick);
    let dir_entries = match collect_all_causal_receipt_entries(
        restored_host,
        dir_wl,
        dir_tip_tick,
        32,
        MAX_BUNDLE_WAL_COMMITS,
    ) {
        Ok(entries) => entries,
        Err(msg) => {
            let verdict = if msg.contains("completeness not Established") {
                VerificationVerdict::Incomplete
            } else {
                VerificationVerdict::Rejected
            };
            return Err(fail_report(
                report,
                verdict,
                4,
                "cross_worldline_parent_and_award_law",
                "director.causal_receipt_history",
                "Established",
                "pagination_or_completeness_error",
                msg,
            ));
        }
    };

    // Scan ALL `W_director` entries across all cursor pages (`R-1`, `R-7`): NO first-match `break`!
    let mut observe_matches: Vec<(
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
                observe_matches.push((
                    entry.clone(),
                    decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes),
                ));
            }
        }
    }

    if observe_matches.is_empty() {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_entry",
            "exactly 1 observeAward submission",
            "0",
            "W_director committed no observeAward submission (observation dropped or omitted)",
        ));
    }
    let mut observe_iter = observe_matches.into_iter();
    let Some((observe_entry, observe_envelope_opt)) = observe_iter.next() else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_entry",
            "exactly 1 observeAward submission",
            "0",
            "W_director committed no observeAward submission (observation dropped or omitted)",
        ));
    };
    if observe_iter.next().is_some() {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_entry.count",
            "1",
            "multiple",
            "W_director committed multiple observeAward submissions (decoy or conflicting observations forbidden)",
        ));
    }
    let Some(observe_vars) = observe_envelope_opt else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_vars",
            "valid DirectorObserveAwardVars",
            "malformed",
            "failed to decode DirectorObserveAwardVars from witnessed envelope",
        ));
    };

    // Ensure the single `observeAward` entry actually applied `cmd/director/observe_award` and mutated state (blocks no-op decoys!)
    let obs_prov_tick = match observe_entry
        .receipt_ref
        .worldline_tick_after
        .checked_sub(1)
    {
        Some(t) => t,
        None => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                4,
                "cross_worldline_parent_and_award_law",
                "director.observe_award_tick",
                ">= 1",
                "0",
                "observeAward worldline_tick_after cannot be 0",
            ));
        }
    };
    let obs_rule_a = rule_id_for_name("cmd/director/observe_award");
    let obs_rule_b = rule_id_for_name(CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD);
    let obs_applied_with_writes = restored_host
        .provenance()
        .entry(dir_wl, obs_prov_tick)
        .ok()
        .is_some_and(|e| {
            let applied = e.tick_receipt.as_ref().is_some_and(|tr| {
                tr.entries().iter().any(|re| {
                    re.disposition == TickReceiptDisposition::Applied
                        && (re.rule_id == obs_rule_a || re.rule_id == obs_rule_b)
                })
            });
            let mutated = e.patch.as_ref().is_some_and(|p| !p.ops.is_empty());
            applied && mutated
        });
    if !obs_applied_with_writes {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_applied",
            "applied with non-empty patch",
            "noop_or_unapplied",
            "observeAward submission did not apply a state-mutating director observation rewrite",
        ));
    }
    if observe_entry.causal_parent_receipts.len() != 1 {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.causal_parent_receipts.len",
            "1",
            observe_entry.causal_parent_receipts.len().to_string(),
            "observeAward must carry exactly 1 native IngressCausalParent::TickReceipt",
        ));
    }
    let parent_ref = observe_entry.causal_parent_receipts[0];
    if parent_ref.worldline_id != chat_wl {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "parent_ref.worldline_id",
            hex32(chat_wl.as_bytes()),
            hex32(parent_ref.worldline_id.as_bytes()),
            "cited CausalTickReceiptRef parent does not target W_chat",
        ));
    }

    let claimed_bound =
        match BoundFloorAwardEnvelopeV1::from_canonical_cbor(&observe_vars.bound_envelope_cbor) {
            Ok(b) => b,
            Err(err) => {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    4,
                    "cross_worldline_parent_and_award_law",
                    "bound_envelope_cbor",
                    "canonical BoundFloorAwardEnvelopeV1",
                    format!("{err:?}"),
                    err.to_string(),
                ));
            }
        };
    report.claimed_winner_agent_id = Some(claimed_bound.award.winner_agent_id.clone());

    if claimed_bound.award.source_ref.ticketed_receipt_ref() != Some(parent_ref) {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.source_ref",
            hex::encode(parent_ref.to_canonical_bytes()),
            format!(
                "{:?}",
                claimed_bound.award.source_ref.ticketed_receipt_ref()
            ),
            "BoundFloorAwardEnvelopeV1 source_ref disagreed with native CausalTickReceiptRef parent",
        ));
    }

    // Validate `DirectorRequestBindingV1` against `policy` and bundle `director_config` (`R-1`)!
    if claimed_bound.binding.schema_version != DIRECTOR_REQUEST_BINDING_SCHEMA_V1
        || claimed_bound.binding.show_revision != policy.expected_show_revision
        || claimed_bound.binding.session_id != bundle.director_config.session_id
        || claimed_bound.binding.director_branch != policy.expected_director_branch
        || claimed_bound.binding.cue_id != policy.expected_cue_id
        || claimed_bound.binding.subject_branch != policy.expected_subject_branch
        || claimed_bound.binding.expected_subject_genesis_root != policy.expected_chat_genesis_root
        || claimed_bound.binding.selector != policy.selector
    {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "bound_envelope.binding",
            "matches TrustedVerificationPolicyV1",
            format!("{:?}", claimed_bound.binding),
            "BoundFloorAwardEnvelopeV1 request binding disagreed with TrustedVerificationPolicyV1",
        ));
    }
    let verified_bound_digest_hex = match claimed_bound.canonical_digest() {
        Ok(d) => hex32(&d),
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                4,
                "cross_worldline_parent_and_award_law",
                "bound_envelope.canonical_digest",
                "canonical BoundFloorAwardEnvelopeV1 digest",
                format!("{err:?}"),
                err.to_string(),
            ));
        }
    };
    Ok(ResolvedParentObservation {
        dir_wl,
        parent_ref,
        claimed_bound,
        verified_bound_digest_hex,
    })
}
