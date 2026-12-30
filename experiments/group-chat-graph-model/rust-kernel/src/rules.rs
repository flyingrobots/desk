//! `cmd/chat/*` rewrite rules registered with `warp-core::Engine` (`RuleExecutor::observed`).

pub mod bidding;
pub mod branches;
pub mod leases;
pub mod messages;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

std::thread_local! {
    static THREAD_RULE_MATCHER_INVOCATIONS: Cell<usize> = const { Cell::new(0) };
    static THREAD_RULE_EXECUTOR_INVOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// Records one rewrite-rule matcher evaluation on the current thread (`INV-27`).
pub fn record_rule_matcher_invocation() {
    THREAD_RULE_MATCHER_INVOCATIONS.with(|c| c.set(c.get().saturating_add(1)));
}

/// Records one rewrite-rule executor invocation on the current thread (`INV-27`).
pub fn record_rule_executor_invocation() {
    THREAD_RULE_EXECUTOR_INVOCATIONS.with(|c| c.set(c.get().saturating_add(1)));
}

/// Returns `(matcher_invocations, executor_invocations)` observed on the current thread (`INV-27` independent zero-execution oracle).
#[must_use]
pub fn current_thread_rule_invocation_counts() -> (usize, usize) {
    let m = THREAD_RULE_MATCHER_INVOCATIONS.with(Cell::get);
    let e = THREAD_RULE_EXECUTOR_INVOCATIONS.with(Cell::get);
    (m, e)
}

use warp_core::{
    ActualFootprint, AttachmentKey, AttachmentOwner, ConflictPolicy, EdgeKey, EdgeRecord, Engine,
    ExecutionGraphView, Footprint, GraphView, Hash, NodeId, NodeKey, NodeRecord, PatternGraph,
    RewriteRule, RuleExecutor, TickDelta, WarpId, WarpOp,
};

use crate::cbor_atoms::RoomAtom;
use crate::error::KernelError;
use crate::evidence::RuleAccessRecord;
use crate::ids::hex32;
use crate::schema::ty_id;

/// Canonical command rule name for human message submission.
pub const CMD_POST_HUMAN_MESSAGE: &str = "cmd/chat/post_human_message";
/// Canonical command rule name for debounce evaluation.
pub const CMD_EVALUATE_DEBOUNCE: &str = "cmd/chat/evaluate_debounce";
/// Canonical command rule name for individual agent bid recording.
pub const CMD_RECORD_BID: &str = "cmd/chat/record_bid";
/// Canonical command rule name for completed bid-round resolution.
pub const CMD_RESOLVE_BIDS: &str = "cmd/chat/resolve_bids";
/// Canonical command rule name for typing-deadline generation start.
pub const CMD_BEGIN_GENERATION: &str = "cmd/chat/begin_generation";
/// Canonical command rule name for agent reply publication.
pub const CMD_POST_BOT_REPLY: &str = "cmd/chat/post_bot_reply";
/// Canonical command rule name for bid-deadline slot timeout.
pub const CMD_EXPIRE_BIDS: &str = "cmd/chat/expire_bids";
/// Canonical command rule name for generation timeout or explicit work/request cancellation.
pub const CMD_EXPIRE_LEASE: &str = "cmd/chat/expire_lease";
/// Canonical command rule name for child worldline activation (§7).
pub const CMD_ACTIVATE_BRANCH: &str = "cmd/chat/activate_branch";

/// All nine `cmd/chat/*` rule names in registration order.
pub const ALL_CMD_RULES: [&str; 9] = [
    CMD_POST_HUMAN_MESSAGE,
    CMD_EVALUATE_DEBOUNCE,
    CMD_RECORD_BID,
    CMD_RESOLVE_BIDS,
    CMD_BEGIN_GENERATION,
    CMD_POST_BOT_REPLY,
    CMD_EXPIRE_BIDS,
    CMD_EXPIRE_LEASE,
    CMD_ACTIVATE_BRANCH,
];

/// Deterministic 32-byte BLAKE3 `rule_id` for a command rule name.
#[must_use]
pub fn rule_id_for_name(name: &str) -> Hash {
    *blake3::hash(name.as_bytes()).as_bytes()
}

/// Resolves a human-readable rule name from its 32-byte `rule_id`.
#[must_use]
pub fn rule_name_for_id(id: &Hash) -> &'static str {
    for name in ALL_CMD_RULES {
        if &rule_id_for_name(name) == id {
            return name;
        }
    }
    if id == &warp_core::import_suffix_intent_rule().id {
        return warp_core::IMPORT_SUFFIX_INTENT_RULE_NAME;
    }
    "unknown/rule"
}

/// Registers all nine `cmd/chat/*` rewrite rules on `engine` using `RuleExecutor::observed`.
///
/// # Errors
///
/// Returns [`KernelError::EngineFailure`] if any rule fails registration.
pub fn register_chat_rules(engine: &mut Engine) -> Result<(), KernelError> {
    let rules = [
        make_rule(
            CMD_POST_HUMAN_MESSAGE,
            messages::matches_post_human,
            messages::execute_post_human,
            messages::footprint_post_human,
        ),
        make_rule(
            CMD_EVALUATE_DEBOUNCE,
            bidding::matches_evaluate_debounce,
            bidding::execute_evaluate_debounce,
            bidding::footprint_evaluate_debounce,
        ),
        make_rule(
            CMD_RECORD_BID,
            bidding::matches_record_bid,
            bidding::execute_record_bid,
            bidding::footprint_record_bid,
        ),
        make_rule(
            CMD_RESOLVE_BIDS,
            bidding::matches_resolve_bids,
            bidding::execute_resolve_bids,
            bidding::footprint_resolve_bids,
        ),
        make_rule(
            CMD_BEGIN_GENERATION,
            leases::matches_begin_generation,
            leases::execute_begin_generation,
            leases::footprint_begin_generation,
        ),
        make_rule(
            CMD_POST_BOT_REPLY,
            messages::matches_post_bot_reply,
            messages::execute_post_bot_reply,
            messages::footprint_post_bot_reply,
        ),
        make_rule(
            CMD_EXPIRE_BIDS,
            bidding::matches_expire_bids,
            bidding::execute_expire_bids,
            bidding::footprint_expire_bids,
        ),
        make_rule(
            CMD_EXPIRE_LEASE,
            leases::matches_expire_lease,
            leases::execute_expire_lease,
            leases::footprint_expire_lease,
        ),
        make_rule(
            CMD_ACTIVATE_BRANCH,
            branches::matches_activate_branch,
            branches::execute_activate_branch,
            branches::footprint_activate_branch,
        ),
    ];

    for rule in rules {
        engine
            .register_rule(rule)
            .map_err(|err| KernelError::EngineFailure {
                stage: "register_rule",
                detail: err.to_string(),
            })?;
    }
    Ok(())
}

fn make_rule(
    name: &'static str,
    matcher: warp_core::MatchFn,
    executor: warp_core::ObservedExecuteFn,
    compute_footprint: fn(GraphView<'_>, &NodeId) -> Footprint,
) -> RewriteRule {
    RewriteRule {
        id: rule_id_for_name(name),
        name,
        left: PatternGraph { nodes: Vec::new() },
        matcher,
        executor: RuleExecutor::observed(executor),
        compute_footprint,
        factor_mask: 0,
        conflict_policy: ConflictPolicy::Abort,
        join_fn: None,
    }
}

// --- Shared `Footprint` & `TickDelta` helpers matching `FootprintGuard::op_write_targets` ---

pub(crate) fn declare_read_node(fp: &mut Footprint, warp_id: WarpId, node_id: NodeId) {
    fp.n_read.insert_with_warp(warp_id, node_id);
}

pub(crate) fn declare_read_node_and_atom(fp: &mut Footprint, warp_id: WarpId, node_id: NodeId) {
    fp.n_read.insert_with_warp(warp_id, node_id);
    fp.a_read.insert(AttachmentKey::node_alpha(NodeKey {
        warp_id,
        local_id: node_id,
    }));
}

pub(crate) fn declare_write_atom(fp: &mut Footprint, warp_id: WarpId, node_id: NodeId) {
    fp.a_write.insert(AttachmentKey::node_alpha(NodeKey {
        warp_id,
        local_id: node_id,
    }));
}

pub(crate) fn declare_upsert_node_and_atom(fp: &mut Footprint, warp_id: WarpId, node_id: NodeId) {
    let key = NodeKey {
        warp_id,
        local_id: node_id,
    };
    fp.n_write.insert(key);
    fp.a_write.insert(AttachmentKey::node_alpha(key));
}

pub(crate) fn declare_edge_write(
    fp: &mut Footprint,
    warp_id: WarpId,
    from: NodeId,
    edge_id: warp_core::EdgeId,
) {
    fp.n_write.insert_with_warp(warp_id, from);
    fp.e_write.insert_with_warp(warp_id, edge_id);
}

pub(crate) fn declare_edge_delete(
    fp: &mut Footprint,
    warp_id: WarpId,
    from: NodeId,
    edge_id: warp_core::EdgeId,
) {
    fp.n_write.insert_with_warp(warp_id, from);
    fp.e_write.insert_with_warp(warp_id, edge_id);
    fp.a_write.insert(AttachmentKey::edge_beta(EdgeKey {
        warp_id,
        local_id: edge_id,
    }));
}

pub(crate) fn declare_delete_node_and_outbound(
    fp: &mut Footprint,
    view: GraphView<'_>,
    node_id: NodeId,
) {
    let warp_id = view.warp_id();
    let key = NodeKey {
        warp_id,
        local_id: node_id,
    };
    fp.n_read.insert(key);
    fp.a_read.insert(AttachmentKey::node_alpha(key));
    for edge in view.edges_from(&node_id) {
        declare_edge_delete(fp, warp_id, node_id, edge.id);
    }
    fp.n_write.insert(key);
    fp.a_write.insert(AttachmentKey::node_alpha(key));
}

pub(crate) fn read_observed_atom(
    view: &mut ExecutionGraphView<'_, '_>,
    node_id: &NodeId,
) -> Option<RoomAtom> {
    let _ = view.node(node_id);
    let att = view.node_attachment(node_id)?;
    RoomAtom::from_attachment(att).ok()
}

pub(crate) fn read_view_atom(view: GraphView<'_>, node_id: &NodeId) -> Option<RoomAtom> {
    let att = view.node_attachment(node_id)?;
    RoomAtom::from_attachment(att).ok()
}

pub(crate) fn emit_node_with_atom(
    delta: &mut TickDelta,
    warp_id: WarpId,
    node_id: NodeId,
    type_label: &str,
    atom: &RoomAtom,
) {
    let Ok(attachment) = atom.to_attachment() else {
        return;
    };
    let key = NodeKey {
        warp_id,
        local_id: node_id,
    };
    delta.emit(WarpOp::UpsertNode {
        node: key,
        record: NodeRecord {
            ty: ty_id(type_label),
        },
    });
    delta.emit(WarpOp::SetAttachment {
        key: AttachmentKey::node_alpha(key),
        value: Some(attachment),
    });
}

pub(crate) fn emit_atom(delta: &mut TickDelta, warp_id: WarpId, node_id: NodeId, atom: &RoomAtom) {
    let Ok(attachment) = atom.to_attachment() else {
        return;
    };
    delta.emit(WarpOp::SetAttachment {
        key: AttachmentKey::node_alpha(NodeKey {
            warp_id,
            local_id: node_id,
        }),
        value: Some(attachment),
    });
}

pub(crate) fn emit_edge(
    delta: &mut TickDelta,
    warp_id: WarpId,
    edge_id: warp_core::EdgeId,
    from: NodeId,
    to: NodeId,
    edge_type_label: &str,
) {
    delta.emit(WarpOp::UpsertEdge {
        warp_id,
        record: EdgeRecord {
            id: edge_id,
            from,
            to,
            ty: ty_id(edge_type_label),
        },
    });
}

pub(crate) fn emit_delete_edge(
    delta: &mut TickDelta,
    warp_id: WarpId,
    from: NodeId,
    edge_id: warp_core::EdgeId,
) {
    delta.emit(WarpOp::DeleteEdge {
        warp_id,
        from,
        edge_id,
    });
}

pub(crate) fn emit_delete_node_observed(
    view: &mut ExecutionGraphView<'_, '_>,
    delta: &mut TickDelta,
    warp_id: WarpId,
    node_id: NodeId,
) {
    let _ = view.node(&node_id);
    let _ = view.node_attachment(&node_id);
    let outbound: Vec<warp_core::EdgeId> = view.edges_from(&node_id).map(|e| e.id).collect();
    for eid in outbound {
        delta.emit(WarpOp::DeleteEdge {
            warp_id,
            from: node_id,
            edge_id: eid,
        });
    }
    delta.emit(WarpOp::DeleteNode {
        node: NodeKey {
            warp_id,
            local_id: node_id,
        },
    });
}

// --- Access formatting & pairwise conflict analysis (§6, §9) ---

/// Formats declared read and write resource labels for a `Footprint`.
#[must_use]
pub fn resource_sets_for_footprint(
    fp: &Footprint,
    node_labels: &BTreeMap<String, String>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut reads = BTreeSet::new();
    let mut writes = BTreeSet::new();
    for n in fp.n_read.iter() {
        reads.insert(format!("node:{}", label_node(&n.local_id, node_labels)));
    }
    for e in fp.e_read.iter() {
        reads.insert(format!("edge:{}", &hex32(&e.local_id.0)[..12]));
    }
    for r in fp.r_read.iter() {
        reads.insert(format!(
            "range:{}:{}",
            label_node(&r.source.local_id, node_labels),
            &hex32(&r.edge_type.0)[..8]
        ));
    }
    for a in fp.a_read.iter() {
        reads.insert(format!("atom:{}", label_attachment(a, node_labels)));
    }

    for n in fp.n_write.iter() {
        writes.insert(format!("node:{}", label_node(&n.local_id, node_labels)));
    }
    for e in fp.e_write.iter() {
        writes.insert(format!("edge:{}", &hex32(&e.local_id.0)[..12]));
    }
    for r in fp.r_write.iter() {
        writes.insert(format!(
            "range:{}:{}",
            label_node(&r.source.local_id, node_labels),
            &hex32(&r.edge_type.0)[..8]
        ));
    }
    for a in fp.a_write.iter() {
        writes.insert(format!("atom:{}", label_attachment(a, node_labels)));
    }
    (reads, writes)
}

/// Computes concrete intersecting RW/WR/WW resources between two declared footprints.
#[must_use]
pub fn conflicting_resources(
    fp_a: &Footprint,
    fp_b: &Footprint,
    node_labels: &BTreeMap<String, String>,
) -> Vec<String> {
    let (reads_a, writes_a) = resource_sets_for_footprint(fp_a, node_labels);
    let (reads_b, writes_b) = resource_sets_for_footprint(fp_b, node_labels);
    let mut conflicts = BTreeSet::new();
    for item in writes_a.intersection(&writes_b) {
        conflicts.insert(format!("W/W {item}"));
    }
    for item in writes_a.intersection(&reads_b) {
        conflicts.insert(format!("W/R {item}"));
    }
    for item in reads_a.intersection(&writes_b) {
        conflicts.insert(format!("R/W {item}"));
    }
    conflicts.into_iter().collect()
}

/// Builds a [`RuleAccessRecord`] comparing declared `Footprint` against accounted matcher reads
/// (`matches_eint_op` on ingress `scope`) plus `WorldlineState::last_execution_footprints()`.
#[must_use]
pub fn build_access_record(
    candidate_id: String,
    rule_name: &str,
    scope: &NodeId,
    posture: String,
    declared: &Footprint,
    exec_actual: &ActualFootprint,
    node_labels: &BTreeMap<String, String>,
) -> RuleAccessRecord {
    let (dec_r, dec_w) = resource_sets_for_footprint(declared, node_labels);
    // `matches_eint_op(view, scope, op)` reads `view.node_attachment(scope)` (contract_host.rs:117).
    let scope_lbl = label_node(scope, node_labels);
    let mut match_r = BTreeSet::new();
    match_r.insert(format!("node:{scope_lbl}"));
    match_r.insert(format!("atom:{scope_lbl}"));

    let (exec_r, exec_w) = actual_sets(exec_actual, node_labels);
    let mut undeclared = BTreeSet::new();
    for r in match_r.union(&exec_r) {
        if !dec_r.contains(r) {
            undeclared.insert(format!("undeclared-read:{r}"));
        }
    }
    for w in &exec_w {
        if !dec_w.contains(w) {
            undeclared.insert(format!("undeclared-write:{w}"));
        }
    }

    let undeclared_vec: Vec<String> = undeclared.into_iter().collect();
    let sound = undeclared_vec.is_empty() && posture == "RecordedAndEnforced";

    RuleAccessRecord {
        candidate_id,
        rule_name: rule_name.to_owned(),
        scope_label: scope_lbl,
        posture,
        declared_reads: dec_r.into_iter().collect(),
        declared_writes: dec_w.into_iter().collect(),
        observed_match_reads: match_r.into_iter().collect(),
        observed_exec_reads: exec_r.into_iter().collect(),
        observed_exec_writes: exec_w.into_iter().collect(),
        undeclared_accesses: undeclared_vec,
        sound,
    }
}

fn actual_sets(
    actual: &ActualFootprint,
    node_labels: &BTreeMap<String, String>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut reads = BTreeSet::new();
    let mut writes = BTreeSet::new();
    for n in actual.nodes_read() {
        reads.insert(format!("node:{}", label_node(n, node_labels)));
    }
    for e in actual.edges_read() {
        reads.insert(format!("edge:{}", &hex32(&e.0)[..12]));
    }
    for a in actual.attachments_read() {
        reads.insert(format!("atom:{}", label_attachment(a, node_labels)));
    }
    for n in actual.nodes_write() {
        writes.insert(format!("node:{}", label_node(n, node_labels)));
    }
    for e in actual.edges_write() {
        writes.insert(format!("edge:{}", &hex32(&e.0)[..12]));
    }
    for a in actual.attachments_write() {
        writes.insert(format!("atom:{}", label_attachment(a, node_labels)));
    }
    (reads, writes)
}

/// Resolves a human-readable label for `id`.
#[must_use]
pub fn label_node(id: &NodeId, node_labels: &BTreeMap<String, String>) -> String {
    let key = hex32(&id.0);
    node_labels
        .get(&key)
        .cloned()
        .unwrap_or_else(|| format!("ingress:{}", &key[..10]))
}

fn label_attachment(key: &AttachmentKey, node_labels: &BTreeMap<String, String>) -> String {
    match key.owner {
        AttachmentOwner::Node(n) => label_node(&n.local_id, node_labels),
        AttachmentOwner::Edge(EdgeKey { local_id, .. }) => {
            format!("edge:{}", &hex32(&local_id.0)[..10])
        }
    }
}
