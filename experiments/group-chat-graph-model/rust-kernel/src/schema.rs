//! Deterministic WARP node, edge, and type identifiers plus `@mention` extraction.

use std::collections::BTreeSet;
use warp_core::{
    EdgeId, NodeId, TypeId, WarpId, make_edge_id, make_node_id, make_type_id, make_warp_id,
};

/// Node type tag for the room root (`Chat`).
pub const TY_CHAT_ROOT: &str = "chat/root";
/// Node type tag for a room participant (`Human` or `Agent`).
pub const TY_PARTICIPANT: &str = "chat/participant";
/// Node type tag for the navigational transcript index (`head`, `tail`, `count`).
pub const TY_TRANSCRIPT: &str = "chat/transcript";
/// Node type tag for an immutable published transcript message.
pub const TY_MESSAGE: &str = "chat/message";
/// Node type tag for the floor coordination controller.
pub const TY_FLOOR: &str = "chat/floor";
/// Node type tag for an active/queued `@mention` request.
pub const TY_MENTION_REQUEST: &str = "chat/mention_request";
/// Node type tag for an active parallel bidding round.
pub const TY_BID_ROUND: &str = "chat/bid_round";
/// Node type tag for a preallocated per-agent bid slot.
pub const TY_BID_SLOT: &str = "chat/bid_slot";
/// Node type tag for an active speaker floor lease.
pub const TY_FLOOR_LEASE: &str = "chat/floor_lease";
/// Node type tag for an active generation invocation.
pub const TY_INVOCATION: &str = "chat/invocation";
/// Payload type tag for canonical CBOR room attachments (`edict.canonical-cbor/v1`).
pub const TY_ATOM_CBOR: &str = "chat/atom.cbor.v1";

/// Edge type connecting `Chat -> Participant`.
pub const EDGE_HAS_PARTICIPANT: &str = "chat/has_participant";
/// Edge type connecting `Chat -> TranscriptIndex`.
pub const EDGE_HAS_TRANSCRIPT: &str = "chat/has_transcript";
/// Edge type connecting `Chat -> Floor`.
pub const EDGE_HAS_FLOOR: &str = "chat/has_floor";
/// Edge type connecting `TranscriptIndex -> first Message`.
pub const EDGE_HEAD: &str = "chat/head";
/// Edge type connecting `TranscriptIndex -> latest Message`.
pub const EDGE_TAIL: &str = "chat/tail";
/// Navigational edge connecting `Message(i) -> Message(i + 1)`.
pub const EDGE_NEXT: &str = "chat/next";
/// Navigational edge connecting `Message(i + 1) -> Message(i)` (creates legal cycle with `next`).
pub const EDGE_PREV: &str = "chat/prev";
/// Edge connecting `Message -> author Participant`.
pub const EDGE_AUTHORED_BY: &str = "chat/authored_by";
/// Edge connecting `Message -> mentioned agent Participant`.
pub const EDGE_MENTIONS: &str = "chat/mentions";
/// Edge connecting `Floor -> queued/active MentionRequest`.
pub const EDGE_PENDING_REQUEST: &str = "chat/pending_request";
/// Edge connecting `MentionRequest -> target Participant`.
pub const EDGE_REQUEST_TARGET: &str = "chat/request_target";
/// Edge connecting `MentionRequest -> originating human Message`.
pub const EDGE_REQUEST_ORIGIN: &str = "chat/request_origin";
/// Edge connecting `Floor -> active BidRound`.
pub const EDGE_ACTIVE_ROUND: &str = "chat/active_round";
/// Edge connecting `BidRound -> preallocated BidSlot`.
pub const EDGE_HAS_SLOT: &str = "chat/has_slot";
/// Edge connecting `BidSlot -> bidder Participant`.
pub const EDGE_SLOT_BIDDER: &str = "chat/slot_bidder";
/// Edge connecting `Floor -> active FloorLease`.
pub const EDGE_ACTIVE_LEASE: &str = "chat/active_lease";
/// Edge connecting `FloorLease -> holder Participant`.
pub const EDGE_LEASE_HOLDER: &str = "chat/lease_holder";
/// Edge connecting `FloorLease -> associated MentionRequest` (for direct awards).
pub const EDGE_LEASE_REQUEST: &str = "chat/lease_request";
/// Edge connecting `FloorLease -> outstanding GenerationInvocation`.
pub const EDGE_ACTIVE_INVOCATION: &str = "chat/active_invocation";
/// Edge connecting `GenerationInvocation -> holder Participant`.
pub const EDGE_INVOCATION_AGENT: &str = "chat/invocation_agent";

/// Canonical root `WarpId` assigned by `warp_core::EngineBuilder::new`.
#[must_use]
pub fn room_warp_id(_room_id: &str) -> WarpId {
    make_warp_id("root")
}

/// Deterministic `TypeId` helper.
#[must_use]
pub fn ty_id(label: &str) -> TypeId {
    make_type_id(label)
}

/// Root `Chat` node ID.
#[must_use]
pub fn chat_root_node_id() -> NodeId {
    make_node_id("room/chat_root")
}

/// Singleton `TranscriptIndex` node ID.
#[must_use]
pub fn transcript_node_id() -> NodeId {
    make_node_id("room/transcript_index")
}

/// Singleton `Floor` node ID.
#[must_use]
pub fn floor_node_id() -> NodeId {
    make_node_id("room/floor")
}

/// Deterministic `Participant` node ID from stable handle.
#[must_use]
pub fn participant_node_id(participant_id: &str) -> NodeId {
    make_node_id(&format!("room/participant/{participant_id}"))
}

/// Deterministic `Message` node ID from message ID (`m1`, `m2`, …).
#[must_use]
pub fn message_node_id(message_id: &str) -> NodeId {
    make_node_id(&format!("room/message/{message_id}"))
}

/// Deterministic `MentionRequest` node ID.
#[must_use]
pub fn request_node_id(request_id: &str) -> NodeId {
    make_node_id(&format!("room/request/{request_id}"))
}

/// Deterministic `BidRound` node ID.
#[must_use]
pub fn round_node_id(round_id: &str) -> NodeId {
    make_node_id(&format!("room/round/{round_id}"))
}

/// Deterministic `BidSlot` node ID.
#[must_use]
pub fn slot_node_id(slot_id: &str) -> NodeId {
    make_node_id(&format!("room/slot/{slot_id}"))
}

/// Deterministic `FloorLease` node ID.
#[must_use]
pub fn lease_node_id(lease_id: &str) -> NodeId {
    make_node_id(&format!("room/lease/{lease_id}"))
}

/// Deterministic `GenerationInvocation` node ID.
#[must_use]
pub fn invocation_node_id(invocation_id: &str) -> NodeId {
    make_node_id(&format!("room/invocation/{invocation_id}"))
}

/// Deterministic `EdgeId` from `(edge_label, from_tag, to_tag)`.
#[must_use]
pub fn edge_id(edge_label: &str, from_tag: &str, to_tag: &str) -> EdgeId {
    make_edge_id(&format!("{edge_label}:{from_tag}->{to_tag}"))
}

/// Extracts known agent handles mentioned via `@handle` in textual appearance order,
/// deduplicating each target within one message and leaving unknown handles as ordinary text (§5).
#[must_use]
pub fn extract_agent_mentions(text: &str, known_agent_ids: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::new();
    let bytes = text.as_bytes();
    let mut idx = 0;

    while idx < bytes.len() {
        if bytes[idx] == b'@' {
            let boundary_ok = idx == 0 || !is_handle_char(bytes[idx - 1]);
            if boundary_ok {
                let start = idx + 1;
                let mut end = start;
                while end < bytes.len() && is_handle_char(bytes[end]) {
                    end += 1;
                }
                if end > start
                    && let Some(raw_slice) = text.get(start..end)
                {
                    let candidate = raw_slice.to_ascii_lowercase();
                    if known_agent_ids.iter().any(|known| known == &candidate)
                        && seen.insert(candidate.clone())
                    {
                        ordered.push(candidate);
                    }
                }
                idx = end;
                continue;
            }
        }
        idx += 1;
    }

    ordered
}

const fn is_handle_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}
