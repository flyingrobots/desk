//! Confined read-only host disk projection into atomic Echo project ticks (`flyingrobots/desk#159`).
//!
//! This module owns single-read host file staging via [`desk_host_confinement`], accurate RFC 6838
//! media-type inference and preservation, aggregate batch budget enforcement, persistent Echo
//! projection manifest inspection/reconstruction across restarts, and atomic multi-file commits
//! through [`crate::rules::CMD_COMMIT_PROJECTION_BATCH`].

#![deny(clippy::arithmetic_side_effects)]

use std::collections::{BTreeMap, BTreeSet};

use desk_host_confinement::{ByteLimit, ConfinedFile, ConfinementError};
use warp_core::content_address_v1::OutgoingEdge;
use warp_core::{AttachmentValue, GraphStore, Hash, NodeId, TypeId, WarpId};

use crate::atoms::{
    AttachmentMetadata, AttachmentOrigin, ProjectionManifestData, ProjectionManifestEntry,
    ProjectionManifestHeader, RevisionKind, RevisionNodeHeader,
};
use crate::error::{AtomError, BatchBudgetKind, DiskProjectionError, KernelError};
use crate::rules::{CommitProjectionBatchVars, ProjectGraphKernel, StagedProjectedFileVars};
use crate::schema::{
    EDGE_HAS_MANIFEST, EDGE_HAS_META, EDGE_HAS_PAYLOAD, EDGE_HAS_PROJECTED_FILE,
    EDGE_PREV_MANIFEST, EDGE_PREV_REVISION, MAX_ATOM_BYTES, MAX_PROJECTION_BATCH_BYTES,
    MAX_PROJECTION_BATCH_FILES, TY_ATOM_CBOR, TY_ATOM_RAW, TY_ATTACHMENT_META,
    TY_ATTACHMENT_PAYLOAD, TY_PROJECTED_FILE, TY_PROJECTION_MANIFEST, TY_PROJECTION_MANIFEST_META,
    atom_attachment_digest, content_addressed_node_id, ty_id,
};
use crate::validation::{MediaType, VirtualPath, decode_strict_canonical_cbor};

/// Descriptor-confined host file reader boundary (`flyingrobots/desk#157`).
///
/// Implemented directly for [`desk_host_confinement::ConfinedRootSet`] on Unix targets and
/// composable with thin audit/counting wrappers at the confinement boundary.
pub trait ConfinedFileReader {
    /// Reads one confined regular host file at `path`, capped strictly at `max_bytes`.
    ///
    /// # Errors
    ///
    /// Returns [`ConfinementError`] if confinement, file-type, hard-link, or size checks fail.
    fn read_confined(
        &self,
        path: &desk_host_confinement::VirtualPath,
        max_bytes: ByteLimit,
    ) -> Result<ConfinedFile, ConfinementError>;
}

#[cfg(unix)]
impl ConfinedFileReader for desk_host_confinement::ConfinedRootSet {
    fn read_confined(
        &self,
        path: &desk_host_confinement::VirtualPath,
        max_bytes: ByteLimit,
    ) -> Result<ConfinedFile, ConfinementError> {
        self.read_file(path, max_bytes)
    }
}

/// Payload atom encoding policy for one projected host file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProjectionPayloadEncoding {
    /// Selects `TY_ATOM_CBOR` when the resolved media type is `application/cbor`, otherwise
    /// `TY_ATOM_RAW`.
    #[default]
    Auto,
    /// Stores payload bytes as `TY_ATOM_RAW` (still enforcing canonical CBOR if media type is
    /// `application/cbor`).
    RawBytes,
    /// Stores payload bytes as `TY_ATOM_CBOR` and enforces strict `edict.canonical-cbor/v1`
    /// validation before commit.
    CanonicalCbor,
}

/// Declaration of one confined host file to include in a projection manifest batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectionEntrySpec {
    /// Canonical relative virtual path inside the authorized host roots and project graph.
    pub path: VirtualPath,
    /// Optional explicit canonical RFC 6838 media type; when `None`, inferred via
    /// [`infer_media_type`].
    pub media_type: Option<MediaType>,
    /// Payload atom encoding policy (`Auto`, `RawBytes`, or `CanonicalCbor`).
    pub payload_encoding: ProjectionPayloadEncoding,
}

impl ProjectionEntrySpec {
    /// Declares a projected file entry with inferred media type and automatic payload encoding.
    #[must_use]
    pub const fn new(path: VirtualPath) -> Self {
        Self {
            path,
            media_type: None,
            payload_encoding: ProjectionPayloadEncoding::Auto,
        }
    }

    /// Preserves an explicit canonical RFC 6838 media type instead of extension inference.
    #[must_use]
    pub fn with_media_type(mut self, media_type: MediaType) -> Self {
        self.media_type = Some(media_type);
        self
    }

    /// Sets the payload atom encoding policy for this entry.
    #[must_use]
    pub const fn with_payload_encoding(
        mut self,
        payload_encoding: ProjectionPayloadEncoding,
    ) -> Self {
        self.payload_encoding = payload_encoding;
        self
    }
}

/// Validated per-batch ceilings bounded above by Echo's pinned `echo.warp@1` limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectionBudget {
    files: usize,
    file_bytes: usize,
    total_bytes: usize,
}

impl ProjectionBudget {
    /// Returns the pinned Echo ceiling budget (`16` files, `4096` B/file, `65536` B total).
    #[must_use]
    pub const fn pinned_default() -> Self {
        Self {
            files: MAX_PROJECTION_BATCH_FILES,
            file_bytes: MAX_ATOM_BYTES,
            total_bytes: MAX_PROJECTION_BATCH_BYTES,
        }
    }

    /// Validates a custom projection budget within Echo's pinned upper ceilings.
    ///
    /// # Errors
    ///
    /// Returns [`DiskProjectionError::InvalidBudget`] if any ceiling exceeds Echo's pinned limits.
    pub fn new(
        max_files: usize,
        max_file_bytes: usize,
        max_total_bytes: usize,
    ) -> Result<Self, DiskProjectionError> {
        if max_files > MAX_PROJECTION_BATCH_FILES {
            return Err(DiskProjectionError::InvalidBudget {
                detail: "max_files exceeds pinned MAX_PROJECTION_BATCH_FILES (16)",
            });
        }
        if max_file_bytes > MAX_ATOM_BYTES {
            return Err(DiskProjectionError::InvalidBudget {
                detail: "max_file_bytes exceeds pinned MAX_ATOM_BYTES (4096)",
            });
        }
        if max_total_bytes > MAX_PROJECTION_BATCH_BYTES {
            return Err(DiskProjectionError::InvalidBudget {
                detail: "max_total_bytes exceeds pinned MAX_PROJECTION_BATCH_BYTES (65536)",
            });
        }
        Ok(Self {
            files: max_files,
            file_bytes: max_file_bytes,
            total_bytes: max_total_bytes,
        })
    }

    /// Maximum number of files permitted in one projection manifest.
    #[must_use]
    pub const fn max_files(self) -> usize {
        self.files
    }

    /// Maximum byte size permitted for any single projected file.
    #[must_use]
    pub const fn max_file_bytes(self) -> usize {
        self.file_bytes
    }

    /// Maximum aggregate payload bytes permitted across one projection batch.
    #[must_use]
    pub const fn max_total_bytes(self) -> usize {
        self.total_bytes
    }
}

/// Active read-only projected file record reconstructed directly from Echo's `GraphStore`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveProjectedFile {
    /// Canonical relative virtual path.
    pub path: VirtualPath,
    /// Preserved canonical RFC 6838 media type.
    pub media_type: MediaType,
    /// Payload atom type (`TY_ATOM_CBOR` or `TY_ATOM_RAW`).
    pub payload_atom_type: TypeId,
    /// Monotonic 1-based revision number.
    pub revision: u64,
    /// BLAKE3 digest of the projected host file bytes.
    pub source_digest: Hash,
    /// Content-addressed `TY_PROJECTED_FILE` revision `NodeId`.
    pub revision_node_id: NodeId,
    /// Content-addressed `TY_ATTACHMENT_META` `NodeId`.
    pub meta_node_id: NodeId,
    /// Content-addressed `TY_ATTACHMENT_PAYLOAD` `NodeId`.
    pub payload_node_id: NodeId,
}

/// Active projection manifest reconstructed solely from committed Echo graph state (`F-11`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveProjectionManifest {
    /// Content-addressed `TY_PROJECTION_MANIFEST` structural `NodeId`.
    pub manifest_node_id: NodeId,
    /// Content-addressed `TY_PROJECTION_MANIFEST_META` canonical CBOR table `NodeId`.
    pub manifest_meta_node_id: NodeId,
    /// Monotonic 1-based manifest generation.
    pub generation: u64,
    /// Optional previous `TY_PROJECTION_MANIFEST` `NodeId` in causal lineage.
    pub parent_manifest_id: Option<NodeId>,
    /// Strictly path-sorted active projected files.
    pub entries: Vec<ActiveProjectedFile>,
}

impl ActiveProjectionManifest {
    /// Looks up an active projected file entry by canonical virtual path.
    #[must_use]
    pub fn entry(&self, path: &VirtualPath) -> Option<&ActiveProjectedFile> {
        self.entries.iter().find(|entry| entry.path == *path)
    }

    /// Reconstructs [`ProjectionEntrySpec`] declarations strictly from this Echo-persisted
    /// manifest so post-restart re-snapshotting requires zero ephemeral host state.
    #[must_use]
    pub fn to_entry_specs(&self) -> Vec<ProjectionEntrySpec> {
        self.entries
            .iter()
            .map(|entry| {
                let encoding = if entry.payload_atom_type == ty_id(TY_ATOM_CBOR) {
                    ProjectionPayloadEncoding::CanonicalCbor
                } else {
                    ProjectionPayloadEncoding::RawBytes
                };
                ProjectionEntrySpec::new(entry.path.clone())
                    .with_media_type(entry.media_type.clone())
                    .with_payload_encoding(encoding)
            })
            .collect()
    }
}

/// Outcome of an atomic multi-file host disk projection or manifest re-snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedDiskProjection {
    /// `true` when Echo committed a new tick; `false` when the batch was an idempotent no-op.
    pub committed_new_tick: bool,
    /// Active projection manifest after this operation.
    pub manifest: ActiveProjectionManifest,
    /// Paths newly added in this projection batch.
    pub added: Vec<VirtualPath>,
    /// Paths whose host bytes, media type, or payload encoding changed in this batch.
    pub updated: Vec<VirtualPath>,
    /// Paths removed from the active manifest in this batch.
    pub removed: Vec<VirtualPath>,
    /// Paths whose active projected file node was reused unchanged without content drift.
    pub unchanged: Vec<VirtualPath>,
    /// Echo worldline tick after this operation.
    pub worldline_tick: u64,
    /// Echo worldline `state_root` after this operation.
    pub state_root: Hash,
    /// Echo `WarpTickPatchV1` digest when `committed_new_tick` is `true`, or `None` on no-op.
    pub patch_digest: Option<Hash>,
}

/// Infers an accurate canonical RFC 6838 media type from a [`VirtualPath`]'s file extension.
///
/// Unknown extensions or extensionless filenames fall back to `application/octet-stream`.
#[must_use]
pub fn infer_media_type(path: &VirtualPath) -> MediaType {
    let raw = path.as_str();
    let leaf = raw.rsplit_once('/').map_or(raw, |(_, name)| name);
    let Some((stem, ext)) = leaf.rsplit_once('.') else {
        return MediaType::octet_stream();
    };
    if stem.is_empty() || ext.is_empty() {
        return MediaType::octet_stream();
    }
    let lowered = ext.to_ascii_lowercase();
    let label = match lowered.as_str() {
        "cbor" => "application/cbor",
        "json" => "application/json",
        "toml" => "application/toml",
        "yaml" | "yml" => "application/yaml",
        "xml" => "application/xml",
        "wasm" => "application/wasm",
        "md" | "markdown" => "text/markdown",
        "txt" => "text/plain",
        "rs" => "text/x-rust",
        "ts" | "mts" | "cts" => "text/typescript",
        "js" | "mjs" | "cjs" => "text/javascript",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "csv" => "text/csv",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => return MediaType::octet_stream(),
    };
    MediaType::parse(label).unwrap_or_else(|_| MediaType::octet_stream())
}

/// Reconstructs the active [`ActiveProjectionManifest`] strictly from an Echo [`GraphStore`]
/// snapshot and project root `NodeId` (usable both on live kernels and on replayed historical ticks).
///
/// # Errors
///
/// Returns [`DiskProjectionError::CorruptManifest`] or [`DiskProjectionError::Atom`] if the
/// manifest edges, headers, digests, or linked projected file nodes are inconsistent.
pub fn inspect_active_manifest_in_store(
    store: &GraphStore,
    root_node_id: NodeId,
) -> Result<Option<ActiveProjectionManifest>, DiskProjectionError> {
    let manifest_edges: Vec<NodeId> = store
        .edges_from(&root_node_id)
        .filter(|edge| edge.ty == ty_id(EDGE_HAS_MANIFEST))
        .map(|edge| edge.to)
        .collect();
    if manifest_edges.is_empty() {
        return Ok(None);
    }
    let [manifest_node_id] = manifest_edges.as_slice() else {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "project root has multiple active EDGE_HAS_MANIFEST edges",
        });
    };
    let manifest_node_id = *manifest_node_id;
    let Some(manifest_rec) = store.node(&manifest_node_id) else {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "active manifest node is missing",
        });
    };
    if manifest_rec.ty != ty_id(TY_PROJECTION_MANIFEST) {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "active manifest node is not TY_PROJECTION_MANIFEST",
        });
    }
    let header_atom = require_cbor_atom(store, manifest_node_id, "manifest header missing")?;
    let header = ProjectionManifestHeader::from_cbor_bytes(header_atom)?;

    let meta_edges: Vec<NodeId> = store
        .edges_from(&manifest_node_id)
        .filter(|edge| edge.ty == ty_id(EDGE_HAS_META))
        .map(|edge| edge.to)
        .collect();
    let [manifest_meta_node_id] = meta_edges.as_slice() else {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest node must have exactly one EDGE_HAS_META edge",
        });
    };
    let manifest_meta_node_id = *manifest_meta_node_id;
    let Some(meta_rec) = store.node(&manifest_meta_node_id) else {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest meta node is missing",
        });
    };
    if meta_rec.ty != ty_id(TY_PROJECTION_MANIFEST_META) {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest meta node is not TY_PROJECTION_MANIFEST_META",
        });
    }
    let meta_atom = require_cbor_atom(store, manifest_meta_node_id, "manifest meta missing")?;
    let computed_digest = atom_attachment_digest(ty_id(TY_ATOM_CBOR), meta_atom);
    if computed_digest != header.manifest_data_digest {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest header digest does not match manifest metadata atom",
        });
    }
    let data = ProjectionManifestData::from_cbor_bytes(meta_atom)?;
    let expected_count = u64::try_from(data.entries.len()).unwrap_or(u64::MAX);
    if data.generation != header.generation || expected_count != header.entry_count {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest header generation or entry count disagrees with metadata",
        });
    }

    let mut linked_revisions = manifest_links(store, manifest_node_id, &data)?;
    let mut entries = Vec::with_capacity(data.entries.len());
    for entry in data.entries {
        if !linked_revisions.remove(&entry.revision_node_id) {
            return Err(DiskProjectionError::CorruptManifest {
                detail: "manifest entry revision_node_id is not linked by EDGE_HAS_PROJECTED_FILE",
            });
        }
        let (meta_node_id, payload_node_id) = resolve_projected_revision_targets(store, &entry)?;
        entries.push(ActiveProjectedFile {
            path: entry.path,
            media_type: entry.media_type,
            payload_atom_type: entry.payload_atom_type,
            revision: entry.revision,
            source_digest: entry.source_digest,
            revision_node_id: entry.revision_node_id,
            meta_node_id,
            payload_node_id,
        });
    }

    Ok(Some(ActiveProjectionManifest {
        manifest_node_id,
        manifest_meta_node_id,
        generation: data.generation,
        parent_manifest_id: data.parent_manifest_id,
        entries,
    }))
}

/// Reconstructs the active [`ActiveProjectionManifest`] strictly from `kernel`'s committed Echo
/// graph state (`F-11`).
///
/// # Errors
///
/// Returns [`DiskProjectionError`] if the project graph store is unavailable or manifest state is
/// corrupt.
pub fn inspect_active_manifest(
    kernel: &ProjectGraphKernel,
) -> Result<Option<ActiveProjectionManifest>, DiskProjectionError> {
    let store = kernel.graph_store()?;
    inspect_active_manifest_in_store(store, kernel.root_node_id())
}

/// Stages all declared confined host files into memory (reading each file at most once via
/// `reader`) and commits the full manifest replacement/removal plus all added/updated read-only
/// projected file nodes atomically in **one** observed Echo tick (`F-11`).
///
/// If any file fails confinement, size, budget, or canonical CBOR validation, zero nodes and zero
/// ticks are committed and prior Echo state remains byte-for-byte unchanged. Re-projecting an
/// unchanged manifest is strictly idempotent (`committed_new_tick == false`).
///
/// Removing a path and adding it again starts revision 1. A projection may coexist with
/// earlier agent history at the same path, but new agent revisions there are blocked while
/// the projection is active. For 7–16 entries the manifest, metadata and revisions together
/// exceed the eight-node closure limit. Use bounded edge reads and individual revisions.
///
/// # Errors
///
/// Returns [`DiskProjectionError`] on duplicate paths, budget overflows, confinement rejections,
/// canonical CBOR errors, or Echo commit failures.
pub fn project_confined_host_files<R: ConfinedFileReader>(
    kernel: &mut ProjectGraphKernel,
    reader: &R,
    specs: &[ProjectionEntrySpec],
    budget: ProjectionBudget,
) -> Result<CommittedDiskProjection, DiskProjectionError> {
    let ordered_specs = deduplicate_and_sort_specs(specs, budget)?;
    let active_manifest = inspect_active_manifest(kernel)?;
    let active_by_path: BTreeMap<VirtualPath, &ActiveProjectedFile> =
        active_manifest.as_ref().map_or_default(|manifest| {
            manifest
                .entries
                .iter()
                .map(|entry| (entry.path.clone(), entry))
                .collect()
        });

    let staged = stage_batch_reads(
        kernel.warp_id(),
        reader,
        &ordered_specs,
        &active_by_path,
        budget,
    )?;

    let removed: Vec<VirtualPath> = active_by_path
        .keys()
        .filter(|path| !ordered_specs.contains_key(*path))
        .cloned()
        .collect();

    // Idempotent no-op when an active manifest already matches this exact state.
    if staged.added.is_empty()
        && staged.updated.is_empty()
        && removed.is_empty()
        && let Some(existing) = active_manifest
    {
        return Ok(CommittedDiskProjection {
            committed_new_tick: false,
            manifest: existing,
            added: Vec::new(),
            updated: Vec::new(),
            removed: Vec::new(),
            unchanged: staged.unchanged,
            worldline_tick: kernel.worldline_state().current_tick().as_u64(),
            state_root: kernel.worldline_state().state_root(),
            patch_digest: None,
        });
    }

    let prepared = prepare_manifest_commit(
        kernel.warp_id(),
        kernel.root_node_id(),
        active_manifest.as_ref(),
        staged,
    )?;
    let tick = kernel.commit_projection_batch(&prepared.batch_vars)?;

    Ok(CommittedDiskProjection {
        committed_new_tick: true,
        manifest: prepared.manifest,
        added: prepared.added,
        updated: prepared.updated,
        removed,
        unchanged: prepared.unchanged,
        worldline_tick: tick.worldline_tick,
        state_root: tick.state_root,
        patch_digest: Some(tick.patch_digest),
    })
}

struct PreparedManifestCommit {
    batch_vars: CommitProjectionBatchVars,
    manifest: ActiveProjectionManifest,
    added: Vec<VirtualPath>,
    updated: Vec<VirtualPath>,
    unchanged: Vec<VirtualPath>,
}

fn prepare_manifest_commit(
    warp_id: WarpId,
    root_node_id: NodeId,
    active_manifest: Option<&ActiveProjectionManifest>,
    staged: StagedBatch,
) -> Result<PreparedManifestCommit, DiskProjectionError> {
    let prev_manifest_id = active_manifest.map(|m| m.manifest_node_id);
    let generation = active_manifest
        .map_or(0u64, |m| m.generation)
        .checked_add(1)
        .ok_or(DiskProjectionError::GenerationOverflow)?;

    let encoded = encode_manifest_atoms(
        warp_id,
        generation,
        prev_manifest_id,
        &staged.next_active_files,
    )?;

    let active_revision_node_ids: Vec<NodeId> = staged
        .next_active_files
        .iter()
        .map(|file| file.revision_node_id)
        .collect();

    let mut manifest_outgoing = vec![OutgoingEdge {
        edge_type: ty_id(EDGE_HAS_META),
        to: encoded.meta_node_id,
    }];
    if let Some(prev) = prev_manifest_id {
        manifest_outgoing.push(OutgoingEdge {
            edge_type: ty_id(EDGE_PREV_MANIFEST),
            to: prev,
        });
    }
    for rev_id in &active_revision_node_ids {
        manifest_outgoing.push(OutgoingEdge {
            edge_type: ty_id(EDGE_HAS_PROJECTED_FILE),
            to: *rev_id,
        });
    }
    let manifest_node_id = content_addressed_node_id(
        warp_id,
        ty_id(TY_PROJECTION_MANIFEST),
        ty_id(TY_ATOM_CBOR),
        &encoded.header_cbor,
        &manifest_outgoing,
    )
    .map_err(|_| KernelError::DuplicateOutgoingEdge)?;

    let batch_vars = CommitProjectionBatchVars {
        root_node_id,
        prev_manifest_id,
        manifest_node_id,
        manifest_header_cbor: encoded.header_cbor,
        manifest_meta_node_id: encoded.meta_node_id,
        manifest_meta_cbor: encoded.meta_cbor,
        active_revision_node_ids,
        staged_files: staged.staged_vars,
    };
    let manifest = ActiveProjectionManifest {
        manifest_node_id,
        manifest_meta_node_id: encoded.meta_node_id,
        generation,
        parent_manifest_id: prev_manifest_id,
        entries: staged.next_active_files,
    };

    Ok(PreparedManifestCommit {
        batch_vars,
        manifest,
        added: staged.added,
        updated: staged.updated,
        unchanged: staged.unchanged,
    })
}

struct EncodedManifestAtoms {
    meta_node_id: NodeId,
    meta_cbor: Vec<u8>,
    header_cbor: Vec<u8>,
}

fn encode_manifest_atoms(
    warp_id: WarpId,
    generation: u64,
    prev_manifest_id: Option<NodeId>,
    active_files: &[ActiveProjectedFile],
) -> Result<EncodedManifestAtoms, DiskProjectionError> {
    let manifest_entries: Vec<ProjectionManifestEntry> = active_files
        .iter()
        .map(|file| ProjectionManifestEntry {
            path: file.path.clone(),
            media_type: file.media_type.clone(),
            payload_atom_type: file.payload_atom_type,
            revision: file.revision,
            source_digest: file.source_digest,
            revision_node_id: file.revision_node_id,
        })
        .collect();
    let manifest_data = ProjectionManifestData {
        generation,
        parent_manifest_id: prev_manifest_id,
        entries: manifest_entries,
    };
    let meta_cbor = match manifest_data.to_cbor_bytes() {
        Ok(bytes) => bytes,
        Err(AtomError::ByteBoundExceeded { observed, limit }) => {
            return Err(DiskProjectionError::BatchBudgetExceeded {
                kind: BatchBudgetKind::ManifestAtomBytes,
                observed,
                limit,
            });
        }
        Err(err) => return Err(DiskProjectionError::Atom(err)),
    };
    let meta_digest = atom_attachment_digest(ty_id(TY_ATOM_CBOR), &meta_cbor);
    let meta_node_id = content_addressed_node_id(
        warp_id,
        ty_id(TY_PROJECTION_MANIFEST_META),
        ty_id(TY_ATOM_CBOR),
        &meta_cbor,
        &[],
    )
    .map_err(|_| KernelError::DuplicateOutgoingEdge)?;

    let entry_count = u64::try_from(active_files.len()).unwrap_or(u64::MAX);
    let header_cbor = ProjectionManifestHeader {
        generation,
        entry_count,
        manifest_data_digest: meta_digest,
    }
    .to_cbor_bytes()?;

    Ok(EncodedManifestAtoms {
        meta_node_id,
        meta_cbor,
        header_cbor,
    })
}

/// Re-snapshots every host file declared in the active Echo-persisted projection manifest without
/// requiring any ephemeral host configuration (`F-11`). A missing file fails the entire
/// resnapshot. Remove paths explicitly by passing the remaining set to
/// [`project_confined_host_files`].
///
/// # Errors
///
/// Returns [`DiskProjectionError::NoActiveManifest`] if no projection manifest has been committed
/// yet, or any confinement, validation, budget, or Echo commit error.
pub fn resnapshot_active_manifest<R: ConfinedFileReader>(
    kernel: &mut ProjectGraphKernel,
    reader: &R,
    budget: ProjectionBudget,
) -> Result<CommittedDiskProjection, DiskProjectionError> {
    let Some(active) = inspect_active_manifest(kernel)? else {
        return Err(DiskProjectionError::NoActiveManifest);
    };
    let specs = active.to_entry_specs();
    project_confined_host_files(kernel, reader, &specs, budget)
}

fn deduplicate_and_sort_specs(
    specs: &[ProjectionEntrySpec],
    budget: ProjectionBudget,
) -> Result<BTreeMap<VirtualPath, &ProjectionEntrySpec>, DiskProjectionError> {
    if specs.len() > budget.max_files() {
        return Err(DiskProjectionError::BatchBudgetExceeded {
            kind: BatchBudgetKind::FileCount,
            observed: specs.len(),
            limit: budget.max_files(),
        });
    }
    let mut ordered = BTreeMap::new();
    for spec in specs {
        if ordered.insert(spec.path.clone(), spec).is_some() {
            return Err(DiskProjectionError::DuplicatePath {
                path: spec.path.clone(),
            });
        }
    }
    Ok(ordered)
}

struct StagedBatch {
    next_active_files: Vec<ActiveProjectedFile>,
    staged_vars: Vec<StagedProjectedFileVars>,
    added: Vec<VirtualPath>,
    updated: Vec<VirtualPath>,
    unchanged: Vec<VirtualPath>,
}

fn stage_batch_reads<R: ConfinedFileReader>(
    warp_id: WarpId,
    reader: &R,
    ordered_specs: &BTreeMap<VirtualPath, &ProjectionEntrySpec>,
    active_by_path: &BTreeMap<VirtualPath, &ActiveProjectedFile>,
    budget: ProjectionBudget,
) -> Result<StagedBatch, DiskProjectionError> {
    let mut total_bytes: usize = 0;
    let mut next_active_files = Vec::with_capacity(ordered_specs.len());
    let mut staged_vars = Vec::new();
    let mut added = Vec::new();
    let mut updated = Vec::new();
    let mut unchanged = Vec::new();

    for (path, spec) in ordered_specs {
        let confined_path =
            desk_host_confinement::VirtualPath::parse(path.as_str()).map_err(|err| {
                DiskProjectionError::Confinement {
                    path: path.clone(),
                    source: ConfinementError::InvalidVirtualPath(err),
                }
            })?;
        let read_file = reader
            .read_confined(&confined_path, ByteLimit::new(budget.max_file_bytes()))
            .map_err(|source| DiskProjectionError::Confinement {
                path: path.clone(),
                source,
            })?;
        if read_file.bytes.len() > budget.max_file_bytes() {
            return Err(DiskProjectionError::BatchBudgetExceeded {
                kind: BatchBudgetKind::FileBytes,
                observed: read_file.bytes.len(),
                limit: budget.max_file_bytes(),
            });
        }
        total_bytes = total_bytes.checked_add(read_file.bytes.len()).ok_or(
            DiskProjectionError::BatchBudgetExceeded {
                kind: BatchBudgetKind::TotalBytes,
                observed: usize::MAX,
                limit: budget.max_total_bytes(),
            },
        )?;
        if total_bytes > budget.max_total_bytes() {
            return Err(DiskProjectionError::BatchBudgetExceeded {
                kind: BatchBudgetKind::TotalBytes,
                observed: total_bytes,
                limit: budget.max_total_bytes(),
            });
        }

        let media_type = spec
            .media_type
            .clone()
            .unwrap_or_else(|| infer_media_type(path));
        let payload_atom_type = resolve_payload_atom_type(spec.payload_encoding, &media_type);
        if payload_atom_type == ty_id(TY_ATOM_CBOR) || media_type.as_str() == "application/cbor" {
            let _ = decode_strict_canonical_cbor(&read_file.bytes)?;
        }

        let source_digest = *blake3::hash(&read_file.bytes).as_bytes();
        if let Some(existing) = active_by_path.get(path)
            && existing.source_digest == source_digest
            && existing.media_type == media_type
            && existing.payload_atom_type == payload_atom_type
        {
            next_active_files.push((*existing).clone());
            unchanged.push(path.clone());
            continue;
        }

        let (revision, parent_node_id) = if let Some(existing) = active_by_path.get(path) {
            let next_rev = existing
                .revision
                .checked_add(1)
                .ok_or_else(|| DiskProjectionError::RevisionOverflow { path: path.clone() })?;
            updated.push(path.clone());
            (next_rev, Some(existing.revision_node_id))
        } else {
            added.push(path.clone());
            (1u64, None)
        };

        let (active_entry, vars) = build_staged_projected_file(
            warp_id,
            StagedFileInputs {
                path,
                media_type,
                payload_atom_type,
                revision,
                source_digest,
                payload_bytes: read_file.bytes,
                parent_node_id,
            },
        )?;
        next_active_files.push(active_entry);
        staged_vars.push(vars);
    }

    Ok(StagedBatch {
        next_active_files,
        staged_vars,
        added,
        updated,
        unchanged,
    })
}

fn resolve_payload_atom_type(
    encoding: ProjectionPayloadEncoding,
    media_type: &MediaType,
) -> TypeId {
    match encoding {
        ProjectionPayloadEncoding::CanonicalCbor => ty_id(TY_ATOM_CBOR),
        ProjectionPayloadEncoding::RawBytes => ty_id(TY_ATOM_RAW),
        ProjectionPayloadEncoding::Auto => {
            if media_type.as_str() == "application/cbor" {
                ty_id(TY_ATOM_CBOR)
            } else {
                ty_id(TY_ATOM_RAW)
            }
        }
    }
}

struct StagedFileInputs<'a> {
    path: &'a VirtualPath,
    media_type: MediaType,
    payload_atom_type: TypeId,
    revision: u64,
    source_digest: Hash,
    payload_bytes: Vec<u8>,
    parent_node_id: Option<NodeId>,
}

fn build_staged_projected_file(
    warp_id: WarpId,
    input: StagedFileInputs<'_>,
) -> Result<(ActiveProjectedFile, StagedProjectedFileVars), DiskProjectionError> {
    let StagedFileInputs {
        path,
        media_type,
        payload_atom_type,
        revision,
        source_digest,
        payload_bytes,
        parent_node_id,
    } = input;
    let payload_digest = atom_attachment_digest(payload_atom_type, &payload_bytes);
    let payload_node_id = content_addressed_node_id(
        warp_id,
        ty_id(TY_ATTACHMENT_PAYLOAD),
        payload_atom_type,
        &payload_bytes,
        &[],
    )
    .map_err(|_| KernelError::DuplicateOutgoingEdge)?;

    let byte_length = u64::try_from(payload_bytes.len()).map_err(|_| {
        DiskProjectionError::BatchBudgetExceeded {
            kind: BatchBudgetKind::FileBytes,
            observed: payload_bytes.len(),
            limit: MAX_ATOM_BYTES,
        }
    })?;
    let meta = AttachmentMetadata {
        path: path.clone(),
        revision,
        media_type: media_type.clone(),
        origin: AttachmentOrigin::ReadOnlyDiskProjection { source_digest },
        byte_length,
        payload_digest,
        parent_node_id,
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
        kind: RevisionKind::ProjectedFile,
        revision,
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
    if let Some(parent) = parent_node_id {
        outgoing.push(OutgoingEdge {
            edge_type: ty_id(EDGE_PREV_REVISION),
            to: parent,
        });
    }
    let revision_node_id = content_addressed_node_id(
        warp_id,
        ty_id(TY_PROJECTED_FILE),
        ty_id(TY_ATOM_CBOR),
        &revision_header_cbor,
        &outgoing,
    )
    .map_err(|_| KernelError::DuplicateOutgoingEdge)?;

    let active_entry = ActiveProjectedFile {
        path: path.clone(),
        media_type,
        payload_atom_type,
        revision,
        source_digest,
        revision_node_id,
        meta_node_id,
        payload_node_id,
    };
    let vars = StagedProjectedFileVars {
        revision_node_id,
        revision_header_cbor,
        meta_node_id,
        meta_cbor,
        payload_node_id,
        payload_atom_type,
        payload_bytes,
        parent_node_id,
    };
    Ok((active_entry, vars))
}

fn require_cbor_atom<'a>(
    store: &'a GraphStore,
    node_id: NodeId,
    missing_detail: &'static str,
) -> Result<&'a [u8], DiskProjectionError> {
    let Some(AttachmentValue::Atom(atom)) = store.node_attachment(&node_id) else {
        return Err(DiskProjectionError::CorruptManifest {
            detail: missing_detail,
        });
    };
    if atom.type_id != ty_id(TY_ATOM_CBOR) {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest atom must use TY_ATOM_CBOR",
        });
    }
    Ok(atom.bytes.as_ref())
}

fn manifest_links(
    store: &GraphStore,
    manifest_node_id: NodeId,
    data: &ProjectionManifestData,
) -> Result<BTreeSet<NodeId>, DiskProjectionError> {
    let parents = store
        .edges_from(&manifest_node_id)
        .filter(|e| e.ty == ty_id(EDGE_PREV_MANIFEST))
        .map(|e| e.to);
    if (data.generation == 1) != data.parent_manifest_id.is_none()
        || !parents.eq(data.parent_manifest_id)
        || data.parent_manifest_id.is_some_and(|prev| {
            prev == manifest_node_id
                || store
                    .node(&prev)
                    .is_none_or(|rec| rec.ty != ty_id(TY_PROJECTION_MANIFEST))
        })
    {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest predecessor disagrees with metadata",
        });
    }
    let linked_revisions: BTreeSet<NodeId> = store
        .edges_from(&manifest_node_id)
        .filter(|edge| edge.ty == ty_id(EDGE_HAS_PROJECTED_FILE))
        .map(|edge| edge.to)
        .collect();
    if linked_revisions.len() != data.entries.len() {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest EDGE_HAS_PROJECTED_FILE count disagrees with metadata entries",
        });
    }

    Ok(linked_revisions)
}

fn resolve_projected_revision_targets(
    store: &GraphStore,
    entry: &ProjectionManifestEntry,
) -> Result<(NodeId, NodeId), DiskProjectionError> {
    let revision_node_id = entry.revision_node_id;
    let Some(rec) = store.node(&revision_node_id) else {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "projected file revision node is missing",
        });
    };
    if rec.ty != ty_id(TY_PROJECTED_FILE) {
        return Err(DiskProjectionError::CorruptManifest {
            detail: "manifest projected file target is not TY_PROJECTED_FILE",
        });
    }
    let invalid = || DiskProjectionError::CorruptManifest {
        detail: "projected file references disagree with committed atoms",
    };
    let target = |edge_type: &str, node_type: &str| {
        let mut links = store
            .edges_from(&revision_node_id)
            .filter(|e| e.ty == ty_id(edge_type));
        let id = links.next()?.to;
        (links.next().is_none() && store.node(&id)?.ty == ty_id(node_type)).then_some(id)
    };
    let meta = target(EDGE_HAS_META, TY_ATTACHMENT_META).ok_or_else(invalid)?;
    let payload = target(EDGE_HAS_PAYLOAD, TY_ATTACHMENT_PAYLOAD).ok_or_else(invalid)?;
    let Some(AttachmentValue::Atom(atom)) = store.node_attachment(&payload) else {
        return Err(invalid());
    };
    if atom.type_id != entry.payload_atom_type
        || atom.bytes.len() > MAX_ATOM_BYTES
        || blake3::hash(&atom.bytes).as_bytes() != &entry.source_digest
    {
        return Err(invalid());
    }
    let metadata = require_cbor_atom(store, meta, "missing revision metadata")?;
    let parent = AttachmentMetadata::from_cbor_bytes(metadata)?.parent_node_id;
    let predecessors = store
        .edges_from(&revision_node_id)
        .filter(|e| e.ty == ty_id(EDGE_PREV_REVISION))
        .map(|e| e.to);
    let (_, canonical) = build_staged_projected_file(
        store.warp_id(),
        StagedFileInputs {
            path: &entry.path,
            media_type: entry.media_type.clone(),
            payload_atom_type: entry.payload_atom_type,
            revision: entry.revision,
            source_digest: entry.source_digest,
            payload_bytes: atom.bytes.to_vec(),
            parent_node_id: parent,
        },
    )?;
    if !predecessors.eq(parent)
        || canonical.meta_cbor != metadata
        || canonical.payload_node_id != payload
        || canonical.meta_node_id != meta
        || canonical.revision_node_id != revision_node_id
        || canonical.revision_header_cbor
            != require_cbor_atom(store, revision_node_id, "missing revision header")?
    {
        return Err(invalid());
    }
    Ok((meta, payload))
}

#[cfg(test)]
fn empty() -> StagedBatch {
    StagedBatch {
        next_active_files: vec![],
        staged_vars: vec![],
        added: vec![],
        updated: vec![],
        unchanged: vec![],
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, reason = "test fixture")]
pub(crate) fn commit_empty_manifest(k: &mut ProjectGraphKernel) -> NodeId {
    let vars = prepare_manifest_commit(k.warp_id(), k.root_node_id(), None, empty())
        .expect("manifest")
        .batch_vars;
    k.commit_projection_batch(&vars).expect("publish manifest");
    vars.manifest_node_id
}

#[cfg(test)]
mod batch_integrity {
    #![allow(clippy::expect_used, reason = "test setup and contract assertions")]
    use super::*;
    use crate::ProjectName;
    use crate::rules::OP_COMMIT_PROJECTION_BATCH;

    #[test]
    fn batch_must_reference_current_generation_and_exact_membership() {
        let mut kernel =
            ProjectGraphKernel::bootstrap(ProjectName::parse("batch-test").expect("name"))
                .expect("boot");
        let mut vars =
            prepare_manifest_commit(kernel.warp_id(), kernel.root_node_id(), None, empty())
                .expect("manifest")
                .batch_vars;
        let bytes = vars.encode_cbor().expect("vars");
        kernel
            .apply_rewrite_intent(OP_COMMIT_PROJECTION_BATCH, &bytes)
            .expect("initial commit");
        let root = kernel.worldline_state().state_root();
        assert!(
            kernel
                .apply_rewrite_intent(OP_COMMIT_PROJECTION_BATCH, &bytes)
                .is_err()
        );
        vars.prev_manifest_id = Some(vars.manifest_node_id);
        assert!(kernel.commit_projection_batch(&vars).is_err());
        let active = inspect_active_manifest(&kernel).expect("inspect");
        let mut next = prepare_manifest_commit(
            kernel.warp_id(),
            kernel.root_node_id(),
            active.as_ref(),
            empty(),
        )
        .expect("manifest")
        .batch_vars;
        next.active_revision_node_ids.push(kernel.root_node_id());
        assert!(kernel.commit_projection_batch(&next).is_err());
        next.active_revision_node_ids
            .resize(MAX_PROJECTION_BATCH_FILES + 1, kernel.root_node_id());
        assert!(kernel.commit_projection_batch(&next).is_err());
        assert_eq!(kernel.worldline_state().state_root(), root);
        assert_eq!(kernel.worldline_state().tick_history().len(), 1);
    }
}
