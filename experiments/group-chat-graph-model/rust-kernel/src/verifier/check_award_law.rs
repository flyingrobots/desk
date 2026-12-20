//! Check 4b: Re-evaluates `derive_floor_award` and `RoundSelectorV1` ordinal on the cited `W_chat` parent.

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    ProvenanceStore, TickCommitStatus, TrustedRuntimeHost, WarpTickPatchV1, WorldlineId,
    WorldlineTick,
};

use crate::award_law::{AppliedAwardTransition, FloorAwardV1, derive_floor_award};
use crate::portable_bundle::PresentationEvidenceBundleV1;
use crate::room_view::RoomSnapshot;

use super::check_chat_reexec::ChatReexecVerified;
use super::check_parent_entry::ResolvedParentObservation;
use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{
    VerificationCheckResultV1, VerificationReportV1, VerificationVerdict, fail_report,
    is_applied_resolve_bids,
};

pub(super) struct ParentAwardVerified {
    pub(super) dir_wl: WorldlineId,
    pub(super) verified_bound_digest_hex: String,
    pub(super) rederived_award: FloorAwardV1,
}

#[expect(
    clippy::too_many_lines,
    reason = "re-evaluates derive_floor_award, verifies selector ordinal, and compares canonical CBOR bytes"
)]
pub(super) fn verify_parent_award_law(
    policy: &TrustedVerificationPolicyV1,
    bundle: &PresentationEvidenceBundleV1,
    restored_host: &TrustedRuntimeHost,
    chat_verified: &ChatReexecVerified,
    resolved: ResolvedParentObservation,
    report: &mut VerificationReportV1,
) -> Result<ParentAwardVerified, Box<VerificationReportV1>> {
    let chat_wl = chat_verified.chat_wl;
    let chat_warp_id = chat_verified.chat_warp_id;
    let participant_ids = &chat_verified.participant_ids;
    let reexec_chat_states = &chat_verified.reexec_chat_states;
    let ResolvedParentObservation {
        dir_wl,
        parent_ref,
        claimed_bound,
        verified_bound_digest_hex,
    } = resolved;
    let parent_after_idx = usize::try_from(parent_ref.worldline_tick_after.as_u64()).unwrap_or(0);
    let Some(parent_before_idx) = parent_after_idx.checked_sub(1) else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "parent_ref.worldline_tick_after",
            ">= 1",
            "0",
            "cited parent worldline_tick_after cannot be 0",
        ));
    };
    let (Some(before_chat_st), Some(after_chat_st)) = (
        reexec_chat_states.get(parent_before_idx),
        reexec_chat_states.get(parent_after_idx),
    ) else {
        return Err(fail_report(
            report,
            VerificationVerdict::Incomplete,
            4,
            "cross_worldline_parent_and_award_law",
            "parent_ref.worldline_tick_after",
            format!("<= {}", reexec_chat_states.len().saturating_sub(1)),
            parent_after_idx.to_string(),
            "cited W_chat parent tick lies outside retained W_chat provenance",
        ));
    };

    let parent_prov_tick = WorldlineTick::from_raw(u64::try_from(parent_before_idx).unwrap_or(0));
    let parent_entry = match restored_host.provenance().entry(chat_wl, parent_prov_tick) {
        Ok(e) => e,
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Incomplete,
                4,
                "cross_worldline_parent_and_award_law",
                "parent_provenance_entry",
                "retained",
                "missing",
                err.to_string(),
            ));
        }
    };
    let (Some(p_receipt), Some(p_wl_patch)) = (
        parent_entry.tick_receipt.as_ref(),
        parent_entry.patch.as_ref(),
    ) else {
        return Err(fail_report(
            report,
            VerificationVerdict::Incomplete,
            4,
            "cross_worldline_parent_and_award_law",
            "parent_receipt_and_patch",
            "retained",
            "missing",
            "parent provenance entry lacked receipt or patch",
        ));
    };
    let p_warp_patch = WarpTickPatchV1::new(
        p_wl_patch.policy_id(),
        p_wl_patch.rule_pack_id(),
        TickCommitStatus::Committed,
        p_wl_patch.in_slots.clone(),
        p_wl_patch.out_slots.clone(),
        p_wl_patch.ops.clone(),
    );

    let rederived_award = match derive_floor_award(
        before_chat_st.warp_state(),
        &AppliedAwardTransition {
            warp_id: chat_warp_id,
            participant_ids,
            expected_worldline_id: chat_wl,
            expected_branch: &policy.expected_subject_branch,
            expected_writer_tag: "default",
            actual_worldline_id: chat_wl,
            actual_branch: &bundle.chat_worldline.branch_name,
            actual_writer_tag: "default",
            worldline_tick_after: parent_ref.worldline_tick_after,
            commit_global_tick: Some(parent_ref.commit_global_tick),
            commit_hash: parent_ref.commit_hash,
            receipt: p_receipt,
            patch: &p_warp_patch,
            ticketed_receipt_ref: Some(parent_ref),
        },
        after_chat_st.warp_state(),
    ) {
        Ok(a) => a,
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                4,
                "cross_worldline_parent_and_award_law",
                "derive_floor_award",
                "valid applied resolveBids award transition",
                format!("{err:?}"),
                format!("cited W_chat parent transition did not derive a floor award: {err}"),
            ));
        }
    };
    report.derived_winner_agent_id = Some(rederived_award.winner_agent_id.clone());

    // Verify round ordinal & consecutive_bots_before on the cited W_chat parent transition!
    let mut actual_ordinal: u32 = 0;
    let mut scan_t: u64 = 0;
    while scan_t <= parent_prov_tick.as_u64() {
        if let Ok(e) = restored_host
            .provenance()
            .entry(chat_wl, WorldlineTick::from_raw(scan_t))
            && e.tick_receipt.as_ref().is_some_and(is_applied_resolve_bids)
        {
            actual_ordinal = actual_ordinal.saturating_add(1);
        }
        scan_t = scan_t.saturating_add(1);
    }
    if actual_ordinal != policy.selector.resolved_bid_round_ordinal {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.resolved_bid_round_ordinal",
            policy.selector.resolved_bid_round_ordinal.to_string(),
            actual_ordinal.to_string(),
            "cited W_chat parent transition is from the wrong bid round ordinal",
        ));
    }
    let Some(before_store) = before_chat_st.warp_state().store(&chat_warp_id) else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "before_store",
            "present",
            "missing",
            "missing W_chat before store",
        ));
    };
    let Ok(before_room) = RoomSnapshot::read_from_store(before_store, participant_ids) else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "before_room",
            "decodable",
            "error",
            "failed to read W_chat before room snapshot",
        ));
    };
    if before_room.floor.consecutive_bots != policy.selector.expected_consecutive_bots_before {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.consecutive_bots_before",
            policy.selector.expected_consecutive_bots_before.to_string(),
            before_room.floor.consecutive_bots.to_string(),
            "cited W_chat parent transition had wrong consecutive_bots_before",
        ));
    }

    if claimed_bound.award.winner_agent_id != rederived_award.winner_agent_id {
        // Also evaluate whether replay itself was internally consistent before reporting!
        report.replay_self_consistent = true;
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.winner_agent_id",
            rederived_award.winner_agent_id,
            claimed_bound.award.winner_agent_id,
            "lying payload: claimed winner_agent_id disagreed with derive_floor_award on cited CausalTickReceiptRef parent",
        ));
    }
    let Ok(expected_cbor) = rederived_award.to_canonical_cbor() else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "rederived_award_cbor",
            "encodable",
            "error",
            "failed to encode rederived FloorAwardV1",
        ));
    };
    let Ok(claimed_cbor) = claimed_bound.award.to_canonical_cbor() else {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "claimed_award_cbor",
            "encodable",
            "error",
            "failed to encode claimed FloorAwardV1",
        ));
    };
    if expected_cbor != claimed_cbor {
        report.replay_self_consistent = true;
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.canonical_cbor",
            hex::encode(expected_cbor),
            hex::encode(claimed_cbor),
            "claimed FloorAwardV1 bytes disagreed with derive_floor_award on cited parent transition",
        ));
    }

    report.checks.push(VerificationCheckResultV1 {
        ordinal: 4,
        check_id: "cross_worldline_parent_and_award_law".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "verified 176-byte CausalTickReceiptRef parent -> W_chat round #{} -> winner '{}' ({})",
            actual_ordinal, rederived_award.winner_agent_id, rederived_award.lease_id
        ),
    });
    Ok(ParentAwardVerified {
        dir_wl,
        verified_bound_digest_hex,
        rederived_award,
    })
}
