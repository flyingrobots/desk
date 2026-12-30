//! Agent attachment request validation, content addressing, and WAL-acknowledged Echo commits.

use desk_project_warp::schema::{
    EDGE_HAS_ATTACHMENT, EDGE_HAS_META, EDGE_HAS_PAYLOAD, EDGE_PREV_REVISION, MAX_ATOM_BYTES,
    TY_AGENT_ATTACHMENT, TY_ATOM_CBOR, TY_ATOM_RAW, TY_ATTACHMENT_META, TY_ATTACHMENT_PAYLOAD,
    TY_PROJECTED_FILE, atom_attachment_digest, content_addressed_node_id, ty_id,
};
use desk_project_warp::validation::decode_strict_canonical_cbor;
use desk_project_warp::{
    AttachAgentRevisionRequest, AttachmentMetadata, AttachmentOrigin, RevisionKind,
    RevisionNodeHeader,
};
use warp_core::content_address_v1::OutgoingEdge;
use warp_core::{
    ActualFootprintPosture, AttachmentValue, GraphStore, Hash, IngressEnvelope, IntentOutcome,
    NodeId, ProvenanceStore, TrustedRuntimeHost, WarpId, WorldlineId,
};

use crate::contract::CommitRevisionVars;
use crate::error::{HostError, HostRefusal};
use crate::projection::{CommittedEchoAttachment, refusal};

pub(super) enum CommitFailure {
    InvalidInput(String),
    Refusal(HostRefusal),
}

pub(super) fn execute_echo_commit(
    host: &mut TrustedRuntimeHost,
    worldline_id: WorldlineId,
    envelope: IngressEnvelope,
    vars: &CommitRevisionVars,
    state_root_before: Hash,
) -> Result<CommittedEchoAttachment, CommitFailure> {
    let handle = host
        .app()
        .submit_intent_with_runtime_wal_ack(envelope)
        .map_err(|err| CommitFailure::Refusal(refusal("WalSubmitFailed", err.to_string())))?;
    if handle.duplicate {
        return Err(CommitFailure::InvalidInput(
            "duplicate attachment revision submission".to_owned(),
        ));
    }

    host.admit_installed_contract_submission(handle.submission_id)
        .map_err(|err| {
            CommitFailure::Refusal(refusal("ContractAdmissionRefused", err.to_string()))
        })?;

    let _steps = host
        .tick_once()
        .map_err(|err| CommitFailure::Refusal(refusal("EchoTickFailed", err.to_string())))?;

    let outcome = host.app().observe_intent_outcome(&handle.submission_id);
    if !matches!(outcome, IntentOutcome::Applied { .. }) {
        return Err(CommitFailure::Refusal(refusal(
            "IntentNotApplied",
            format!("expected Applied outcome, observed {outcome:?}"),
        )));
    }

    let frontier = host
        .runtime()
        .worldlines()
        .get(&worldline_id)
        .ok_or_else(|| {
            CommitFailure::Refusal(refusal("MissingWorldline", "worldline missing after tick"))
        })?;
    let footprints = frontier.state().last_execution_footprints();
    if footprints.is_empty()
        || !footprints
            .iter()
            .all(|fp| fp.posture() == ActualFootprintPosture::RecordedAndEnforced)
    {
        return Err(CommitFailure::Refusal(refusal(
            "FootprintNotEnforced",
            "echo execution footprint was not RecordedAndEnforced",
        )));
    }

    let corr = host
        .runtime()
        .receipt_correlation_for_submission(&handle.submission_id)
        .ok_or_else(|| {
            CommitFailure::Refusal(refusal(
                "MissingReceiptCorrelation",
                "missing ReceiptCorrelationRecord after Applied tick",
            ))
        })?;
    let causal_ref = corr.causal_receipt_ref;
    let tick_after = causal_ref.worldline_tick_after.as_u64();
    let entry_tick = causal_ref
        .worldline_tick_after
        .checked_sub(1)
        .ok_or_else(|| {
            CommitFailure::Refusal(refusal("InvalidTick", "worldline_tick_after was zero"))
        })?;
    let prov_entry = host
        .provenance()
        .entry(worldline_id, entry_tick)
        .map_err(|err| {
            CommitFailure::Refusal(refusal("MissingProvenanceEntry", err.to_string()))
        })?;

    Ok(CommittedEchoAttachment {
        revision_node_id: vars.revision_node_id,
        meta_node_id: vars.meta_node_id,
        payload_node_id: vars.payload_node_id,
        worldline_tick: tick_after,
        state_root_before,
        state_root_after: frontier.state().state_root(),
        commit_hash: causal_ref.commit_hash,
        patch_digest: prov_entry.expected.patch_digest,
        receipt_content_digest: causal_ref.receipt_content_digest,
    })
}

pub(super) fn prepare_agent_revision_vars(
    store: &GraphStore,
    warp_id: WarpId,
    root_node_id: NodeId,
    request: AttachAgentRevisionRequest,
) -> Result<CommitRevisionVars, HostError> {
    validate_attachment_request(store, &request)?;
    build_content_addressed_vars(warp_id, root_node_id, request)
}

fn validate_attachment_request(
    store: &GraphStore,
    request: &AttachAgentRevisionRequest,
) -> Result<(), HostError> {
    if request.revision == 0 {
        return Err(HostError::InvalidInput {
            detail: "revision must be >= 1".to_owned(),
        });
    }
    if request.payload_bytes.len() > MAX_ATOM_BYTES {
        return Err(HostError::InvalidInput {
            detail: format!(
                "payload length {} exceeds pinned limit {MAX_ATOM_BYTES}",
                request.payload_bytes.len()
            ),
        });
    }
    let is_cbor = request.payload_atom_type == ty_id(TY_ATOM_CBOR);
    let is_raw = request.payload_atom_type == ty_id(TY_ATOM_RAW);
    if !is_cbor && !is_raw {
        return Err(HostError::InvalidInput {
            detail: "payload atom type must be TY_ATOM_CBOR or TY_ATOM_RAW".to_owned(),
        });
    }
    if is_cbor || request.media_type.as_str() == "application/cbor" {
        let _ = decode_strict_canonical_cbor(&request.payload_bytes).map_err(|err| {
            HostError::InvalidInput {
                detail: format!("invalid canonical CBOR payload: {err}"),
            }
        })?;
    }
    if let Some(parent) = request.parent_node_id {
        validate_parent_revision(store, parent, request.revision)?;
    }
    Ok(())
}

fn build_content_addressed_vars(
    warp_id: WarpId,
    root_node_id: NodeId,
    request: AttachAgentRevisionRequest,
) -> Result<CommitRevisionVars, HostError> {
    let payload_digest = atom_attachment_digest(request.payload_atom_type, &request.payload_bytes);
    let payload_node_id = content_addressed_node_id(
        warp_id,
        ty_id(TY_ATTACHMENT_PAYLOAD),
        request.payload_atom_type,
        &request.payload_bytes,
        &[],
    )
    .map_err(|err| HostError::InvalidInput {
        detail: format!("content address error: {err:?}"),
    })?;

    let byte_length =
        u64::try_from(request.payload_bytes.len()).map_err(|_| HostError::InvalidInput {
            detail: "payload length exceeds u64".to_owned(),
        })?;
    let meta = AttachmentMetadata {
        path: request.path,
        revision: request.revision,
        media_type: request.media_type,
        origin: AttachmentOrigin::AgentProduced {
            author: request.author,
        },
        byte_length,
        payload_digest,
        parent_node_id: request.parent_node_id,
    };
    let meta_cbor = meta.to_cbor_bytes()?;
    let meta_node_id = content_addressed_node_id(
        warp_id,
        ty_id(TY_ATTACHMENT_META),
        ty_id(TY_ATOM_CBOR),
        &meta_cbor,
        &[],
    )
    .map_err(|err| HostError::InvalidInput {
        detail: format!("content address error: {err:?}"),
    })?;

    let revision_header_cbor = RevisionNodeHeader {
        kind: RevisionKind::AgentAttachment,
        revision: request.revision,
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
    if let Some(parent) = request.parent_node_id {
        outgoing.push(OutgoingEdge {
            edge_type: ty_id(EDGE_PREV_REVISION),
            to: parent,
        });
    }
    let revision_node_id = content_addressed_node_id(
        warp_id,
        ty_id(TY_AGENT_ATTACHMENT),
        ty_id(TY_ATOM_CBOR),
        &revision_header_cbor,
        &outgoing,
    )
    .map_err(|err| HostError::InvalidInput {
        detail: format!("content address error: {err:?}"),
    })?;

    Ok(CommitRevisionVars {
        root_node_id,
        revision_node_id,
        revision_node_type: ty_id(TY_AGENT_ATTACHMENT),
        root_edge_type: ty_id(EDGE_HAS_ATTACHMENT),
        revision_header_cbor,
        meta_node_id,
        meta_cbor,
        payload_node_id,
        payload_atom_type: request.payload_atom_type,
        payload_bytes: request.payload_bytes,
        parent_node_id: request.parent_node_id,
    })
}

fn validate_parent_revision(
    store: &GraphStore,
    parent: NodeId,
    new_revision: u64,
) -> Result<(), HostError> {
    let Some(parent_record) = store.node(&parent) else {
        return Err(HostError::InvalidInput {
            detail: "parent revision node is missing".to_owned(),
        });
    };
    if parent_record.ty != ty_id(TY_AGENT_ATTACHMENT)
        && parent_record.ty != ty_id(TY_PROJECTED_FILE)
    {
        return Err(HostError::InvalidInput {
            detail: "parent node must be an attachment or projected file revision".to_owned(),
        });
    }
    let Some(AttachmentValue::Atom(atom)) = store.node_attachment(&parent) else {
        return Err(HostError::InvalidInput {
            detail: "parent revision node missing header atom".to_owned(),
        });
    };
    if atom.type_id != ty_id(TY_ATOM_CBOR) {
        return Err(HostError::InvalidInput {
            detail: "parent revision header must use TY_ATOM_CBOR".to_owned(),
        });
    }
    let parent_header = RevisionNodeHeader::from_cbor_bytes(&atom.bytes).map_err(|err| {
        HostError::InvalidInput {
            detail: format!("invalid parent revision header: {err}"),
        }
    })?;
    if new_revision <= parent_header.revision {
        return Err(HostError::InvalidInput {
            detail: "revision must be strictly greater than parent revision".to_owned(),
        });
    }
    Ok(())
}
