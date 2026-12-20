//! Multi-worldline history, `U0 + WarpTickPatchV1` cursor restoration, cold replay, and branch diffing (§7, §9).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use warp_core::{Engine, WarpId, WarpState, WorldlineState};

use crate::admission::{run_branch_activation_step, step_worldline_batch};
use crate::bootstrap::{IdAllocator, ParticipantSeed, bootstrap_room_engine};
use crate::error::KernelError;
use crate::evidence::{
    CandidateDisposition, EvidenceLedger, InputBatch, StepDecisionRecord,
};
use crate::ids::{U64Str, format_cut_id, hex32};
use crate::policy::FloorPolicy;

/// Recorded fork lineage event so cold replay reproduces branch allocations identically (§7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedForkSpec {
    /// Child worldline ID (`w1`, `w2`, …).
    pub child_worldline_id: String,
    /// Human-readable branch label.
    pub label: String,
    /// Parent worldline ID.
    pub parent_worldline_id: String,
    /// Parent cut index where forked.
    pub parent_cut_index: usize,
}

/// Snapshot of worldline metadata at one recorded cut (`0..=tip`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CutCheckpoint {
    /// Decision and Echo commit receipt for this cut.
    pub decision: StepDecisionRecord,
    /// Number of committed Echo ticks in `WorldlineState::tick_history()` at this cut.
    pub echo_tick_count: usize,
    /// Retained immutable evidence ledger snapshot at this cut (allows inspecting historical cuts & forking).
    pub ledger_at_cut: EvidenceLedger,
    /// Retained ID allocator state at this cut.
    pub ids_at_cut: IdAllocator,
}

/// One append-only worldline branch inside [`ChatUniverse`].
pub struct WorldlineBranch {
    /// Stable worldline identifier (`w0`, `w1`, …).
    pub worldline_id: String,
    /// Human-readable label.
    pub label: String,
    /// Parent fork specification (`None` for root `w0`).
    pub fork_origin: Option<RecordedForkSpec>,
    /// Live frontier `WorldlineState` owned by Echo.
    pub frontier_state: WorldlineState,
    /// Cut index where this branch's own `frontier_state.initial_state()` (`U0_branch`) starts (`0` for `w0`, `parent_cut_index` for forks).
    pub base_cut_index: usize,
    /// Recorded cuts (`0..=tip`), inheriting `0..=parent_cut_index` from parent on fork.
    pub cuts: Vec<CutCheckpoint>,
    /// Recorded external `InputBatch`es applied after genesis (or after branch activation on forks).
    pub own_batches: Vec<InputBatch>,
    /// Frontier work-ID allocator.
    pub ids: IdAllocator,
    /// Frontier immutable evidence ledger.
    pub ledger: EvidenceLedger,
}

/// Verification report produced by [`ChatUniverse::cold_replay_worldline`] (§7, Case 11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColdReplayReport {
    /// Target worldline verified.
    pub worldline_id: String,
    /// Total cuts verified (`0..=tip`).
    pub cuts_verified: usize,
    /// True iff every cut's room root, Echo tick, decisions, work IDs, and patch digests matched.
    pub passed: bool,
    /// Mismatch descriptions (empty when `passed == true`).
    pub mismatches: Vec<String>,
}

/// Side-by-side comparison of two worldlines aligned at their common ancestor cut (§7, §9).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldlineComparison {
    /// Left worldline ID.
    pub left_worldline_id: String,
    /// Right worldline ID.
    pub right_worldline_id: String,
    /// Highest shared cut index (`common_cut_index`).
    pub common_cut_index: usize,
    /// Cut ID at common ancestor.
    pub common_cut_id: String,
    /// Room `state_root` at common ancestor.
    pub common_root_hex: String,
    /// Branch activation cut ID if one side forked here (§7: highlighted separately from first changed input!).
    pub branch_activation_cut: Option<(String, String)>,
    /// First cut index + summary where conversational host input differed.
    pub first_changed_input: Option<(usize, String, String)>,
    /// First cut index + summary where admission/arbitration decision differed.
    pub first_changed_decision: Option<(usize, String, String)>,
    /// First cut index + roots where room `state_root` differed.
    pub first_changed_root: Option<(usize, String, String)>,
    /// Aligned suffix rows from `common_cut_index` onward.
    pub aligned_rows: Vec<AlignedCutRow>,
}

/// One aligned row in [`WorldlineComparison`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlignedCutRow {
    /// Cut index.
    pub cut_index: usize,
    /// Left cut summary (`None` if left branch ended earlier).
    pub left: Option<CutDigestSummary>,
    /// Right cut summary (`None` if right branch ended earlier).
    pub right: Option<CutDigestSummary>,
    /// True iff both cuts exist and have equal `post_root_hex`.
    pub equal_roots: bool,
}

/// Compact summary of one cut for history trees and side-by-side comparisons.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutDigestSummary {
    /// Cut ID (`w0@c4`).
    pub cut_id: String,
    /// Cut index.
    pub cut_index: usize,
    /// Batch ID.
    pub batch_id: String,
    /// Logical time in milliseconds.
    pub logical_time_ms: U64Str,
    /// Echo worldline tick after step.
    pub echo_tick_after: U64Str,
    /// True if branch activation step.
    pub is_branch_activation: bool,
    /// Milestone tag.
    pub milestone_tag: String,
    /// Summary line.
    pub summary: String,
    /// Room root after step.
    pub post_root_hex: String,
    /// Whether room root changed on this step.
    pub room_mutated: bool,
    /// Number of refused/displaced candidates at this step.
    pub refusal_count: usize,
}

/// Multi-worldline room coordinator backed by `warp_core::Engine`.
pub struct ChatUniverse {
    /// Room identifier.
    pub room_id: String,
    /// Room title.
    pub title: String,
    /// Participant seeds fixed at genesis.
    pub participant_seeds: Vec<ParticipantSeed>,
    /// Ordered participant handles.
    pub participant_ids: Vec<String>,
    /// Floor policy fixed at genesis.
    pub policy: FloorPolicy,
    /// Root `WarpId`.
    pub warp_id: WarpId,
    /// Shared `warp-core::Engine` holding registered `cmd/chat/*` rules.
    pub engine: Engine,
    /// Worldlines keyed by `worldline_id` (`w0`, `w1`, …).
    pub branches: BTreeMap<String, WorldlineBranch>,
    /// Ordered fork log for deterministic cold replay.
    pub fork_log: Vec<RecordedForkSpec>,
    /// Counter for auto-allocated fork names (`w1`, `w2`, …).
    pub next_fork_number: u64,
    /// Active UI/query cursor `(worldline_id, cut_index)`.
    pub cursor: (String, usize),
}

impl ChatUniverse {
    /// Creates a new [`ChatUniverse`] with root worldline `w0` at genesis (`cut 0`).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if engine bootstrap fails.
    pub fn new(
        room_id: &str,
        title: &str,
        participants: Vec<ParticipantSeed>,
        policy: FloorPolicy,
    ) -> Result<Self, KernelError> {
        let (warp_id, engine, state, ledger) =
            bootstrap_room_engine(room_id, title, &participants, &policy)?;
        let mut sorted = participants;
        sorted.sort_by_key(|p| p.seat);
        let participant_ids: Vec<String> =
            sorted.iter().map(|p| p.participant_id.clone()).collect();

        let genesis_root_hex = hex32(&state.state_root());
        let genesis_decision = StepDecisionRecord {
            cut_id: format_cut_id("w0", 0),
            cut_index: 0,
            parent_cut_id: None,
            worldline_id: "w0".to_owned(),
            batch_id: "genesis".to_owned(),
            policy_version: policy.policy_version.clone(),
            logical_time_ms: U64Str(0),
            echo_tick_before: U64Str(0),
            echo_tick_after: U64Str(0),
            is_branch_activation: false,
            pre_root_hex: genesis_root_hex.clone(),
            post_root_hex: genesis_root_hex,
            room_mutated: false,
            milestone_tag: "genesis".to_owned(),
            summary: format!("genesis room '{title}' ({} participants)", participant_ids.len()),
            candidate_outcomes: Vec::new(),
            observed_accesses: Vec::new(),
            pairwise_independence: Vec::new(),
            native_echo: None,
            issued_work: Vec::new(),
        };

        let ids = IdAllocator::default();
        let genesis_cut = CutCheckpoint {
            decision: genesis_decision,
            echo_tick_count: 0,
            ledger_at_cut: ledger.clone(),
            ids_at_cut: ids.clone(),
        };

        let branch = WorldlineBranch {
            worldline_id: "w0".to_owned(),
            label: "Main Worldline (w0)".to_owned(),
            fork_origin: None,
            frontier_state: state,
            base_cut_index: 0,
            cuts: vec![genesis_cut],
            own_batches: Vec::new(),
            ids,
            ledger,
        };

        let mut branches = BTreeMap::new();
        branches.insert("w0".to_owned(), branch);

        Ok(Self {
            room_id: room_id.to_owned(),
            title: title.to_owned(),
            participant_seeds: sorted,
            participant_ids,
            policy,
            warp_id,
            engine,
            branches,
            fork_log: Vec::new(),
            next_fork_number: 0,
            cursor: ("w0".to_owned(), 0),
        })
    }

    /// Steps a recorded [`InputBatch`] on `batch.worldline_id`.
    ///
    /// If the active cursor is currently positioned at a historical cut `< tip` on `batch.worldline_id`
    /// AND `auto_fork_if_historical` is `true`, automatically forks a child worldline first (§7)!
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] on unknown worldline, backward timestamp, or engine failure.
    pub fn step_batch(
        &mut self,
        mut batch: InputBatch,
        auto_fork_if_historical: bool,
    ) -> Result<StepDecisionRecord, KernelError> {
        let target_tip = self
            .branches
            .get(&batch.worldline_id)
            .ok_or_else(|| KernelError::UnknownWorldline {
                worldline_id: batch.worldline_id.clone(),
            })?
            .cuts
            .len()
            .saturating_sub(1);

        if auto_fork_if_historical
            && self.cursor.0 == batch.worldline_id
            && self.cursor.1 < target_tip
        {
            let child_wl = self.fork_from_cut(
                &batch.worldline_id,
                self.cursor.1,
                None,
                Some(format!("Fork from {}@c{}", batch.worldline_id, self.cursor.1)),
            )?;
            // Rewrite human submission worldlines or target worldline to the newly forked branch.
            batch.worldline_id.clone_from(&child_wl);
        }

        let branch = self
            .branches
            .get_mut(&batch.worldline_id)
            .ok_or_else(|| KernelError::UnknownWorldline {
                worldline_id: batch.worldline_id.clone(),
            })?;

        let prev_cut = branch
            .cuts
            .last()
            .ok_or_else(|| KernelError::EngineFailure {
                stage: "step_batch",
                detail: "branch missing genesis cut".to_owned(),
            })?;
        let next_cut_index = branch.cuts.len();
        let parent_cut_id = prev_cut.decision.cut_id.clone();
        let last_time_ms = prev_cut.decision.logical_time_ms.0;

        let decision = step_worldline_batch(
            self.warp_id,
            &mut self.engine,
            &mut branch.frontier_state,
            &batch.worldline_id,
            next_cut_index,
            &parent_cut_id,
            last_time_ms,
            &self.participant_ids,
            &batch,
            &self.policy,
            &mut branch.ids,
            &mut branch.ledger,
        )?;

        let echo_tick_count = branch.frontier_state.tick_history().len();
        branch.own_batches.push(batch.clone());
        branch.cuts.push(CutCheckpoint {
            decision: decision.clone(),
            echo_tick_count,
            ledger_at_cut: branch.ledger.clone(),
            ids_at_cut: branch.ids.clone(),
        });
        self.cursor = (batch.worldline_id, next_cut_index);
        Ok(decision)
    }

    /// Reconstructs the exact `WarpState` at `(worldline_id, cut_index)` from snapshot `U0_branch`
    /// plus forward `WarpTickPatchV1` deltas (§7: *"Restore from a snapshot plus forward deltas when needed"*).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if `worldline_id` or `cut_index` is unknown or patch application fails.
    pub fn restore_warp_state_at_cut(
        &self,
        worldline_id: &str,
        cut_index: usize,
    ) -> Result<(WarpState, CutCheckpoint), KernelError> {
        let branch = self
            .branches
            .get(worldline_id)
            .ok_or_else(|| KernelError::UnknownWorldline {
                worldline_id: worldline_id.to_owned(),
            })?;
        let checkpoint = branch
            .cuts
            .get(cut_index)
            .ok_or_else(|| KernelError::UnknownCut {
                worldline_id: worldline_id.to_owned(),
                cut_index,
                available_cuts: branch.cuts.len(),
            })?
            .clone();

        if cut_index < branch.base_cut_index
            && let Some(origin) = &branch.fork_origin
        {
            return self.restore_warp_state_at_cut(&origin.parent_worldline_id, cut_index);
        }

        let mut restored = branch.frontier_state.initial_state().clone();
        let history = branch.frontier_state.tick_history();
        let target_ticks = checkpoint.echo_tick_count;
        let slice = history.get(..target_ticks).ok_or_else(|| KernelError::EngineFailure {
            stage: "restore_warp_state_at_cut",
            detail: format!(
                "requested {target_ticks} echo ticks, history has {}",
                history.len()
            ),
        })?;
        for (_, _, patch) in slice {
            patch
                .validate_digest()
                .map_err(|err| KernelError::EngineFailure {
                    stage: "WarpTickPatchV1::validate_digest",
                    detail: err.to_string(),
                })?;
            patch
                .apply_to_state(&mut restored)
                .map_err(|err| KernelError::EngineFailure {
                    stage: "WarpTickPatchV1::apply_to_state",
                    detail: err.to_string(),
                })?;
        }

        let verify_wl =
            WorldlineState::try_from(restored.clone()).map_err(|err| KernelError::EngineFailure {
                stage: "verify_restored_state_root",
                detail: err.to_string(),
            })?;
        let actual_root = hex32(&verify_wl.state_root());
        if actual_root != checkpoint.decision.post_root_hex {
            return Err(KernelError::EngineFailure {
                stage: "verify_restored_state_root",
                detail: format!(
                    "restored root {actual_root} != recorded cut root {}",
                    checkpoint.decision.post_root_hex
                ),
            });
        }

        Ok((restored, checkpoint))
    }

    /// Moves the active navigation cursor to `(worldline_id, cut_index)`, verifying forward-delta restoration.
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if the target coordinate does not exist or restoration fails.
    pub fn seek_cut(&mut self, worldline_id: &str, cut_index: usize) -> Result<(), KernelError> {
        let _ = self.restore_warp_state_at_cut(worldline_id, cut_index)?;
        self.cursor = (worldline_id.to_owned(), cut_index);
        Ok(())
    }

    /// Resets the cursor to `(w0, 0)` without deleting any branches (§9).
    pub fn reset_cursor_to_genesis(&mut self) {
        self.cursor = ("w0".to_owned(), 0);
    }

    /// Forks a new child worldline at `(parent_worldline_id, parent_cut_index)` and runs the
    /// explicit §7 Branch Activation step at `parent_cut.logical_time_ms` before admitting child input.
    ///
    /// Preserves the parent worldline byte-for-byte intact!
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if parent coordinate is invalid or activation fails.
    pub fn fork_from_cut(
        &mut self,
        parent_worldline_id: &str,
        parent_cut_index: usize,
        requested_child_id: Option<String>,
        label: Option<String>,
    ) -> Result<String, KernelError> {
        let (restored_warp, parent_checkpoint) =
            self.restore_warp_state_at_cut(parent_worldline_id, parent_cut_index)?;

        let parent_prefix_cuts = {
            let parent_branch = self.branches.get(parent_worldline_id).ok_or_else(|| {
                KernelError::UnknownWorldline {
                    worldline_id: parent_worldline_id.to_owned(),
                }
            })?;
            let mut prefix: Vec<CutCheckpoint> = parent_branch
                .cuts
                .get(..=parent_cut_index)
                .ok_or_else(|| KernelError::UnknownCut {
                    worldline_id: parent_worldline_id.to_owned(),
                    cut_index: parent_cut_index,
                    available_cuts: parent_branch.cuts.len(),
                })?
                .to_vec();
            // On the child's own WorldlineState, `U0_branch` is the state at `parent_cut_index` (`echo_tick_count = 0`).
            if let Some(last) = prefix.last_mut() {
                last.echo_tick_count = 0;
            }
            prefix
        };

        let child_id = match requested_child_id {
            Some(custom) if !self.branches.contains_key(&custom) => custom,
            _ => {
                loop {
                    self.next_fork_number = self.next_fork_number.saturating_add(1);
                    let candidate = format!("w{}", self.next_fork_number);
                    if !self.branches.contains_key(&candidate) {
                        break candidate;
                    }
                }
            }
        };
        let branch_label = label.unwrap_or_else(|| {
            format!("Fork {child_id} (from {parent_worldline_id}@c{parent_cut_index})")
        });

        let mut child_state =
            WorldlineState::try_from(restored_warp).map_err(|err| KernelError::EngineFailure {
                stage: "fork_WorldlineState_try_from",
                detail: err.to_string(),
            })?;
        let mut child_ledger = parent_checkpoint.ledger_at_cut;
        let mut child_ids = IdAllocator::default();

        let activation_cut_index = parent_cut_index.saturating_add(1);
        let parent_cut_id = parent_checkpoint.decision.cut_id;
        let parent_time_ms = parent_checkpoint.decision.logical_time_ms.0;

        let activation_decision = run_branch_activation_step(
            self.warp_id,
            &mut self.engine,
            &mut child_state,
            &child_id,
            activation_cut_index,
            &parent_cut_id,
            parent_time_ms,
            &self.participant_ids,
            &self.policy,
            &mut child_ids,
            &mut child_ledger,
        )?;

        let echo_tick_count = child_state.tick_history().len();
        let mut child_cuts = parent_prefix_cuts;
        child_cuts.push(CutCheckpoint {
            decision: activation_decision,
            echo_tick_count,
            ledger_at_cut: child_ledger.clone(),
            ids_at_cut: child_ids.clone(),
        });

        let fork_spec = RecordedForkSpec {
            child_worldline_id: child_id.clone(),
            label: branch_label.clone(),
            parent_worldline_id: parent_worldline_id.to_owned(),
            parent_cut_index,
        };
        self.fork_log.push(fork_spec.clone());
        self.branches.insert(
            child_id.clone(),
            WorldlineBranch {
                worldline_id: child_id.clone(),
                label: branch_label,
                fork_origin: Some(fork_spec),
                frontier_state: child_state,
                base_cut_index: parent_cut_index,
                cuts: child_cuts,
                own_batches: Vec::new(),
                ids: child_ids,
                ledger: child_ledger,
            },
        );
        self.cursor = (child_id.clone(), activation_cut_index);
        Ok(child_id)
    }

    /// Independently cold-replays `worldline_id` (and any ancestor fork chain) from genesis,
    /// policy, and recorded inputs alone, with snapshots and cached decisions disabled (§7, Case 11).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError`] if `worldline_id` is unknown or cold execution encounters an engine error.
    pub fn cold_replay_worldline(&self, worldline_id: &str) -> Result<ColdReplayReport, KernelError> {
        if !self.branches.contains_key(worldline_id) {
            return Err(KernelError::UnknownWorldline {
                worldline_id: worldline_id.to_owned(),
            });
        }

        // Collect ancestor chain from `w0` down to `worldline_id`.
        let mut lineage = Vec::new();
        let mut cur = worldline_id.to_owned();
        while let Some(b) = self.branches.get(&cur) {
            lineage.push(b.worldline_id.clone());
            if let Some(origin) = &b.fork_origin {
                cur.clone_from(&origin.parent_worldline_id);
            } else {
                break;
            }
        }
        lineage.reverse();

        let mut fresh = Self::new(
            &self.room_id,
            &self.title,
            self.participant_seeds.clone(),
            self.policy.clone(),
        )?;

        for wl_id in &lineage {
            let orig_branch = self
                .branches
                .get(wl_id)
                .ok_or_else(|| KernelError::UnknownWorldline {
                    worldline_id: wl_id.clone(),
                })?;
            if let Some(fork) = &orig_branch.fork_origin {
                fresh.fork_from_cut(
                    &fork.parent_worldline_id,
                    fork.parent_cut_index,
                    Some(fork.child_worldline_id.clone()),
                    Some(fork.label.clone()),
                )?;
            }
            for batch in &orig_branch.own_batches {
                fresh.step_batch(batch.clone(), false)?;
            }
        }

        let expected = &self.branches[worldline_id];
        let replayed = &fresh.branches[worldline_id];
        let mut mismatches = Vec::new();

        if expected.cuts.len() != replayed.cuts.len() {
            mismatches.push(format!(
                "cut count mismatch: expected {}, replayed {}",
                expected.cuts.len(),
                replayed.cuts.len()
            ));
        }

        for (idx, (exp_c, rep_c)) in expected.cuts.iter().zip(replayed.cuts.iter()).enumerate() {
            let ed = &exp_c.decision;
            let rd = &rep_c.decision;
            if ed.post_root_hex != rd.post_root_hex {
                mismatches.push(format!(
                    "cut {idx} post_root mismatch: {} != {}",
                    ed.post_root_hex, rd.post_root_hex
                ));
            }
            if ed.echo_tick_after != rd.echo_tick_after {
                mismatches.push(format!(
                    "cut {idx} echo_tick mismatch: {} != {}",
                    ed.echo_tick_after, rd.echo_tick_after
                ));
            }
            if ed.candidate_outcomes != rd.candidate_outcomes {
                mismatches.push(format!("cut {idx} candidate_outcomes mismatch"));
            }
            if ed.issued_work != rd.issued_work {
                mismatches.push(format!("cut {idx} issued_work mismatch"));
            }
            let exp_patch = ed.native_echo.as_ref().map(|n| &n.patch_digest_hex);
            let rep_patch = rd.native_echo.as_ref().map(|n| &n.patch_digest_hex);
            if exp_patch != rep_patch {
                mismatches.push(format!(
                    "cut {idx} patch_digest mismatch: {exp_patch:?} != {rep_patch:?}"
                ));
            }
        }

        // Also verify every cut on the replayed worldline restores cleanly via U0 + forward deltas!
        for idx in 0..replayed.cuts.len() {
            if let Err(err) = fresh.restore_warp_state_at_cut(worldline_id, idx) {
                mismatches.push(format!("cut {idx} forward-delta restore failed: {err}"));
            }
        }

        Ok(ColdReplayReport {
            worldline_id: worldline_id.to_owned(),
            cuts_verified: expected.cuts.len(),
            passed: mismatches.is_empty(),
            mismatches,
        })
    }

    /// Compares two worldlines side by side, aligning at their common ancestor cut and reporting
    /// branch activation, first changed input, first changed decision, and first changed root separately (§7, §9).
    ///
    /// # Errors
    ///
    /// Returns [`KernelError::UnknownWorldline`] if either branch does not exist.
    pub fn compare_worldlines(
        &self,
        left_id: &str,
        right_id: &str,
    ) -> Result<WorldlineComparison, KernelError> {
        let left = self
            .branches
            .get(left_id)
            .ok_or_else(|| KernelError::UnknownWorldline {
                worldline_id: left_id.to_owned(),
            })?;
        let right = self
            .branches
            .get(right_id)
            .ok_or_else(|| KernelError::UnknownWorldline {
                worldline_id: right_id.to_owned(),
            })?;

        let min_len = left.cuts.len().min(right.cuts.len());
        let mut common_cut_index = 0;
        for idx in 0..min_len {
            if left.cuts[idx].decision.cut_id == right.cuts[idx].decision.cut_id {
                common_cut_index = idx;
            } else {
                break;
            }
        }

        let common_decision = &left.cuts[common_cut_index].decision;
        let max_len = left.cuts.len().max(right.cuts.len());

        let mut branch_activation_cut = None;
        let mut first_changed_input = None;
        let mut first_changed_decision = None;
        let mut first_changed_root = None;
        let mut aligned_rows = Vec::new();

        for idx in common_cut_index..max_len {
            let l_opt = left.cuts.get(idx).map(|c| summarize_cut(&c.decision));
            let r_opt = right.cuts.get(idx).map(|c| summarize_cut(&c.decision));
            let equal_roots = match (&l_opt, &r_opt) {
                (Some(l), Some(r)) => l.post_root_hex == r.post_root_hex,
                _ => false,
            };

            if idx > common_cut_index {
                if branch_activation_cut.is_none() {
                    if let Some(l) = &l_opt
                        && l.is_branch_activation
                    {
                        branch_activation_cut = Some((l.cut_id.clone(), l.summary.clone()));
                    } else if let Some(r) = &r_opt
                        && r.is_branch_activation
                    {
                        branch_activation_cut = Some((r.cut_id.clone(), r.summary.clone()));
                    }
                }

                let l_is_act = l_opt.as_ref().is_some_and(|c| c.is_branch_activation);
                let r_is_act = r_opt.as_ref().is_some_and(|c| c.is_branch_activation);
                if first_changed_input.is_none() && !(l_is_act || r_is_act) {
                    let lb = l_opt
                        .as_ref()
                        .map_or_else(|| "<none>".to_owned(), |c| format!("{} ({})", c.batch_id, c.summary));
                    let rb = r_opt
                        .as_ref()
                        .map_or_else(|| "<none>".to_owned(), |c| format!("{} ({})", c.batch_id, c.summary));
                    if lb != rb {
                        first_changed_input = Some((idx, lb, rb));
                    }
                }

                if first_changed_decision.is_none() {
                    let ld = left.cuts.get(idx).map(|c| &c.decision.candidate_outcomes);
                    let rd = right.cuts.get(idx).map(|c| &c.decision.candidate_outcomes);
                    if ld != rd {
                        let ls = l_opt
                            .as_ref()
                            .map_or_else(|| "<none>".to_owned(), |c| c.summary.clone());
                        let rs = r_opt
                            .as_ref()
                            .map_or_else(|| "<none>".to_owned(), |c| c.summary.clone());
                        first_changed_decision = Some((idx, ls, rs));
                    }
                }

                if first_changed_root.is_none() && !equal_roots {
                    let lr = l_opt
                        .as_ref()
                        .map_or_else(|| "<none>".to_owned(), |c| c.post_root_hex.clone());
                    let rr = r_opt
                        .as_ref()
                        .map_or_else(|| "<none>".to_owned(), |c| c.post_root_hex.clone());
                    first_changed_root = Some((idx, lr, rr));
                }
            }

            aligned_rows.push(AlignedCutRow {
                cut_index: idx,
                left: l_opt,
                right: r_opt,
                equal_roots,
            });
        }

        Ok(WorldlineComparison {
            left_worldline_id: left_id.to_owned(),
            right_worldline_id: right_id.to_owned(),
            common_cut_index,
            common_cut_id: common_decision.cut_id.clone(),
            common_root_hex: common_decision.post_root_hex.clone(),
            branch_activation_cut,
            first_changed_input,
            first_changed_decision,
            first_changed_root,
            aligned_rows,
        })
    }
}

/// Summarizes a [`StepDecisionRecord`] for navigation rails and branch comparisons.
#[must_use]
pub fn summarize_cut(d: &StepDecisionRecord) -> CutDigestSummary {
    let refusal_count = d
        .candidate_outcomes
        .iter()
        .filter(|o| !matches!(o.disposition, CandidateDisposition::Accepted { .. }))
        .count();
    CutDigestSummary {
        cut_id: d.cut_id.clone(),
        cut_index: d.cut_index,
        batch_id: d.batch_id.clone(),
        logical_time_ms: d.logical_time_ms,
        echo_tick_after: d.echo_tick_after,
        is_branch_activation: d.is_branch_activation,
        milestone_tag: d.milestone_tag.clone(),
        summary: d.summary.clone(),
        post_root_hex: d.post_root_hex.clone(),
        room_mutated: d.room_mutated,
        refusal_count,
    }
}
