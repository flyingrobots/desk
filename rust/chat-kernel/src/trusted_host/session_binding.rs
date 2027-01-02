//! Cross-check the disconnected title trace against the actual W_chat genesis.
use super::{FloorPolicy, TrustedGateA1Host, hex32};
use crate::{bootstrap::default_room_participants, room_view::RoomSnapshot};

#[test]
fn c01_title_basis_matches_the_trusted_room() -> Result<(), Box<dyn std::error::Error>> {
    let mut seeds = default_room_participants();
    seeds.retain(|p| p.participant_id != "agy");
    let host = TrustedGateA1Host::boot("desk-chat", "Desk", seeds, FloorPolicy::default(), None)?;
    let state = host
        .host
        .runtime()
        .worldlines()
        .get(&host.chat_worldline_id)
        .ok_or("missing room")?
        .state();
    let store = state
        .warp_state()
        .store(&host.chat_warp_id)
        .ok_or("missing room store")?;
    let room = RoomSnapshot::read_from_store(store, &host.participant_ids)?;
    let observed = serde_json::json!({
        "room": room.room_id, "worldline": hex32(host.chat_worldline_id.as_bytes()),
        "root": hex32(&state.state_root()), "policy": room.policy_version,
        "epoch": room.floor.epoch, "roster": room.participants,
    });
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("../../../../src/room-genesis.json"))?;
    assert_eq!(observed, expected, "C01 room basis drift: {observed}");
    Ok(())
}
