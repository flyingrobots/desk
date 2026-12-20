//! Out-of-band `TrustedVerificationPolicyV1` minting, CBOR codecs, and honest bundle builder.

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use warp_core::WorldlineState;

use crate::bootstrap::{bootstrap_room_engine, default_room_participants};
use crate::director::{DirectorConfigV1, build_director_genesis_store, director_root_node_id};
use crate::policy::FloorPolicy;
use crate::portable_bundle::{
    BundleContractIdentityV1, PINNED_ECHO_REVISION_HEX, PresentationEvidenceBundleV1,
};
use crate::trusted_host::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX, DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX, TrustedGateA1Host,
};

use super::trusted_policy::{
    AnchorPolicy, PrerequisiteOrder, SubjectHistoricalAnchorV1, TrustedVerificationPolicyV1,
};
use super::{MAX_VERIFICATION_POLICY_BYTES, VERIFICATION_POLICY_SCHEMA_V1};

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
        let (_, d_store) = build_director_genesis_store(&dir_cfg).map_err(|e| e.to_string())?;
        let d_genesis_state = WorldlineState::from_root_store(d_store, director_root_node_id())
            .map_err(|e| e.to_string())?;
        let dir_genesis_root = d_genesis_state.state_root();

        let mut ref_two =
            TrustedGateA1Host::boot_default_two_worlds(session_id).map_err(|e| e.to_string())?;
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
                    "independent_chat_only_control_verified:w0-b01..=w0-b16@echo-845b531".to_owned(),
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
    use crate::portable_bundle::BridgeDiagnosticsSectionV1;
    use warp_core::IngressCausalParent;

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
