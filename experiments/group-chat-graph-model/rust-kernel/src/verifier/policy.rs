//! Out-of-band `TrustedVerificationPolicyV1` canonical CBOR codec and (`demo-kernel`-only) reference minting (`P07`, `P10`).

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};

#[cfg(feature = "demo-kernel")]
use warp_core::{IngressCausalParent, ProvenanceStore, WorldlineState, WorldlineTick};

#[cfg(feature = "demo-kernel")]
use crate::bootstrap::{bootstrap_room_engine, default_room_participants};
#[cfg(feature = "demo-kernel")]
use crate::director::{DirectorConfigV1, build_director_genesis_store, director_root_node_id};
#[cfg(feature = "demo-kernel")]
use crate::policy::FloorPolicy;
#[cfg(feature = "demo-kernel")]
use crate::portable_bundle::{
    BridgeDiagnosticsSectionV1, BundleContractIdentityV1, PINNED_ECHO_REVISION_HEX,
    PresentationEvidenceBundleV1,
};
#[cfg(feature = "demo-kernel")]
use crate::trusted_host::{
    CHAT_CONTRACT_ARTIFACT_HASH_HEX, CHAT_CONTRACT_SCHEMA_SHA256_HEX,
    DIRECTOR_CONTRACT_ARTIFACT_HASH_HEX, DIRECTOR_CONTRACT_SCHEMA_SHA256_HEX, TrustedGateA1Host,
};

use super::MAX_VERIFICATION_POLICY_BYTES;
#[cfg(feature = "demo-kernel")]
use super::VERIFICATION_POLICY_SCHEMA_V1;
use super::trusted_policy::TrustedVerificationPolicyV1;
#[cfg(feature = "demo-kernel")]
use super::trusted_policy::{
    AnchorOriginKind, AnchorPolicy, PrerequisiteOrder, SubjectHistoricalAnchorV1,
};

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

#[cfg(feature = "demo-kernel")]
pub(crate) fn extract_worldline_tip_anchor_from_reference_host(
    ref_host: &TrustedGateA1Host,
    wl: warp_core::WorldlineId,
    provenance_label: &str,
) -> Result<SubjectHistoricalAnchorV1, String> {
    let frontier = ref_host
        .inner_host()
        .runtime()
        .worldlines()
        .get(&wl)
        .ok_or_else(|| "missing worldline on reference host".to_owned())?;
    let tip_tick = frontier.frontier_tick();
    let tip_root = frontier.state().state_root();
    let tip_commit = if tip_tick == WorldlineTick::ZERO {
        [0; 32]
    } else {
        let last = tip_tick
            .checked_sub(1)
            .ok_or_else(|| "tip_tick underflow".to_owned())?;
        ref_host
            .inner_host()
            .provenance()
            .commit_summary(wl, last)
            .map_err(|e| e.to_string())?
            .commit
            .commit_hash
    };
    Ok(SubjectHistoricalAnchorV1 {
        anchor_provenance: provenance_label.to_owned(),
        anchor_origin: AnchorOriginKind::RegeneratedReferenceFixture,
        expected_frontier_tick: tip_tick.as_u64(),
        expected_tip_state_root: tip_root,
        expected_tip_commit_hash: tip_commit,
    })
}

impl TrustedVerificationPolicyV1 {
    /// Mints the canonical Scene 04 [`TrustedVerificationPolicyV1`] out of band from pinned contract
    /// package identities, canonical genesis constructors, an independent chat-only reference run,
    /// and (when dual-world anchoring is requested) an independent reference two-world run (`P07`;
    /// gated to `demo-kernel` so `pkg-verifier` cannot mint policies per `P10`!).
    ///
    /// # Errors
    ///
    /// Returns an error string if reference bootstrap fails.
    #[cfg(feature = "demo-kernel")]
    pub fn mint_scene_04_out_of_band(
        session_id: &str,
        anchor_policy: AnchorPolicy,
    ) -> Result<Self, String> {
        Self::mint_scene_04_with_trajectory(
            session_id,
            anchor_policy,
            "req-scene-04-verify",
            &[23_600],
        )
    }

    /// Mints an out-of-band [`TrustedVerificationPolicyV1`] with explicit `request_id` and
    /// monotonically increasing `director_clock_steps_ms` (e.g. `&[23_600]` or `&[20_000, 22_000, 23_600]`
    /// for 4-click interactive rehearsal exports, `R2-4` / `F-2`).
    ///
    /// # Errors
    ///
    /// Returns an error string if `director_clock_steps_ms` is empty or reference bootstrap fails.
    #[cfg(feature = "demo-kernel")]
    pub fn mint_scene_04_with_trajectory(
        session_id: &str,
        anchor_policy: AnchorPolicy,
        request_id: &str,
        director_clock_steps_ms: &[u64],
    ) -> Result<Self, String> {
        if director_clock_steps_ms.is_empty() {
            return Err("director_clock_steps_ms must not be empty".to_owned());
        }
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

        let (subject_anchor, director_anchor) = match anchor_policy {
            AnchorPolicy::Unanchored => (None, None),
            AnchorPolicy::SubjectOnly => {
                let mut chat_only =
                    TrustedGateA1Host::boot_chat_only_control().map_err(|e| e.to_string())?;
                let (_, chat_only_ref) = chat_only
                    .step_scene_04_chat_award_ticketed()
                    .map_err(|e| e.to_string())?;
                let (_, two_pkg_ref) = ref_two
                    .step_scene_04_chat_award_ticketed()
                    .map_err(|e| e.to_string())?;
                let chat_only_root = chat_only.current_chat_state_root();
                if chat_only_root != ref_two.current_chat_state_root()
                    || chat_only_ref.worldline_tick_after != two_pkg_ref.worldline_tick_after
                {
                    return Err(
                        "out-of-band chat-only control state_root diverged from two-package host"
                            .to_owned(),
                    );
                }
                (
                    Some(SubjectHistoricalAnchorV1 {
                        anchor_provenance:
                            "independent_chat_only_control_verified:w0-b01..=w0-b16@echo-845b531"
                                .to_owned(),
                        anchor_origin: AnchorOriginKind::RegeneratedReferenceFixture,
                        expected_frontier_tick: two_pkg_ref.worldline_tick_after.as_u64(),
                        expected_tip_state_root: chat_only_root,
                        expected_tip_commit_hash: two_pkg_ref.commit_hash,
                    }),
                    None,
                )
            }
            AnchorPolicy::Anchored => Self::mint_dual_anchors_for_order(
                &mut ref_two,
                PrerequisiteOrder::EvidenceFirst,
                request_id,
                director_clock_steps_ms,
            )?,
            AnchorPolicy::AnchoredWithOrder(order) => Self::mint_dual_anchors_for_order(
                &mut ref_two,
                order,
                request_id,
                director_clock_steps_ms,
            )?,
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
            expected_subject_tip_anchor: subject_anchor,
            expected_director_tip_anchor: director_anchor,
        })
    }

    #[cfg(feature = "demo-kernel")]
    fn mint_dual_anchors_for_order(
        ref_two: &mut TrustedGateA1Host,
        order: PrerequisiteOrder,
        request_id: &str,
        director_clock_steps_ms: &[u64],
    ) -> Result<
        (
            Option<SubjectHistoricalAnchorV1>,
            Option<SubjectHistoricalAnchorV1>,
        ),
        String,
    > {
        let mut chat_only =
            TrustedGateA1Host::boot_chat_only_control().map_err(|e| e.to_string())?;
        let (_, chat_only_ref) = chat_only
            .step_scene_04_chat_award_ticketed()
            .map_err(|e| e.to_string())?;
        let (_, two_pkg_ref) = ref_two
            .step_scene_04_chat_award_ticketed()
            .map_err(|e| e.to_string())?;
        let chat_only_root = chat_only.current_chat_state_root();
        if chat_only_root != ref_two.current_chat_state_root()
            || chat_only_ref.worldline_tick_after != two_pkg_ref.worldline_tick_after
        {
            return Err(
                "out-of-band chat-only control state_root diverged from two-package host"
                    .to_owned(),
            );
        }
        let (_, award_bytes) = ref_two
            .export_ticketed_bound_award(0, request_id, two_pkg_ref)
            .map_err(|e| e.to_string())?;
        if order == PrerequisiteOrder::EvidenceFirst {
            ref_two
                .observe_director_award_with_verified_parent(
                    &award_bytes,
                    vec![IngressCausalParent::TickReceipt {
                        receipt_ref: two_pkg_ref,
                    }],
                )
                .map_err(|e| e.to_string())?;
            let mut ord = 2_u64;
            for &ms in director_clock_steps_ms {
                ref_two
                    .advance_director_time_ticketed(ms, ord)
                    .map_err(|e| e.to_string())?;
                ord = ord.saturating_add(1);
            }
        } else {
            let mut ord = 1_u64;
            for &ms in director_clock_steps_ms {
                ref_two
                    .advance_director_time_ticketed(ms, ord)
                    .map_err(|e| e.to_string())?;
                ord = ord.saturating_add(1);
            }
            ref_two
                .observe_director_award_with_verified_parent(
                    &award_bytes,
                    vec![IngressCausalParent::TickReceipt {
                        receipt_ref: two_pkg_ref,
                    }],
                )
                .map_err(|e| e.to_string())?;
        }
        let dir_wl = ref_two
            .director_worldline_id()
            .ok_or_else(|| "missing director worldline".to_owned())?;
        let order_tag = if order == PrerequisiteOrder::EvidenceFirst {
            "evidence_first"
        } else {
            "due_time_first"
        };
        let dir_anchor = extract_worldline_tip_anchor_from_reference_host(
            ref_two,
            dir_wl,
            &format!("independent_reference_director_run:{order_tag}@echo-845b531"),
        )?;
        let subj_anchor = SubjectHistoricalAnchorV1 {
            anchor_provenance:
                "independent_chat_only_control_verified:w0-b01..=w0-b16@echo-845b531".to_owned(),
            anchor_origin: AnchorOriginKind::RegeneratedReferenceFixture,
            expected_frontier_tick: two_pkg_ref.worldline_tick_after.as_u64(),
            expected_tip_state_root: chat_only_root,
            expected_tip_commit_hash: two_pkg_ref.commit_hash,
        };
        Ok((Some(subj_anchor), Some(dir_anchor)))
    }

    /// Mints an independent dual-world [`TrustedVerificationPolicyV1`] from a separately executed
    /// reference [`TrustedGateA1Host`] fixture (`P07`; `demo-kernel` only).
    ///
    /// # Errors
    ///
    /// Returns an error string if the reference host lacks required worldlines or provenance.
    #[cfg(feature = "demo-kernel")]
    pub fn mint_from_independent_reference_host(
        session_id: &str,
        ref_host: &TrustedGateA1Host,
        provenance_tag: &str,
    ) -> Result<Self, String> {
        let mut base = Self::mint_scene_04_out_of_band(session_id, AnchorPolicy::Unanchored)?;
        let chat_wl = ref_host.chat_worldline_id();
        let dir_wl = ref_host
            .director_worldline_id()
            .ok_or_else(|| "reference host missing W_director".to_owned())?;
        base.expected_subject_tip_anchor = Some(extract_worldline_tip_anchor_from_reference_host(
            ref_host,
            chat_wl,
            &format!("{provenance_tag}:w_chat"),
        )?);
        base.expected_director_tip_anchor = Some(extract_worldline_tip_anchor_from_reference_host(
            ref_host,
            dir_wl,
            &format!("{provenance_tag}:w_director"),
        )?);
        Ok(base)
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

/// Builds an honest Scene 04 canonical CBOR bundle in either [`PrerequisiteOrder`] (`demo-kernel` only; excluded from `pkg-verifier` per `P10`).
///
/// # Errors
///
/// Returns an error string if host execution or bundle export fails.
#[cfg(feature = "demo-kernel")]
pub fn build_honest_bundle_with_arrival_order(
    session_id: &str,
    order: PrerequisiteOrder,
) -> Result<Vec<u8>, String> {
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
