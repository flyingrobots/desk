//! Exact `echo.warp@1` and `echo.warp.atom@1` wire structs and canonical CBOR codecs.

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::CanonicalValueV1;
use warp_core::{EdgeId, NodeId, TypeId, WarpId};

use crate::error::LawpackError;
use crate::schema::MAX_CLOSURE_EDGE_TYPES;

/// `echo.warp@1.AtomQuery` / `echo.warp.atom@1.AtomQuery`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtomQuery {
    /// Target warp identifier (`warpId: Bytes<exact=32>`).
    pub warp_id: WarpId,
    /// Target node identifier (`nodeId: Bytes<exact=32>`).
    pub node_id: NodeId,
    /// Expected atom payload type identifier (`typeId: Bytes<exact=32>`).
    pub type_id: TypeId,
}

impl AtomQuery {
    /// Converts this query into its exact `echo.warp@1.AtomQuery` canonical CBOR value.
    #[must_use]
    pub fn to_canonical_value(&self) -> CanonicalValueV1 {
        cmap(vec![
            ("nodeId", CanonicalValueV1::Bytes(self.node_id.0.to_vec())),
            ("typeId", CanonicalValueV1::Bytes(self.type_id.0.to_vec())),
            ("warpId", CanonicalValueV1::Bytes(self.warp_id.0.to_vec())),
        ])
    }

    /// Parses an `echo.warp@1.AtomQuery` from its exact canonical CBOR value.
    ///
    /// # Errors
    ///
    /// Returns [`LawpackError::InvalidQuery`] if required fields are missing or malformed.
    pub fn from_canonical_value(value: &CanonicalValueV1) -> Result<Self, LawpackError> {
        let entries = exact_fields(value, &["nodeId", "typeId", "warpId"])?;
        Ok(Self {
            node_id: NodeId(req_b32(entries, "nodeId")?),
            type_id: TypeId(req_b32(entries, "typeId")?),
            warp_id: WarpId(req_b32(entries, "warpId")?),
        })
    }
}

/// `echo.warp@1.AtomBytes` / `echo.warp.atom@1.AtomBytes` (`Bytes<max=4096>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtomBytes(pub(super) Vec<u8>);

impl AtomBytes {
    /// Borrows the verified atom payload bytes (`<= 4096` B).
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Consumes this wrapper and returns the owned bytes.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    /// Converts these bytes into their canonical CBOR representation.
    #[must_use]
    pub fn to_canonical_value(&self) -> CanonicalValueV1 {
        CanonicalValueV1::Bytes(self.0.clone())
    }
}

/// `echo.warp@1.EdgeQuery`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeQuery {
    /// Target warp identifier (`warpId: Bytes<exact=32>`).
    pub warp_id: WarpId,
    /// Source node identifier (`nodeId: Bytes<exact=32>`).
    pub node_id: NodeId,
    /// Required outgoing edge type (`edgeType: Bytes<exact=32>`).
    pub edge_type: TypeId,
}

impl EdgeQuery {
    /// Converts this query into its exact `echo.warp@1.EdgeQuery` canonical CBOR value.
    #[must_use]
    pub fn to_canonical_value(&self) -> CanonicalValueV1 {
        cmap(vec![
            (
                "edgeType",
                CanonicalValueV1::Bytes(self.edge_type.0.to_vec()),
            ),
            ("nodeId", CanonicalValueV1::Bytes(self.node_id.0.to_vec())),
            ("warpId", CanonicalValueV1::Bytes(self.warp_id.0.to_vec())),
        ])
    }

    /// Parses an `echo.warp@1.EdgeQuery` from its exact canonical CBOR value.
    ///
    /// # Errors
    ///
    /// Returns [`LawpackError::InvalidQuery`] if required fields are missing or malformed.
    pub fn from_canonical_value(value: &CanonicalValueV1) -> Result<Self, LawpackError> {
        let entries = exact_fields(value, &["edgeType", "nodeId", "warpId"])?;
        Ok(Self {
            edge_type: TypeId(req_b32(entries, "edgeType")?),
            node_id: NodeId(req_b32(entries, "nodeId")?),
            warp_id: WarpId(req_b32(entries, "warpId")?),
        })
    }
}

/// Single element of `echo.warp@1.Edges` (`Record<edgeId:Bytes<exact=32>,toId:Bytes<exact=32>>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeRow {
    /// Outgoing edge identifier (`edgeId`).
    pub edge_id: EdgeId,
    /// Destination node identifier (`toId`).
    pub to_id: NodeId,
}

/// `echo.warp@1.Edges` (`List<EdgeRow, max=16>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edges(pub(super) Vec<EdgeRow>);

impl Edges {
    /// Borrows the ordered edge rows (`<= 16`, sorted by ascending `edgeId`).
    #[must_use]
    pub fn as_slice(&self) -> &[EdgeRow] {
        &self.0
    }

    /// Converts these edges into their exact `echo.warp@1.Edges` canonical CBOR value.
    #[must_use]
    pub fn to_canonical_value(&self) -> CanonicalValueV1 {
        CanonicalValueV1::Array(
            self.0
                .iter()
                .map(|row| {
                    cmap(vec![
                        ("edgeId", CanonicalValueV1::Bytes(row.edge_id.0.to_vec())),
                        ("toId", CanonicalValueV1::Bytes(row.to_id.0.to_vec())),
                    ])
                })
                .collect(),
        )
    }
}

/// `echo.warp@1.Guide` (`Record<a:U64,b:U64,followA:Bool,followB:Bool,reach:U64>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guide {
    /// Selector state register `a`.
    pub a: u64,
    /// Selector state register `b`.
    pub b: u64,
    /// Whether to expand edges from slot `0` (`edgeTypes[0]`).
    pub follow_a: bool,
    /// Whether to expand edges from slot `1` (`edgeTypes[1]`).
    pub follow_b: bool,
    /// Maximum depth reach permitted by the selector before `ClosureSelectorInsufficient`.
    pub reach: u64,
}

impl Guide {
    /// Converts this guide into its exact `echo.warp@1.Guide` canonical CBOR value.
    #[must_use]
    pub fn to_canonical_value(&self) -> CanonicalValueV1 {
        cmap(vec![
            ("a", CanonicalValueV1::Integer(i128::from(self.a))),
            ("b", CanonicalValueV1::Integer(i128::from(self.b))),
            ("followA", CanonicalValueV1::Bool(self.follow_a)),
            ("followB", CanonicalValueV1::Bool(self.follow_b)),
            ("reach", CanonicalValueV1::Integer(i128::from(self.reach))),
        ])
    }

    /// Parses an `echo.warp@1.Guide` from its exact canonical CBOR value.
    ///
    /// # Errors
    ///
    /// Returns [`LawpackError::InvalidQuery`] if fields are missing or malformed.
    pub fn from_canonical_value(value: &CanonicalValueV1) -> Result<Self, LawpackError> {
        let entries = exact_fields(value, &["a", "b", "followA", "followB", "reach"])?;
        Ok(Self {
            a: req_u64(entries, "a")?,
            b: req_u64(entries, "b")?,
            follow_a: req_bool(entries, "followA")?,
            follow_b: req_bool(entries, "followB")?,
            reach: req_u64(entries, "reach")?,
        })
    }
}

/// `echo.warp@1.NodeRow`
/// (`Record<atomBytes:Bytes<max=64>,atomType:Bytes<max=32>,nodeId:Bytes<exact=32>,nodeType:Bytes<exact=32>>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeRow {
    /// Node identifier (`nodeId`).
    pub node_id: NodeId,
    /// Node type identifier (`nodeType`).
    pub node_type: TypeId,
    /// Atom type bytes (`0` or `32` bytes).
    pub atom_type: Vec<u8>,
    /// Atom payload bytes (`<= 64` bytes).
    pub atom_bytes: Vec<u8>,
}

impl NodeRow {
    fn to_canonical_value(&self) -> CanonicalValueV1 {
        cmap(vec![
            (
                "atomBytes",
                CanonicalValueV1::Bytes(self.atom_bytes.clone()),
            ),
            ("atomType", CanonicalValueV1::Bytes(self.atom_type.clone())),
            ("nodeId", CanonicalValueV1::Bytes(self.node_id.0.to_vec())),
            (
                "nodeType",
                CanonicalValueV1::Bytes(self.node_type.0.to_vec()),
            ),
        ])
    }
}

/// `echo.warp@1.ClosureQuery`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosureQuery {
    /// Target warp identifier (`warpId`).
    pub warp_id: WarpId,
    /// Start node identifier (`nodeId`).
    pub node_id: NodeId,
    /// Ordered unique edge types to traverse (`1..=2`).
    pub edge_types: Vec<TypeId>,
    /// Requested node limit (intersected with pinned `8`).
    pub max_nodes: u64,
    /// Requested depth limit (intersected with pinned `4`).
    pub max_depth: u64,
    /// Initial traversal guide (`guide`).
    pub guide: Guide,
}

impl ClosureQuery {
    /// Converts this query into its exact `echo.warp@1.ClosureQuery` canonical CBOR value.
    #[must_use]
    pub fn to_canonical_value(&self) -> CanonicalValueV1 {
        cmap(vec![
            (
                "edgeTypes",
                CanonicalValueV1::Array(
                    self.edge_types
                        .iter()
                        .map(|et| CanonicalValueV1::Bytes(et.0.to_vec()))
                        .collect(),
                ),
            ),
            ("guide", self.guide.to_canonical_value()),
            (
                "maxDepth",
                CanonicalValueV1::Integer(i128::from(self.max_depth)),
            ),
            (
                "maxNodes",
                CanonicalValueV1::Integer(i128::from(self.max_nodes)),
            ),
            ("nodeId", CanonicalValueV1::Bytes(self.node_id.0.to_vec())),
            ("warpId", CanonicalValueV1::Bytes(self.warp_id.0.to_vec())),
        ])
    }

    /// Parses an `echo.warp@1.ClosureQuery` from its exact canonical CBOR value.
    ///
    /// # Errors
    ///
    /// Returns [`LawpackError::InvalidQuery`] if fields are missing or malformed.
    pub fn from_canonical_value(value: &CanonicalValueV1) -> Result<Self, LawpackError> {
        let entries = exact_fields(
            value,
            &[
                "edgeTypes",
                "guide",
                "maxDepth",
                "maxNodes",
                "nodeId",
                "warpId",
            ],
        )?;
        let CanonicalValueV1::Array(raw_edge_types) = req_field(entries, "edgeTypes")? else {
            return Err(LawpackError::InvalidQuery);
        };
        let mut edge_types = Vec::with_capacity(raw_edge_types.len());
        for item in raw_edge_types {
            let CanonicalValueV1::Bytes(raw) = item else {
                return Err(LawpackError::InvalidQuery);
            };
            let arr: [u8; 32] = raw
                .as_slice()
                .try_into()
                .map_err(|_| LawpackError::InvalidQuery)?;
            let ty = TypeId(arr);
            if edge_types.len() >= MAX_CLOSURE_EDGE_TYPES || edge_types.contains(&ty) {
                return Err(LawpackError::InvalidQuery);
            }
            edge_types.push(ty);
        }
        if edge_types.is_empty() {
            return Err(LawpackError::InvalidQuery);
        }
        Ok(Self {
            edge_types,
            guide: Guide::from_canonical_value(req_field(entries, "guide")?)?,
            max_depth: req_u64(entries, "maxDepth")?,
            max_nodes: req_u64(entries, "maxNodes")?,
            node_id: NodeId(req_b32(entries, "nodeId")?),
            warp_id: WarpId(req_b32(entries, "warpId")?),
        })
    }
}

/// Single edge entry inside `echo.warp@1.Closure.edges`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClosureEdgeRow {
    /// Source occurrence index (`from`).
    pub from: u64,
    /// Index into `ClosureQuery.edge_types` (`slot`).
    pub slot: u64,
    /// Traversed edge identifier (`edgeId`).
    pub edge_id: EdgeId,
    /// Materialized destination node index in `Closure.nodes` (`node`).
    pub node: u64,
}

impl ClosureEdgeRow {
    fn to_canonical_value(self) -> CanonicalValueV1 {
        cmap(vec![
            ("edgeId", CanonicalValueV1::Bytes(self.edge_id.0.to_vec())),
            ("from", CanonicalValueV1::Integer(i128::from(self.from))),
            ("node", CanonicalValueV1::Integer(i128::from(self.node))),
            ("slot", CanonicalValueV1::Integer(i128::from(self.slot))),
        ])
    }
}

/// Single occurrence entry inside `echo.warp@1.Closure.occurrences`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClosureOccurrenceRow {
    /// Materialized node index in `Closure.nodes` (`node`).
    pub node: u64,
    /// Arriving edge index in `Closure.edges` (`edge`, `0` for root).
    pub edge: u64,
    /// Traversal depth from start node (`depth`).
    pub depth: u64,
    /// Guide assigned by the selector (`guide`).
    pub guide: Guide,
}

impl ClosureOccurrenceRow {
    fn to_canonical_value(self) -> CanonicalValueV1 {
        cmap(vec![
            ("depth", CanonicalValueV1::Integer(i128::from(self.depth))),
            ("edge", CanonicalValueV1::Integer(i128::from(self.edge))),
            ("guide", self.guide.to_canonical_value()),
            ("node", CanonicalValueV1::Integer(i128::from(self.node))),
        ])
    }
}

/// `echo.warp@1.Closure` (`Record<edges, nodes, occurrences>`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closure {
    /// Distinct materialized nodes (`<= 8`).
    pub nodes: Vec<NodeRow>,
    /// Observed edge traversals (`<= 12`).
    pub edges: Vec<ClosureEdgeRow>,
    /// Selected breadth-first occurrences (`<= 12`).
    pub occurrences: Vec<ClosureOccurrenceRow>,
}

impl Closure {
    /// Converts this closure into its exact `echo.warp@1.Closure` canonical CBOR value.
    #[must_use]
    pub fn to_canonical_value(&self) -> CanonicalValueV1 {
        cmap(vec![
            (
                "edges",
                CanonicalValueV1::Array(
                    self.edges
                        .iter()
                        .copied()
                        .map(ClosureEdgeRow::to_canonical_value)
                        .collect(),
                ),
            ),
            (
                "nodes",
                CanonicalValueV1::Array(
                    self.nodes.iter().map(NodeRow::to_canonical_value).collect(),
                ),
            ),
            (
                "occurrences",
                CanonicalValueV1::Array(
                    self.occurrences
                        .iter()
                        .copied()
                        .map(ClosureOccurrenceRow::to_canonical_value)
                        .collect(),
                ),
            ),
        ])
    }
}

/// Candidate offered to a closure selector (matching Echo's `Closure.edict` `Candidate`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosureCandidate {
    /// Parent occurrence guide.
    pub guide: Guide,
    /// Candidate depth (`parent.depth + 1`).
    pub depth: u64,
    /// Edge-type slot index (`0` or `1`).
    pub slot: u64,
    /// Parent node row.
    pub parent: NodeRow,
    /// Child node row.
    pub child: NodeRow,
}

/// Decision returned by a closure selector (matching Echo's `Closure.edict` `Decision`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClosureDecision {
    /// Whether to expand this candidate as a new occurrence.
    pub expand: bool,
    /// Guide assigned to the new occurrence.
    pub guide: Guide,
    /// `false` yields `ClosureStorageMalformed`.
    pub well_formed: bool,
    /// `false` yields `ClosureSelectorInsufficient`.
    pub sufficient: bool,
}

/// Default closure selector matching Echo's `lawpacks/echo.warp@1/witness/Closure.edict` verbatim.
#[must_use]
pub const fn default_closure_selector(candidate: &ClosureCandidate) -> ClosureDecision {
    let follow_a = candidate.guide.follow_a && candidate.slot == 0;
    let follow_b = candidate.guide.follow_b && candidate.slot == 1;
    let next = Guide {
        a: candidate.guide.a,
        b: candidate.guide.b,
        follow_a,
        follow_b,
        reach: candidate.guide.reach,
    };
    let expand = follow_a || follow_b;
    let sufficient = !(expand && candidate.depth > candidate.guide.reach);
    ClosureDecision {
        expand,
        guide: next,
        well_formed: true,
        sufficient,
    }
}

fn cmap(entries: Vec<(&str, CanonicalValueV1)>) -> CanonicalValueV1 {
    CanonicalValueV1::Map(
        entries
            .into_iter()
            .map(|(k, v)| (CanonicalValueV1::Text(k.to_owned()), v))
            .collect(),
    )
}

fn exact_fields<'a>(
    value: &'a CanonicalValueV1,
    names: &[&str],
) -> Result<&'a [(CanonicalValueV1, CanonicalValueV1)], LawpackError> {
    let CanonicalValueV1::Map(entries) = value else {
        return Err(LawpackError::InvalidQuery);
    };
    if entries.len() != names.len() {
        return Err(LawpackError::InvalidQuery);
    }
    for name in names {
        let _ = req_field(entries, name)?;
    }
    Ok(entries)
}

fn req_field<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    name: &str,
) -> Result<&'a CanonicalValueV1, LawpackError> {
    entries
        .iter()
        .find_map(|(k, v)| match k {
            CanonicalValueV1::Text(key) if key == name => Some(v),
            _ => None,
        })
        .ok_or(LawpackError::InvalidQuery)
}

fn req_b32(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    name: &str,
) -> Result<[u8; 32], LawpackError> {
    let CanonicalValueV1::Bytes(bytes) = req_field(entries, name)? else {
        return Err(LawpackError::InvalidQuery);
    };
    bytes
        .as_slice()
        .try_into()
        .map_err(|_| LawpackError::InvalidQuery)
}

fn req_u64(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    name: &str,
) -> Result<u64, LawpackError> {
    let CanonicalValueV1::Integer(value) = req_field(entries, name)? else {
        return Err(LawpackError::InvalidQuery);
    };
    u64::try_from(*value).map_err(|_| LawpackError::InvalidQuery)
}

fn req_bool(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    name: &str,
) -> Result<bool, LawpackError> {
    let CanonicalValueV1::Bool(value) = req_field(entries, name)? else {
        return Err(LawpackError::InvalidQuery);
    };
    Ok(*value)
}
