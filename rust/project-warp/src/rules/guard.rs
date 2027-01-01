//! One validation path for preflight, matching, declared reads and observed execution.
//! The declaration pass walks the same graph as execution, including outbound adjacency.
use super::{
    AttachmentMetadata, AttachmentOrigin, AttachmentValue, CommitProjectionBatchVars,
    CommitRevisionVars, EDGE_HAS_ATTACHMENT, EDGE_HAS_MANIFEST, EDGE_HAS_META,
    EDGE_HAS_PROJECTED_FILE, MAX_ATOM_BYTES, NodeId, OP_ATTACH_AGENT_REVISION,
    OP_COMMIT_PROJECTION_BATCH, OP_PROJECT_READ_ONLY_FILE, OutgoingEdge, ProjectGraphKernel,
    ProjectRootHeader, ProjectionManifestData, RevisionKind, RevisionNodeHeader, RevisionSpec,
    StagedProjectedFileVars, TY_AGENT_ATTACHMENT, TY_ATOM_CBOR, TY_ATTACHMENT_META,
    TY_ATTACHMENT_PAYLOAD, TY_PROJECT_ROOT, TY_PROJECTED_FILE, TY_PROJECTION_MANIFEST,
    TY_PROJECTION_MANIFEST_META, TypeId, VirtualPath, WarpId, atom_attachment_digest,
    content_addressed_node_id, project_root_node_id, project_warp_id, ty_id,
};
use crate::atoms::{ProjectionManifestEntry, ProjectionManifestHeader};
use crate::schema::{EDGE_PREV_MANIFEST, MAX_PROJECTION_BATCH_BYTES, MAX_PROJECTION_BATCH_FILES};
use warp_core::{AttachmentKey, ExecutionGraphView, Footprint, GraphView, NodeKey};

#[derive(Default)]
struct Active {
    id: Option<NodeId>,
    generation: u64,
    entries: Vec<ProjectionManifestEntry>,
}

pub(super) enum Guard<'s, 'f, 'a> {
    Plan(GraphView<'s>, Option<&'a mut Footprint>),
    Execute(&'a mut ExecutionGraphView<'s, 'f>),
}

impl<'s> Guard<'s, '_, '_> {
    fn warp(&self) -> WarpId {
        match self {
            Self::Plan(g, _) => g.warp_id(),
            Self::Execute(g) => g.warp_id(),
        }
    }
    fn ty(&mut self, id: NodeId) -> Option<TypeId> {
        match self {
            Self::Plan(g, fp) => {
                if let Some(fp) = fp {
                    fp.n_read.insert_with_warp(g.warp_id(), id);
                }
                g.node(&id)
            }
            Self::Execute(g) => g.node(&id),
        }
        .map(|r| r.ty)
    }
    fn bytes(&mut self, id: NodeId, atom: TypeId) -> Option<&'s [u8]> {
        let attachment = match self {
            Self::Plan(g, fp) => {
                if let Some(fp) = fp {
                    fp.a_read.insert(AttachmentKey::node_alpha(NodeKey {
                        warp_id: g.warp_id(),
                        local_id: id,
                    }));
                }
                g.node_attachment(&id)
            }
            Self::Execute(g) => g.node_attachment(&id),
        };
        match attachment {
            Some(AttachmentValue::Atom(a))
                if a.type_id == atom && a.bytes.len() <= MAX_ATOM_BYTES =>
            {
                Some(&a.bytes)
            }
            _ => None,
        }
    }
    fn cbor(&mut self, id: NodeId) -> Option<&'s [u8]> {
        self.bytes(id, ty_id(TY_ATOM_CBOR))
    }
    fn targets(&mut self, id: NodeId, edge: &str) -> Vec<NodeId> {
        let filter = |e: &warp_core::EdgeRecord| (e.ty == ty_id(edge)).then_some(e.to);
        match self {
            Self::Plan(g, fp) => {
                if let Some(fp) = fp {
                    fp.n_read.insert_with_warp(g.warp_id(), id);
                }
                g.edges_from(&id).filter_map(filter).collect()
            }
            Self::Execute(g) => g.edges_from(&id).filter_map(filter).collect(),
        }
    }
    fn target(&mut self, id: NodeId, edge: &str) -> Option<NodeId> {
        let [target] = *self.targets(id, edge).as_slice() else {
            return None;
        };
        Some(target)
    }
    fn root(&mut self, id: NodeId) -> Option<()> {
        let h = ProjectRootHeader::from_cbor_bytes(self.cbor(id)?).ok()?;
        (self.ty(id) == Some(ty_id(TY_PROJECT_ROOT))
            && self.warp() == project_warp_id(&h.project)
            && id == project_root_node_id(&h.project))
        .then_some(())
    }
    fn agrees(&mut self, id: NodeId, ty: TypeId, atom: TypeId, bytes: &[u8]) -> bool {
        self.ty(id)
            .is_none_or(|current| current == ty && self.bytes(id, atom) == Some(bytes))
    }
    fn active(&mut self, root: NodeId) -> Option<Active> {
        let ids = self.targets(root, EDGE_HAS_MANIFEST);
        if ids.is_empty() {
            return Some(Active::default());
        }
        let [id] = *ids.as_slice() else { return None };
        let meta = self.target(id, EDGE_HAS_META)?;
        let h = ProjectionManifestHeader::from_cbor_bytes(self.cbor(id)?).ok()?;
        let bytes = self.cbor(meta)?;
        let data = ProjectionManifestData::from_cbor_bytes(bytes).ok()?;
        if self.ty(id) != Some(ty_id(TY_PROJECTION_MANIFEST))
            || self.ty(meta) != Some(ty_id(TY_PROJECTION_MANIFEST_META))
            || h.manifest_data_digest != atom_attachment_digest(ty_id(TY_ATOM_CBOR), bytes)
            || h.generation != data.generation
            || usize::try_from(h.entry_count).ok()? != data.entries.len()
        {
            return None;
        }
        Some(Active {
            id: Some(id),
            generation: data.generation,
            entries: data.entries,
        })
    }
    pub(super) fn path_available(&mut self, root: NodeId, path: &VirtualPath) -> Option<()> {
        if self.active(root)?.entries.iter().any(|e| e.path == *path) {
            return None;
        }
        for id in self.targets(root, EDGE_HAS_PROJECTED_FILE) {
            let meta = self.target(id, EDGE_HAS_META)?;
            let bytes = self.cbor(meta)?;
            if self.ty(id) != Some(ty_id(TY_PROJECTED_FILE))
                || self.ty(meta) != Some(ty_id(TY_ATTACHMENT_META))
                || AttachmentMetadata::from_cbor_bytes(bytes).ok()?.path == *path
            {
                return None;
            }
        }
        Some(())
    }
    pub(super) fn revision(&mut self, v: &CommitRevisionVars, op: u32) -> Option<()> {
        self.root(v.root_node_id)?;
        let meta = AttachmentMetadata::from_cbor_bytes(&v.meta_cbor).ok()?;
        let (kind, node, edge) = match (&meta.origin, op) {
            (AttachmentOrigin::AgentProduced { .. }, OP_ATTACH_AGENT_REVISION) => {
                self.path_available(v.root_node_id, &meta.path)?;
                (
                    RevisionKind::AgentAttachment,
                    TY_AGENT_ATTACHMENT,
                    EDGE_HAS_ATTACHMENT,
                )
            }
            (AttachmentOrigin::ReadOnlyDiskProjection { .. }, OP_PROJECT_READ_ONLY_FILE) => (
                RevisionKind::ProjectedFile,
                TY_PROJECTED_FILE,
                EDGE_HAS_PROJECTED_FILE,
            ),
            _ => return None,
        };
        if let Some(parent) = v.parent_node_id {
            let ty = self.ty(parent)?;
            if ty != ty_id(TY_AGENT_ATTACHMENT)
                && (op == OP_ATTACH_AGENT_REVISION || ty != ty_id(TY_PROJECTED_FILE))
            {
                return None;
            }
            let header = RevisionNodeHeader::from_cbor_bytes(self.cbor(parent)?).ok()?;
            if meta.revision <= header.revision {
                return None;
            }
        }
        let expected = ProjectGraphKernel::derive_revision(
            self.warp(),
            v.root_node_id,
            RevisionSpec {
                op_id: op,
                kind,
                revision_node_type: ty_id(node),
                root_edge_type: ty_id(edge),
                path: meta.path,
                revision: meta.revision,
                media_type: meta.media_type,
                origin: meta.origin,
                payload_atom_type: v.payload_atom_type,
                payload_bytes: v.payload_bytes.clone(),
                parent_node_id: v.parent_node_id,
            },
        )
        .ok()?;
        (expected == *v
            && self.agrees(
                v.revision_node_id,
                ty_id(node),
                ty_id(TY_ATOM_CBOR),
                &v.revision_header_cbor,
            )
            && self.agrees(
                v.meta_node_id,
                ty_id(TY_ATTACHMENT_META),
                ty_id(TY_ATOM_CBOR),
                &v.meta_cbor,
            )
            && self.agrees(
                v.payload_node_id,
                ty_id(TY_ATTACHMENT_PAYLOAD),
                v.payload_atom_type,
                &v.payload_bytes,
            ))
        .then_some(())
    }
    fn check_staged(
        &mut self,
        root: NodeId,
        file: &StagedProjectedFileVars,
        entry: &ProjectionManifestEntry,
        previous: Option<&ProjectionManifestEntry>,
    ) -> Option<()> {
        let meta = AttachmentMetadata::from_cbor_bytes(&file.meta_cbor).ok()?;
        let rev = previous.map_or(0, |e| e.revision).checked_add(1)?;
        if file.parent_node_id != previous.map(|e| e.revision_node_id)
            || file.revision_node_id != entry.revision_node_id
            || entry.revision != rev
            || meta.revision != rev
            || entry.path != meta.path
            || entry.media_type != meta.media_type
            || file.payload_atom_type != entry.payload_atom_type
            || entry.source_digest != *blake3::hash(&file.payload_bytes).as_bytes()
            || meta.origin
                != (AttachmentOrigin::ReadOnlyDiskProjection {
                    source_digest: entry.source_digest,
                })
            || file
                .parent_node_id
                .is_some_and(|id| self.ty(id) != Some(ty_id(TY_PROJECTED_FILE)))
        {
            return None;
        }
        self.revision(
            &CommitRevisionVars {
                root_node_id: root,
                revision_node_id: file.revision_node_id,
                revision_node_type: ty_id(TY_PROJECTED_FILE),
                root_edge_type: ty_id(EDGE_HAS_PROJECTED_FILE),
                revision_header_cbor: file.revision_header_cbor.clone(),
                meta_node_id: file.meta_node_id,
                meta_cbor: file.meta_cbor.clone(),
                payload_node_id: file.payload_node_id,
                payload_atom_type: file.payload_atom_type,
                payload_bytes: file.payload_bytes.clone(),
                parent_node_id: file.parent_node_id,
            },
            OP_PROJECT_READ_ONLY_FILE,
        )
    }

    pub(super) fn batch(&mut self, v: &CommitProjectionBatchVars) -> Option<()> {
        self.root(v.root_node_id)?;
        if v.staged_files.len() > MAX_PROJECTION_BATCH_FILES
            || v.active_revision_node_ids.len() > MAX_PROJECTION_BATCH_FILES
            || v.staged_files
                .iter()
                .try_fold(0usize, |n, f| n.checked_add(f.payload_bytes.len()))?
                > MAX_PROJECTION_BATCH_BYTES
            || v.prev_manifest_id == Some(v.manifest_node_id)
        {
            return None;
        }
        let current = self.active(v.root_node_id)?;
        let data = ProjectionManifestData::from_cbor_bytes(&v.manifest_meta_cbor).ok()?;

        if current.id != v.prev_manifest_id
            || data.parent_manifest_id != v.prev_manifest_id
            || current.generation.checked_add(1)? != data.generation
            || data.to_cbor_bytes().ok()? != v.manifest_meta_cbor
            || !data
                .entries
                .iter()
                .map(|e| e.revision_node_id)
                .eq(v.active_revision_node_ids.iter().copied())
        {
            return None;
        }

        let mut staged = v.staged_files.iter();
        for entry in &data.entries {
            let prior = current.entries.iter().find(|e| e.path == entry.path);
            if prior == Some(entry) {
                if self.ty(entry.revision_node_id) != Some(ty_id(TY_PROJECTED_FILE)) {
                    return None;
                }
            } else {
                self.check_staged(v.root_node_id, staged.next()?, entry, prior)?;
            }
        }
        if staged.next().is_some() {
            return None;
        }
        let cbor = ty_id(TY_ATOM_CBOR);
        let meta = ty_id(TY_PROJECTION_MANIFEST_META);
        let node = ty_id(TY_PROJECTION_MANIFEST);
        let header = ProjectionManifestHeader {
            generation: data.generation,
            entry_count: u64::try_from(data.entries.len()).ok()?,
            manifest_data_digest: atom_attachment_digest(cbor, &v.manifest_meta_cbor),
        };
        let mut edges = vec![OutgoingEdge {
            edge_type: ty_id(EDGE_HAS_META),
            to: v.manifest_meta_node_id,
        }];
        if let Some(to) = v.prev_manifest_id {
            edges.push(OutgoingEdge {
                edge_type: ty_id(EDGE_PREV_MANIFEST),
                to,
            });
        }
        edges.extend(v.active_revision_node_ids.iter().map(|&to| OutgoingEdge {
            edge_type: ty_id(EDGE_HAS_PROJECTED_FILE),
            to,
        }));
        (header.to_cbor_bytes().ok()? == v.manifest_header_cbor
            && v.manifest_meta_node_id
                == content_addressed_node_id(self.warp(), meta, cbor, &v.manifest_meta_cbor, &[])
                    .ok()?
            && v.manifest_node_id
                == content_addressed_node_id(
                    self.warp(),
                    node,
                    cbor,
                    &v.manifest_header_cbor,
                    &edges,
                )
                .ok()?
            && self.agrees(v.manifest_meta_node_id, meta, cbor, &v.manifest_meta_cbor)
            && self.agrees(v.manifest_node_id, node, cbor, &v.manifest_header_cbor))
        .then_some(())
    }
}

impl Guard<'_, '_, '_> {
    pub(super) fn validate(&mut self, op: u32, bytes: &[u8]) -> Option<()> {
        match op {
            OP_ATTACH_AGENT_REVISION | OP_PROJECT_READ_ONLY_FILE => {
                let vars = CommitRevisionVars::decode_cbor(bytes)?;
                self.revision(&vars, op)?;
                (vars.encode_cbor().ok()? == bytes).then_some(())
            }
            OP_COMMIT_PROJECTION_BATCH => {
                let vars = CommitProjectionBatchVars::decode_cbor(bytes)?;
                self.batch(&vars)?;
                (vars.encode_cbor().ok()? == bytes).then_some(())
            }
            _ => None,
        }
    }
}
