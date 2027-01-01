//! Gate A.1 Round 2 regression tests (`P2-1`..`P2-6`, `M-F-1`..`M-F-5`, `EjD`, `EjH`, `EjK`).
//!
//! Zero `#[ignore]` attributes anywhere in this file (`INV-08`).

#![cfg(feature = "test-fault-harness")]
#![forbid(unsafe_code)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "integration tests assert deterministic error/value witnesses explicitly"
)]

use std::process::Command;

use echo_wasm_abi::kernel_port::{
    KernelPort, ObservationAt, ObservationCoordinate, ObservationFrame, ObservationPayload,
    ObservationProjection, ObservationRequest, WorldlineId as AbiWorldlineId,
    WorldlineTick as AbiWorldlineTick,
};
use group_chat_kernel::award_law::{BoundFloorAwardEnvelopeV1, DirectorRequestBindingV1};
use group_chat_kernel::bootstrap::{bootstrap_room_engine, default_room_participants};
use group_chat_kernel::director::{
    DirectorConfigV1, DirectorObserveAwardVars, OP_DIRECTOR_OBSERVE_AWARD,
    build_director_genesis_store, director_root_node_id, make_director_ingress,
};
use group_chat_kernel::evidence::{
    InputBatch, IssuedWorkRequest, StepDecisionRecord, SubmissionEnvelope, SubmissionPayload,
    SubmittedBidValue,
};
use group_chat_kernel::fixtures::{build_empty_universe, build_wallet_walkthrough_universe};
use group_chat_kernel::ids::{U64Str, worldline_bytes};
use group_chat_kernel::kernel::{GateARehearsalSession, GroupChatKernel};
use group_chat_kernel::policy::FloorPolicy;
use group_chat_kernel::portable_bundle::{
    AcknowledgmentBoundaryV1, BundleContractIdentityV1, BundleWorldlineManifestV1,
    PINNED_ECHO_REVISION_HEX, PRESENTATION_BUNDLE_SCHEMA_V1, PortableWalCommitV1,
    PortableWalFrameV1, PresentationEvidenceBundleV1,
};
use group_chat_kernel::protocol::{
    APP_OP_SEEK_CUT, OP_RESOLVE_BIDS, RehearseAwardDeliverRequest, RehearseAwardStartRequest,
    ResolveBidsVars, SeekCutRequest, pack_eint_bytes,
};
use group_chat_kernel::trusted_host::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX, DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX, TrustedGateA1Host,
    chat_contract_package, director_contract_package,
};
use group_chat_kernel::verifier::{
    AnchorPolicy, PrerequisiteOrder, TrustedVerificationPolicyV1, VerificationVerdict,
    build_honest_bundle_with_arrival_order, verify_bundle_against_policy,
};
use warp_core::{
    EngineBuilder, GraphStore, InboxPolicy, IngressCausalParent, IngressEnvelope, IngressTarget,
    NodeRecord, PlaybackMode, ProvenanceStore, SchedulerKind, TrustedRuntimeHost, WorldlineId,
    WorldlineRuntime, WorldlineState, WorldlineTick, WriterHead, WriterHeadKey,
    causal_wal::{
        AffectedFrontier, AffectedFrontierKind, PayloadCodecId, PayloadSchemaId,
        WalAppendAuthority, WalDurabilityMode, WalFrame, WalRecordKind, WalSegmentId,
        WalTransactionBuilder, WalTransactionCommit, WalTransactionId, WalTransactionKind,
        WriterEpochId,
    },
    make_head_id, make_intent_kind, make_node_id, make_type_id,
};

fn make_bids_batch(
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
                    fixture_label: format!("probe:{agent_id}"),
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

#[test]
fn p2_1_interactive_rehearsal_session_export_verifies_against_default_gate_a_session_1_policy() {
    let mut reh = GateARehearsalSession::start(&RehearseAwardStartRequest {
        session_id: None,
        due_time_ms: None,
        camera_policy_revision: None,
    })
    .unwrap();
    reh.deliver_evidence(&RehearseAwardDeliverRequest::default())
        .unwrap();
    reh.advance_time(23_600).unwrap();
    let live_bundle_bytes = reh.export_active_bundle_bytes().unwrap();

    let operator_policy = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        "gate-a-session-1",
        AnchorPolicy::Anchored,
    )
    .unwrap();
    let rep = verify_bundle_against_policy(
        &operator_policy.to_canonical_cbor().unwrap(),
        &live_bundle_bytes,
    );
    assert_eq!(
        rep.verdict,
        VerificationVerdict::Verified,
        "Interactive browser rehearsal export (gate-a-session-1) must verify VERIFIED against documented mint-policy, got failure: {:?}",
        rep.first_failure
    );
}

#[test]
fn p2_2_clean_wal_non_award_invented_parent_and_self_parent_preserve_non_suppressing_replay() {
    let sid = "p2-2-non-suppressing-replay";
    let ref_u = build_wallet_walkthrough_universe().unwrap();
    let policy_bytes =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Unanchored)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();

    // Case A: Non-award W_chat transition (`b17` `beginGeneration`, Spec §7 Row 4)
    let mut host_na = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, codex_ref) = host_na.step_scene_04_chat_award_ticketed().unwrap();
    let (_, honest_cbor) = host_na
        .export_ticketed_bound_award(0, "req-scene-04-verify", codex_ref)
        .unwrap();
    let b17 = ref_u.branches["w0"].own_batches[16].clone();
    let b17_ref = host_na.step_chat_batch_ticketed(&b17).unwrap()[0].1;
    host_na
        .observe_director_award_ticketed(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: b17_ref,
            }],
        )
        .unwrap();
    host_na.advance_director_time_ticketed(23_600, 2).unwrap();
    let bun_na = PresentationEvidenceBundleV1::export_from_trusted_host(&host_na, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    let rep_na = verify_bundle_against_policy(&policy_bytes, &bun_na);
    assert_eq!(
        rep_na.checks[1].status, "PASS",
        "Check 2 must pass on Clean WAL"
    );
    assert!(rep_na.original_wal_recovery_passed);
    assert_eq!(rep_na.checks[3].status, "PASS", "Check 4 must run and pass");
    assert_eq!(rep_na.checks[4].status, "PASS", "Check 5 must run and pass");
    assert!(rep_na.replay_self_consistent);
    assert_eq!(rep_na.verdict, VerificationVerdict::Rejected);

    // Case B: Invented parent reference (`[0xAB; 32]`, Spec §7 Row 5c)
    let mut host_inv = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, codex_ref_b) = host_inv.step_scene_04_chat_award_ticketed().unwrap();
    let mut invented_ref = codex_ref_b;
    invented_ref.commit_hash = [0xAB; 32];
    host_inv
        .observe_director_award_ticketed(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: invented_ref,
            }],
        )
        .unwrap();
    host_inv.advance_director_time_ticketed(23_600, 2).unwrap();
    let bun_inv = PresentationEvidenceBundleV1::export_from_trusted_host(&host_inv, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    let rep_inv = verify_bundle_against_policy(&policy_bytes, &bun_inv);
    assert_eq!(
        rep_inv.checks[1].status, "PASS",
        "Check 2 must pass on Clean WAL with invented parent"
    );
    assert!(rep_inv.original_wal_recovery_passed);
    assert_eq!(rep_inv.checks[3].status, "PASS");
    assert_eq!(rep_inv.checks[4].status, "PASS");
    assert!(rep_inv.replay_self_consistent);
    assert_eq!(
        rep_inv.checks[5].status, "FAIL",
        "Check 6 must reject invented parent"
    );
    assert_eq!(rep_inv.verdict, VerificationVerdict::Rejected);

    // Case C: W_director self-parent receipt (Spec §4.5)
    let mut host_self = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let _ = host_self.step_scene_04_chat_award_ticketed().unwrap();
    let (_, dir_time_ref) = host_self.advance_director_time_ticketed(20_000, 1).unwrap();
    host_self
        .observe_director_award_ticketed(
            &honest_cbor,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: dir_time_ref,
            }],
        )
        .unwrap();
    host_self.advance_director_time_ticketed(23_600, 3).unwrap();
    let bun_self = PresentationEvidenceBundleV1::export_from_trusted_host(&host_self, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    let rep_self = verify_bundle_against_policy(&policy_bytes, &bun_self);
    assert_eq!(rep_self.checks[1].status, "PASS");
    assert!(rep_self.original_wal_recovery_passed);
    assert_eq!(rep_self.checks[3].status, "PASS");
    assert_eq!(rep_self.checks[4].status, "PASS");
    assert!(rep_self.replay_self_consistent);
    assert_eq!(rep_self.verdict, VerificationVerdict::Rejected);
}

#[test]
fn p2_3_standalone_decode_and_recover_read_only_rejects_cross_round_and_metadata_forgeries() {
    let sid = "p2-3-standalone-fail-closed";
    let ref_u = build_wallet_walkthrough_universe().unwrap();

    // (a) Cross-round Round 2 "agy" receipt stitched into forged Round 3 DirectorRequestBindingV1
    let mut host_r2 = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let mut r2_ref = None;
    let mut r3_ref = None;
    for b in &ref_u.branches["w0"].own_batches[..16] {
        let emitted = host_r2.step_chat_batch_ticketed(b).unwrap();
        if b.batch_id == "w0-b11-resolve2" {
            r2_ref = emitted.first().map(|p| p.1);
        } else if b.batch_id == "w0-b16-resolve3" {
            r3_ref = emitted.first().map(|p| p.1);
        }
    }
    let r2_ref = r2_ref.unwrap();
    let r3_ref = r3_ref.unwrap();
    let (r2_award, _, _, _) = host_r2.derive_ticketed_floor_award_at_ref(r2_ref).unwrap();
    let (honest_r3_env, _) = host_r2
        .export_ticketed_bound_award(0, "req-scene-04-verify", r3_ref)
        .unwrap();
    let forged_r2_env = BoundFloorAwardEnvelopeV1::new(
        DirectorRequestBindingV1 {
            ..honest_r3_env.binding.clone()
        },
        r2_award,
    );
    host_r2
        .observe_director_award_ticketed(
            &forged_r2_env.to_canonical_cbor().unwrap(),
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: r2_ref,
            }],
        )
        .unwrap();
    host_r2.advance_director_time_ticketed(23_600, 2).unwrap();
    let forged_r2_bundle = PresentationEvidenceBundleV1::export_from_trusted_host(&host_r2, None)
        .unwrap()
        .to_canonical_cbor()
        .unwrap();
    assert!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&forged_r2_bundle).is_err(),
        "Standalone decode_and_recover_read_only must reject Round 2 award under Round 3 selector!"
    );

    // (b) Non-winner FloorAwardV1 metadata tampering (`writer_tag`)
    let mut host_meta = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let (_, r3_ref_m) = host_meta.step_scene_04_chat_award_ticketed().unwrap();
    let (mut tampered_env, _) = host_meta
        .export_ticketed_bound_award(0, "req-scene-04-verify", r3_ref_m)
        .unwrap();
    tampered_env.award.writer_tag = "forged-writer-tag".to_owned();
    let rebound = BoundFloorAwardEnvelopeV1::new(tampered_env.binding, tampered_env.award);
    host_meta
        .observe_director_award_ticketed(
            &rebound.to_canonical_cbor().unwrap(),
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: r3_ref_m,
            }],
        )
        .unwrap();
    host_meta.advance_director_time_ticketed(23_600, 2).unwrap();
    let tampered_meta_bundle =
        PresentationEvidenceBundleV1::export_from_trusted_host(&host_meta, None)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();
    assert!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&tampered_meta_bundle).is_err(),
        "Standalone decode_and_recover_read_only must reject tampered FloorAwardV1.writer_tag!"
    );
}

#[test]
fn p2_4_same_tick_disjoint_cue_decoy_passes_checks_6_and_8_and_trailing_wal_frames_fail_check_2() {
    fn from_wf(f: &WalFrame) -> PortableWalFrameV1 {
        use warp_core::causal_wal::{WalCompressionKind, WalRedactionPosture};
        PortableWalFrameV1 {
            wal_version: f.header.wal_version,
            writer_epoch: f.header.writer_epoch.as_hash(),
            segment_id: f.header.segment_id.as_u64(),
            lsn: f.header.lsn.as_u64(),
            transaction_id: f.header.transaction_id.as_hash(),
            transaction_local_index: f.header.transaction_local_index.as_u32(),
            header_record_kind_code: f.header.record_kind.stable_code(),
            payload_len: f.header.payload_len,
            payload_digest: f.header.payload_digest,
            payload_codec_id: f.header.payload_codec_id.as_hash(),
            payload_schema_id: f.header.payload_schema_id.as_hash(),
            header_payload_schema_version: f.header.payload_schema_version,
            canonical_encoding_version: f.header.canonical_encoding_version,
            digest_domain: f.header.digest_domain,
            compression_kind_code: match f.header.compression_kind {
                WalCompressionKind::None => 0,
            },
            redaction_posture_code: match f.header.encryption_or_redaction_posture {
                WalRedactionPosture::Present => 1,
                WalRedactionPosture::DigestOnly => 2,
                WalRedactionPosture::RetainedRef => 3,
                WalRedactionPosture::Encrypted => 4,
                WalRedactionPosture::RedactedByPolicy => 5,
            },
            previous_frame_digest: f.header.previous_frame_digest,
            header_checksum: f.header.header_checksum,
            payload_record_kind_code: f.payload.kind.stable_code(),
            payload_schema_version: f.payload.schema_version,
            payload_canonical_bytes: f.payload.canonical_bytes.clone(),
            frame_checksum: f.trailer.frame_checksum,
        }
    }
    fn from_wc(c: &WalTransactionCommit) -> PortableWalCommitV1 {
        PortableWalCommitV1 {
            writer_epoch: c.writer_epoch.as_hash(),
            transaction_id: c.transaction_id.as_hash(),
            transaction_kind_code: c.transaction_kind.stable_code(),
            first_lsn: c.first_lsn.as_u64(),
            last_lsn: c.last_lsn.as_u64(),
            record_count: c.record_count,
            records_root: c.records_root,
            affected_frontiers_root: c.affected_frontiers_root,
            previous_committed_transaction_digest: c.previous_committed_transaction_digest,
            durability_mode_code: match c.durability_mode {
                WalDurabilityMode::StrictFilesystem => 1,
                WalDurabilityMode::StrictObjectStore => 2,
                WalDurabilityMode::Buffered => 3,
                WalDurabilityMode::ReadOnlyRecovery => 4,
                WalDurabilityMode::Disabled => 5,
            },
            schema_version: c.schema_version,
            commit_digest: c.commit_digest,
        }
    }
    fn rk(code: u8) -> WalRecordKind {
        match code {
            1 => WalRecordKind::SubmissionAcceptedRecorded,
            2 => WalRecordKind::SubmissionAcceptanceEvidenceRecorded,
            3 => WalRecordKind::RuntimeLawWitnessRecorded,
            4 => WalRecordKind::RuntimeAdmissionTicketIssued,
            5 => WalRecordKind::TicketedRuntimeIngressRecorded,
            6 => WalRecordKind::TickReceiptRecorded,
            7 => WalRecordKind::RuntimeStateDeltaRecorded,
            8 => WalRecordKind::ReceiptCorrelationRecorded,
            22 => WalRecordKind::SubmissionEnvelopeRetained,
            25 => WalRecordKind::ExecutableOperationPackageInstalled,
            other => panic!("unexpected WalRecordKind {other}"),
        }
    }
    fn tk(code: u8) -> WalTransactionKind {
        match code {
            1 => WalTransactionKind::SubmissionIntake,
            2 => WalTransactionKind::SchedulerTick,
            3 => WalTransactionKind::RuntimePosture,
            8 => WalTransactionKind::ExecutableOperationInstallation,
            other => panic!("unexpected WalTransactionKind {other}"),
        }
    }

    let sid = "p2-4-same-tick-decoy";
    let mut sorted_p = default_room_participants();
    sorted_p.sort_by_key(|p| p.seat);
    let (_, _, chat_gen, _) = bootstrap_room_engine(
        "synth-lab-123",
        "Synth Lab Group Chat",
        &sorted_p,
        &FloorPolicy::default(),
    )
    .unwrap();
    let chat_gen_root = chat_gen.state_root();
    let dir_cfg = DirectorConfigV1::scene_04_default(sid, chat_gen_root);
    let (dir_wid, dir_store) = build_director_genesis_store(&dir_cfg).unwrap();
    let dir_gen = WorldlineState::from_root_store(dir_store, director_root_node_id()).unwrap();
    let dir_gen_root = dir_gen.state_root();

    let chat_wl = WorldlineId::from_bytes(worldline_bytes("w0"));
    let dir_wl = WorldlineId::from_bytes(worldline_bytes("w_director"));

    let mut rt = WorldlineRuntime::new();
    rt.register_worldline(chat_wl, chat_gen).unwrap();
    rt.register_writer_head(WriterHead::with_routing(
        WriterHeadKey {
            worldline_id: chat_wl,
            head_id: make_head_id("default"),
        },
        PlaybackMode::Play,
        InboxPolicy::AcceptAll,
        None,
        true,
    ))
    .unwrap();
    rt.register_worldline(dir_wl, dir_gen).unwrap();
    rt.register_writer_head(WriterHead::with_routing(
        WriterHeadKey {
            worldline_id: dir_wl,
            head_id: make_head_id("default"),
        },
        PlaybackMode::Play,
        InboxPolicy::AcceptAll,
        None,
        true,
    ))
    .unwrap();

    let mut dummy_store = GraphStore::default();
    let dummy_root = make_node_id("dummy");
    dummy_store.insert_node(
        dummy_root,
        NodeRecord {
            ty: make_type_id("world"),
        },
    );
    let empty_eng = EngineBuilder::new(dummy_store, dummy_root)
        .scheduler(SchedulerKind::Radix)
        .workers(1)
        .build();
    let mut raw_host = TrustedRuntimeHost::new(rt, empty_eng).unwrap();
    let chat_pkg = raw_host
        .register_contract_package(chat_contract_package())
        .unwrap();
    let dir_pkg = raw_host
        .register_contract_package(director_contract_package())
        .unwrap();
    raw_host.enable_in_memory_runtime_wal().unwrap();

    let ref_bundle_bytes =
        build_honest_bundle_with_arrival_order(sid, PrerequisiteOrder::DueTimeFirst).unwrap();
    let ref_bundle = PresentationEvidenceBundleV1::from_canonical_cbor(&ref_bundle_bytes).unwrap();
    let (ref_restored, _) =
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&ref_bundle_bytes).unwrap();

    let mut ack_subs = Vec::new();
    let mut ack_refs = Vec::new();
    let mut codex_ref_opt = None;

    for t in 0..16u64 {
        let pe = ref_restored
            .provenance()
            .entry(chat_wl, WorldlineTick::from_raw(t))
            .unwrap();
        let attribs = pe.tick_receipt.as_ref().unwrap().attribution().unwrap();
        let mut handles = Vec::new();
        for attr in attribs {
            let env = ref_restored
                .runtime()
                .witnessed_submission_envelope(&attr.submission_id)
                .unwrap()
                .clone();
            let h = raw_host
                .app()
                .submit_intent_with_runtime_wal_ack(env)
                .unwrap();
            raw_host
                .admit_installed_contract_submission(h.submission_id)
                .unwrap();
            handles.push(h.submission_id);
        }
        raw_host.tick_once().unwrap();
        for sub_id in handles {
            let cref = raw_host
                .runtime()
                .receipt_correlation_for_submission(&sub_id)
                .unwrap()
                .causal_receipt_ref;
            ack_subs.push(sub_id);
            ack_refs.push(cref.to_canonical_bytes().to_vec());
            if t == 15 {
                codex_ref_opt = Some(cref);
            }
        }
    }
    let codex_ref = codex_ref_opt.unwrap();

    let dir_pe0 = ref_restored
        .provenance()
        .entry(dir_wl, WorldlineTick::from_raw(0))
        .unwrap();
    let time_sub_id = dir_pe0
        .tick_receipt
        .as_ref()
        .unwrap()
        .attribution()
        .unwrap()[0]
        .submission_id;
    let time_env = ref_restored
        .runtime()
        .witnessed_submission_envelope(&time_sub_id)
        .unwrap()
        .clone();
    let th = raw_host
        .app()
        .submit_intent_with_runtime_wal_ack(time_env)
        .unwrap();
    raw_host
        .admit_installed_contract_submission(th.submission_id)
        .unwrap();
    raw_host.tick_once().unwrap();
    let tcref = raw_host
        .runtime()
        .receipt_correlation_for_submission(&th.submission_id)
        .unwrap()
        .causal_receipt_ref;
    ack_subs.push(th.submission_id);
    ack_refs.push(tcref.to_canonical_bytes().to_vec());

    let dir_pe1 = ref_restored
        .provenance()
        .entry(dir_wl, WorldlineTick::from_raw(1))
        .unwrap();
    let obs_sub_id = dir_pe1
        .tick_receipt
        .as_ref()
        .unwrap()
        .attribution()
        .unwrap()[0]
        .submission_id;
    let valid_env = ref_restored
        .runtime()
        .witnessed_submission_envelope(&obs_sub_id)
        .unwrap()
        .clone();
    let decoy_env = make_director_ingress(
        "w_director",
        OP_DIRECTOR_OBSERVE_AWARD,
        &DirectorObserveAwardVars {
            cue_id: "decoy-other-cue".to_owned(),
            bound_envelope_cbor: vec![0xa0],
        },
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_ref,
        }],
    )
    .unwrap();

    let vh = raw_host
        .app()
        .submit_intent_with_runtime_wal_ack(valid_env)
        .unwrap();
    raw_host
        .admit_installed_contract_submission(vh.submission_id)
        .unwrap();
    let dh = raw_host
        .app()
        .submit_intent_with_runtime_wal_ack(decoy_env)
        .unwrap();
    raw_host
        .admit_installed_contract_submission(dh.submission_id)
        .unwrap();
    raw_host.tick_once().unwrap();

    for sid_h in [vh.submission_id, dh.submission_id] {
        let cref = raw_host
            .runtime()
            .receipt_correlation_for_submission(&sid_h)
            .unwrap()
            .causal_receipt_ref;
        ack_subs.push(sid_h);
        ack_refs.push(cref.to_canonical_bytes().to_vec());
    }

    let wal = raw_host.runtime_wal().unwrap();
    let chat_fr = raw_host.runtime().worldlines().get(&chat_wl).unwrap();
    let dir_fr = raw_host.runtime().worldlines().get(&dir_wl).unwrap();
    let same_tick_bundle = PresentationEvidenceBundleV1 {
        schema_version: PRESENTATION_BUNDLE_SCHEMA_V1.to_owned(),
        echo_revision: PINNED_ECHO_REVISION_HEX.to_owned(),
        room_id: "synth-lab-123".to_owned(),
        room_title: "Synth Lab Group Chat".to_owned(),
        participant_seeds: default_room_participants(),
        floor_policy: FloorPolicy::default(),
        director_config: dir_cfg,
        chat_package: BundleContractIdentityV1 {
            package_name: "desk-exp-group-chat".to_owned(),
            package_version: "0.1.0".to_owned(),
            schema_sha256_hex: CHAT_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
            artifact_hash_hex: CHAT_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
            package_id_hex: hex::encode(chat_pkg.package_id.as_bytes()),
        },
        director_package: BundleContractIdentityV1 {
            package_name: "desk-exp-presentation-director".to_owned(),
            package_version: "0.1.0".to_owned(),
            schema_sha256_hex: DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX.to_owned(),
            artifact_hash_hex: DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX.to_owned(),
            package_id_hex: hex::encode(dir_pkg.package_id.as_bytes()),
        },
        chat_worldline: BundleWorldlineManifestV1 {
            branch_name: "w0".to_owned(),
            worldline_id: *chat_wl.as_bytes(),
            warp_id: ref_bundle.chat_worldline.warp_id,
            genesis_state_root: chat_gen_root,
            tip_frontier_tick: chat_fr.frontier_tick().as_u64(),
            tip_state_root: chat_fr.state().state_root(),
            tip_commit_hash: raw_host
                .provenance()
                .commit_summary(chat_wl, WorldlineTick::from_raw(15))
                .unwrap()
                .commit
                .commit_hash,
        },
        director_worldline: BundleWorldlineManifestV1 {
            branch_name: "w_director".to_owned(),
            worldline_id: *dir_wl.as_bytes(),
            warp_id: dir_wid.0,
            genesis_state_root: dir_gen_root,
            tip_frontier_tick: dir_fr.frontier_tick().as_u64(),
            tip_state_root: dir_fr.state().state_root(),
            tip_commit_hash: raw_host
                .provenance()
                .commit_summary(dir_wl, WorldlineTick::from_raw(1))
                .unwrap()
                .commit
                .commit_hash,
        },
        wal_frames: wal.frames().iter().map(from_wf).collect(),
        wal_commits: wal.commits().iter().map(from_wc).collect(),
        acknowledgment_boundary: AcknowledgmentBoundaryV1 {
            wal_store_kind: "in_memory".to_owned(),
            strict_filesystem_sync_claimed: false,
            acknowledged_submission_ids: ack_subs,
            acknowledged_receipt_refs: ack_refs,
            acknowledged_commit_digests: Vec::new(),
        },
        optional_bridge_diagnostics: None,
    };

    let unanchored_pol =
        TrustedVerificationPolicyV1::mint_scene_04_out_of_band(sid, AnchorPolicy::Unanchored)
            .unwrap()
            .to_canonical_cbor()
            .unwrap();
    let rep_p3 = verify_bundle_against_policy(
        &unanchored_pol,
        &same_tick_bundle.to_canonical_cbor().unwrap(),
    );
    assert_eq!(
        rep_p3.checks[5].status, "PASS",
        "Same-tick disjoint-cue unapplied decoy must not fail Check 6: {:?}",
        rep_p3.all_failures
    );
    assert_eq!(
        rep_p3.checks[7].status, "PASS",
        "Same-tick disjoint-cue unapplied decoy must not overwrite Check 8 input binding: {:?}",
        rep_p3.all_failures
    );
    assert!(rep_p3.causal_protocol_verified);

    // Trailing corrupt RuntimeStateDeltaRecorded frame appended AFTER real state_delta_idx must fail Check 2!
    let mut trail_bundle = ref_bundle;
    let orig_frames: Vec<PortableWalFrameV1> = trail_bundle.wal_frames.clone();
    let orig_commits: Vec<PortableWalCommitV1> = trail_bundle.wal_commits.clone();
    let last_tx_idx = orig_commits.len() - 1;
    let mut rebuilt_frames: Vec<WalFrame> = Vec::new();
    let mut rebuilt_commits: Vec<WalTransactionCommit> = Vec::new();
    let mut prev_frame_digest = orig_frames[0].previous_frame_digest;
    let mut prev_commit_digest = orig_commits[0].previous_committed_transaction_digest;
    let mut next_lsn = warp_core::causal_wal::Lsn::from_raw(orig_frames[0].lsn);

    for (tx_idx, orig_commit) in orig_commits.iter().enumerate() {
        let tx_frames: Vec<&PortableWalFrameV1> = orig_frames
            .iter()
            .filter(|f| {
                f.transaction_id == orig_commit.transaction_id
                    && f.lsn >= orig_commit.first_lsn
                    && f.lsn <= orig_commit.last_lsn
            })
            .collect();
        let f0 = tx_frames[0];
        let kind = tk(orig_commit.transaction_kind_code);
        let authority = match kind {
            WalTransactionKind::SubmissionIntake => WalAppendAuthority::SubmissionIntake,
            WalTransactionKind::SchedulerTick => WalAppendAuthority::TrustedScheduler,
            _ => WalAppendAuthority::RuntimeControl,
        };
        let frontier_kind = match kind {
            WalTransactionKind::SubmissionIntake => AffectedFrontierKind::SubmissionQueue,
            _ => AffectedFrontierKind::ReceiptIndex,
        };
        let mut builder = WalTransactionBuilder::new(
            WriterEpochId::from_hash(orig_commit.writer_epoch),
            WalSegmentId::from_raw(f0.segment_id),
            WalTransactionId::from_hash(orig_commit.transaction_id),
            kind,
            authority,
            next_lsn,
            prev_frame_digest,
            prev_commit_digest,
            WalDurabilityMode::Buffered,
            PayloadCodecId::from_hash(f0.payload_codec_id),
            PayloadSchemaId::from_hash(f0.payload_schema_id),
            f0.header_payload_schema_version,
            f0.canonical_encoding_version,
            f0.digest_domain,
        );
        for f in &tx_frames {
            builder
                .push_record(
                    rk(f.header_record_kind_code),
                    f.payload_canonical_bytes.clone(),
                )
                .unwrap();
        }
        if tx_idx == last_tx_idx {
            builder
                .push_record(WalRecordKind::RuntimeStateDeltaRecorded, vec![0xDE; 64])
                .unwrap();
        }
        let committed = builder
            .commit(vec![AffectedFrontier {
                kind: frontier_kind,
                before_digest: [0; 32],
                after_digest: [0x5A; 32],
            }])
            .unwrap();
        prev_frame_digest = committed.frames.last().unwrap().digest();
        next_lsn = warp_core::causal_wal::Lsn::from_raw(committed.commit.last_lsn.as_u64() + 1);
        prev_commit_digest = committed.commit.commit_digest;
        rebuilt_frames.extend(committed.frames);
        rebuilt_commits.push(committed.commit);
    }
    trail_bundle.wal_frames = rebuilt_frames.iter().map(from_wf).collect();
    trail_bundle.wal_commits = rebuilt_commits.iter().map(from_wc).collect();
    trail_bundle.optional_bridge_diagnostics = None;

    let pol_tf = TrustedVerificationPolicyV1::mint_scene_04_out_of_band(
        sid,
        AnchorPolicy::AnchoredWithOrder(PrerequisiteOrder::DueTimeFirst),
    )
    .unwrap()
    .to_canonical_cbor()
    .unwrap();
    let rep_p4 = verify_bundle_against_policy(&pol_tf, &trail_bundle.to_canonical_cbor().unwrap());
    assert_eq!(rep_p4.verdict, VerificationVerdict::Rejected);
    assert_eq!(
        rep_p4.checks[1].status, "FAIL",
        "Trailing SchedulerTick frame must fail Check 2"
    );
}

#[test]
fn p2_5_cli_jsonl_schema_conformance_flag_positions_and_stdout_error_handling() {
    fn validate_schema_node(
        val: &serde_json::Value,
        schema: &serde_json::Value,
        path: &str,
    ) -> Result<(), String> {
        let Some(obj) = schema.as_object() else {
            return Ok(());
        };
        if let Some(const_val) = obj.get("const")
            && val != const_val
        {
            return Err(format!("{path}: expected const {const_val}, got {val}"));
        }
        if let Some(enum_arr) = obj.get("enum").and_then(serde_json::Value::as_array)
            && !enum_arr.contains(val)
        {
            return Err(format!("{path}: {val} not in enum {enum_arr:?}"));
        }
        if let Some(ty) = obj.get("type") {
            let allowed: Vec<&str> = if let Some(s) = ty.as_str() {
                vec![s]
            } else if let Some(arr) = ty.as_array() {
                arr.iter().filter_map(serde_json::Value::as_str).collect()
            } else {
                Vec::new()
            };
            let matches_type = allowed.iter().any(|t| match *t {
                "object" => val.is_object(),
                "array" => val.is_array(),
                "string" => val.is_string(),
                "boolean" => val.is_boolean(),
                "integer" => val.is_i64() || val.is_u64(),
                "number" => val.is_number(),
                "null" => val.is_null(),
                _ => true,
            });
            if !matches_type {
                return Err(format!("{path}: expected type {allowed:?}, got {val}"));
            }
        }
        if let Some(s) = val.as_str() {
            if let Some(min_l) = obj.get("minLength").and_then(serde_json::Value::as_u64)
                && (s.len() as u64) < min_l
            {
                return Err(format!(
                    "{path}: string len {} < minLength {min_l}",
                    s.len()
                ));
            }
            if let Some(max_l) = obj.get("maxLength").and_then(serde_json::Value::as_u64)
                && (s.len() as u64) > max_l
            {
                return Err(format!(
                    "{path}: string len {} > maxLength {max_l}",
                    s.len()
                ));
            }
        }
        if let Some(n) = val.as_i64()
            && let Some(min_v) = obj.get("minimum").and_then(serde_json::Value::as_i64)
            && n < min_v
        {
            return Err(format!("{path}: {n} < minimum {min_v}"));
        }
        if let Some(arr) = val.as_array()
            && let Some(item_schema) = obj.get("items")
        {
            for (idx, item) in arr.iter().enumerate() {
                validate_schema_node(item, item_schema, &format!("{path}[{idx}]"))?;
            }
        }
        if let Some(map) = val.as_object() {
            if let Some(reqs) = obj.get("required").and_then(serde_json::Value::as_array) {
                for r in reqs.iter().filter_map(serde_json::Value::as_str) {
                    if !map.contains_key(r) {
                        return Err(format!("{path}: missing required key '{r}'"));
                    }
                }
            }
            let props = obj.get("properties").and_then(serde_json::Value::as_object);
            let addl = obj.get("additionalProperties");
            for (k, v) in map {
                if let Some(p_map) = props
                    && let Some(sub_schema) = p_map.get(k)
                {
                    validate_schema_node(v, sub_schema, &format!("{path}.{k}"))?;
                    continue;
                }
                if addl == Some(&serde_json::Value::Bool(false)) {
                    return Err(format!("{path}: unexpected additional property '{k}'"));
                }
                if let Some(addl_schema) = addl
                    && addl_schema.is_object()
                {
                    validate_schema_node(v, addl_schema, &format!("{path}.{k}"))?;
                }
            }
        }
        Ok(())
    }

    let verify_bin = env!("CARGO_BIN_EXE_echo-presentation-verify");
    let headless_bin = env!("CARGO_BIN_EXE_headless");
    let schemas_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("schemas");
    let mut schemas_by_id = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(&schemas_dir).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().and_then(|e| e.to_str()) == Some("json") {
            let s: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
            let raw_id = s["$id"].as_str().unwrap();
            let base_id = raw_id.split('/').next().unwrap().to_owned();
            schemas_by_id.insert(base_id, s);
        }
    }
    assert_eq!(schemas_by_id.len(), 8);

    let assert_jsonl_validates = |raw_bytes: &[u8], ctx: &str| -> Vec<serde_json::Value> {
        let rows: Vec<serde_json::Value> = String::from_utf8_lossy(raw_bytes)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert!(!rows.is_empty(), "{ctx}: expected non-empty JSONL");
        for (idx, row) in rows.iter().enumerate() {
            if row.get("$schema").is_some() {
                assert!(
                    row.get("properties").is_some() && row.get("required").is_some(),
                    "{ctx}[{idx}]: emitted schema line missing properties/required"
                );
                continue;
            }
            let sid = row["_schema"]["id"]
                .as_str()
                .unwrap_or_else(|| panic!("{ctx}[{idx}] missing _schema.id: {row}"));
            let schema = schemas_by_id
                .get(sid)
                .unwrap_or_else(|| panic!("{ctx}[{idx}] unknown _schema.id '{sid}'"));
            if let Err(err) = validate_schema_node(row, schema, &format!("{ctx}[{idx}]")) {
                panic!("schema validation failed for {sid}: {err}");
            }
        }
        rows
    };

    // 1. Every line of `headless --all`, `headless --help`, and `headless --bad-flag` validates against `schemas/*.schema.json`!
    let hl_all = Command::new(headless_bin).arg("--all").output().unwrap();
    assert!(hl_all.status.success());
    let hl_lines = assert_jsonl_validates(&hl_all.stdout, "headless --all");
    assert_eq!(hl_lines.len(), 99);

    let hl_help = Command::new(headless_bin).arg("--help").output().unwrap();
    assert!(hl_help.status.success());
    let hl_help_lines = assert_jsonl_validates(&hl_help.stdout, "headless --help");
    assert_eq!(hl_help_lines.len(), 4);

    let hl_err = Command::new(headless_bin)
        .arg("--unknown-bad-flag")
        .output()
        .unwrap();
    assert_eq!(hl_err.status.code(), Some(2));
    assert_jsonl_validates(&hl_err.stderr, "headless error");

    // 2. Leading `--json` before `--help` and subcommand `--help` validate against schemas with subcommand-accurate flags!
    let ver_help = Command::new(verify_bin)
        .args(["--json", "--help"])
        .output()
        .unwrap();
    assert!(ver_help.status.success());
    let ver_help_lines = assert_jsonl_validates(&ver_help.stdout, "verify top-level --help");
    assert_eq!(ver_help_lines.len(), 4);

    let sub_verify_help = Command::new(verify_bin)
        .args(["--json", "verify", "--help"])
        .output()
        .unwrap();
    assert!(sub_verify_help.status.success());
    let sub_verify_lines = assert_jsonl_validates(&sub_verify_help.stdout, "verify --help");
    assert_eq!(sub_verify_lines.len(), 3);
    let verify_flags: Vec<&str> = sub_verify_lines[0]["flags"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert!(verify_flags.contains(&"--policy") && !verify_flags.contains(&"--out"));

    // 3. Real `mint-policy` (including `--director-clock-ms 20000,22000,23600`) and `verify` outputs validate against schemas!
    let tmp_dir = std::env::temp_dir().join(format!("desk-r2-cli-{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let pol_4c = tmp_dir.join("pol-4click.cbor");
    let bun_4c = tmp_dir.join("bun-4click.bundle.cbor");
    let mut reh4 = GateARehearsalSession::start(&RehearseAwardStartRequest {
        session_id: None,
        due_time_ms: None,
        camera_policy_revision: None,
    })
    .unwrap();
    reh4.deliver_evidence(&RehearseAwardDeliverRequest::default())
        .unwrap();
    reh4.advance_time(20_000).unwrap();
    reh4.advance_time(22_000).unwrap();
    reh4.advance_time(23_600).unwrap();
    std::fs::write(&bun_4c, reh4.export_active_bundle_bytes().unwrap()).unwrap();

    let mint_out = Command::new(verify_bin)
        .args([
            "--json",
            "mint-policy",
            "--session-id",
            "gate-a-session-1",
            "--director-clock-ms",
            "20000,22000,23600",
            "--out",
            pol_4c.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(mint_out.status.success());
    assert_jsonl_validates(&mint_out.stdout, "mint-policy 4-click");

    let ver_4c = Command::new(verify_bin)
        .args([
            "verify",
            "--policy",
            pol_4c.to_str().unwrap(),
            "--bundle",
            bun_4c.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ver_4c.status.success());
    let ver_4c_rows = assert_jsonl_validates(&ver_4c.stdout, "verify 4-click");
    assert_eq!(ver_4c_rows[0]["verdict"], "VERIFIED");

    // 4. Empty args, `verify --policy --help` (missing value), and closed stdout (`1>&-`) exit non-zero!
    let empty_out = Command::new(verify_bin).output().unwrap();
    assert_eq!(empty_out.status.code(), Some(2));
    assert_jsonl_validates(&empty_out.stderr, "empty args error");

    let missing_val = Command::new(verify_bin)
        .args(["verify", "--policy", "--help"])
        .output()
        .unwrap();
    assert_eq!(missing_val.status.code(), Some(2));
    assert_jsonl_validates(&missing_val.stderr, "verify --policy --help error");

    #[cfg(unix)]
    {
        // Trigger a genuine non-EPIPE kernel write error (`EFBIG`, os error 27) on stdout via
        // `trap '' XFSZ; ulimit -f 0` redirected to a regular file (Rust's `StdoutRaw` swallows
        // `EBADF`, whereas `EFBIG` / `ENOSPC` / `EIO` propagate through `StdoutLock::write`).
        let tmp_stdout = tmp_dir.join("efbig-stdout.out");
        let efbig_verify = Command::new("sh")
            .args([
                "-c",
                &format!(
                    "trap '' XFSZ; ulimit -f 0; '{}' --help > '{}'",
                    verify_bin,
                    tmp_stdout.display()
                ),
            ])
            .output()
            .unwrap();
        assert_eq!(
            efbig_verify.status.code(),
            Some(1),
            "echo-presentation-verify with EFBIG stdout failure must exit 1"
        );
        let efbig_verify_err = assert_jsonl_validates(&efbig_verify.stderr, "verify EFBIG stderr");
        assert_eq!(efbig_verify_err[0]["code"], "io.stdout_failed");

        let efbig_hl = Command::new("sh")
            .args([
                "-c",
                &format!(
                    "trap '' XFSZ; ulimit -f 0; '{}' --help > '{}'",
                    headless_bin,
                    tmp_stdout.display()
                ),
            ])
            .output()
            .unwrap();
        assert_eq!(
            efbig_hl.status.code(),
            Some(1),
            "headless with EFBIG stdout failure must exit 1"
        );
        let efbig_hl_err = assert_jsonl_validates(&efbig_hl.stderr, "headless EFBIG stderr");
        assert_eq!(efbig_hl_err[0]["code"], "io.stdout_failed");
    }
}

#[test]
fn p2_6_noop_resolve_bids_ordinal_immunity_live_chain_pagination_and_kernel_observe_echo_ticks() {
    // 1. M-F-1 (a): Idle no-op OP_RESOLVE_BIDS cannot spoof Round 2 as ordinal 3
    let sid = "p2-6-noop-resolve-immunity";
    let mut u = build_empty_universe().unwrap();
    let ref_u = build_wallet_walkthrough_universe().unwrap();
    let base_batches = &ref_u.branches["w0"].own_batches;
    for b in &base_batches[..6] {
        u.step_batch(b.clone(), false).unwrap();
    }
    let r2_open = u
        .step_batch(
            InputBatch {
                batch_id: "probe-r2-open".to_owned(),
                worldline_id: "w0".to_owned(),
                logical_time_ms: U64Str(3_600),
                lease_jitter_ms: None,
                submissions: Vec::new(),
            },
            false,
        )
        .unwrap();
    u.step_batch(
        make_bids_batch(
            "probe-r2-bids",
            3_850,
            &r2_open,
            SubmittedBidValue::Score { score_tenths: 95 },
            SubmittedBidValue::Score { score_tenths: 88 },
            SubmittedBidValue::Pass,
        ),
        false,
    )
    .unwrap();
    u.step_batch(
        InputBatch {
            batch_id: "probe-r2-resolve".to_owned(),
            worldline_id: "w0".to_owned(),
            logical_time_ms: U64Str(3_850),
            lease_jitter_ms: Some(U64Str(1_050)),
            submissions: Vec::new(),
        },
        false,
    )
    .unwrap();

    let mut spoof_host = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    let noop_vars = ResolveBidsVars {
        batch_time_ms: 50,
        round_id: "noop-decoy-round".to_owned(),
        recent_message_ids: Vec::new(),
        award_decision_id: "noop-award".to_owned(),
        winner_lease: None,
    };
    let noop_env = IngressEnvelope::local_intent(
        IngressTarget::DefaultWriter {
            worldline_id: spoof_host.chat_worldline_id(),
        },
        make_intent_kind("echo.intent/eint-v1"),
        pack_eint_bytes(OP_RESOLVE_BIDS, &noop_vars).unwrap(),
    );
    spoof_host
        .submit_admit_and_tick_one("w0", noop_env)
        .unwrap();
    let mut r2_ref = None;
    for b in &u.branches["w0"].own_batches {
        let emitted = spoof_host.step_chat_batch_ticketed(b).unwrap();
        if b.batch_id == "probe-r2-resolve" {
            r2_ref = emitted.into_iter().next().map(|p| p.1);
        }
    }
    assert!(
        spoof_host
            .export_ticketed_bound_award(0, "req-scene-04-verify", r2_ref.unwrap())
            .is_err(),
        "No-op OP_RESOLVE_BIDS must not shift Round 2 to ordinal 3!"
    );

    // 2. M-F-1 (b): Earlier rejected forged OP_RESOLVE_BIDS does not break genuine Round 3
    let mut r3_host = TrustedGateA1Host::boot_default_two_worlds(sid).unwrap();
    for b in &base_batches[..15] {
        r3_host.step_chat_batch_ticketed(b).unwrap();
    }
    let forged_vars = ResolveBidsVars {
        batch_time_ms: 8_300,
        round_id: "w0-round-3".to_owned(),
        recent_message_ids: vec!["m4".to_owned(), "m5".to_owned()],
        award_decision_id: "w0-award-3".to_owned(),
        winner_lease: Some((
            "w0-lease-3".to_owned(),
            "agy".to_owned(),
            "w0-round-3-slot-agy".to_owned(),
            1_050,
            9_350,
        )),
    };
    let forged_env = IngressEnvelope::local_intent(
        IngressTarget::DefaultWriter {
            worldline_id: r3_host.chat_worldline_id(),
        },
        make_intent_kind("echo.intent/eint-v1"),
        pack_eint_bytes(OP_RESOLVE_BIDS, &forged_vars).unwrap(),
    );
    r3_host.submit_admit_and_tick_one("w0", forged_env).unwrap();
    let genuine_r3_ref = r3_host.step_chat_batch_ticketed(&base_batches[15]).unwrap()[0].1;
    assert!(
        r3_host
            .export_ticketed_bound_award(0, "req-genuine-r3", genuine_r3_ref)
            .is_ok(),
        "Genuine Round 3 must still resolve as ordinal 3 after an earlier rejected no-op OP_RESOLVE_BIDS!"
    );

    // 3. M-F-5: Live `project_verified_causal_chain` paginates past 32 ticks and skips unapplied decoys
    let mut h34 = TrustedGateA1Host::boot_default_two_worlds("p2-6-34-ticks").unwrap();
    let (_, codex_ref34) = h34.step_scene_04_chat_award_ticketed().unwrap();
    let (honest_b34, award_bytes34) = h34
        .export_ticketed_bound_award(0, "req-34-ticks", codex_ref34)
        .unwrap();
    for step in 1..=32u64 {
        h34.advance_director_time_ticketed(step * 500, step)
            .unwrap();
    }
    let mut decoy34 = honest_b34;
    decoy34.binding.show_revision = "unapplied-decoy-rev".to_owned();
    h34.observe_director_award_ticketed(
        &decoy34.to_canonical_cbor().unwrap(),
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_ref34,
        }],
    )
    .unwrap();
    h34.observe_director_award_with_verified_parent(
        &award_bytes34,
        vec![IngressCausalParent::TickReceipt {
            receipt_ref: codex_ref34,
        }],
    )
    .unwrap();
    h34.advance_director_time_ticketed(23_600, 35).unwrap();
    let chain_34 = h34.project_verified_causal_chain().unwrap();
    assert!(chain_34.focus.is_some());
    assert!(
        chain_34.director_consumer_entry.is_some() && chain_34.rederived_chat_award.is_some(),
        "project_verified_causal_chain must paginate past 32 ticks and skip unapplied decoys!"
    );

    // 4. EjD & EjH: `KernelPort::observe` preserves last committed commit_hash on refusal cut `w0@c19`
    //    and resolves `ObservationAt::Tick(19)` to Echo tick 19 (`w0@c20`) rather than cut index 19 (`tick 18`)!
    let mut kernel = GroupChatKernel::with_scenario("wallet").unwrap();
    let w0_abi = AbiWorldlineId::from_bytes(worldline_bytes("w0"));
    let seek_c18 = pack_eint_bytes(
        APP_OP_SEEK_CUT,
        &SeekCutRequest {
            worldline_id: "w0".to_owned(),
            cut_index: 18,
        },
    )
    .unwrap();
    kernel.dispatch_intent(&seek_c18).unwrap();
    let head_c18 = kernel
        .observe(
            ObservationRequest::builtin_one_shot(
                ObservationCoordinate {
                    worldline_id: w0_abi,
                    at: ObservationAt::Frontier,
                },
                ObservationFrame::CommitBoundary,
                ObservationProjection::Head,
            )
            .unwrap(),
        )
        .unwrap();
    let seek_c19 = pack_eint_bytes(
        APP_OP_SEEK_CUT,
        &SeekCutRequest {
            worldline_id: "w0".to_owned(),
            cut_index: 19,
        },
    )
    .unwrap();
    kernel.dispatch_intent(&seek_c19).unwrap();
    let head_c19 = kernel
        .observe(
            ObservationRequest::builtin_one_shot(
                ObservationCoordinate {
                    worldline_id: w0_abi,
                    at: ObservationAt::Frontier,
                },
                ObservationFrame::CommitBoundary,
                ObservationProjection::Head,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        head_c19.resolved.commit_hash, head_c18.resolved.commit_hash,
        "Refusal-only cut w0@c19 must preserve the last committed Echo commit_hash from tick 18!"
    );

    let tick_19_obs = kernel
        .observe(
            ObservationRequest::builtin_one_shot(
                ObservationCoordinate {
                    worldline_id: w0_abi,
                    at: ObservationAt::Tick {
                        worldline_tick: AbiWorldlineTick(19),
                    },
                },
                ObservationFrame::CommitBoundary,
                ObservationProjection::Head,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        tick_19_obs.resolved.resolved_worldline_tick,
        AbiWorldlineTick(19),
        "ObservationAt::Tick(19) must resolve to committed Echo tick 19 (cut 20), not cut index 19 (tick 18)!"
    );
    if let ObservationPayload::Head { head } = tick_19_obs.payload {
        assert_eq!(head.worldline_tick, AbiWorldlineTick(19));
    } else {
        panic!("expected Head payload");
    }
}
