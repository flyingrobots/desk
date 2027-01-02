//! The observed WARP rule owns source and predecessor guards and all motion.

use serde::{Deserialize, Serialize};
use warp_core::{
    AttachmentKey, ConflictPolicy, ExecutionGraphView, Footprint, GraphView, Hash, NodeId, NodeKey,
    PatternGraph, RewriteRule, RuleExecutor, Snapshot, TickDelta, WarpId, WarpOp,
    compute_commit_hash_v2, make_node_id, matches_eint_op, observed_eint_vars_for_op,
    runtime_ingress_eint_read_footprint,
};

use super::{BASIS, Command, HEAD, Head, OP, RULE, TEXT, atom, contents, motion};

// Echo's direct commit binds these fields plus the parent. The trusted
// frontier supplies this evidence separately from the caller. The parent
// itself comes from the graph head written by the preceding rewrite.
#[derive(Serialize, Deserialize)]
pub(super) struct Prior {
    state_root: Hash,
    patch_digest: Hash,
    policy_id: u32,
}

impl From<&Snapshot> for Prior {
    fn from(snapshot: &Snapshot) -> Self {
        Self {
            state_root: snapshot.state_root,
            patch_digest: snapshot.patch_digest,
            policy_id: snapshot.policy_id,
        }
    }
}

impl Prior {
    fn commit_id(&self, head: &Head) -> Option<String> {
        let parent = head
            .command
            .previous
            .as_ref()
            .map(|s| {
                let mut hash = [0; 32];
                hex::decode_to_slice(s, &mut hash).map(|()| hash)
            })
            .transpose()
            .ok()?;
        Some(hex::encode(compute_commit_hash_v2(
            &self.state_root,
            parent.as_slice(),
            &self.patch_digest,
            self.policy_id,
        )))
    }
}

pub(super) fn inspect() -> RewriteRule {
    RewriteRule {
        id: *blake3::hash(RULE.as_bytes()).as_bytes(),
        name: RULE,
        left: PatternGraph { nodes: Vec::new() },
        matcher: |view, scope| matches_eint_op(view, scope, OP),
        executor: RuleExecutor::observed(execute),
        compute_footprint: footprint,
        factor_mask: 0,
        conflict_policy: ConflictPolicy::Abort,
        join_fn: None,
    }
}

fn attachment(warp_id: WarpId, local_id: NodeId) -> AttachmentKey {
    AttachmentKey::node_alpha(NodeKey { warp_id, local_id })
}

fn footprint(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let warp = view.warp_id();
    for label in [BASIS, TEXT, HEAD] {
        let node = make_node_id(label);
        fp.n_read.insert_with_warp(warp, node);
        fp.a_read.insert(attachment(warp, node));
    }
    fp.a_write.insert(attachment(warp, make_node_id(HEAD)));
    fp
}

fn source<'a>(view: &mut ExecutionGraphView<'a, '_>, label: &str) -> Option<&'a str> {
    let id = make_node_id(label);
    view.node(&id)?;
    std::str::from_utf8(contents(label, view.node_attachment(&id)?)?).ok()
}

fn advance(view: &mut ExecutionGraphView<'_, '_>, scope: &NodeId) -> Option<Head> {
    view.node(scope)?;
    let vars = observed_eint_vars_for_op(view, scope, OP)?;
    let (actor, command, prior): (String, Command, Option<Prior>) =
        echo_wasm_abi::decode_cbor(vars).ok()?;
    if actor != "human:local"
        || command.kind != "draft.inspect"
        || command.source != source(view, BASIS)?
    {
        return None;
    }
    let id = make_node_id(HEAD);
    view.node(&id)?;
    match (view.node_attachment(&id), prior, &command.previous) {
        (None, None, None) => {}
        (Some(current), Some(prior), Some(previous)) => {
            let head: Head = echo_wasm_abi::decode_cbor(contents(HEAD, current)?).ok()?;
            if head.command.source != command.source
                || head.cursor != command.from
                || prior.commit_id(&head)? != *previous
            {
                return None;
            }
        }
        _ => return None,
    }
    let cursor = motion::position(
        source(view, TEXT)?,
        command.from,
        command.key,
        command.previous.is_none(),
    )?;
    Some(Head { command, cursor })
}

fn execute(view: &mut ExecutionGraphView<'_, '_>, scope: &NodeId, delta: &mut TickDelta) {
    let Some(head) = advance(view, scope) else {
        return;
    };
    let Ok(bytes) = echo_wasm_abi::encode_cbor(&head) else {
        return;
    };
    delta.emit(WarpOp::SetAttachment {
        key: attachment(view.warp_id(), make_node_id(HEAD)),
        value: Some(atom(HEAD, bytes)),
    });
}
