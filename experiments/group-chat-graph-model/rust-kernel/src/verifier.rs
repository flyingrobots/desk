//! Pure standalone verification engine and out-of-band policy minting (`flyingrobots/desk#133`, Gate A.1 §6 & `A.1.7`).
//!
//! **Courier-independence invariant:** This module has ZERO dependency edges to the presentation
//! courier, `GroupChatKernel`, or any UI/DOM state. It depends solely on Echo's codecs, pinned
//! `W_chat` and `W_director` contract packages, `derive_floor_award`, `PresentationEvidenceBundleV1`,
//! and an externally supplied [`TrustedVerificationPolicyV1`].

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use serde::{Deserialize, Serialize};
use warp_core::{
    AttachmentOwner, Hash, IngressPayload, ProvenanceStore, TickCommitStatus,
    TickReceiptDisposition, WarpTickPatchV1, WorldlineId, WorldlineState, WorldlineTick,
};

use crate::award_law::{
    AppliedAwardTransition, BoundFloorAwardEnvelopeV1, CONTRACT_CMD_RESOLVE_BIDS,
    DIRECTOR_REQUEST_BINDING_SCHEMA_V1, RoundSelectorV1, derive_floor_award, warp_state_root,
};
use crate::bootstrap::{bootstrap_room_engine, default_room_participants};
use crate::director::{
    DirectorConfigV1, DirectorObserveAwardVars, DirectorSnapshotV1, OP_DIRECTOR_OBSERVE_AWARD,
    build_director_genesis_store, director_cue_node_id, director_focus_node_id,
    director_obs_node_id, director_root_node_id, director_warp_id,
};
use crate::ids::{U64Str, hex32, worldline_bytes};
use crate::policy::FloorPolicy;
use crate::portable_bundle::{
    BundleContractIdentityV1, MAX_BUNDLE_WAL_COMMITS, PINNED_ECHO_REVISION_HEX,
    PRESENTATION_BUNDLE_SCHEMA_V1, PortableBundleError, PresentationEvidenceBundleV1,
    collect_all_causal_receipt_entries,
};
use crate::protocol::decode_eint_vars;
use crate::room_view::RoomSnapshot;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};
use crate::schema::room_warp_id;
use crate::trusted_host::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD, DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX,
    DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX, TrustedGateA1Host, build_fresh_host_engine,
    chat_contract_package, director_contract_package,
};

/// Canonical schema version for [`TrustedVerificationPolicyV1`].
pub const VERIFICATION_POLICY_SCHEMA_V1: &str = "desk.exp.verification_policy/v1";
/// Canonical schema version for [`VerificationReportV1`].
pub const VERIFICATION_REPORT_SCHEMA_V1: &str = "desk.exp.verification_report/v1";
/// Hard upper bound (`256 KiB`) on untrusted policy CBOR inputs.
pub const MAX_VERIFICATION_POLICY_BYTES: usize = 256 * 1024;

/// Top-level verification verdict (§6, `A.1.7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VerificationVerdict {
    /// All 6 ordered checks passed (`exit 0`).
    Verified,
    /// A structural, cryptographic, causal, semantic, or historical-anchor check failed (`exit 1`).
    Rejected,
    /// Bundle is replay-consistent so far, but required retained evidence or independent policy anchors are missing (`exit 1`).
    Incomplete,
    /// Policy or bundle uses an unknown schema version or unpinned Echo revision (`exit 1`).
    Unsupported,
}

impl VerificationVerdict {
    /// Returns the canonical uppercase string (`"VERIFIED"`, `"REJECTED"`, `"INCOMPLETE"`, `"UNSUPPORTED"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "VERIFIED",
            Self::Rejected => "REJECTED",
            Self::Incomplete => "INCOMPLETE",
            Self::Unsupported => "UNSUPPORTED",
        }
    }
}

/// Independently captured historical tip commitment for `W_chat`, minted out of band from a
/// chat-only reference run (never from a bundle manifest or presentation courier!).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectHistoricalAnchorV1 {
    /// Provenance label explaining how this anchor was obtained out of band.
    pub anchor_provenance: String,
    /// Expected `W_chat` frontier tick (`16` at Scene 04 Round 3 resolution).
    pub expected_frontier_tick: u64,
    /// Expected `W_chat` tip `state_root` (`[u8; 32]`).
    pub expected_tip_state_root: Hash,
    /// Expected `W_chat` tip `commit_hash` (`[u8; 32]`).
    pub expected_tip_commit_hash: Hash,
}

/// Externally supplied verification policy (`trusted/run-policy.cbor`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedVerificationPolicyV1 {
    /// Policy schema version (`"desk.exp.verification_policy/v1"`).
    pub schema_version: String,
    /// Pinned Echo revision (`"845b53191fa487233b6e99f51af0c02551cdb06b"`).
    pub expected_echo_revision: String,
    /// Expected room ID (`"synth-lab-123"`).
    pub expected_room_id: String,
    /// Expected subject branch (`"w0"`).
    pub expected_subject_branch: String,
    /// Expected director branch (`"w_director"`).
    pub expected_director_branch: String,
    /// Expected show revision (`"the-message-that-never-appeared@m1"`).
    pub expected_show_revision: String,
    /// Expected Scene 04 cue ID (`"scene-04-arbitration-focus"`).
    pub expected_cue_id: String,
    /// Expected focus due timestamp (`23_600` ms).
    pub expected_due_time_ms: u64,
    /// Pinned `W_chat` contract package identity.
    pub expected_chat_package: BundleContractIdentityV1,
    /// Pinned `W_director` contract package identity.
    pub expected_director_package: BundleContractIdentityV1,
    /// Trusted `W_chat` genesis `state_root` computed from canonical seeds & floor policy.
    pub expected_chat_genesis_root: Hash,
    /// Trusted `W_director` genesis `state_root` computed from canonical cue config.
    pub expected_director_genesis_root: Hash,
    /// Pinned `FloorPolicy` governing `W_chat` arbitration thresholds and recency penalties (`R-2`, `R-6`).
    pub expected_floor_policy: FloorPolicy,
    /// Role-based round selector (`ordinal = 3, expected_consecutive_bots_before = 1`).
    pub selector: RoundSelectorV1,
    /// Optional out-of-band historical tip anchor for `W_chat` (`None` -> `INCOMPLETE` at Check 6).
    pub expected_subject_tip_anchor: Option<SubjectHistoricalAnchorV1>,
}

/// Exact structured coordinate of the first failing/incomplete check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationFailureDetailV1 {
    /// Stable check identifier (`"policy_and_manifest_compatibility"`, `"cross_worldline_parent_and_award_law"`, etc.).
    pub check_id: String,
    /// Specific field or invariant that failed (`"award.winner_agent_id"`, `"policy.expected_subject_tip_anchor"`, etc.).
    pub field: String,
    /// Expected value under policy / derived law.
    pub expected: String,
    /// Observed value in bundle.
    pub observed: String,
    /// Actionable human/machine explanation.
    pub detail: String,
}

/// Status of an individual ordered verification check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationCheckResultV1 {
    /// 1-based check ordinal (`1..=6`).
    pub ordinal: u32,
    /// Stable check identifier.
    pub check_id: String,
    /// `"passed"`, `"rejected"`, `"incomplete"`, `"unsupported"`, or `"skipped"`.
    pub status: String,
    /// Concise summary of what was verified or why it failed.
    pub summary: String,
}

/// Observed prerequisite arrival order & footprint dependency summary for Check 5 (`Amendment 5`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorDependencyProofV1 {
    /// `"evidence_before_due_time"` (`observeAward -> advanceTime`) or `"due_time_before_evidence"` (`advanceTime -> observeAward`).
    pub prerequisite_arrival_order: String,
    /// 1-based `W_director` tick where `ObservationSlot` was written (`observeAward`).
    pub observation_write_tick: U64Str,
    /// 1-based `W_director` tick where `FocusSlot` was written (`FocusLeaseV1`).
    pub focus_commit_tick: U64Str,
    /// Rule name that committed `FocusLeaseV1` (`"cmd/director/advance_time"` or `"cmd/director/observe_award"`).
    pub focus_committing_rule: String,
    /// True iff `RuleExecutor::observed` footprint on `focus_commit_tick` read the earlier prerequisite's attachment and wrote `FocusSlot`!
    pub observed_footprint_read_write_verified: bool,
    /// True iff re-executing `W_director` with `observeAward` omitted kept `FocusSlot == None` past `due_time_ms`!
    pub counterfactual_omission_kept_focus_none: bool,
}

/// Complete deterministic verification report (`desk.exp.verification_report/v1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationReportV1 {
    /// Report schema (`"desk.exp.verification_report/v1"`).
    pub schema_version: String,
    /// Final verdict (`VERIFIED`, `REJECTED`, `INCOMPLETE`, `UNSUPPORTED`).
    pub verdict: VerificationVerdict,
    /// BLAKE3 digest of the input policy bytes in 64-char hex.
    pub policy_digest_hex: String,
    /// BLAKE3 digest of the input bundle bytes in 64-char hex.
    pub bundle_digest_hex: String,
    /// True iff `optional_bridge_diagnostics` was stripped prior to verification.
    pub bridge_diagnostics_stripped: bool,
    /// True iff original-WAL patch/correlation recovery succeeded (reported separately from rule reexecution!).
    pub original_wal_recovery_passed: bool,
    /// True iff standalone `W_chat` and `W_director` rewrite-rule reexecution from trusted genesis matched all WAL commits!
    pub independent_reexecution_passed: bool,
    /// True iff the bundle's internal replay & WAL commits were self-consistent (even if Check 4 or Check 6 rejected!).
    pub replay_self_consistent: bool,
    /// True iff out-of-band historical subject tip anchors matched (`false` when missing or mismatched).
    pub historical_anchor_verified: bool,
    /// Verified winning agent ID from `derive_floor_award` when Check 4 ran (`"codex"`).
    pub derived_winner_agent_id: Option<String>,
    /// Claimed winning agent ID in `W_director` when Check 4 ran.
    pub claimed_winner_agent_id: Option<String>,
    /// Focused lease ID committed in `W_director` when present (`"w0-lease-3"`).
    pub focused_lease_id: Option<String>,
    /// Check 5 execution dependency evidence across both prerequisite arrival orders.
    pub director_dependency_proof: Option<DirectorDependencyProofV1>,
    /// Ordered outcomes of Checks 1..=6.
    pub checks: Vec<VerificationCheckResultV1>,
    /// Exact coordinate of the first failing/incomplete check (`None` iff `verdict == VERIFIED`).
    pub first_failure: Option<VerificationFailureDetailV1>,
}

fn json_to_canonical(v: &serde_json::Value) -> Result<CanonicalValueV1, String> {
    match v {
        serde_json::Value::Null => Ok(CanonicalValueV1::Null),
        serde_json::Value::Bool(b) => Ok(CanonicalValueV1::Bool(*b)),
        serde_json::Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                Ok(CanonicalValueV1::Integer(i128::from(u)))
            } else if let Some(i) = n.as_i64() {
                Ok(CanonicalValueV1::Integer(i128::from(i)))
            } else {
                Err("floats forbidden in canonical CBOR".to_owned())
            }
        }
        serde_json::Value::String(s) => Ok(CanonicalValueV1::Text(s.clone())),
        serde_json::Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(json_to_canonical(item)?);
            }
            Ok(CanonicalValueV1::Array(out))
        }
        serde_json::Value::Object(map) => {
            let mut out = Vec::with_capacity(map.len());
            for (k, val) in map {
                out.push((CanonicalValueV1::Text(k.clone()), json_to_canonical(val)?));
            }
            Ok(CanonicalValueV1::Map(out))
        }
    }
}

fn canonical_to_json(v: &CanonicalValueV1) -> serde_json::Value {
    match v {
        CanonicalValueV1::Null => serde_json::Value::Null,
        CanonicalValueV1::Bool(b) => serde_json::Value::Bool(*b),
        CanonicalValueV1::Integer(n) => {
            if let Ok(u) = u64::try_from(*n) {
                serde_json::Value::Number(u.into())
            } else if let Ok(i) = i64::try_from(*n) {
                serde_json::Value::Number(i.into())
            } else {
                serde_json::Value::String(n.to_string())
            }
        }
        CanonicalValueV1::Bytes(b) => {
            serde_json::Value::Array(b.iter().copied().map(serde_json::Value::from).collect())
        }
        CanonicalValueV1::Text(s) => serde_json::Value::String(s.clone()),
        CanonicalValueV1::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(canonical_to_json).collect())
        }
        CanonicalValueV1::Map(entries) => {
            let mut map = serde_json::Map::with_capacity(entries.len());
            for (k, val) in entries {
                if let CanonicalValueV1::Text(ks) = k {
                    map.insert(ks.clone(), canonical_to_json(val));
                }
            }
            serde_json::Value::Object(map)
        }
    }
}

/// Policy anchor mode when minting an out-of-band [`TrustedVerificationPolicyV1`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorPolicy {
    /// Include an independent chat-only reference historical tip anchor (`Check 6` -> `VERIFIED`).
    Anchored,
    /// Omit the historical tip anchor (`Check 6` -> `INCOMPLETE` control).
    Unanchored,
}

/// Prerequisite arrival order on `W_director` when building an honest Scene 04 bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrerequisiteOrder {
    /// `cmd/director/observe_award` arrives before `cmd/director/advance_time(23_600)`.
    EvidenceFirst,
    /// `cmd/director/advance_time(23_600)` arrives before `cmd/director/observe_award`.
    DueTimeFirst,
}

impl TrustedVerificationPolicyV1 {
    /// Mints the canonical Scene 04 [`TrustedVerificationPolicyV1`] out of band from pinned contract
    /// package identities, canonical genesis constructors, and (when `anchor_policy` is
    /// [`AnchorPolicy::Anchored`]) an independent chat-only reference run (`TrustedGateA1Host::boot_chat_only_control()`).
    ///
    /// # Errors
    ///
    /// Returns an error string if reference bootstrap fails.
    pub fn mint_scene_04_out_of_band(
        session_id: &str,
        anchor_policy: AnchorPolicy,
    ) -> Result<Self, String> {
        let mut sorted_p = default_room_participants();
        sorted_p.sort_by_key(|p| p.seat);
        let floor_policy = FloorPolicy::default();
        let (_, _, chat_genesis_state, _) = bootstrap_room_engine(
            "synth-lab-123",
            "Synth Lab Group Chat",
            &sorted_p,
            &floor_policy,
        )
        .map_err(|e| e.to_string())?;
        let chat_genesis_root = chat_genesis_state.state_root();

        let dir_cfg = DirectorConfigV1::scene_04_default(session_id, chat_genesis_root);
        let (_, d_store) =
            build_director_genesis_store(&dir_cfg).map_err(|e| e.to_string())?;
        let d_genesis_state =
            WorldlineState::from_root_store(d_store, director_root_node_id())
                .map_err(|e| e.to_string())?;
        let dir_genesis_root = d_genesis_state.state_root();

        let mut ref_two = TrustedGateA1Host::boot_default_two_worlds(session_id)
            .map_err(|e| e.to_string())?;
        let (chat_pkg_id_hex, dir_pkg_id_opt) = ref_two.installed_package_ids_hex();
        let dir_pkg_id_hex = dir_pkg_id_opt.ok_or_else(|| "missing director pkg id".to_owned())?;

        // Out-of-band historical anchor: run BOTH a standalone chat-only control host (`W_director`
        // and `director_contract_package` completely absent!) and `W_chat`-only stepping on `ref_two`
        // (zero `W_director` submissions, zero presentation bridge), asserting identical `state_root`!
        let historical_anchor = if anchor_policy == AnchorPolicy::Anchored {
            let mut chat_only =
                TrustedGateA1Host::boot_chat_only_control().map_err(|e| e.to_string())?;
            let (_, chat_only_ref) = chat_only
                .step_scene_04_chat_award_ticketed()
                .map_err(|e| e.to_string())?;
            let (_, two_pkg_ref) = ref_two
                .step_scene_04_chat_award_ticketed()
                .map_err(|e| e.to_string())?;
            let chat_only_root = chat_only.current_chat_state_root();
            let tip_root = ref_two.current_chat_state_root();
            if chat_only_root != tip_root
                || chat_only_ref.worldline_tick_after != two_pkg_ref.worldline_tick_after
            {
                return Err(
                    "out-of-band chat-only control state_root diverged from two-package host"
                        .to_owned(),
                );
            }
            Some(SubjectHistoricalAnchorV1 {
                anchor_provenance:
                    "independent_chat_only_control_verified:w0-b01..=w0-b16@echo-845b531"
                        .to_owned(),
                expected_frontier_tick: two_pkg_ref.worldline_tick_after.as_u64(),
                expected_tip_state_root: chat_only_root,
                expected_tip_commit_hash: two_pkg_ref.commit_hash,
            })
        } else {
            None
        };

        Ok(Self {
            schema_version: VERIFICATION_POLICY_SCHEMA_V1.to_owned(),
            expected_echo_revision: PINNED_ECHO_REVISION_HEX.to_owned(),
            expected_room_id: "synth-lab-123".to_owned(),
            expected_subject_branch: "w0".to_owned(),
            expected_director_branch: dir_cfg.director_worldline_id,
            expected_show_revision: dir_cfg.show_revision,
            expected_cue_id: dir_cfg.cue_id,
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
            expected_chat_genesis_root: chat_genesis_root,
            expected_director_genesis_root: dir_genesis_root,
            expected_floor_policy: FloorPolicy::default(),
            selector: dir_cfg.selector,
            expected_subject_tip_anchor: historical_anchor,
        })
    }

    /// Encodes this policy as strict deterministic `edict.canonical-cbor/v1` bytes.
    ///
    /// # Errors
    ///
    /// Returns an error string if canonical CBOR encoding fails.
    pub fn to_canonical_cbor(&self) -> Result<Vec<u8>, String> {
        let json_val = serde_json::to_value(self).map_err(|e| e.to_string())?;
        let canonical = json_to_canonical(&json_val)?;
        let bytes = encode_canonical_cbor_v1(&canonical).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_VERIFICATION_POLICY_BYTES {
            return Err("policy exceeds MAX_VERIFICATION_POLICY_BYTES".to_owned());
        }
        Ok(bytes)
    }

    /// Decodes and validates a [`TrustedVerificationPolicyV1`] from canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns an error string on oversized, malformed, or non-canonical CBOR bytes.
    pub fn from_canonical_cbor(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_VERIFICATION_POLICY_BYTES {
            return Err("policy exceeds MAX_VERIFICATION_POLICY_BYTES".to_owned());
        }
        let canonical = decode_canonical_cbor_v1(bytes).map_err(|e| e.to_string())?;
        let json_val = canonical_to_json(&canonical);
        let parsed: Self = serde_json::from_value(json_val).map_err(|e| e.to_string())?;
        if parsed.to_canonical_cbor()? != bytes {
            return Err("non-canonical policy CBOR bytes".to_owned());
        }
        Ok(parsed)
    }
}

/// Builds an honest Scene 04 canonical CBOR bundle in either [`PrerequisiteOrder`].
///
/// # Errors
///
/// Returns an error string if host execution or bundle export fails.
pub fn build_honest_bundle_with_arrival_order(
    session_id: &str,
    order: PrerequisiteOrder,
) -> Result<Vec<u8>, String> {
    use warp_core::IngressCausalParent;
    use crate::portable_bundle::BridgeDiagnosticsSectionV1;

    let mut host =
        TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
    let (_, award_ref) = host
        .step_scene_04_chat_award_ticketed()
        .map_err(|e| e.to_string())?;
    let (_, award_bytes) = host
        .export_ticketed_bound_award(0, "req-scene-04-verify", award_ref)
        .map_err(|e| e.to_string())?;

    if order == PrerequisiteOrder::EvidenceFirst {
        host.observe_director_award_with_verified_parent(
            &award_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
        host.advance_director_time_ticketed(23_600, 2)
            .map_err(|e| e.to_string())?;
    } else {
        host.advance_director_time_ticketed(23_600, 1)
            .map_err(|e| e.to_string())?;
        host.observe_director_award_with_verified_parent(
            &award_bytes,
            vec![IngressCausalParent::TickReceipt {
                receipt_ref: award_ref,
            }],
        )
        .map_err(|e| e.to_string())?;
    }

    let bundle = PresentationEvidenceBundleV1::export_from_trusted_host(
        &host,
        Some(BridgeDiagnosticsSectionV1 {
            delivery_summary: if order == PrerequisiteOrder::EvidenceFirst {
                "order=evidence_first".to_owned()
            } else {
                "order=time_first".to_owned()
            },
            delivery_attempt_count: 1,
        }),
    )
    .map_err(|e| e.to_string())?;
    bundle.to_canonical_cbor().map_err(|e| e.to_string())
}

fn is_applied_resolve_bids(receipt: &warp_core::TickReceipt) -> bool {
    let resolve_a = rule_id_for_name(CMD_RESOLVE_BIDS);
    let resolve_b = rule_id_for_name(CONTRACT_CMD_RESOLVE_BIDS);
    receipt.entries().iter().any(|entry| {
        entry.disposition == TickReceiptDisposition::Applied
            && (entry.rule_id == resolve_a || entry.rule_id == resolve_b)
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal check-failure builder packs verdict, check coordinate, and expected-vs-observed witness strings"
)]
fn fail_report(
    mut base: VerificationReportV1,
    verdict: VerificationVerdict,
    ordinal: u32,
    check_id: &str,
    field: &str,
    expected: impl Into<String>,
    observed: impl Into<String>,
    detail: impl Into<String>,
) -> VerificationReportV1 {
    let exp_s = expected.into();
    let obs_s = observed.into();
    let det_s = detail.into();
    let status_str = match verdict {
        VerificationVerdict::Verified => "passed",
        VerificationVerdict::Rejected => "rejected",
        VerificationVerdict::Incomplete => "incomplete",
        VerificationVerdict::Unsupported => "unsupported",
    };
    base.verdict = verdict;
    base.checks.push(VerificationCheckResultV1 {
        ordinal,
        check_id: check_id.to_owned(),
        status: status_str.to_owned(),
        summary: det_s.clone(),
    });
    base.first_failure = Some(VerificationFailureDetailV1 {
        check_id: check_id.to_owned(),
        field: field.to_owned(),
        expected: exp_s,
        observed: obs_s,
        detail: det_s,
    });
    base
}

/// Executes all 6 ordered Gate A.1 §6 verification checks in a fresh context with zero bridge state.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "sequentially executes all 6 ordered Gate A.1 offline verification checks before Commit B2 submodule decomposition"
)]
pub fn verify_bundle_against_policy(
    policy_bytes: &[u8],
    bundle_bytes: &[u8],
) -> VerificationReportV1 {
    let policy_digest_hex = hex32(blake3::hash(policy_bytes).as_bytes());
    let bundle_digest_hex = hex32(blake3::hash(bundle_bytes).as_bytes());

    let mut report = VerificationReportV1 {
        schema_version: VERIFICATION_REPORT_SCHEMA_V1.to_owned(),
        verdict: VerificationVerdict::Rejected,
        policy_digest_hex,
        bundle_digest_hex,
        bridge_diagnostics_stripped: false,
        original_wal_recovery_passed: false,
        independent_reexecution_passed: false,
        replay_self_consistent: false,
        historical_anchor_verified: false,
        derived_winner_agent_id: None,
        claimed_winner_agent_id: None,
        focused_lease_id: None,
        director_dependency_proof: None,
        checks: Vec::with_capacity(6),
        first_failure: None,
    };

    // =========================================================================
    // CHECK 1: Policy & Manifest Compatibility (strips optional bridge diagnostics!)
    // =========================================================================
    let policy = match TrustedVerificationPolicyV1::from_canonical_cbor(policy_bytes) {
        Ok(p) => p,
        Err(err) => {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                1,
                "policy_and_manifest_compatibility",
                "policy_cbor",
                "valid canonical TrustedVerificationPolicyV1",
                "decode_error",
                format!("policy decode failed: {err}"),
            );
        }
    };
    if policy.schema_version != VERIFICATION_POLICY_SCHEMA_V1 {
        return fail_report(
            report,
            VerificationVerdict::Unsupported,
            1,
            "policy_and_manifest_compatibility",
            "policy.schema_version",
            VERIFICATION_POLICY_SCHEMA_V1,
            policy.schema_version,
            "unsupported verification policy schema version",
        );
    }
    if policy.expected_echo_revision != PINNED_ECHO_REVISION_HEX {
        return fail_report(
            report,
            VerificationVerdict::Unsupported,
            1,
            "policy_and_manifest_compatibility",
            "policy.expected_echo_revision",
            PINNED_ECHO_REVISION_HEX,
            policy.expected_echo_revision,
            "unsupported Echo revision in policy",
        );
    }

    let raw_bundle = match PresentationEvidenceBundleV1::from_canonical_cbor(bundle_bytes) {
        Ok(b) => b,
        Err(PortableBundleError::UnsupportedSchemaVersion(v)) => {
            return fail_report(
                report,
                VerificationVerdict::Unsupported,
                1,
                "policy_and_manifest_compatibility",
                "bundle.schema_version",
                PRESENTATION_BUNDLE_SCHEMA_V1,
                v,
                "unsupported bundle schema version",
            );
        }
        Err(err) => {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                1,
                "policy_and_manifest_compatibility",
                "bundle_cbor",
                "valid canonical PresentationEvidenceBundleV1",
                format!("{err:?}"),
                format!("bundle decode failed: {err}"),
            );
        }
    };
    if raw_bundle.schema_version != PRESENTATION_BUNDLE_SCHEMA_V1 {
        return fail_report(
            report,
            VerificationVerdict::Unsupported,
            1,
            "policy_and_manifest_compatibility",
            "bundle.schema_version",
            PRESENTATION_BUNDLE_SCHEMA_V1,
            raw_bundle.schema_version,
            "unsupported bundle schema version",
        );
    }
    if raw_bundle.echo_revision != policy.expected_echo_revision {
        return fail_report(
            report,
            VerificationVerdict::Unsupported,
            1,
            "policy_and_manifest_compatibility",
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
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                1,
                "policy_and_manifest_compatibility",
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
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                1,
                "policy_and_manifest_compatibility",
                field,
                exp,
                obs,
                format!("bundle {field} disagreed with external policy"),
            );
        }
    }

    let expected_chat_wl_bytes = worldline_bytes(&policy.expected_subject_branch);
    if bundle.chat_worldline.worldline_id != expected_chat_wl_bytes {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "chat_worldline.worldline_id",
            hex32(&expected_chat_wl_bytes),
            hex32(&bundle.chat_worldline.worldline_id),
            "W_chat worldline_id disagreed with policy subject branch",
        );
    }
    let expected_dir_wl_bytes = worldline_bytes(&policy.expected_director_branch);
    if bundle.director_worldline.worldline_id != expected_dir_wl_bytes {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "director_worldline.worldline_id",
            hex32(&expected_dir_wl_bytes),
            hex32(&bundle.director_worldline.worldline_id),
            "W_director worldline_id disagreed with policy director branch",
        );
    }
    let expected_chat_warp = room_warp_id(&policy.expected_room_id).0;
    if bundle.chat_worldline.warp_id != expected_chat_warp {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "chat_worldline.warp_id",
            hex32(&expected_chat_warp),
            hex32(&bundle.chat_worldline.warp_id),
            "W_chat warp_id disagreed with canonical room_warp_id",
        );
    }
    let expected_dir_warp = director_warp_id(&bundle.director_config.session_id).0;
    if bundle.director_worldline.warp_id != expected_dir_warp {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "director_worldline.warp_id",
            hex32(&expected_dir_warp),
            hex32(&bundle.director_worldline.warp_id),
            "W_director warp_id disagreed with canonical director_warp_id",
        );
    }
    if bundle.floor_policy != policy.expected_floor_policy {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "floor_policy",
            format!("{:?}", policy.expected_floor_policy),
            format!("{:?}", bundle.floor_policy),
            "bundle floor_policy disagreed with external policy",
        );
    }

    if bundle.chat_worldline.genesis_state_root != policy.expected_chat_genesis_root {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "chat_worldline.genesis_state_root",
            hex32(&policy.expected_chat_genesis_root),
            hex32(&bundle.chat_worldline.genesis_state_root),
            "W_chat genesis_state_root disagreed with external policy",
        );
    }
    if bundle.director_worldline.genesis_state_root != policy.expected_director_genesis_root {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "director_worldline.genesis_state_root",
            hex32(&policy.expected_director_genesis_root),
            hex32(&bundle.director_worldline.genesis_state_root),
            "W_director genesis_state_root disagreed with external policy",
        );
    }
    if bundle.director_config.due_time_ms != policy.expected_due_time_ms {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "director_config.due_time_ms",
            policy.expected_due_time_ms.to_string(),
            bundle.director_config.due_time_ms.to_string(),
            "director cue due_time_ms disagreed with external policy",
        );
    }
    if bundle.director_config.selector.resolved_bid_round_ordinal
        != policy.selector.resolved_bid_round_ordinal
    {
        return fail_report(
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
        );
    }
    if bundle
        .director_config
        .selector
        .expected_consecutive_bots_before
        != policy.selector.expected_consecutive_bots_before
    {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            1,
            "policy_and_manifest_compatibility",
            "selector.expected_consecutive_bots_before",
            policy
                .selector
                .expected_consecutive_bots_before
                .to_string(),
            bundle
                .director_config
                .selector
                .expected_consecutive_bots_before
                .to_string(),
            "director round selector consecutive-bots precondition disagreed with external policy",
        );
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
    let (mut restored_host, portability) =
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
                return fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    2,
                    "original_wal_recovery_and_ack_coverage",
                    "retained_wal_evidence",
                    "complete retained submission envelopes and state deltas",
                    "truncated_or_missing_retention",
                    msg,
                );
            }
            Err(err) => {
                return fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    2,
                    "original_wal_recovery_and_ack_coverage",
                    "wal_recovery",
                    "valid WAL frames, ACK coverage, and causal correlations",
                    format!("{err:?}"),
                    err.to_string(),
                );
            }
        };

    report.original_wal_recovery_passed =
        portability.wal_structural_validity.valid
            && portability.acknowledgment_coverage.all_commits_acknowledged
            && portability.semantic_evidence_recovery.recovered_from_original_wal;
    report.checks.push(VerificationCheckResultV1 {
        ordinal: 2,
        check_id: "original_wal_recovery_and_ack_coverage".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "recovered {} WAL frames across {} acknowledged commits with Clean tail posture",
            portability.wal_structural_validity.frame_count,
            portability.acknowledgment_coverage.acknowledged_commit_count
        ),
    });

    // =========================================================================
    // CHECK 3: Independent `W_chat` Cold Reexecution From Trusted Genesis
    // =========================================================================
    let mut sorted_seeds = bundle.participant_seeds.clone();
    sorted_seeds.sort_by_key(|p| p.seat);
    let participant_ids: Vec<String> = sorted_seeds
        .iter()
        .map(|p| p.participant_id.clone())
        .collect();

    let (chat_warp_id, _, mut chat_reexec_state, _) = match bootstrap_room_engine(
        &policy.expected_room_id,
        &bundle.room_title,
        &sorted_seeds,
        &bundle.floor_policy,
    ) {
        Ok(t) => t,
        Err(err) => {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_bootstrap",
                "canonical W_chat bootstrap",
                "error",
                err.to_string(),
            );
        }
    };
    let mut chat_reexec_engine = build_fresh_host_engine();
    if let Err(err) = chat_reexec_engine.register_contract_package(chat_contract_package()) {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            3,
            "independent_chat_cold_reexecution",
            "chat_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        );
    }
    if let Err(err) = chat_reexec_engine.register_contract_package(director_contract_package()) {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            3,
            "independent_chat_cold_reexecution",
            "director_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        );
    }

    let chat_wl = WorldlineId::from_bytes(bundle.chat_worldline.worldline_id);
    let chat_len = match restored_host.provenance().len(chat_wl) {
        Ok(n) => n,
        Err(err) => {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_provenance_len",
                "accessible",
                "error",
                err.to_string(),
            );
        }
    };

    let mut reexec_chat_states: Vec<WorldlineState> =
        Vec::with_capacity(usize::try_from(chat_len).unwrap_or(0).saturating_add(1));
    reexec_chat_states.push(chat_reexec_state.clone());

    let mut t: u64 = 0;
    while t < chat_len {
        let entry = match restored_host
            .provenance()
            .entry(chat_wl, WorldlineTick::from_raw(t))
        {
            Ok(e) => e,
            Err(err) => {
                return fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    3,
                    "independent_chat_cold_reexecution",
                    "chat_provenance_entry",
                    format!("tick {t} retained"),
                    "missing",
                    err.to_string(),
                );
            }
        };
        let Some(tr) = entry.tick_receipt.as_ref() else {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_receipt",
                "Some(TickReceipt)",
                "None",
                format!("W_chat tick {t} missing TickReceipt"),
            );
        };
        let Some(wl_patch) = entry.patch.as_ref() else {
            return fail_report(
                report,
                VerificationVerdict::Incomplete,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_patch",
                "Some(WorldlineTickPatchV1)",
                "None",
                format!("W_chat tick {t} missing patch"),
            );
        };
        let Some(attribs) = tr.attribution() else {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_attribution",
                "Some(attribution)",
                "None",
                format!("W_chat tick {t} missing attribution"),
            );
        };

        let mut tick_envs = Vec::with_capacity(attribs.len());
        for attr in attribs {
            let Some(env) = restored_host
                .runtime()
                .witnessed_submission_envelope(&attr.submission_id)
            else {
                return fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    3,
                    "independent_chat_cold_reexecution",
                    "witnessed_submission_envelope",
                    hex32(&attr.submission_id),
                    "missing",
                    "attributed submission envelope unavailable",
                );
            };
            tick_envs.push(env.clone());
        }

        let outcome = match chat_reexec_engine.commit_with_state(&mut chat_reexec_state, &tick_envs)
        {
            Ok(o) => o,
            Err(err) => {
                return fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    3,
                    "independent_chat_cold_reexecution",
                    "chat_commit_with_state",
                    "Ok(CommitOutcome)",
                    format!("{err:?}"),
                    format!("standalone W_chat reexecution failed at tick {t}: {err:?}"),
                );
            }
        };
        if outcome.patch.ops() != wl_patch.ops.as_slice()
            || outcome.patch.digest() != wl_patch.patch_digest
        {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_patch_digest",
                hex32(&wl_patch.patch_digest),
                hex32(&outcome.patch.digest()),
                format!("standalone W_chat reexecution diverged from WAL patch at tick {t}"),
            );
        }
        if chat_reexec_state.state_root() != entry.expected.state_root {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_state_root",
                hex32(&entry.expected.state_root),
                hex32(&chat_reexec_state.state_root()),
                format!("standalone W_chat reexecution state_root diverged from WAL at tick {t}"),
            );
        }
        let receipt_matches = outcome.receipt.entries().len() == tr.entries().len()
            && outcome
                .receipt
                .entries()
                .iter()
                .zip(tr.entries().iter())
                .all(|(a, b)| a.rule_id == b.rule_id && a.disposition == b.disposition);
        if !receipt_matches {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                3,
                "independent_chat_cold_reexecution",
                "chat_tick_receipt_entries",
                format!("{} matching rule dispositions", tr.entries().len()),
                format!("{} reexecuted entries", outcome.receipt.entries().len()),
                format!("standalone W_chat reexecution receipt entries diverged at tick {t}"),
            );
        }
        reexec_chat_states.push(chat_reexec_state.clone());
        t = t.saturating_add(1);
    }

    let verified_chat_tip_commit_hash = if chat_len == 0 {
        [0u8; 32]
    } else {
        match restored_host.provenance().commit_summary(
            chat_wl,
            WorldlineTick::from_raw(chat_len.saturating_sub(1)),
        ) {
            Ok(summary) => summary.commit.commit_hash,
            Err(err) => {
                return fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    3,
                    "independent_chat_cold_reexecution",
                    "chat_tip_commit_summary",
                    "retained commit_summary",
                    "missing",
                    err.to_string(),
                );
            }
        }
    };

    if chat_reexec_state.state_root() != bundle.chat_worldline.tip_state_root {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            3,
            "independent_chat_cold_reexecution",
            "chat_worldline.tip_state_root",
            hex32(&bundle.chat_worldline.tip_state_root),
            hex32(&chat_reexec_state.state_root()),
            "re-executed W_chat tip state_root disagreed with recovered WAL tip",
        );
    }

    report.checks.push(VerificationCheckResultV1 {
        ordinal: 3,
        check_id: "independent_chat_cold_reexecution".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "independently re-executed {chat_len} W_chat ticks from trusted genesis with 100% patch and root parity"
        ),
    });

    // =========================================================================
    // CHECK 4: Cross-Worldline `CausalTickReceiptRef` Parent & `derive_floor_award` Law
    // =========================================================================
    let dir_wl = WorldlineId::from_bytes(bundle.director_worldline.worldline_id);
    let dir_tip_tick = WorldlineTick::from_raw(bundle.director_worldline.tip_frontier_tick);
    let dir_entries = match collect_all_causal_receipt_entries(
        &mut restored_host,
        dir_wl,
        dir_tip_tick,
        32,
        MAX_BUNDLE_WAL_COMMITS,
    ) {
        Ok(entries) => entries,
        Err(msg) => {
            let verdict = if msg.contains("completeness not Established") {
                VerificationVerdict::Incomplete
            } else {
                VerificationVerdict::Rejected
            };
            return fail_report(
                report,
                verdict,
                4,
                "cross_worldline_parent_and_award_law",
                "director.causal_receipt_history",
                "Established",
                "pagination_or_completeness_error",
                msg,
            );
        }
    };

    // Scan ALL `W_director` entries across all cursor pages (`R-1`, `R-7`): NO first-match `break`!
    let mut observe_matches: Vec<(warp_core::CausalReceiptHistoryEntry, Option<DirectorObserveAwardVars>)> =
        Vec::new();
    for entry in &dir_entries {
        if let Some(env) = restored_host
            .runtime()
            .witnessed_submission_envelope(&entry.submission_id)
        {
            let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            if let Ok((op_id, vars_bytes)) = echo_wasm_abi::unpack_intent_v1(intent_bytes)
                && op_id == OP_DIRECTOR_OBSERVE_AWARD
            {
                observe_matches.push((
                    entry.clone(),
                    decode_eint_vars::<DirectorObserveAwardVars>(vars_bytes),
                ));
            }
        }
    }

    if observe_matches.is_empty() {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_entry",
            "exactly 1 observeAward submission",
            "0",
            "W_director committed no observeAward submission (observation dropped or omitted)",
        );
    }
    let mut observe_iter = observe_matches.into_iter();
    let Some((observe_entry, observe_envelope_opt)) = observe_iter.next() else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_entry",
            "exactly 1 observeAward submission",
            "0",
            "W_director committed no observeAward submission (observation dropped or omitted)",
        );
    };
    if observe_iter.next().is_some() {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_entry.count",
            "1",
            "multiple",
            "W_director committed multiple observeAward submissions (decoy or conflicting observations forbidden)",
        );
    }
    let Some(observe_vars) = observe_envelope_opt else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_vars",
            "valid DirectorObserveAwardVars",
            "malformed",
            "failed to decode DirectorObserveAwardVars from witnessed envelope",
        );
    };

    // Ensure the single `observeAward` entry actually applied `cmd/director/observe_award` and mutated state (blocks no-op decoys!)
    let obs_prov_tick = match observe_entry
        .receipt_ref
        .worldline_tick_after
        .checked_sub(1)
    {
        Some(t) => t,
        None => {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                4,
                "cross_worldline_parent_and_award_law",
                "director.observe_award_tick",
                ">= 1",
                "0",
                "observeAward worldline_tick_after cannot be 0",
            );
        }
    };
    let obs_rule_a = rule_id_for_name("cmd/director/observe_award");
    let obs_rule_b = rule_id_for_name(CONTRACT_CMD_DIRECTOR_OBSERVE_AWARD);
    let obs_applied_with_writes = restored_host
        .provenance()
        .entry(dir_wl, obs_prov_tick)
        .ok()
        .is_some_and(|e| {
            let applied = e.tick_receipt.as_ref().is_some_and(|tr| {
                tr.entries().iter().any(|re| {
                    re.disposition == TickReceiptDisposition::Applied
                        && (re.rule_id == obs_rule_a || re.rule_id == obs_rule_b)
                })
            });
            let mutated = e.patch.as_ref().is_some_and(|p| !p.ops.is_empty());
            applied && mutated
        });
    if !obs_applied_with_writes {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.observe_award_applied",
            "applied with non-empty patch",
            "noop_or_unapplied",
            "observeAward submission did not apply a state-mutating director observation rewrite",
        );
    }
    if observe_entry.causal_parent_receipts.len() != 1 {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "director.causal_parent_receipts.len",
            "1",
            observe_entry.causal_parent_receipts.len().to_string(),
            "observeAward must carry exactly 1 native IngressCausalParent::TickReceipt",
        );
    }
    let parent_ref = observe_entry.causal_parent_receipts[0];
    if parent_ref.worldline_id != chat_wl {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "parent_ref.worldline_id",
            hex32(chat_wl.as_bytes()),
            hex32(parent_ref.worldline_id.as_bytes()),
            "cited CausalTickReceiptRef parent does not target W_chat",
        );
    }

    let claimed_bound =
        match BoundFloorAwardEnvelopeV1::from_canonical_cbor(&observe_vars.bound_envelope_cbor) {
            Ok(b) => b,
            Err(err) => {
                return fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    4,
                    "cross_worldline_parent_and_award_law",
                    "bound_envelope_cbor",
                    "canonical BoundFloorAwardEnvelopeV1",
                    format!("{err:?}"),
                    err.to_string(),
                );
            }
        };
    report.claimed_winner_agent_id = Some(claimed_bound.award.winner_agent_id.clone());

    if claimed_bound.award.source_ref.ticketed_receipt_ref() != Some(parent_ref) {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.source_ref",
            hex::encode(parent_ref.to_canonical_bytes()),
            format!("{:?}", claimed_bound.award.source_ref.ticketed_receipt_ref()),
            "BoundFloorAwardEnvelopeV1 source_ref disagreed with native CausalTickReceiptRef parent",
        );
    }

    // Validate `DirectorRequestBindingV1` against `policy` and bundle `director_config` (`R-1`)!
    if claimed_bound.binding.schema_version != DIRECTOR_REQUEST_BINDING_SCHEMA_V1
        || claimed_bound.binding.show_revision != policy.expected_show_revision
        || claimed_bound.binding.session_id != bundle.director_config.session_id
        || claimed_bound.binding.director_branch != policy.expected_director_branch
        || claimed_bound.binding.cue_id != policy.expected_cue_id
        || claimed_bound.binding.subject_branch != policy.expected_subject_branch
        || claimed_bound.binding.expected_subject_genesis_root != policy.expected_chat_genesis_root
        || claimed_bound.binding.selector != policy.selector
    {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "bound_envelope.binding",
            "matches TrustedVerificationPolicyV1",
            format!("{:?}", claimed_bound.binding),
            "BoundFloorAwardEnvelopeV1 request binding disagreed with TrustedVerificationPolicyV1",
        );
    }
    let verified_bound_digest_hex = match claimed_bound.canonical_digest() {
        Ok(d) => hex32(&d),
        Err(err) => {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                4,
                "cross_worldline_parent_and_award_law",
                "bound_envelope.canonical_digest",
                "canonical BoundFloorAwardEnvelopeV1 digest",
                format!("{err:?}"),
                err.to_string(),
            );
        }
    };

    let parent_after_idx = usize::try_from(parent_ref.worldline_tick_after.as_u64()).unwrap_or(0);
    let Some(parent_before_idx) = parent_after_idx.checked_sub(1) else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "parent_ref.worldline_tick_after",
            ">= 1",
            "0",
            "cited parent worldline_tick_after cannot be 0",
        );
    };
    let (Some(before_chat_st), Some(after_chat_st)) = (
        reexec_chat_states.get(parent_before_idx),
        reexec_chat_states.get(parent_after_idx),
    ) else {
        return fail_report(
            report,
            VerificationVerdict::Incomplete,
            4,
            "cross_worldline_parent_and_award_law",
            "parent_ref.worldline_tick_after",
            format!("<= {}", reexec_chat_states.len().saturating_sub(1)),
            parent_after_idx.to_string(),
            "cited W_chat parent tick lies outside retained W_chat provenance",
        );
    };

    let parent_prov_tick = WorldlineTick::from_raw(u64::try_from(parent_before_idx).unwrap_or(0));
    let parent_entry = match restored_host.provenance().entry(chat_wl, parent_prov_tick) {
        Ok(e) => e,
        Err(err) => {
            return fail_report(
                report,
                VerificationVerdict::Incomplete,
                4,
                "cross_worldline_parent_and_award_law",
                "parent_provenance_entry",
                "retained",
                "missing",
                err.to_string(),
            );
        }
    };
    let (Some(p_receipt), Some(p_wl_patch)) =
        (parent_entry.tick_receipt.as_ref(), parent_entry.patch.as_ref())
    else {
        return fail_report(
            report,
            VerificationVerdict::Incomplete,
            4,
            "cross_worldline_parent_and_award_law",
            "parent_receipt_and_patch",
            "retained",
            "missing",
            "parent provenance entry lacked receipt or patch",
        );
    };
    let p_warp_patch = WarpTickPatchV1::new(
        p_wl_patch.policy_id(),
        p_wl_patch.rule_pack_id(),
        TickCommitStatus::Committed,
        p_wl_patch.in_slots.clone(),
        p_wl_patch.out_slots.clone(),
        p_wl_patch.ops.clone(),
    );

    let rederived_award = match derive_floor_award(
        before_chat_st.warp_state(),
        &AppliedAwardTransition {
            warp_id: chat_warp_id,
            participant_ids: &participant_ids,
            expected_worldline_id: chat_wl,
            expected_branch: &policy.expected_subject_branch,
            expected_writer_tag: "default",
            actual_worldline_id: chat_wl,
            actual_branch: &bundle.chat_worldline.branch_name,
            actual_writer_tag: "default",
            worldline_tick_after: parent_ref.worldline_tick_after,
            commit_global_tick: Some(parent_ref.commit_global_tick),
            commit_hash: parent_ref.commit_hash,
            receipt: p_receipt,
            patch: &p_warp_patch,
            ticketed_receipt_ref: Some(parent_ref),
        },
        after_chat_st.warp_state(),
    ) {
        Ok(a) => a,
        Err(err) => {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                4,
                "cross_worldline_parent_and_award_law",
                "derive_floor_award",
                "valid applied resolveBids award transition",
                format!("{err:?}"),
                format!("cited W_chat parent transition did not derive a floor award: {err}"),
            );
        }
    };
    report.derived_winner_agent_id = Some(rederived_award.winner_agent_id.clone());

    // Verify round ordinal & consecutive_bots_before on the cited W_chat parent transition!
    let mut actual_ordinal: u32 = 0;
    let mut scan_t: u64 = 0;
    while scan_t <= parent_prov_tick.as_u64() {
        if let Ok(e) = restored_host
            .provenance()
            .entry(chat_wl, WorldlineTick::from_raw(scan_t))
            && e.tick_receipt.as_ref().is_some_and(is_applied_resolve_bids)
        {
            actual_ordinal = actual_ordinal.saturating_add(1);
        }
        scan_t = scan_t.saturating_add(1);
    }
    if actual_ordinal != policy.selector.resolved_bid_round_ordinal {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.resolved_bid_round_ordinal",
            policy.selector.resolved_bid_round_ordinal.to_string(),
            actual_ordinal.to_string(),
            "cited W_chat parent transition is from the wrong bid round ordinal",
        );
    }
    let Some(before_store) = before_chat_st.warp_state().store(&chat_warp_id) else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "before_store",
            "present",
            "missing",
            "missing W_chat before store",
        );
    };
    let Ok(before_room) = RoomSnapshot::read_from_store(before_store, &participant_ids) else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "before_room",
            "decodable",
            "error",
            "failed to read W_chat before room snapshot",
        );
    };
    if before_room.floor.consecutive_bots != policy.selector.expected_consecutive_bots_before {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.consecutive_bots_before",
            policy
                .selector
                .expected_consecutive_bots_before
                .to_string(),
            before_room.floor.consecutive_bots.to_string(),
            "cited W_chat parent transition had wrong consecutive_bots_before",
        );
    }

    if claimed_bound.award.winner_agent_id != rederived_award.winner_agent_id {
        // Also evaluate whether replay itself was internally consistent before reporting!
        report.replay_self_consistent = true;
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.winner_agent_id",
            rederived_award.winner_agent_id,
            claimed_bound.award.winner_agent_id,
            "lying payload: claimed winner_agent_id disagreed with derive_floor_award on cited CausalTickReceiptRef parent",
        );
    }
    let Ok(expected_cbor) = rederived_award.to_canonical_cbor() else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "rederived_award_cbor",
            "encodable",
            "error",
            "failed to encode rederived FloorAwardV1",
        );
    };
    let Ok(claimed_cbor) = claimed_bound.award.to_canonical_cbor() else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "claimed_award_cbor",
            "encodable",
            "error",
            "failed to encode claimed FloorAwardV1",
        );
    };
    if expected_cbor != claimed_cbor {
        report.replay_self_consistent = true;
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            4,
            "cross_worldline_parent_and_award_law",
            "award.canonical_cbor",
            hex::encode(expected_cbor),
            hex::encode(claimed_cbor),
            "claimed FloorAwardV1 bytes disagreed with derive_floor_award on cited parent transition",
        );
    }

    report.checks.push(VerificationCheckResultV1 {
        ordinal: 4,
        check_id: "cross_worldline_parent_and_award_law".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "verified 176-byte CausalTickReceiptRef parent -> W_chat round #{} -> winner '{}' ({})",
            actual_ordinal, rederived_award.winner_agent_id, rederived_award.lease_id
        ),
    });

    // =========================================================================
    // CHECK 5: Disconnected `W_director` Cold Reexecution & Dual-Order Dependency Proof
    // =========================================================================
    let (dir_warp_id, d_genesis_store) =
        match build_director_genesis_store(&bundle.director_config) {
            Ok(pair) => pair,
            Err(err) => {
                return fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    5,
                    "independent_director_reexecution_and_dependency",
                    "director_genesis",
                    "valid",
                    "error",
                    err.to_string(),
                );
            }
        };
    let d_root_node = director_root_node_id();
    let Ok(mut dir_reexec_state) =
        WorldlineState::from_root_store(d_genesis_store, d_root_node)
    else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_worldline_state",
            "valid",
            "error",
            "failed to build W_director genesis WorldlineState",
        );
    };
    if warp_state_root(dir_reexec_state.initial_state()).ok()
        != Some(policy.expected_director_genesis_root)
    {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_genesis_root",
            hex32(&policy.expected_director_genesis_root),
            "mismatch",
            "trusted W_director genesis root mismatch",
        );
    }

    let mut dir_reexec_engine = build_fresh_host_engine();
    let _ = dir_reexec_engine.register_contract_package(chat_contract_package());
    if let Err(err) = dir_reexec_engine.register_contract_package(director_contract_package()) {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_contract_package",
            "registered",
            "error",
            format!("{err:?}"),
        );
    }

    let mut omit_obs_state = dir_reexec_state.clone();
    let mut omit_obs_engine = build_fresh_host_engine();
    let _ = omit_obs_engine.register_contract_package(chat_contract_package());
    let _ = omit_obs_engine.register_contract_package(director_contract_package());

    let dir_len = match restored_host.provenance().len(dir_wl) {
        Ok(n) => n,
        Err(err) => {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_provenance_len",
                "accessible",
                "error",
                err.to_string(),
            );
        }
    };

    let cue_id = &policy.expected_cue_id;
    let cue_node = director_cue_node_id(cue_id);
    let obs_node = director_obs_node_id(cue_id);
    let foc_node = director_focus_node_id(cue_id);

    let mut obs_write_tick: Option<u64> = None;
    let mut focus_commit_tick: Option<u64> = None;
    let mut focus_step_read_obs = false;
    let mut focus_step_read_cue = false;
    let mut focus_step_wrote_focus = false;

    let mut dt: u64 = 0;
    while dt < dir_len {
        let entry = match restored_host
            .provenance()
            .entry(dir_wl, WorldlineTick::from_raw(dt))
        {
            Ok(e) => e,
            Err(err) => {
                return fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    5,
                    "independent_director_reexecution_and_dependency",
                    "director_provenance_entry",
                    format!("tick {dt}"),
                    "missing",
                    err.to_string(),
                );
            }
        };
        let (Some(tr), Some(wl_patch)) = (entry.tick_receipt.as_ref(), entry.patch.as_ref()) else {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_receipt_or_patch",
                "present",
                "missing",
                "W_director provenance entry missing receipt or patch",
            );
        };
        let Some(attribs) = tr.attribution() else {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_attribution",
                "present",
                "None",
                "W_director receipt missing attribution",
            );
        };

        let mut tick_envs = Vec::with_capacity(attribs.len());
        let mut non_obs_envs = Vec::new();
        for attr in attribs {
            let Some(env) = restored_host
                .runtime()
                .witnessed_submission_envelope(&attr.submission_id)
            else {
                return fail_report(
                    report,
                    VerificationVerdict::Incomplete,
                    5,
                    "independent_director_reexecution_and_dependency",
                    "director_submission_envelope",
                    hex32(&attr.submission_id),
                    "missing",
                    "W_director witnessed envelope missing",
                );
            };
            let IngressPayload::LocalIntent { intent_bytes, .. } = env.payload();
            let is_obs = echo_wasm_abi::unpack_intent_v1(intent_bytes)
                .is_ok_and(|(op_id, _)| op_id == OP_DIRECTOR_OBSERVE_AWARD);
            if !is_obs {
                non_obs_envs.push(env.clone());
            }
            tick_envs.push(env.clone());
        }

        let prev_snap = dir_reexec_state
            .warp_state()
            .store(&dir_warp_id)
            .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok());

        let outcome = match dir_reexec_engine.commit_with_state(&mut dir_reexec_state, &tick_envs) {
            Ok(o) => o,
            Err(err) => {
                return fail_report(
                    report,
                    VerificationVerdict::Rejected,
                    5,
                    "independent_director_reexecution_and_dependency",
                    "director_commit_with_state",
                    "Ok",
                    format!("{err:?}"),
                    format!("W_director reexecution failed at tick {dt}: {err:?}"),
                );
            }
        };
        if outcome.patch.ops() != wl_patch.ops.as_slice()
            || outcome.patch.digest() != wl_patch.patch_digest
        {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_patch_digest",
                hex32(&wl_patch.patch_digest),
                hex32(&outcome.patch.digest()),
                format!("disconnected W_director reexecution diverged at tick {dt}"),
            );
        }
        if dir_reexec_state.state_root() != entry.expected.state_root {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_tick_state_root",
                hex32(&entry.expected.state_root),
                hex32(&dir_reexec_state.state_root()),
                format!("disconnected W_director state_root diverged at tick {dt}"),
            );
        }
        let dir_receipt_matches = outcome.receipt.entries().len() == tr.entries().len()
            && outcome
                .receipt
                .entries()
                .iter()
                .zip(tr.entries().iter())
                .all(|(a, b)| a.rule_id == b.rule_id && a.disposition == b.disposition);
        if !dir_receipt_matches {
            return fail_report(
                report,
                VerificationVerdict::Rejected,
                5,
                "independent_director_reexecution_and_dependency",
                "director_tick_receipt_entries",
                format!("{} matching rule dispositions", tr.entries().len()),
                format!("{} reexecuted entries", outcome.receipt.entries().len()),
                format!("disconnected W_director receipt entries diverged at tick {dt}"),
            );
        }

        if !non_obs_envs.is_empty() {
            let _ = omit_obs_engine.commit_with_state(&mut omit_obs_state, &non_obs_envs);
        }

        let next_snap = dir_reexec_state
            .warp_state()
            .store(&dir_warp_id)
            .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok());
        let tick_1based = dt.saturating_add(1);

        if prev_snap.as_ref().is_some_and(|p| p.observed.is_none())
            && next_snap.as_ref().is_some_and(|n| n.observed.is_some())
        {
            obs_write_tick = Some(tick_1based);
        }
        if prev_snap.as_ref().is_some_and(|p| p.focus.is_none())
            && next_snap.as_ref().is_some_and(|n| n.focus.is_some())
        {
            focus_commit_tick = Some(tick_1based);
            for ef in dir_reexec_state.last_execution_footprints() {
                for ak in ef.actual().attachments_read() {
                    if let AttachmentOwner::Node(nk) = ak.owner {
                        if nk.local_id == obs_node {
                            focus_step_read_obs = true;
                        }
                        if nk.local_id == cue_node {
                            focus_step_read_cue = true;
                        }
                    }
                }
                for ak in ef.actual().attachments_write() {
                    if let AttachmentOwner::Node(nk) = ak.owner
                        && nk.local_id == foc_node
                    {
                        focus_step_wrote_focus = true;
                    }
                }
            }
        }

        dt = dt.saturating_add(1);
    }

    if dir_reexec_state.state_root() != bundle.director_worldline.tip_state_root {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_worldline.tip_state_root",
            hex32(&bundle.director_worldline.tip_state_root),
            hex32(&dir_reexec_state.state_root()),
            "disconnected W_director tip state_root disagreed with WAL tip",
        );
    }

    let Some(final_dir_snap) = dir_reexec_state
        .warp_state()
        .store(&dir_warp_id)
        .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok())
    else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "final_director_snapshot",
            "decodable",
            "error",
            "failed to read final W_director snapshot",
        );
    };
    let Some(final_focus) = final_dir_snap.focus else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director.focus_lease",
            "Some(FocusLeaseV1)",
            "None",
            "W_director never committed FocusLeaseV1",
        );
    };
    let Some(final_obs) = final_dir_snap.observed else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director.observed_award",
            "Some(ObservedFloorAwardV1)",
            "None",
            "W_director FocusLeaseV1 committed without ObservedFloorAwardV1",
        );
    };
    report.focused_lease_id = Some(final_focus.lease_id.clone());

    if final_obs.source_posture != "ticketed_receipt"
        || final_obs.bound_envelope_digest_hex != verified_bound_digest_hex
    {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "observed_award.bound_envelope_digest_hex",
            verified_bound_digest_hex,
            format!(
                "{}:{}",
                final_obs.source_posture, final_obs.bound_envelope_digest_hex
            ),
            "W_director ObservedFloorAwardV1 did not originate from Check 4's parent-verified ticketed envelope",
        );
    }

    if final_focus.winner_agent_id != rederived_award.winner_agent_id
        || final_focus.lease_id != rederived_award.lease_id
        || final_focus.consumed_observation_id != final_obs.observation_id
        || final_focus.award_observation_digest_hex != verified_bound_digest_hex
    {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "focus_lease.binding",
            format!("{}:{}", rederived_award.winner_agent_id, rederived_award.lease_id),
            format!("{}:{}", final_focus.winner_agent_id, final_focus.lease_id),
            "FocusLeaseV1 did not bind to the verified ObservedFloorAwardV1 and derived winner",
        );
    }

    let omit_kept_focus_none = omit_obs_state
        .warp_state()
        .store(&dir_warp_id)
        .and_then(|s| DirectorSnapshotV1::read_from_store(s, cue_id).ok())
        .is_some_and(|s| s.focus.is_none());

    let (Some(obs_t), Some(foc_t)) = (obs_write_tick, focus_commit_tick) else {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "dependency_ticks",
            "both observation_write_tick and focus_commit_tick recorded",
            format!("obs={obs_write_tick:?}, focus={focus_commit_tick:?}"),
            "could not establish observation/focus write ticks during W_director reexecution",
        );
    };

    let (arrival_order, footprint_dep_ok) = if obs_t < foc_t {
        (
            "evidence_before_due_time".to_owned(),
            focus_step_read_obs && focus_step_read_cue && focus_step_wrote_focus,
        )
    } else if obs_t == foc_t {
        (
            "due_time_before_evidence".to_owned(),
            focus_step_read_cue && focus_step_wrote_focus,
        )
    } else {
        ("invalid_focus_before_evidence".to_owned(), false)
    };

    if !footprint_dep_ok || !omit_kept_focus_none {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            5,
            "independent_director_reexecution_and_dependency",
            "director_execution_dependency",
            "footprint_dep_ok=true && counterfactual_omission_kept_focus_none=true",
            format!(
                "footprint_dep_ok={footprint_dep_ok}, omit_kept_focus_none={omit_kept_focus_none}"
            ),
            "W_director focus rewrite lacked verified read/write dependency on ObservedFloorAward and cue due-time slot",
        );
    }

    report.independent_reexecution_passed = true;
    report.replay_self_consistent = true;
    report.director_dependency_proof = Some(DirectorDependencyProofV1 {
        prerequisite_arrival_order: arrival_order.clone(),
        observation_write_tick: U64Str(obs_t),
        focus_commit_tick: U64Str(foc_t),
        focus_committing_rule: final_focus.committed_by_rule.clone(),
        observed_footprint_read_write_verified: footprint_dep_ok,
        counterfactual_omission_kept_focus_none: omit_kept_focus_none,
    });
    report.checks.push(VerificationCheckResultV1 {
        ordinal: 5,
        check_id: "independent_director_reexecution_and_dependency".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "disconnected W_director reexecution verified ({arrival_order}, rule={})",
            final_focus.committed_by_rule
        ),
    });

    // =========================================================================
    // CHECK 6: Out-of-Band Historical Subject Tip Anchor Authenticity
    // =========================================================================
    let Some(anchor) = &policy.expected_subject_tip_anchor else {
        return fail_report(
            report,
            VerificationVerdict::Incomplete,
            6,
            "historical_anchor_authenticity",
            "policy.expected_subject_tip_anchor",
            "Some(SubjectHistoricalAnchorV1)",
            "None",
            "bundle replay is self-consistent, but external policy lacks an independent historical subject tip anchor",
        );
    };

    if chat_len != anchor.expected_frontier_tick {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            6,
            "historical_anchor_authenticity",
            "chat_worldline.tip_frontier_tick",
            anchor.expected_frontier_tick.to_string(),
            chat_len.to_string(),
            "subject worldline tip frontier tick disagreed with out-of-band historical anchor",
        );
    }
    if chat_reexec_state.state_root() != anchor.expected_tip_state_root {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            6,
            "historical_anchor_authenticity",
            "chat_worldline.tip_state_root",
            hex32(&anchor.expected_tip_state_root),
            hex32(&chat_reexec_state.state_root()),
            "subject worldline tip state_root disagreed with out-of-band historical anchor",
        );
    }
    if verified_chat_tip_commit_hash != anchor.expected_tip_commit_hash {
        return fail_report(
            report,
            VerificationVerdict::Rejected,
            6,
            "historical_anchor_authenticity",
            "chat_worldline.tip_commit_hash",
            hex32(&anchor.expected_tip_commit_hash),
            hex32(&verified_chat_tip_commit_hash),
            "subject worldline tip commit_hash disagreed with out-of-band historical anchor",
        );
    }

    report.historical_anchor_verified = true;
    report.verdict = VerificationVerdict::Verified;
    report.checks.push(VerificationCheckResultV1 {
        ordinal: 6,
        check_id: "historical_anchor_authenticity".to_owned(),
        status: "passed".to_owned(),
        summary: format!(
            "verified against out-of-band historical anchor ({})",
            anchor.anchor_provenance
        ),
    });

    report
}
