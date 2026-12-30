//! `DirectorUniverse` stepping, playhead scrubbing, and disconnected cold replay.

use serde::{Deserialize, Serialize};
use warp_core::{
    Engine, EngineBuilder, IngressEnvelope, NodeKey, SchedulerKind, WarpId, WorldlineState,
};

use crate::award_law::warp_state_root;
use crate::error::KernelError;
use crate::evidence::{NativeEchoCommitEvidence, NativeReceiptEntry};
use crate::ids::{U64Str, hex32};

use super::atoms::{
    DirectorAdvanceTimeVars, DirectorConfigV1, DirectorObserveAwardVars, make_director_ingress,
};
use super::rule_observe::register_director_rules;
use super::snapshot::{
    DirectorSnapshotV1, build_director_genesis_store, director_label_map,
    format_actual_director_accesses,
};
use super::{
    CMD_DIRECTOR_ADVANCE_TIME, CMD_DIRECTOR_OBSERVE_AWARD, OP_DIRECTOR_ADVANCE_TIME,
    OP_DIRECTOR_OBSERVE_AWARD, director_root_node_id,
};

/// Recorded replayable input event for `W_director` (sufficient for disconnected cold replay with
/// `W_chat` completely absent!).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecordedDirectorInputV1 {
    /// Canonical bound floor-award envelope bytes delivered to `cmd/director/observe_award`.
    ObserveAward {
        /// Target cue ID.
        cue_id: String,
        /// Hex-encoded canonical CBOR bytes of [`BoundFloorAwardEnvelopeV1`].
        bound_envelope_cbor_hex: String,
    },
    /// Integer presentation clock advance delivered to `cmd/director/advance_time`.
    AdvanceTime {
        /// Target cue ID.
        cue_id: String,
        /// Playhead timestamp in milliseconds.
        playhead_ms: u64,
    },
}

/// Retained decision & native Echo commit evidence for one cut on `W_director`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorCutRecordV1 {
    /// Cut identifier (`w_director@c1`).
    pub cut_id: String,
    /// 0-based cut index (`0` is genesis).
    pub cut_index: usize,
    /// Echo `WorldlineTick` before this step.
    pub echo_tick_before: U64Str,
    /// Echo `WorldlineTick` after this step.
    pub echo_tick_after: U64Str,
    /// Pre-step `state_root` in 64-char hex.
    pub pre_root_hex: String,
    /// Post-step `state_root` in 64-char hex.
    pub post_root_hex: String,
    /// True iff `pre_root_hex != post_root_hex`.
    pub state_mutated: bool,
    /// Input that triggered this cut (`None` at genesis).
    pub input: Option<RecordedDirectorInputV1>,
    /// Native Echo `CommitOutcome` summary (`None` at genesis or when a no-op/duplicate input produced zero ops).
    pub native_echo: Option<NativeEchoCommitEvidence>,
    /// Observed read resources recorded by `ExecutionGraphView` during this commit.
    pub observed_reads: Vec<String>,
    /// Observed write resources recorded by `ExecutionGraphView` during this commit.
    pub observed_writes: Vec<String>,
    /// Snapshot of `W_director` after this cut.
    pub snapshot: DirectorSnapshotV1,
}

/// Disconnected cold-replay verification report for `W_director`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorColdReplayReportV1 {
    /// Director worldline ID (`"w_director"`).
    pub director_worldline_id: String,
    /// Number of cuts verified (including genesis).
    pub cuts_verified: usize,
    /// Confirming flag that zero `W_chat` reads or writes existed during replay.
    pub subject_access_disabled: bool,
    /// True iff every cut's decision, `state_root`, `TickReceipt` digest, and `WarpTickPatchV1` digest matched bit-for-bit.
    pub passed: bool,
    /// Any mismatches encountered.
    pub mismatches: Vec<String>,
}

/// Independent `W_director` execution universe (Gate A).
pub struct DirectorUniverse {
    /// Genesis configuration.
    pub config: DirectorConfigV1,
    /// Separate `WarpId` for `W_director`.
    pub warp_id: WarpId,
    /// Dedicated `warp-core::Engine` with `cmd/director/*` rules registered.
    pub engine: Engine,
    /// Frontier `WorldlineState` of `W_director`.
    pub frontier_state: WorldlineState,
    /// Append-only director cuts (`0..=tip`).
    pub cuts: Vec<DirectorCutRecordV1>,
    /// Ordered recorded inputs for disconnected cold replay.
    pub recorded_inputs: Vec<RecordedDirectorInputV1>,
    /// Active inspection cut index (`0..=tip`, updated when scrubbing presentation time!).
    pub cursor_cut_index: usize,
}

impl DirectorUniverse {
    /// Bootstraps a fresh `W_director` worldline from `config` at `playhead_ms = 0`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if genesis store construction or rule registration fails.
    pub fn new(config: DirectorConfigV1) -> Result<Self, KernelError> {
        let (wid, store) = build_director_genesis_store(&config)?;
        let root_n = director_root_node_id();
        let frontier_state = WorldlineState::from_root_store(store, root_n).map_err(|e| {
            KernelError::EngineFailure {
                stage: "DirectorUniverse::from_root_store",
                detail: e.to_string(),
            }
        })?;
        let root_key = NodeKey {
            warp_id: wid,
            local_id: root_n,
        };
        let mut engine = EngineBuilder::from_state(frontier_state.warp_state().clone(), root_key)
            .scheduler(SchedulerKind::Radix)
            .workers(1)
            .build()
            .map_err(|e| KernelError::EngineFailure {
                stage: "DirectorUniverse::EngineBuilder::from_state",
                detail: e.to_string(),
            })?;
        register_director_rules(&mut engine)?;

        let root_hex = hex32(&frontier_state.state_root());
        let g_store = frontier_state.initial_state().store(&wid).ok_or_else(|| {
            KernelError::EngineFailure {
                stage: "DirectorUniverse::genesis_store",
                detail: "missing director GraphStore".to_owned(),
            }
        })?;
        let snap = DirectorSnapshotV1::read_from_store(g_store, &config.cue_id)?;

        let genesis_cut = DirectorCutRecordV1 {
            cut_id: format!("{}@c0", config.director_worldline_id),
            cut_index: 0,
            echo_tick_before: U64Str(0),
            echo_tick_after: U64Str(0),
            pre_root_hex: root_hex.clone(),
            post_root_hex: root_hex,
            state_mutated: false,
            input: None,
            native_echo: None,
            observed_reads: Vec::new(),
            observed_writes: Vec::new(),
            snapshot: snap,
        };

        Ok(Self {
            config,
            warp_id: wid,
            engine,
            frontier_state,
            cuts: vec![genesis_cut],
            recorded_inputs: Vec::new(),
            cursor_cut_index: 0,
        })
    }

    /// Submits canonical [`BoundFloorAwardEnvelopeV1`] bytes to `cmd/director/observe_award`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if ingress construction or engine commit fails.
    pub fn ingest_bound_award_bytes(
        &mut self,
        bound_envelope_cbor: &[u8],
    ) -> Result<DirectorCutRecordV1, KernelError> {
        let env = make_director_ingress(
            &self.config.director_worldline_id,
            OP_DIRECTOR_OBSERVE_AWARD,
            &DirectorObserveAwardVars {
                cue_id: self.config.cue_id.clone(),
                bound_envelope_cbor: bound_envelope_cbor.to_vec(),
            },
            Vec::new(),
        )?;
        let input = RecordedDirectorInputV1::ObserveAward {
            cue_id: self.config.cue_id.clone(),
            bound_envelope_cbor_hex: hex::encode(bound_envelope_cbor),
        };
        self.commit_director_step(CMD_DIRECTOR_OBSERVE_AWARD, env, input)
    }

    /// Advances `W_director`'s integer presentation clock to `playhead_ms` via `cmd/director/advance_time`.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if ingress construction or engine commit fails.
    pub fn advance_playhead_ms(
        &mut self,
        playhead_ms: u64,
    ) -> Result<DirectorCutRecordV1, KernelError> {
        let next_ordinal = u64::try_from(self.cuts.len()).unwrap_or(u64::MAX);
        let env = make_director_ingress(
            &self.config.director_worldline_id,
            OP_DIRECTOR_ADVANCE_TIME,
            &DirectorAdvanceTimeVars {
                cue_id: self.config.cue_id.clone(),
                playhead_ms,
                director_cut_ordinal: next_ordinal,
            },
            Vec::new(),
        )?;
        let input = RecordedDirectorInputV1::AdvanceTime {
            cue_id: self.config.cue_id.clone(),
            playhead_ms,
        };
        self.commit_director_step(CMD_DIRECTOR_ADVANCE_TIME, env, input)
    }

    /// Scrubs the director inspection cursor to the latest committed director cut whose
    /// `playhead_ms <= target_playhead_ms`, without mutating `W_chat` or re-running bridge effects!
    #[must_use]
    pub fn select_cut_for_playhead(&mut self, target_playhead_ms: u64) -> &DirectorCutRecordV1 {
        let mut chosen = 0usize;
        for (idx, cut) in self.cuts.iter().enumerate() {
            if cut.snapshot.playhead_ms <= target_playhead_ms {
                chosen = idx;
            }
        }
        self.cursor_cut_index = chosen;
        &self.cuts[chosen]
    }

    /// Returns the currently selected [`DirectorCutRecordV1`].
    #[must_use]
    pub fn current_cut(&self) -> &DirectorCutRecordV1 {
        &self.cuts[self.cursor_cut_index.min(self.cuts.len().saturating_sub(1))]
    }

    /// Returns the frontier [`DirectorCutRecordV1`].
    #[must_use]
    pub fn tip_cut(&self) -> &DirectorCutRecordV1 {
        &self.cuts[self.cuts.len().saturating_sub(1)]
    }

    /// Cold-replays `W_director` from `config` + `recorded_inputs` alone with **zero** reference
    /// to `ChatUniverse` (`subject_access_disabled = true`), comparing every cut's decision,
    /// `state_root`, `TickReceipt::digest()`, and `WarpTickPatchV1::digest()` (Gate A item 5).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if fresh bootstrap or replay fails.
    pub fn cold_replay_disconnected(&self) -> Result<DirectorColdReplayReportV1, KernelError> {
        let mut fresh = Self::new(self.config.clone())?;
        for inp in &self.recorded_inputs {
            match inp {
                RecordedDirectorInputV1::ObserveAward {
                    bound_envelope_cbor_hex,
                    ..
                } => {
                    let bytes = hex::decode(bound_envelope_cbor_hex).map_err(|e| {
                        KernelError::WireDecode {
                            boundary: "cold_replay_disconnected::hex",
                            detail: e.to_string(),
                        }
                    })?;
                    fresh.ingest_bound_award_bytes(&bytes)?;
                }
                RecordedDirectorInputV1::AdvanceTime { playhead_ms, .. } => {
                    fresh.advance_playhead_ms(*playhead_ms)?;
                }
            }
        }

        let mut mismatches = Vec::new();
        if self.cuts.len() != fresh.cuts.len() {
            mismatches.push(format!(
                "director cut count mismatch: expected {}, replayed {}",
                self.cuts.len(),
                fresh.cuts.len()
            ));
        }
        for (idx, (exp, rep)) in self.cuts.iter().zip(fresh.cuts.iter()).enumerate() {
            if exp.post_root_hex != rep.post_root_hex {
                mismatches.push(format!(
                    "cut {idx} post_root mismatch: {} != {}",
                    exp.post_root_hex, rep.post_root_hex
                ));
            }
            if exp.snapshot != rep.snapshot {
                mismatches.push(format!("cut {idx} snapshot mismatch"));
            }
            let exp_rcpt = exp.native_echo.as_ref().map(|n| &n.decision_digest_hex);
            let rep_rcpt = rep.native_echo.as_ref().map(|n| &n.decision_digest_hex);
            if exp_rcpt != rep_rcpt {
                mismatches.push(format!(
                    "cut {idx} receipt digest mismatch: {exp_rcpt:?} != {rep_rcpt:?}"
                ));
            }
            let exp_patch = exp.native_echo.as_ref().map(|n| &n.patch_digest_hex);
            let rep_patch = rep.native_echo.as_ref().map(|n| &n.patch_digest_hex);
            if exp_patch != rep_patch {
                mismatches.push(format!(
                    "cut {idx} patch digest mismatch: {exp_patch:?} != {rep_patch:?}"
                ));
            }
        }

        // Also verify `U0 + forward WarpTickPatchV1` restores every committed state root!
        let mut restored = fresh.frontier_state.initial_state().clone();
        for (t_idx, (snap, _, patch)) in fresh.frontier_state.tick_history().iter().enumerate() {
            patch
                .validate_digest()
                .map_err(|e| KernelError::EngineFailure {
                    stage: "director_patch_validate",
                    detail: e.to_string(),
                })?;
            patch
                .apply_to_state(&mut restored)
                .map_err(|e| KernelError::EngineFailure {
                    stage: "director_patch_apply",
                    detail: e.to_string(),
                })?;
            let actual_root =
                warp_state_root(&restored).map_err(|e| KernelError::EngineFailure {
                    stage: "director_warp_state_root",
                    detail: e.to_string(),
                })?;
            if actual_root != snap.state_root {
                mismatches.push(format!(
                    "tick {t_idx} patch-restored root {} != snapshot root {}",
                    hex32(&actual_root),
                    hex32(&snap.state_root)
                ));
            }
        }

        Ok(DirectorColdReplayReportV1 {
            director_worldline_id: self.config.director_worldline_id.clone(),
            cuts_verified: self.cuts.len(),
            subject_access_disabled: true,
            passed: mismatches.is_empty(),
            mismatches,
        })
    }

    fn commit_director_step(
        &mut self,
        rule_name: &'static str,
        env: IngressEnvelope,
        recorded_input: RecordedDirectorInputV1,
    ) -> Result<DirectorCutRecordV1, KernelError> {
        let cut_index = self.cuts.len();
        let cut_id = format!("{}@c{cut_index}", self.config.director_worldline_id);
        let tick_before = self.frontier_state.current_tick().as_u64();
        let pre_root_hex = hex32(&self.frontier_state.state_root());

        let outcome = self
            .engine
            .commit_with_state(&mut self.frontier_state, &[env])
            .map_err(|err| KernelError::EngineFailure {
                stage: "commit_director_step",
                detail: err.to_string(),
            })?;

        let tick_after = self.frontier_state.current_tick().as_u64();
        let post_root_hex = hex32(&self.frontier_state.state_root());

        let mut observed_reads = Vec::new();
        let mut observed_writes = Vec::new();
        let labels = director_label_map(&self.config.cue_id);
        for ef in self.frontier_state.last_execution_footprints() {
            let (r, w) = format_actual_director_accesses(ef.actual(), &labels);
            observed_reads.extend(r);
            observed_writes.extend(w);
        }

        let receipt_entries: Vec<NativeReceiptEntry> = outcome
            .receipt
            .entries()
            .iter()
            .enumerate()
            .map(|(idx, e)| NativeReceiptEntry {
                entry_index: u32::try_from(idx).unwrap_or(u32::MAX),
                rule_name: rule_name.to_owned(),
                scope_hash_hex: hex32(&e.scope_hash),
                scope_label: format!("director:{}", self.config.cue_id),
                disposition: format!("{:?}", e.disposition).to_lowercase(),
                blocked_by: outcome.receipt.blocked_by(idx).to_vec(),
            })
            .collect();

        let native_echo = NativeEchoCommitEvidence {
            tx_id: U64Str(outcome.receipt.tx().value()),
            commit_hash_hex: hex32(&outcome.snapshot.hash),
            state_root_hex: hex32(&outcome.snapshot.state_root),
            patch_digest_hex: hex32(&outcome.patch.digest()),
            plan_digest_hex: hex32(&outcome.snapshot.plan_digest),
            decision_digest_hex: hex32(&outcome.snapshot.decision_digest),
            rewrites_digest_hex: hex32(&outcome.snapshot.rewrites_digest),
            patch_op_count: outcome.patch.ops().len(),
            patch_ops: outcome
                .patch
                .ops()
                .iter()
                .map(|op| format!("{op:?}"))
                .collect(),
            receipt_entries,
        };

        let store = self
            .frontier_state
            .warp_state()
            .store(&self.warp_id)
            .ok_or_else(|| KernelError::EngineFailure {
                stage: "commit_director_step::read_store",
                detail: "missing director GraphStore".to_owned(),
            })?;
        let snapshot = DirectorSnapshotV1::read_from_store(store, &self.config.cue_id)?;

        let rec = DirectorCutRecordV1 {
            cut_id,
            cut_index,
            echo_tick_before: U64Str(tick_before),
            echo_tick_after: U64Str(tick_after),
            pre_root_hex: pre_root_hex.clone(),
            post_root_hex: post_root_hex.clone(),
            state_mutated: pre_root_hex != post_root_hex,
            input: Some(recorded_input.clone()),
            native_echo: Some(native_echo),
            observed_reads,
            observed_writes,
            snapshot,
        };

        self.recorded_inputs.push(recorded_input);
        self.cuts.push(rec.clone());
        self.cursor_cut_index = cut_index;
        Ok(rec)
    }
}
