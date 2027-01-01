#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "integration tests fail loudly"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use desk_project_host::{ECHO_WAL_DIR_NAME, HostError, ProjectHostSession, ProjectLifecycleState};
use desk_project_warp::schema::{
    EDGE_HAS_ATTACHMENT, EDGE_HAS_META, EDGE_HAS_PAYLOAD, EDGE_PREV_REVISION, TY_AGENT_ATTACHMENT,
    TY_ATOM_CBOR, TY_ATOM_RAW, TY_ATTACHMENT_PAYLOAD, TY_PROJECT_ROOT, project_root_node_id,
    project_warp_id, ty_id,
};
use desk_project_warp::{
    ActorId, AtomQuery, AttachAgentRevisionRequest, ClosureQuery, EdgeQuery, Guide, MediaType,
    ProjectGraphKernel, ProjectName, ReadScope, VirtualPath, default_closure_selector,
};

struct TempProjectDir(PathBuf);

impl TempProjectDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let pid = std::process::id();
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("desk-project-host-{label}-{pid}-{seq}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp project dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempProjectDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn find_files_named(dir: &Path, target: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(find_files_named(&path, target));
        } else if path.file_name().and_then(|n| n.to_str()) == Some(target) {
            found.push(path);
        }
    }
    found
}

fn find_wal_segment_file(project_root: &Path) -> PathBuf {
    let seg_dir = project_root.join(ECHO_WAL_DIR_NAME).join("segments");
    let mut segments: Vec<PathBuf> = fs::read_dir(&seg_dir)
        .expect("read Echo WAL segments dir")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| {
                        name.starts_with("segment-")
                            && Path::new(name)
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("ecwal"))
                    })
        })
        .collect();
    segments.sort();
    segments
        .into_iter()
        .next()
        .expect("expected at least one Echo WAL segment file")
}

fn attach_req(
    path: &str,
    revision: u64,
    author: &str,
    payload: &[u8],
    parent_node_id: Option<warp_core::NodeId>,
) -> AttachAgentRevisionRequest {
    AttachAgentRevisionRequest {
        path: VirtualPath::parse(path).unwrap(),
        revision,
        author: ActorId::parse(author).unwrap(),
        media_type: MediaType::parse("text/plain").unwrap(),
        payload_atom_type: ty_id(TY_ATOM_RAW),
        payload_bytes: payload.to_vec(),
        parent_node_id,
    }
}

#[test]
fn empty_project_opens_to_ready_with_zero_attachments_and_no_jsonl_sidecar() {
    let dir = TempProjectDir::new("empty-open");
    let project = ProjectName::parse("desk").unwrap();
    let mut session = ProjectHostSession::new(dir.path().to_path_buf(), project.clone());
    assert_eq!(session.lifecycle_state(), ProjectLifecycleState::Unopened);

    let head = session.open().expect("empty project opens cleanly");
    assert_eq!(head.project, project);
    assert_eq!(head.worldline_tick, 0);
    assert_eq!(head.attachment_count, 0);
    assert_eq!(head.commit_hash, None);
    assert_eq!(
        session.lifecycle_state(),
        ProjectLifecycleState::Ready(head.clone())
    );

    // State root must match ProjectGraphKernel genesis state root (oracle: desk-project-warp).
    let kernel = ProjectGraphKernel::bootstrap(project).unwrap();
    assert_eq!(head.state_root, kernel.worldline_state().state_root());

    let projection = session
        .projection()
        .expect("projection succeeds when Ready");
    assert_eq!(projection.head, head);
    assert_eq!(projection.attachments.len(), 0);
    assert_eq!(projection.ticks.len(), 0);
    assert_eq!(
        find_files_named(dir.path(), "warp-receipts.jsonl"),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn pre_open_reads_and_writes_fail_closed_with_not_ready() {
    let dir = TempProjectDir::new("pre-open-not-ready");
    let project = ProjectName::parse("desk").unwrap();
    let warp_id = project_warp_id(&project);
    let root_id = project_root_node_id(&project);
    let mut session = ProjectHostSession::new(dir.path().to_path_buf(), project);

    assert!(matches!(session.projection(), Err(HostError::NotReady)));
    assert!(matches!(session.verify(), Err(HostError::NotReady)));
    assert!(matches!(
        session.attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"hi", None)),
        Err(HostError::NotReady)
    ));
    let scope = ReadScope {
        allowed_node_ids: BTreeSet::from([root_id]),
        allowed_node_types: BTreeSet::from([ty_id(TY_PROJECT_ROOT)]),
        allowed_edge_types: BTreeSet::from([ty_id(EDGE_HAS_ATTACHMENT)]),
        allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_CBOR)]),
    };
    assert!(matches!(
        session.read_atom(
            scope.clone(),
            &AtomQuery {
                warp_id,
                node_id: root_id,
                type_id: ty_id(TY_ATOM_CBOR),
            },
        ),
        Err(HostError::NotReady)
    ));
    assert!(matches!(
        session.outgoing_edges(
            scope.clone(),
            &EdgeQuery {
                warp_id,
                node_id: root_id,
                edge_type: ty_id(EDGE_HAS_ATTACHMENT),
            },
        ),
        Err(HostError::NotReady)
    ));
    assert!(matches!(
        session.closure(
            scope,
            &ClosureQuery {
                warp_id,
                node_id: root_id,
                edge_types: vec![ty_id(EDGE_HAS_ATTACHMENT)],
                max_depth: 1,
                max_nodes: 4,
                guide: Guide {
                    a: 0,
                    b: 0,
                    follow_a: true,
                    follow_b: false,
                    reach: 1,
                },
            },
            default_closure_selector,
        ),
        Err(HostError::NotReady)
    ));
}

#[expect(
    clippy::too_many_lines,
    reason = "end-to-end multi-turn golden + cold-restart + lawpack closure test"
)]
#[test]
fn multi_turn_attachments_match_echo_state_roots_and_survive_cold_restart() {
    let dir = TempProjectDir::new("golden-cold-restart");
    let project = ProjectName::parse("desk").unwrap();

    // Oracle: pure ProjectGraphKernel from desk-project-warp.
    let mut oracle = ProjectGraphKernel::bootstrap(project.clone()).unwrap();
    let oracle_r1 = oracle
        .attach_agent_revision(attach_req("notes/plan.txt", 1, "codex", b"draft v1", None))
        .unwrap();
    let oracle_r2 = oracle
        .attach_agent_revision(attach_req(
            "notes/plan.txt",
            2,
            "agy",
            b"draft v2",
            Some(oracle_r1.revision_node_id),
        ))
        .unwrap();

    let (c1, c2) = {
        let mut session = ProjectHostSession::new(dir.path().to_path_buf(), project.clone());
        let head0 = session.open().unwrap();
        assert_eq!(head0.worldline_tick, 0);

        let c1 = session
            .attach_agent_revision(attach_req("notes/plan.txt", 1, "codex", b"draft v1", None))
            .unwrap();
        assert_eq!(c1.worldline_tick, 1);
        assert_eq!(c1.revision_node_id, oracle_r1.revision_node_id);
        assert_eq!(c1.state_root_after, oracle_r1.state_root);

        let c2 = session
            .attach_agent_revision(attach_req(
                "notes/plan.txt",
                2,
                "agy",
                b"draft v2",
                Some(c1.revision_node_id),
            ))
            .unwrap();
        assert_eq!(c2.worldline_tick, 2);
        assert_eq!(c2.state_root_before, c1.state_root_after);
        assert_eq!(c2.revision_node_id, oracle_r2.revision_node_id);
        assert_eq!(c2.state_root_after, oracle_r2.state_root);

        // Re-opening an already-open healthy handle preserves authoritative head state.
        let reopened_same = session.open().unwrap();
        assert_eq!(reopened_same.worldline_tick, 2);
        assert_eq!(reopened_same.state_root, c2.state_root_after);

        // Lawpack atom read returns exact payload bytes.
        let scope = ReadScope {
            allowed_node_ids: BTreeSet::from([c2.payload_node_id]),
            allowed_node_types: BTreeSet::from([ty_id(TY_ATTACHMENT_PAYLOAD)]),
            allowed_edge_types: BTreeSet::new(),
            allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_RAW)]),
        };
        let atom = session
            .read_atom(
                scope,
                &AtomQuery {
                    warp_id: head0.warp_id,
                    node_id: c2.payload_node_id,
                    type_id: ty_id(TY_ATOM_RAW),
                },
            )
            .unwrap();
        assert_eq!(atom.as_bytes(), b"draft v2");

        session.close();
        assert!(matches!(session.projection(), Err(HostError::NotReady)));
        (c1, c2)
    };

    assert_eq!(
        find_files_named(dir.path(), "warp-receipts.jsonl"),
        Vec::<PathBuf>::new()
    );

    // Cold restart in a fresh session recovers exact Echo state roots and attachments.
    let mut cold = ProjectHostSession::new(dir.path().to_path_buf(), project);
    let recovered_head = cold.open().expect("cold restart opens cleanly");
    assert_eq!(recovered_head.worldline_tick, 2);
    assert_eq!(recovered_head.state_root, c2.state_root_after);
    assert_eq!(recovered_head.commit_hash, Some(c2.commit_hash));
    assert_eq!(recovered_head.attachment_count, 2);

    let proj = cold.projection().unwrap();
    assert_eq!(proj.ticks.len(), 2);
    assert_eq!(proj.ticks[0].state_root_after, c1.state_root_after);
    assert_eq!(proj.ticks[1].state_root_after, c2.state_root_after);
    assert_eq!(proj.attachments.len(), 2);

    // Closure lawpack read traverses rev2 -> rev1 over recovered Echo GraphStore.
    let closure_scope = ReadScope {
        allowed_node_ids: BTreeSet::from([c2.revision_node_id, c1.revision_node_id]),
        allowed_node_types: BTreeSet::from([ty_id(TY_AGENT_ATTACHMENT)]),
        allowed_edge_types: BTreeSet::from([ty_id(EDGE_PREV_REVISION)]),
        allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_CBOR)]),
    };
    let closure = cold
        .closure(
            closure_scope,
            &ClosureQuery {
                warp_id: recovered_head.warp_id,
                node_id: c2.revision_node_id,
                edge_types: vec![ty_id(EDGE_PREV_REVISION)],
                max_depth: 2,
                max_nodes: 4,
                guide: Guide {
                    a: 0,
                    b: 0,
                    follow_a: true,
                    follow_b: false,
                    reach: 2,
                },
            },
            default_closure_selector,
        )
        .unwrap();
    assert_eq!(closure.nodes.len(), 2);
    assert_eq!(closure.nodes[0].node_id, c2.revision_node_id);
    assert_eq!(closure.nodes[1].node_id, c1.revision_node_id);
    assert_eq!(closure.edges.len(), 1);
    assert_eq!(closure.edges[0].from, 0);
    assert_eq!(closure.edges[0].node, 1);
}

#[test]
fn post_open_wal_corruption_transitions_to_refused_clears_cache_and_blocks_reads_and_writes() {
    let dir = TempProjectDir::new("corruption-refused");
    let project = ProjectName::parse("desk").unwrap();

    let mut session = ProjectHostSession::new(dir.path().to_path_buf(), project.clone());
    let head0 = session.open().unwrap();
    let committed = session
        .attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"hello", None))
        .unwrap();
    assert_eq!(session.projection().unwrap().attachments.len(), 1);

    // Tamper with Echo's authoritative WAL segment bytes on disk after initial open.
    let segment_path = find_wal_segment_file(dir.path());
    let original_bytes = fs::read(&segment_path).expect("read WAL segment");
    let mut corrupted = original_bytes.clone();
    let mid = corrupted.len() / 2;
    corrupted[mid] ^= 0xff;
    fs::write(&segment_path, &corrupted).expect("write corrupted WAL segment");

    // Re-verification detects corruption, transitions to Refused, invalidates cache.
    assert!(matches!(session.verify(), Err(HostError::Refused(_))));
    assert!(matches!(
        session.lifecycle_state(),
        ProjectLifecycleState::Refused(_)
    ));

    // Subsequent reads AND new writes are BOTH blocked with Refused!
    assert!(matches!(session.projection(), Err(HostError::Refused(_))));
    assert!(matches!(
        session.read_atom(
            ReadScope {
                allowed_node_ids: BTreeSet::from([committed.payload_node_id]),
                allowed_node_types: BTreeSet::from([ty_id(TY_ATTACHMENT_PAYLOAD)]),
                allowed_edge_types: BTreeSet::new(),
                allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_RAW)]),
            },
            &AtomQuery {
                warp_id: head0.warp_id,
                node_id: committed.payload_node_id,
                type_id: ty_id(TY_ATOM_RAW),
            },
        ),
        Err(HostError::Refused(_))
    ));
    assert!(matches!(
        session.attach_agent_revision(attach_req("notes/b.txt", 1, "agy", b"blocked", None)),
        Err(HostError::Refused(_))
    ));

    // Fresh handle opening corrupted WAL also refuses fail-closed.
    let mut fresh = ProjectHostSession::new(dir.path().to_path_buf(), project);
    assert!(matches!(fresh.open(), Err(HostError::Refused(_))));
    assert!(matches!(
        fresh.lifecycle_state(),
        ProjectLifecycleState::Refused(_)
    ));
    assert!(matches!(fresh.projection(), Err(HostError::Refused(_))));

    // Recovery fails while WAL remains corrupted.
    assert!(matches!(session.recover(), Err(HostError::Refused(_))));

    // Restoring valid Echo WAL bytes permits explicit verified recovery.
    fs::write(&segment_path, &original_bytes).expect("restore valid WAL segment");
    let recovered = session.recover().expect("verified recovery succeeds");
    assert_eq!(recovered.worldline_tick, 1);
    assert_eq!(recovered.state_root, committed.state_root_after);
    assert_eq!(session.projection().unwrap().attachments.len(), 1);
}

#[test]
fn competing_writer_handles_fail_closed_without_corrupting_echo_history() {
    let dir = TempProjectDir::new("writer-head-lock");
    let project = ProjectName::parse("desk").unwrap();

    let mut handle_a = ProjectHostSession::new(dir.path().to_path_buf(), project.clone());
    handle_a.open().unwrap();
    let c1 = handle_a
        .attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"from-a", None))
        .unwrap();

    // Competing handle targeting the same project root fails closed with WriterHeadBusy.
    let mut handle_b = ProjectHostSession::new(dir.path().to_path_buf(), project);
    assert!(matches!(
        handle_b.open(),
        Err(HostError::WriterHeadBusy { .. })
    ));
    assert_eq!(handle_b.lifecycle_state(), ProjectLifecycleState::Unopened);
    assert!(matches!(
        handle_b.attach_agent_revision(attach_req("notes/b.txt", 1, "agy", b"from-b", None)),
        Err(HostError::NotReady)
    ));

    // Handle A remains healthy and unaffected.
    assert_eq!(handle_a.verify().unwrap().worldline_tick, 1);
    handle_a.close();

    // Once Handle A releases Echo's writer lease, Handle B opens cleanly and extends history.
    let head_b = handle_b.open().expect("handle B opens after A closes");
    assert_eq!(head_b.worldline_tick, 1);
    assert_eq!(head_b.state_root, c1.state_root_after);
    let c2 = handle_b
        .attach_agent_revision(attach_req("notes/b.txt", 1, "agy", b"from-b", None))
        .unwrap();
    assert_eq!(c2.worldline_tick, 2);
    assert_eq!(c2.state_root_before, c1.state_root_after);
}

#[test]
fn sequential_alternating_commits_and_reads_preserve_monotonic_ticks_and_state_roots() {
    let dir = TempProjectDir::new("stress-20-turns");
    let project = ProjectName::parse("desk").unwrap();
    let mut session = ProjectHostSession::new(dir.path().to_path_buf(), project.clone());
    let mut prev_root = session.open().unwrap().state_root;
    let mut prev_node = None;

    for turn in 1_u64..=20 {
        let payload = format!("turn-{turn}-payload");
        let committed = session
            .attach_agent_revision(attach_req(
                "notes/stream.txt",
                turn,
                if turn % 2 == 0 { "agy" } else { "codex" },
                payload.as_bytes(),
                prev_node,
            ))
            .unwrap();
        assert_eq!(committed.worldline_tick, turn);
        assert_eq!(committed.state_root_before, prev_root);
        assert_ne!(committed.state_root_after, prev_root);

        let proj = session.projection().unwrap();
        assert_eq!(proj.head.worldline_tick, turn);
        assert_eq!(proj.head.state_root, committed.state_root_after);
        assert_eq!(proj.attachments.len(), usize::try_from(turn).unwrap());

        let scope = ReadScope {
            allowed_node_ids: BTreeSet::from([committed.payload_node_id]),
            allowed_node_types: BTreeSet::from([ty_id(TY_ATTACHMENT_PAYLOAD)]),
            allowed_edge_types: BTreeSet::from([ty_id(EDGE_HAS_META), ty_id(EDGE_HAS_PAYLOAD)]),
            allowed_atom_types: BTreeSet::from([ty_id(TY_ATOM_RAW)]),
        };
        let atom = session
            .read_atom(
                scope,
                &AtomQuery {
                    warp_id: proj.head.warp_id,
                    node_id: committed.payload_node_id,
                    type_id: ty_id(TY_ATOM_RAW),
                },
            )
            .unwrap();
        assert_eq!(atom.as_bytes(), payload.as_bytes());

        prev_root = committed.state_root_after;
        prev_node = Some(committed.revision_node_id);
    }

    session.close();
    let mut cold = ProjectHostSession::new(dir.path().to_path_buf(), project);
    let head = cold.open().unwrap();
    assert_eq!(head.worldline_tick, 20);
    assert_eq!(head.state_root, prev_root);
    assert_eq!(head.attachment_count, 20);
    assert_eq!(
        find_files_named(dir.path(), "warp-receipts.jsonl"),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn invalid_attachment_input_rejects_without_bricking_healthy_ready_session() {
    let dir = TempProjectDir::new("invalid-input-keeps-ready");
    let project = ProjectName::parse("desk").unwrap();
    let mut session = ProjectHostSession::new(dir.path().to_path_buf(), project);
    let head0 = session.open().unwrap();

    // Oversized payload (> 4096 B) returns InvalidInput, leaving session Ready at tick 0.
    let oversized = AttachAgentRevisionRequest {
        path: VirtualPath::parse("notes/big.txt").unwrap(),
        revision: 1,
        author: ActorId::parse("codex").unwrap(),
        media_type: MediaType::parse("text/plain").unwrap(),
        payload_atom_type: ty_id(TY_ATOM_RAW),
        payload_bytes: vec![b'x'; 4097],
        parent_node_id: None,
    };
    assert!(matches!(
        session.attach_agent_revision(oversized),
        Err(HostError::InvalidInput { .. })
    ));
    assert_eq!(
        session.lifecycle_state(),
        ProjectLifecycleState::Ready(head0)
    );

    // Valid commit still succeeds right afterward.
    let ok = session
        .attach_agent_revision(attach_req("notes/small.txt", 1, "codex", b"ok", None))
        .unwrap();
    assert_eq!(ok.worldline_tick, 1);
}

#[test]
fn truncated_wal_segment_after_open_transitions_to_refused() {
    let dir = TempProjectDir::new("wal-truncated");
    let project = ProjectName::parse("desk").unwrap();
    let mut session = ProjectHostSession::new(dir.path().to_path_buf(), project);
    session.open().unwrap();
    session
        .attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"durable", None))
        .unwrap();

    let segment_path = find_wal_segment_file(dir.path());
    fs::write(&segment_path, []).expect("truncate WAL segment");

    assert!(matches!(session.projection(), Err(HostError::Refused(_))));
    assert!(matches!(
        session.lifecycle_state(),
        ProjectLifecycleState::Refused(_)
    ));
    assert!(matches!(
        session.attach_agent_revision(attach_req("notes/b.txt", 1, "agy", b"blocked", None)),
        Err(HostError::Refused(_))
    ));
}

#[test]
fn project_name_mismatch_on_existing_wal_refuses_fail_closed() {
    let dir = TempProjectDir::new("project-name-mismatch");
    let desk = ProjectName::parse("desk").unwrap();
    let other = ProjectName::parse("other").unwrap();
    {
        let mut session = ProjectHostSession::new(dir.path().to_path_buf(), desk);
        session.open().unwrap();
        session
            .attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"hello", None))
            .unwrap();
        session.close();
    }

    let mut mismatched = ProjectHostSession::new(dir.path().to_path_buf(), other);
    assert!(matches!(mismatched.open(), Err(HostError::Refused(_))));
    assert!(matches!(
        mismatched.lifecycle_state(),
        ProjectLifecycleState::Refused(_)
    ));
}

#[test]
fn cross_process_binary_ipc_enforces_writer_head_exclusion_and_bounded_lines() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let dir = TempProjectDir::new("cross-proc-ipc");
    let project = ProjectName::parse("desk").unwrap();
    let mut holder = ProjectHostSession::new(dir.path().to_path_buf(), project);
    holder.open().unwrap();
    holder
        .attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"held", None))
        .unwrap();

    // Competing OS process running desk-project-host must fail closed with WriterHeadBusy.
    let bin = env!("CARGO_BIN_EXE_desk-project-host");
    let mut child = Command::new(bin)
        .arg(dir.path())
        .arg("desk")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn desk-project-host");
    {
        let stdin = child.stdin.as_mut().expect("child stdin");
        writeln!(stdin, "{{\"op\":\"open\"}}").expect("write open");
        writeln!(
            stdin,
            "{}",
            "x".repeat(desk_project_host::MAX_IPC_LINE_BYTES + 16)
        )
        .expect("write oversized line");
        let limit = desk_project_host::MAX_IPC_LINE_BYTES;
        let state = r#"{"op":"state"}"#;
        for ending in ["\n", "\r\n"] {
            write!(stdin, "{state}{}{ending}", " ".repeat(limit - state.len())).unwrap();
        }
        stdin.write_all(&[0xff, b'\n']).unwrap();
    }
    let output = child.wait_with_output().expect("wait child");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 5);
    assert!(lines[2].contains("\"ok\":true"));
    assert!(lines[3].contains("\"ok\":true"));
    assert!(lines[4].contains("\"code\":\"ProtocolError\""));
    assert!(
        lines[0].contains("\"code\":\"WriterHeadBusy\""),
        "got {}",
        lines[0]
    );
    assert!(
        lines[1].contains("\"code\":\"InvalidInput\""),
        "got {}",
        lines[1]
    );

    holder.close();
}

#[test]
fn cold_open_and_recovery_preserve_torn_bytes() {
    for length in [0, 1, 8, usize::MAX] {
        let dir = TempProjectDir::new("cold-torn");
        let mut live = ProjectHostSession::new(
            dir.path().to_path_buf(),
            ProjectName::parse("desk").unwrap(),
        );
        live.open().unwrap();
        live.attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"first", None))
            .unwrap();
        let path = find_wal_segment_file(dir.path());
        let original = fs::read(&path).unwrap();
        let broken = &original[..length.min(original.len() - 10)];
        fs::write(&path, broken).unwrap();
        assert!(matches!(live.verify(), Err(HostError::Refused(_))));
        let mut cold = ProjectHostSession::new(
            dir.path().to_path_buf(),
            ProjectName::parse("desk").unwrap(),
        );
        assert!(
            matches!(cold.open(), Err(HostError::Refused(_))),
            "length={length}"
        );
        assert_eq!(fs::read(&path).unwrap(), broken);
        assert!(matches!(live.recover(), Err(HostError::Refused(_))));
        assert_eq!(fs::read(&path).unwrap(), broken);
        fs::write(&path, original).unwrap();
        assert_eq!(live.recover().unwrap().worldline_tick, 1);
    }
}

#[test]
fn changed_epoch_is_refused_and_busy_recovery_preserves_refusal() {
    let dir = TempProjectDir::new("epoch");
    let mut live = ProjectHostSession::new(
        dir.path().to_path_buf(),
        ProjectName::parse("desk").unwrap(),
    );
    live.open().unwrap();
    let path = dir
        .path()
        .join(ECHO_WAL_DIR_NAME)
        .join("writer-epochs.ecwal");
    let original = fs::read(&path).unwrap();
    let mut bad = original.clone();
    bad[0] ^= 1;
    fs::write(&path, bad).unwrap();
    assert!(matches!(live.verify(), Err(HostError::Refused(_))));
    fs::write(&path, original).unwrap();
    let mut other = ProjectHostSession::new(
        dir.path().to_path_buf(),
        ProjectName::parse("desk").unwrap(),
    );
    other.open().unwrap();
    assert!(matches!(
        live.recover(),
        Err(HostError::WriterHeadBusy { .. })
    ));
    live.close();
    assert!(matches!(
        live.lifecycle_state(),
        ProjectLifecycleState::Refused(_)
    ));
    other.close();
    live.recover().unwrap();
}

#[test]
fn a_clean_but_shorter_wal_cannot_erase_the_last_verified_commit() {
    let dir = TempProjectDir::new("clean-prefix");
    let project = ProjectName::parse("desk").unwrap();
    let mut live = ProjectHostSession::new(dir.path().to_path_buf(), project.clone());
    live.open().unwrap();
    live.attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"first", None))
        .unwrap();
    let path = find_wal_segment_file(dir.path());
    let prefix = fs::read(&path).unwrap();
    live.attach_agent_revision(attach_req("notes/b.txt", 1, "codex", b"second", None))
        .unwrap();
    let original = fs::read(&path).unwrap();
    fs::write(&path, &prefix).unwrap();
    assert!(matches!(live.verify(), Err(HostError::Refused(_))));
    let mut cold = ProjectHostSession::new(dir.path().to_path_buf(), project);
    assert!(matches!(cold.open(), Err(HostError::Refused(_))));
    assert!(matches!(live.recover(), Err(HostError::Refused(_))));
    assert_eq!(fs::read(&path).unwrap(), prefix);
    fs::write(path, original).unwrap();
    assert_eq!(live.recover().unwrap().worldline_tick, 2);
}

#[test]
fn abandoned_floor_temporary_does_not_block_new_commits() {
    let dir = TempProjectDir::new("stale-floor");
    let mut host = ProjectHostSession::new(
        dir.path().to_path_buf(),
        ProjectName::parse("desk").unwrap(),
    );
    host.open().unwrap();
    let wal = dir.path().join(ECHO_WAL_DIR_NAME);
    let stale = wal.join(format!(".desk-verified-floor.{}.0.tmp", std::process::id()));
    fs::write(&stale, b"incomplete").unwrap();
    fs::write(wal.join(".desk-verified-floor.tmp"), b"legacy").unwrap();
    host.attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"first", None))
        .unwrap();
    host.close();
    assert_eq!(host.open().unwrap().worldline_tick, 1);
    assert_eq!(fs::read(stale).unwrap(), b"incomplete");
}

#[test]
fn torn_tail_after_an_intact_tick_is_refused_before_writer_recovery() {
    let dir = TempProjectDir::new("trailing-fragment");
    let project = ProjectName::parse("desk").unwrap();
    let mut host = ProjectHostSession::new(dir.path().to_path_buf(), project.clone());
    host.open().unwrap();
    host.attach_agent_revision(attach_req("notes/a.txt", 1, "codex", b"hello", None))
        .unwrap();
    let path = find_wal_segment_file(dir.path());
    let mut bytes = fs::read(&path).unwrap();
    bytes.push(1);
    fs::write(&path, &bytes).unwrap();
    assert!(matches!(host.verify(), Err(HostError::Refused(err)) if err.code == "WalTailNotClean"));
    let mut cold = ProjectHostSession::new(dir.path().to_path_buf(), project);
    assert!(matches!(cold.open(), Err(HostError::Refused(err)) if err.code == "WalTailNotClean"));
    assert_eq!(fs::read(path).unwrap(), bytes);
}
