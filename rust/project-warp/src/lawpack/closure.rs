//! Bounded guided breadth-first closure traversal conforming to `echo.warp@1.closure`.

#![deny(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;

use warp_core::{AttachmentValue, GraphStore, NodeId, TypeId};

use super::wire::{
    Closure, ClosureCandidate, ClosureDecision, ClosureEdgeRow, ClosureOccurrenceRow, ClosureQuery,
    EdgeRow, Guide, NodeRow,
};
use super::{BudgetUsage, METADATA_READ_BYTES, ReadScope};
use crate::error::LawpackError;
use crate::schema::{
    MAX_CLOSURE_DEPTH, MAX_CLOSURE_EDGE_TYPES, MAX_CLOSURE_EDGES, MAX_CLOSURE_NODE_ATOM_BYTES,
    MAX_CLOSURE_NODES, MAX_CLOSURE_OCCURRENCES,
};

#[derive(Clone, Copy)]
struct PendingOccurrence {
    node: usize,
    depth: u64,
    guide: Guide,
}

struct ClosureWalk<'a> {
    store: &'a GraphStore,
    scope: &'a ReadScope,
    usage: &'a mut BudgetUsage,
    max_nodes: usize,
    known: BTreeMap<NodeId, usize>,
    nodes: Vec<NodeRow>,
    edges: Vec<ClosureEdgeRow>,
    occurrences: Vec<ClosureOccurrenceRow>,
    pending: Vec<PendingOccurrence>,
}

pub(super) fn run_closure<F>(
    store: &GraphStore,
    scope: &ReadScope,
    usage: &mut BudgetUsage,
    query: &ClosureQuery,
    mut selector: F,
) -> Result<Closure, LawpackError>
where
    F: FnMut(&ClosureCandidate) -> ClosureDecision,
{
    validate_closure_edge_types(&query.edge_types)?;
    if !scope.allowed_node_ids.contains(&query.node_id) {
        return Err(LawpackError::FootprintLawViolation);
    }
    for edge_type in &query.edge_types {
        if !scope.allowed_edge_types.contains(edge_type) {
            return Err(LawpackError::FootprintLawViolation);
        }
    }
    if query.warp_id != store.warp_id() {
        return Err(LawpackError::UnreachableWarp);
    }

    let max_nodes_u64 = query
        .max_nodes
        .min(u64::try_from(MAX_CLOSURE_NODES).unwrap_or(u64::MAX));
    let max_nodes = usize::try_from(max_nodes_u64).unwrap_or(MAX_CLOSURE_NODES);
    let max_depth = query.max_depth.min(MAX_CLOSURE_DEPTH);

    let mut candidate_usage = *usage;
    let outcome = execute_closure_walk(
        store,
        scope,
        &mut candidate_usage,
        query,
        max_nodes,
        max_depth,
        &mut selector,
    );
    *usage = candidate_usage;
    outcome
}

fn execute_closure_walk<F>(
    store: &GraphStore,
    scope: &ReadScope,
    usage: &mut BudgetUsage,
    query: &ClosureQuery,
    max_nodes: usize,
    max_depth: u64,
    selector: &mut F,
) -> Result<Closure, LawpackError>
where
    F: FnMut(&ClosureCandidate) -> ClosureDecision,
{
    let mut walk = ClosureWalk {
        store,
        scope,
        usage,
        max_nodes,
        known: BTreeMap::new(),
        nodes: Vec::new(),
        edges: Vec::new(),
        occurrences: Vec::new(),
        pending: Vec::new(),
    };

    let root_idx = walk.materialize(query.node_id, false)?;
    walk.push_occurrence(root_idx, 0, 0, query.guide)?;

    let mut next: usize = 0;
    while let Some(current) = walk.pending.get(next).copied() {
        let parent_row = walk
            .nodes
            .get(current.node)
            .cloned()
            .ok_or(LawpackError::ClosureStorageMalformed)?;
        let parent_id = parent_row.node_id;

        for (slot_idx, &edge_type) in query.edge_types.iter().enumerate() {
            let matching = walk.scan_edges(parent_id, edge_type)?;
            for edge in matching {
                if walk.edges.len() >= MAX_CLOSURE_EDGES {
                    return Err(LawpackError::ClosureWorkBoundExceeded);
                }
                let child_idx = walk.materialize(edge.to_id, true)?;
                let via = walk.edges.len();
                walk.edges.push(ClosureEdgeRow {
                    from: usize_to_u64(next)?,
                    slot: usize_to_u64(slot_idx)?,
                    edge_id: edge.edge_id,
                    node: usize_to_u64(child_idx)?,
                });
                let child_row = walk
                    .nodes
                    .get(child_idx)
                    .cloned()
                    .ok_or(LawpackError::ClosureStorageMalformed)?;
                let next_depth = current
                    .depth
                    .checked_add(1)
                    .ok_or(LawpackError::ClosureDepthBoundExceeded)?;
                let decision = selector(&ClosureCandidate {
                    guide: current.guide,
                    depth: next_depth,
                    slot: usize_to_u64(slot_idx)?,
                    parent: parent_row.clone(),
                    child: child_row,
                });
                if !decision.well_formed {
                    return Err(LawpackError::ClosureStorageMalformed);
                }
                if !decision.sufficient {
                    return Err(LawpackError::ClosureSelectorInsufficient);
                }
                if !decision.expand {
                    continue;
                }
                if next_depth > max_depth {
                    return Err(LawpackError::ClosureDepthBoundExceeded);
                }
                walk.push_occurrence(child_idx, via, next_depth, decision.guide)?;
            }
        }
        next = next
            .checked_add(1)
            .ok_or(LawpackError::ClosureWorkBoundExceeded)?;
    }

    Ok(Closure {
        nodes: walk.nodes,
        edges: walk.edges,
        occurrences: walk.occurrences,
    })
}

impl ClosureWalk<'_> {
    fn materialize(&mut self, node_id: NodeId, has_referrer: bool) -> Result<usize, LawpackError> {
        if !self.scope.allowed_node_ids.contains(&node_id) {
            return Err(LawpackError::FootprintLawViolation);
        }
        if let Some(&idx) = self.known.get(&node_id) {
            return Ok(idx);
        }
        if self.nodes.len() >= self.max_nodes {
            return Err(LawpackError::ClosureNodeBoundExceeded);
        }
        self.usage.charge_read(METADATA_READ_BYTES)?;

        let Some(node) = self.store.node(&node_id) else {
            return Err(if has_referrer {
                LawpackError::ClosureStorageMalformed
            } else {
                LawpackError::ClosureStartMissing
            });
        };
        if !self.scope.allowed_node_types.contains(&node.ty) {
            return Err(LawpackError::FootprintLawViolation);
        }

        self.usage.charge_bytes(METADATA_READ_BYTES)?;
        let (atom_type, atom_bytes) = match self.store.node_attachment(&node_id) {
            None => (Vec::new(), Vec::new()),
            Some(AttachmentValue::Descend(_)) => return Err(LawpackError::ClosureStorageMalformed),
            Some(AttachmentValue::Atom(atom)) => {
                if !self.scope.allowed_atom_types.contains(&atom.type_id) {
                    return Err(LawpackError::FootprintLawViolation);
                }
                if atom.bytes.len() > MAX_CLOSURE_NODE_ATOM_BYTES {
                    return Err(LawpackError::ClosureStorageMalformed);
                }
                let payload_len = usize_to_u64(atom.bytes.len())?;
                self.usage.charge_bytes(payload_len)?;
                (atom.type_id.0.to_vec(), atom.bytes.to_vec())
            }
        };

        let position = self.nodes.len();
        self.known.insert(node_id, position);
        self.nodes.push(NodeRow {
            node_id,
            node_type: node.ty,
            atom_type,
            atom_bytes,
        });
        Ok(position)
    }

    fn scan_edges(
        &mut self,
        from: NodeId,
        edge_type: TypeId,
    ) -> Result<Vec<EdgeRow>, LawpackError> {
        self.usage.charge_read(METADATA_READ_BYTES)?;
        let bucket = self.store.edges_from(&from);
        let bucket_len = usize_to_u64(bucket.len())?;
        self.usage
            .charge_edge_scan(bucket_len, LawpackError::ClosureScanBoundExceeded)?;
        let mut rows: Vec<EdgeRow> = bucket
            .filter(|edge| edge.ty == edge_type)
            .map(|edge| EdgeRow {
                edge_id: edge.id,
                to_id: edge.to,
            })
            .collect();
        rows.sort_unstable_by_key(|row| row.edge_id);
        Ok(rows)
    }

    fn push_occurrence(
        &mut self,
        node: usize,
        edge: usize,
        depth: u64,
        guide: Guide,
    ) -> Result<(), LawpackError> {
        if self.occurrences.len() >= MAX_CLOSURE_OCCURRENCES {
            return Err(LawpackError::ClosureWorkBoundExceeded);
        }
        self.occurrences.push(ClosureOccurrenceRow {
            node: usize_to_u64(node)?,
            edge: usize_to_u64(edge)?,
            depth,
            guide,
        });
        self.pending.push(PendingOccurrence { node, depth, guide });
        Ok(())
    }
}

fn validate_closure_edge_types(edge_types: &[TypeId]) -> Result<(), LawpackError> {
    if edge_types.is_empty() || edge_types.len() > MAX_CLOSURE_EDGE_TYPES {
        return Err(LawpackError::InvalidQuery);
    }
    if let [first, second] = edge_types
        && first == second
    {
        return Err(LawpackError::InvalidQuery);
    }
    Ok(())
}

fn usize_to_u64(value: usize) -> Result<u64, LawpackError> {
    u64::try_from(value).map_err(|_| LawpackError::BudgetExceeded)
}
