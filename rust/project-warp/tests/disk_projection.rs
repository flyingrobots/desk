//! Integration, negative, restart-persistence, read-only guard, and multi-tick stress tests
//! for confined host disk projection into Echo project ticks (`flyingrobots/desk#159`).
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "integration test suite fails loudly"
)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use desk_host_confinement::{
    ByteLimit, ConfinedFile, ConfinedRootSet, ConfinementError, NonRegularFileKind, RootSpec,
};
use desk_project_warp::atoms::{
    AttachmentMetadata, AttachmentOrigin, ProjectionManifestData, ProjectionManifestHeader,
};
use desk_project_warp::disk_projection::{
    ActiveProjectionManifest, CommittedDiskProjection, ConfinedFileReader, ProjectionBudget,
    ProjectionEntrySpec, ProjectionPayloadEncoding, infer_media_type, inspect_active_manifest,
    inspect_active_manifest_in_store, project_confined_host_files, resnapshot_active_manifest,
};
use desk_project_warp::error::{BatchBudgetKind, DiskProjectionError};
use desk_project_warp::rules::OP_ATTACH_AGENT_REVISION;
use desk_project_warp::schema::{
    EDGE_HAS_ATTACHMENT, EDGE_HAS_MANIFEST, EDGE_HAS_META, EDGE_HAS_PAYLOAD,
    EDGE_HAS_PROJECTED_FILE, EDGE_PREV_MANIFEST, EDGE_PREV_REVISION, MAX_ATOM_BYTES,
    MAX_PROJECTION_BATCH_FILES, TY_AGENT_ATTACHMENT, TY_ATOM_CBOR, TY_ATOM_RAW, TY_ATTACHMENT_META,
    TY_ATTACHMENT_PAYLOAD, TY_PROJECT_ROOT, TY_PROJECTED_FILE, TY_PROJECTION_MANIFEST,
    TY_PROJECTION_MANIFEST_META, project_readonly_footprint_law, ty_id,
};
use desk_project_warp::{
    ActorId, AtomError, AtomQuery, AttachAgentRevisionRequest, ClosureQuery,
    EchoWarpAtomLawpackView, EchoWarpLawpackView, EdgeQuery, Guide, KernelError, MediaType,
    ProjectGraphKernel, ProjectName, ReadScope, VirtualPath, default_closure_selector,
};
use echo_edict_canonical::{CanonicalValueV1, encode_canonical_cbor_v1};
use warp_core::{
    ActualFootprintPosture, GraphStore, NodeId, NodeRecord, WorldlineState, make_node_id,
    make_warp_id,
};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempWorkspace {
    base: PathBuf,
    root: PathBuf,
    outside: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("desk-pw-proj-{label}-{}-{id}", std::process::id()));
        let root = base.join("root");
        let outside = base.join("outside");
        fs::create_dir_all(&root).expect("create root dir");
        fs::create_dir_all(&outside).expect("create outside dir");
        Self {
            base,
            root,
            outside,
        }
    }

    fn write_root_file(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let full = self.root.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&full, bytes).expect("write root file");
        full
    }

    fn write_outside_file(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let full = self.outside.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create outside parent dirs");
        }
        fs::write(&full, bytes).expect("write outside file");
        full
    }

    fn open_roots(&self) -> ConfinedRootSet {
        ConfinedRootSet::open([RootSpec::required(&self.root)]).expect("open confined root")
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn create_fifo(path: &Path) {
    let status = Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("invoke mkfifo");
    assert!(status.success(), "mkfifo must succeed for {path:?}");
}

struct CountingConfinedReader {
    inner: ConfinedRootSet,
    counts: RefCell<BTreeMap<String, usize>>,
}

impl CountingConfinedReader {
    fn new(inner: ConfinedRootSet) -> Self {
        Self {
            inner,
            counts: RefCell::new(BTreeMap::new()),
        }
    }

    fn counts_snapshot(&self) -> BTreeMap<String, usize> {
        self.counts.borrow().clone()
    }

    fn reset_counts(&self) {
        self.counts.borrow_mut().clear();
    }
}

impl ConfinedFileReader for CountingConfinedReader {
    fn read_confined(
        &self,
        path: &desk_host_confinement::VirtualPath,
        max_bytes: ByteLimit,
    ) -> Result<ConfinedFile, ConfinementError> {
        *self
            .counts
            .borrow_mut()
            .entry(path.as_str().to_owned())
            .or_insert(0) += 1;
        self.inner.read_file(path, max_bytes)
    }
}

fn full_scope(kernel: &ProjectGraphKernel, extra_nodes: &[NodeId]) -> ReadScope {
    let mut allowed_node_ids = BTreeSet::new();
    allowed_node_ids.insert(kernel.root_node_id());
    for id in extra_nodes {
        allowed_node_ids.insert(*id);
    }
    ReadScope {
        allowed_node_ids,
        allowed_node_types: BTreeSet::from([
            ty_id(TY_PROJECT_ROOT),
            ty_id(TY_AGENT_ATTACHMENT),
            ty_id(TY_PROJECTED_FILE),
            ty_id(TY_ATTACHMENT_META),
            ty_id(TY_ATTACHMENT_PAYLOAD),
            ty_id(TY_PROJECTION_MANIFEST),
            ty_id(TY_PROJECTION_MANIFEST_META),
        ]),
        allowed_edge_types: BTreeSet::from([
            ty_id(EDGE_HAS_ATTACHMENT),
            ty_id(EDGE_HAS_PROJECTED_FILE),
            ty_id(EDGE_HAS_MANIFEST),
            ty_id(EDGE_PREV_MANIFEST),
            ty_id(EDGE_PREV_REVISION),
            ty_id(EDGE_HAS_META),
            ty_id(EDGE_HAS_PAYLOAD),
        ]),
        allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_CBOR), ty_id(TY_ATOM_RAW)]),
    }
}

fn vpath(raw: &str) -> VirtualPath {
    VirtualPath::parse(raw).expect("valid virtual path")
}

fn sample_cbor_bytes(version: i128) -> Vec<u8> {
    encode_canonical_cbor_v1(&CanonicalValueV1::Map(vec![
        (
            CanonicalValueV1::Text("schema".to_owned()),
            CanonicalValueV1::Text("desk.config.v1".to_owned()),
        ),
        (
            CanonicalValueV1::Text("version".to_owned()),
            CanonicalValueV1::Integer(version),
        ),
    ]))
    .expect("encode canonical cbor")
}

struct RollbackSnapshot {
    tick: u64,
    state_root: [u8; 32],
    history_len: usize,
    manifest: Option<ActiveProjectionManifest>,
}

impl RollbackSnapshot {
    fn capture(kernel: &ProjectGraphKernel) -> Self {
        Self {
            tick: kernel.worldline_state().current_tick().as_u64(),
            state_root: kernel.worldline_state().state_root(),
            history_len: kernel.worldline_state().tick_history().len(),
            manifest: inspect_active_manifest(kernel).expect("inspect baseline"),
        }
    }

    fn assert_unchanged(&self, kernel: &ProjectGraphKernel, label: &str) {
        assert_eq!(
            kernel.worldline_state().current_tick().as_u64(),
            self.tick,
            "{label}: tick must not advance"
        );
        assert_eq!(
            kernel.worldline_state().state_root(),
            self.state_root,
            "{label}: state_root must remain byte-for-byte unchanged"
        );
        assert_eq!(
            kernel.worldline_state().tick_history().len(),
            self.history_len,
            "{label}: tick_history length must remain unchanged"
        );
        assert_eq!(
            inspect_active_manifest(kernel).expect("inspect after failure"),
            self.manifest,
            "{label}: active manifest must remain unchanged"
        );
    }
}

fn setup_rollback_fixture(
    label: &str,
) -> (
    TempWorkspace,
    ConfinedRootSet,
    ProjectGraphKernel,
    RollbackSnapshot,
) {
    let ws = TempWorkspace::new(label);
    ws.write_root_file("base.txt", b"initial committed content");
    ws.write_root_file("good_new.txt", b"would be added if not atomic");
    let roots = ws.open_roots();
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("proj-rollback").expect("name"))
            .expect("bootstrap");
    let baseline = project_confined_host_files(
        &mut kernel,
        &roots,
        &[ProjectionEntrySpec::new(vpath("base.txt"))],
        ProjectionBudget::pinned_default(),
    )
    .expect("baseline commit succeeds");
    assert_eq!(baseline.worldline_tick, 1);
    let snap = RollbackSnapshot::capture(&kernel);
    (ws, roots, kernel, snap)
}

fn verify_lawpack_readback(
    kernel: &ProjectGraphKernel,
    committed: &CommittedDiskProjection,
    rust_src: &[u8],
    cbor_doc: &[u8],
) {
    let _law = project_readonly_footprint_law().expect("footprint law parses in warp-core");
    let mut scope_nodes = vec![
        committed.manifest.manifest_node_id,
        committed.manifest.manifest_meta_node_id,
    ];
    for entry in &committed.manifest.entries {
        scope_nodes.push(entry.revision_node_id);
        scope_nodes.push(entry.meta_node_id);
        scope_nodes.push(entry.payload_node_id);
    }
    let scope = full_scope(kernel, &scope_nodes);
    let store = kernel.graph_store().expect("graph store");

    verify_warp_edges_and_closure(kernel, store, &scope, committed);
    verify_atom_readback(kernel, store, scope, committed, rust_src, cbor_doc);
}

fn verify_warp_edges_and_closure(
    kernel: &ProjectGraphKernel,
    store: &GraphStore,
    scope: &ReadScope,
    committed: &CommittedDiskProjection,
) {
    let mut view = EchoWarpLawpackView::new(store, scope.clone());
    let root_edges = view
        .outgoing_edges(&EdgeQuery {
            warp_id: kernel.warp_id(),
            node_id: kernel.root_node_id(),
            edge_type: ty_id(EDGE_HAS_MANIFEST),
        })
        .expect("root manifest edges");
    assert_eq!(root_edges.as_slice().len(), 1);
    assert_eq!(
        root_edges.as_slice()[0].to_id,
        committed.manifest.manifest_node_id
    );

    let file_edges = view
        .outgoing_edges(&EdgeQuery {
            warp_id: kernel.warp_id(),
            node_id: committed.manifest.manifest_node_id,
            edge_type: ty_id(EDGE_HAS_PROJECTED_FILE),
        })
        .expect("manifest projected file edges");
    assert_eq!(file_edges.as_slice().len(), 3);

    let closure = view
        .closure(
            &ClosureQuery {
                warp_id: kernel.warp_id(),
                node_id: kernel.root_node_id(),
                edge_types: vec![ty_id(EDGE_HAS_MANIFEST), ty_id(EDGE_HAS_PROJECTED_FILE)],
                max_nodes: 8,
                max_depth: 4,
                guide: Guide {
                    a: 0,
                    b: 0,
                    follow_a: true,
                    follow_b: true,
                    reach: 4,
                },
            },
            default_closure_selector,
        )
        .expect("closure over root -> manifest -> projected files succeeds");
    assert_eq!(
        closure.nodes.len(),
        5,
        "root + manifest + 3 projected files"
    );
    assert!(closure.nodes.iter().all(|row| row.atom_bytes.len() <= 64));
}

fn verify_atom_readback(
    kernel: &ProjectGraphKernel,
    store: &GraphStore,
    scope: ReadScope,
    committed: &CommittedDiskProjection,
    rust_src: &[u8],
    cbor_doc: &[u8],
) {
    let mut atom_view = EchoWarpAtomLawpackView::new(store, scope);
    let header_bytes = atom_view
        .read_atom(&AtomQuery {
            warp_id: kernel.warp_id(),
            node_id: committed.manifest.manifest_node_id,
            type_id: ty_id(TY_ATOM_CBOR),
        })
        .expect("read manifest header");
    let header = ProjectionManifestHeader::from_cbor_bytes(header_bytes.as_bytes())
        .expect("decode manifest header");
    assert_eq!(header.generation, 1);
    assert_eq!(header.entry_count, 3);

    let meta_bytes = atom_view
        .read_atom(&AtomQuery {
            warp_id: kernel.warp_id(),
            node_id: committed.manifest.manifest_meta_node_id,
            type_id: ty_id(TY_ATOM_CBOR),
        })
        .expect("read manifest meta");
    let manifest_data =
        ProjectionManifestData::from_cbor_bytes(meta_bytes.as_bytes()).expect("decode manifest");
    assert_eq!(manifest_data.entries.len(), 3);

    let cbor_entry = committed
        .manifest
        .entry(&vpath("meta/config.cbor"))
        .expect("cbor entry");
    assert_eq!(cbor_entry.media_type.as_str(), "application/cbor");
    assert_eq!(cbor_entry.payload_atom_type, ty_id(TY_ATOM_CBOR));
    let cbor_atom = atom_view
        .read_atom(&AtomQuery {
            warp_id: kernel.warp_id(),
            node_id: cbor_entry.payload_node_id,
            type_id: ty_id(TY_ATOM_CBOR),
        })
        .expect("read cbor atom");
    assert_eq!(cbor_atom.as_bytes(), cbor_doc);

    let rust_entry = committed
        .manifest
        .entry(&vpath("src/lib.rs"))
        .expect("rust entry");
    let rust_meta_bytes = atom_view
        .read_atom(&AtomQuery {
            warp_id: kernel.warp_id(),
            node_id: rust_entry.meta_node_id,
            type_id: ty_id(TY_ATOM_CBOR),
        })
        .expect("read rust meta");
    let rust_meta =
        AttachmentMetadata::from_cbor_bytes(rust_meta_bytes.as_bytes()).expect("decode rust meta");
    assert_eq!(rust_meta.media_type.as_str(), "text/x-rust");
    assert_eq!(
        rust_meta.origin,
        AttachmentOrigin::ReadOnlyDiskProjection {
            source_digest: *blake3::hash(rust_src).as_bytes(),
        }
    );
    assert_eq!(atom_view.budget_usage().write_bytes, 0);
}

#[test]
fn atomic_multi_file_projection_commits_one_tick_and_reads_each_file_once() {
    // Oracle: flyingrobots/desk#159 AC-1, AC-2, AC-4 & F-11/F-15.
    let ws = TempWorkspace::new("atomic-commit");
    let rust_src = b"pub fn answer() -> u32 { 42 }\n";
    let md_doc = b"# Project Guide\n\nRead-only snapshot.\n";
    let cbor_doc = sample_cbor_bytes(1);

    ws.write_root_file("src/lib.rs", rust_src);
    ws.write_root_file("docs/guide.md", md_doc);
    ws.write_root_file("meta/config.cbor", &cbor_doc);

    let reader = CountingConfinedReader::new(ws.open_roots());
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("proj-atomic").expect("name"))
            .expect("bootstrap");

    let specs = vec![
        ProjectionEntrySpec::new(vpath("src/lib.rs")),
        ProjectionEntrySpec::new(vpath("docs/guide.md")),
        ProjectionEntrySpec::new(vpath("meta/config.cbor")),
    ];

    let committed = project_confined_host_files(
        &mut kernel,
        &reader,
        &specs,
        ProjectionBudget::pinned_default(),
    )
    .expect("atomic multi-file projection succeeds");

    assert!(committed.committed_new_tick);
    assert_eq!(committed.worldline_tick, 1);
    assert_eq!(kernel.worldline_state().current_tick().as_u64(), 1);
    assert_eq!(kernel.worldline_state().tick_history().len(), 1);
    assert!(committed.patch_digest.is_some());
    assert_eq!(committed.manifest.generation, 1);
    assert_eq!(committed.manifest.parent_manifest_id, None);
    assert_eq!(committed.added.len(), 3);
    assert_eq!(committed.updated.len(), 0);
    assert_eq!(committed.removed.len(), 0);
    assert_eq!(committed.unchanged.len(), 0);

    let footprints = kernel.worldline_state().last_execution_footprints();
    assert_ne!(footprints.len(), 0);
    assert!(
        footprints
            .iter()
            .all(|fp| fp.posture() == ActualFootprintPosture::RecordedAndEnforced),
        "projection batch rule must run under RecordedAndEnforced posture"
    );

    let counts = reader.counts_snapshot();
    assert_eq!(counts.len(), 3);
    assert_eq!(counts.get("src/lib.rs"), Some(&1));
    assert_eq!(counts.get("docs/guide.md"), Some(&1));
    assert_eq!(counts.get("meta/config.cbor"), Some(&1));

    verify_lawpack_readback(&kernel, &committed, rust_src, &cbor_doc);
}

#[test]
fn atomic_batch_rollback_on_symlink_hardlink_fifo_and_missing_files() {
    // Oracle: flyingrobots/desk#159 AC-1 & Known failure modes (host confinement failures).
    let (ws, roots, mut kernel, snap) = setup_rollback_fixture("rollback-confinement");
    let outside_secret = ws.write_outside_file("secret.txt", b"outside root secret");
    symlink(&outside_secret, ws.root.join("escape_link.txt")).expect("create leaf symlink");
    symlink(&ws.outside, ws.root.join("dir_escape")).expect("create dir symlink");
    let hardlink_source = ws.write_outside_file("shared_inode.txt", b"hardlinked outside");
    fs::hard_link(&hardlink_source, ws.root.join("hardlink.txt")).expect("create hard link");
    create_fifo(&ws.root.join("pipe.fifo"));

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("good_new.txt")),
            ProjectionEntrySpec::new(vpath("escape_link.txt")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("leaf symlink must fail batch");
    assert!(matches!(
        err,
        DiskProjectionError::Confinement {
            source: ConfinementError::SymlinkRejected { .. },
            ..
        }
    ));
    snap.assert_unchanged(&kernel, "leaf symlink");

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("good_new.txt")),
            ProjectionEntrySpec::new(vpath("dir_escape/secret.txt")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("dir symlink must fail batch");
    assert!(matches!(
        err,
        DiskProjectionError::Confinement {
            source: ConfinementError::SymlinkRejected { .. },
            ..
        }
    ));
    snap.assert_unchanged(&kernel, "dir symlink");

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("good_new.txt")),
            ProjectionEntrySpec::new(vpath("hardlink.txt")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("hard link must fail batch");
    assert!(matches!(
        err,
        DiskProjectionError::Confinement {
            source: ConfinementError::HardLinkRejected { nlink: 2, .. },
            ..
        }
    ));
    snap.assert_unchanged(&kernel, "hardlink");

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("good_new.txt")),
            ProjectionEntrySpec::new(vpath("pipe.fifo")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("fifo must fail batch");
    assert!(matches!(
        err,
        DiskProjectionError::Confinement {
            source: ConfinementError::NotRegularFile {
                kind: NonRegularFileKind::Fifo,
                ..
            },
            ..
        }
    ));
    snap.assert_unchanged(&kernel, "fifo");

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("good_new.txt")),
            ProjectionEntrySpec::new(vpath("does_not_exist.txt")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("missing file must fail batch");
    assert!(matches!(
        err,
        DiskProjectionError::Confinement {
            source: ConfinementError::NotFound { .. },
            ..
        }
    ));
    snap.assert_unchanged(&kernel, "missing file");
}

#[test]
fn atomic_batch_rollback_on_oversized_bad_cbor_duplicate_and_budget_failures() {
    // Oracle: flyingrobots/desk#159 AC-1 & Risks (size, validation, duplicate, budget ceilings).
    let (ws, roots, mut kernel, snap) = setup_rollback_fixture("rollback-validation");
    ws.write_root_file("oversized.bin", &vec![0xAB; MAX_ATOM_BYTES + 1]);
    ws.write_root_file("bad.cbor", &[0xf9, 0x80, 0x00]); // IEEE 754 -0.0 rejected
    ws.write_root_file("chunk_a.txt", &[b'a'; 60]);
    ws.write_root_file("chunk_b.txt", &[b'b'; 60]);

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("good_new.txt")),
            ProjectionEntrySpec::new(vpath("oversized.bin")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("oversized file must fail batch");
    assert!(matches!(
        err,
        DiskProjectionError::Confinement {
            source: ConfinementError::SizeLimitExceeded { .. },
            ..
        }
    ));
    snap.assert_unchanged(&kernel, "oversized file");

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("good_new.txt")),
            ProjectionEntrySpec::new(vpath("bad.cbor")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("non-canonical CBOR must fail batch");
    assert!(matches!(
        err,
        DiskProjectionError::Atom(AtomError::CanonicalCbor(_))
    ));
    snap.assert_unchanged(&kernel, "bad cbor");

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("good_new.txt")),
            ProjectionEntrySpec::new(vpath("good_new.txt")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("duplicate path must fail batch");
    assert!(matches!(err, DiskProjectionError::DuplicatePath { .. }));
    snap.assert_unchanged(&kernel, "duplicate path");

    let tight_budget = ProjectionBudget::new(16, 4096, 100).expect("valid tight budget");
    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("chunk_a.txt")),
            ProjectionEntrySpec::new(vpath("chunk_b.txt")),
        ],
        tight_budget,
    )
    .expect_err("aggregate byte budget overflow must fail atomically");
    assert!(matches!(
        err,
        DiskProjectionError::BatchBudgetExceeded {
            kind: BatchBudgetKind::TotalBytes,
            observed: 120,
            limit: 100,
        }
    ));
    snap.assert_unchanged(&kernel, "total bytes budget");

    let too_many: Vec<ProjectionEntrySpec> = (0..=MAX_PROJECTION_BATCH_FILES)
        .map(|i| ProjectionEntrySpec::new(vpath(&format!("f_{i}.txt"))))
        .collect();
    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &too_many,
        ProjectionBudget::pinned_default(),
    )
    .expect_err("exceeding 16 files must fail atomically");
    assert!(matches!(
        err,
        DiskProjectionError::BatchBudgetExceeded {
            kind: BatchBudgetKind::FileCount,
            observed,
            limit,
        } if observed == MAX_PROJECTION_BATCH_FILES + 1 && limit == MAX_PROJECTION_BATCH_FILES
    ));
    snap.assert_unchanged(&kernel, "file count budget");
}

fn replay_tick_and_inspect(
    replayed: &mut warp_core::WarpState,
    kernel: &ProjectGraphKernel,
    tick_index: usize,
    expected_root: [u8; 32],
) -> ActiveProjectionManifest {
    let history = kernel.worldline_state().tick_history();
    let root_key = *kernel.worldline_state().root();
    history[tick_index]
        .2
        .apply_to_state(replayed)
        .expect("replay tick patch");
    assert_eq!(
        WorldlineState::new(replayed.clone(), root_key)
            .expect("replayed worldline")
            .state_root(),
        expected_root
    );
    inspect_active_manifest_in_store(
        replayed.store(&kernel.warp_id()).expect("store"),
        kernel.root_node_id(),
    )
    .expect("inspect replayed manifest")
    .expect("manifest exists at replayed tick")
}

#[test]
fn update_and_removal_lifecycle_preserves_prior_echo_ticks_replayable() {
    // Oracle: flyingrobots/desk#159 Golden test plan & AC-3.
    let ws = TempWorkspace::new("update-remove");
    ws.write_root_file("a.txt", b"alpha v1");
    ws.write_root_file("b.md", b"# Beta v1");
    ws.write_root_file("c.json", b"{\"v\":1}");

    let roots = ws.open_roots();
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("proj-lifecycle").expect("name"))
            .expect("bootstrap");

    let t1 = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("a.txt")),
            ProjectionEntrySpec::new(vpath("b.md")),
            ProjectionEntrySpec::new(vpath("c.json")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect("tick 1");
    let a_v1 = t1.manifest.entry(&vpath("a.txt")).expect("a v1").clone();
    let b_v1 = t1.manifest.entry(&vpath("b.md")).expect("b v1").clone();
    let c_v1 = t1.manifest.entry(&vpath("c.json")).expect("c v1").clone();

    ws.write_root_file("b.md", b"# Beta v2 updated");
    let t2 = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("a.txt")),
            ProjectionEntrySpec::new(vpath("b.md")),
            ProjectionEntrySpec::new(vpath("c.json")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect("tick 2");
    assert_eq!(t2.worldline_tick, 2);
    assert_eq!(t2.manifest.generation, 2);
    assert_eq!(
        t2.manifest.parent_manifest_id,
        Some(t1.manifest.manifest_node_id)
    );
    assert_eq!(t2.updated, vec![vpath("b.md")]);
    assert_eq!(t2.unchanged, vec![vpath("a.txt"), vpath("c.json")]);
    assert_eq!(
        t2.manifest
            .entry(&vpath("a.txt"))
            .expect("a v2")
            .revision_node_id,
        a_v1.revision_node_id
    );
    let b_v2 = t2.manifest.entry(&vpath("b.md")).expect("b v2");
    assert_eq!(b_v2.revision, 2);
    let prev_targets: Vec<NodeId> = kernel
        .graph_store()
        .expect("store")
        .edges_from(&b_v2.revision_node_id)
        .filter(|e| e.ty == ty_id(EDGE_PREV_REVISION))
        .map(|e| e.to)
        .collect();
    assert_eq!(prev_targets, vec![b_v1.revision_node_id]);

    let t3 = project_confined_host_files(
        &mut kernel,
        &roots,
        &[
            ProjectionEntrySpec::new(vpath("a.txt")),
            ProjectionEntrySpec::new(vpath("b.md")),
        ],
        ProjectionBudget::pinned_default(),
    )
    .expect("tick 3");
    assert_eq!(t3.worldline_tick, 3);
    assert_eq!(t3.removed, vec![vpath("c.json")]);
    assert!(t3.manifest.entry(&vpath("c.json")).is_none());

    let store_t3 = kernel.graph_store().expect("store t3");
    let active_proj_targets: BTreeSet<NodeId> = store_t3
        .edges_from(&t3.manifest.manifest_node_id)
        .filter(|e| e.ty == ty_id(EDGE_HAS_PROJECTED_FILE))
        .map(|e| e.to)
        .collect();
    assert!(!active_proj_targets.contains(&c_v1.revision_node_id));
    assert_eq!(active_proj_targets.len(), 2);

    let kernel = ProjectGraphKernel::from_worldline_state(kernel.worldline_state().clone())
        .expect("resume full history");
    assert_eq!(kernel.worldline_state().tick_history().len(), 3);
    assert_eq!(kernel.worldline_state().current_tick().as_u64(), 3);
    verify_manifest_ranges(&kernel, &t3.manifest, &t2.manifest);
    let mut replayed = kernel.worldline_state().initial_state().clone();
    let m1 = replay_tick_and_inspect(&mut replayed, &kernel, 0, t1.state_root);
    assert_eq!(m1.entries.len(), 3);
    assert_eq!(
        m1.entry(&vpath("c.json"))
            .expect("c at t1")
            .revision_node_id,
        c_v1.revision_node_id
    );
    let m2 = replay_tick_and_inspect(&mut replayed, &kernel, 1, t2.state_root);
    assert_eq!(m2.entry(&vpath("b.md")).expect("b at t2").revision, 2);
    let m3 = replay_tick_and_inspect(&mut replayed, &kernel, 2, t3.state_root);
    assert_eq!(m3.entries.len(), 2);
    assert!(m3.entry(&vpath("c.json")).is_none());
}

#[test]
fn empty_manifest_and_unchanged_resnapshot_are_deterministic_and_idempotent() {
    // Oracle: flyingrobots/desk#159 Edges test plan.
    let ws = TempWorkspace::new("empty-idempotent");
    ws.write_root_file("one.txt", b"hello one");
    ws.write_root_file("two.txt", b"hello two");
    let reader = CountingConfinedReader::new(ws.open_roots());

    let mut kernel = ProjectGraphKernel::bootstrap(ProjectName::parse("proj-edges").expect("name"))
        .expect("bootstrap");

    let empty1 = project_confined_host_files(
        &mut kernel,
        &reader,
        &[],
        ProjectionBudget::pinned_default(),
    )
    .expect("empty manifest succeeds");
    assert!(empty1.committed_new_tick);
    assert_eq!(empty1.worldline_tick, 1);
    assert_eq!(empty1.manifest.generation, 1);
    assert_eq!(empty1.manifest.entries.len(), 0);

    let empty2 = project_confined_host_files(
        &mut kernel,
        &reader,
        &[],
        ProjectionBudget::pinned_default(),
    )
    .expect("repeat empty manifest succeeds");
    assert!(!empty2.committed_new_tick);
    assert_eq!(empty2.worldline_tick, 1);
    assert_eq!(empty2.state_root, empty1.state_root);
    assert_eq!(empty2.patch_digest, None);

    let specs = vec![
        ProjectionEntrySpec::new(vpath("one.txt")),
        ProjectionEntrySpec::new(vpath("two.txt")),
    ];
    let populated = project_confined_host_files(
        &mut kernel,
        &reader,
        &specs,
        ProjectionBudget::pinned_default(),
    )
    .expect("populate succeeds");
    assert!(populated.committed_new_tick);
    assert_eq!(populated.worldline_tick, 2);

    reader.reset_counts();
    let resnap =
        resnapshot_active_manifest(&mut kernel, &reader, ProjectionBudget::pinned_default())
            .expect("resnapshot unchanged succeeds");
    assert!(!resnap.committed_new_tick);
    assert_eq!(resnap.worldline_tick, 2);
    assert_eq!(resnap.state_root, populated.state_root);
    assert_eq!(resnap.manifest, populated.manifest);
    assert_eq!(resnap.unchanged, vec![vpath("one.txt"), vpath("two.txt")]);
    assert_eq!(reader.counts_snapshot().get("one.txt"), Some(&1));
    assert_eq!(reader.counts_snapshot().get("two.txt"), Some(&1));

    let cleared = project_confined_host_files(
        &mut kernel,
        &reader,
        &[],
        ProjectionBudget::pinned_default(),
    )
    .expect("clear manifest succeeds");
    assert!(cleared.committed_new_tick);
    assert_eq!(cleared.worldline_tick, 3);
    assert_eq!(cleared.manifest.generation, 3);
    assert_eq!(cleared.manifest.entries.len(), 0);
    assert_eq!(cleared.removed, vec![vpath("one.txt"), vpath("two.txt")]);
}

#[test]
fn restart_reconstructs_manifest_from_echo_graph_and_resnapshots_deterministically() {
    // Oracle: flyingrobots/desk#159 AC-3 & F-11 (zero ephemeral host state across restart).
    let ws = TempWorkspace::new("restart");
    ws.write_root_file("config.toml", b"mode = \"strict\"\n");
    ws.write_root_file("notes/plan.custom", b"plan v1");

    let run_with_restart = |ws: &TempWorkspace| {
        ws.write_root_file("notes/plan.custom", b"plan v1");
        let roots = ws.open_roots();
        let mut kernel_a =
            ProjectGraphKernel::bootstrap(ProjectName::parse("proj-restart").expect("name"))
                .expect("bootstrap");

        let custom_media = MediaType::parse("text/vnd.desk-plan").expect("media");
        let initial = project_confined_host_files(
            &mut kernel_a,
            &roots,
            &[
                ProjectionEntrySpec::new(vpath("config.toml")),
                ProjectionEntrySpec::new(vpath("notes/plan.custom"))
                    .with_media_type(custom_media.clone()),
            ],
            ProjectionBudget::pinned_default(),
        )
        .expect("initial commit");

        let persisted_warp_state = kernel_a.worldline_state().warp_state().clone();
        let persisted_root = *kernel_a.worldline_state().root();
        drop(kernel_a);

        let restored_worldline =
            WorldlineState::new(persisted_warp_state, persisted_root).expect("restore worldline");
        let mut kernel_b =
            ProjectGraphKernel::from_worldline_state(restored_worldline).expect("reconstruct");

        assert_eq!(kernel_b.worldline_state().current_tick().as_u64(), 0);
        assert_eq!(kernel_b.worldline_state().tick_history().len(), 0);
        let restored_manifest = inspect_active_manifest(&kernel_b)
            .expect("inspect after restart")
            .expect("manifest must survive restart");
        assert_eq!(restored_manifest, initial.manifest);
        assert_eq!(
            restored_manifest
                .entry(&vpath("notes/plan.custom"))
                .expect("custom entry")
                .media_type,
            custom_media
        );

        ws.write_root_file("notes/plan.custom", b"plan v2 after restart");
        let resnap =
            resnapshot_active_manifest(&mut kernel_b, &roots, ProjectionBudget::pinned_default())
                .expect("resnapshot after restart succeeds");
        assert!(resnap.committed_new_tick);
        assert_eq!(resnap.manifest.generation, 2);
        assert_eq!(resnap.updated, vec![vpath("notes/plan.custom")]);
        assert_eq!(resnap.unchanged, vec![vpath("config.toml")]);
        let updated_entry = resnap
            .manifest
            .entry(&vpath("notes/plan.custom"))
            .expect("updated entry");
        assert_eq!(updated_entry.revision, 2);
        assert_eq!(updated_entry.media_type, custom_media);
        (initial, resnap)
    };

    let (init_1, resnap_1) = run_with_restart(&ws);
    let (init_2, resnap_2) = run_with_restart(&ws);
    assert_eq!(init_1.state_root, init_2.state_root);
    assert_eq!(resnap_1.state_root, resnap_2.state_root);
    assert_eq!(resnap_1.patch_digest, resnap_2.patch_digest);
    assert_eq!(resnap_1.manifest, resnap_2.manifest);
}

fn encode_forged_attach_vars(
    root_node_id: NodeId,
    revision_node_id: NodeId,
    meta_node_id: NodeId,
    payload_node_id: NodeId,
    revision_node_type: warp_core::TypeId,
) -> Vec<u8> {
    encode_canonical_cbor_v1(&CanonicalValueV1::Map(vec![
        (
            CanonicalValueV1::Text("meta_cbor".to_owned()),
            CanonicalValueV1::Bytes(vec![0xa0]),
        ),
        (
            CanonicalValueV1::Text("meta_node_id".to_owned()),
            CanonicalValueV1::Bytes(meta_node_id.0.to_vec()),
        ),
        (
            CanonicalValueV1::Text("parent_node_id".to_owned()),
            CanonicalValueV1::Null,
        ),
        (
            CanonicalValueV1::Text("payload_atom_type".to_owned()),
            CanonicalValueV1::Bytes(ty_id(TY_ATOM_RAW).0.to_vec()),
        ),
        (
            CanonicalValueV1::Text("payload_bytes".to_owned()),
            CanonicalValueV1::Bytes(b"tampered".to_vec()),
        ),
        (
            CanonicalValueV1::Text("payload_node_id".to_owned()),
            CanonicalValueV1::Bytes(payload_node_id.0.to_vec()),
        ),
        (
            CanonicalValueV1::Text("revision_header_cbor".to_owned()),
            CanonicalValueV1::Bytes(vec![0xa0]),
        ),
        (
            CanonicalValueV1::Text("revision_node_id".to_owned()),
            CanonicalValueV1::Bytes(revision_node_id.0.to_vec()),
        ),
        (
            CanonicalValueV1::Text("revision_node_type".to_owned()),
            CanonicalValueV1::Bytes(revision_node_type.0.to_vec()),
        ),
        (
            CanonicalValueV1::Text("root_edge_type".to_owned()),
            CanonicalValueV1::Bytes(ty_id(EDGE_HAS_ATTACHMENT).0.to_vec()),
        ),
        (
            CanonicalValueV1::Text("root_node_id".to_owned()),
            CanonicalValueV1::Bytes(root_node_id.0.to_vec()),
        ),
    ]))
    .expect("encode forged vars")
}

#[test]
fn readonly_projected_file_mutation_attempts_are_rejected_by_echo_rules() {
    // Oracle: flyingrobots/desk#159 AC-4 & flyingrobots/desk#3 AC-3.
    let ws = TempWorkspace::new("readonly-guard");
    ws.write_root_file("src/main.rs", b"fn main() {}\n");
    let roots = ws.open_roots();
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("proj-ro-guard").expect("name"))
            .expect("bootstrap");

    let committed = project_confined_host_files(
        &mut kernel,
        &roots,
        &[ProjectionEntrySpec::new(vpath("src/main.rs"))],
        ProjectionBudget::pinned_default(),
    )
    .expect("project src/main.rs");
    let projected_entry = committed
        .manifest
        .entry(&vpath("src/main.rs"))
        .expect("entry");
    let snap = RollbackSnapshot::capture(&kernel);

    // 1. Agent attachment shadowing an active projected path is rejected.
    let err = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: vpath("src/main.rs"),
            revision: 1,
            author: ActorId::parse("agent-writer").expect("actor"),
            media_type: MediaType::parse("text/x-rust").expect("media"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: b"fn main() { panic!(); }\n".to_vec(),
            parent_node_id: None,
        })
        .expect_err("shadowing projected file path must fail");
    assert!(matches!(
        err,
        KernelError::ReadOnlyProjectedFileMutationRejected { .. }
    ));
    snap.assert_unchanged(&kernel, "shadow projected path");

    // 2. Agent attachment using a read-only ProjectedFile node as parent is rejected.
    let err = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: vpath("agent/forked.rs"),
            revision: 2,
            author: ActorId::parse("agent-writer").expect("actor"),
            media_type: MediaType::parse("text/x-rust").expect("media"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: b"forked from projected".to_vec(),
            parent_node_id: Some(projected_entry.revision_node_id),
        })
        .expect_err("using ProjectedFile as agent parent must fail");
    assert!(matches!(
        err,
        KernelError::ReadOnlyProjectedFileMutationRejected { .. }
    ));
    snap.assert_unchanged(&kernel, "projected parent");

    // 3. Forged EINT targeting ProjectedFile, ProjectionManifest, or emitting TY_PROJECTED_FILE.
    for (label, target_rev, rev_ty) in [
        (
            "overwrite ProjectedFile",
            projected_entry.revision_node_id,
            ty_id(TY_AGENT_ATTACHMENT),
        ),
        (
            "overwrite ProjectionManifest",
            committed.manifest.manifest_node_id,
            ty_id(TY_AGENT_ATTACHMENT),
        ),
        (
            "emit TY_PROJECTED_FILE via agent op",
            NodeId([0x77; 32]),
            ty_id(TY_PROJECTED_FILE),
        ),
    ] {
        let forged = encode_forged_attach_vars(
            kernel.root_node_id(),
            target_rev,
            projected_entry.meta_node_id,
            projected_entry.payload_node_id,
            rev_ty,
        );
        let err = kernel
            .apply_rewrite_intent(OP_ATTACH_AGENT_REVISION, &forged)
            .expect_err(label);
        assert!(matches!(
            err,
            KernelError::ReadOnlyProjectedFileMutationRejected { .. }
        ));
        snap.assert_unchanged(&kernel, label);
    }

    // 4. Unknown EINT op fails cleanly without advancing ticks.
    assert_eq!(
        kernel.apply_rewrite_intent(0xDEAD_BEEF, &[]),
        Err(KernelError::UnknownRewriteOp { op_id: 0xDEAD_BEEF })
    );
    snap.assert_unchanged(&kernel, "unknown op");

    // 5. Positive control: unrelated agent attachment succeeds alongside projected manifest.
    let agent_rev = kernel
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: vpath("agent/scratch.md"),
            revision: 1,
            author: ActorId::parse("agent-writer").expect("actor"),
            media_type: MediaType::parse("text/markdown").expect("media"),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: b"# Agent Note\n".to_vec(),
            parent_node_id: None,
        })
        .expect("unrelated agent attachment succeeds");
    assert_eq!(agent_rev.worldline_tick, 2);
}

#[test]
fn media_type_inference_preservation_and_canonical_cbor_encoding() {
    // Oracle: flyingrobots/desk#159 AC-4 & F-15.
    let cases = [
        ("src/main.rs", "text/x-rust"),
        ("web/app.ts", "text/typescript"),
        ("docs/README.MD", "text/markdown"),
        ("data/items.json", "application/json"),
        ("Cargo.toml", "application/toml"),
        ("state/snap.cbor", "application/cbor"),
        ("notes/log.txt", "text/plain"),
        ("assets/icon.svg", "image/svg+xml"),
        ("blobs/raw.unknownext", "application/octet-stream"),
        ("Makefile", "application/octet-stream"),
    ];
    for (raw_path, expected) in cases {
        let inferred = infer_media_type(&vpath(raw_path));
        assert_eq!(inferred.as_str(), expected, "path {raw_path}");
    }

    let ws = TempWorkspace::new("cbor-encoding");
    let valid_cbor = sample_cbor_bytes(7);
    ws.write_root_file("data/payload.bin", &valid_cbor);
    let non_canonical_cbor = [0xa2u8, 0x61, b'z', 0x01, 0x61, b'a', 0x02];
    ws.write_root_file("data/unsorted.bin", &non_canonical_cbor);

    let roots = ws.open_roots();
    let mut kernel = ProjectGraphKernel::bootstrap(ProjectName::parse("proj-cbor").expect("name"))
        .expect("bootstrap");

    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &[ProjectionEntrySpec::new(vpath("data/unsorted.bin"))
            .with_payload_encoding(ProjectionPayloadEncoding::CanonicalCbor)],
        ProjectionBudget::pinned_default(),
    )
    .expect_err("non-canonical CBOR must be rejected");
    assert!(matches!(
        err,
        DiskProjectionError::Atom(AtomError::CanonicalCbor(_))
    ));
    assert_eq!(kernel.worldline_state().current_tick().as_u64(), 0);

    let ok = project_confined_host_files(
        &mut kernel,
        &roots,
        &[ProjectionEntrySpec::new(vpath("data/payload.bin"))
            .with_media_type(MediaType::parse("application/vnd.desk.state+cbor").expect("mt"))
            .with_payload_encoding(ProjectionPayloadEncoding::CanonicalCbor)],
        ProjectionBudget::pinned_default(),
    )
    .expect("canonical CBOR succeeds");
    let entry = ok
        .manifest
        .entry(&vpath("data/payload.bin"))
        .expect("entry");
    assert_eq!(entry.media_type.as_str(), "application/vnd.desk.state+cbor");
    assert_eq!(entry.payload_atom_type, ty_id(TY_ATOM_CBOR));
}

fn execute_stress_run(label: &str, seed: u64) -> Vec<(u64, [u8; 32], Option<[u8; 32]>)> {
    const ROUNDS: usize = 40;
    const POOL_SIZE: usize = 12;

    let ws = TempWorkspace::new(label);
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("proj-stress").expect("name"))
            .expect("bootstrap");
    let roots = ws.open_roots();

    let mut rng = seed;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };

    let mut active_set: BTreeSet<usize> = BTreeSet::new();
    let mut expected_roots = Vec::new();

    for round in 0..ROUNDS {
        for slot in 0..POOL_SIZE {
            let roll = next_u64() % 10;
            let rel = format!("dir/file_{slot:02}.txt");
            if roll < 3 {
                active_set.remove(&slot);
            } else if roll < 7 {
                active_set.insert(slot);
                let content = format!("round={round} slot={slot} nonce={}\n", next_u64());
                ws.write_root_file(&rel, content.as_bytes());
            } else if !active_set.contains(&slot) {
                active_set.insert(slot);
                ws.write_root_file(&rel, format!("init slot={slot}\n").as_bytes());
            }
        }

        let specs: Vec<ProjectionEntrySpec> = active_set
            .iter()
            .map(|slot| ProjectionEntrySpec::new(vpath(&format!("dir/file_{slot:02}.txt"))))
            .collect();
        let committed = project_confined_host_files(
            &mut kernel,
            &roots,
            &specs,
            ProjectionBudget::pinned_default(),
        )
        .unwrap_or_else(|err| panic!("stress seed={seed:#x} round={round} failed: {err}"));

        let store = kernel.graph_store().expect("store");
        let mut scope_nodes = vec![committed.manifest.manifest_node_id];
        for entry in &committed.manifest.entries {
            scope_nodes.push(entry.revision_node_id);
        }
        let mut view = EchoWarpLawpackView::new(store, full_scope(&kernel, &scope_nodes));
        let root_edges = view
            .outgoing_edges(&EdgeQuery {
                warp_id: kernel.warp_id(),
                node_id: kernel.root_node_id(),
                edge_type: ty_id(EDGE_HAS_MANIFEST),
            })
            .expect("root manifest edges stay within echo.warp@1 ceiling");
        assert_eq!(root_edges.as_slice().len(), 1);
        let file_edges = view
            .outgoing_edges(&EdgeQuery {
                warp_id: kernel.warp_id(),
                node_id: committed.manifest.manifest_node_id,
                edge_type: ty_id(EDGE_HAS_PROJECTED_FILE),
            })
            .expect("manifest projected file edges stay within echo.warp@1 ceiling");
        assert_eq!(file_edges.as_slice().len(), active_set.len());

        expected_roots.push((
            committed.worldline_tick,
            committed.state_root,
            committed.patch_digest,
        ));
    }

    let mut replayed = kernel.worldline_state().initial_state().clone();
    let history = kernel.worldline_state().tick_history();
    assert!(
        history.len() >= 30,
        "expected >= 30 ticks, got {}",
        history.len()
    );
    for (idx, (snapshot, _receipt, _patch)) in history.iter().enumerate() {
        let _ = replay_tick_and_inspect(&mut replayed, &kernel, idx, snapshot.state_root);
    }

    expected_roots
}

#[test]
fn stress_dozens_of_multi_file_updates_and_removals_preserve_determinism_and_fanout_bounds() {
    // Oracle: flyingrobots/desk#159 Fuzz and stress test plan + F-7 ProjectRoot fanout bound.
    const SEED: u64 = 0x5EED_0159_C0DE_CAFE;
    let run_a = execute_stress_run("stress-a", SEED);
    let run_b = execute_stress_run("stress-b", SEED);
    assert_eq!(
        run_a, run_b,
        "seed={SEED:#x}: two independent 40-round stress runs must produce identical ticks, state roots, and patch digests"
    );
}

#[test]
fn budget_validation_manifest_cbor_ceiling_and_restart_validation_errors() {
    // Oracle: flyingrobots/desk#159 Risks (aggregate & manifest atom budgets) & invalid restart state.
    assert!(matches!(
        ProjectionBudget::new(MAX_PROJECTION_BATCH_FILES + 1, MAX_ATOM_BYTES, 65_536),
        Err(DiskProjectionError::InvalidBudget { .. })
    ));
    assert!(matches!(
        ProjectionBudget::new(16, MAX_ATOM_BYTES + 1, 65_536),
        Err(DiskProjectionError::InvalidBudget { .. })
    ));
    assert!(matches!(
        ProjectionBudget::new(16, MAX_ATOM_BYTES, 65_537),
        Err(DiskProjectionError::InvalidBudget { .. })
    ));

    // Reconstructing a kernel from a non-project WorldlineState fails closed.
    let rogue_warp = make_warp_id("rogue");
    let rogue_root = make_node_id("rogue/root");
    let mut rogue_store = GraphStore::new(rogue_warp);
    rogue_store.insert_node(
        rogue_root,
        NodeRecord {
            ty: ty_id(TY_ATTACHMENT_PAYLOAD),
        },
    );
    let rogue_state = WorldlineState::from_root_store(rogue_store, rogue_root).expect("state");
    assert!(matches!(
        ProjectGraphKernel::from_worldline_state(rogue_state),
        Err(KernelError::InvalidProjectState { .. })
    ));

    let ws = TempWorkspace::new("budget-edges");
    let roots = ws.open_roots();
    let mut kernel =
        ProjectGraphKernel::bootstrap(ProjectName::parse("proj-budget").expect("name"))
            .expect("bootstrap");

    let err = resnapshot_active_manifest(&mut kernel, &roots, ProjectionBudget::pinned_default())
        .expect_err("resnapshot with no manifest must fail");
    assert!(matches!(err, DiskProjectionError::NoActiveManifest));
    assert_eq!(kernel.worldline_state().current_tick().as_u64(), 0);

    let mut specs = Vec::new();
    let long_dir = "a".repeat(210);
    for i in 0..MAX_PROJECTION_BATCH_FILES {
        let rel = format!("{long_dir}/file_{i:02}.txt");
        ws.write_root_file(&rel, b"tiny");
        specs.push(ProjectionEntrySpec::new(vpath(&rel)));
    }
    let root_before = kernel.worldline_state().state_root();
    let err = project_confined_host_files(
        &mut kernel,
        &roots,
        &specs,
        ProjectionBudget::pinned_default(),
    )
    .expect_err("oversized manifest CBOR must fail atomically");
    assert!(matches!(
        err,
        DiskProjectionError::BatchBudgetExceeded {
            kind: BatchBudgetKind::ManifestAtomBytes,
            observed,
            limit: MAX_ATOM_BYTES,
        } if observed > MAX_ATOM_BYTES
    ));
    assert_eq!(kernel.worldline_state().current_tick().as_u64(), 0);
    assert_eq!(kernel.worldline_state().state_root(), root_before);
}

#[test]
fn footprint_law_includes_manifest_nodes_and_edges_and_no_writes() {
    use echo_edict_canonical::CanonicalValueV1::{Array, Bytes, Integer, Map, Text};
    let bytes =
        desk_project_warp::schema::encode_project_readonly_footprint_law_cbor().expect("law");
    let Map(rows) = echo_edict_canonical::decode_canonical_cbor_v1(&bytes).expect("decode") else {
        panic!("expected map")
    };
    let field = |name: &str| {
        &rows
            .iter()
            .find(|(k, _)| k == &Text(name.to_owned()))
            .expect("required key")
            .1
    };
    assert_eq!(field("max_writes"), &Integer(0));
    for (name, types) in [
        ("range_edge_types", [EDGE_HAS_MANIFEST, EDGE_PREV_MANIFEST]),
        (
            "read_node_types",
            [TY_PROJECTION_MANIFEST, TY_PROJECTION_MANIFEST_META],
        ),
    ] {
        let Array(values) = field(name) else {
            panic!("expected types")
        };
        for ty in types {
            assert!(
                values.contains(&Bytes(ty_id(ty).0.to_vec())),
                "missing {ty}"
            );
        }
    }
}

fn verify_manifest_ranges(
    kernel: &ProjectGraphKernel,
    current: &ActiveProjectionManifest,
    previous: &ActiveProjectionManifest,
) {
    use warp_core::edict_effects::EffectRangeReadSession;
    use warp_core::{
        EchoOperationBudgetV1, NodeKey, OutgoingEdgeRange, WorldlineFrontier, WorldlineId,
    };
    let warp_id = kernel.warp_id();
    let frontier = WorldlineFrontier::new(
        WorldlineId::from_bytes(warp_id.0),
        kernel.worldline_state().clone(),
    );
    let budget = EchoOperationBudgetV1::new(
        desk_project_warp::BUDGET_CEILING_STEPS,
        desk_project_warp::BUDGET_CEILING_READ_BYTES,
        desk_project_warp::BUDGET_CEILING_WRITE_BYTES,
    );
    let allowed = [ty_id(EDGE_HAS_MANIFEST), ty_id(EDGE_PREV_MANIFEST)];
    let mut session = EffectRangeReadSession::new(
        &frontier,
        &allowed,
        desk_project_warp::MAX_EDGE_SCANS,
        budget,
    );
    for (local_id, edge, target) in [
        (
            kernel.root_node_id(),
            EDGE_HAS_MANIFEST,
            current.manifest_node_id,
        ),
        (
            current.manifest_node_id,
            EDGE_PREV_MANIFEST,
            previous.manifest_node_id,
        ),
    ] {
        let edges = session
            .read(OutgoingEdgeRange {
                source: NodeKey { warp_id, local_id },
                edge_type: ty_id(edge),
            })
            .expect("range allowed")
            .expect("source exists");
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].to, target);
    }
}

#[test]
fn restart_requires_complete_projected_atoms() {
    let (_ws, _roots, kernel, _snapshot) = setup_rollback_fixture("missing-projection-payload");
    let active = inspect_active_manifest(&kernel)
        .expect("valid manifest")
        .expect("one manifest");
    let file = active.entries.first().expect("one entry");
    for id in [
        file.payload_node_id,
        file.meta_node_id,
        file.revision_node_id,
    ] {
        let mut store = kernel.graph_store().expect("store").clone();
        store.set_node_attachment(id, None);
        assert!(inspect_active_manifest_in_store(&store, kernel.root_node_id()).is_err());
    }
}
