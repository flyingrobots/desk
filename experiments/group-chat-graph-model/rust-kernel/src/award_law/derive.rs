//! Pure `derive_floor_award` evaluation law over `(before, AppliedAwardTransition, after)`.

#![deny(clippy::arithmetic_side_effects)]

use warp_core::{TickReceiptDisposition, WarpState};

use crate::cbor_atoms::{FloorPhase, LeaseGrantBasis};
use crate::room_view::RoomSnapshot;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};
use crate::schema::lease_node_id;

use super::floor_award::{AwardSourceRefV1, FloorAwardV1};
use super::{
    AppliedAwardTransition, AwardDerivationError, CONTRACT_CMD_RESOLVE_BIDS, FLOOR_AWARD_LAW_V1,
    FLOOR_AWARD_SCHEMA_V1, warp_state_root,
};

/// Derives a canonical [`FloorAwardV1`] strictly from `(before, applied_transition, after)` (§4.2).
///
/// Enforces:
/// 1. Exact worldline, branch, writer, and `worldline_tick_after > 0` coordinates (plus full
///    `CausalTickReceiptRef` field agreement when `ticketed_receipt_ref` is supplied).
/// 2. `WarpTickPatchV1::validate_digest()` AND applying `patch` to a clone of `before` yields the
///    exact `state_root` of `after`.
/// 3. Exactly one `Applied` receipt entry in `TickReceipt`, and its `rule_id` equals
///    `rule_id_for_name("cmd/chat/resolve_bids")` (`Rejected` / `NoMatch` or other rules fail closed).
/// 4. `before` had an active `BidRound` in `FloorPhase::Bidding` with `active_lease == None`.
/// 5. `after` retired that `BidRound`, entered `FloorPhase::Typing` at the same `epoch`, and created
///    a brand-new `FloorLease` node (verified absent in `before` and upserted in `patch`) whose
///    `LeaseGrantBasis::ResolvedRound` names the retired `round_id` and a valid bidder slot belonging
///    to `holder_agent_id`.
/// 6. `invocation_id` is included ONLY if `after` actually committed an `Invocation` node (`None`
///    immediately after `cmd/chat/resolve_bids`).
///
/// # Errors
///
/// Returns a typed [`AwardDerivationError`] if any precondition or invariant fails.
#[expect(
    clippy::too_many_lines,
    reason = "sequentially enforces all 6 award derivation preconditions and bid winner recomputation"
)]
pub fn derive_floor_award(
    before: &WarpState,
    applied_transition: &AppliedAwardTransition<'_>,
    after: &WarpState,
) -> Result<FloorAwardV1, AwardDerivationError> {
    if applied_transition.actual_worldline_id != applied_transition.expected_worldline_id {
        return Err(AwardDerivationError::WorldlineMismatch {
            expected: applied_transition.expected_worldline_id,
            actual: applied_transition.actual_worldline_id,
        });
    }
    if applied_transition.actual_branch != applied_transition.expected_branch {
        return Err(AwardDerivationError::BranchMismatch {
            expected: applied_transition.expected_branch.to_owned(),
            actual: applied_transition.actual_branch.to_owned(),
        });
    }
    if applied_transition.actual_writer_tag != applied_transition.expected_writer_tag {
        return Err(AwardDerivationError::WriterMismatch {
            expected: applied_transition.expected_writer_tag.to_owned(),
            actual: applied_transition.actual_writer_tag.to_owned(),
        });
    }
    if applied_transition.worldline_tick_after.as_u64() == 0 {
        return Err(AwardDerivationError::InvalidSourceCoordinate(
            "worldline_tick_after cannot be 0".to_owned(),
        ));
    }

    // Validate patch digest and verify `before + patch == after.state_root()`!
    applied_transition
        .patch
        .validate_digest()
        .map_err(|e| AwardDerivationError::PatchVerificationFailed(e.to_string()))?;
    let mut replayed_after = before.clone();
    applied_transition
        .patch
        .apply_to_state(&mut replayed_after)
        .map_err(|e| AwardDerivationError::PatchVerificationFailed(e.to_string()))?;
    let before_root = warp_state_root(before)?;
    let expected_after_root = warp_state_root(after)?;
    let replayed_after_root = warp_state_root(&replayed_after)?;
    if replayed_after_root != expected_after_root {
        return Err(AwardDerivationError::PatchVerificationFailed(format!(
            "before + patch root {} != after root {}",
            hex::encode(replayed_after_root),
            hex::encode(expected_after_root)
        )));
    }
    if before_root == expected_after_root {
        return Err(AwardDerivationError::PatchVerificationFailed(
            "state_root did not change across transition".to_owned(),
        ));
    }

    // Verify TickReceipt has single unambiguous Applied `cmd/chat/resolve_bids` (or its generated
    // `TrustedRuntimeHost` contract rule `CONTRACT_CMD_RESOLVE_BIDS`) entry!
    let resolve_rule_id = rule_id_for_name(CMD_RESOLVE_BIDS);
    let contract_resolve_rule_id = rule_id_for_name(CONTRACT_CMD_RESOLVE_BIDS);
    let entries = applied_transition.receipt.entries();
    let applied_entries: Vec<_> = entries
        .iter()
        .filter(|e| matches!(e.disposition, TickReceiptDisposition::Applied))
        .collect();
    if applied_entries.is_empty() {
        return Err(AwardDerivationError::NoAppliedResolveBids {
            entry_count: entries.len(),
        });
    }
    if applied_entries.len() > 1 {
        return Err(AwardDerivationError::AmbiguousAppliedTransition {
            applied_count: applied_entries.len(),
        });
    }
    let applied_rule_id = applied_entries[0].rule_id;
    if applied_rule_id != resolve_rule_id && applied_rule_id != contract_resolve_rule_id {
        return Err(AwardDerivationError::NoAppliedResolveBids {
            entry_count: entries.len(),
        });
    }

    let receipt_digest = applied_transition.receipt.digest();
    let patch_digest = applied_transition.patch.digest();

    let source_ref = if let Some(tref) = applied_transition.ticketed_receipt_ref {
        if tref.worldline_id != applied_transition.actual_worldline_id {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt worldline_id mismatch".to_owned(),
            ));
        }
        if tref.worldline_tick_after != applied_transition.worldline_tick_after {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt worldline_tick_after mismatch".to_owned(),
            ));
        }
        if let Some(gt) = applied_transition.commit_global_tick
            && tref.commit_global_tick != gt
        {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt commit_global_tick mismatch".to_owned(),
            ));
        }
        if tref.commit_hash != applied_transition.commit_hash {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt commit_hash mismatch".to_owned(),
            ));
        }
        if tref.receipt_content_digest != receipt_digest {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt receipt_content_digest mismatch".to_owned(),
            ));
        }
        AwardSourceRefV1::from_ticketed(tref, expected_after_root, patch_digest)
    } else {
        AwardSourceRefV1::ApplicationWitnessed {
            subject_worldline: *applied_transition.actual_worldline_id.as_bytes(),
            worldline_tick_after: applied_transition.worldline_tick_after.as_u64(),
            commit_hash: applied_transition.commit_hash,
            state_root: expected_after_root,
            receipt_digest,
            patch_digest,
        }
    };

    // Decode `before` and `after` RoomSnapshots from their GraphStores!
    let before_store = before
        .store(&applied_transition.warp_id)
        .ok_or_else(|| AwardDerivationError::RoomDecode("missing before GraphStore".to_owned()))?;
    let after_store = after
        .store(&applied_transition.warp_id)
        .ok_or_else(|| AwardDerivationError::RoomDecode("missing after GraphStore".to_owned()))?;

    let pre_room = RoomSnapshot::read_from_store(before_store, applied_transition.participant_ids)
        .map_err(|e| AwardDerivationError::RoomDecode(format!("before: {e}")))?;
    let post_room = RoomSnapshot::read_from_store(after_store, applied_transition.participant_ids)
        .map_err(|e| AwardDerivationError::RoomDecode(format!("after: {e}")))?;

    if pre_room.room_id != post_room.room_id {
        return Err(AwardDerivationError::RoomMismatch {
            expected: pre_room.room_id,
            actual: post_room.room_id,
        });
    }

    if pre_room.floor.phase != FloorPhase::Bidding {
        return Err(AwardDerivationError::MissingPreTransitionRound);
    }
    let Some(pre_round) = &pre_room.active_round else {
        return Err(AwardDerivationError::MissingPreTransitionRound);
    };
    if pre_room.active_lease.is_some() {
        return Err(AwardDerivationError::PreexistingLease {
            lease_id: pre_room
                .active_lease
                .map_or_else(String::new, |l| l.lease_id),
        });
    }

    if post_room.active_round.is_some() {
        return Err(AwardDerivationError::InconsistentLeaseState(
            "active_round still present after cmd/chat/resolve_bids".to_owned(),
        ));
    }

    let Some(post_lease) = &post_room.active_lease else {
        return Err(AwardDerivationError::NoLeaseAwarded {
            round_id: pre_round.round_id.clone(),
        });
    };

    // Ensure the lease node was genuinely absent in `before_store` and newly created in `after_store`!
    let lnode = lease_node_id(&post_lease.lease_id);
    if before_store.node(&lnode).is_some() {
        return Err(AwardDerivationError::PreexistingLease {
            lease_id: post_lease.lease_id.clone(),
        });
    }
    if after_store.node(&lnode).is_none() {
        return Err(AwardDerivationError::InconsistentLeaseState(
            "post_lease node missing from after GraphStore".to_owned(),
        ));
    }

    if post_room.floor.phase != FloorPhase::Typing {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "expected FloorPhase::Typing after award, got {:?}",
            post_room.floor.phase
        )));
    }
    if post_room.floor.epoch != pre_room.floor.epoch || post_lease.epoch != pre_round.epoch {
        return Err(AwardDerivationError::InconsistentLeaseState(
            "epoch mismatch across floor, retired round, and awarded lease".to_owned(),
        ));
    }

    let LeaseGrantBasis::ResolvedRound {
        round_id: basis_round_id,
        winning_slot_id,
    } = &post_lease.basis
    else {
        return Err(AwardDerivationError::InconsistentLeaseState(
            "awarded lease basis is not ResolvedRound".to_owned(),
        ));
    };
    if basis_round_id != &pre_round.round_id {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "lease basis round_id '{basis_round_id}' != retired round '{}'",
            pre_round.round_id
        )));
    }

    let Some(winning_slot) = pre_room.active_slots.get(winning_slot_id) else {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "winning_slot_id '{winning_slot_id}' did not exist in retired round"
        )));
    };
    if winning_slot.agent_id != post_lease.holder_agent_id {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "winning slot agent '{}' != lease holder '{}'",
            winning_slot.agent_id, post_lease.holder_agent_id
        )));
    }

    // Recompute the winning bid slot from pre-transition scores, recency penalty, threshold, and seat tie-breaking (`R-6`)!
    let recomputed_winner = pre_room
        .recompute_round_winner()
        .map_err(AwardDerivationError::InconsistentLeaseState)?;
    if recomputed_winner.as_ref()
        != Some(&(post_lease.holder_agent_id.clone(), winning_slot_id.clone()))
    {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "awarded lease ({}, {}) disagreed with recomputed round winner {:?}",
            post_lease.holder_agent_id, winning_slot_id, recomputed_winner
        )));
    }

    let committed_inv = match (
        &post_lease.active_invocation_id,
        &post_room.active_invocation,
    ) {
        (Some(lid_inv), Some(inv)) if lid_inv == &inv.invocation_id => {
            Some(inv.invocation_id.clone())
        }
        (None, None) => None,
        _ => {
            return Err(AwardDerivationError::InconsistentLeaseState(
                "mismatched active_invocation_id on post_lease vs post_room".to_owned(),
            ));
        }
    };

    let award = FloorAwardV1 {
        schema_version: FLOOR_AWARD_SCHEMA_V1.to_owned(),
        law_version: FLOOR_AWARD_LAW_V1.to_owned(),
        source_ref,
        subject_branch: applied_transition.actual_branch.to_owned(),
        writer_tag: applied_transition.actual_writer_tag.to_owned(),
        room_id: post_room.room_id,
        epoch: post_lease.epoch,
        round_id: pre_round.round_id.clone(),
        winning_slot_id: winning_slot_id.clone(),
        lease_id: post_lease.lease_id.clone(),
        winner_agent_id: post_lease.holder_agent_id.clone(),
        invocation_id: committed_inv,
    };
    award.validate_fields()?;
    Ok(award)
}
