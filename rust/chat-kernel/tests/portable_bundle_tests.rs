//! Integration tests for `T7` (`flyingrobots/desk#132`, Gate A.1 `A.1.6`):
//! - Portable `PresentationEvidenceBundleV1` canonical CBOR export and cross-instance read-only recovery
//! - Explicit separation of all 4 portability properties:
//!   (1) WAL structural validity,
//!   (2) acknowledgment coverage (`RecoveryTailPosture::Clean` != commit ACK proof),
//!   (3) semantic evidence recovery directly from original WAL frames (zero simulation re-execution),
//!   (4) resumable writer recovery posture + minimal crate-private seam reproducer
//! - Fail-closed rejection of oversized, malformed, corrupted checksum, LSN-gapped, uncommitted-tail,
//!   unacknowledged-commit, duplicated-frame, reordered-frame, tampered-parent, and wrong-schema inputs.

#![cfg(feature = "demo-kernel")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code fails loudly"
)]

use desk_chat_kernel::portable_bundle::{
    BridgeDiagnosticsSectionV1, MAX_PRESENTATION_BUNDLE_BYTES, PortableBundleError,
    PresentationEvidenceBundleV1, build_honest_scene_04_bundle_bytes,
};
use desk_chat_kernel::trusted_host::TrustedGateA1Host;
use warp_core::{IngressCausalParent, RuntimeError};

#[test]
fn export_and_recover_honest_scene_04_bundle_reports_all_four_properties_distinctly() {
    let mut producer = TrustedGateA1Host::boot_default_two_worlds("a1-6-honest").unwrap();
    let (_, award_ref) = producer.step_scene_04_chat_award_ticketed().unwrap();
    let (_, award_bytes) = producer
        .export_ticketed_bound_award(0, "req-scene-04-bundle", award_ref)
        .unwrap();
    producer
        .observe_director_award_with_verified_parent(
            &award_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )
        .unwrap();
    producer.advance_director_time_ticketed(23_600, 2).unwrap();

    let bundle_with_diag = PresentationEvidenceBundleV1::export_from_trusted_host(
        &producer,
        Some(BridgeDiagnosticsSectionV1 {
            delivery_summary: "1 courier delivery".to_owned(),
            delivery_attempt_count: 1,
        }),
    )
    .expect("honest bundle export must succeed");
    let cbor_with_diag = bundle_with_diag.to_canonical_cbor().unwrap();

    // Drop producer completely to prove zero shared memory!
    drop(producer);

    let (_restored_host, report_a) =
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&cbor_with_diag)
            .expect("fresh cross-instance recovery must succeed");

    assert!(report_a.bridge_diagnostics_present);
    assert!(report_a.wal_structural_validity.valid);
    assert_eq!(report_a.wal_structural_validity.tail_posture, "Clean");
    assert!(report_a.wal_structural_validity.frame_count > 30);
    assert!(report_a.wal_structural_validity.committed_transaction_count >= 18);

    assert!(
        report_a
            .acknowledgment_coverage
            .producer_handles_cover_submissions_and_receipts
    );
    assert!(
        !report_a
            .acknowledgment_coverage
            .independent_commit_ack_established
    );
    assert_eq!(
        report_a
            .acknowledgment_coverage
            .independent_commit_ack_status,
        "unknown_in_public_api"
    );
    assert_eq!(
        report_a
            .acknowledgment_coverage
            .producer_reported_commit_digest_count,
        0
    );
    assert!(
        report_a
            .acknowledgment_coverage
            .tail_posture_alone_insufficient
    );
    assert!(
        !report_a
            .acknowledgment_coverage
            .strict_filesystem_sync_claimed
    );
    assert_eq!(
        report_a.acknowledgment_coverage.committed_transaction_count,
        report_a.wal_structural_validity.committed_transaction_count
    );

    assert!(
        report_a
            .semantic_evidence_recovery
            .recovered_from_original_wal
    );
    assert!(
        !report_a
            .semantic_evidence_recovery
            .simulation_rules_reexecuted
    );
    assert_eq!(
        report_a
            .semantic_evidence_recovery
            .recovered_chat_frontier_tick
            .0,
        16
    );
    assert_eq!(
        report_a
            .semantic_evidence_recovery
            .recovered_director_frontier_tick
            .0,
        2
    );
    assert_eq!(
        report_a
            .semantic_evidence_recovery
            .causal_history_completeness,
        "Established"
    );
    let focus = report_a
        .semantic_evidence_recovery
        .recovered_causal_chain
        .focus
        .as_ref()
        .unwrap();
    assert_eq!(focus.lease_id, "w0-lease-3");
    assert_eq!(focus.winner_agent_id, "codex");

    assert_eq!(
        report_a.resumable_writer_recovery.posture,
        "out_of_scope_read_only_verifier"
    );
    assert_eq!(
        report_a
            .resumable_writer_recovery
            .unestablished_writer_worldline_count,
        2
    );

    // Deleting optional bridge diagnostics MUST produce identical 4-property semantic & structural results!
    let stripped_cbor = bundle_with_diag
        .without_bridge_diagnostics()
        .to_canonical_cbor()
        .unwrap();
    let (_, report_b) =
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&stripped_cbor).unwrap();
    assert!(!report_b.bridge_diagnostics_present);
    assert_eq!(
        report_a.wal_structural_validity,
        report_b.wal_structural_validity
    );
    assert_eq!(
        report_a.acknowledgment_coverage,
        report_b.acknowledgment_coverage
    );
    assert_eq!(
        report_a.semantic_evidence_recovery,
        report_b.semantic_evidence_recovery
    );
    assert_eq!(
        report_a.resumable_writer_recovery,
        report_b.resumable_writer_recovery
    );
}

#[test]
fn clean_tail_posture_with_unacknowledged_commit_marker_fails_ack_coverage_distinctly() {
    // Oracle: Amendment 3 — `RecoveryTailPosture::Clean` only proves absence of uncommitted tail frames,
    // NOT that every commit marker in `wal.commits()` was acknowledged/synced!
    let honest_bytes = build_honest_scene_04_bundle_bytes().unwrap();
    let mut bundle = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();

    // Keep all frames and all commit markers intact (so `RecoveryTailPosture::Clean` holds 100%!),
    // populate producer-reported commit digests with all but the final commit marker to simulate a deferred/failed sync.
    bundle.acknowledgment_boundary.acknowledged_commit_digests =
        bundle.wal_commits.iter().map(|c| c.commit_digest).collect();
    let unacked_digest = bundle
        .acknowledgment_boundary
        .acknowledged_commit_digests
        .pop()
        .expect("non-empty acknowledged commits");
    let mutated_bytes = bundle.to_canonical_cbor().unwrap();

    let err = match PresentationEvidenceBundleV1::decode_and_recover_read_only(&mutated_bytes) {
        Err(e) => e,
        Ok((_, rep)) => {
            panic!("unacknowledged commit marker with Clean tail must fail closed, got {rep:?}")
        }
    };
    assert!(
        matches!(
            err,
            PortableBundleError::UnacknowledgedCommitMarker {
                ref commit_digest_hex,
                ..
            } if commit_digest_hex == &hex::encode(unacked_digest)
        ),
        "expected UnacknowledgedCommitMarker, got {err:?}"
    );
}

#[test]
fn minimal_reproducer_pins_crate_private_writer_resumption_seam_without_modifying_echo() {
    // Oracle: Amendment 4 — Document and prove empirically why read-only cross-instance recovery
    // succeeds 100% publicly while resumable writer admission on the restored host is gated by
    // `pub(crate) fn WorldlineRuntime::attest_complete_witnessed_submissions`.
    let honest_bytes = build_honest_scene_04_bundle_bytes().unwrap();
    let (mut restored_host, report) =
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&honest_bytes).unwrap();

    // 1. Read-only causal inspection succeeds completely across both worldlines!
    assert!(
        report
            .semantic_evidence_recovery
            .recovered_from_original_wal
    );
    assert_eq!(
        restored_host
            .runtime()
            .admission_coverage_unestablished()
            .len(),
        2
    );

    // 2. Attempting writer resumption (`submit_intent`) on the restored host fails closed with
    // `RuntimeError::AdmissionCoverageUnestablished` because `attest_complete_witnessed_submissions`
    // is `pub(crate)` inside `warp-core` `845b531`!
    let chat_wl = restored_host.runtime().admission_coverage_unestablished()[0];
    let probe_env = warp_core::IngressEnvelope::local_intent(
        warp_core::IngressTarget::DefaultWriter {
            worldline_id: chat_wl,
        },
        warp_core::make_intent_kind("echo.intent/eint-v1"),
        echo_wasm_abi::pack_intent_v1(0x4348_0002, &[0xa0]).unwrap(),
    );
    let writer_err = restored_host
        .app()
        .submit_intent(probe_env)
        .expect_err("writer resumption without pub(crate) attestation must fail closed");
    assert!(
        matches!(
            writer_err,
            RuntimeError::AdmissionCoverageUnestablished { .. }
        ),
        "expected RuntimeError::AdmissionCoverageUnestablished, got {writer_err:?}"
    );
}

#[test]
fn fails_closed_on_oversized_checksum_lsn_gap_tail_reordered_duplicated_truncated_and_wrong_schema()
{
    let honest_bytes = build_honest_scene_04_bundle_bytes().unwrap();

    // 1. Oversized input rejected before decoding
    let oversized = vec![0u8; MAX_PRESENTATION_BUNDLE_BYTES + 1];
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&oversized),
        Err(PortableBundleError::BundleTooLarge { .. })
    ));

    // 2. Unsupported schema version
    let mut bad_schema = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    bad_schema.schema_version = "desk.exp.presentation_bundle/v999".to_owned();
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &bad_schema.to_canonical_cbor().unwrap()
        ),
        Err(PortableBundleError::UnsupportedSchemaVersion(_))
    ));

    // 3. Corrupted frame header checksum (proves `WalFrame { header, payload, trailer }` preserves checksums!)
    let mut bad_hdr = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    bad_hdr.wal_frames[0].header_checksum ^= 0xDEAD_BEEF;
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &bad_hdr.to_canonical_cbor().unwrap()
        ),
        Err(PortableBundleError::WalStructuralInvalid(_))
    ));

    // 4. Corrupted frame trailer checksum
    let mut bad_trl = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    bad_trl.wal_frames[2].frame_checksum ^= 0x00FF_00FF;
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &bad_trl.to_canonical_cbor().unwrap()
        ),
        Err(PortableBundleError::WalStructuralInvalid(_))
    ));

    // 5. LSN gap (missing intermediate frame)
    let mut lsn_gap = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    lsn_gap.wal_frames.remove(1);
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &lsn_gap.to_canonical_cbor().unwrap()
        ),
        Err(PortableBundleError::WalStructuralInvalid(_))
    ));

    // 6. Duplicated frame
    let mut dup_frame = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    let cloned = dup_frame.wal_frames[0].clone();
    dup_frame.wal_frames.push(cloned);
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &dup_frame.to_canonical_cbor().unwrap()
        ),
        Err(PortableBundleError::WalStructuralInvalid(_))
    ));

    // 7. Reordered frames (out-of-order LSN sequence in bundle)
    let mut reordered = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    reordered.wal_frames.swap(0, 1);
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &reordered.to_canonical_cbor().unwrap()
        ),
        Err(PortableBundleError::WalStructuralInvalid(_))
    ));

    // 8. Uncommitted tail frames (last commit marker missing while its frames remain)
    let mut uncomm_tail = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    uncomm_tail.wal_commits.pop();
    uncomm_tail
        .acknowledgment_boundary
        .acknowledged_commit_digests
        .pop();
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &uncomm_tail.to_canonical_cbor().unwrap()
        ),
        Err(PortableBundleError::WalStructuralInvalid(_))
    ));

    // 9. Truncated CBOR byte stream & trailing garbage byte
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &honest_bytes[..honest_bytes.len() / 2]
        ),
        Err(PortableBundleError::CanonicalCodec(_))
    ));
    let mut trailing = honest_bytes.clone();
    trailing.push(0x00);
    assert!(matches!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&trailing),
        Err(PortableBundleError::CanonicalCodec(_))
    ));
}

#[test]
fn recovers_browser_exported_honest_bundle_file_in_native_rust_when_present() {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let exp_root = manifest_dir
        .parent()
        .and_then(std::path::Path::parent)
        .unwrap()
        .join("experiments")
        .join("group-chat-graph-model");
    let run_manifest_path = exp_root.join("traces").join("verify-run-manifest.json");
    let bundle_path = exp_root
        .join("traces")
        .join("bundles")
        .join("honest.bundle.cbor");
    let require_fixtures = std::env::var("REQUIRE_BROWSER_FIXTURES").as_deref() == Ok("1");
    if !require_fixtures && !run_manifest_path.exists() {
        return;
    }
    assert!(
        bundle_path.is_file() && run_manifest_path.is_file(),
        "REQUIRE_BROWSER_FIXTURES=1 requires fresh traces/bundles/honest.bundle.cbor and traces/verify-run-manifest.json"
    );
    let browser_bytes = std::fs::read(&bundle_path).unwrap();
    let native_bytes = build_honest_scene_04_bundle_bytes().unwrap();
    assert_eq!(
        browser_bytes, native_bytes,
        "Browser-WASM exported canonical CBOR bundle must be byte-for-byte identical to native Rust"
    );
    let (_, rep) =
        PresentationEvidenceBundleV1::decode_and_recover_read_only(&browser_bytes).unwrap();
    assert!(rep.wal_structural_validity.valid);
    assert!(
        rep.acknowledgment_coverage
            .producer_handles_cover_submissions_and_receipts
    );
    assert!(rep.semantic_evidence_recovery.recovered_from_original_wal);
}

#[test]
fn p5_rejects_fake_strict_fsync_superset_ack_digests_and_lying_focus_in_public_recovery() {
    let honest_bytes = build_honest_scene_04_bundle_bytes().unwrap();

    // 1. Fake `strict_filesystem_sync_claimed = true` on in-memory Buffered WAL -> fail closed!
    let mut fake_fsync = PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    fake_fsync
        .acknowledgment_boundary
        .strict_filesystem_sync_claimed = true;
    assert!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &fake_fsync.to_canonical_cbor().unwrap()
        )
        .is_err(),
        "Buffered in-memory WAL claiming strict_filesystem_sync_claimed=true must fail closed"
    );

    // 2. Proper superset phantom ACK commit digest -> fail closed!
    let mut superset_ack =
        PresentationEvidenceBundleV1::from_canonical_cbor(&honest_bytes).unwrap();
    superset_ack
        .acknowledgment_boundary
        .acknowledged_commit_digests = superset_ack
        .wal_commits
        .iter()
        .map(|c| c.commit_digest)
        .collect();
    superset_ack
        .acknowledgment_boundary
        .acknowledged_commit_digests
        .push([0xAA; 32]);
    assert!(
        PresentationEvidenceBundleV1::decode_and_recover_read_only(
            &superset_ack.to_canonical_cbor().unwrap()
        )
        .is_err(),
        "Phantom superset ACK commit digest must fail closed"
    );

    // 3. Public `decode_and_recover_read_only` must reject permissive lying bundle where focus winner != derived award winner!
    #[cfg(feature = "test-fault-harness")]
    {
        let lying_bytes =
            desk_chat_kernel::fault_bridge::build_permissive_lying_bundle_for_verifier_test(
                "p5-lying-recovery",
            )
            .unwrap();
        assert!(
            PresentationEvidenceBundleV1::decode_and_recover_read_only(&lying_bytes).is_err(),
            "Public decode_and_recover_read_only must fail closed when focus winner contradicts rederived chat award!"
        );
    }
}

#[test]
fn p11_rejects_extra_canonical_cbor_map_field_and_trailing_valid_cbor_null() {
    use echo_edict_canonical::{
        CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1,
    };
    let honest_bytes = build_honest_scene_04_bundle_bytes().unwrap();

    let mut val = decode_canonical_cbor_v1(&honest_bytes).unwrap();
    if let CanonicalValueV1::Map(ref mut entries) = val {
        entries.push((
            CanonicalValueV1::Text("zz_injected_extra_field".to_owned()),
            CanonicalValueV1::Text("smuggled".to_owned()),
        ));
        entries.sort_by(|(ka, _), (kb, _)| {
            let ba = encode_canonical_cbor_v1(ka).unwrap();
            let bb = encode_canonical_cbor_v1(kb).unwrap();
            ba.len().cmp(&bb.len()).then_with(|| ba.cmp(&bb))
        });
    }
    let extra_field_cbor = encode_canonical_cbor_v1(&val).unwrap();
    assert!(
        PresentationEvidenceBundleV1::from_canonical_cbor(&extra_field_cbor).is_err(),
        "Extra unknown CBOR map field must be rejected by canonical round-trip check"
    );

    let mut trailing_null = honest_bytes;
    trailing_null.push(0xf6);
    assert!(
        PresentationEvidenceBundleV1::from_canonical_cbor(&trailing_null).is_err(),
        "Trailing valid CBOR null byte (0xf6) must be rejected"
    );
}
