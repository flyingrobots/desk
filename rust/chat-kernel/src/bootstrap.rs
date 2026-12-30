//! Room graph genesis construction, rule registration, and deterministic work-ID allocation.

use serde::{Deserialize, Serialize};
use warp_core::{
    EdgeRecord, Engine, EngineBuilder, GraphStore, NodeRecord, SchedulerKind, WarpId,
    WorldlineState,
};

use crate::cbor_atoms::{FloorPhase, ParticipantRole, RoomAtom};
use crate::error::KernelError;
use crate::evidence::EvidenceLedger;
use crate::policy::FloorPolicy;
use crate::room_view::register_genesis_labels;
use crate::rules::register_chat_rules;
use crate::schema::{
    EDGE_HAS_FLOOR, EDGE_HAS_PARTICIPANT, EDGE_HAS_TRANSCRIPT, TY_CHAT_ROOT, TY_FLOOR,
    TY_PARTICIPANT, TY_TRANSCRIPT, chat_root_node_id, edge_id, floor_node_id, participant_node_id,
    room_warp_id, transcript_node_id, ty_id,
};

/// Seed descriptor for a room participant at genesis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParticipantSeed {
    /// Stable handle (`james`, `agy`, `codex`, `local`).
    pub participant_id: String,
    /// Human-readable display name.
    pub display_name: String,
    /// Human vs Agent role.
    pub role: ParticipantRole,
    /// Unique seat number (`0..N`).
    pub seat: u32,
    /// Agent configuration revision.
    pub config_rev: String,
}

/// Monotonic per-worldline ID allocator stored inside each worldline branch so cold replay
/// and forked branches produce deterministic, collision-free identities (§4, §7).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdAllocator {
    /// Next mention request counter.
    pub next_request: u64,
    /// Next bid round counter.
    pub next_round: u64,
    /// Next floor lease counter.
    pub next_lease: u64,
    /// Next generation invocation counter.
    pub next_invocation: u64,
    /// Next observation counter.
    pub next_observation: u64,
    /// Next award decision counter.
    pub next_award: u64,
    /// Monotonic queue order key for FIFO mention requests.
    pub next_queue_order: i64,
}

impl IdAllocator {
    /// Allocates a fresh mention request ID scoped to `wl`.
    pub fn alloc_request(&mut self, wl: &str) -> String {
        self.next_request = self.next_request.saturating_add(1);
        format!("{wl}-req-{}", self.next_request)
    }

    /// Allocates a fresh bid round ID scoped to `wl`.
    pub fn alloc_round(&mut self, wl: &str) -> String {
        self.next_round = self.next_round.saturating_add(1);
        format!("{wl}-round-{}", self.next_round)
    }

    /// Allocates a fresh floor lease ID scoped to `wl`.
    pub fn alloc_lease(&mut self, wl: &str) -> String {
        self.next_lease = self.next_lease.saturating_add(1);
        format!("{wl}-lease-{}", self.next_lease)
    }

    /// Allocates a fresh generation invocation ID scoped to `wl`.
    pub fn alloc_invocation(&mut self, wl: &str) -> String {
        self.next_invocation = self.next_invocation.saturating_add(1);
        format!("{wl}-inv-{}", self.next_invocation)
    }

    /// Allocates a fresh observation ID scoped to `wl` and `tag` (`bid` or `gen`).
    pub fn alloc_observation(&mut self, wl: &str, tag: &str) -> String {
        self.next_observation = self.next_observation.saturating_add(1);
        format!("{wl}-obs-{tag}-{}", self.next_observation)
    }

    /// Allocates a fresh award decision ID scoped to `wl`.
    pub fn alloc_award(&mut self, wl: &str) -> String {
        self.next_award = self.next_award.saturating_add(1);
        format!("{wl}-award-{}", self.next_award)
    }

    /// Allocates the next FIFO queue order key.
    pub fn alloc_back_order_key(&mut self) -> i64 {
        self.next_queue_order = self.next_queue_order.saturating_add(1);
        self.next_queue_order
    }
}

/// Default four-participant seed for the Synth Lab wallet experiment (`James`, `Agy`, `Codex`, `Local`).
#[must_use]
pub fn default_room_participants() -> Vec<ParticipantSeed> {
    vec![
        ParticipantSeed {
            participant_id: "james".to_owned(),
            display_name: "James".to_owned(),
            role: ParticipantRole::Human,
            seat: 0,
            config_rev: "human@local".to_owned(),
        },
        ParticipantSeed {
            participant_id: "agy".to_owned(),
            display_name: "Agy".to_owned(),
            role: ParticipantRole::Agent,
            seat: 1,
            config_rev: "agy@fixture-v1".to_owned(),
        },
        ParticipantSeed {
            participant_id: "codex".to_owned(),
            display_name: "Codex".to_owned(),
            role: ParticipantRole::Agent,
            seat: 2,
            config_rev: "codex@fixture-v1".to_owned(),
        },
        ParticipantSeed {
            participant_id: "local".to_owned(),
            display_name: "Local".to_owned(),
            role: ParticipantRole::Agent,
            seat: 3,
            config_rev: "local@fixture-v1".to_owned(),
        },
    ]
}

/// Two-participant seed (`James` + `Codex`) for Stage 2's minimal headless race (§8.2).
#[must_use]
pub fn minimal_race_participants() -> Vec<ParticipantSeed> {
    vec![
        ParticipantSeed {
            participant_id: "james".to_owned(),
            display_name: "James".to_owned(),
            role: ParticipantRole::Human,
            seat: 0,
            config_rev: "human@local".to_owned(),
        },
        ParticipantSeed {
            participant_id: "codex".to_owned(),
            display_name: "Codex".to_owned(),
            role: ParticipantRole::Agent,
            seat: 1,
            config_rev: "codex@fixture-v1".to_owned(),
        },
    ]
}

/// Constructs the genesis `GraphStore`, `Engine` (single-worker `Radix` scheduler with all 9 `cmd/chat/*` rules),
/// initial `WorldlineState`, and labeled `EvidenceLedger`.
///
/// # Errors
///
/// Returns [`KernelError`] if canonical CBOR encoding, rule registration, or `WorldlineState` setup fails.
pub fn bootstrap_room_engine(
    room_id: &str,
    title: &str,
    participants: &[ParticipantSeed],
    policy: &FloorPolicy,
) -> Result<(WarpId, Engine, WorldlineState, EvidenceLedger), KernelError> {
    let warp_id = room_warp_id(room_id);
    let mut store = GraphStore::new(warp_id);

    let chat_id = chat_root_node_id();
    let tx_id = transcript_node_id();
    let fl_id = floor_node_id();

    store.insert_node(
        chat_id,
        NodeRecord {
            ty: ty_id(TY_CHAT_ROOT),
        },
    );
    store.set_node_attachment(
        chat_id,
        Some(
            RoomAtom::Chat {
                room_id: room_id.to_owned(),
                title: title.to_owned(),
                policy_version: policy.policy_version.clone(),
                base_threshold_tenths: policy.base_threshold_tenths,
                escalation_per_bot_tenths: policy.escalation_per_bot_tenths,
                recency_penalty_tenths: policy.recency_penalty_tenths,
                recency_turn_window: u32::try_from(policy.recency_turn_window).unwrap_or(u32::MAX),
                max_consecutive_bots: policy.max_consecutive_bots,
            }
            .to_attachment()?,
        ),
    );

    store.insert_node(
        tx_id,
        NodeRecord {
            ty: ty_id(TY_TRANSCRIPT),
        },
    );
    store.set_node_attachment(
        tx_id,
        Some(
            RoomAtom::Transcript {
                count: 0,
                head_id: String::new(),
                tail_id: String::new(),
            }
            .to_attachment()?,
        ),
    );
    store.insert_edge(
        chat_id,
        EdgeRecord {
            id: edge_id(EDGE_HAS_TRANSCRIPT, "chat", "transcript"),
            from: chat_id,
            to: tx_id,
            ty: ty_id(EDGE_HAS_TRANSCRIPT),
        },
    );

    store.insert_node(
        fl_id,
        NodeRecord {
            ty: ty_id(TY_FLOOR),
        },
    );
    store.set_node_attachment(
        fl_id,
        Some(
            RoomAtom::Floor {
                epoch: 0,
                phase: FloorPhase::Idle,
                consecutive_bots: 0,
                last_logical_time_ms: 0,
                deadline_ms: None,
                active_round_id: None,
                active_lease_id: None,
                request_queue: Vec::new(),
                requests_suspended_at_cap: false,
            }
            .to_attachment()?,
        ),
    );
    store.insert_edge(
        chat_id,
        EdgeRecord {
            id: edge_id(EDGE_HAS_FLOOR, "chat", "floor"),
            from: chat_id,
            to: fl_id,
            ty: ty_id(EDGE_HAS_FLOOR),
        },
    );

    let mut seen_participant_ids = std::collections::BTreeSet::new();
    for seed in participants {
        if !seen_participant_ids.insert(seed.participant_id.as_str()) {
            return Err(KernelError::WireDecode {
                boundary: "ParticipantSeed",
                detail: format!("duplicate participant_id '{}'", seed.participant_id),
            });
        }
    }

    let mut sorted_participants = participants.to_vec();
    sorted_participants.sort_by_key(|p| p.seat);
    let mut participant_ids = Vec::with_capacity(sorted_participants.len());

    for seed in &sorted_participants {
        let pnode = participant_node_id(&seed.participant_id);
        store.insert_node(
            pnode,
            NodeRecord {
                ty: ty_id(TY_PARTICIPANT),
            },
        );
        store.set_node_attachment(
            pnode,
            Some(
                RoomAtom::Participant {
                    participant_id: seed.participant_id.clone(),
                    display_name: seed.display_name.clone(),
                    role: seed.role,
                    seat: seed.seat,
                    config_rev: seed.config_rev.clone(),
                }
                .to_attachment()?,
            ),
        );
        store.insert_edge(
            chat_id,
            EdgeRecord {
                id: edge_id(EDGE_HAS_PARTICIPANT, "chat", &seed.participant_id),
                from: chat_id,
                to: pnode,
                ty: ty_id(EDGE_HAS_PARTICIPANT),
            },
        );
        participant_ids.push(seed.participant_id.clone());
    }

    let mut engine = EngineBuilder::new(store, chat_id)
        .scheduler(SchedulerKind::Radix)
        .workers(1)
        .build();
    register_chat_rules(&mut engine)?;

    let worldline_state = WorldlineState::try_from(engine.state().clone()).map_err(|err| {
        KernelError::EngineFailure {
            stage: "WorldlineState::try_from",
            detail: err.to_string(),
        }
    })?;
    let root_warp_id = worldline_state.root().warp_id;

    let mut ledger = EvidenceLedger::default();
    register_genesis_labels(&mut ledger, &participant_ids);

    Ok((root_warp_id, engine, worldline_state, ledger))
}
