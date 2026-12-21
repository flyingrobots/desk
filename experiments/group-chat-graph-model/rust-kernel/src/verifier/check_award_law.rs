//! Check 7 (`award_semantics`): Re-evaluates `derive_floor_award` and `RoundSelectorV1` ordinal on
//! the cited `W_chat` parent transition and compares against the claimed `FloorAwardV1` and `FocusLeaseV1`
//! WITHOUT mutating `replay_self_consistent` or suppressing downstream checks (`P01`, `P02`, `P03`).

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{
    ProvenanceStore, TickCommitStatus, TrustedRuntimeHost, WarpTickPatchV1, WorldlineTick,
};

use crate::award_law::{AppliedAwardTransition, derive_floor_award};
use crate::portable_bundle::PresentationEvidenceBundleV1;
use crate::room_view::RoomSnapshot;

use super::check_chat_reexec::ChatReexecVerified;
use super::check_director_reexec::DirectorReexecVerified;
use super::check_parent_entry::ResolvedParentObservation;
use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{
    VerificationReportV1, is_applied_resolve_bids_with_floor_mutation, push_check_pass,
    record_check_issue,
};

const CHECK_7: &str = "award_semantics";

#[expect(
    clippy::too_many_lines,
    reason = "re-evaluates derive_floor_award, verifies selector ordinal, and compares canonical CBOR bytes and focus binding"
)]
pub(super) fn run_check_7(
    policy: &TrustedVerificationPolicyV1,
    bundle: &PresentationEvidenceBundleV1,
    restored_host: &TrustedRuntimeHost,
    chat_verified: &ChatReexecVerified,
    resolved: &ResolvedParentObservation,
    director_verified: Option<&DirectorReexecVerified>,
    report: &mut VerificationReportV1,
) {
    let chat_wl = chat_verified.chat_wl;
    let chat_warp_id = chat_verified.chat_warp_id;
    let participant_ids = &chat_verified.participant_ids;
    let reexec_chat_states = &chat_verified.reexec_chat_states;
    let parent_ref = resolved.parent_ref;
    let claimed_bound = &resolved.claimed_bound;

    let parent_after_idx = usize::try_from(parent_ref.worldline_tick_after.as_u64()).unwrap_or(0);
    let Some(parent_before_idx) = parent_after_idx.checked_sub(1) else {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "parent_ref.worldline_tick_after",
            ">= 1",
            "0",
            "cited parent worldline_tick_after cannot be 0",
        );
        return;
    };
    let (Some(before_chat_st), Some(after_chat_st)) = (
        reexec_chat_states.get(parent_before_idx),
        reexec_chat_states.get(parent_after_idx),
    ) else {
        record_check_issue(
            report,
            "INCOMPLETE",
            7,
            CHECK_7,
            "parent_ref.worldline_tick_after",
            format!("<= {}", reexec_chat_states.len().saturating_sub(1)),
            parent_after_idx.to_string(),
            "cited W_chat parent tick lies outside retained W_chat provenance",
        );
        return;
    };

    let parent_prov_tick = WorldlineTick::from_raw(u64::try_from(parent_before_idx).unwrap_or(0));
    let parent_entry = match restored_host.provenance().entry(chat_wl, parent_prov_tick) {
        Ok(e) => e,
        Err(err) => {
            record_check_issue(
                report,
                "INCOMPLETE",
                7,
                CHECK_7,
                "parent_provenance_entry",
                "retained",
                "missing",
                err.to_string(),
            );
            return;
        }
    };
    let (Some(p_receipt), Some(p_wl_patch)) = (
        parent_entry.tick_receipt.as_ref(),
        parent_entry.patch.as_ref(),
    ) else {
        record_check_issue(
            report,
            "INCOMPLETE",
            7,
            CHECK_7,
            "parent_receipt_and_patch",
            "retained",
            "missing",
            "parent provenance entry lacked receipt or patch",
        );
        return;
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
            record_check_issue(
                report,
                "FAIL",
                7,
                CHECK_7,
                "derive_floor_award",
                "valid applied resolveBids award transition",
                format!("{err:?}"),
                format!("cited W_chat parent transition did not derive a floor award: {err}"),
            );
            return;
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
            && let (Some(tr), Some(patch)) = (e.tick_receipt.as_ref(), e.patch.as_ref())
            && is_applied_resolve_bids_with_floor_mutation(tr, &patch.ops)
        {
            actual_ordinal = actual_ordinal.saturating_add(1);
        }
        scan_t = scan_t.saturating_add(1);
    }
    if actual_ordinal != policy.selector.resolved_bid_round_ordinal {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "award.resolved_bid_round_ordinal",
            policy.selector.resolved_bid_round_ordinal.to_string(),
            actual_ordinal.to_string(),
            "cited W_chat parent transition is from the wrong bid round ordinal",
        );
        return;
    }
    let Some(before_store) = before_chat_st.warp_state().store(&chat_warp_id) else {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "before_store",
            "present",
            "missing",
            "missing W_chat before store",
        );
        return;
    };
    let Ok(before_room) = RoomSnapshot::read_from_store(before_store, participant_ids) else {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "before_room",
            "decodable",
            "error",
            "failed to read W_chat before room snapshot",
        );
        return;
    };
    if before_room.floor.consecutive_bots != policy.selector.expected_consecutive_bots_before {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "award.consecutive_bots_before",
            policy.selector.expected_consecutive_bots_before.to_string(),
            before_room.floor.consecutive_bots.to_string(),
            "cited W_chat parent transition had wrong consecutive_bots_before",
        );
        return;
    }

    if claimed_bound.award.winner_agent_id != rederived_award.winner_agent_id {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "award.winner_agent_id",
            &rederived_award.winner_agent_id,
            &claimed_bound.award.winner_agent_id,
            "lying payload: claimed winner_agent_id disagreed with derive_floor_award on cited CausalTickReceiptRef parent",
        );
        return;
    }

    let Ok(expected_cbor) = rederived_award.to_canonical_cbor() else {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "rederived_award_cbor",
            "encodable",
            "error",
            "failed to encode rederived FloorAwardV1",
        );
        return;
    };
    let Ok(claimed_cbor) = claimed_bound.award.to_canonical_cbor() else {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "claimed_award_cbor",
            "encodable",
            "error",
            "failed to encode claimed FloorAwardV1",
        );
        return;
    };
    if expected_cbor != claimed_cbor {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "award.canonical_cbor",
            hex::encode(expected_cbor),
            hex::encode(claimed_cbor),
            "claimed FloorAwardV1 bytes disagreed with derive_floor_award on cited parent transition",
        );
        return;
    }

    let Some(final_focus) = director_verified.and_then(|d| d.final_focus.as_ref()) else {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "director.focus_lease",
            "Some(FocusLeaseV1)",
            "None",
            "W_director did not commit FocusLeaseV1 for the verified FloorAwardV1",
        );
        return;
    };
    if final_focus.winner_agent_id != rederived_award.winner_agent_id
        || final_focus.lease_id != rederived_award.lease_id
    {
        record_check_issue(
            report,
            "FAIL",
            7,
            CHECK_7,
            "focus_lease.binding",
            format!(
                "{}:{}",
                rederived_award.winner_agent_id, rederived_award.lease_id
            ),
            format!("{}:{}", final_focus.winner_agent_id, final_focus.lease_id),
            "W_director FocusLeaseV1 did not match rederived W_chat FloorAwardV1",
        );
        return;
    }

    push_check_pass(
        report,
        7,
        CHECK_7,
        format!(
            "verified derive_floor_award on W_chat round #{} -> winner '{}' ({}) matches claimed envelope and FocusLeaseV1",
            actual_ordinal, rederived_award.winner_agent_id, rederived_award.lease_id
        ),
    );
}
