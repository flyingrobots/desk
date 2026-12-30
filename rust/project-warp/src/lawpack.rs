//! Read-only host bindings conforming strictly to Echo's pinned `echo.warp@1` and
//! `echo.warp.atom@1` lawpacks (`flyingrobots/echo#1728`).
//!
//! Neither view exposes mutation methods or non-lawpack helpers such as `resolvePath`.
//! Read-scope enforcement runs before store lookup so out-of-scope queries return an opaque
//! [`LawpackError::FootprintLawViolation`] without leaking existence or deterministic node IDs.

#![deny(clippy::arithmetic_side_effects)]

mod closure;
mod wire;

use std::collections::BTreeSet;

use warp_core::{AttachmentValue, GraphStore, NodeId, TypeId};

use crate::error::LawpackError;
use crate::schema::{
    BUDGET_CEILING_READ_BYTES, MAX_ATOM_BYTES, MAX_EDGE_SCANS, MAX_OUTGOING_EDGES, MAX_READS,
};

pub use self::wire::{
    AtomBytes, AtomQuery, Closure, ClosureCandidate, ClosureDecision, ClosureEdgeRow,
    ClosureOccurrenceRow, ClosureQuery, EdgeQuery, EdgeRow, Edges, Guide, NodeRow,
    default_closure_selector,
};

/// Fixed per-lookup metadata charge matching `warp_core::edict_effects::EffectRangeReadSession`.
pub(super) const METADATA_READ_BYTES: u64 = 64;
/// Fixed per-edge scan charge matching `warp_core::edict_effects::EffectRangeReadSession`.
const EDGE_SCAN_READ_BYTES: u64 = 64;

/// Explicit host-supplied read scope and typed footprint permissions.
///
/// An empty `allowed_node_ids` set denies ALL node access, including the project root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadScope {
    /// Explicit set of node IDs this caller is permitted to observe (no implicit root exemption).
    pub allowed_node_ids: BTreeSet<NodeId>,
    /// Permitted node types (`footprintLaw.read_node_types`).
    pub allowed_node_types: BTreeSet<TypeId>,
    /// Permitted outgoing edge types (`footprintLaw.range_edge_types`).
    pub allowed_edge_types: BTreeSet<TypeId>,
    /// Permitted atom types (`footprintLaw.atom_types`).
    pub allowed_atom_types: BTreeSet<TypeId>,
}

/// Cumulative resource usage tracked across one read-only lawpack session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BudgetUsage {
    /// Distinct read operations charged (`<= 64`).
    pub reads: u64,
    /// Cumulative outgoing edge bucket entries inspected (`<= 64`).
    pub edge_scans: u64,
    /// Cumulative read bytes charged (`<= 65536`).
    pub read_bytes: u64,
    /// Cumulative write bytes charged (always `0`).
    pub write_bytes: u64,
}

impl BudgetUsage {
    pub(super) fn charge_read(&mut self, read_bytes: u64) -> Result<(), LawpackError> {
        let next_reads = self
            .reads
            .checked_add(1)
            .ok_or(LawpackError::BudgetExceeded)?;
        if next_reads > MAX_READS {
            return Err(LawpackError::BudgetExceeded);
        }
        let next_bytes = self
            .read_bytes
            .checked_add(read_bytes)
            .ok_or(LawpackError::BudgetExceeded)?;
        if next_bytes > BUDGET_CEILING_READ_BYTES {
            return Err(LawpackError::BudgetExceeded);
        }
        self.reads = next_reads;
        self.read_bytes = next_bytes;
        Ok(())
    }

    pub(super) fn charge_bytes(&mut self, read_bytes: u64) -> Result<(), LawpackError> {
        let next_bytes = self
            .read_bytes
            .checked_add(read_bytes)
            .ok_or(LawpackError::BudgetExceeded)?;
        if next_bytes > BUDGET_CEILING_READ_BYTES {
            return Err(LawpackError::BudgetExceeded);
        }
        self.read_bytes = next_bytes;
        Ok(())
    }

    pub(super) fn charge_edge_scan(
        &mut self,
        bucket_len: u64,
        scan_bound_err: LawpackError,
    ) -> Result<(), LawpackError> {
        let next_scans = self
            .edge_scans
            .checked_add(bucket_len)
            .ok_or(scan_bound_err)?;
        if next_scans > MAX_EDGE_SCANS {
            return Err(scan_bound_err);
        }
        let scan_bytes = bucket_len
            .checked_mul(EDGE_SCAN_READ_BYTES)
            .ok_or(LawpackError::BudgetExceeded)?;
        self.charge_bytes(scan_bytes)?;
        self.edge_scans = next_scans;
        Ok(())
    }
}

/// Read-only `echo.warp@1` lawpack view bound to one immutable `warp_core::GraphStore` snapshot.
pub struct EchoWarpLawpackView<'a> {
    store: &'a GraphStore,
    scope: ReadScope,
    usage: BudgetUsage,
}

impl<'a> EchoWarpLawpackView<'a> {
    /// Binds a new read-only `echo.warp@1` lawpack view with explicit read scope.
    #[must_use]
    pub fn new(store: &'a GraphStore, scope: ReadScope) -> Self {
        Self {
            store,
            scope,
            usage: BudgetUsage::default(),
        }
    }

    /// Returns the cumulative resource usage charged so far in this session.
    #[must_use]
    pub const fn budget_usage(&self) -> BudgetUsage {
        self.usage
    }

    /// `echo.warp@1.readAtom` (`echo.dpo@2.node-atom-read`).
    ///
    /// # Errors
    ///
    /// Returns [`LawpackError`] on scope violation, budget exhaustion, or pinned atom obstructions.
    pub fn read_atom(&mut self, query: &AtomQuery) -> Result<AtomBytes, LawpackError> {
        if !self.scope.allowed_node_ids.contains(&query.node_id)
            || !self.scope.allowed_atom_types.contains(&query.type_id)
        {
            return Err(LawpackError::FootprintLawViolation);
        }
        if query.warp_id != self.store.warp_id() {
            return Err(LawpackError::UnreachableWarp);
        }

        let mut candidate_usage = self.usage;
        candidate_usage.charge_read(METADATA_READ_BYTES)?;

        let Some(node) = self.store.node(&query.node_id) else {
            self.usage = candidate_usage;
            return Err(LawpackError::AtomMissing);
        };
        if !self.scope.allowed_node_types.contains(&node.ty) {
            return Err(LawpackError::FootprintLawViolation);
        }

        candidate_usage.charge_bytes(METADATA_READ_BYTES)?;
        let Some(attachment) = self.store.node_attachment(&query.node_id) else {
            self.usage = candidate_usage;
            return Err(LawpackError::AtomMissing);
        };
        let AttachmentValue::Atom(atom) = attachment else {
            self.usage = candidate_usage;
            return Err(LawpackError::AtomRequired);
        };
        if !self.scope.allowed_atom_types.contains(&atom.type_id) {
            return Err(LawpackError::FootprintLawViolation);
        }
        if atom.type_id != query.type_id {
            self.usage = candidate_usage;
            return Err(LawpackError::AtomTypeMismatch);
        }
        if atom.bytes.len() > MAX_ATOM_BYTES {
            self.usage = candidate_usage;
            return Err(LawpackError::AtomByteBoundExceeded);
        }
        let payload_len =
            u64::try_from(atom.bytes.len()).map_err(|_| LawpackError::BudgetExceeded)?;
        candidate_usage.charge_bytes(payload_len)?;
        self.usage = candidate_usage;
        Ok(AtomBytes(atom.bytes.to_vec()))
    }

    /// `echo.warp@1.outgoingEdges` (`echo.dpo@2.outgoing-edge-read`).
    ///
    /// # Errors
    ///
    /// Returns [`LawpackError`] on scope violation, budget exhaustion, missing source, or edge/scan
    /// bound obstructions.
    pub fn outgoing_edges(&mut self, query: &EdgeQuery) -> Result<Edges, LawpackError> {
        if !self.scope.allowed_node_ids.contains(&query.node_id)
            || !self.scope.allowed_edge_types.contains(&query.edge_type)
        {
            return Err(LawpackError::FootprintLawViolation);
        }
        if query.warp_id != self.store.warp_id() {
            return Err(LawpackError::UnreachableWarp);
        }

        let mut candidate_usage = self.usage;
        candidate_usage.charge_read(METADATA_READ_BYTES)?;

        let Some(node) = self.store.node(&query.node_id) else {
            self.usage = candidate_usage;
            return Err(LawpackError::EdgeSourceMissing);
        };
        if !self.scope.allowed_node_types.contains(&node.ty) {
            return Err(LawpackError::FootprintLawViolation);
        }

        let bucket = self.store.edges_from(&query.node_id);
        let bucket_len = u64::try_from(bucket.len()).map_err(|_| LawpackError::BudgetExceeded)?;
        candidate_usage.charge_edge_scan(bucket_len, LawpackError::EdgeScanBoundExceeded)?;

        let mut rows: Vec<EdgeRow> = bucket
            .filter(|edge| edge.ty == query.edge_type)
            .map(|edge| EdgeRow {
                edge_id: edge.id,
                to_id: edge.to,
            })
            .collect();
        rows.sort_unstable_by_key(|row| row.edge_id);

        for row in &rows {
            if !self.scope.allowed_node_ids.contains(&row.to_id) {
                return Err(LawpackError::FootprintLawViolation);
            }
            if let Some(target) = self.store.node(&row.to_id)
                && !self.scope.allowed_node_types.contains(&target.ty)
            {
                return Err(LawpackError::FootprintLawViolation);
            }
        }
        if rows.len() > MAX_OUTGOING_EDGES {
            self.usage = candidate_usage;
            return Err(LawpackError::EdgeBoundExceeded);
        }

        self.usage = candidate_usage;
        Ok(Edges(rows))
    }

    /// `echo.warp@1.closure` (`echo.dpo@2.closure-read`).
    ///
    /// # Errors
    ///
    /// Returns [`LawpackError`] on scope violation, budget exhaustion, missing start, or closure
    /// bound/selector/storage obstructions.
    pub fn closure<F>(&mut self, query: &ClosureQuery, selector: F) -> Result<Closure, LawpackError>
    where
        F: FnMut(&ClosureCandidate) -> ClosureDecision,
    {
        closure::run_closure(self.store, &self.scope, &mut self.usage, query, selector)
    }
}

/// Companion strictly atom-only `echo.warp.atom@1` lawpack view (omits `graphReads`,
/// `outgoingEdges`, and `closure`).
pub struct EchoWarpAtomLawpackView<'a> {
    inner: EchoWarpLawpackView<'a>,
}

impl<'a> EchoWarpAtomLawpackView<'a> {
    /// Binds a new read-only `echo.warp.atom@1` lawpack view with explicit read scope.
    #[must_use]
    pub fn new(store: &'a GraphStore, scope: ReadScope) -> Self {
        Self {
            inner: EchoWarpLawpackView::new(store, scope),
        }
    }

    /// Returns the cumulative resource usage charged so far in this session.
    #[must_use]
    pub const fn budget_usage(&self) -> BudgetUsage {
        self.inner.budget_usage()
    }

    /// `echo.warp.atom@1.readAtom` (`echo.dpo@2.node-atom-read`).
    ///
    /// # Errors
    ///
    /// Returns [`LawpackError`] on scope violation, budget exhaustion, or pinned atom obstructions.
    pub fn read_atom(&mut self, query: &AtomQuery) -> Result<AtomBytes, LawpackError> {
        self.inner.read_atom(query)
    }
}
