//! Verification of each candidate before its cut can become visible to Desk.

use warp_core::{
    CommitOutcome, IngressEnvelope, IngressPayload, TickReceiptDisposition, WarpOp, WorldlineState,
    compute_commit_hash_for_receipt, make_node_id,
};

use super::atoms::{CONTENT, Command, Cut, Disposition, HEAD};
use super::rules;

pub(super) fn cut(state: &WorldlineState) -> Result<Cut, String> {
    let store = state
        .store(&state.root().warp_id)
        .ok_or("missing draft worldline")?;
    if !store
        .edges_from(&state.root().local_id)
        .any(|edge| edge == &super::content_edge())
    {
        return Err("draft content is outside the committed root".into());
    }
    let head = store
        .node_attachment(&make_node_id(HEAD))
        .ok_or("missing draft head")?;
    let content = store
        .node_attachment(&make_node_id(CONTENT))
        .ok_or("missing draft content")?;
    Cut::decode(head, content).ok_or_else(|| "invalid draft attachments".into())
}

pub(super) fn verify(
    before: &WorldlineState,
    after: &WorldlineState,
    event: &IngressEnvelope,
    command: &Command,
    outcome: &CommitOutcome,
) -> Result<(Cut, Cut), String> {
    receipt(before, after, event, command.op(), outcome)?;
    let old = cut(before)?;
    let next = cut(after)?;
    let applied = next.head.disposition == Disposition::Applied;
    let store = after
        .store(&after.root().warp_id)
        .ok_or("missing committed draft graph")?;
    for label in [HEAD, CONTENT] {
        let slot = rules::slot(after.root().warp_id, label);
        let mut writes = outcome.patch.ops().iter().filter_map(|op| match op {
            WarpOp::SetAttachment { key, value } if *key == slot => Some(value.as_ref()),
            _ => None,
        });
        let expected =
            (label == HEAD || applied).then(|| store.node_attachment(&make_node_id(label)));
        if writes.next() != expected || writes.next().is_some() {
            return Err("draft readback disagrees with committed patch".into());
        }
    }
    if applied {
        if next.head.revision != after.current_tick().as_u64()
            || !matches_command(&old, &next, command)
        {
            return Err("draft readback disagrees with command".into());
        }
    } else if next.head.revision != old.head.revision || next.digest != old.digest {
        return Err("refused command changed draft content".into());
    }
    Ok((old, next))
}

fn matches_command(old: &Cut, next: &Cut, command: &Command) -> bool {
    match command {
        Command::Replace { text } => {
            next.submitted.is_none() && text.complete() == Some(&next.draft)
        }
        Command::Submit {
            prompt,
            clear_draft,
            ..
        } => {
            let Some((submitted, cleared)) = &next.submitted else {
                return false;
            };
            clear_draft.is_none_or(|requested| requested == *cleared)
                && prompt.complete() == Some(submitted)
                && if *cleared {
                    next.draft.is_empty()
                } else {
                    next.draft == old.draft
                }
        }
    }
}

fn receipt(
    before: &WorldlineState,
    after: &WorldlineState,
    event: &IngressEnvelope,
    op: u32,
    outcome: &CommitOutcome,
) -> Result<(), String> {
    let snap = &outcome.snapshot;
    let [entry] = outcome.receipt.entries() else {
        return Err("missing draft rule receipt".into());
    };
    let IngressPayload::LocalIntent { intent_bytes, .. } = event.payload();
    let ingress = after
        .store(&entry.scope.warp_id)
        .and_then(|store| store.node_attachment(&entry.scope.local_id));
    let Some(warp_core::AttachmentValue::Atom(atom)) = ingress else {
        return Err("missing draft command readback".into());
    };
    if entry.disposition != TickReceiptDisposition::Applied
        || entry.rule_id != rules::id(op)
        || entry.scope.warp_id != before.root().warp_id
        || *entry.scope.local_id.as_bytes() != event.ingress_id()
        || atom.bytes.as_ref() != intent_bytes.as_slice()
        || snap.tx != outcome.receipt.tx()
        || snap.decision_digest != outcome.receipt.digest()
    {
        return Err("draft receipt does not bind the submitted command".into());
    }
    outcome.patch.validate_digest().map_err(|e| e.to_string())?;
    let commit_id = compute_commit_hash_for_receipt(
        &snap.state_root,
        &snap.parents,
        &snap.patch_digest,
        snap.policy_id,
        Some(&outcome.receipt),
    );
    if snap.root != *before.root()
        || snap.parents != before.last_snapshot().map(|s| s.hash).as_slice()
        || snap.hash != commit_id
        || snap.patch_digest != outcome.patch.digest()
        || snap.state_root != after.state_root()
        || after.last_snapshot().map(|s| s.hash) != Some(commit_id)
    {
        return Err("unverified draft commit".into());
    }
    Ok(())
}
