//! Two-worldline and chat-only control bootstrap for `TrustedGateA1Host`.

use warp_core::{
    InboxPolicy, PlaybackMode, TrustedRuntimeHost, WorldlineId, WorldlineRuntime, WorldlineState,
    WriterHead, WriterHeadKey, make_head_id,
};

use crate::bootstrap::{
    IdAllocator, ParticipantSeed, bootstrap_room_engine, default_room_participants,
};
use crate::director::{DirectorConfigV1, build_director_genesis_store, director_root_node_id};
use crate::ids::{hex32, worldline_bytes};
use crate::policy::FloorPolicy;

use super::contracts::{chat_contract_package, director_contract_package, empty_host_engine};
use super::{TrustedGateA1Host, TrustedHostError};

impl TrustedGateA1Host {
    /// Boots a fresh single-worker `TrustedRuntimeHost` with `W_chat` (and optionally `W_director`
    /// when `director_session_id` is `Some`), registers all worldlines and writer heads **before**
    /// enabling the in-memory runtime WAL (`A.1.1` & `A.1.3`), and installs the contract packages.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError::Bootstrap`] if worldline registration, package installation, or
    /// `enable_in_memory_runtime_wal` fails.
    pub fn boot(
        room_id: &str,
        title: &str,
        participants: Vec<ParticipantSeed>,
        policy: FloorPolicy,
        director_session_id: Option<&str>,
    ) -> Result<Self, TrustedHostError> {
        Self::boot_internal(
            room_id,
            title,
            participants,
            policy,
            director_session_id,
            None,
            None,
        )
    }

    /// Boots a two-worldline Synth Lab room (`W_chat` + `W_director`) with optional `due_time_ms`
    /// and `camera_policy_revision` overrides.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if bootstrap fails.
    pub fn boot_two_worlds_with_overrides(
        session_id: &str,
        due_time_ms: Option<u64>,
        camera_policy_revision: Option<u32>,
    ) -> Result<Self, TrustedHostError> {
        Self::boot_internal(
            "synth-lab-123",
            "Synth Lab Group Chat",
            default_room_participants(),
            FloorPolicy::default(),
            Some(session_id),
            due_time_ms,
            camera_policy_revision,
        )
    }

    fn boot_internal(
        room_id: &str,
        title: &str,
        participants: Vec<ParticipantSeed>,
        policy: FloorPolicy,
        director_session_id: Option<&str>,
        due_time_override_ms: Option<u64>,
        camera_policy_override_rev: Option<u32>,
    ) -> Result<Self, TrustedHostError> {
        let mut sorted_p = participants;
        sorted_p.sort_by_key(|p| p.seat);
        let participant_ids: Vec<String> =
            sorted_p.iter().map(|p| p.participant_id.clone()).collect();

        let (chat_warp_id, _tmp_engine, chat_genesis_state, chat_ledger) =
            bootstrap_room_engine(room_id, title, &sorted_p, &policy)
                .map_err(|e| TrustedHostError::Bootstrap(e.to_string()))?;
        let chat_genesis_root = chat_genesis_state.state_root();
        let chat_genesis_root_hex = hex32(&chat_genesis_root);

        let chat_branch_name = "w0".to_owned();
        let chat_wl = WorldlineId::from_bytes(worldline_bytes(&chat_branch_name));

        let mut runtime = WorldlineRuntime::new();
        runtime
            .register_worldline(chat_wl, chat_genesis_state)
            .map_err(|e| TrustedHostError::Bootstrap(format!("register W_chat: {e}")))?;
        runtime
            .register_writer_head(WriterHead::with_routing(
                WriterHeadKey {
                    worldline_id: chat_wl,
                    head_id: make_head_id("default"),
                },
                PlaybackMode::Play,
                InboxPolicy::AcceptAll,
                None,
                true,
            ))
            .map_err(|e| TrustedHostError::Bootstrap(format!("register W_chat writer: {e}")))?;

        let (dir_wl, dir_warp_id, dir_cfg) = if let Some(sess_id) = director_session_id {
            let mut cfg = DirectorConfigV1::scene_04_default(sess_id, chat_genesis_root);
            if let Some(due) = due_time_override_ms {
                cfg.due_time_ms = due;
            }
            if let Some(rev) = camera_policy_override_rev {
                cfg.pointer_policy.camera_policy_revision = rev;
            }
            let (d_wid, d_store) = build_director_genesis_store(&cfg)
                .map_err(|e| TrustedHostError::Bootstrap(e.to_string()))?;
            let d_state = WorldlineState::from_root_store(d_store, director_root_node_id())
                .map_err(|e| TrustedHostError::Bootstrap(e.to_string()))?;
            let d_wl = WorldlineId::from_bytes(worldline_bytes(&cfg.director_worldline_id));
            runtime
                .register_worldline(d_wl, d_state)
                .map_err(|e| TrustedHostError::Bootstrap(format!("register W_director: {e}")))?;
            runtime
                .register_writer_head(WriterHead::with_routing(
                    WriterHeadKey {
                        worldline_id: d_wl,
                        head_id: make_head_id("default"),
                    },
                    PlaybackMode::Play,
                    InboxPolicy::AcceptAll,
                    None,
                    true,
                ))
                .map_err(|e| {
                    TrustedHostError::Bootstrap(format!("register W_director writer: {e}"))
                })?;
            (Some(d_wl), Some(d_wid), Some(cfg))
        } else {
            (None, None, None)
        };

        let mut host = TrustedRuntimeHost::new(runtime, empty_host_engine())
            .map_err(|e| TrustedHostError::Bootstrap(format!("TrustedRuntimeHost::new: {e}")))?;
        let chat_pkg_rec = host
            .register_contract_package(chat_contract_package())
            .map_err(|e| TrustedHostError::Bootstrap(format!("install chat package: {e}")))?;
        let dir_pkg_rec = if dir_wl.is_some() {
            Some(
                host.register_contract_package(director_contract_package())
                    .map_err(|e| {
                        TrustedHostError::Bootstrap(format!("install director package: {e}"))
                    })?,
            )
        } else {
            None
        };

        // Enable in-memory runtime WAL AFTER worldlines and packages are registered (`A.1.1`, `A.1.3`)!
        host.enable_in_memory_runtime_wal().map_err(|e| {
            TrustedHostError::Bootstrap(format!("enable_in_memory_runtime_wal: {e}"))
        })?;

        Ok(Self {
            host,
            chat_worldline_id: chat_wl,
            chat_warp_id,
            chat_branch_name,
            participant_ids,
            policy,
            chat_ids: IdAllocator::default(),
            chat_ledger,
            chat_last_time_ms: 0,
            chat_cut_count: 1,
            chat_roots_by_cut: vec![chat_genesis_root_hex],
            chat_package_record: chat_pkg_rec,
            director_worldline_id: dir_wl,
            director_warp_id: dir_warp_id,
            director_config: dir_cfg,
            director_package_record: dir_pkg_rec,
            ticketed_receipts: Vec::new(),
        })
    }

    /// Boots the default two-worldline Synth Lab room (`W_chat` + `W_director`) with in-memory WAL active.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if bootstrap fails.
    pub fn boot_default_two_worlds(session_id: &str) -> Result<Self, TrustedHostError> {
        Self::boot(
            "synth-lab-123",
            "Synth Lab Group Chat",
            default_room_participants(),
            FloorPolicy::default(),
            Some(session_id),
        )
    }

    /// Boots a single-worldline chat-only control host (`W_chat` only, `W_director` absent) for `A.1.3` differential checks.
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if bootstrap fails.
    pub fn boot_chat_only_control() -> Result<Self, TrustedHostError> {
        Self::boot(
            "synth-lab-123",
            "Synth Lab Group Chat",
            default_room_participants(),
            FloorPolicy::default(),
            None,
        )
    }
}
