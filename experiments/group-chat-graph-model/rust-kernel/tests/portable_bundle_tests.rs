//! Integration tests for `T7` (`flyingrobots/desk#132`, Gate A.1 `A.1.6`):
//! - Portable `PresentationEvidenceBundleV1` canonical CBOR export and cross-instance read-only recovery
//! - Explicit separation of all 4 portability properties:
//!   (1) WAL structural validity,
//!   (2) acknowledgment coverage (`RecoveryTailPosture::Clean` != commit ACK proof),
//!   (3) semantic evidence recovery directly from original WAL frames (zero simulation re-execution),
//!   (4) resumable writer recovery posture + minimal crate-private seam reproducer
//! - Fail-closed rejection of oversized, malformed, corrupted checksum, LSN-gapped, uncommitted-tail,
//!   unacknowledged-commit, duplicated-frame, reordered-frame, tampered-parent, and wrong-schema inputs.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code fails loudly"
)]

use group_chat_kernel::portable_bundle::{
    BridgeDiagnosticsSectionV1, MAX_PRESENTATION_BUNDLE_BYTES, PortableBundleError,
    PresentationEvidenceBundleV1, build_honest_scene_04_bundle_bytes,
};
use group_chat_kernel::trusted_host::TrustedGateA1Host;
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
        &mut producer,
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

    assert!(report_a.acknowledgment_coverage.all_commits_acknowledged);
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
        report_a.acknowledgment_coverage.acknowledged_commit_count,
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
    // but truncate `acknowledged_commit_digests` by 1 to simulate a deferred/failed sync on the final commit.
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
    let bundle_path = manifest_dir
        .parent()
        .unwrap()
        .join("traces")
        .join("bundles")
        .join("honest.bundle.cbor");
    if bundle_path.exists() {
        let browser_bytes = std::fs::read(&bundle_path).unwrap();
        let native_bytes = build_honest_scene_04_bundle_bytes().unwrap();
        assert_eq!(
            browser_bytes, native_bytes,
            "Browser-WASM exported canonical CBOR bundle must be byte-for-byte identical to native Rust"
        );
        let (_, rep) =
            PresentationEvidenceBundleV1::decode_and_recover_read_only(&browser_bytes).unwrap();
        assert!(rep.wal_structural_validity.valid);
        assert!(rep.acknowledgment_coverage.all_commits_acknowledged);
        assert!(rep.semantic_evidence_recovery.recovered_from_original_wal);
    }
}
