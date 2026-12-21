//! Shared room snapshot reader fixture for group-chat acceptance subject suites.

use group_chat_kernel::history::ChatUniverse;
use group_chat_kernel::room_view::RoomSnapshot;

/// Restores and reads the canonical `RoomSnapshot` at `(wl, cut_idx)`.
#[allow(
    dead_code,
    reason = "not every acceptance subject file calls read_room"
)]
pub fn read_room(u: &ChatUniverse, wl: &str, cut_idx: usize) -> RoomSnapshot {
    let (warp_state, _) = u.restore_warp_state_at_cut(wl, cut_idx).unwrap();
    let store = warp_state.store(&u.warp_id).unwrap();
    RoomSnapshot::read_from_store(store, &u.participant_ids).unwrap()
}
