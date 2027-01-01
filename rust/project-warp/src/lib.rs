//! Desk Project WARP graph schema, Echo rewrite rules, and pinned `echo.warp@1` /
//! `echo.warp.atom@1` read-only lawpack bindings.
//!
//! Every Project entity, agent attachment, revision lineage link, and read-only projected file
//! lives directly inside Echo's `warp-core` causal graph as typed nodes, edges, and canonical CBOR
//! (`edict.canonical-cbor/v1`) payload atoms with zero sidecar JSONL store.
//!
//! ```
//! use std::collections::BTreeSet;
//! use desk_project_warp::{
//!     ActorId, AttachAgentRevisionRequest, AtomQuery, EchoWarpAtomLawpackView, MediaType,
//!     ProjectGraphKernel, ProjectName, ReadScope, TY_ATOM_RAW, TY_ATTACHMENT_PAYLOAD, VirtualPath,
//! };
//! use desk_project_warp::schema::ty_id;
//!
//! let mut kernel = ProjectGraphKernel::bootstrap(ProjectName::parse("desk").unwrap()).unwrap();
//! let committed = kernel
//!     .attach_agent_revision(AttachAgentRevisionRequest {
//!         path: VirtualPath::parse("notes/plan.txt").unwrap(),
//!         revision: 1,
//!         author: ActorId::parse("codex").unwrap(),
//!         media_type: MediaType::parse("text/plain").unwrap(),
//!         payload_atom_type: ty_id(TY_ATOM_RAW),
//!         payload_bytes: b"hello echo warp".to_vec(),
//!         parent_node_id: None,
//!     })
//!     .unwrap();
//! let scope = ReadScope {
//!     allowed_node_ids: BTreeSet::from([committed.payload_node_id]),
//!     allowed_node_types: BTreeSet::from([ty_id(TY_ATTACHMENT_PAYLOAD)]),
//!     allowed_edge_types: BTreeSet::new(),
//!     allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_RAW)]),
//! };
//! let mut view = EchoWarpAtomLawpackView::new(kernel.graph_store().unwrap(), scope);
//! let atom = view
//!     .read_atom(&AtomQuery {
//!         warp_id: kernel.warp_id(),
//!         node_id: committed.payload_node_id,
//!         type_id: ty_id(TY_ATOM_RAW),
//!     })
//!     .unwrap();
//! assert_eq!(atom.as_bytes(), b"hello echo warp");
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::print_stdout, clippy::print_stderr, clippy::exit)]

pub mod atoms;
pub mod disk_projection;
pub mod error;
pub mod lawpack;
pub mod rules;
pub mod schema;
pub mod validation;

pub use atoms::{
    AttachmentMetadata, AttachmentOrigin, ProjectRootHeader, ProjectionManifestData,
    ProjectionManifestEntry, ProjectionManifestHeader, RevisionKind, RevisionNodeHeader,
};
pub use disk_projection::{
    ActiveProjectedFile, ActiveProjectionManifest, CommittedDiskProjection, ConfinedFileReader,
    ProjectionBudget, ProjectionEntrySpec, ProjectionPayloadEncoding, infer_media_type,
    inspect_active_manifest, inspect_active_manifest_in_store, project_confined_host_files,
    resnapshot_active_manifest,
};
pub use error::{
    AtomError, AtomLawpackError, BatchBudgetKind, DiskProjectionError, KernelError, LawpackError,
    ValidationError,
};
pub use lawpack::{
    AtomBytes, AtomQuery, BudgetUsage, Closure, ClosureCandidate, ClosureDecision, ClosureEdgeRow,
    ClosureOccurrenceRow, ClosureQuery, EchoWarpAtomLawpackView, EchoWarpLawpackView, EdgeQuery,
    EdgeRow, Edges, Guide, NodeRow, ReadScope, default_closure_selector,
};
pub use rules::{
    AttachAgentRevisionRequest, CMD_ATTACH_AGENT_REVISION, CMD_COMMIT_PROJECTION_BATCH,
    CMD_PROJECT_READ_ONLY_FILE, CommittedRevision, CommittedTick, OP_ATTACH_AGENT_REVISION,
    OP_COMMIT_PROJECTION_BATCH, OP_PROJECT_READ_ONLY_FILE, ProjectGraphKernel,
    ProjectReadOnlyFileRequest,
};
pub use schema::{
    BUDGET_CEILING_READ_BYTES, BUDGET_CEILING_STEPS, BUDGET_CEILING_WRITE_BYTES,
    ECHO_WARP_ADAPTER_COORDINATE, ECHO_WARP_ATOM_ADAPTER_COORDINATE,
    ECHO_WARP_ATOM_EXPORTS_COORDINATE, ECHO_WARP_ATOM_LAWPACK_ID, ECHO_WARP_ATOM_MANIFEST_DIGEST,
    ECHO_WARP_EXPORTS_COORDINATE, ECHO_WARP_LAWPACK_ID, ECHO_WARP_MANIFEST_DIGEST,
    EDGE_HAS_ATTACHMENT, EDGE_HAS_MANIFEST, EDGE_HAS_META, EDGE_HAS_PAYLOAD,
    EDGE_HAS_PROJECTED_FILE, EDGE_PREV_MANIFEST, EDGE_PREV_REVISION, MAX_ALLOCATED_BYTES,
    MAX_ATOM_BYTES, MAX_CLOSURE_DEPTH, MAX_CLOSURE_EDGE_TYPES, MAX_CLOSURE_EDGES,
    MAX_CLOSURE_NODE_ATOM_BYTES, MAX_CLOSURE_NODES, MAX_CLOSURE_OCCURRENCES, MAX_EDGE_SCANS,
    MAX_INPUT_BYTES, MAX_OUTGOING_EDGES, MAX_PROJECTION_BATCH_BYTES, MAX_PROJECTION_BATCH_FILES,
    MAX_READS, MAX_RESULT_BYTES, MAX_WRITES, PINNED_ECHO_REVISION, TY_AGENT_ATTACHMENT,
    TY_ATOM_CBOR, TY_ATOM_RAW, TY_ATTACHMENT_META, TY_ATTACHMENT_PAYLOAD, TY_PROJECT_ROOT,
    TY_PROJECTED_FILE, TY_PROJECTION_MANIFEST, TY_PROJECTION_MANIFEST_META,
};
pub use validation::{ActorId, MediaType, ProjectName, VirtualPath};
