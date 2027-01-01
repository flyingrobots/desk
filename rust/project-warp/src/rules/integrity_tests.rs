#![allow(clippy::expect_used, reason = "test setup and contract assertions")]
use super::*;

fn kernel() -> ProjectGraphKernel {
    ProjectGraphKernel::bootstrap(ProjectName::parse("integrity").expect("name")).expect("boot")
}

fn revision(k: &ProjectGraphKernel, op_id: u32) -> CommitRevisionVars {
    revision_for(k, op_id, "file.txt", b"body")
}

fn revision_for(k: &ProjectGraphKernel, op_id: u32, path: &str, body: &[u8]) -> CommitRevisionVars {
    let agent = op_id == OP_ATTACH_AGENT_REVISION;
    k.prepare_revision_vars(RevisionSpec {
        op_id,
        kind: if agent {
            RevisionKind::AgentAttachment
        } else {
            RevisionKind::ProjectedFile
        },
        revision_node_type: ty_id(if agent {
            TY_AGENT_ATTACHMENT
        } else {
            TY_PROJECTED_FILE
        }),
        root_edge_type: ty_id(if agent {
            EDGE_HAS_ATTACHMENT
        } else {
            EDGE_HAS_PROJECTED_FILE
        }),
        path: VirtualPath::parse(path).expect("path"),
        revision: 1,
        media_type: MediaType::octet_stream(),
        origin: if agent {
            AttachmentOrigin::AgentProduced {
                author: ActorId::parse("ada").expect("actor"),
            }
        } else {
            AttachmentOrigin::ReadOnlyDiskProjection {
                source_digest: *blake3::hash(body).as_bytes(),
            }
        },
        payload_atom_type: ty_id(TY_ATOM_RAW),
        payload_bytes: body.to_vec(),
        parent_node_id: None,
    })
    .expect("valid revision")
}

#[test]
fn inconsistent_content_is_rejected_before_commit() {
    for op in [OP_ATTACH_AGENT_REVISION, OP_PROJECT_READ_ONLY_FILE] {
        let mut k = kernel();
        let mut vars = revision(&k, op);
        let valid = vars.encode_cbor().expect("canonical");
        vars.payload_bytes.push(1);
        let before = k.state.state_root();
        assert!(
            k.apply_rewrite_intent(op, &vars.encode_cbor().expect("encoded"))
                .is_err()
        );
        assert_eq!(before, k.state.state_root());
        assert_eq!(k.state.tick_history().len(), 0);
        k.apply_rewrite_intent(op, &valid)
            .expect("subsequent valid revision");
        assert_eq!(k.state.tick_history().len(), 1);
    }
}

#[test]
fn registered_rules_verify_content_independently() {
    for op in [OP_ATTACH_AGENT_REVISION, OP_PROJECT_READ_ONLY_FILE] {
        let mut k = kernel();
        let mut vars = revision(&k, op);
        vars.meta_cbor.clear();
        submit(&mut k, op, &vars);
        assert!(
            k.graph_store()
                .expect("store")
                .node(&vars.revision_node_id)
                .is_none()
        );
    }
}

#[test]
fn unmatched_intent_preserves_worldline_and_next_commit() {
    let mut k = kernel();
    let before = k.state.state_root();
    assert!(
        k.dispatch_eint_commit(OP_ATTACH_AGENT_REVISION, &[0xf6])
            .is_err()
    );
    assert_eq!(before, k.state.state_root());
    assert_eq!(k.state.tick_history().len(), 0);
    let v = revision(&k, OP_ATTACH_AGENT_REVISION);
    k.dispatch_revision_commit(OP_ATTACH_AGENT_REVISION, &v)
        .expect("valid after rejected");
    assert_eq!(k.state.current_tick().as_u64(), 1);
}

#[test]
fn registered_attachment_rule_respects_existing_projection_but_allows_shared_payload() {
    let mut k = kernel();
    let candidate = revision(&k, OP_ATTACH_AGENT_REVISION);
    let projection = revision(&k, OP_PROJECT_READ_ONLY_FILE);
    k.dispatch_revision_commit(OP_PROJECT_READ_ONLY_FILE, &projection)
        .expect("project");
    submit(&mut k, OP_ATTACH_AGENT_REVISION, &candidate);
    assert!(
        k.graph_store()
            .expect("store")
            .node(&candidate.revision_node_id)
            .is_none()
    );
    let committed = k
        .attach_agent_revision(AttachAgentRevisionRequest {
            path: VirtualPath::parse("other.txt").expect("path"),
            revision: 1,
            author: ActorId::parse("ada").expect("actor"),
            media_type: MediaType::octet_stream(),
            payload_atom_type: ty_id(TY_ATOM_RAW),
            payload_bytes: b"body".to_vec(),
            parent_node_id: None,
        })
        .expect("deduplicate");
    assert_eq!(committed.payload_node_id, projection.payload_node_id);
}

fn submit(k: &mut ProjectGraphKernel, op: u32, vars: &CommitRevisionVars) {
    let envelope = IngressEnvelope::local_intent(
        IngressTarget::DefaultWriter {
            worldline_id: WorldlineId::from_bytes(k.warp_id.0),
        },
        make_intent_kind(EINT_INTENT_KIND_LABEL),
        echo_wasm_abi::pack_intent_v1(op, &vars.encode_cbor().expect("encoded")).expect("pack"),
    );
    k.engine
        .commit_with_state(&mut k.state, &[envelope])
        .expect("engine processes envelope");
}

#[test]
fn registered_rules_publish_exact_canonical_nodes() {
    for op in [OP_ATTACH_AGENT_REVISION, OP_PROJECT_READ_ONLY_FILE] {
        let mut k = kernel();
        let candidate = revision(&k, op);
        submit(&mut k, op, &candidate);
        assert_eq!(
            k.graph_store()
                .expect("store")
                .node(&candidate.revision_node_id)
                .expect("published revision")
                .ty,
            candidate.revision_node_type
        );
    }
}

#[test]
fn unrelated_attachment_cannot_retarget_existing_nodes_or_change_root() {
    let mut k = kernel();
    let projection = revision(&k, OP_PROJECT_READ_ONLY_FILE);
    k.dispatch_revision_commit(OP_PROJECT_READ_ONLY_FILE, &projection)
        .expect("project");
    let root = k.state.state_root();
    for field in [
        "meta",
        "payload",
        "revision",
        "projected root",
        "missing root",
    ] {
        let mut candidate = revision_for(&k, OP_ATTACH_AGENT_REVISION, "other.txt", b"other");
        match field {
            "meta" => candidate.meta_node_id = projection.meta_node_id,
            "payload" => candidate.payload_node_id = projection.payload_node_id,
            "revision" => candidate.revision_node_id = k.root_node_id(),
            "projected root" => candidate.root_node_id = projection.revision_node_id,
            _ => candidate.root_node_id = warp_core::make_node_id("missing-root"),
        }
        k.apply_rewrite_intent(
            OP_ATTACH_AGENT_REVISION,
            &candidate.encode_cbor().expect("encoded"),
        )
        .expect_err(field);
        assert_eq!(k.state.state_root(), root);
        assert_eq!(k.state.tick_history().len(), 1);
    }
}

#[test]
fn single_projection_cannot_replace_manifest() {
    let mut k = kernel();
    let manifest = crate::disk_projection::commit_empty_manifest(&mut k);
    let root = k.state.state_root();
    let mut candidate = revision(&k, OP_PROJECT_READ_ONLY_FILE);
    candidate.revision_node_id = manifest;
    k.apply_rewrite_intent(
        OP_PROJECT_READ_ONLY_FILE,
        &candidate.encode_cbor().expect("encoded"),
    )
    .expect_err("manifest target");
    assert_eq!(k.state.state_root(), root);
    assert_eq!(k.state.tick_history().len(), 1);
}
