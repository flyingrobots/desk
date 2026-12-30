//! `W_director` genesis `GraphStore` builder, typed `DirectorSnapshotV1` reader, and label map.

use serde::{Deserialize, Serialize};
use warp_core::{EdgeRecord, GraphStore, NodeId, NodeRecord, WarpId};

use crate::error::KernelError;
use crate::ids::hex32;
use crate::schema::{edge_id, ty_id};

use super::atoms::{
    CueObstructionV1, DirectorAtom, DirectorConfigV1, DirectorRevealPhase, FocusLeaseV1,
    ObservedFloorAwardV1,
};
use super::{
    EDGE_CUE_HAS_FOCUS, EDGE_CUE_HAS_OBSERVATION, EDGE_DIRECTOR_HAS_CUE,
    SCENE_04_PENALTY_REVEAL_MS, SCENE_04_THRESHOLD_REVEAL_MS, TY_DIRECTOR_CUE, TY_DIRECTOR_FOCUS,
    TY_DIRECTOR_OBSERVATION, TY_DIRECTOR_ROOT, director_cue_node_id, director_focus_node_id,
    director_obs_node_id, director_root_node_id, director_warp_id,
};

/// Builds `W_director`'s genesis `GraphStore` for `config`.
///
/// # Errors
///
/// Returns [`KernelError`] if canonical CBOR atom encoding fails.
pub fn build_director_genesis_store(
    config: &DirectorConfigV1,
) -> Result<(WarpId, GraphStore), KernelError> {
    let wid = director_warp_id(&config.session_id);
    let mut store = GraphStore::new(wid);

    let root_n = director_root_node_id();
    let cue_n = director_cue_node_id(&config.cue_id);
    let obs_n = director_obs_node_id(&config.cue_id);
    let foc_n = director_focus_node_id(&config.cue_id);

    store.insert_node(
        root_n,
        NodeRecord {
            ty: ty_id(TY_DIRECTOR_ROOT),
        },
    );
    store.set_node_attachment(
        root_n,
        Some(
            DirectorAtom::Root {
                show_revision: config.show_revision.clone(),
                session_id: config.session_id.clone(),
                director_worldline_id: config.director_worldline_id.clone(),
                playhead_ms: 0,
                crossed_markers: Vec::new(),
            }
            .to_attachment()?,
        ),
    );

    store.insert_node(
        cue_n,
        NodeRecord {
            ty: ty_id(TY_DIRECTOR_CUE),
        },
    );
    store.set_node_attachment(
        cue_n,
        Some(
            DirectorAtom::Cue {
                cue_id: config.cue_id.clone(),
                subject_branch: config.subject_branch.clone(),
                expected_subject_genesis_root_hex: hex32(&config.expected_subject_genesis_root),
                expected_room_id: config.selector.room_id.clone(),
                resolved_bid_round_ordinal: config.selector.resolved_bid_round_ordinal,
                expected_consecutive_bots_before: config.selector.expected_consecutive_bots_before,
                scene_start_ms: config.scene_start_ms,
                due_time_ms: config.due_time_ms,
                scene_end_ms: config.scene_end_ms,
                pointer_policy: config.pointer_policy.clone(),
                time_eligible: false,
                obstruction: None,
            }
            .to_attachment()?,
        ),
    );

    store.insert_node(
        obs_n,
        NodeRecord {
            ty: ty_id(TY_DIRECTOR_OBSERVATION),
        },
    );
    store.set_node_attachment(
        obs_n,
        Some(
            DirectorAtom::ObservationSlot {
                cue_id: config.cue_id.clone(),
                observed: None,
            }
            .to_attachment()?,
        ),
    );

    store.insert_node(
        foc_n,
        NodeRecord {
            ty: ty_id(TY_DIRECTOR_FOCUS),
        },
    );
    store.set_node_attachment(
        foc_n,
        Some(
            DirectorAtom::FocusSlot {
                cue_id: config.cue_id.clone(),
                focus: None,
            }
            .to_attachment()?,
        ),
    );

    store.insert_edge(
        root_n,
        EdgeRecord {
            id: edge_id(EDGE_DIRECTOR_HAS_CUE, "root", &config.cue_id),
            from: root_n,
            to: cue_n,
            ty: ty_id(EDGE_DIRECTOR_HAS_CUE),
        },
    );
    store.insert_edge(
        cue_n,
        EdgeRecord {
            id: edge_id(EDGE_CUE_HAS_OBSERVATION, &config.cue_id, "obs"),
            from: cue_n,
            to: obs_n,
            ty: ty_id(EDGE_CUE_HAS_OBSERVATION),
        },
    );
    store.insert_edge(
        cue_n,
        EdgeRecord {
            id: edge_id(EDGE_CUE_HAS_FOCUS, &config.cue_id, "focus"),
            from: cue_n,
            to: foc_n,
            ty: ty_id(EDGE_CUE_HAS_FOCUS),
        },
    );

    Ok((wid, store))
}

/// Materialized typed snapshot of `W_director`'s `GraphStore` at a director cut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorSnapshotV1 {
    /// Show revision.
    pub show_revision: String,
    /// Session ID.
    pub session_id: String,
    /// Director branch name.
    pub director_worldline_id: String,
    /// Current integer presentation timestamp (`playhead_ms`).
    pub playhead_ms: u64,
    /// Crossed scene sub-markers in deterministic order.
    pub crossed_markers: Vec<String>,
    /// Cue ID.
    pub cue_id: String,
    /// Scene start timestamp.
    pub scene_start_ms: u64,
    /// Focus due timestamp.
    pub due_time_ms: u64,
    /// Scene end timestamp.
    pub scene_end_ms: u64,
    /// True once `playhead_ms >= due_time_ms`.
    pub time_eligible: bool,
    /// Active late-evidence freeze diagnostic (`Some` iff `time_eligible && observed.is_none()`).
    pub obstruction: Option<CueObstructionV1>,
    /// Verified floor-award observation (`Some` once observed).
    pub observed: Option<ObservedFloorAwardV1>,
    /// Committed camera & pointer focus (`Some` once both `time_eligible` and `observed` hold).
    pub focus: Option<FocusLeaseV1>,
    /// Deterministic progressive reveal phase for non-spoiler masking across all panes.
    pub reveal_phase: DirectorRevealPhase,
    /// True when all panes must mask the winning actor & lease (`reveal_phase != WinnerFocused`).
    pub mask_winner_spoilers: bool,
}

impl DirectorSnapshotV1 {
    /// Reads and validates a [`DirectorSnapshotV1`] from `store` for `cue_id`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::CanonicalAtom`] if any director node or atom is missing or invalid.
    pub fn read_from_store(store: &GraphStore, cue_id: &str) -> Result<Self, KernelError> {
        let root_att = store
            .node_attachment(&director_root_node_id())
            .ok_or_else(|| KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::root",
                detail: "missing root attachment".to_owned(),
            })?;
        let DirectorAtom::Root {
            show_revision,
            session_id,
            director_worldline_id,
            playhead_ms,
            crossed_markers,
        } = DirectorAtom::from_attachment(root_att)?
        else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::root",
                detail: "wrong root atom variant".to_owned(),
            });
        };

        let cue_att = store
            .node_attachment(&director_cue_node_id(cue_id))
            .ok_or_else(|| KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::cue",
                detail: "missing cue attachment".to_owned(),
            })?;
        let DirectorAtom::Cue {
            scene_start_ms,
            due_time_ms,
            scene_end_ms,
            time_eligible,
            obstruction,
            ..
        } = DirectorAtom::from_attachment(cue_att)?
        else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::cue",
                detail: "wrong cue atom variant".to_owned(),
            });
        };

        let obs_att = store
            .node_attachment(&director_obs_node_id(cue_id))
            .ok_or_else(|| KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::obs",
                detail: "missing obs attachment".to_owned(),
            })?;
        let DirectorAtom::ObservationSlot { observed, .. } =
            DirectorAtom::from_attachment(obs_att)?
        else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::obs",
                detail: "wrong obs atom variant".to_owned(),
            });
        };

        let foc_att = store
            .node_attachment(&director_focus_node_id(cue_id))
            .ok_or_else(|| KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::focus",
                detail: "missing focus attachment".to_owned(),
            })?;
        let DirectorAtom::FocusSlot { focus, .. } = DirectorAtom::from_attachment(foc_att)? else {
            return Err(KernelError::CanonicalAtom {
                context: "DirectorSnapshotV1::focus",
                detail: "wrong focus atom variant".to_owned(),
            });
        };

        let reveal_phase = if focus.is_some() {
            DirectorRevealPhase::WinnerFocused
        } else if time_eligible {
            DirectorRevealPhase::FrozenAwaitingEvidence
        } else if playhead_ms < scene_start_ms {
            DirectorRevealPhase::PreSceneMasked
        } else if playhead_ms < SCENE_04_PENALTY_REVEAL_MS {
            DirectorRevealPhase::RawBidsOnly
        } else if playhead_ms < SCENE_04_THRESHOLD_REVEAL_MS {
            DirectorRevealPhase::PenaltyAppliedMasked
        } else {
            DirectorRevealPhase::ThresholdRevealedMasked
        };

        Ok(Self {
            show_revision,
            session_id,
            director_worldline_id,
            playhead_ms,
            crossed_markers,
            cue_id: cue_id.to_owned(),
            scene_start_ms,
            due_time_ms,
            scene_end_ms,
            time_eligible,
            obstruction,
            observed,
            focus,
            reveal_phase,
            mask_winner_spoilers: reveal_phase != DirectorRevealPhase::WinnerFocused,
        })
    }
}

/// Formats `ActualFootprint` reads and writes against `W_director`'s human-readable node labels.
#[must_use]
pub fn director_label_map(cue_id: &str) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    map.insert(
        hex32(&director_root_node_id().0),
        "director:root".to_owned(),
    );
    map.insert(
        hex32(&director_cue_node_id(cue_id).0),
        format!("director:cue:{cue_id}"),
    );
    map.insert(
        hex32(&director_obs_node_id(cue_id).0),
        format!("director:obs:{cue_id}"),
    );
    map.insert(
        hex32(&director_focus_node_id(cue_id).0),
        format!("director:focus:{cue_id}"),
    );
    map
}

#[must_use]
pub(super) fn format_actual_director_accesses(
    actual: &warp_core::ActualFootprint,
    labels: &std::collections::BTreeMap<String, String>,
) -> (Vec<String>, Vec<String>) {
    let fmt_node = |id: &NodeId| {
        let h = hex32(&id.0);
        labels
            .get(&h)
            .cloned()
            .unwrap_or_else(|| format!("ingress:{}", &h[..10]))
    };
    let mut reads = std::collections::BTreeSet::new();
    let mut writes = std::collections::BTreeSet::new();
    for nid in actual.nodes_read() {
        reads.insert(format!("node:{}", fmt_node(nid)));
    }
    for nid in actual.nodes_write() {
        writes.insert(format!("node:{}", fmt_node(nid)));
    }
    for ak in actual.attachments_read() {
        if let warp_core::AttachmentOwner::Node(nk) = ak.owner {
            reads.insert(format!("atom:{}", fmt_node(&nk.local_id)));
        }
    }
    for ak in actual.attachments_write() {
        if let warp_core::AttachmentOwner::Node(nk) = ak.owner {
            writes.insert(format!("atom:{}", fmt_node(&nk.local_id)));
        }
    }
    (reads.into_iter().collect(), writes.into_iter().collect())
}
