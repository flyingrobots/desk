//! Separate `RoundSelectorV1`, `DirectorRequestBindingV1`, and `BoundFloorAwardEnvelopeV1` schemas.

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use serde::{Deserialize, Serialize};
use warp_core::Hash;

use crate::ids::domain_hash;

use super::cbor_helpers::{
    as_exact_map, cbytes, cmap, ctext, cu32, req_fixed_bytes, req_text, req_u32, req_val,
};
use super::floor_award::FloorAwardV1;
use super::{
    AwardDerivationError, BOUND_FLOOR_AWARD_ENVELOPE_SCHEMA_V1, DIRECTOR_REQUEST_BINDING_SCHEMA_V1,
    MAX_AWARD_ENVELOPE_BYTES, check_ident,
};

/// Role-based selector identifying which resolved round the director cue observes (§1:
/// *"The cue selects the round and role, never the winning actor, cut number or a hardcoded lease ID."*).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSelectorV1 {
    /// Expected room identifier (`"synth-lab-123"`).
    pub room_id: String,
    /// 1-based ordinal among resolved bid rounds on `subject_branch` (`2` for Scene 04's follow-up bot round!).
    pub resolved_bid_round_ordinal: u32,
    /// Expected `consecutive_bots` count entering the round (`1` for the follow-up bot round after Agy's AirTag reply).
    pub expected_consecutive_bots_before: u32,
}

/// Separate director request binding kept distinct from [`FloorAwardV1`] (§4.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorRequestBindingV1 {
    /// Pinned schema version (`"desk.exp.director_request_binding/v1"`).
    pub schema_version: String,
    /// Show revision identifier (`"the-message-that-never-appeared@m1"`).
    pub show_revision: String,
    /// Presentation session identifier (rejects stale deliveries from old sessions).
    pub session_id: String,
    /// Receiving director branch name (`"w_director"`).
    pub director_branch: String,
    /// Storyboard cue identifier (`"scene-04-arbitration-focus"`).
    pub cue_id: String,
    /// Stable retry-idempotent action index within the cue (`0`).
    pub action_index: u32,
    /// Stable request identifier binding attempts to acknowledgments.
    pub request_id: String,
    /// Expected subject worldline branch (`"w0"`).
    pub subject_branch: String,
    /// Expected subject genesis/replay base state root (`[u8; 32]`).
    pub expected_subject_genesis_root: Hash,
    /// Role-based round selector (never hardcodes winner, cut number, or lease ID).
    pub selector: RoundSelectorV1,
}

impl DirectorRequestBindingV1 {
    fn validate_fields(&self) -> Result<(), AwardDerivationError> {
        if self.schema_version != DIRECTOR_REQUEST_BINDING_SCHEMA_V1 {
            return Err(AwardDerivationError::UnsupportedSchemaVersion(
                self.schema_version.clone(),
            ));
        }
        for (field, val) in [
            ("show_revision", self.show_revision.as_str()),
            ("session_id", self.session_id.as_str()),
            ("director_branch", self.director_branch.as_str()),
            ("cue_id", self.cue_id.as_str()),
            ("request_id", self.request_id.as_str()),
            ("subject_branch", self.subject_branch.as_str()),
            ("selector.room_id", self.selector.room_id.as_str()),
        ] {
            check_ident(field, val)?;
        }
        if self.selector.resolved_bid_round_ordinal == 0 {
            return Err(AwardDerivationError::SelectorMismatch(
                "resolved_bid_round_ordinal must be >= 1".to_owned(),
            ));
        }
        Ok(())
    }

    fn to_canonical_value(&self) -> CanonicalValueV1 {
        cmap(vec![
            ("action_index", cu32(self.action_index)),
            ("cue_id", ctext(&self.cue_id)),
            ("director_branch", ctext(&self.director_branch)),
            (
                "expected_subject_genesis_root",
                cbytes(&self.expected_subject_genesis_root),
            ),
            ("request_id", ctext(&self.request_id)),
            ("schema_version", ctext(&self.schema_version)),
            (
                "selector",
                cmap(vec![
                    (
                        "expected_consecutive_bots_before",
                        cu32(self.selector.expected_consecutive_bots_before),
                    ),
                    (
                        "resolved_bid_round_ordinal",
                        cu32(self.selector.resolved_bid_round_ordinal),
                    ),
                    ("room_id", ctext(&self.selector.room_id)),
                ]),
            ),
            ("session_id", ctext(&self.session_id)),
            ("show_revision", ctext(&self.show_revision)),
            ("subject_branch", ctext(&self.subject_branch)),
        ])
    }

    fn from_canonical_value(val: &CanonicalValueV1) -> Result<Self, AwardDerivationError> {
        let entries = as_exact_map(val, "DirectorRequestBindingV1", 10)?;
        let sel_entries = as_exact_map(req_val(entries, "selector")?, "RoundSelectorV1", 3)?;
        Ok(Self {
            schema_version: req_text(entries, "schema_version")?.to_owned(),
            show_revision: req_text(entries, "show_revision")?.to_owned(),
            session_id: req_text(entries, "session_id")?.to_owned(),
            director_branch: req_text(entries, "director_branch")?.to_owned(),
            cue_id: req_text(entries, "cue_id")?.to_owned(),
            action_index: req_u32(entries, "action_index")?,
            request_id: req_text(entries, "request_id")?.to_owned(),
            subject_branch: req_text(entries, "subject_branch")?.to_owned(),
            expected_subject_genesis_root: req_fixed_bytes::<32>(
                entries,
                "expected_subject_genesis_root",
            )?,
            selector: RoundSelectorV1 {
                room_id: req_text(sel_entries, "room_id")?.to_owned(),
                resolved_bid_round_ordinal: req_u32(sel_entries, "resolved_bid_round_ordinal")?,
                expected_consecutive_bots_before: req_u32(
                    sel_entries,
                    "expected_consecutive_bots_before",
                )?,
            },
        })
    }
}

/// Canonical courier payload pairing a [`FloorAwardV1`] domain observation with its [`DirectorRequestBindingV1`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundFloorAwardEnvelopeV1 {
    /// Pinned envelope schema (`"desk.exp.bound_floor_award_envelope/v1"`).
    pub schema_version: String,
    /// Separate director request binding.
    pub binding: DirectorRequestBindingV1,
    /// Derived chat floor award observation.
    pub award: FloorAwardV1,
}

impl BoundFloorAwardEnvelopeV1 {
    /// Constructs a bound envelope from `binding` and `award`.
    #[must_use]
    pub fn new(binding: DirectorRequestBindingV1, award: FloorAwardV1) -> Self {
        Self {
            schema_version: BOUND_FLOOR_AWARD_ENVELOPE_SCHEMA_V1.to_owned(),
            binding,
            award,
        }
    }

    /// Encodes this bound envelope into deterministic `edict.canonical-cbor/v1` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AwardDerivationError`] if field bounds or canonical encoding fail.
    pub fn to_canonical_cbor(&self) -> Result<Vec<u8>, AwardDerivationError> {
        self.validate_fields()?;
        let val = cmap(vec![
            ("award", self.award.to_canonical_value()),
            ("binding", self.binding.to_canonical_value()),
            ("schema_version", ctext(&self.schema_version)),
        ]);
        let bytes = encode_canonical_cbor_v1(&val)
            .map_err(|e| AwardDerivationError::CanonicalEncoding(e.to_string()))?;
        if bytes.len() > MAX_AWARD_ENVELOPE_BYTES {
            return Err(AwardDerivationError::PayloadTooLarge {
                actual: bytes.len(),
                limit: MAX_AWARD_ENVELOPE_BYTES,
            });
        }
        Ok(bytes)
    }

    /// Decodes and authenticates a [`BoundFloorAwardEnvelopeV1`] from canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AwardDerivationError`] on malformed, non-canonical, oversized, or schema-mismatched bytes.
    pub fn from_canonical_cbor(bytes: &[u8]) -> Result<Self, AwardDerivationError> {
        if bytes.len() > MAX_AWARD_ENVELOPE_BYTES {
            return Err(AwardDerivationError::PayloadTooLarge {
                actual: bytes.len(),
                limit: MAX_AWARD_ENVELOPE_BYTES,
            });
        }
        let val = decode_canonical_cbor_v1(bytes)
            .map_err(|e| AwardDerivationError::CanonicalDecoding(e.to_string()))?;
        let entries = as_exact_map(&val, "BoundFloorAwardEnvelopeV1", 3)?;
        let parsed = Self {
            schema_version: req_text(entries, "schema_version")?.to_owned(),
            binding: DirectorRequestBindingV1::from_canonical_value(req_val(entries, "binding")?)?,
            award: FloorAwardV1::from_canonical_value(req_val(entries, "award")?)?,
        };
        parsed.validate_fields()?;
        if parsed.to_canonical_cbor()? != bytes {
            return Err(AwardDerivationError::NonCanonicalRoundTrip);
        }
        Ok(parsed)
    }

    /// Computes a domain-separated 32-byte BLAKE3 digest over the exact canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AwardDerivationError`] if canonical serialization fails.
    pub fn canonical_digest(&self) -> Result<Hash, AwardDerivationError> {
        let bytes = self.to_canonical_cbor()?;
        Ok(domain_hash("desk:exp:bound-floor-award:v1", &[&bytes]))
    }

    fn validate_fields(&self) -> Result<(), AwardDerivationError> {
        if self.schema_version != BOUND_FLOOR_AWARD_ENVELOPE_SCHEMA_V1 {
            return Err(AwardDerivationError::UnsupportedSchemaVersion(
                self.schema_version.clone(),
            ));
        }
        self.binding.validate_fields()?;
        self.award.validate_fields()?;
        if self.binding.subject_branch != self.award.subject_branch {
            return Err(AwardDerivationError::BranchMismatch {
                expected: self.binding.subject_branch.clone(),
                actual: self.award.subject_branch.clone(),
            });
        }
        if self.binding.selector.room_id != self.award.room_id {
            return Err(AwardDerivationError::RoomMismatch {
                expected: self.binding.selector.room_id.clone(),
                actual: self.award.room_id.clone(),
            });
        }
        Ok(())
    }
}
