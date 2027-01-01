//! Pure Echo `warp-core` rewrite rules (`RuleExecutor::observed`) and [`ProjectGraphKernel`]
//! driving Desk Project WARP graph state transitions with zero sidecar JSONL ledger.

mod batch_rewrite;
mod guard;
use guard::Guard;
use warp_core::GraphView;
mod rewrite;

use warp_core::content_address_v1::OutgoingEdge;
use warp_core::{
    ActualFootprintPosture, AttachmentValue, CommitOutcome, Engine, EngineBuilder, GraphStore,
    Hash, IngressEnvelope, IngressTarget, NodeId, NodeRecord, SchedulerKind, TypeId, WarpId,
    WorldlineId, WorldlineState, make_intent_kind,
};

pub use self::batch_rewrite::OP_COMMIT_PROJECTION_BATCH;
pub(crate) use self::batch_rewrite::{CommitProjectionBatchVars, StagedProjectedFileVars};
use self::rewrite::{CommitRevisionVars, register_project_rules};
pub use self::rewrite::{OP_ATTACH_AGENT_REVISION, OP_PROJECT_READ_ONLY_FILE};
use crate::atoms::{
    AttachmentMetadata, AttachmentOrigin, ProjectRootHeader, ProjectionManifestData, RevisionKind,
    RevisionNodeHeader,
};
use crate::error::KernelError;
use crate::schema::{
    EDGE_HAS_ATTACHMENT, EDGE_HAS_MANIFEST, EDGE_HAS_META, EDGE_HAS_PAYLOAD,
    EDGE_HAS_PROJECTED_FILE, EDGE_PREV_REVISION, MAX_ATOM_BYTES, TY_AGENT_ATTACHMENT, TY_ATOM_CBOR,
    TY_ATOM_RAW, TY_ATTACHMENT_META, TY_ATTACHMENT_PAYLOAD, TY_PROJECT_ROOT, TY_PROJECTED_FILE,
    TY_PROJECTION_MANIFEST, TY_PROJECTION_MANIFEST_META, atom_attachment_digest,
    content_addressed_node_id, project_root_node_id, project_warp_id, ty_id,
};
use crate::validation::{
    ActorId, MediaType, ProjectName, VirtualPath, decode_strict_canonical_cbor,
};

/// Canonical Echo runtime intent-kind label matched by `Engine::commit_with_state`.
const EINT_INTENT_KIND_LABEL: &str = "echo.intent/eint-v1";

/// Canonical Echo command rule name for attaching an agent-produced WARP revision.
pub const CMD_ATTACH_AGENT_REVISION: &str = "cmd/project/attach_agent_revision";
/// Canonical Echo command rule name for projecting a read-only host file node into the graph.
pub const CMD_PROJECT_READ_ONLY_FILE: &str = "cmd/project/project_read_only_file";
/// Canonical Echo command rule name for atomically committing a multi-file disk projection batch
/// and replacing the active `ProjectionManifest`.
pub const CMD_COMMIT_PROJECTION_BATCH: &str = "cmd/project/commit_projection_batch";

/// Request to attach an agent-produced WARP revision to a Desk Project graph via Echo rewrite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachAgentRevisionRequest {
    /// Canonical `std-files` virtual path.
    pub path: VirtualPath,
    /// Monotonic 1-based revision number.
    pub revision: u64,
    /// Author actor identifier.
    pub author: ActorId,
    /// Preserved canonical media type.
    pub media_type: MediaType,
    /// Payload atom type (`TY_ATOM_CBOR` or `TY_ATOM_RAW`).
    pub payload_atom_type: TypeId,
    /// Payload bytes (`<= 4096` B).
    pub payload_bytes: Vec<u8>,
    /// Optional parent revision `NodeId` for revision lineage.
    pub parent_node_id: Option<NodeId>,
}

/// Request to project a read-only file node into a Desk Project graph via Echo rewrite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectReadOnlyFileRequest {
    /// Canonical `std-files` virtual path.
    pub path: VirtualPath,
    /// Monotonic 1-based revision number.
    pub revision: u64,
    /// Preserved canonical media type.
    pub media_type: MediaType,
    /// BLAKE3 digest of the projected host source content.
    pub source_digest: Hash,
    /// Payload atom type (`TY_ATOM_CBOR` or `TY_ATOM_RAW`).
    pub payload_atom_type: TypeId,
    /// Payload bytes (`<= 4096` B).
    pub payload_bytes: Vec<u8>,
    /// Optional parent revision `NodeId` for revision lineage.
    pub parent_node_id: Option<NodeId>,
}

/// Echo-committed tick receipt returned by rewrite ingress operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommittedTick {
    /// Committed Echo worldline tick after applying the rewrite.
    pub worldline_tick: u64,
    /// Committed Echo worldline `state_root`.
    pub state_root: Hash,
    /// Committed Echo `WarpTickPatchV1` digest.
    pub patch_digest: Hash,
}

/// Echo-committed addresses and tick receipt for one attached or projected revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedRevision {
    /// Content-addressed structural revision `NodeId` (`AgentAttachment` or `ProjectedFile`).
    pub revision_node_id: NodeId,
    /// Content-addressed canonical CBOR metadata `NodeId` (`AttachmentMeta`).
    pub meta_node_id: NodeId,
    /// Content-addressed payload atom `NodeId` (`AttachmentPayload`).
    pub payload_node_id: NodeId,
    /// Committed Echo worldline tick after applying the rewrite.
    pub worldline_tick: u64,
    /// Committed Echo worldline `state_root`.
    pub state_root: Hash,
    /// Committed Echo `WarpTickPatchV1` digest.
    pub patch_digest: Hash,
}

/// Echo-native Desk Project graph kernel backed solely by `warp_core::Engine` and
/// `warp_core::WorldlineState`.
///
/// # Flat `ProjectRoot` Fanout Note (Tasks C/D)
///
/// Each [`Self::attach_agent_revision`] and [`Self::project_read_only_file`] call appends a direct
/// outgoing edge from `ProjectRoot`. Under Echo's pinned `echo.warp@1` bounds
/// (`MAX_OUTGOING_EDGES = 16`, `MAX_EDGE_SCANS = 64`), calling `outgoing_edges(root_node_id, ...)`
/// hits `EdgeBoundExceeded` once a root exceeds 16 edges of one kind and `EdgeScanBoundExceeded`
/// once total root edges exceed 64. Direct node reads (`read_atom` / `closure` starting at an
/// individual revision node) remain unaffected; hierarchical directory/bucket indexing for large
/// workspaces is not implemented. The direct single-file API appends root edges without
/// replacing a manifest. Use `project_confined_host_files` for replaceable snapshots.
pub struct ProjectGraphKernel {
    project: ProjectName,
    warp_id: WarpId,
    root_node_id: NodeId,
    engine: Engine,
    state: WorldlineState,
}

impl ProjectGraphKernel {
    /// Bootstraps an empty Desk Project graph containing only its typed `ProjectRoot` node and
    /// compact canonical CBOR header atom inside Echo's `GraphStore` and `WorldlineState`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if genesis construction or rule registration fails.
    pub fn bootstrap(project: ProjectName) -> Result<Self, KernelError> {
        let warp_id = project_warp_id(&project);
        let root_node_id = project_root_node_id(&project);
        let mut store = GraphStore::new(warp_id);

        store.insert_node(
            root_node_id,
            NodeRecord {
                ty: ty_id(TY_PROJECT_ROOT),
            },
        );
        let root_header = ProjectRootHeader {
            project: project.clone(),
        };
        store.set_node_attachment(root_node_id, Some(root_header.to_attachment()?));

        let state = WorldlineState::from_root_store(store, root_node_id).map_err(|err| {
            KernelError::Engine {
                stage: "WorldlineState::from_root_store",
                detail: err.to_string(),
            }
        })?;
        let mut engine = EngineBuilder::from_state(state.warp_state().clone(), *state.root())
            .scheduler(SchedulerKind::Radix)
            .workers(1)
            .build()
            .map_err(|err| KernelError::Engine {
                stage: "EngineBuilder::from_state",
                detail: err.to_string(),
            })?;
        register_project_rules(&mut engine)?;

        Ok(Self {
            project,
            warp_id,
            root_node_id,
            engine,
            state,
        })
    }

    /// Reconstructs a live [`ProjectGraphKernel`] strictly from a persisted Echo
    /// [`WorldlineState`] without any ephemeral host configuration (`F-11`).
    ///
    /// Passing a complete worldline preserves the tick counter and replay history.
    /// Reconstructing with [`WorldlineState::new`] from just the graph and root instead
    /// starts a new history at tick zero, with the prior graph as its initial state.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::InvalidProjectState`] if the root store, `ProjectRoot` node,
    /// canonical `ProjectRootHeader`, or deterministic warp/root identifiers do not validate, or
    /// [`KernelError::Engine`] if Echo engine construction or rule registration fails.
    pub fn from_worldline_state(state: WorldlineState) -> Result<Self, KernelError> {
        let root_key = *state.root();
        let warp_id = root_key.warp_id;
        let root_node_id = root_key.local_id;
        let Some(store) = state.store(&warp_id) else {
            return Err(KernelError::InvalidProjectState {
                detail: "missing project warp store in worldline state",
            });
        };
        let Some(root_record) = store.node(&root_node_id) else {
            return Err(KernelError::InvalidProjectState {
                detail: "missing ProjectRoot node in worldline state",
            });
        };
        if root_record.ty != ty_id(TY_PROJECT_ROOT) {
            return Err(KernelError::InvalidProjectState {
                detail: "worldline root node is not TY_PROJECT_ROOT",
            });
        }
        let Some(AttachmentValue::Atom(atom)) = store.node_attachment(&root_node_id) else {
            return Err(KernelError::InvalidProjectState {
                detail: "ProjectRoot node is missing canonical header atom",
            });
        };
        if atom.type_id != ty_id(TY_ATOM_CBOR) {
            return Err(KernelError::InvalidProjectState {
                detail: "ProjectRoot header atom must use TY_ATOM_CBOR",
            });
        }
        let header = ProjectRootHeader::from_cbor_bytes(&atom.bytes)?;
        if warp_id != project_warp_id(&header.project)
            || root_node_id != project_root_node_id(&header.project)
        {
            return Err(KernelError::InvalidProjectState {
                detail: "worldline warp_id or root_node_id does not match ProjectRootHeader",
            });
        }

        let mut engine = EngineBuilder::from_state(state.warp_state().clone(), root_key)
            .scheduler(SchedulerKind::Radix)
            .workers(1)
            .build()
            .map_err(|err| KernelError::Engine {
                stage: "EngineBuilder::from_state",
                detail: err.to_string(),
            })?;
        register_project_rules(&mut engine)?;

        Ok(Self {
            project: header.project,
            warp_id,
            root_node_id,
            engine,
            state,
        })
    }

    /// Returns the validated project name.
    #[must_use]
    pub const fn project(&self) -> &ProjectName {
        &self.project
    }

    /// Returns the project's deterministic `WarpId`.
    #[must_use]
    pub const fn warp_id(&self) -> WarpId {
        self.warp_id
    }

    /// Returns the project's deterministic `ProjectRoot` `NodeId`.
    #[must_use]
    pub const fn root_node_id(&self) -> NodeId {
        self.root_node_id
    }

    /// Borrows the current Echo `WorldlineState`.
    #[must_use]
    pub const fn worldline_state(&self) -> &WorldlineState {
        &self.state
    }

    /// Borrows the current Echo `GraphStore` for this project's warp.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::Engine`] if the project's warp store is missing.
    pub fn graph_store(&self) -> Result<&GraphStore, KernelError> {
        self.state
            .store(&self.warp_id)
            .ok_or_else(|| KernelError::Engine {
                stage: "graph_store",
                detail: "missing project warp store".to_owned(),
            })
    }

    /// Commits a new agent-produced attachment revision via the observed Echo rewrite rule
    /// [`CMD_ATTACH_AGENT_REVISION`].
    ///
    /// Rejects attempts to shadow an active read-only projected file path or chain onto a
    /// `TY_PROJECTED_FILE` parent node (`desk#3` AC-3).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if validation, read-only protection, footprint enforcement, or Echo
    /// commit fails.
    pub fn attach_agent_revision(
        &mut self,
        request: AttachAgentRevisionRequest,
    ) -> Result<CommittedRevision, KernelError> {
        self.reject_if_active_projected_path(&request.path)?;
        self.commit_revision(RevisionSpec {
            op_id: OP_ATTACH_AGENT_REVISION,
            kind: RevisionKind::AgentAttachment,
            revision_node_type: ty_id(TY_AGENT_ATTACHMENT),
            root_edge_type: ty_id(EDGE_HAS_ATTACHMENT),
            path: request.path,
            revision: request.revision,
            media_type: request.media_type,
            origin: AttachmentOrigin::AgentProduced {
                author: request.author,
            },
            payload_atom_type: request.payload_atom_type,
            payload_bytes: request.payload_bytes,
            parent_node_id: request.parent_node_id,
        })
    }

    /// Commits a new read-only projected file node via the observed Echo rewrite rule
    /// [`CMD_PROJECT_READ_ONLY_FILE`].
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if validation, footprint enforcement, or Echo commit fails.
    pub fn project_read_only_file(
        &mut self,
        request: ProjectReadOnlyFileRequest,
    ) -> Result<CommittedRevision, KernelError> {
        self.commit_revision(RevisionSpec {
            op_id: OP_PROJECT_READ_ONLY_FILE,
            kind: RevisionKind::ProjectedFile,
            revision_node_type: ty_id(TY_PROJECTED_FILE),
            root_edge_type: ty_id(EDGE_HAS_PROJECTED_FILE),
            path: request.path,
            revision: request.revision,
            media_type: request.media_type,
            origin: AttachmentOrigin::ReadOnlyDiskProjection {
                source_digest: request.source_digest,
            },
            payload_atom_type: request.payload_atom_type,
            payload_bytes: request.payload_bytes,
            parent_node_id: request.parent_node_id,
        })
    }

    /// Submits a raw canonical CBOR EINT rewrite intent into Echo's observed rule engine,
    /// enforcing read-only protection on projected file and manifest nodes before any tick commits.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::ReadOnlyProjectedFileMutationRejected`] if the intent attempts to
    /// overwrite, mutate, or shadow a read-only projected file or manifest node,
    /// [`KernelError::UnknownRewriteOp`] for unrecognized operation IDs, or [`KernelError::Engine`]
    /// if Echo rejects the transition.
    pub fn apply_rewrite_intent(
        &mut self,
        op_id: u32,
        vars_cbor: &[u8],
    ) -> Result<CommittedTick, KernelError> {
        match op_id {
            OP_ATTACH_AGENT_REVISION | OP_PROJECT_READ_ONLY_FILE | OP_COMMIT_PROJECTION_BATCH => {
                self.validated_commit(op_id, vars_cbor)
            }
            _ => Err(KernelError::UnknownRewriteOp { op_id }),
        }
    }

    pub(crate) fn commit_projection_batch(
        &mut self,
        vars: &CommitProjectionBatchVars,
    ) -> Result<CommittedTick, KernelError> {
        let vars_cbor = vars.encode_cbor()?;
        self.validated_commit(OP_COMMIT_PROJECTION_BATCH, &vars_cbor)
    }

    fn reject_if_active_projected_path(&self, path: &VirtualPath) -> Result<(), KernelError> {
        Guard::Plan(GraphView::new(self.graph_store()?), None)
            .path_available(self.root_node_id, path)
            .ok_or(KernelError::ReadOnlyProjectedFileMutationRejected {
                detail: "projected path is active or unreadable",
            })
    }

    fn commit_revision(&mut self, spec: RevisionSpec) -> Result<CommittedRevision, KernelError> {
        let op_id = spec.op_id;
        let vars = self.prepare_revision_vars(spec)?;
        self.dispatch_revision_commit(op_id, &vars)
    }

    fn validate_parent_revision(
        &self,
        op_id: u32,
        parent: NodeId,
        new_revision: u64,
    ) -> Result<(), KernelError> {
        let store = self.graph_store()?;
        let Some(parent_record) = store.node(&parent) else {
            return Err(KernelError::MissingParentRevision);
        };
        if op_id == OP_ATTACH_AGENT_REVISION && parent_record.ty == ty_id(TY_PROJECTED_FILE) {
            return Err(KernelError::ReadOnlyProjectedFileMutationRejected {
                detail: "cannot attach agent revision with a read-only projected file parent",
            });
        }
        if parent_record.ty != ty_id(TY_AGENT_ATTACHMENT)
            && parent_record.ty != ty_id(TY_PROJECTED_FILE)
        {
            return Err(KernelError::InvalidParentRevision {
                detail: "parent node must be an attachment or projected file revision",
            });
        }
        let Some(AttachmentValue::Atom(atom)) = store.node_attachment(&parent) else {
            return Err(KernelError::InvalidParentRevision {
                detail: "parent revision node is missing a canonical revision header",
            });
        };
        if atom.type_id != ty_id(TY_ATOM_CBOR) {
            return Err(KernelError::InvalidParentRevision {
                detail: "parent revision header must use TY_ATOM_CBOR",
            });
        }
        let parent_header = RevisionNodeHeader::from_cbor_bytes(&atom.bytes)?;
        if new_revision <= parent_header.revision {
            return Err(KernelError::InvalidRevision {
                revision: new_revision,
                detail: "revision must be strictly greater than parent revision",
            });
        }
        Ok(())
    }

    fn prepare_revision_vars(&self, spec: RevisionSpec) -> Result<CommitRevisionVars, KernelError> {
        if let Some(parent) = spec.parent_node_id {
            self.validate_parent_revision(spec.op_id, parent, spec.revision)?;
        }
        Self::derive_revision(self.warp_id, self.root_node_id, spec)
    }

    fn derive_revision(
        warp_id: WarpId,
        root_node_id: NodeId,
        spec: RevisionSpec,
    ) -> Result<CommitRevisionVars, KernelError> {
        if spec.revision == 0 {
            return Err(KernelError::InvalidRevision {
                revision: spec.revision,
                detail: "revision must be >= 1",
            });
        }
        if spec.payload_bytes.len() > MAX_ATOM_BYTES {
            return Err(KernelError::PayloadTooLarge {
                observed: spec.payload_bytes.len(),
                limit: MAX_ATOM_BYTES,
            });
        }
        let is_cbor_atom = spec.payload_atom_type == ty_id(TY_ATOM_CBOR);
        let is_raw_atom = spec.payload_atom_type == ty_id(TY_ATOM_RAW);
        if !is_cbor_atom && !is_raw_atom {
            return Err(KernelError::UnsupportedPayloadAtomType);
        }
        if is_cbor_atom || spec.media_type.as_str() == "application/cbor" {
            let _ = decode_strict_canonical_cbor(&spec.payload_bytes)?;
        }
        let payload_digest = atom_attachment_digest(spec.payload_atom_type, &spec.payload_bytes);
        let payload_node_id = content_addressed_node_id(
            warp_id,
            ty_id(TY_ATTACHMENT_PAYLOAD),
            spec.payload_atom_type,
            &spec.payload_bytes,
            &[],
        )
        .map_err(|_| KernelError::DuplicateOutgoingEdge)?;

        let byte_length =
            u64::try_from(spec.payload_bytes.len()).map_err(|_| KernelError::PayloadTooLarge {
                observed: spec.payload_bytes.len(),
                limit: MAX_ATOM_BYTES,
            })?;
        let meta = AttachmentMetadata {
            path: spec.path,
            revision: spec.revision,
            media_type: spec.media_type,
            origin: spec.origin,
            byte_length,
            payload_digest,
            parent_node_id: spec.parent_node_id,
        };
        let meta_cbor = meta.to_cbor_bytes()?;
        let meta_node_id = content_addressed_node_id(
            warp_id,
            ty_id(TY_ATTACHMENT_META),
            ty_id(TY_ATOM_CBOR),
            &meta_cbor,
            &[],
        )
        .map_err(|_| KernelError::DuplicateOutgoingEdge)?;

        let revision_header_cbor = RevisionNodeHeader {
            kind: spec.kind,
            revision: spec.revision,
            payload_digest,
        }
        .to_cbor_bytes()?;

        let mut outgoing = vec![
            OutgoingEdge {
                edge_type: ty_id(EDGE_HAS_META),
                to: meta_node_id,
            },
            OutgoingEdge {
                edge_type: ty_id(EDGE_HAS_PAYLOAD),
                to: payload_node_id,
            },
        ];
        if let Some(parent) = spec.parent_node_id {
            outgoing.push(OutgoingEdge {
                edge_type: ty_id(EDGE_PREV_REVISION),
                to: parent,
            });
        }
        let revision_node_id = content_addressed_node_id(
            warp_id,
            spec.revision_node_type,
            ty_id(TY_ATOM_CBOR),
            &revision_header_cbor,
            &outgoing,
        )
        .map_err(|_| KernelError::DuplicateOutgoingEdge)?;

        Ok(CommitRevisionVars {
            root_node_id,
            revision_node_id,
            revision_node_type: spec.revision_node_type,
            root_edge_type: spec.root_edge_type,
            revision_header_cbor,
            meta_node_id,
            meta_cbor,
            payload_node_id,
            payload_atom_type: spec.payload_atom_type,
            payload_bytes: spec.payload_bytes,
            parent_node_id: spec.parent_node_id,
        })
    }

    fn dispatch_revision_commit(
        &mut self,
        op_id: u32,
        vars: &CommitRevisionVars,
    ) -> Result<CommittedRevision, KernelError> {
        let vars_cbor = vars.encode_cbor()?;
        let tick = self.validated_commit(op_id, &vars_cbor)?;
        Ok(CommittedRevision {
            revision_node_id: vars.revision_node_id,
            meta_node_id: vars.meta_node_id,
            payload_node_id: vars.payload_node_id,
            worldline_tick: tick.worldline_tick,
            state_root: tick.state_root,
            patch_digest: tick.patch_digest,
        })
    }

    fn validated_commit(
        &mut self,
        op_id: u32,
        vars_cbor: &[u8],
    ) -> Result<CommittedTick, KernelError> {
        let mut guard = Guard::Plan(GraphView::new(self.graph_store()?), None);
        if guard.validate(op_id, vars_cbor).is_none() {
            return Err(KernelError::ReadOnlyProjectedFileMutationRejected {
                detail: "rewrite conflicts with canonical project state",
            });
        }
        self.dispatch_eint_commit(op_id, vars_cbor)
    }

    fn dispatch_eint_commit(
        &mut self,
        op_id: u32,
        vars_cbor: &[u8],
    ) -> Result<CommittedTick, KernelError> {
        let eint_bytes =
            echo_wasm_abi::pack_intent_v1(op_id, vars_cbor).map_err(|err| KernelError::Engine {
                stage: "pack_intent_v1",
                detail: err.to_string(),
            })?;
        let envelope = IngressEnvelope::local_intent(
            IngressTarget::DefaultWriter {
                worldline_id: WorldlineId::from_bytes(self.warp_id.0),
            },
            make_intent_kind(EINT_INTENT_KIND_LABEL),
            eint_bytes,
        );

        // Stage the entire worldline, including replay history. An unmatched EINT
        // can otherwise advance Echo's counter even with no observed rule.
        let mut next = Self::from_worldline_state(self.state.clone())?;
        let tick = next.commit_checked(envelope)?;
        *self = next;
        Ok(tick)
    }

    fn commit_checked(&mut self, envelope: IngressEnvelope) -> Result<CommittedTick, KernelError> {
        let CommitOutcome {
            snapshot, patch, ..
        } = self
            .engine
            .commit_with_state(&mut self.state, &[envelope])
            .map_err(|err| KernelError::Engine {
                stage: "Engine::commit_with_state",
                detail: err.to_string(),
            })?;

        let footprints = self.state.last_execution_footprints();
        if footprints.is_empty()
            || !footprints
                .iter()
                .all(|fp| fp.posture() == ActualFootprintPosture::RecordedAndEnforced)
        {
            return Err(KernelError::FootprintNotEnforced);
        }

        Ok(CommittedTick {
            worldline_tick: self.state.current_tick().as_u64(),
            state_root: snapshot.state_root,
            patch_digest: patch.digest(),
        })
    }
}

struct RevisionSpec {
    op_id: u32,
    kind: RevisionKind,
    revision_node_type: TypeId,
    root_edge_type: TypeId,
    path: VirtualPath,
    revision: u64,
    media_type: MediaType,
    origin: AttachmentOrigin,
    payload_atom_type: TypeId,
    payload_bytes: Vec<u8>,
    parent_node_id: Option<NodeId>,
}

#[cfg(test)]
mod integrity_tests;
