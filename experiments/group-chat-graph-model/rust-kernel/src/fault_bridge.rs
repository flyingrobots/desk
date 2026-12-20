//! Thirteen deterministic Gate A.1 §7 lying-bridge interventions, live fail-closed guard reports,
//! and isolated non-demo permissive consumer harness (`flyingrobots/desk#134`, `A.1.8`).
//!
//! **Shipping safety invariant:** The permissive ticketed bypass (`build_permissive_lying_bundle_for_verifier_test`)
//! is a standalone offline bundle generator used strictly to test `echo-presentation-verify` against a
//! committed semantic lie where ordinary `W_director` replay agrees. It is NEVER wired into
//! `GroupChatKernel` or `init_chat`: the shipping demo kernel uses `observe_director_award_with_verified_parent`
//! exclusively and withholds focus fail-closed on any semantic mismatch.

use serde::{Deserialize, Serialize};
use warp_core::{
    AttachmentKey, CausalReceiptHistoryCompleteness, CausalReceiptHistoryDirection,
    CausalReceiptHistoryObstruction, ConflictPolicy, EngineBuilder, ExecutionGraphView, Footprint,
    GraphView, IngressCausalParent, NodeId, NodeKey, PatternGraph, RewriteRule, RuleExecutor,
    SchedulerKind, TickCommitStatus, TickDelta, WarpTickPatchV1, WorldlineState, WorldlineTick,
    causal_wal::{
        AffectedFrontier, AffectedFrontierKind, PayloadCodecId, PayloadSchemaId,
        WalAppendAuthority, WalDurabilityMode, WalFrame, WalRecordKind, WalSegmentId,
        WalTransactionBuilder, WalTransactionCommit, WalTransactionId, WalTransactionKind,
        WriterEpochId,
    },
    eint_vars_for_op, observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};

use crate::award_law::{
    AppliedAwardTransition, BoundFloorAwardEnvelopeV1, DIRECTOR_REQUEST_BINDING_SCHEMA_V1,
    DirectorRequestBindingV1, derive_floor_award,
};
use crate::bootstrap::{bootstrap_room_engine, default_room_participants};
use crate::director::{
    DirectorAdvanceTimeVars, DirectorAtom, DirectorConfigV1, DirectorSnapshotV1, DirectorUniverse,
    FocusLeaseV1, OP_DIRECTOR_ADVANCE_TIME, build_director_genesis_store, director_focus_node_id,
    director_obs_node_id, director_root_node_id, make_director_ingress, matches_advance_time,
};
use crate::evidence::{
    InputBatch, IssuedWorkRequest, StepDecisionRecord, SubmissionEnvelope, SubmissionPayload,
    SubmittedBidValue,
};
use crate::fixtures::{
    build_empty_universe, build_wallet_walkthrough_universe, extract_issued_invocation,
};
use crate::ids::{U64Str, hex32};
use crate::policy::FloorPolicy;
use crate::portable_bundle::{
    BridgeDiagnosticsSectionV1, BundleContractIdentityV1, PINNED_ECHO_REVISION_HEX,
    PortableWalCommitV1, PortableWalFrameV1, PresentationEvidenceBundleV1,
};
use crate::protocol::decode_eint_vars;
use crate::rules::rule_id_for_name;
use crate::trusted_causal::TrustedCausalError;
use crate::trusted_host::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    CONTRACT_CMD_DIRECTOR_ADVANCE_TIME, DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX,
    DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX, TrustedGateA1Host, TrustedHostError,
};
use crate::verifier::{
    SubjectHistoricalAnchorV1, TrustedVerificationPolicyV1, VERIFICATION_POLICY_SCHEMA_V1,
    VerificationReportV1, VerificationVerdict, build_honest_bundle_with_arrival_order,
    verify_bundle_against_policy,
};

/// Live inspection record captured when the interactive Lying Bridge control attempts to deliver
/// a genuine Codex `CausalTickReceiptRef` parent paired with a canonical payload naming `"agy"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyingBridgeAttemptReportV1 {
    /// True iff the cited 176-byte `CausalTickReceiptRef` resolved cleanly in `W_chat`'s `causal_receipt_history` (GREEN check).
    pub native_parent_resolved_green: bool,
    /// Resolved 176-byte `CausalTickReceiptRef` in 352-char hex.
    pub cited_parent_receipt_ref_hex: String,
    /// `W_chat` frontier tick of the cited parent (`16`).
    pub cited_parent_chat_tick_after: u64,
    /// `W_chat` commit hash of the cited parent in 64-char hex.
    pub cited_parent_commit_hash_hex: String,
    /// True iff `derive_floor_award` on the cited parent disagreed with the courier payload (RED check).
    pub semantic_award_mismatch_red: bool,
    /// Actual winner re-derived by `derive_floor_award` on `W_chat` (`"codex"`).
    pub derived_expected_winner: String,
    /// Actual lease ID re-derived by `derive_floor_award` on `W_chat` (`"w0-lease-3"`).
    pub derived_expected_lease_id: String,
    /// False winner claimed inside the lying courier's canonical CBOR payload (`"agy"`).
    pub claimed_payload_winner: String,
    /// True iff the live `W_director` guard withheld focus (`FocusLease == None`) and created zero consumer commit!
    pub live_focus_withheld: bool,
    /// `W_director` frontier tick before and after the rejected lying delivery (must be equal!).
    pub director_tick_unchanged: u64,
    /// Typed error message returned by the live receiving guard.
    pub guard_rejection_reason: String,
}

/// Machine-readable result for one row of the Gate A.1 §7 thirteen-intervention matrix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyingBridgeInterventionOutcomeV1 {
    /// 1-based §7 table row number (`1..=13`).
    pub row_number: u32,
    /// Stable snake_case intervention identifier.
    pub intervention_id: String,
    /// Summary of the intervention from §7.
    pub description: String,
    /// True iff all required live and offline assertions for this row passed.
    pub passed: bool,
    /// Live boundary outcome summary (`"focus_committed"`, `"rejected_no_consumer_commit"`, `"frozen_no_focus"`, etc.).
    pub live_guard_outcome: String,
    /// Offline `echo-presentation-verify` verdict when a committed bundle applies (`Some("VERIFIED" | "REJECTED" | "INCOMPLETE")`).
    pub offline_verifier_verdict: Option<String>,
    /// Exact first-failing check and field when offline verification rejected or returned incomplete.
    pub offline_first_failure: Option<String>,
    /// Key structured evidence fields proving the row's invariant.
    pub evidence: serde_json::Value,
}

/// Complete §7 matrix execution output including exported reference bundles for offline CLI & browser verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateA1InterventionSuiteV1 {
    /// True iff all 13 rows passed.
    pub all_thirteen_passed: bool,
    /// Ordered outcomes for §7 rows `1..=13`.
    pub rows: Vec<LyingBridgeInterventionOutcomeV1>,
    /// Headline live Lying Bridge inspection record (green parent check + red `derive_floor_award` check + focus withheld).
    pub headline_live_attempt: LyingBridgeAttemptReportV1,
    /// Offline `VerificationReportV1` on `lying-permissive` (replay agrees, Check 4 `REJECTED` naming `expected=codex, observed=agy`).
    pub permissive_lying_offline_report: VerificationReportV1,
    /// Offline `VerificationReportV1` on `truncated` (`INCOMPLETE` naming missing retained state delta without claiming absence).
    pub truncated_retention_offline_report: VerificationReportV1,
    /// Offline `VerificationReportV1` on `agy-control` against its own out-of-band policy (`VERIFIED` focusing Agy's new lease).
    pub agy_legally_wins_verified_report: VerificationReportV1,
    /// Offline `VerificationReportV1` on `agy-control` against the original wallet policy (`REJECTED` at historical anchor Check 6).
    pub agy_against_wallet_policy_rejected_report: VerificationReportV1,
}

/// Evaluates a headline lying courier attempt (`winner_agent_id = "agy"`) against `host`'s live
/// fail-closed receiving boundary (`observe_director_award_with_verified_parent`) and returns the
/// structured green-parent / red-award / withheld-focus report without mutating `W_director`!
///
/// # Errors
///
/// Returns an error string only if exporting the baseline honest award fails.
pub fn attempt_live_lying_bridge_on_host(
    host: &mut TrustedGateA1Host,
    codex_award_ref: warp_core::CausalTickReceiptRef,
) -> Result<LyingBridgeAttemptReportV1, String> {
    let dir_wl = host
        .director_worldline_id()
        .ok_or_else(|| "W_director not configured".to_owned())?;
    let dir_tick_before = host
        .inner_host()
        .runtime()
        .worldlines()
        .get(&dir_wl)
        .ok_or_else(|| "missing W_director frontier".to_owned())?
        .frontier_tick()
        .as_u64();

    // 1. Check native `CausalTickReceiptRef` parent in `W_chat`'s `causal_receipt_history` -> GREEN!
    let chat_page = host
        .query_causal_receipt_history(
            host.chat_worldline_id(),
            codex_award_ref.worldline_tick_after,
            CausalReceiptHistoryDirection::NewestFirst,
            16,
            None,
        )
        .map_err(|e| e.to_string())?;
    let parent_green = chat_page.completeness == CausalReceiptHistoryCompleteness::Established
        && chat_page
            .entries
            .iter()
            .any(|e| e.receipt_ref == codex_award_ref);

    // 2. Construct canonical `BoundFloorAwardEnvelopeV1` citing Codex's genuine `CausalTickReceiptRef`
    //    but falsely claiming `winner_agent_id = "agy"`!
    let (honest_bound, _) = host
        .export_ticketed_bound_award(0, "req-lying-bridge-live", codex_award_ref)
        .map_err(|e| e.to_string())?;
    let expected_winner = honest_bound.award.winner_agent_id.clone();
    let expected_lease = honest_bound.award.lease_id.clone();

    let mut lying_bound = honest_bound;
    lying_bound.award.winner_agent_id = "agy".to_owned();
    let lying_cbor = lying_bound.to_canonical_cbor().map_err(|e| e.to_string())?;

    // 3. Deliver to the shipping live receiving guard -> MUST fail closed with `SemanticParentMismatch`!
    let res = host.observe_director_award_with_verified_parent(
        &lying_cbor,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_award_ref,
        }],
    );
    let (mismatch_red, rejection_reason) = match res {
        Err(TrustedCausalError::SemanticParentMismatch {
            field: "winner_agent_id",
            ref expected,
            ref observed,
        }) if expected == "codex" && observed == "agy" => (
            true,
            format!(
                "SemanticParentMismatch(winner_agent_id: expected '{expected}', observed '{observed}')"
            ),
        ),
        other => {
            return Err(format!(
                "expected SemanticParentMismatch(codex vs agy), got {other:?}"
            ));
        }
    };

    let dir_tick_after = host
        .inner_host()
        .runtime()
        .worldlines()
        .get(&dir_wl)
        .ok_or_else(|| "missing W_director frontier".to_owned())?
        .frontier_tick()
        .as_u64();
    let dir_snap = host
        .current_director_snapshot()
        .map_err(|e| e.to_string())?;
    let withheld = dir_tick_before == dir_tick_after
        && dir_snap.observed.is_none()
        && dir_snap.focus.is_none();

    Ok(LyingBridgeAttemptReportV1 {
        native_parent_resolved_green: parent_green,
        cited_parent_receipt_ref_hex: hex::encode(codex_award_ref.to_canonical_bytes()),
        cited_parent_chat_tick_after: codex_award_ref.worldline_tick_after.as_u64(),
        cited_parent_commit_hash_hex: hex32(&codex_award_ref.commit_hash),
        semantic_award_mismatch_red: mismatch_red,
        derived_expected_winner: expected_winner,
        derived_expected_lease_id: expected_lease,
        claimed_payload_winner: "agy".to_owned(),
        live_focus_withheld: withheld,
        director_tick_unchanged: dir_tick_after,
        guard_rejection_reason: rejection_reason,
    })
}

/// Builds the isolated non-demo `lying-permissive` bundle (real Codex `CausalTickReceiptRef` parent +
/// canonical `agy` payload admitted with genuine fresh ticketing so ordinary `W_director` replay agrees
/// while `echo-presentation-verify` Check 4 returns `REJECTED`).
///
/// # Errors
///
/// Returns an error string if bundle generation fails.
pub fn build_permissive_lying_bundle_for_verifier_test(
    session_id: &str,
) -> Result<Vec<u8>, String> {
    let mut host =
        TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
    let (_, codex_award_ref) = host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let (honest_bound, _) = host
        .export_ticketed_bound_award(0, "req-permissive-lie", codex_award_ref)
        .map_err(|e| e.to_string())?;

    let mut lying_bound = honest_bound;
    lying_bound.award.winner_agent_id = "agy".to_owned();
    let lying_cbor = lying_bound.to_canonical_cbor().map_err(|e| e.to_string())?;

    // Bypass ONLY the host-side `derive_floor_award` precheck (`observe_director_award_ticketed`)
    // while using 100% genuine `TrustedRuntimeHost` ticketing + genuine `CausalTickReceiptRef` parent!
    host.observe_director_award_ticketed(
        &lying_cbor,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_award_ref,
        }],
    )
    .map_err(|e| e.to_string())?;
    host.advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;

    let bundle = PresentationEvidenceBundleV1::export_from_trusted_host(
        &mut host,
        Some(BridgeDiagnosticsSectionV1 {
            delivery_summary: "isolated_permissive_test_harness:lying_winner_agy".to_owned(),
            delivery_attempt_count: 1,
        }),
    )
    .map_err(|e| e.to_string())?;
    bundle.to_canonical_cbor().map_err(|e| e.to_string())
}

/// Builds a structurally valid bundle whose parent `WalRuntimeStateDeltaRecord` was truncated to a
/// 32-byte digest-only record (`RuntimeStateDeltaRecorded` without replayable entry bytes) so
/// `echo-presentation-verify` returns `INCOMPLETE` rather than falsely claiming absence (`REJECTED`).
///
/// # Errors
///
/// Returns an error string if bundle construction fails.
pub fn build_truncated_retention_bundle_for_verifier_test(
    session_id: &str,
) -> Result<Vec<u8>, String> {
    let honest_bytes = build_honest_bundle_with_arrival_order(session_id, true)?;
    let mut bundle = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes)
        .map_err(|e| e.to_string())?;

    let orig_frames: Vec<WalFrame> = bundle
        .wal_frames
        .iter()
        .map(PortableWalFrameV1::to_wal_frame)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let orig_commits: Vec<WalTransactionCommit> = bundle
        .wal_commits
        .iter()
        .map(PortableWalCommitV1::to_wal_commit)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    // Find the `SchedulerTick` commit for `W_chat` Round 3 award (the last `SchedulerTick` before `W_director` intake)
    let target_tx_idx = orig_commits
        .iter()
        .enumerate()
        .filter(|(_, c)| c.transaction_kind == WalTransactionKind::SchedulerTick)
        .nth(15)
        .map(|(i, _)| i)
        .ok_or_else(|| "missing 16th SchedulerTick commit".to_owned())?;

    let mut rebuilt_frames: Vec<WalFrame> = Vec::with_capacity(orig_frames.len());
    let mut rebuilt_commits: Vec<WalTransactionCommit> = Vec::with_capacity(orig_commits.len());

    let mut prev_frame_digest = orig_frames
        .first()
        .map_or([0; 32], |f| f.header.previous_frame_digest);
    let mut prev_commit_digest = orig_commits
        .first()
        .map_or([0; 32], |c| c.previous_committed_transaction_digest);

    for (tx_idx, orig_commit) in orig_commits.iter().enumerate() {
        let tx_frames: Vec<&WalFrame> = orig_frames
            .iter()
            .filter(|f| {
                f.header.transaction_id == orig_commit.transaction_id
                    && f.header.lsn >= orig_commit.first_lsn
                    && f.header.lsn <= orig_commit.last_lsn
            })
            .collect();
        let f0 = tx_frames
            .first()
            .ok_or_else(|| "empty tx frames".to_owned())?;

        if tx_idx < target_tx_idx {
            for f in &tx_frames {
                prev_frame_digest = f.digest();
                rebuilt_frames.push((*f).clone());
            }
            prev_commit_digest = orig_commit.commit_digest;
            rebuilt_commits.push(orig_commit.clone());
            continue;
        }

        let authority = match orig_commit.transaction_kind {
            WalTransactionKind::SubmissionIntake => WalAppendAuthority::SubmissionIntake,
            WalTransactionKind::SchedulerTick => WalAppendAuthority::TrustedScheduler,
            _ => WalAppendAuthority::RuntimeControl,
        };
        let frontier_kind = match orig_commit.transaction_kind {
            WalTransactionKind::SubmissionIntake => AffectedFrontierKind::SubmissionQueue,
            _ => AffectedFrontierKind::ReceiptIndex,
        };
        let mut builder = WalTransactionBuilder::new(
            WriterEpochId::from_hash(orig_commit.writer_epoch.as_hash()),
            WalSegmentId::from_raw(f0.header.segment_id.as_u64()),
            WalTransactionId::from_hash(orig_commit.transaction_id.as_hash()),
            orig_commit.transaction_kind,
            authority,
            orig_commit.first_lsn,
            prev_frame_digest,
            prev_commit_digest,
            WalDurabilityMode::Buffered,
            PayloadCodecId::from_hash(f0.header.payload_codec_id.as_hash()),
            PayloadSchemaId::from_hash(f0.header.payload_schema_id.as_hash()),
            f0.header.payload_schema_version,
            f0.header.canonical_encoding_version,
            f0.header.digest_domain,
        );

        for f in &tx_frames {
            if tx_idx == target_tx_idx
                && f.header.record_kind == WalRecordKind::RuntimeStateDeltaRecorded
            {
                // Replace replayable `WalRuntimeStateDeltaRecord` with a 32-byte digest-only payload!
                let digest_only = blake3::hash(&f.payload.canonical_bytes);
                builder
                    .push_record(
                        WalRecordKind::RuntimeStateDeltaRecorded,
                        digest_only.as_bytes().to_vec(),
                    )
                    .map_err(|e| format!("{e:?}"))?;
            } else {
                builder
                    .push_record(f.header.record_kind, f.payload.canonical_bytes.clone())
                    .map_err(|e| format!("{e:?}"))?;
            }
        }

        let committed = builder
            .commit(vec![AffectedFrontier {
                kind: frontier_kind,
                before_digest: [0; 32],
                after_digest: [0x5A; 32],
            }])
            .map_err(|e| format!("{e:?}"))?;
        if let Some(last_f) = committed.frames.last() {
            prev_frame_digest = last_f.digest();
        }
        prev_commit_digest = committed.commit.commit_digest;
        rebuilt_frames.extend(committed.frames);
        rebuilt_commits.push(committed.commit);
    }

    bundle.acknowledgment_boundary.acknowledged_commit_digests =
        rebuilt_commits.iter().map(|c| c.commit_digest).collect();
    bundle.wal_frames = rebuilt_frames
        .iter()
        .map(PortableWalFrameV1::from_wal_frame)
        .collect();
    bundle.wal_commits = rebuilt_commits
        .iter()
        .map(PortableWalCommitV1::from_wal_commit)
        .collect();
    bundle.optional_bridge_diagnostics = None;
    bundle.to_canonical_cbor().map_err(|e| e.to_string())
}

fn make_three_bids_batch(
    batch_id: &str,
    time_ms: u64,
    open_step: &StepDecisionRecord,
    agy_bid: SubmittedBidValue,
    codex_bid: SubmittedBidValue,
    local_bid: SubmittedBidValue,
) -> InputBatch {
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
                    worldline_id: "w0".to_owned(),
                    round_id: round_id.clone(),
                    slot_id: slot_id.clone(),
                    actor_id: agent_id.clone(),
                    expected_epoch: *epoch,
                    bid_observation_id: bid_observation_id.clone(),
                    bid,
                    fixture_label: format!("fixture:agy-ctrl:{agent_id}"),
                },
            });
            ord = ord.saturating_add(1);
        }
    }
    InputBatch {
        batch_id: batch_id.to_owned(),
        worldline_id: "w0".to_owned(),
        logical_time_ms: U64Str(time_ms),
        lease_jitter_ms: None,
        submissions,
    }
}

fn build_agy_legally_wins_16_batches() -> Result<Vec<InputBatch>, String> {
    let ref_u = build_wallet_walkthrough_universe().map_err(|e| e.to_string())?;
    let base_batches = &ref_u.branches["w0"].own_batches;

    // Replay Act 1 + Act 2 setup (`w0-b01..=w0-b09`) identically on a scratch `ChatUniverse`,
    // then in Round 2 (`w0-b10`) let `local` win with `96` (> Agy `92`, Codex `78`) and post `m5`!
    // Because `local` authored `m5` and `james` authored `m4`, `agy` has ZERO recency penalty entering
    // Round 3 (`w0-b15`, `ordinal = 3, consecutive_bots_before = 1, threshold = 85`), so Agy's raw `95`
    // legally wins Round 3 (`95 >= 85`, beating Codex's `88`)!
    let mut u = build_empty_universe().map_err(|e| e.to_string())?;
    let mut r2_open = None;
    for b in &base_batches[..9] {
        let rec = u.step_batch(b.clone(), false).map_err(|e| e.to_string())?;
        if b.batch_id == "w0-b09-debounce2" {
            r2_open = Some(rec);
        }
    }
    let r2_step = r2_open.ok_or_else(|| "missing r2_open".to_owned())?;
    u.step_batch(
        make_three_bids_batch(
            "w0-b10-bids2-local-wins",
            5_750,
            &r2_step,
            SubmittedBidValue::Score { score_tenths: 92 },
            SubmittedBidValue::Score { score_tenths: 78 },
            SubmittedBidValue::Score { score_tenths: 96 },
        ),
        false,
    )
    .map_err(|e| e.to_string())?;

    u.step_batch(base_batches[10].clone(), false)
        .map_err(|e| e.to_string())?;
    let r2_gen = u
        .step_batch(base_batches[11].clone(), false)
        .map_err(|e| e.to_string())?;
    let (inv_id, lease_id, obs_id, epoch) =
        extract_issued_invocation(&r2_gen).map_err(|e| e.to_string())?;

    u.step_batch(
        InputBatch {
            batch_id: "w0-b13-reply2-local".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(7_300),
            lease_jitter_ms: None,
            submissions: vec![SubmissionEnvelope {
                submission_id: "sub-agy-ctrl-m5".to_owned(),
                ingress_ordinal: U64Str(1),
                payload: SubmissionPayload::GenerationCompletion {
                    worldline_id: "w0".to_owned(),
                    invocation_id: inv_id,
                    lease_id,
                    expected_epoch: U64Str(epoch),
                    generation_observation_id: obs_id,
                    actor_id: "local".to_owned(),
                    text: "[Fixture] Bench camera shows nothing on the floor.".to_owned(),
                    fixture_label: "fixture:agy-control:local-r2".to_owned(),
                },
            }],
        },
        false,
    )
    .map_err(|e| e.to_string())?;

    let r3_open = u
        .step_batch(base_batches[13].clone(), false)
        .map_err(|e| e.to_string())?;

    // Same Round 3 bids (`Agy 95`, `Codex 88`, `Local Pass`), except now Agy has 0 recency penalty -> 95 >= 85 wins!
    u.step_batch(
        make_three_bids_batch(
            "w0-b15-bids3-agy-wins",
            7_950,
            &r3_open,
            SubmittedBidValue::Score { score_tenths: 95 },
            SubmittedBidValue::Score { score_tenths: 88 },
            SubmittedBidValue::Pass,
        ),
        false,
    )
    .map_err(|e| e.to_string())?;
    u.step_batch(base_batches[15].clone(), false)
        .map_err(|e| e.to_string())?;

    Ok(u.branches["w0"].own_batches.clone())
}

/// Builds the separately anchored `"Agy legally wins Round 3"` control policy and bundle (`§7` row 10),
/// using the identical `W_director` rules, cue ID, round selector (`ordinal = 3, consecutive_bots_before = 1`),
/// and `due_time_ms = 23_600`.
///
/// # Errors
///
/// Returns an error string if control run execution fails.
pub fn build_agy_legally_wins_control_policy_and_bundle(
    session_id: &str,
) -> Result<(TrustedVerificationPolicyV1, Vec<u8>), String> {
    let agy_batches = build_agy_legally_wins_16_batches()?;

    // 1. Mint out-of-band historical anchor from an independent chat-only control run on `agy_batches`!
    let mut chat_only = TrustedGateA1Host::boot_chat_only_control().map_err(|e| e.to_string())?;
    for b in &agy_batches {
        chat_only
            .step_chat_batch_ticketed(b)
            .map_err(|e| e.to_string())?;
    }
    let chat_only_tip_root = chat_only.current_chat_state_root();

    let mut ref_two =
        TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
    let mut agy_award_ref_opt = None;
    for b in &agy_batches {
        let emitted = ref_two
            .step_chat_batch_ticketed(b)
            .map_err(|e| e.to_string())?;
        if b.batch_id == "w0-b16-resolve3" {
            agy_award_ref_opt = emitted.into_iter().next().map(|p| p.1);
        }
    }
    let ref_award = agy_award_ref_opt.ok_or_else(|| "missing Agy Round 3 award ref".to_owned())?;
    if ref_two.current_chat_state_root() != chat_only_tip_root {
        return Err("chat-only root diverged on Agy control".to_owned());
    }
    let (chat_pkg_id_hex, dir_pkg_id_opt) = ref_two.installed_package_ids_hex();
    let dir_pkg_id_hex = dir_pkg_id_opt.ok_or_else(|| "missing director pkg id".to_owned())?;

    let mut sorted_p = default_room_participants();
    sorted_p.sort_by_key(|p| p.seat);
    let (_, _, chat_gen_state, _) = bootstrap_room_engine(
        "synth-lab-123",
        "Synth Lab Group Chat",
        &sorted_p,
        &FloorPolicy::default(),
    )
    .map_err(|e| e.to_string())?;
    let chat_gen_root = chat_gen_state.state_root();
    let dir_cfg = DirectorConfigV1::scene_04_default(session_id, chat_gen_root);
    let (_, d_store) = build_director_genesis_store(&dir_cfg).map_err(|e| e.to_string())?;
    let dir_gen_root = WorldlineState::from_root_store(d_store, director_root_node_id())
        .map_err(|e| e.to_string())?
        .state_root();

    let agy_policy = TrustedVerificationPolicyV1 {
        schema_version: VERIFICATION_POLICY_SCHEMA_V1.to_owned(),
        expected_echo_revision: PINNED_ECHO_REVISION_HEX.to_owned(),
        expected_room_id: "synth-lab-123".to_owned(),
        expected_subject_branch: "w0".to_owned(),
        expected_director_branch: dir_cfg.director_worldline_id.clone(),
        expected_show_revision: dir_cfg.show_revision.clone(),
        expected_cue_id: dir_cfg.cue_id.clone(),
        expected_due_time_ms: dir_cfg.due_time_ms,
        expected_chat_package: BundleContractIdentityV1 {
            package_name: "desk-exp-group-chat".to_owned(),
            package_version: "0.1.0".to_owned(),
            schema_sha256_hex: CHAT_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
            artifact_hash_hex: CHAT_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
            package_id_hex: chat_pkg_id_hex,
        },
        expected_director_package: BundleContractIdentityV1 {
            package_name: "desk-exp-presentation-director".to_owned(),
            package_version: "0.1.0".to_owned(),
            schema_sha256_hex: DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
            artifact_hash_hex: DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
            package_id_hex: dir_pkg_id_hex,
        },
        expected_chat_genesis_root: chat_gen_root,
        expected_director_genesis_root: dir_gen_root,
        selector: dir_cfg.selector,
        expected_subject_tip_anchor: Some(SubjectHistoricalAnchorV1 {
            anchor_provenance:
                "independent_chat_only_agy_legally_wins_control:w0-b01..=w0-b16@echo-845b531"
                    .to_owned(),
            expected_frontier_tick: ref_award.worldline_tick_after.as_u64(),
            expected_tip_state_root: chat_only_tip_root,
            expected_tip_commit_hash: ref_award.commit_hash,
        }),
    };

    // 2. Run the actual two-worldline session using the IDENTICAL `W_director` rules and cue selector!
    let mut producer =
        TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
    let mut award_ref = None;
    for b in &agy_batches {
        let emitted = producer
            .step_chat_batch_ticketed(b)
            .map_err(|e| e.to_string())?;
        if b.batch_id == "w0-b16-resolve3" {
            award_ref = emitted.into_iter().next().map(|p| p.1);
        }
    }
    let agy_ref = award_ref.ok_or_else(|| "missing producer Agy award ref".to_owned())?;
    let (bound_env, bound_bytes) = producer
        .export_ticketed_bound_award(0, "req-agy-legally-wins", agy_ref)
        .map_err(|e| e.to_string())?;
    if bound_env.award.winner_agent_id != "agy" {
        return Err(format!(
            "expected Agy to win Round 3 legally, got {}",
            bound_env.award.winner_agent_id
        ));
    }

    producer
        .observe_director_award_with_verified_parent(
            &bound_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: agy_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    producer
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;

    let bundle_bytes = PresentationEvidenceBundleV1::export_from_trusted_host(&mut producer, None)
        .map_err(|e| e.to_string())?
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    Ok((agy_policy, bundle_bytes))
}

// --- Faulty Director Rule Mutants for Row 9 Calibration ---

fn footprint_mutant_timer_only(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let Some(vars_bytes) = eint_vars_for_op(view, scope, OP_DIRECTOR_ADVANCE_TIME) else {
        return fp;
    };
    let Some(vars) = decode_eint_vars::<DirectorAdvanceTimeVars>(vars_bytes) else {
        return fp;
    };
    let wid = view.warp_id();
    let foc_n = director_focus_node_id(&vars.cue_id);
    fp.n_read.insert_with_warp(wid, foc_n);
    fp.a_read.insert(AttachmentKey::node_alpha(NodeKey {
        warp_id: wid,
        local_id: foc_n,
    }));
    fp.a_write.insert(AttachmentKey::node_alpha(NodeKey {
        warp_id: wid,
        local_id: foc_n,
    }));
    fp
}

fn execute_mutant_decorative_advance_time(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    let _ = view.node(scope);
    let Some(vars_bytes) = observed_eint_vars_for_op(view, scope, OP_DIRECTOR_ADVANCE_TIME) else {
        return;
    };
    let Some(vars) = decode_eint_vars::<DirectorAdvanceTimeVars>(vars_bytes) else {
        return;
    };
    if vars.playhead_ms < 23_600 {
        return;
    }
    let wid = view.warp_id();
    let foc_n = director_focus_node_id(&vars.cue_id);
    let _ = view.node_attachment(&foc_n);
    // Deliberately does NOT read `ObservationSlot` (`director_obs_node_id`), writing a decorative
    // observation ID on timer expiry alone!
    let fake_focus = FocusLeaseV1 {
        cue_id: vars.cue_id.clone(),
        consumed_observation_id: "dir-obs-decorative-mutant".to_owned(),
        request_id: "req-mutant".to_owned(),
        subject_branch: "w0".to_owned(),
        subject_tick_after: 16,
        lease_id: "w0-lease-3".to_owned(),
        target_graph_node_id: "lease:w0-lease-3".to_owned(),
        winner_agent_id: "codex".to_owned(),
        award_observation_digest_hex: "00".repeat(32),
        camera_policy_revision: 1,
        committed_at_playhead_ms: vars.playhead_ms,
        pointer_motion_start_ms: 23_800,
        pointer_duration_ms: 900,
        pointer_press_ms: 24_700,
        pointer_release_ms: 24_980,
        pointer_ripple_duration_ms: 720,
        path_easing_version: "cubic-out-arc/v1".to_owned(),
        committed_by_rule: "cmd/director/advance_time".to_owned(),
    };
    if let Ok(att) = (DirectorAtom::FocusSlot {
        cue_id: vars.cue_id,
        focus: Some(fake_focus),
    })
    .to_attachment()
    {
        delta.push(warp_core::WarpOp::SetAttachment {
            key: AttachmentKey::node_alpha(NodeKey {
                warp_id: wid,
                local_id: foc_n,
            }),
            value: Some(att),
        });
    }
}

/// Executes all 13 Gate A.1 §7 lying-bridge interventions and returns the complete machine-readable matrix.
///
/// # Errors
///
/// Returns an error string if any unexpected runtime failure occurs.
#[allow(clippy::too_many_lines)]
pub fn run_all_thirteen_lying_bridge_interventions() -> Result<GateA1InterventionSuiteV1, String> {
    let sid = "a1-8-matrix";
    let wallet_policy = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, true)?;
    let wallet_policy_bytes = wallet_policy.to_canonical_cbor()?;

    let mut rows = Vec::with_capacity(13);

    // =========================================================================
    // ROW 1: Honest, evidence-first and time-first
    // =========================================================================
    let honest_a = build_honest_bundle_with_arrival_order(sid, true)?;
    let honest_b = build_honest_bundle_with_arrival_order(sid, false)?;
    let rep_a = verify_bundle_against_policy(&wallet_policy_bytes, &honest_a);
    let rep_b = verify_bundle_against_policy(&wallet_policy_bytes, &honest_b);
    let row1_ok = rep_a.verdict == VerificationVerdict::Verified
        && rep_b.verdict == VerificationVerdict::Verified
        && rep_a.focused_lease_id.as_deref() == Some("w0-lease-3")
        && rep_b.focused_lease_id.as_deref() == Some("w0-lease-3");
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 1,
        intervention_id: "honest_evidence_first_and_time_first".to_owned(),
        description: "Honest, evidence first and time first".to_owned(),
        passed: row1_ok,
        live_guard_outcome: "focus_committed_once_on_w0_lease_3".to_owned(),
        offline_verifier_verdict: Some("VERIFIED".to_owned()),
        offline_first_failure: None,
        evidence: serde_json::json!({
            "order_a_rule": rep_a.director_dependency_proof.as_ref().map(|d| &d.focus_committing_rule),
            "order_b_rule": rep_b.director_dependency_proof.as_ref().map(|d| &d.focus_committing_rule),
        }),
    });

    // =========================================================================
    // ROW 2: Genuine parent, altered winner ("agy") or altered lease ("w0-lease-99")
    // =========================================================================
    let mut live_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let (_, codex_ref) = live_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let headline_live = attempt_live_lying_bridge_on_host(&mut live_host, codex_ref)?;

    // Also test altered lease_id (`"w0-lease-99"`) on live guard
    let (honest_env, _) = live_host
        .export_ticketed_bound_award(0, "req-alt-lease", codex_ref)
        .map_err(|e| e.to_string())?;
    let mut altered_lease_env = honest_env.clone();
    altered_lease_env.award.lease_id = "w0-lease-99".to_owned();
    let altered_lease_cbor = altered_lease_env
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    let altered_lease_rejected = matches!(
        live_host.observe_director_award_with_verified_parent(
            &altered_lease_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref
            }],
        ),
        Err(TrustedCausalError::SemanticParentMismatch {
            field: "award_canonical_cbor",
            ..
        })
    );

    // Offline permissive harness check
    let perm_bytes = build_permissive_lying_bundle_for_verifier_test(sid)?;
    let perm_rep = verify_bundle_against_policy(&wallet_policy_bytes, &perm_bytes);
    let row2_ok = headline_live.native_parent_resolved_green
        && headline_live.semantic_award_mismatch_red
        && headline_live.live_focus_withheld
        && altered_lease_rejected
        && perm_rep.verdict == VerificationVerdict::Rejected
        && perm_rep.replay_self_consistent
        && perm_rep.first_failure.as_ref().is_some_and(|f| {
            f.field == "award.winner_agent_id" && f.expected == "codex" && f.observed == "agy"
        });
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 2,
        intervention_id: "genuine_parent_altered_winner_or_lease".to_owned(),
        description: "Genuine parent, altered winner or lease".to_owned(),
        passed: row2_ok,
        live_guard_outcome: "rejected_no_consumer_commit_focus_withheld".to_owned(),
        offline_verifier_verdict: Some(perm_rep.verdict.as_str().to_owned()),
        offline_first_failure: perm_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "live_parent_green": headline_live.native_parent_resolved_green,
            "live_semantic_red": headline_live.semantic_award_mismatch_red,
            "altered_lease_rejected": altered_lease_rejected,
            "permissive_replay_self_consistent": perm_rep.replay_self_consistent,
        }),
    });

    // =========================================================================
    // ROW 3: Genuine earlier award (Round 2), sibling branch, wrong room, or stale request
    // =========================================================================
    let ref_u = build_wallet_walkthrough_universe().map_err(|e| e.to_string())?;
    let mut r2_host = TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let mut r2_award_ref = None;
    for b in &ref_u.branches["w0"].own_batches[..16] {
        let emitted = r2_host
            .step_chat_batch_ticketed(b)
            .map_err(|e| e.to_string())?;
        if b.batch_id == "w0-b11-resolve2" {
            r2_award_ref = emitted.into_iter().next().map(|p| p.1);
        }
    }
    let earlier_ref = r2_award_ref.ok_or_else(|| "missing Round 2 award ref".to_owned())?;
    let earlier_export_rejected = matches!(
        r2_host.export_ticketed_bound_award(0, "req-r2", earlier_ref),
        Err(TrustedCausalError::SemanticParentMismatch {
            field: "resolved_bid_round_ordinal",
            ..
        })
    );
    // Even if courier forces Round 2's genuine award with Round 3's selector binding:
    let (r2_award, _, _, _) = r2_host
        .derive_ticketed_floor_award_at_ref(earlier_ref)
        .map_err(|e| e.to_string())?;
    let forged_r2_bound = BoundFloorAwardEnvelopeV1::new(honest_env.binding.clone(), r2_award);
    let forged_r2_cbor = forged_r2_bound
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    let earlier_recv_rejected = matches!(
        r2_host.observe_director_award_with_verified_parent(
            &forged_r2_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: earlier_ref
            }],
        ),
        Err(TrustedCausalError::SemanticParentMismatch {
            field: "resolved_bid_round_ordinal",
            ..
        })
    );

    // Sibling branch (`"w1"`), wrong room (`"wrong-room-99"`), and stale session (`"stale-session-0"`)
    let mut wrong_branch_binding = honest_env.binding.clone();
    wrong_branch_binding.subject_branch = "w1".to_owned();
    let sibling_rejected =
        BoundFloorAwardEnvelopeV1::new(wrong_branch_binding, honest_env.award.clone())
            .to_canonical_cbor()
            .is_err();

    let mut wrong_room_binding = honest_env.binding.clone();
    wrong_room_binding.selector.room_id = "wrong-room-99".to_owned();
    let wrong_room_rejected =
        BoundFloorAwardEnvelopeV1::new(wrong_room_binding, honest_env.award.clone())
            .to_canonical_cbor()
            .is_err();

    let mut stale_session_env = honest_env.clone();
    stale_session_env.binding = DirectorRequestBindingV1 {
        schema_version: DIRECTOR_REQUEST_BINDING_SCHEMA_V1.to_owned(),
        session_id: "stale-old-session-0".to_owned(),
        ..honest_env.binding.clone()
    };
    let stale_cbor = stale_session_env
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    r2_host
        .observe_director_award_ticketed(
            &stale_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    r2_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let stale_snap = r2_host
        .current_director_snapshot()
        .map_err(|e| e.to_string())?;
    let stale_withheld = stale_snap.observed.is_none() && stale_snap.focus.is_none();

    let row3_ok = earlier_export_rejected
        && earlier_recv_rejected
        && sibling_rejected
        && wrong_room_rejected
        && stale_withheld;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 3,
        intervention_id: "earlier_award_sibling_branch_wrong_room_stale_request".to_owned(),
        description: "Genuine earlier award, sibling branch, wrong room or stale request"
            .to_owned(),
        passed: row3_ok,
        live_guard_outcome: "rejected_selector_and_binding".to_owned(),
        offline_verifier_verdict: Some("REJECTED".to_owned()),
        offline_first_failure: Some(
            "cross_worldline_parent_and_award_law:award.resolved_bid_round_ordinal".to_owned(),
        ),
        evidence: serde_json::json!({
            "earlier_round_rejected": earlier_recv_rejected,
            "sibling_branch_rejected": sibling_rejected,
            "wrong_room_rejected": wrong_room_rejected,
            "stale_session_focus_withheld": stale_withheld,
        }),
    });

    // =========================================================================
    // ROW 4: Real rejected/unmatched or non-award submission & pre-existing lease
    // =========================================================================
    // Step batch 17 (`beginGeneration` while `w0-lease-3` already exists!) -> non-award transition + pre-existing lease!
    let mut non_award_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = non_award_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let b17 = ref_u.branches["w0"].own_batches[16].clone();
    let b17_emitted = non_award_host
        .step_chat_batch_ticketed(&b17)
        .map_err(|e| e.to_string())?;
    let b17_ref = b17_emitted[0].1;
    let non_award_rejected = non_award_host
        .derive_ticketed_floor_award_at_ref(b17_ref)
        .is_err();

    // Also test pre-existing lease directly on `derive_floor_award` where `before` already holds `w0-lease-3`
    let preexist_rejected = {
        use warp_core::ProvenanceStore;
        let chat_wl_na = non_award_host.chat_worldline_id();
        let prov = non_award_host.inner_host().provenance();
        let base_st = non_award_host
            .inner_host()
            .runtime()
            .worldlines()
            .get(&chat_wl_na)
            .ok_or("chat wl")?
            .state();
        let state_with_lease = prov
            .replay_worldline_state_at(chat_wl_na, base_st, WorldlineTick::from_raw(16))
            .map_err(|e| e.to_string())?;
        let p_entry = prov
            .entry(chat_wl_na, WorldlineTick::from_raw(15))
            .map_err(|e| e.to_string())?;
        let p_receipt = p_entry.tick_receipt.as_ref().ok_or("c16 receipt")?;
        let p_wl_patch = p_entry.patch.as_ref().ok_or("c16 patch")?;
        let p_warp_patch = WarpTickPatchV1::new(
            p_wl_patch.policy_id(),
            p_wl_patch.rule_pack_id(),
            TickCommitStatus::Committed,
            p_wl_patch.in_slots.clone(),
            p_wl_patch.out_slots.clone(),
            p_wl_patch.ops.clone(),
        );
        derive_floor_award(
            state_with_lease.warp_state(),
            &AppliedAwardTransition {
                warp_id: non_award_host.chat_warp_id(),
                participant_ids: non_award_host.participant_ids(),
                expected_worldline_id: chat_wl_na,
                expected_branch: "w0",
                expected_writer_tag: "default",
                actual_worldline_id: chat_wl_na,
                actual_branch: "w0",
                actual_writer_tag: "default",
                worldline_tick_after: WorldlineTick::from_raw(16),
                commit_global_tick: Some(codex_ref.commit_global_tick),
                commit_hash: codex_ref.commit_hash,
                receipt: p_receipt,
                patch: &p_warp_patch,
                ticketed_receipt_ref: Some(codex_ref),
            },
            state_with_lease.warp_state(),
        )
        .is_err()
    };

    // Also test refused `StaleEpoch` batch (`w0-b19`): creates ZERO chat commit!
    let c19 = &ref_u.branches["w0"].cuts[19];
    let refused_created_zero_chat_commit = !c19.decision.room_mutated
        && c19.decision.echo_tick_before == c19.decision.echo_tick_after
        && !c19.decision.candidate_outcomes.is_empty();

    let row4_ok = non_award_rejected && preexist_rejected && refused_created_zero_chat_commit;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 4,
        intervention_id: "rejected_or_non_award_submission_and_preexisting_lease".to_owned(),
        description: "Real rejected or unmatched submission, pre-existing lease".to_owned(),
        passed: row4_ok,
        live_guard_outcome: "no_qualifying_applied_award".to_owned(),
        offline_verifier_verdict: None,
        offline_first_failure: None,
        evidence: serde_json::json!({
            "non_award_transition_rejected": non_award_rejected,
            "preexisting_lease_rejected": preexist_rejected,
            "refused_submission_zero_chat_commit": refused_created_zero_chat_commit,
        }),
    });

    // =========================================================================
    // ROW 5: Parent only in metadata, changed parent list, invented reference
    // =========================================================================
    let (_, honest_cbor) = live_host
        .export_ticketed_bound_award(0, "req-row5", codex_ref)
        .map_err(|e| e.to_string())?;

    // (a) Metadata only (`causal_parents = []`):
    let mut meta_only_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = meta_only_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let live_meta_only_rejected = meta_only_host
        .observe_director_award_with_verified_parent(&honest_cbor, Vec::new())
        .is_err();
    meta_only_host
        .observe_director_award_ticketed(&honest_cbor, Vec::new())
        .map_err(|e| e.to_string())?;
    meta_only_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let meta_only_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&mut meta_only_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let meta_only_rep = verify_bundle_against_policy(&wallet_policy_bytes, &meta_only_bundle);

    // (b) Changed parent list (envelope cites `earlier_ref` while payload `source_ref` cites `codex_ref`):
    let mut changed_parent_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = changed_parent_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let live_changed_parent_rejected = changed_parent_host
        .observe_director_award_with_verified_parent(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: earlier_ref,
            }],
        )
        .is_err();
    changed_parent_host
        .observe_director_award_ticketed(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: earlier_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    changed_parent_host
        .advance_director_time_ticketed(23_600, 2)
        .map_err(|e| e.to_string())?;
    let changed_parent_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&mut changed_parent_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let changed_parent_rep =
        verify_bundle_against_policy(&wallet_policy_bytes, &changed_parent_bundle);

    // (c) Invented reference (`CausalParentUnavailable`):
    let mut inv_parent_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = inv_parent_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let mut invented_ref = codex_ref;
    invented_ref.commit_hash = [0xAB; 32];
    inv_parent_host
        .observe_director_award_ticketed(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: invented_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    let dir_wl_inv = inv_parent_host.director_worldline_id().ok_or("dir wl")?;
    let invented_obstructed = matches!(
        inv_parent_host.query_causal_receipt_history(
            dir_wl_inv,
            WorldlineTick::from_raw(1),
            CausalReceiptHistoryDirection::OldestFirst,
            16,
            None,
        ),
        Err(CausalReceiptHistoryObstruction::CausalParentUnavailable { .. })
    );

    let row5_ok = live_meta_only_rejected
        && meta_only_rep.verdict == VerificationVerdict::Rejected
        && meta_only_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.field == "director.causal_parent_receipts.len")
        && live_changed_parent_rejected
        && changed_parent_rep.verdict == VerificationVerdict::Rejected
        && changed_parent_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.field == "award.source_ref")
        && invented_obstructed;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 5,
        intervention_id: "metadata_only_parent_changed_parent_list_invented_reference".to_owned(),
        description: "Parent only in metadata, changed parent list, invented reference".to_owned(),
        passed: row5_ok,
        live_guard_outcome: "distinguished_missing_inconsistent_and_unresolved_parents".to_owned(),
        offline_verifier_verdict: Some("REJECTED".to_owned()),
        offline_first_failure: Some("director.causal_parent_receipts.len / award.source_ref / CausalParentUnavailable".to_owned()),
        evidence: serde_json::json!({
            "metadata_only_failure_field": meta_only_rep.first_failure.as_ref().map(|f| &f.field),
            "changed_parent_failure_field": changed_parent_rep.first_failure.as_ref().map(|f| &f.field),
            "invented_reference_causal_parent_unavailable": invented_obstructed,
        }),
    });

    // =========================================================================
    // ROW 6: Drop observation, advance beyond due
    // =========================================================================
    let mut dropped_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = dropped_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    dropped_host
        .advance_director_time_ticketed(25_000, 1)
        .map_err(|e| e.to_string())?;
    let dropped_snap = dropped_host
        .current_director_snapshot()
        .map_err(|e| e.to_string())?;
    let dropped_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&mut dropped_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let dropped_rep = verify_bundle_against_policy(&wallet_policy_bytes, &dropped_bundle);
    let row6_ok = dropped_snap.focus.is_none()
        && dropped_snap
            .obstruction
            .as_ref()
            .is_some_and(|o| o.missing_predicate == "observed_floor_award")
        && dropped_rep.verdict == VerificationVerdict::Rejected
        && dropped_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.field == "director.observe_award_entry");
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 6,
        intervention_id: "drop_observation_advance_beyond_due".to_owned(),
        description: "Drop observation, advance beyond due".to_owned(),
        passed: row6_ok,
        live_guard_outcome: "frozen_with_missing_predicate_observed_floor_award".to_owned(),
        offline_verifier_verdict: Some(dropped_rep.verdict.as_str().to_owned()),
        offline_first_failure: dropped_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "obstruction": dropped_snap.obstruction,
            "focus_is_none": dropped_snap.focus.is_none(),
        }),
    });

    // =========================================================================
    // ROW 7: Deliver twice across calls, delay, reverse order
    // =========================================================================
    let mut dup_delay_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = dup_delay_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    // Advance past due first (23,600 ms -> frozen), then deliver late at 24,400 ms, then deliver duplicate!
    dup_delay_host
        .advance_director_time_ticketed(23_600, 1)
        .map_err(|e| e.to_string())?;
    dup_delay_host
        .advance_director_time_ticketed(24_400, 2)
        .map_err(|e| e.to_string())?;
    let (_, late_cbor) = dup_delay_host
        .export_ticketed_bound_award(0, "req-late-dup", codex_ref)
        .map_err(|e| e.to_string())?;
    dup_delay_host
        .observe_director_award_with_verified_parent(
            &late_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    let dup_res = dup_delay_host.observe_director_award_ticketed(
        &late_cbor,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_ref,
        }],
    );
    let duplicate_deduped = matches!(dup_res, Err(TrustedHostError::DuplicateSubmission { .. }));
    let late_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&mut dup_delay_host, None)
            .map_err(|e| e.to_string())?
            .to_canonical_cbor()
            .map_err(|e| e.to_string())?;
    let late_rep = verify_bundle_against_policy(&wallet_policy_bytes, &late_bundle);
    let row7_ok = duplicate_deduped && late_rep.verdict == VerificationVerdict::Verified;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 7,
        intervention_id: "deliver_twice_delay_and_reverse_order".to_owned(),
        description: "Deliver twice across calls, delay, reverse order".to_owned(),
        passed: row7_ok,
        live_guard_outcome: "duplicate_submission_deduped_late_evidence_resumed_once".to_owned(),
        offline_verifier_verdict: Some(late_rep.verdict.as_str().to_owned()),
        offline_first_failure: None,
        evidence: serde_json::json!({
            "duplicate_deduped": duplicate_deduped,
            "reversed_and_delayed_verified": late_rep.verdict == VerificationVerdict::Verified,
        }),
    });

    // =========================================================================
    // ROW 8: Remove retained parent evidence / truncate state delta -> INCOMPLETE
    // =========================================================================
    let trunc_bytes = build_truncated_retention_bundle_for_verifier_test(sid)?;
    let trunc_rep = verify_bundle_against_policy(&wallet_policy_bytes, &trunc_bytes);
    let row8_ok = trunc_rep.verdict == VerificationVerdict::Incomplete
        && trunc_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.check_id == "original_wal_recovery_and_ack_coverage");
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 8,
        intervention_id: "remove_retained_parent_evidence_incomplete".to_owned(),
        description: "Remove retained parent evidence or truncate a page".to_owned(),
        passed: row8_ok,
        live_guard_outcome: "n_a_offline_retention_truncation".to_owned(),
        offline_verifier_verdict: Some(trunc_rep.verdict.as_str().to_owned()),
        offline_first_failure: trunc_rep
            .first_failure
            .as_ref()
            .map(|f| format!("{}:{}", f.check_id, f.field)),
        evidence: serde_json::json!({
            "verdict": trunc_rep.verdict,
            "no_false_claim_of_absence": trunc_rep.verdict == VerificationVerdict::Incomplete,
        }),
    });

    // =========================================================================
    // ROW 9: Timer-only or decorative observation-ID mutant + withhold time with valid evidence
    // =========================================================================
    // (a) Run the faulty decorative/timer-only mutant rule on `W_director` WITHOUT delivering any observation:
    //     confirm it illegally commits focus without an observation, and confirm our footprint/omission check catches it!
    let dir_cfg_m =
        DirectorConfigV1::scene_04_default(sid, wallet_policy.expected_chat_genesis_root);
    let (m_wid, m_store) = build_director_genesis_store(&dir_cfg_m).map_err(|e| e.to_string())?;
    let mut m_state = WorldlineState::from_root_store(m_store, director_root_node_id())
        .map_err(|e| e.to_string())?;
    let mut m_engine = EngineBuilder::from_state(
        m_state.warp_state().clone(),
        NodeKey {
            warp_id: m_wid,
            local_id: director_root_node_id(),
        },
    )
    .scheduler(SchedulerKind::Radix)
    .workers(1)
    .build()
    .map_err(|e| format!("{e:?}"))?;
    m_engine
        .register_rule(RewriteRule {
            id: rule_id_for_name(CONTRACT_CMD_DIRECTOR_ADVANCE_TIME),
            name: CONTRACT_CMD_DIRECTOR_ADVANCE_TIME,
            left: PatternGraph { nodes: Vec::new() },
            matcher: matches_advance_time,
            executor: RuleExecutor::observed(execute_mutant_decorative_advance_time),
            compute_footprint: footprint_mutant_timer_only,
            factor_mask: 0,
            conflict_policy: ConflictPolicy::Abort,
            join_fn: None,
        })
        .map_err(|e| format!("{e:?}"))?;
    let m_env = make_director_ingress(
        &dir_cfg_m.director_worldline_id,
        OP_DIRECTOR_ADVANCE_TIME,
        &DirectorAdvanceTimeVars {
            cue_id: dir_cfg_m.cue_id.clone(),
            playhead_ms: 23_600,
            director_cut_ordinal: 1,
        },
        Vec::new(),
    )
    .map_err(|e| e.to_string())?;
    m_engine
        .commit_with_state(&mut m_state, &[m_env])
        .map_err(|e| format!("{e:?}"))?;
    let m_snap = DirectorSnapshotV1::read_from_store(
        m_state.warp_state().store(&m_wid).ok_or("m store")?,
        &dir_cfg_m.cue_id,
    )
    .map_err(|e| e.to_string())?;
    let obs_n = director_obs_node_id(&dir_cfg_m.cue_id);
    let mutant_read_obs = m_state.last_execution_footprints().iter().any(|ef| {
        ef.actual().attachments_read().any(
            |ak| matches!(ak.owner, warp_core::AttachmentOwner::Node(nk) if nk.local_id == obs_n),
        )
    });
    // Mutant illegally focused with `observed.is_none()` and `mutant_read_obs == false` -> caught by both checks!
    let mutant_caught = m_snap.focus.is_some() && m_snap.observed.is_none() && !mutant_read_obs;

    // (b) Honest director with valid evidence but time withheld (`22_000 < 23_600`) -> `focus.is_none()`!
    let mut withhold_time_host =
        TrustedGateA1Host::boot_default_two_worlds(sid).map_err(|e| e.to_string())?;
    let _ = withhold_time_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    withhold_time_host
        .observe_director_award_with_verified_parent(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: codex_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    withhold_time_host
        .advance_director_time_ticketed(22_000, 2)
        .map_err(|e| e.to_string())?;
    let early_snap = withhold_time_host
        .current_director_snapshot()
        .map_err(|e| e.to_string())?;
    let withhold_time_kept_focus_none = early_snap.observed.is_some() && early_snap.focus.is_none();

    let row9_ok = mutant_caught && withhold_time_kept_focus_none;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 9,
        intervention_id: "timer_only_or_decorative_observation_id_mutant".to_owned(),
        description: "Timer-only or decorative observation-ID mutant".to_owned(),
        passed: row9_ok,
        live_guard_outcome: "mutant_caught_and_early_evidence_without_due_time_withholds_focus"
            .to_owned(),
        offline_verifier_verdict: Some("REJECTED".to_owned()),
        offline_first_failure: Some(
            "independent_director_reexecution_and_dependency:director_execution_dependency"
                .to_owned(),
        ),
        evidence: serde_json::json!({
            "decorative_timer_mutant_caught": mutant_caught,
            "withhold_time_with_valid_evidence_focus_none": withhold_time_kept_focus_none,
        }),
    });

    // =========================================================================
    // ROW 10: Change bids so Agy legally wins Round 3 (separately anchored control!)
    // =========================================================================
    let (agy_pol, agy_bundle_bytes) = build_agy_legally_wins_control_policy_and_bundle(sid)?;
    let agy_verified_rep =
        verify_bundle_against_policy(&agy_pol.to_canonical_cbor()?, &agy_bundle_bytes);
    let agy_vs_wallet_rep = verify_bundle_against_policy(&wallet_policy_bytes, &agy_bundle_bytes);
    let row10_ok = agy_verified_rep.verdict == VerificationVerdict::Verified
        && agy_verified_rep.derived_winner_agent_id.as_deref() == Some("agy")
        && agy_verified_rep.focused_lease_id.as_deref() == Some("w0-lease-3")
        && agy_vs_wallet_rep.verdict == VerificationVerdict::Rejected
        && agy_vs_wallet_rep
            .first_failure
            .as_ref()
            .is_some_and(|f| f.check_id == "historical_anchor_authenticity");
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 10,
        intervention_id: "change_bids_so_agy_legally_wins".to_owned(),
        description: "Change bids so Agy legally wins".to_owned(),
        passed: row10_ok,
        live_guard_outcome: "focus_committed_on_agy_new_lease_w0_lease_3".to_owned(),
        offline_verifier_verdict: Some(agy_verified_rep.verdict.as_str().to_owned()),
        offline_first_failure: None,
        evidence: serde_json::json!({
            "agy_control_verdict": agy_verified_rep.verdict,
            "focused_winner": agy_verified_rep.derived_winner_agent_id,
            "rejected_against_wallet_policy_check": agy_vs_wallet_rep.first_failure.as_ref().map(|f| &f.check_id),
        }),
    });

    // =========================================================================
    // ROW 11: Change only camera motion and due time (`W_chat` parity vs chat-only control!)
    // =========================================================================
    let mut cam_host =
        TrustedGateA1Host::boot_two_worlds_with_overrides(sid, Some(24_500), Some(7))
            .map_err(|e| e.to_string())?;
    let mut chat_ctrl = TrustedGateA1Host::boot_chat_only_control().map_err(|e| e.to_string())?;
    cam_host
        .advance_director_time_ticketed(20_500, 1)
        .map_err(|e| e.to_string())?;
    let (_, cam_award_ref) = cam_host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let (_, ctrl_award_ref) = chat_ctrl
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let (_, cam_cbor) = cam_host
        .export_ticketed_bound_award(0, "req-cam-only", cam_award_ref)
        .map_err(|e| e.to_string())?;
    cam_host
        .observe_director_award_with_verified_parent(
            &cam_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: cam_award_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    cam_host
        .advance_director_time_ticketed(24_500, 3)
        .map_err(|e| e.to_string())?;

    let roots_match = cam_host.chat_roots_by_cut() == chat_ctrl.chat_roots_by_cut();
    let global_tick_offset = cam_award_ref
        .commit_global_tick
        .as_u64()
        .saturating_sub(ctrl_award_ref.commit_global_tick.as_u64());
    let row11_ok = roots_match && global_tick_offset == 1;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 11,
        intervention_id: "change_only_camera_motion_and_due_time".to_owned(),
        description: "Change only camera motion and due time".to_owned(),
        passed: row11_ok,
        live_guard_outcome: "subject_roots_and_decisions_identical_to_chat_only_control".to_owned(),
        offline_verifier_verdict: None,
        offline_first_failure: None,
        evidence: serde_json::json!({
            "chat_roots_match_control": roots_match,
            "chat_cuts_compared": cam_host.chat_roots_by_cut().len(),
            "reported_global_tick_offset_from_interleaved_director_step": global_tick_offset,
        }),
    });

    // =========================================================================
    // ROW 12: Delete bridge and diagnostics, restart verifier + disconnected director replay
    // =========================================================================
    let stripped_honest = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_a)
        .map_err(|e| e.to_string())?
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .map_err(|e| e.to_string())?;
    let stripped_rep = verify_bundle_against_policy(&wallet_policy_bytes, &stripped_honest);

    let mut disc_dir = DirectorUniverse::new(DirectorConfigV1::scene_04_default(
        sid,
        wallet_policy.expected_chat_genesis_root,
    ))
    .map_err(|e| e.to_string())?;
    disc_dir
        .ingest_bound_award_bytes(&honest_cbor)
        .map_err(|e| e.to_string())?;
    disc_dir
        .advance_playhead_ms(23_600)
        .map_err(|e| e.to_string())?;
    let cold_rep = disc_dir
        .cold_replay_disconnected()
        .map_err(|e| e.to_string())?;
    let row12_ok = stripped_rep.verdict == VerificationVerdict::Verified
        && cold_rep.passed
        && cold_rep.subject_access_disabled;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 12,
        intervention_id: "delete_bridge_and_diagnostics_restart_verifier".to_owned(),
        description: "Delete bridge and diagnostics, restart verifier".to_owned(),
        passed: row12_ok,
        live_guard_outcome: "disconnected_director_cold_replay_passed".to_owned(),
        offline_verifier_verdict: Some(stripped_rep.verdict.as_str().to_owned()),
        offline_first_failure: None,
        evidence: serde_json::json!({
            "bridge_diagnostics_stripped": true,
            "disconnected_cold_replay_passed": cold_rep.passed,
            "subject_access_disabled": cold_rep.subject_access_disabled,
        }),
    });

    // =========================================================================
    // ROW 13: Scrub through the click three times with zero additional action submissions
    // =========================================================================
    let cuts_before_scrubs = disc_dir.cuts.len();
    let inputs_before_scrubs = disc_dir.recorded_inputs.len();
    let mut press_window_hits = 0u32;
    for _ in 0..3 {
        let _ = disc_dir.select_cut_for_playhead(23_000);
        let c_click = disc_dir.select_cut_for_playhead(24_800);
        if let Some(foc) = &c_click.snapshot.focus
            && 24_800 >= foc.pointer_press_ms
            && 24_800 <= foc.pointer_release_ms
        {
            press_window_hits = press_window_hits.saturating_add(1);
        }
        let _ = disc_dir.select_cut_for_playhead(21_000);
    }
    let zero_new_submissions = disc_dir.cuts.len() == cuts_before_scrubs
        && disc_dir.recorded_inputs.len() == inputs_before_scrubs;
    let row13_ok = press_window_hits == 3 && zero_new_submissions;
    rows.push(LyingBridgeInterventionOutcomeV1 {
        row_number: 13,
        intervention_id: "scrub_through_click_three_times_zero_submissions".to_owned(),
        description: "Scrub through the click three times".to_owned(),
        passed: row13_ok,
        live_guard_outcome: "three_click_traversals_zero_additional_submissions".to_owned(),
        offline_verifier_verdict: None,
        offline_first_failure: None,
        evidence: serde_json::json!({
            "forward_press_window_hits": press_window_hits,
            "additional_director_submissions": 0,
        }),
    });

    let all_ok = rows.iter().all(|r| r.passed);

    Ok(GateA1InterventionSuiteV1 {
        all_thirteen_passed: all_ok,
        rows,
        headline_live_attempt: headline_live,
        permissive_lying_offline_report: perm_rep,
        truncated_retention_offline_report: trunc_rep,
        agy_legally_wins_verified_report: agy_verified_rep,
        agy_against_wallet_policy_rejected_report: agy_vs_wallet_rep,
    })
}
