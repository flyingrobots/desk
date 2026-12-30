//! Canonical test fixtures: minimal 1-human/1-agent race, full Wallet Walkthrough, and branch-bound replies.

use serde::{Deserialize, Serialize};

use crate::bootstrap::{default_room_participants, minimal_race_participants};
use crate::error::KernelError;
use crate::evidence::{
    InputBatch, IssuedWorkRequest, StepDecisionRecord, SubmissionEnvelope, SubmissionPayload,
    SubmittedBidValue,
};
use crate::history::ChatUniverse;
use crate::ids::U64Str;
use crate::policy::FloorPolicy;

/// Summary of the three Stage 2 minimal interruption race runs (§8.2).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MinimalRaceSuiteReport {
    /// Run A: Codex finishes before James posts.
    pub completion_first: Vec<StepDecisionRecord>,
    /// Run B: James interrupts first; Codex's stale completion arrives one batch later (`pre_root == post_root`).
    pub human_first: Vec<StepDecisionRecord>,
    /// Run C1: James and Codex arrive in the same batch (`[human, bot]` array order).
    pub same_batch_human_first_array: Vec<StepDecisionRecord>,
    /// Run C2: James and Codex arrive in the same batch (`[bot, human]` array order).
    pub same_batch_bot_first_array: Vec<StepDecisionRecord>,
}

/// Builds a clean empty 4-participant room at genesis (`w0@c0`).
///
/// # Errors
///
/// Returns [`KernelError`] if bootstrap fails.
pub fn build_empty_universe() -> Result<ChatUniverse, KernelError> {
    ChatUniverse::new(
        "synth-lab-123",
        "Synth Lab Group Chat",
        default_room_participants(),
        FloorPolicy::default(),
    )
}

/// Builds the Stage 2 minimal 1-human (`James`) + 1-agent (`Codex`) room and steps it up to `Generating`.
///
/// Returns `(universe, active_invocation_id, active_lease_id, gen_obs_id, current_epoch)`.
///
/// # Errors
///
/// Returns [`KernelError`] if stepping fails.
pub fn build_minimal_generating_setup()
-> Result<(ChatUniverse, String, String, String, u64), KernelError> {
    let mut u = ChatUniverse::new(
        "minimal-race",
        "Minimal Interruption Race",
        minimal_race_participants(),
        FloorPolicy::default(),
    )?;

    // Batch 1 (t=100ms): James addresses @codex directly -> 300ms request debounce.
    u.step_batch(
        InputBatch {
            batch_id: "min-b1-ask".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-min-1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "@codex where did I leave my wallet?".to_owned(),
                },
            }],
        },
        false,
    )?;

    // Batch 2 (t=400ms): Debounce due -> grants direct lease with 1,000ms jitter (typing due at 1,400ms).
    u.step_batch(
        InputBatch {
            batch_id: "min-b2-debounce-wake".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(400),
            lease_jitter_ms: Some(U64Str(1_000)),
            submissions: Vec::new(),
        },
        false,
    )?;

    // Batch 3 (t=1400ms): Typing deadline due -> issues GenerationInvocation (deadline 11,400ms).
    let gen_step = u.step_batch(
        InputBatch {
            batch_id: "min-b3-typing-wake".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_400),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;

    let (inv_id, lease_id, obs_id, epoch) = extract_issued_invocation(&gen_step)?;
    Ok((u, inv_id, lease_id, obs_id, epoch))
}

/// Executes all four Stage 2 minimal headless race variants (`completion_first`, `human_first`,
/// and `same_batch` in both array orders, §8.2).
///
/// # Errors
///
/// Returns [`KernelError`] if any variant fails to execute.
pub fn run_minimal_race_suite() -> Result<MinimalRaceSuiteReport, KernelError> {
    // 1. Completion first
    let completion_first = {
        let (mut u, inv_id, lease_id, obs_id, epoch) = build_minimal_generating_setup()?;
        u.step_batch(
            InputBatch {
                batch_id: "min-comp-first-1".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(2_000),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-codex-reply".to_owned(),
                    ingress_ordinal: U64Str(10),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: "w0".to_owned(),
                        invocation_id: inv_id,
                        lease_id,
                        expected_epoch: U64Str(epoch),
                        generation_observation_id: obs_id,
                        actor_id: "codex".to_owned(),
                        text: "[Fixture] Check near the modular synth bench.".to_owned(),
                        fixture_label: "fixture:minimal-race:codex-v1".to_owned(),
                    },
                }],
            },
            false,
        )?;
        u.step_batch(
            InputBatch {
                batch_id: "min-comp-first-2".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(2_200),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-james-followup".to_owned(),
                    ingress_ordinal: U64Str(11),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: "Wait, never mind—checking the door log.".to_owned(),
                    },
                }],
            },
            false,
        )?;
        u.branches["w0"]
            .cuts
            .iter()
            .map(|c| c.decision.clone())
            .collect()
    };

    // 2. Human interruption first, stale reply one batch later
    let human_first = {
        let (mut u, inv_id, lease_id, obs_id, epoch) = build_minimal_generating_setup()?;
        u.step_batch(
            InputBatch {
                batch_id: "min-human-first-1".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(2_000),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-james-interrupt".to_owned(),
                    ingress_ordinal: U64Str(10),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: "Hold on, checking the hallway first.".to_owned(),
                    },
                }],
            },
            false,
        )?;
        // Stale-only batch before the new debounce deadline (2000 + 300 = 2300ms): at t=2100ms no timer is due!
        u.step_batch(
            InputBatch {
                batch_id: "min-human-first-2-stale".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(2_100),
                lease_jitter_ms: None,
                submissions: vec![SubmissionEnvelope {
                    submission_id: "sub-codex-stale".to_owned(),
                    ingress_ordinal: U64Str(11),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: "w0".to_owned(),
                        invocation_id: inv_id,
                        lease_id,
                        expected_epoch: U64Str(epoch),
                        generation_observation_id: obs_id,
                        actor_id: "codex".to_owned(),
                        text: "[Fixture] Check near the modular synth bench.".to_owned(),
                        fixture_label: "fixture:minimal-race:codex-v1".to_owned(),
                    },
                }],
            },
            false,
        )?;
        u.branches["w0"]
            .cuts
            .iter()
            .map(|c| c.decision.clone())
            .collect()
    };

    // 3a & 3b. Same batch in both array orders
    let run_same_batch =
        |human_first_in_array: bool| -> Result<Vec<StepDecisionRecord>, KernelError> {
            let (mut u, inv_id, lease_id, obs_id, epoch) = build_minimal_generating_setup()?;
            let human_env = SubmissionEnvelope {
                submission_id: "sub-james-race".to_owned(),
                ingress_ordinal: U64Str(20),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "Hold on, checking the hallway first.".to_owned(),
                },
            };
            let bot_env = SubmissionEnvelope {
                submission_id: "sub-codex-race".to_owned(),
                ingress_ordinal: U64Str(10),
                payload: SubmissionPayload::GenerationCompletion {
                    worldline_id: "w0".to_owned(),
                    invocation_id: inv_id,
                    lease_id,
                    expected_epoch: U64Str(epoch),
                    generation_observation_id: obs_id,
                    actor_id: "codex".to_owned(),
                    text: "[Fixture] Check near the modular synth bench.".to_owned(),
                    fixture_label: "fixture:minimal-race:codex-v1".to_owned(),
                },
            };
            let submissions = if human_first_in_array {
                vec![human_env, bot_env]
            } else {
                vec![bot_env, human_env]
            };
            u.step_batch(
                InputBatch {
                    batch_id: "min-same-batch".to_owned(),
                    worldline_id: "w0".to_owned(),
                    logical_time_ms: U64Str(2_000),
                    lease_jitter_ms: None,
                    submissions,
                },
                false,
            )?;
            Ok(u.branches["w0"]
                .cuts
                .iter()
                .map(|c| c.decision.clone())
                .collect())
        };

    Ok(MinimalRaceSuiteReport {
        completion_first,
        human_first,
        same_batch_human_first_array: run_same_batch(true)?,
        same_batch_bot_first_array: run_same_batch(false)?,
    })
}

/// Builds the complete §9 `"Wallet Walkthrough"` universe with:
/// - `w0`: Interrupted walkthrough (Codex refused as `StaleEpoch` after James `@local` interrupt, followed by 3-bot ceiling termination)
/// - `w1`: Forked from the saved Codex-generating cut — uninterrupted Codex completion path
/// - `w2`: Forked from the saved Codex-generating cut — simultaneous-arrival (`SameBatch`) race variant
///
/// Positions initial cursor at the refused Codex reply cut on `w0` (or `c0` when reset) so the
/// north-star **"Click the reply that never appeared"** demo is immediately inspectable and rewindable!
///
/// # Errors
///
/// Returns [`KernelError`] if any walkthrough batch fails validation or execution.
#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 deterministic scenario builder tracked in baseline decomposition issue"
)]
pub fn build_wallet_walkthrough_universe() -> Result<ChatUniverse, KernelError> {
    let mut u = build_empty_universe()?;

    // --- Act 1: James greets the room. Agy wins 85 vs Codex 65 vs Local PASS ---
    u.step_batch(
        InputBatch {
            batch_id: "w0-b01-greet".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-w0-m1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "Hey, what's up?".to_owned(),
                },
            }],
        },
        false,
    )?;

    let r1_open = u.step_batch(
        InputBatch {
            batch_id: "w0-b02-debounce1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_600),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_three_bids(
        &mut u,
        "w0",
        "w0-b03-bids1",
        1_850,
        &r1_open,
        SubmittedBidValue::Score { score_tenths: 85 },
        SubmittedBidValue::Score { score_tenths: 65 },
        SubmittedBidValue::Pass,
    )?;
    u.step_batch(
        InputBatch {
            batch_id: "w0-b04-resolve1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_850),
            lease_jitter_ms: Some(U64Str(950)),
            submissions: Vec::new(),
        },
        false,
    )?;
    let r1_gen = u.step_batch(
        InputBatch {
            batch_id: "w0-b05-typing1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(2_800),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_bot_reply(
        &mut u,
        "w0",
        "w0-b06-reply1",
        3_200,
        "sub-w0-m2",
        "agy",
        "[Fixture] Not much, how are you?",
        "fixture:wallet:agy-greeting",
        &r1_gen,
    )?;

    // --- Act 2: James posts two wallet messages within one 1500ms debounce window ---
    u.step_batch(
        InputBatch {
            batch_id: "w0-b07-wallet1".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(3_400),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-w0-m3".to_owned(),
                ingress_ordinal: U64Str(7),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "Pretty good. Just lost my wallet.".to_owned(),
                },
            }],
        },
        false,
    )?;
    u.step_batch(
        InputBatch {
            batch_id: "w0-b08-wallet2".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(4_000),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-w0-m4".to_owned(),
                ingress_ordinal: U64Str(8),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "Think I left it near the modular rack.".to_owned(),
                },
            }],
        },
        false,
    )?;

    // Agy wins 92 vs Codex 78 vs Local 72 (last two posts are both human, so zero recency penalty!)
    let r2_open = u.step_batch(
        InputBatch {
            batch_id: "w0-b09-debounce2".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(5_500),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_three_bids(
        &mut u,
        "w0",
        "w0-b10-bids2",
        5_750,
        &r2_open,
        SubmittedBidValue::Score { score_tenths: 92 },
        SubmittedBidValue::Score { score_tenths: 78 },
        SubmittedBidValue::Score { score_tenths: 72 },
    )?;
    u.step_batch(
        InputBatch {
            batch_id: "w0-b11-resolve2".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(5_750),
            lease_jitter_ms: Some(U64Str(1_050)),
            submissions: Vec::new(),
        },
        false,
    )?;
    let r2_gen = u.step_batch(
        InputBatch {
            batch_id: "w0-b12-typing2".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(6_800),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_bot_reply(
        &mut u,
        "w0",
        "w0-b13-reply2",
        7_300,
        "sub-w0-m5",
        "agy",
        "[Fixture] Did you check your AirTag?",
        "fixture:wallet:agy-airtag",
        &r2_gen,
    )?;

    // --- Act 3: Follow-up bot round (threshold 85): Agy's 95 -> 75, Codex's 88 clears 85 ---
    let r3_open = u.step_batch(
        InputBatch {
            batch_id: "w0-b14-debounce3".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(7_700),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_three_bids(
        &mut u,
        "w0",
        "w0-b15-bids3",
        7_950,
        &r3_open,
        SubmittedBidValue::Score { score_tenths: 95 },
        SubmittedBidValue::Score { score_tenths: 88 },
        SubmittedBidValue::Pass,
    )?;
    u.step_batch(
        InputBatch {
            batch_id: "w0-b16-resolve3".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(7_950),
            lease_jitter_ms: Some(U64Str(1_050)),
            submissions: Vec::new(),
        },
        false,
    )?;
    let codex_gen_step = u.step_batch(
        InputBatch {
            batch_id: "w0-b17-codex-generating".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(9_000),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;

    // SAVE THE CUT where Codex is actively generating!
    let saved_generation_cut = codex_gen_step.cut_index;
    let (codex_inv_id, codex_lease_id, codex_obs_id, codex_epoch) =
        extract_issued_invocation(&codex_gen_step)?;

    // --- Act 4: James interrupts addressing @local; Codex's old completion arrives one batch later and is REFUSED! ---
    u.step_batch(
        InputBatch {
            batch_id: "w0-b18-james-interrupts".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(9_400),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-w0-m6-interrupt".to_owned(),
                ingress_ordinal: U64Str(18),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "@local check the lab door access log.".to_owned(),
                },
            }],
        },
        false,
    )?;

    // Stale completion batch at t=9,550ms (before 9,700ms debounce wake -> pure refusal step: pre_root == post_root!)
    let refused_codex_step = u.step_batch(
        InputBatch {
            batch_id: "w0-b19-codex-late-refused".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(9_550),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-w0-codex-stale-reply".to_owned(),
                ingress_ordinal: U64Str(19),
                payload: SubmissionPayload::GenerationCompletion {
                    worldline_id: "w0".to_owned(),
                    invocation_id: codex_inv_id,
                    lease_id: codex_lease_id,
                    expected_epoch: U64Str(codex_epoch),
                    generation_observation_id: codex_obs_id,
                    actor_id: "codex".to_owned(),
                    text: "[Fixture] I can check the synth rack camera feed and bench power log if AirTag doesn't ping.".to_owned(),
                    fixture_label: "fixture:wallet:codex-unheard-reply".to_owned(),
                },
            }],
        },
        false,
    )?;
    let refused_cut_index = refused_codex_step.cut_index;

    // Local answers from a synthetic badge-log fixture (bot #1)
    u.step_batch(
        InputBatch {
            batch_id: "w0-b20-direct-grant-local".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(9_700),
            lease_jitter_ms: Some(U64Str(900)),
            submissions: Vec::new(),
        },
        false,
    )?;
    let local_gen = u.step_batch(
        InputBatch {
            batch_id: "w0-b21-local-generating".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(10_600),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_bot_reply(
        &mut u,
        "w0",
        "w0-b22-local-badge-reply",
        11_100,
        "sub-w0-m7",
        "local",
        "[Fixture · Synthetic Badge Log] Door reader B-12 logged your badge exiting Synth Lab B at 18:42 with no re-entry.",
        "fixture:wallet:local-synthetic-badge-log",
        &local_gen,
    )?;

    // --- Act 5: Codex wins eligible 90 (bot #2, thr 85), then Agy wins eligible 100 (bot #3, thr 100 -> Idle!) ---
    let r4_open = u.step_batch(
        InputBatch {
            batch_id: "w0-b23-debounce4".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(11_500),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_three_bids(
        &mut u,
        "w0",
        "w0-b24-bids4",
        11_750,
        &r4_open,
        SubmittedBidValue::Score { score_tenths: 75 },
        SubmittedBidValue::Score { score_tenths: 90 },
        SubmittedBidValue::Score { score_tenths: 95 }, // Local penalized 95 -> 75 < 85
    )?;
    u.step_batch(
        InputBatch {
            batch_id: "w0-b25-resolve4".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(11_750),
            lease_jitter_ms: Some(U64Str(850)),
            submissions: Vec::new(),
        },
        false,
    )?;
    let r4_gen = u.step_batch(
        InputBatch {
            batch_id: "w0-b26-codex-gen2".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(12_600),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_bot_reply(
        &mut u,
        "w0",
        "w0-b27-codex-reply2",
        13_100,
        "sub-w0-m8",
        "codex",
        "[Fixture] That narrows it to Synth Lab B before 18:42—check the cable tray under Rack 3.",
        "fixture:wallet:codex-rack3",
        &r4_gen,
    )?;

    // Bot #3 round (threshold = 70 + 15*2 = 100): Agy bids unpenalized 100!
    let r5_open = u.step_batch(
        InputBatch {
            batch_id: "w0-b28-debounce5".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(13_500),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_three_bids(
        &mut u,
        "w0",
        "w0-b29-bids5",
        13_750,
        &r5_open,
        SubmittedBidValue::Score { score_tenths: 100 },
        SubmittedBidValue::Score { score_tenths: 100 }, // Codex penalized 100 -> 80 < 100
        SubmittedBidValue::Score { score_tenths: 100 }, // Local penalized 100 -> 80 < 100
    )?;
    u.step_batch(
        InputBatch {
            batch_id: "w0-b30-resolve5".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(13_750),
            lease_jitter_ms: Some(U64Str(850)),
            submissions: Vec::new(),
        },
        false,
    )?;
    let r5_gen = u.step_batch(
        InputBatch {
            batch_id: "w0-b31-agy-gen3".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(14_600),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;
    step_bot_reply(
        &mut u,
        "w0",
        "w0-b32-agy-reply3-cap",
        15_100,
        "sub-w0-m9",
        "agy",
        "[Fixture] Triggering Find My chime note: if it's under Rack 3's steel chassis, listen closely near the patchbay. Pausing for James.",
        "fixture:wallet:agy-ceiling-stop",
        &r5_gen,
    )?;

    // --- Counterfactual Branch `w1`: Return to saved cut & let Codex finish uninterrupted! ---
    u.fork_from_cut(
        "w0",
        saved_generation_cut,
        Some("w1".to_owned()),
        Some("Uninterrupted Codex Finish (w1)".to_owned()),
    )?;
    let w1_act_decision = u.branches["w1"]
        .cuts
        .last()
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "w1_activation",
            detail: "missing w1 activation cut".to_owned(),
        })?
        .decision
        .clone();
    step_bot_reply(
        &mut u,
        "w1",
        "w1-b01-codex-finishes-first",
        9_350,
        "sub-w1-codex-published",
        "codex",
        "[Fixture · Branch w1] I can check the synth rack camera feed and bench power log if AirTag doesn't ping.",
        "fixture:wallet:w1-codex-published",
        &w1_act_decision,
    )?;
    u.step_batch(
        InputBatch {
            batch_id: "w1-b02-james-after-codex".to_owned(),
            worldline_id: "w1".to_owned(),
            logical_time_ms: U64Str(9_600),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-w1-james-after".to_owned(),
                ingress_ordinal: U64Str(2),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "@local check the lab door access log too.".to_owned(),
                },
            }],
        },
        false,
    )?;

    // --- Counterfactual Branch `w2`: Simultaneous-arrival race in the SAME batch! ---
    u.fork_from_cut(
        "w0",
        saved_generation_cut,
        Some("w2".to_owned()),
        Some("Simultaneous Race Batch (w2)".to_owned()),
    )?;
    let w2_act_decision = u.branches["w2"]
        .cuts
        .last()
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "w2_activation",
            detail: "missing w2 activation cut".to_owned(),
        })?
        .decision
        .clone();
    let (w2_inv, w2_lease, w2_obs, w2_epoch) = extract_issued_invocation(&w2_act_decision)?;
    u.step_batch(
        InputBatch {
            batch_id: "w2-b01-simultaneous-race".to_owned(),
            worldline_id: "w2".to_owned(),
            logical_time_ms: U64Str(9_400),
            lease_jitter_ms: None,
            submissions: vec![
                SubmissionEnvelope {
                    submission_id: "sub-w2-codex-displaced".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::GenerationCompletion {
                        worldline_id: "w2".to_owned(),
                        invocation_id: w2_inv,
                        lease_id: w2_lease,
                        expected_epoch: U64Str(w2_epoch),
                        generation_observation_id: w2_obs,
                        actor_id: "codex".to_owned(),
                        text: "[Fixture · Branch w2] I can check the synth rack camera feed and bench power log if AirTag doesn't ping.".to_owned(),
                        fixture_label: "fixture:wallet:w2-codex-displaced".to_owned(),
                    },
                },
                SubmissionEnvelope {
                    submission_id: "sub-w2-james-wins-race".to_owned(),
                    ingress_ordinal: U64Str(2),
                    payload: SubmissionPayload::HumanPost {
                        author_id: "james".to_owned(),
                        text: "@local check the lab door access log.".to_owned(),
                    },
                },
            ],
        },
        false,
    )?;

    // Start cursor on `w0` at the dramatic refused-reply cut (`refused_cut_index`) so opening the page
    // immediately highlights "Click the reply that never appeared", while Reset (`Space r`) jumps to `w0@c0`!
    u.seek_cut("w0", refused_cut_index)?;
    Ok(u)
}

#[allow(
    clippy::too_many_arguments,
    reason = "pre-Milestone-1 fixture helper tracked in baseline decomposition issue"
)]
fn step_three_bids(
    u: &mut ChatUniverse,
    worldline_id: &str,
    batch_id: &str,
    time_ms: u64,
    open_step: &StepDecisionRecord,
    agy_bid: SubmittedBidValue,
    codex_bid: SubmittedBidValue,
    local_bid: SubmittedBidValue,
) -> Result<StepDecisionRecord, KernelError> {
    let mut submissions = Vec::new();
    let mut ord = 1u64;
    for work in &open_step.issued_work {
        if let IssuedWorkRequest::SolicitBid {
            round_id,
            slot_id,
            agent_id,
            epoch,
            bid_observation_id,
            ..
        } = work
        {
            let bid = match agent_id.as_str() {
                "agy" => agy_bid,
                "codex" => codex_bid,
                _ => local_bid,
            };
            submissions.push(SubmissionEnvelope {
                submission_id: format!("{batch_id}-sub-{agent_id}"),
                ingress_ordinal: U64Str(ord),
                payload: SubmissionPayload::BidResult {
                    worldline_id: worldline_id.to_owned(),
                    round_id: round_id.clone(),
                    slot_id: slot_id.clone(),
                    actor_id: agent_id.clone(),
                    expected_epoch: *epoch,
                    bid_observation_id: bid_observation_id.clone(),
                    bid,
                    fixture_label: format!("fixture:bid:{agent_id}"),
                },
            });
            ord = ord.saturating_add(1);
        }
    }
    u.step_batch(
        InputBatch {
            batch_id: batch_id.to_owned(),
            worldline_id: worldline_id.to_owned(),
            logical_time_ms: U64Str(time_ms),
            lease_jitter_ms: None,
            submissions,
        },
        false,
    )
}

#[allow(
    clippy::too_many_arguments,
    reason = "pre-Milestone-1 fixture helper tracked in baseline decomposition issue"
)]
fn step_bot_reply(
    u: &mut ChatUniverse,
    worldline_id: &str,
    batch_id: &str,
    time_ms: u64,
    sub_id: &str,
    actor_id: &str,
    text: &str,
    fixture_label: &str,
    gen_step: &StepDecisionRecord,
) -> Result<StepDecisionRecord, KernelError> {
    let (inv_id, lease_id, obs_id, epoch) = extract_issued_invocation(gen_step)?;
    u.step_batch(
        InputBatch {
            batch_id: batch_id.to_owned(),
            worldline_id: worldline_id.to_owned(),
            logical_time_ms: U64Str(time_ms),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: sub_id.to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::GenerationCompletion {
                    worldline_id: worldline_id.to_owned(),
                    invocation_id: inv_id,
                    lease_id,
                    expected_epoch: U64Str(epoch),
                    generation_observation_id: obs_id,
                    actor_id: actor_id.to_owned(),
                    text: text.to_owned(),
                    fixture_label: fixture_label.to_owned(),
                },
            }],
        },
        false,
    )
}

/// Extracts `(invocation_id, lease_id, generation_observation_id, epoch)` from a step's `issued_work`.
///
/// # Errors
///
/// Returns [`KernelError::EngineFailure`] if no `InvokeGeneration` work item was issued.
pub fn extract_issued_invocation(
    step: &StepDecisionRecord,
) -> Result<(String, String, String, u64), KernelError> {
    for work in &step.issued_work {
        if let IssuedWorkRequest::InvokeGeneration {
            invocation_id,
            lease_id,
            epoch,
            generation_observation_id,
            ..
        } = work
        {
            return Ok((
                invocation_id.clone(),
                lease_id.clone(),
                generation_observation_id.clone(),
                epoch.0,
            ));
        }
    }
    Err(KernelError::EngineFailure {
        stage: "extract_issued_invocation",
        detail: format!("step {} issued no InvokeGeneration", step.cut_id),
    })
}

/// Builds an isolated Gate A Scene 04 rehearsal subject universe stepped strictly through Round 3's
/// floor award (`w0@c0..=w0@c16`: greeting -> wallet messages -> Round 2 AirTag reply -> Round 3
/// follow-up award where Agy `95 - 20 = 75`, Codex `88 >= 85`, Local `Pass`).
///
/// # Errors
///
/// Returns [`KernelError`] if any real `cmd/chat/*` step fails.
#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 deterministic scenario builder tracked in baseline decomposition issue"
)]
pub fn build_scene_04_rehearsal_chat_universe() -> Result<ChatUniverse, KernelError> {
    let full = build_wallet_walkthrough_universe()?;
    let mut u = build_empty_universe()?;
    // Replay the exact recorded host batches `w0-b01..=w0-b16` (`16` batches -> `w0@c16`)!
    let batches = full.branches["w0"]
        .own_batches
        .get(..16)
        .ok_or_else(|| KernelError::EngineFailure {
            stage: "build_scene_04_rehearsal_chat_universe",
            detail: "wallet universe had fewer than 16 batches".to_owned(),
        })?
        .to_vec();
    for b in batches {
        u.step_batch(b, false)?;
    }
    Ok(u)
}

/// Builds the interactive negative-control scenario (`"duplicate_bid_control"`) demonstrating
/// two competing submissions targeting the exact same `BidSlot` alongside disjoint sibling bids,
/// plus a deadline read/write contention step and round resolution (§3).
///
/// # Errors
///
/// Returns [`KernelError`] if any step fails validation or execution.
#[allow(
    clippy::too_many_lines,
    reason = "pre-Milestone-1 deterministic scenario builder tracked in baseline decomposition issue"
)]
pub fn build_duplicate_bid_control_universe() -> Result<ChatUniverse, KernelError> {
    let mut u = build_empty_universe()?;

    // Cut 1: James posts a prompt opening the room.
    u.step_batch(
        InputBatch {
            batch_id: "dup-b01-human".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-dup-m1".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::HumanPost {
                    author_id: "james".to_owned(),
                    text: "Negative control: what happens if Codex double-submits a bid on the same slot?".to_owned(),
                },
            }],
        },
        false,
    )?;

    // Cut 2: Debounce expires -> BidRound opens (`w0-round-1`, deadline 3600ms).
    let open_step = u.step_batch(
        InputBatch {
            batch_id: "dup-b02-open-round".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_600),
            lease_jitter_ms: None,
            submissions: Vec::new(),
        },
        false,
    )?;

    let mut agy_slot_meta = None;
    let mut codex_slot_meta = None;
    let mut local_slot_meta = None;
    for work in &open_step.issued_work {
        if let IssuedWorkRequest::SolicitBid {
            round_id,
            slot_id,
            agent_id,
            epoch,
            bid_observation_id,
            ..
        } = work
        {
            let tuple = (
                round_id.clone(),
                slot_id.clone(),
                *epoch,
                bid_observation_id.clone(),
            );
            match agent_id.as_str() {
                "agy" => agy_slot_meta = Some(tuple),
                "codex" => codex_slot_meta = Some(tuple),
                "local" => local_slot_meta = Some(tuple),
                _ => {}
            }
        }
    }
    let (r_id, agy_slot, ep, agy_obs) =
        agy_slot_meta.ok_or_else(|| KernelError::EngineFailure {
            stage: "build_duplicate_bid_control_universe",
            detail: "missing agy slot".to_owned(),
        })?;
    let (_, codex_slot, _, codex_obs) =
        codex_slot_meta.ok_or_else(|| KernelError::EngineFailure {
            stage: "build_duplicate_bid_control_universe",
            detail: "missing codex slot".to_owned(),
        })?;
    let (_, local_slot, _, local_obs) =
        local_slot_meta.ok_or_else(|| KernelError::EngineFailure {
            stage: "build_duplicate_bid_control_universe",
            detail: "missing local slot".to_owned(),
        })?;

    // Cut 3 (CENTERPIECE NEGATIVE CONTROL):
    // Agy submits 84 on `agy_slot`, while Codex submits TWO competing bids on `codex_slot`
    // (`76` at ordinal 2 and `97` at ordinal 3) in the same batch!
    // - Agy × Codex #1: Shared Reads (`floor`, `w0-round-1`), Independent writes!
    // - Codex #1 × Codex #2: Write/Write + Read/Write Conflict on `codex_slot` -> Codex #2 displaced!
    let dup_step = u.step_batch(
        InputBatch {
            batch_id: "dup-b03-competing-slot-bids".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(1_850),
            lease_jitter_ms: None,
            submissions: vec![
                SubmissionEnvelope {
                    submission_id: "sub-dup-agy".to_owned(),
                    ingress_ordinal: U64Str(1),
                    payload: SubmissionPayload::BidResult {
                        worldline_id: "w0".to_owned(),
                        round_id: r_id.clone(),
                        slot_id: agy_slot,
                        actor_id: "agy".to_owned(),
                        expected_epoch: ep,
                        bid_observation_id: agy_obs,
                        bid: SubmittedBidValue::Score { score_tenths: 84 },
                        fixture_label: "fixture:dup:agy-84".to_owned(),
                    },
                },
                SubmissionEnvelope {
                    submission_id: "sub-dup-codex-first".to_owned(),
                    ingress_ordinal: U64Str(2),
                    payload: SubmissionPayload::BidResult {
                        worldline_id: "w0".to_owned(),
                        round_id: r_id.clone(),
                        slot_id: codex_slot.clone(),
                        actor_id: "codex".to_owned(),
                        expected_epoch: ep,
                        bid_observation_id: codex_obs.clone(),
                        bid: SubmittedBidValue::Score { score_tenths: 76 },
                        fixture_label: "fixture:dup:codex-76-winner".to_owned(),
                    },
                },
                SubmissionEnvelope {
                    submission_id: "sub-dup-codex-second-conflict".to_owned(),
                    ingress_ordinal: U64Str(3),
                    payload: SubmissionPayload::BidResult {
                        worldline_id: "w0".to_owned(),
                        round_id: r_id.clone(),
                        slot_id: codex_slot.clone(),
                        actor_id: "codex".to_owned(),
                        expected_epoch: ep,
                        bid_observation_id: codex_obs.clone(),
                        bid: SubmittedBidValue::Score { score_tenths: 97 },
                        fixture_label: "fixture:dup:codex-97-displaced".to_owned(),
                    },
                },
            ],
        },
        false,
    )?;
    let dup_cut_index = dup_step.cut_index;

    // Cut 4: A third post-commit duplicate bid on the already-settled `codex_slot` is refused pre-tick (`InvalidSlot`),
    // leaving Echo tick and state_root unchanged!
    u.step_batch(
        InputBatch {
            batch_id: "dup-b04-late-already-settled-slot".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(2_100),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-dup-codex-already-settled".to_owned(),
                ingress_ordinal: U64Str(4),
                payload: SubmissionPayload::BidResult {
                    worldline_id: "w0".to_owned(),
                    round_id: r_id.clone(),
                    slot_id: codex_slot,
                    actor_id: "codex".to_owned(),
                    expected_epoch: ep,
                    bid_observation_id: codex_obs,
                    bid: SubmittedBidValue::Score { score_tenths: 99 },
                    fixture_label: "fixture:dup:codex-99-refused".to_owned(),
                },
            }],
        },
        false,
    )?;

    // Cut 5: Local arrives right at the 3600ms bid deadline -> Rank 2 `ExpireBids` displaces Rank 5 `local` bid!
    u.step_batch(
        InputBatch {
            batch_id: "dup-b05-deadline-contention".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(3_600),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-dup-local-at-deadline".to_owned(),
                ingress_ordinal: U64Str(5),
                payload: SubmissionPayload::BidResult {
                    worldline_id: "w0".to_owned(),
                    round_id: r_id,
                    slot_id: local_slot,
                    actor_id: "local".to_owned(),
                    expected_epoch: ep,
                    bid_observation_id: local_obs,
                    bid: SubmittedBidValue::Score { score_tenths: 91 },
                    fixture_label: "fixture:dup:local-at-deadline".to_owned(),
                },
            }],
        },
        false,
    )?;

    // Cut 6: Round resolves — Agy wins (`84 >= 70`) over Codex's admitted `76` (proving Codex's displaced `97` never applied!).
    u.step_batch(
        InputBatch {
            batch_id: "dup-b06-resolve".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(3_600),
            lease_jitter_ms: Some(U64Str(900)),
            submissions: Vec::new(),
        },
        false,
    )?;

    // Focus cursor at Cut 3 so the duplicate-slot footprint conflict matrix is immediately inspectable!
    u.seek_cut("w0", dup_cut_index)?;
    Ok(u)
}
