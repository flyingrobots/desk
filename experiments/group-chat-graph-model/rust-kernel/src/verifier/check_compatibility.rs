//! Checks 1, 2, and 3:
//! - Check 1 (`policy_and_manifest_compatibility`)
//! - Check 2 (`wal_structural_recovery`)
//! - Check 3 (`acknowledgment_evidence` — non-suppressing!)

#![deny(clippy::arithmetic_side_effects)]

use warp_core::TrustedRuntimeHost;

use crate::director::director_warp_id;
use crate::ids::{hex32, worldline_bytes};
use crate::portable_bundle::{
    PINNED_ECHO_REVISION_HEX, PRESENTATION_BUNDLE_SCHEMA_V1, PortableBundleError,
    PresentationEvidenceBundleV1,
};
use crate::schema::room_warp_id;

use super::VERIFICATION_POLICY_SCHEMA_V1;
use super::trusted_policy::TrustedVerificationPolicyV1;
use super::verification_report::{
    VerificationReportV1, append_remaining_not_run, push_check_pass, record_check_issue,
};

const CHECK_1: &str = "policy_and_manifest_compatibility";
const CHECK_2: &str = "wal_structural_recovery";
const CHECK_3: &str = "acknowledgment_evidence";

fn fail_check_1(
    report: &mut VerificationReportV1,
    status: &str,
    field: &str,
    expected: impl Into<String>,
    observed: impl Into<String>,
    detail: impl Into<String>,
) -> Option<(
    TrustedVerificationPolicyV1,
    PresentationEvidenceBundleV1,
    TrustedRuntimeHost,
)> {
    record_check_issue(report, status, 1, CHECK_1, field, expected, observed, detail);
    append_remaining_not_run(
        report,
        2,
        "prerequisite policy_and_manifest_compatibility did not pass",
    );
    None
}

#[expect(
    clippy::too_many_lines,
    reason = "sequentially validates every Check 1 policy field, Check 2 WAL structural boundary, and Check 3 ACK posture"
)]
pub(super) fn run_checks_1_to_3(
    policy_bytes: &[u8],
    bundle_bytes: &[u8],
    report: &mut VerificationReportV1,
) -> Option<(
    TrustedVerificationPolicyV1,
    PresentationEvidenceBundleV1,
    TrustedRuntimeHost,
)> {
    // =========================================================================
    // CHECK 1: Policy & Manifest Compatibility (strips optional bridge diagnostics!)
    // =========================================================================
    let policy = match TrustedVerificationPolicyV1::from_canonical_cbor(policy_bytes) {
        Ok(p) => p,
        Err(err) => {
            return fail_check_1(
                report,
                "FAIL",
                "policy_cbor",
                "valid canonical TrustedVerificationPolicyV1",
                "decode_error",
                format!("policy decode failed: {err}"),
            );
        }
    };
    if policy.schema_version != VERIFICATION_POLICY_SCHEMA_V1 {
        return fail_check_1(
            report,
            "UNSUPPORTED",
            "policy.schema_version",
            VERIFICATION_POLICY_SCHEMA_V1,
            policy.schema_version,
            "unsupported verification policy schema version",
        );
    }
    if policy.expected_echo_revision != PINNED_ECHO_REVISION_HEX {
        return fail_check_1(
            report,
            "UNSUPPORTED",
            "policy.expected_echo_revision",
            PINNED_ECHO_REVISION_HEX,
            policy.expected_echo_revision,
            "unsupported Echo revision in policy",
        );
    }

    let raw_bundle = match PresentationEvidenceBundleV1::from_canonical_cbor(bundle_bytes) {
        Ok(b) => b,
        Err(PortableBundleError::UnsupportedSchemaVersion(v)) => {
            return fail_check_1(
                report,
                "UNSUPPORTED",
                "bundle.schema_version",
                PRESENTATION_BUNDLE_SCHEMA_V1,
                v,
                "unsupported bundle schema version",
            );
        }
        Err(err) => {
            return fail_check_1(
                report,
                "FAIL",
                "bundle_cbor",
                "valid canonical PresentationEvidenceBundleV1",
                format!("{err:?}"),
                format!("bundle decode failed: {err}"),
            );
        }
    };
    if raw_bundle.schema_version != PRESENTATION_BUNDLE_SCHEMA_V1 {
        return fail_check_1(
            report,
            "UNSUPPORTED",
            "bundle.schema_version",
            PRESENTATION_BUNDLE_SCHEMA_V1,
            raw_bundle.schema_version,
            "unsupported bundle schema version",
        );
    }
    if raw_bundle.echo_revision != policy.expected_echo_revision {
        return fail_check_1(
            report,
            "UNSUPPORTED",
            "bundle.echo_revision",
            policy.expected_echo_revision,
            raw_bundle.echo_revision,
            "bundle Echo revision incompatible with policy",
        );
    }

    // Strip optional bridge diagnostics BEFORE any semantic check!
    report.bridge_diagnostics_stripped = raw_bundle.optional_bridge_diagnostics.is_some();
    let bundle = raw_bundle.without_bridge_diagnostics();
    let stripped_bytes = match bundle.to_canonical_cbor() {
        Ok(b) => b,
        Err(err) => {
            return fail_check_1(
                report,
                "FAIL",
                "stripped_bundle_cbor",
                "canonical cbor",
                format!("{err:?}"),
                "failed to re-encode stripped bundle",
            );
        }
    };

    for (field, exp, obs) in [
        (
            "room_id",
            policy.expected_room_id.as_str(),
            bundle.room_id.as_str(),
        ),
        (
            "chat_worldline.branch_name",
            policy.expected_subject_branch.as_str(),
            bundle.chat_worldline.branch_name.as_str(),
        ),
        (
            "director_worldline.branch_name",
            policy.expected_director_branch.as_str(),
            bundle.director_worldline.branch_name.as_str(),
        ),
        (
            "director_config.show_revision",
            policy.expected_show_revision.as_str(),
            bundle.director_config.show_revision.as_str(),
        ),
        (
            "director_config.cue_id",
            policy.expected_cue_id.as_str(),
            bundle.director_config.cue_id.as_str(),
        ),
        (
            "chat_package.package_name",
            policy.expected_chat_package.package_name.as_str(),
            bundle.chat_package.package_name.as_str(),
        ),
        (
            "chat_package.package_version",
            policy.expected_chat_package.package_version.as_str(),
            bundle.chat_package.package_version.as_str(),
        ),
        (
            "chat_package.schema_sha256_hex",
            policy.expected_chat_package.schema_sha256_hex.as_str(),
            bundle.chat_package.schema_sha256_hex.as_str(),
        ),
        (
            "chat_package.artifact_hash_hex",
            policy.expected_chat_package.artifact_hash_hex.as_str(),
            bundle.chat_package.artifact_hash_hex.as_str(),
        ),
        (
            "chat_package.package_id_hex",
            policy.expected_chat_package.package_id_hex.as_str(),
            bundle.chat_package.package_id_hex.as_str(),
        ),
        (
            "director_package.package_name",
            policy.expected_director_package.package_name.as_str(),
            bundle.director_package.package_name.as_str(),
        ),
        (
            "director_package.package_version",
            policy.expected_director_package.package_version.as_str(),
            bundle.director_package.package_version.as_str(),
        ),
        (
            "director_package.schema_sha256_hex",
            policy.expected_director_package.schema_sha256_hex.as_str(),
            bundle.director_package.schema_sha256_hex.as_str(),
        ),
        (
            "director_package.artifact_hash_hex",
            policy.expected_director_package.artifact_hash_hex.as_str(),
            bundle.director_package.artifact_hash_hex.as_str(),
        ),
        (
            "director_package.package_id_hex",
            policy.expected_director_package.package_id_hex.as_str(),
            bundle.director_package.package_id_hex.as_str(),
        ),
        (
            "selector.room_id",
            policy.selector.room_id.as_str(),
            bundle.director_config.selector.room_id.as_str(),
        ),
    ] {
        if exp != obs {
            return fail_check_1(
                report,
                "FAIL",
                field,
                exp,
                obs,
                format!("bundle {field} disagreed with external policy"),
            );
        }
    }

    let expected_chat_wl_bytes = worldline_bytes(&policy.expected_subject_branch);
    if bundle.chat_worldline.worldline_id != expected_chat_wl_bytes {
        return fail_check_1(
            report,
            "FAIL",
            "chat_worldline.worldline_id",
            hex32(&expected_chat_wl_bytes),
            hex32(&bundle.chat_worldline.worldline_id),
            "W_chat worldline_id disagreed with policy subject branch",
        );
    }
    let expected_dir_wl_bytes = worldline_bytes(&policy.expected_director_branch);
    if bundle.director_worldline.worldline_id != expected_dir_wl_bytes {
        return fail_check_1(
            report,
            "FAIL",
            "director_worldline.worldline_id",
            hex32(&expected_dir_wl_bytes),
            hex32(&bundle.director_worldline.worldline_id),
            "W_director worldline_id disagreed with policy director branch",
        );
    }
    let expected_chat_warp = room_warp_id(&policy.expected_room_id).0;
    if bundle.chat_worldline.warp_id != expected_chat_warp {
        return fail_check_1(
            report,
            "FAIL",
            "chat_worldline.warp_id",
            hex32(&expected_chat_warp),
            hex32(&bundle.chat_worldline.warp_id),
            "W_chat warp_id disagreed with canonical room_warp_id",
        );
    }
    let expected_dir_warp = director_warp_id(&bundle.director_config.session_id).0;
    if bundle.director_worldline.warp_id != expected_dir_warp {
        return fail_check_1(
            report,
            "FAIL",
            "director_worldline.warp_id",
            hex32(&expected_dir_warp),
            hex32(&bundle.director_worldline.warp_id),
            "W_director warp_id disagreed with canonical director_warp_id",
        );
    }
    if bundle.floor_policy != policy.expected_floor_policy {
        return fail_check_1(
            report,
            "FAIL",
            "floor_policy",
            format!("{:?}", policy.expected_floor_policy),
            format!("{:?}", bundle.floor_policy),
            "bundle floor_policy disagreed with external policy",
        );
    }
    if bundle.chat_worldline.genesis_state_root != policy.expected_chat_genesis_root {
        return fail_check_1(
            report,
            "FAIL",
            "chat_worldline.genesis_state_root",
            hex32(&policy.expected_chat_genesis_root),
            hex32(&bundle.chat_worldline.genesis_state_root),
            "W_chat genesis_state_root disagreed with external policy",
        );
    }
    if bundle.director_worldline.genesis_state_root != policy.expected_director_genesis_root {
        return fail_check_1(
            report,
            "FAIL",
            "director_worldline.genesis_state_root",
            hex32(&policy.expected_director_genesis_root),
            hex32(&bundle.director_worldline.genesis_state_root),
            "W_director genesis_state_root disagreed with external policy",
        );
    }
    if bundle.director_config.due_time_ms != policy.expected_due_time_ms {
        return fail_check_1(
            report,
            "FAIL",
            "director_config.due_time_ms",
            policy.expected_due_time_ms.to_string(),
            bundle.director_config.due_time_ms.to_string(),
            "director cue due_time_ms disagreed with external policy",
        );
    }
    if bundle.director_config.selector.resolved_bid_round_ordinal
        != policy.selector.resolved_bid_round_ordinal
    {
        return fail_check_1(
            report,
            "FAIL",
            "selector.resolved_bid_round_ordinal",
            policy.selector.resolved_bid_round_ordinal.to_string(),
            bundle
                .director_config
                .selector
                .resolved_bid_round_ordinal
                .to_string(),
            "director round selector ordinal disagreed with external policy",
        );
    }
    if bundle
        .director_config
        .selector
        .expected_consecutive_bots_before
        != policy.selector.expected_consecutive_bots_before
    {
        return fail_check_1(
            report,
            "FAIL",
            "selector.expected_consecutive_bots_before",
            policy.selector.expected_consecutive_bots_before.to_string(),
            bundle
                .director_config
                .selector
                .expected_consecutive_bots_before
                .to_string(),
            "director round selector consecutive-bots precondition disagreed with external policy",
        );
    }

    push_check_pass(
        report,
        1,
        CHECK_1,
        "pinned contract packages, genesis roots, cue window, and round selector match external policy",
    );

    // =========================================================================
    // CHECK 2: Original-WAL Structural & Retained Material Recovery
    // =========================================================================
    let outcome = match PresentationEvidenceBundleV1::decode_and_recover_split_ack(&stripped_bytes)
    {
        Ok(ok) => ok,
        Err(PortableBundleError::MissingRetainedMaterial { coordinate, detail }) => {
            record_check_issue(
                report,
                "INCOMPLETE",
                2,
                CHECK_2,
                "retained_wal_material",
                coordinate,
                "missing_or_digest_truncated",
                detail,
            );
            append_remaining_not_run(
                report,
                3,
                "prerequisite wal_structural_recovery incomplete due to missing retained WAL material",
            );
            return None;
        }
        Err(PortableBundleError::ManifestTipMismatch {
            worldline,
            field,
            manifest_value,
            recovered_value,
        }) => {
            record_check_issue(
                report,
                "FAIL",
                2,
                CHECK_2,
                &format!("{worldline}.{field}"),
                recovered_value,
                manifest_value,
                format!("bundle manifest {worldline}.{field} disagreed with WAL-recovered provenance"),
            );
            append_remaining_not_run(
                report,
                3,
                "prerequisite wal_structural_recovery failed on manifest-vs-WAL tip mismatch",
            );
            return None;
        }
        Err(PortableBundleError::UnsupportedSchemaVersion(v)) => {
            record_check_issue(
                report,
                "UNSUPPORTED",
                2,
                CHECK_2,
                "bundle.schema_or_revision",
                PINNED_ECHO_REVISION_HEX,
                v,
                "unsupported bundle schema or Echo revision",
            );
            append_remaining_not_run(
                report,
                3,
                "prerequisite wal_structural_recovery unsupported",
            );
            return None;
        }
        Err(err) => {
            record_check_issue(
                report,
                "FAIL",
                2,
                CHECK_2,
                "wal_recovery",
                "valid WAL frames, LSN continuity, commit chain, and Clean tail posture",
                format!("{err:?}"),
                err.to_string(),
            );
            append_remaining_not_run(report, 3, "prerequisite wal_structural_recovery failed");
            return None;
        }
    };

    push_check_pass(
        report,
        2,
        CHECK_2,
        format!(
            "recovered {} WAL frames across {} committed markers with Clean tail posture and zero rule reexecution",
            outcome.portability_report.wal_structural_validity.frame_count,
            outcome
                .portability_report
                .wal_structural_validity
                .committed_transaction_count
        ),
    );

    // =========================================================================
    // CHECK 3: Separated 5-Posture Acknowledgment Evidence (NON-SUPPRESSING!)
    // =========================================================================
    let ack = outcome.portability_report.acknowledgment_coverage.clone();
    report.acknowledgment_evidence = Some(ack.clone());
    match outcome.ack_issue {
        None => {
            push_check_pass(
                report,
                3,
                CHECK_3,
                format!(
                    "producer handles cover {} submissions & {} receipts (independent_commit_ack={}, storage={})",
                    ack.acknowledged_submission_count,
                    ack.acknowledged_receipt_count,
                    ack.independent_commit_ack_status,
                    ack.durable_storage_posture
                ),
            );
        }
        Some(PortableBundleError::AbsentAcknowledgmentTestimony(detail)) => {
            record_check_issue(
                report,
                "INCOMPLETE",
                3,
                CHECK_3,
                "acknowledgment_boundary",
                "producer submission/receipt handles covering non-empty WAL",
                "absent",
                detail,
            );
        }
        Some(PortableBundleError::UnacknowledgedCommitMarker {
            commit_index,
            commit_digest_hex,
        }) => {
            record_check_issue(
                report,
                "FAIL",
                3,
                CHECK_3,
                "acknowledgment_boundary.acknowledged_commit_digests",
                commit_digest_hex,
                format!("unacknowledged_at_commit_index_{commit_index}"),
                format!("committed WAL marker #{commit_index} was omitted from acknowledged_commit_digests"),
            );
        }
        Some(err) => {
            record_check_issue(
                report,
                "FAIL",
                3,
                CHECK_3,
                "acknowledgment_boundary",
                "consistent producer submission and receipt handles covering WAL",
                format!("{err:?}"),
                err.to_string(),
            );
        }
    }

    Some((policy, bundle, outcome.restored_host))
}
