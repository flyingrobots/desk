//! Typed JSON-lines IPC dispatcher bridging Node `Project` to [`ProjectHostSession`].

mod wire;

use desk_project_warp::schema::{TY_ATOM_CBOR, TY_ATOM_RAW, ty_id};
use desk_project_warp::{
    ActorId, AtomQuery, AttachAgentRevisionRequest, ClosureQuery, EdgeQuery, Guide, MediaType,
    VirtualPath, default_closure_selector,
};
use warp_core::{NodeId, WarpId};

use crate::error::HostError;
use crate::session::ProjectHostSession;

use self::wire::{
    HostRequest, WireClosure, WireClosureEdge, WireClosureNode, WireClosureOccurrence, WireEdgeRow,
    WireGuide, WireReadScope, WireResponse, parse_hex32, parse_scope, parse_type_id,
    wire_committed, wire_head, wire_projection, wire_state,
};

/// Maximum incoming JSON-lines command size accepted over the IPC boundary (`64` KiB).
pub const MAX_IPC_LINE_BYTES: usize = 65_536;

/// Processes one JSON-lines command against `session` and returns one canonical JSON response line.
#[must_use]
pub fn handle_ipc_line(session: &mut ProjectHostSession, line: &str) -> String {
    let response = if line.len() > MAX_IPC_LINE_BYTES {
        WireResponse::Err {
            ok: false,
            code: "InvalidInput".to_owned(),
            message: format!("IPC line exceeds {MAX_IPC_LINE_BYTES} bytes"),
            state: wire_state(&session.lifecycle_state()),
        }
    } else {
        match serde_json::from_str::<HostRequest>(line) {
            Ok(request) => dispatch_request(session, request),
            Err(err) => WireResponse::Err {
                ok: false,
                code: "ProtocolError".to_owned(),
                message: format!("invalid JSON IPC request: {err}"),
                state: wire_state(&session.lifecycle_state()),
            },
        }
    };
    serde_json::to_string(&response).unwrap_or_else(|_| {
        "{\"ok\":false,\"code\":\"ProtocolError\",\"message\":\"failed to serialize response\",\"state\":{\"status\":\"unopened\"}}".to_owned()
    })
}

fn dispatch_request(session: &mut ProjectHostSession, request: HostRequest) -> WireResponse {
    let outcome = match request {
        HostRequest::Open => session.open().map(|head| WireResponse::OkHead {
            ok: true,
            state: wire_state(&session.lifecycle_state()),
            head: wire_head(&head),
        }),
        HostRequest::Verify => session.verify().map(|head| WireResponse::OkHead {
            ok: true,
            state: wire_state(&session.lifecycle_state()),
            head: wire_head(&head),
        }),
        HostRequest::Recover => session.recover().map(|head| WireResponse::OkHead {
            ok: true,
            state: wire_state(&session.lifecycle_state()),
            head: wire_head(&head),
        }),
        HostRequest::Close => {
            session.close();
            Ok(WireResponse::OkState {
                ok: true,
                state: wire_state(&session.lifecycle_state()),
            })
        }
        HostRequest::State => Ok(WireResponse::OkState {
            ok: true,
            state: wire_state(&session.lifecycle_state()),
        }),
        HostRequest::Projection => session.projection().map(|proj| WireResponse::OkProjection {
            ok: true,
            state: wire_state(&session.lifecycle_state()),
            projection: wire_projection(&proj),
        }),
        HostRequest::AttachAgentRevision {
            path,
            revision,
            author,
            media_type,
            payload_atom_kind,
            payload_hex,
            parent_node_id,
        } => handle_attach(
            session,
            &path,
            revision,
            &author,
            &media_type,
            &payload_atom_kind,
            &payload_hex,
            parent_node_id.as_deref(),
        ),
        HostRequest::ReadAtom {
            scope,
            warp_id,
            node_id,
            type_id,
        } => handle_read_atom(session, &scope, &warp_id, &node_id, &type_id),
        HostRequest::OutgoingEdges {
            scope,
            warp_id,
            node_id,
            edge_type,
        } => handle_outgoing_edges(session, &scope, &warp_id, &node_id, &edge_type),
        HostRequest::Closure {
            scope,
            warp_id,
            node_id,
            edge_types,
            max_nodes,
            max_depth,
            guide,
        } => handle_closure(
            session,
            &scope,
            &warp_id,
            &node_id,
            &edge_types,
            max_nodes,
            max_depth,
            guide,
        ),
    };

    match outcome {
        Ok(resp) => resp,
        Err(err) => WireResponse::Err {
            ok: false,
            code: err.code().to_owned(),
            message: err.to_string(),
            state: wire_state(&session.lifecycle_state()),
        },
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "unpacks IPC request fields into typed AttachAgentRevisionRequest"
)]
fn handle_attach(
    session: &mut ProjectHostSession,
    path: &str,
    revision: u64,
    author: &str,
    media_type: &str,
    payload_atom_kind: &str,
    payload_hex: &str,
    parent_node_id: Option<&str>,
) -> Result<WireResponse, HostError> {
    let payload_atom_type = match payload_atom_kind {
        "raw" => ty_id(TY_ATOM_RAW),
        "cbor" => ty_id(TY_ATOM_CBOR),
        other => {
            return Err(HostError::InvalidInput {
                detail: format!("unknown payload_atom_kind: {other}"),
            });
        }
    };
    let payload_bytes = hex::decode(payload_hex).map_err(|err| HostError::InvalidInput {
        detail: format!("invalid payload_hex: {err}"),
    })?;
    let parent = match parent_node_id {
        Some(raw) => Some(NodeId(parse_hex32(raw, "parent_node_id")?)),
        None => None,
    };
    let request = AttachAgentRevisionRequest {
        path: VirtualPath::parse(path)?,
        revision,
        author: ActorId::parse(author)?,
        media_type: MediaType::parse(media_type)?,
        payload_atom_type,
        payload_bytes,
        parent_node_id: parent,
    };
    let committed = session.attach_agent_revision(request)?;
    Ok(WireResponse::OkCommitted {
        ok: true,
        state: wire_state(&session.lifecycle_state()),
        committed: wire_committed(&committed),
    })
}

fn handle_read_atom(
    session: &mut ProjectHostSession,
    scope: &WireReadScope,
    warp_id: &str,
    node_id: &str,
    type_id: &str,
) -> Result<WireResponse, HostError> {
    let query = AtomQuery {
        warp_id: WarpId(parse_hex32(warp_id, "warp_id")?),
        node_id: NodeId(parse_hex32(node_id, "node_id")?),
        type_id: parse_type_id(type_id, "type_id")?,
    };
    let bytes = session.read_atom(parse_scope(scope)?, &query)?;
    Ok(WireResponse::OkAtom {
        ok: true,
        state: wire_state(&session.lifecycle_state()),
        atom_bytes_hex: hex::encode(bytes.as_bytes()),
    })
}

fn handle_outgoing_edges(
    session: &mut ProjectHostSession,
    scope: &WireReadScope,
    warp_id: &str,
    node_id: &str,
    edge_type: &str,
) -> Result<WireResponse, HostError> {
    let query = EdgeQuery {
        warp_id: WarpId(parse_hex32(warp_id, "warp_id")?),
        node_id: NodeId(parse_hex32(node_id, "node_id")?),
        edge_type: parse_type_id(edge_type, "edge_type")?,
    };
    let edges = session.outgoing_edges(parse_scope(scope)?, &query)?;
    Ok(WireResponse::OkEdges {
        ok: true,
        state: wire_state(&session.lifecycle_state()),
        edges: edges
            .as_slice()
            .iter()
            .map(|row| WireEdgeRow {
                edge_id: hex::encode(row.edge_id.0),
                to_id: hex::encode(row.to_id.0),
            })
            .collect(),
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "unpacks IPC ClosureQuery fields cleanly"
)]
fn handle_closure(
    session: &mut ProjectHostSession,
    scope: &WireReadScope,
    warp_id: &str,
    node_id: &str,
    edge_types: &[String],
    max_nodes: u64,
    max_depth: u64,
    guide: WireGuide,
) -> Result<WireResponse, HostError> {
    let mut parsed_edges = Vec::with_capacity(edge_types.len());
    for raw in edge_types {
        parsed_edges.push(parse_type_id(raw, "edge_types")?);
    }
    let query = ClosureQuery {
        warp_id: WarpId(parse_hex32(warp_id, "warp_id")?),
        node_id: NodeId(parse_hex32(node_id, "node_id")?),
        edge_types: parsed_edges,
        max_nodes,
        max_depth,
        guide: Guide {
            a: guide.a,
            b: guide.b,
            follow_a: guide.follow_a,
            follow_b: guide.follow_b,
            reach: guide.reach,
        },
    };
    let closure = session.closure(parse_scope(scope)?, &query, default_closure_selector)?;
    Ok(WireResponse::OkClosure {
        ok: true,
        state: wire_state(&session.lifecycle_state()),
        closure: WireClosure {
            nodes: closure
                .nodes
                .iter()
                .map(|row| WireClosureNode {
                    node_id: hex::encode(row.node_id.0),
                    node_type: hex::encode(row.node_type.0),
                    atom_type: hex::encode(&row.atom_type),
                    atom_bytes_hex: hex::encode(&row.atom_bytes),
                })
                .collect(),
            edges: closure
                .edges
                .iter()
                .map(|row| WireClosureEdge {
                    from: row.from,
                    slot: row.slot,
                    edge_id: hex::encode(row.edge_id.0),
                    node: row.node,
                })
                .collect(),
            occurrences: closure
                .occurrences
                .iter()
                .map(|row| WireClosureOccurrence {
                    node: row.node,
                    depth: row.depth,
                })
                .collect(),
        },
    })
}
