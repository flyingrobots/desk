//! Typed error enums for Desk Project WARP validation, canonical atoms, Echo kernel rewrites,
//! and pinned `echo.warp@1` / `echo.warp.atom@1` lawpack reads.

use std::fmt;

use desk_host_confinement::ConfinementError;
use echo_edict_canonical::CanonicalValueError;

use crate::validation::VirtualPath;

/// Failure validating Desk canonical identifiers, virtual paths, media types, or integer encodings.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValidationError {
    /// Project name violates `TOOL_NAME` (`^[a-z][a-z0-9-]{0,31}$`).
    InvalidProjectName {
        /// Reason the project name was rejected.
        reason: &'static str,
    },
    /// Virtual path violates `std-files` canonical path rules.
    InvalidVirtualPath {
        /// Reason the virtual path was rejected.
        reason: &'static str,
    },
    /// Media type is not a canonical RFC 6838 `type/subtype`.
    InvalidMediaType {
        /// Reason the media type was rejected.
        reason: &'static str,
    },
    /// Actor handle is empty, overlong, or contains control characters.
    InvalidActorId {
        /// Reason the actor identifier was rejected.
        reason: &'static str,
    },
    /// Numeric boundary input used negative zero (`-0`) or non-canonical integer text.
    NegativeZeroRejected,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProjectName { reason } => write!(f, "invalid project name: {reason}"),
            Self::InvalidVirtualPath { reason } => write!(f, "invalid virtual path: {reason}"),
            Self::InvalidMediaType { reason } => write!(f, "invalid media type: {reason}"),
            Self::InvalidActorId { reason } => write!(f, "invalid actor identifier: {reason}"),
            Self::NegativeZeroRejected => f.write_str("negative zero (-0) is rejected"),
        }
    }
}

impl std::error::Error for ValidationError {}

/// Failure encoding or decoding canonical CBOR (`edict.canonical-cbor/v1`) Project atoms.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AtomError {
    /// Underlying `edict.canonical-cbor/v1` encoding or decoding failed.
    CanonicalCbor(CanonicalValueError),
    /// Decoded atom failed structural or domain schema validation.
    InvalidSchema {
        /// Schema boundary that rejected the atom.
        context: &'static str,
        /// Stable factual detail.
        detail: String,
    },
    /// Encoded atom exceeded its pinned byte bound (`64` B for headers, `4096` B for atoms).
    ByteBoundExceeded {
        /// Observed byte length.
        observed: usize,
        /// Pinned maximum byte length.
        limit: usize,
    },
    /// Embedded domain field failed canonical Desk validation.
    Validation(ValidationError),
}

impl fmt::Display for AtomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CanonicalCbor(err) => write!(f, "canonical cbor error: {err}"),
            Self::InvalidSchema { context, detail } => {
                write!(f, "invalid atom schema at {context}: {detail}")
            }
            Self::ByteBoundExceeded { observed, limit } => {
                write!(f, "atom byte length {observed} exceeds limit {limit}")
            }
            Self::Validation(err) => write!(f, "atom validation failed: {err}"),
        }
    }
}

impl std::error::Error for AtomError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CanonicalCbor(err) => Some(err),
            Self::Validation(err) => Some(err),
            Self::InvalidSchema { .. } | Self::ByteBoundExceeded { .. } => None,
        }
    }
}

impl From<CanonicalValueError> for AtomError {
    fn from(value: CanonicalValueError) -> Self {
        Self::CanonicalCbor(value)
    }
}

impl From<ValidationError> for AtomError {
    fn from(value: ValidationError) -> Self {
        Self::Validation(value)
    }
}

/// Failure executing a Project WARP graph rewrite through Echo's `warp-core` engine.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum KernelError {
    /// Canonical atom encoding/decoding failed.
    Atom(AtomError),
    /// Revision number must be `>= 1` and monotonic over its parent.
    InvalidRevision {
        /// Observed revision number.
        revision: u64,
        /// Stable factual detail.
        detail: &'static str,
    },
    /// Payload bytes exceeded the pinned `echo.warp@1.AtomBytes` ceiling (`4096` B).
    PayloadTooLarge {
        /// Observed payload byte length.
        observed: usize,
        /// Pinned maximum byte length.
        limit: usize,
    },
    /// Declared parent revision node does not exist in the project graph.
    MissingParentRevision,
    /// Declared parent node is not a valid revision node (`AgentAttachment` or `ProjectedFile`)
    /// with a canonical `RevisionNodeHeader`.
    InvalidParentRevision {
        /// Stable factual detail.
        detail: &'static str,
    },
    /// Payload atom type must be either `TY_ATOM_CBOR` or `TY_ATOM_RAW`.
    UnsupportedPayloadAtomType,
    /// Echo content-addressing rejected duplicate outgoing edges.
    DuplicateOutgoingEdge,
    /// Echo engine or worldline state rejected the transition.
    Engine {
        /// Failing Echo boundary stage.
        stage: &'static str,
        /// Stable diagnostic detail.
        detail: String,
    },
    /// Observed execution footprint did not match `RecordedAndEnforced`.
    FootprintNotEnforced,
    /// Rewrite or mutation attempt targeted a read-only projected file node or active projected path.
    ReadOnlyProjectedFileMutationRejected {
        /// Stable factual detail.
        detail: &'static str,
    },
    /// EINT rewrite ingress specified an unrecognized command operation ID.
    UnknownRewriteOp {
        /// Unrecognized EINT operation identifier.
        op_id: u32,
    },
    /// Persisted Echo `WorldlineState` failed Desk Project root/header validation on reconstruction.
    InvalidProjectState {
        /// Stable factual detail.
        detail: &'static str,
    },
}

impl fmt::Display for KernelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Atom(err) => write!(f, "project atom error: {err}"),
            Self::InvalidRevision { revision, detail } => {
                write!(f, "invalid revision {revision}: {detail}")
            }
            Self::PayloadTooLarge { observed, limit } => {
                write!(f, "payload length {observed} exceeds pinned limit {limit}")
            }
            Self::MissingParentRevision => f.write_str("parent revision node is missing"),
            Self::InvalidParentRevision { detail } => {
                write!(f, "invalid parent revision node: {detail}")
            }
            Self::UnsupportedPayloadAtomType => f.write_str(
                "payload atom type must be desk/project/atom.cbor.v1 or desk/project/atom.raw.v1",
            ),
            Self::DuplicateOutgoingEdge => f.write_str("duplicate outgoing edge on content node"),
            Self::Engine { stage, detail } => write!(f, "echo engine failure at {stage}: {detail}"),
            Self::FootprintNotEnforced => {
                f.write_str("echo rule execution footprint was not recorded and enforced")
            }
            Self::ReadOnlyProjectedFileMutationRejected { detail } => {
                write!(f, "read-only projected file mutation rejected: {detail}")
            }
            Self::UnknownRewriteOp { op_id } => {
                write!(f, "unknown project rewrite operation id 0x{op_id:08x}")
            }
            Self::InvalidProjectState { detail } => {
                write!(f, "invalid persisted project worldline state: {detail}")
            }
        }
    }
}

impl std::error::Error for KernelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Atom(err) => Some(err),
            _ => None,
        }
    }
}

impl From<AtomError> for KernelError {
    fn from(value: AtomError) -> Self {
        Self::Atom(value)
    }
}

/// Pinned `echo.warp@1` and `echo.warp.atom@1` read-only lawpack error taxonomy.
///
/// Every variant maps 1:1 to Echo's `EffectRangeReadError` or `echo.warp@1` obstructions.
/// [`Self::FootprintLawViolation`] intentionally carries no node ID, existence hint, or target
/// detail so out-of-scope queries never act as an existence or deterministic-ID oracle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LawpackError {
    /// Target node, edge type, node type, or atom type is outside the admitted read scope /
    /// footprint law (`EffectRangeReadError::FootprintLawViolation`).
    FootprintLawViolation,
    /// Cumulative reads (`64`), edge scans (`64`), or read bytes (`65536`) exceeded the pinned
    /// budget ceiling (`EffectRangeReadError::BudgetExceeded`).
    BudgetExceeded,
    /// Requested `warpId` is unreachable from the bound project root
    /// (`EffectRangeReadError::UnreachableWarp`).
    UnreachableWarp,
    /// `echo.warp@1.AtomMissing` / `echo.warp.atom@1.AtomMissing`.
    AtomMissing,
    /// `echo.warp@1.AtomTypeMismatch` / `echo.warp.atom@1.AtomTypeMismatch`.
    AtomTypeMismatch,
    /// `echo.warp@1.AtomRequired` / `echo.warp.atom@1.AtomRequired` (e.g. portal descent).
    AtomRequired,
    /// `echo.warp@1.AtomByteBoundExceeded` / `echo.warp.atom@1.AtomByteBoundExceeded` (`> 4096` B).
    AtomByteBoundExceeded,
    /// `echo.warp@1.EdgeSourceMissing` — source `nodeId` is in scope but absent from the store.
    EdgeSourceMissing,
    /// `echo.warp@1.EdgeBoundExceeded` — matching outgoing edges exceed `16`.
    EdgeBoundExceeded,
    /// `echo.warp@1.EdgeScanBoundExceeded` — scanned bucket edges exceed `maxEdgeScans` (`64`).
    EdgeScanBoundExceeded,
    /// `echo.warp@1.ClosureStartMissing` — closure start `nodeId` is in scope but absent.
    ClosureStartMissing,
    /// `echo.warp@1.ClosureNodeBoundExceeded` — materialized nodes exceed `min(maxNodes, 8)`.
    ClosureNodeBoundExceeded,
    /// `echo.warp@1.ClosureDepthBoundExceeded` — expanded depth exceeds `min(maxDepth, 4)`.
    ClosureDepthBoundExceeded,
    /// `echo.warp@1.ClosureScanBoundExceeded` — scanned edges exceed `maxEdgeScans` (`64`).
    ClosureScanBoundExceeded,
    /// `echo.warp@1.ClosureWorkBoundExceeded` — edges or occurrences exceed `12`.
    ClosureWorkBoundExceeded,
    /// `echo.warp@1.ClosureSelectorInsufficient` — authored selector returned `sufficient: false`.
    ClosureSelectorInsufficient,
    /// `echo.warp@1.ClosureStorageMalformed` — missing target, portal, `atomBytes > 64`, or
    /// selector `wellFormed: false`.
    ClosureStorageMalformed,
    /// Query violated lawpack wire shape (empty/duplicate/`>2` `edgeTypes` or invalid CBOR).
    InvalidQuery,
}

impl LawpackError {
    /// Returns the exact pinned Echo obstruction or runtime error coordinate string.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::FootprintLawViolation => "FootprintLawViolation",
            Self::BudgetExceeded => "BudgetExceeded",
            Self::UnreachableWarp => "UnreachableWarp",
            Self::AtomMissing => "echo.warp@1.AtomMissing",
            Self::AtomTypeMismatch => "echo.warp@1.AtomTypeMismatch",
            Self::AtomRequired => "echo.warp@1.AtomRequired",
            Self::AtomByteBoundExceeded => "echo.warp@1.AtomByteBoundExceeded",
            Self::EdgeSourceMissing => "echo.warp@1.EdgeSourceMissing",
            Self::EdgeBoundExceeded => "echo.warp@1.EdgeBoundExceeded",
            Self::EdgeScanBoundExceeded => "echo.warp@1.EdgeScanBoundExceeded",
            Self::ClosureStartMissing => "echo.warp@1.ClosureStartMissing",
            Self::ClosureNodeBoundExceeded => "echo.warp@1.ClosureNodeBoundExceeded",
            Self::ClosureDepthBoundExceeded => "echo.warp@1.ClosureDepthBoundExceeded",
            Self::ClosureScanBoundExceeded => "echo.warp@1.ClosureScanBoundExceeded",
            Self::ClosureWorkBoundExceeded => "echo.warp@1.ClosureWorkBoundExceeded",
            Self::ClosureSelectorInsufficient => "echo.warp@1.ClosureSelectorInsufficient",
            Self::ClosureStorageMalformed => "echo.warp@1.ClosureStorageMalformed",
            Self::InvalidQuery => "InvalidQuery",
        }
    }
}

impl fmt::Display for LawpackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FootprintLawViolation => f.write_str("footprint law violation"),
            Self::BudgetExceeded => f.write_str("read budget exceeded"),
            Self::UnreachableWarp => f.write_str("unreachable warp"),
            Self::AtomMissing => f.write_str("atom missing"),
            Self::AtomTypeMismatch => f.write_str("atom type mismatch"),
            Self::AtomRequired => f.write_str("atom required"),
            Self::AtomByteBoundExceeded => f.write_str("atom byte bound exceeded"),
            Self::EdgeSourceMissing => f.write_str("edge source missing"),
            Self::EdgeBoundExceeded => f.write_str("edge bound exceeded"),
            Self::EdgeScanBoundExceeded => f.write_str("edge scan bound exceeded"),
            Self::ClosureStartMissing => f.write_str("closure start missing"),
            Self::ClosureNodeBoundExceeded => f.write_str("closure node bound exceeded"),
            Self::ClosureDepthBoundExceeded => f.write_str("closure depth bound exceeded"),
            Self::ClosureScanBoundExceeded => f.write_str("closure scan bound exceeded"),
            Self::ClosureWorkBoundExceeded => f.write_str("closure work bound exceeded"),
            Self::ClosureSelectorInsufficient => f.write_str("closure selector insufficient"),
            Self::ClosureStorageMalformed => f.write_str("closure storage malformed"),
            Self::InvalidQuery => f.write_str("invalid lawpack query"),
        }
    }
}

impl std::error::Error for LawpackError {}

/// Pinned `echo.warp.atom@1` read-only atom-lawpack error taxonomy.
///
/// Returned by [`crate::EchoWarpAtomLawpackView::read_atom`] so every obstruction emits its exact
/// `"echo.warp.atom@1.*"` coordinate from [`Self::code`] and graph-only obstructions (`Edge*`,
/// `Closure*`) are unrepresentable on the atom-only view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AtomLawpackError {
    /// Target node, node type, or atom type is outside the admitted read scope / footprint law
    /// (`EffectRangeReadError::FootprintLawViolation`).
    FootprintLawViolation,
    /// Cumulative reads (`64`) or read bytes (`65536`) exceeded the pinned budget ceiling
    /// (`EffectRangeReadError::BudgetExceeded`).
    BudgetExceeded,
    /// Requested `warpId` is unreachable from the bound project root
    /// (`EffectRangeReadError::UnreachableWarp`).
    UnreachableWarp,
    /// `echo.warp.atom@1.AtomMissing`.
    AtomMissing,
    /// `echo.warp.atom@1.AtomTypeMismatch`.
    AtomTypeMismatch,
    /// `echo.warp.atom@1.AtomRequired` (e.g. portal descent).
    AtomRequired,
    /// `echo.warp.atom@1.AtomByteBoundExceeded` (`> 4096` B).
    AtomByteBoundExceeded,
    /// Query violated `echo.warp.atom@1.AtomQuery` wire shape.
    InvalidQuery,
}

impl AtomLawpackError {
    /// Returns the exact pinned `echo.warp.atom@1` obstruction or runtime error coordinate string.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::FootprintLawViolation => "FootprintLawViolation",
            Self::BudgetExceeded => "BudgetExceeded",
            Self::UnreachableWarp => "UnreachableWarp",
            Self::AtomMissing => "echo.warp.atom@1.AtomMissing",
            Self::AtomTypeMismatch => "echo.warp.atom@1.AtomTypeMismatch",
            Self::AtomRequired => "echo.warp.atom@1.AtomRequired",
            Self::AtomByteBoundExceeded => "echo.warp.atom@1.AtomByteBoundExceeded",
            Self::InvalidQuery => "InvalidQuery",
        }
    }
}

impl From<AtomLawpackError> for LawpackError {
    fn from(value: AtomLawpackError) -> Self {
        match value {
            AtomLawpackError::FootprintLawViolation => Self::FootprintLawViolation,
            AtomLawpackError::BudgetExceeded => Self::BudgetExceeded,
            AtomLawpackError::UnreachableWarp => Self::UnreachableWarp,
            AtomLawpackError::AtomMissing => Self::AtomMissing,
            AtomLawpackError::AtomTypeMismatch => Self::AtomTypeMismatch,
            AtomLawpackError::AtomRequired => Self::AtomRequired,
            AtomLawpackError::AtomByteBoundExceeded => Self::AtomByteBoundExceeded,
            AtomLawpackError::InvalidQuery => Self::InvalidQuery,
        }
    }
}

impl fmt::Display for AtomLawpackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        LawpackError::from(*self).fmt(f)
    }
}

impl std::error::Error for AtomLawpackError {}

/// Which pinned or configured batch budget ceiling rejected a disk projection batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BatchBudgetKind {
    /// Total file entries in the projection manifest exceeded the batch file count ceiling.
    FileCount,
    /// Custom reader returned bytes above the per-file ceiling (`<= 4096` B).
    FileBytes,
    /// Aggregate payload bytes across the batch exceeded the batch total byte ceiling (`<= 65536` B).
    TotalBytes,
    /// Encoded canonical CBOR manifest metadata exceeded the pinned `4096`-byte atom ceiling.
    ManifestAtomBytes,
}

impl fmt::Display for BatchBudgetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileCount => f.write_str("file count"),
            Self::FileBytes => f.write_str("per-file byte length"),
            Self::TotalBytes => f.write_str("aggregate batch payload bytes"),
            Self::ManifestAtomBytes => f.write_str("manifest metadata CBOR bytes"),
        }
    }
}

/// Failure staging or atomically committing a confined host disk projection batch into Echo.
#[derive(Debug)]
#[non_exhaustive]
pub enum DiskProjectionError {
    /// Two entries in the requested manifest batch targeted the same canonical virtual path.
    DuplicatePath {
        /// Duplicated virtual path.
        path: VirtualPath,
    },
    /// Caller-supplied [`crate::ProjectionBudget`] violated pinned Echo ceilings or invariants.
    InvalidBudget {
        /// Stable factual detail.
        detail: &'static str,
    },
    /// Batch exceeded a pinned or configured file count, byte size, or manifest atom budget.
    BatchBudgetExceeded {
        /// Which ceiling was exceeded.
        kind: BatchBudgetKind,
        /// Observed quantity.
        observed: usize,
        /// Maximum permitted quantity.
        limit: usize,
    },
    /// Descriptor-confined host read failed. `ConfinedRootSet` reports oversized files here
    /// with `ConfinementError::SizeLimitExceeded` before the custom-reader byte check.
    Confinement {
        /// Virtual path whose confined read failed.
        path: VirtualPath,
        /// Underlying host confinement error.
        source: ConfinementError,
    },
    /// Canonical CBOR validation or encoding failed for a projected payload or manifest atom.
    Atom(AtomError),
    /// Domain identifier or virtual path validation failed.
    Validation(ValidationError),
    /// Atomic Echo kernel rewrite or footprint enforcement failed.
    Kernel(KernelError),
    /// Re-snapshot was requested on a project with no committed active projection manifest.
    NoActiveManifest,
    /// Committed projection manifest nodes/edges in Echo `GraphStore` were structurally inconsistent.
    CorruptManifest {
        /// Stable factual detail.
        detail: &'static str,
    },
    /// Incrementing a projected file's revision number would overflow `u64`.
    RevisionOverflow {
        /// Virtual path whose revision counter overflowed.
        path: VirtualPath,
    },
    /// Incrementing the manifest generation counter would overflow `u64`.
    GenerationOverflow,
}

impl fmt::Display for DiskProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePath { path } => {
                write!(
                    f,
                    "duplicate virtual path in projection batch: {}",
                    path.as_str()
                )
            }
            Self::InvalidBudget { detail } => write!(f, "invalid projection budget: {detail}"),
            Self::BatchBudgetExceeded {
                kind,
                observed,
                limit,
            } => write!(
                f,
                "projection batch {kind} {observed} exceeds limit {limit}"
            ),
            Self::Confinement { path, source } => {
                write!(
                    f,
                    "host confinement rejected projected path '{}': {source}",
                    path.as_str()
                )
            }
            Self::Atom(err) => write!(f, "projection atom error: {err}"),
            Self::Validation(err) => write!(f, "projection validation error: {err}"),
            Self::Kernel(err) => write!(f, "projection echo kernel error: {err}"),
            Self::NoActiveManifest => f.write_str("project has no active projection manifest"),
            Self::CorruptManifest { detail } => {
                write!(f, "corrupt projection manifest in echo graph: {detail}")
            }
            Self::RevisionOverflow { path } => {
                write!(
                    f,
                    "projected file revision counter overflow for '{}'",
                    path.as_str()
                )
            }
            Self::GenerationOverflow => f.write_str("projection manifest generation overflow"),
        }
    }
}

impl std::error::Error for DiskProjectionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Confinement { source, .. } => Some(source),
            Self::Atom(err) => Some(err),
            Self::Validation(err) => Some(err),
            Self::Kernel(err) => Some(err),
            Self::DuplicatePath { .. }
            | Self::InvalidBudget { .. }
            | Self::BatchBudgetExceeded { .. }
            | Self::NoActiveManifest
            | Self::CorruptManifest { .. }
            | Self::RevisionOverflow { .. }
            | Self::GenerationOverflow => None,
        }
    }
}

impl From<AtomError> for DiskProjectionError {
    fn from(value: AtomError) -> Self {
        Self::Atom(value)
    }
}

impl From<ValidationError> for DiskProjectionError {
    fn from(value: ValidationError) -> Self {
        Self::Validation(value)
    }
}

impl From<KernelError> for DiskProjectionError {
    fn from(value: KernelError) -> Self {
        Self::Kernel(value)
    }
}
