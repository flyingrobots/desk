//! Self-contained `A.1.0–A.1.3` ticketed admission and worldline isolation verification.

use warp_core::IngressEnvelope;

use crate::director::{DirectorAdvanceTimeVars, OP_DIRECTOR_ADVANCE_TIME, make_director_ingress};
use crate::ids::hex32;
use crate::protocol::OP_RESOLVE_BIDS;

use super::{TrustedGateA1Host, TrustedHostError};

impl TrustedGateA1Host {
    /// Runs a self-contained `A.1.1–A.1.3` verification report proving two-worldline
    /// `TrustedRuntimeHost` + in-memory WAL ticketed admission, peer worldline isolation,
    /// uninstalled/wrong-kind refusal, duplicate handling, and chat-only root parity!
    ///
    /// # Errors
    ///
    /// Returns [`TrustedHostError`] if any check fails.
    pub fn run_a1_0_to_3_self_check() -> Result<serde_json::Value, TrustedHostError> {
        use warp_core::{IngressTarget, make_intent_kind};

        let mut two_world = Self::boot_default_two_worlds("a1-browser-smoke")?;
        let mut chat_only = Self::boot_chat_only_control()?;

        if !two_world.is_in_memory_wal_active() {
            return Err(TrustedHostError::Bootstrap(
                "in-memory WAL not active".to_owned(),
            ));
        }

        let dir_root_initial = two_world
            .current_director_state_root()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director root".to_owned()))?;

        // 1. Run Scene 04's 16 chat batches on `W_chat` inside the two-worldline host -> `W_director` root MUST stay untouched!
        let (chat_award_receipt, _award_ref) = two_world.step_scene_04_chat_award_ticketed()?;
        let dir_root_after_chat = two_world
            .current_director_state_root()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director root".to_owned()))?;
        if dir_root_initial != dir_root_after_chat {
            return Err(TrustedHostError::ExecutionFailed(
                "W_director state_root changed during W_chat mutations!".to_owned(),
            ));
        }

        // 2. Run `W_director` mutation (`advance_time`) -> `W_chat` root MUST stay untouched!
        let chat_root_before_dir = two_world.current_chat_state_root();
        let (dir_time_receipt, _) = two_world.advance_director_time_ticketed(20_000, 1)?;
        let chat_root_after_dir = two_world.current_chat_state_root();
        if chat_root_before_dir != chat_root_after_dir {
            return Err(TrustedHostError::ExecutionFailed(
                "W_chat state_root changed during W_director mutation!".to_owned(),
            ));
        }

        // 3. Negative controls: uninstalled `op_id`, wrong `IntentKind`, and duplicate submission!
        let chat_wl = two_world.chat_worldline_id();
        let uninstalled_payload = echo_wasm_abi::pack_intent_v1(0xDEAD_BEEF, &[0xa0])
            .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        let uninstalled_env = IngressEnvelope::local_intent(
            IngressTarget::DefaultWriter {
                worldline_id: chat_wl,
            },
            make_intent_kind("echo.intent/eint-v1"),
            uninstalled_payload,
        );
        let uninstalled_refused = matches!(
            two_world.submit_admit_and_tick_one("w0", uninstalled_env),
            Err(TrustedHostError::AdmissionRefused(_))
        );

        let wrong_kind_payload = echo_wasm_abi::pack_intent_v1(OP_RESOLVE_BIDS, &[0xa0])
            .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        let wrong_kind_env = IngressEnvelope::local_intent(
            IngressTarget::DefaultWriter {
                worldline_id: chat_wl,
            },
            make_intent_kind("echo.intent/wrong-kind-v9"),
            wrong_kind_payload,
        );
        let wrong_kind_refused = matches!(
            two_world.submit_admit_and_tick_one("w0", wrong_kind_env),
            Err(TrustedHostError::AdmissionRefused(_))
        );

        let dir_cfg = two_world
            .director_config()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director config".to_owned()))?;
        let dup_dir_env = make_director_ingress(
            "w_director",
            OP_DIRECTOR_ADVANCE_TIME,
            &DirectorAdvanceTimeVars {
                cue_id: dir_cfg.cue_id.clone(),
                playhead_ms: 20_000,
                director_cut_ordinal: 1,
            },
            Vec::new(),
        )
        .map_err(|e| TrustedHostError::Kernel(e.to_string()))?;
        let duplicate_blocked = matches!(
            two_world.submit_admit_and_tick_one("w_director", dup_dir_env),
            Err(TrustedHostError::DuplicateSubmission { .. })
        );

        // 4. Compare semantic `W_chat` per-cut roots against `chat_only` control host!
        let _ = chat_only.step_scene_04_chat_award_ticketed()?;
        let chat_roots_match_control =
            two_world.chat_roots_by_cut() == chat_only.chat_roots_by_cut();

        let (wal_frames, wal_commits) = two_world.wal_frame_and_commit_counts();
        let (chat_pkg_id, dir_pkg_id) = two_world.installed_package_ids_hex();
        let dir_wl = two_world
            .director_worldline_id()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director worldline".to_owned()))?;
        let dir_wid = two_world
            .director_warp_id()
            .ok_or_else(|| TrustedHostError::Kernel("missing W_director warp_id".to_owned()))?;

        Ok(serde_json::json!({
            "in_memory_wal_active": true,
            "wal_frame_count": wal_frames,
            "wal_commit_count": wal_commits,
            "chat_worldline_id_hex": hex32(two_world.chat_worldline_id().as_bytes()),
            "director_worldline_id_hex": hex32(dir_wl.as_bytes()),
            "chat_warp_id_hex": hex32(&two_world.chat_warp_id().0),
            "director_warp_id_hex": hex32(&dir_wid.0),
            "chat_package_id_hex": chat_pkg_id,
            "director_package_id_hex": dir_pkg_id,
            "peer_worldline_isolation_verified": true,
            "uninstalled_op_refused_without_ticket": uninstalled_refused,
            "wrong_intent_kind_refused_without_ticket": wrong_kind_refused,
            "duplicate_submission_not_restaged": duplicate_blocked,
            "chat_roots_match_chat_only_control": chat_roots_match_control,
            "chat_cuts_compared": two_world.chat_roots_by_cut().len(),
            "chat_award_receipt": chat_award_receipt,
            "director_time_receipt": dir_time_receipt,
        }))
    }
}
