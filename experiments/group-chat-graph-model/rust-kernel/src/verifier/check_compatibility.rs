//! Check 1 (policy and manifest compatibility) and Check 2 (original-WAL recovery & ACK coverage).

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
    VerificationCheckResultV1, VerificationReportV1, VerificationVerdict, fail_report,
};

#[expect(
    clippy::too_many_lines,
    reason = "sequentially validates every Check 1 policy field and Check 2 WAL portability boundary"
)]
pub(super) fn run_checks_1_and_2(
    policy_bytes: &[u8],
    bundle_bytes: &[u8],
    report: &mut VerificationReportV1,
) -> Result<
    (
        TrustedVerificationPolicyV1,
        PresentationEvidenceBundleV1,
        TrustedRuntimeHost,
    ),
    Box<VerificationReportV1>,
> {
    // =========================================================================
    // CHECK 1: Policy & Manifest Compatibility (strips optional bridge diagnostics!)
    // =========================================================================
    let policy = match TrustedVerificationPolicyV1::from_canonical_cbor(policy_bytes) {
        Ok(p) => p,
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                1,
                "policy_and_manifest_compatibility",
                "policy_cbor",
                "valid canonical TrustedVerificationPolicyV1",
                "decode_error",
                format!("policy decode failed: {err}"),
            ));
        }
    };
    if policy.schema_version != VERIFICATION_POLICY_SCHEMA_V1 {
        return Err(fail_report(
            report,
            VerificationVerdict::Unsupported,
            1,
            "policy_and_manifest_compatibility",
            "policy.schema_version",
            VERIFICATION_POLICY_SCHEMA_V1,
            policy.schema_version,
            "unsupported verification policy schema version",
        ));
    }
    if policy.expected_echo_revision != PINNED_ECHO_REVISION_HEX {
        return Err(fail_report(
            report,
            VerificationVerdict::Unsupported,
            1,
            "policy_and_manifest_compatibility",
            "policy.expected_echo_revision",
            PINNED_ECHO_REVISION_HEX,
            policy.expected_echo_revision,
            "unsupported Echo revision in policy",
        ));
    }

    let raw_bundle = match PresentationEvidenceBundleV1::from_canonical_cbor(bundle_bytes) {
        Ok(b) => b,
        Err(PortableBundleError::UnsupportedSchemaVersion(v)) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Unsupported,
                1,
                "policy_and_manifest_compatibility",
                "bundle.schema_version",
                PRESENTATION_BUNDLE_SCHEMA_V1,
                v,
                "unsupported bundle schema version",
            ));
        }
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                1,
                "policy_and_manifest_compatibility",
                "bundle_cbor",
                "valid canonical PresentationEvidenceBundleV1",
                format!("{err:?}"),
                format!("bundle decode failed: {err}"),
            ));
        }
    };
    if raw_bundle.schema_version != PRESENTATION_BUNDLE_SCHEMA_V1 {
        return Err(fail_report(
            report,
            VerificationVerdict::Unsupported,
            1,
            "policy_and_manifest_compatibility",
            "bundle.schema_version",
            PRESENTATION_BUNDLE_SCHEMA_V1,
            raw_bundle.schema_version,
            "unsupported bundle schema version",
        ));
    }
    if raw_bundle.echo_revision != policy.expected_echo_revision {
        return Err(fail_report(
            report,
            VerificationVerdict::Unsupported,
            1,
            "policy_and_manifest_compatibility",
            "bundle.echo_revision",
            policy.expected_echo_revision,
            raw_bundle.echo_revision,
            "bundle Echo revision incompatible with policy",
        ));
    }

    // Strip optional bridge diagnostics BEFORE any semantic check!
    report.bridge_diagnostics_stripped = raw_bundle.optional_bridge_diagnostics.is_some();
    let bundle = raw_bundle.without_bridge_diagnostics();
    let stripped_bytes = match bundle.to_canonical_cbor() {
        Ok(b) => b,
        Err(err) => {
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                1,
                "policy_and_manifest_compatibility",
                "stripped_bundle_cbor",
                "canonical cbor",
                format!("{err:?}"),
                "failed to re-encode stripped bundle",
            ));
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
            return Err(fail_report(
                report,
                VerificationVerdict::Rejected,
                1,
                "policy_and_manifest_compatibility",
                field,
                exp,
                obs,
                format!("bundle {field} disagreed with external policy"),
            ));
        }
    }

    let expected_chat_wl_bytes = worldline_bytes(&policy.expected_subject_branch);
    if bundle.chat_worldline.worldline_id != expected_chat_wl_bytes {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "chat_worldline.worldline_id",
            hex32(&expected_chat_wl_bytes),
            hex32(&bundle.chat_worldline.worldline_id),
            "W_chat worldline_id disagreed with policy subject branch",
        ));
    }
    let expected_dir_wl_bytes = worldline_bytes(&policy.expected_director_branch);
    if bundle.director_worldline.worldline_id != expected_dir_wl_bytes {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "director_worldline.worldline_id",
            hex32(&expected_dir_wl_bytes),
            hex32(&bundle.director_worldline.worldline_id),
            "W_director worldline_id disagreed with policy director branch",
        ));
    }
    let expected_chat_warp = room_warp_id(&policy.expected_room_id).0;
    if bundle.chat_worldline.warp_id != expected_chat_warp {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "chat_worldline.warp_id",
            hex32(&expected_chat_warp),
            hex32(&bundle.chat_worldline.warp_id),
            "W_chat warp_id disagreed with canonical room_warp_id",
        ));
    }
    let expected_dir_warp = director_warp_id(&bundle.director_config.session_id).0;
    if bundle.director_worldline.warp_id != expected_dir_warp {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "director_worldline.warp_id",
            hex32(&expected_dir_warp),
            hex32(&bundle.director_worldline.warp_id),
            "W_director warp_id disagreed with canonical director_warp_id",
        ));
    }
    if bundle.floor_policy != policy.expected_floor_policy {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "floor_policy",
            format!("{:?}", policy.expected_floor_policy),
            format!("{:?}", bundle.floor_policy),
            "bundle floor_policy disagreed with external policy",
        ));
    }

    if bundle.chat_worldline.genesis_state_root != policy.expected_chat_genesis_root {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "chat_worldline.genesis_state_root",
            hex32(&policy.expected_chat_genesis_root),
            hex32(&bundle.chat_worldline.genesis_state_root),
            "W_chat genesis_state_root disagreed with external policy",
        ));
    }
    if bundle.director_worldline.genesis_state_root != policy.expected_director_genesis_root {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "director_worldline.genesis_state_root",
            hex32(&policy.expected_director_genesis_root),
            hex32(&bundle.director_worldline.genesis_state_root),
            "W_director genesis_state_root disagreed with external policy",
        ));
    }
    if bundle.director_config.due_time_ms != policy.expected_due_time_ms {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "director_config.due_time_ms",
            policy.expected_due_time_ms.to_string(),
            bundle.director_config.due_time_ms.to_string(),
            "director cue due_time_ms disagreed with external policy",
        ));
    }
    if bundle.director_config.selector.resolved_bid_round_ordinal
        != policy.selector.resolved_bid_round_ordinal
    {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "selector.resolved_bid_round_ordinal",
            policy.selector.resolved_bid_round_ordinal.to_string(),
            bundle
                .director_config
                .selector
                .resolved_bid_round_ordinal
                .to_string(),
            "director round selector ordinal disagreed with external policy",
        ));
    }
    if bundle
        .director_config
        .selector
        .expected_consecutive_bots_before
        != policy.selector.expected_consecutive_bots_before
    {
        return Err(fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "selector.expected_consecutive_bots_before",
            policy.selector.expected_consecutive_bots_before.to_string(),
            bundle
                .director_config
                .selector
                .expected_consecutive_bots_before
                .to_string(),
            "director round selector consecutive-bots precondition disagreed with external policy",
        ));
    }

    report.checks.push(VerificationCheckResultV1 {
        ordinal: 1,
        check_id: "policy_and_manifest_compatibility".to_owned(),
        status: "passed".to_owned(),
        summary: "pinned contract packages, genesis roots, cue window, and round selector match external policy".to_owned(),
    });

    // =========================================================================
    // CHECK 2: Original-WAL Structural, ACK Coverage, & Semantic Patch Recovery
    // =========================================================================
    let (restored_host, portability) =
        match PresentationEvidenceBundleV1::decode_and_recover_read_only_unchecked_semantics(
            &stripped_bytes,
        ) {
            Ok(pair) => pair,
            Err(PortableBundleError::SemanticRecoveryFailed(msg))
                if msg.contains("missing SubmissionEnvelopeRetained")
                    || msg.contains("missing or corrupt replayable WalRuntimeStateDeltaRecord")
                    || msg.contains("evidence is not retained")
                    || msg.contains("RetentionGap") =>
            {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    2,
                    "original_wal_recovery_and_ack_coverage",
                    "retained_wal_evidence",
                    "complete retained submission envelopes and state deltas",
                    "truncated_or_missing_retention",
                    msg,
                ));
            }
            Err(err) => {
                return Err(fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    2,
                    "original_wal_recovery_and_ack_coverage",
                    "wal_recovery",
                    "valid WAL frames, ACK coverage, and causal correlations",
                    format!("{err:?}"),
                    err.to_string(),
                ));
            }
        };

    report.original_wal_recovery_passed = portability.wal_structural_validity.valid
        && portability.acknowledgment_coverage.all_commits_acknowledged
        && portability
            .semantic_evidence_recovery
            .recovered_from_original_wal;
    report.checks.push(VerificationCheckResultV1 {
        ordinal: 2,
        check_id: "original_wal_recovery_and_ack_coverage".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "recovered {} WAL frames across {} acknowledged commits with Clean tail posture",
            portability.wal_structural_validity.frame_count,
            portability
                .acknowledgment_coverage
                .acknowledged_commit_count
        ),
    });
    Ok((policy, bundle, restored_host))
}
