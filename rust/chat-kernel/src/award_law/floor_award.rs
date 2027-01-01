//! Canonical `AwardSourceRefV1` and `FloorAwardV1` domain schemas and CBOR codecs.

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use serde::{Deserialize, Serialize};
use warp_core::{CAUSAL_TICK_RECEIPT_REF_LEN, CausalTickReceiptRef, Hash};

use crate::ids::domain_hash;

use super::cbor_helpers::{
    as_exact_map, as_map, cbytes, cmap, copt_text, ctext, cu64, opt_text, req_fixed_bytes,
    req_text, req_u64, req_val,
};
use super::{
    AwardDerivationError, FLOOR_AWARD_LAW_V1, FLOOR_AWARD_SCHEMA_V1, MAX_AWARD_ENVELOPE_BYTES,
    check_ident,
};

/// Provenance posture of the source transition reference carried inside [`FloorAwardV1`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "posture", rename_all = "snake_case")]
pub enum AwardSourceRefV1 {
    /// Gate A application-witnessed commit evidence (before ticketed `TrustedRuntimeHost` admission).
    ApplicationWitnessed {
        /// Subject worldline identifier (`[u8; 32]`).
        subject_worldline: [u8; 32],
        /// Committed `WorldlineTick` after the award transition (`> 0`).
        worldline_tick_after: u64,
        /// Snapshot commit hash (`[u8; 32]`).
        commit_hash: Hash,
        /// Post-transition `WarpState::state_root` (`[u8; 32]`).
        state_root: Hash,
        /// `TickReceipt::digest()` (`[u8; 32]`).
        receipt_digest: Hash,
        /// `WarpTickPatchV1::digest()` (`[u8; 32]`).
        patch_digest: Hash,
    },
    /// Gate A.1 native ticketed Echo `CausalTickReceiptRef` (`176` canonical bytes).
    TicketedReceipt {
        /// Exact `CausalTickReceiptRef` (`176` canonical bytes) resolved against Echo's runtime WAL and provenance store.
        receipt_ref_bytes: Vec<u8>,
        /// Post-transition `WarpState::state_root` (`[u8; 32]`).
        state_root: Hash,
        /// `WarpTickPatchV1::digest()` (`[u8; 32]`).
        patch_digest: Hash,
    },
}

impl AwardSourceRefV1 {
    /// Constructs a [`AwardSourceRefV1::TicketedReceipt`] from a native [`CausalTickReceiptRef`].
    #[must_use]
    pub fn from_ticketed(
        receipt_ref: CausalTickReceiptRef,
        state_root: Hash,
        patch_digest: Hash,
    ) -> Self {
        Self::TicketedReceipt {
            receipt_ref_bytes: receipt_ref.to_canonical_bytes().to_vec(),
            state_root,
            patch_digest,
        }
    }

    /// Extracts the native [`CausalTickReceiptRef`] when this reference uses ticketed admission.
    #[must_use]
    pub fn ticketed_receipt_ref(&self) -> Option<CausalTickReceiptRef> {
        match self {
            Self::ApplicationWitnessed { .. } => None,
            Self::TicketedReceipt {
                receipt_ref_bytes, ..
            } => <[u8; CAUSAL_TICK_RECEIPT_REF_LEN]>::try_from(receipt_ref_bytes.as_slice())
                .ok()
                .map(CausalTickReceiptRef::from_canonical_bytes),
        }
    }

    /// Subject worldline 32-byte ID.
    #[must_use]
    pub fn subject_worldline_bytes(&self) -> [u8; 32] {
        match self {
            Self::ApplicationWitnessed {
                subject_worldline, ..
            } => *subject_worldline,
            Self::TicketedReceipt { .. } => self
                .ticketed_receipt_ref()
                .map_or([0; 32], |r| *r.worldline_id.as_bytes()),
        }
    }

    /// Worldline frontier tick after the transition.
    #[must_use]
    pub fn worldline_tick_after(&self) -> u64 {
        match self {
            Self::ApplicationWitnessed {
                worldline_tick_after,
                ..
            } => *worldline_tick_after,
            Self::TicketedReceipt { .. } => self
                .ticketed_receipt_ref()
                .map_or(0, |r| r.worldline_tick_after.as_u64()),
        }
    }

    /// Snapshot commit hash of the transition.
    #[must_use]
    pub fn commit_hash(&self) -> Hash {
        match self {
            Self::ApplicationWitnessed { commit_hash, .. } => *commit_hash,
            Self::TicketedReceipt { .. } => self
                .ticketed_receipt_ref()
                .map_or([0; 32], |r| r.commit_hash),
        }
    }

    /// Post-transition `WarpState` root hash.
    #[must_use]
    pub const fn state_root(&self) -> Hash {
        match self {
            Self::ApplicationWitnessed { state_root, .. }
            | Self::TicketedReceipt { state_root, .. } => *state_root,
        }
    }

    /// `TickReceipt` content digest.
    #[must_use]
    pub fn receipt_digest(&self) -> Hash {
        match self {
            Self::ApplicationWitnessed { receipt_digest, .. } => *receipt_digest,
            Self::TicketedReceipt { .. } => self
                .ticketed_receipt_ref()
                .map_or([0; 32], |r| r.receipt_content_digest),
        }
    }

    /// `WarpTickPatchV1` digest.
    #[must_use]
    pub const fn patch_digest(&self) -> Hash {
        match self {
            Self::ApplicationWitnessed { patch_digest, .. }
            | Self::TicketedReceipt { patch_digest, .. } => *patch_digest,
        }
    }
}

/// Pure chat domain fact derived from an applied round-resolution floor award (§4.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorAwardV1 {
    /// Pinned schema version (`"desk.exp.floor_award/v1"`).
    pub schema_version: String,
    /// Pinned derivation law (`"desk.exp.derive_floor_award/v1"`).
    pub law_version: String,
    /// Source transition coordinate (`ApplicationWitnessed` in Gate A, `TicketedReceipt` in Gate A.1).
    pub source_ref: AwardSourceRefV1,
    /// Human-readable subject branch label (`"w0"`).
    pub subject_branch: String,
    /// Writer head tag that committed the transition (`"default"` or explicit writer key).
    pub writer_tag: String,
    /// Room identifier (`"synth-lab-123"`).
    pub room_id: String,
    /// Room epoch at which the round resolved (`5` in Scene 04).
    pub epoch: u64,
    /// Retired `BidRound` identifier (`"w0-round-3"`).
    pub round_id: String,
    /// Winning `BidSlot` identifier (`"w0-round-3-slot-codex"`).
    pub winning_slot_id: String,
    /// Newly materialized `FloorLease` identifier (`"w0-lease-3"`).
    pub lease_id: String,
    /// Winning participant identifier (`"codex"`).
    pub winner_agent_id: String,
    /// Committed `GenerationInvocation` identifier ONLY if already materialized in `after` (`None` at `resolve_bids`).
    pub invocation_id: Option<String>,
}

impl FloorAwardV1 {
    /// Encodes this [`FloorAwardV1`] into deterministic `edict.canonical-cbor/v1` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AwardDerivationError`] if field bounds or canonical encoding fail.
    pub fn to_canonical_cbor(&self) -> Result<Vec<u8>, AwardDerivationError> {
        self.validate_fields()?;
        let val = self.to_canonical_value();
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

    /// Decodes and authenticates a [`FloorAwardV1`] from canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AwardDerivationError`] on oversized, malformed, non-canonical, or schema-mismatched input.
    pub fn from_canonical_cbor(bytes: &[u8]) -> Result<Self, AwardDerivationError> {
        if bytes.len() > MAX_AWARD_ENVELOPE_BYTES {
            return Err(AwardDerivationError::PayloadTooLarge {
                actual: bytes.len(),
                limit: MAX_AWARD_ENVELOPE_BYTES,
            });
        }
        let val = decode_canonical_cbor_v1(bytes)
            .map_err(|e| AwardDerivationError::CanonicalDecoding(e.to_string()))?;
        let parsed = Self::from_canonical_value(&val)?;
        parsed.validate_fields()?;
        let reencoded = parsed.to_canonical_cbor()?;
        if reencoded != bytes {
            return Err(AwardDerivationError::NonCanonicalRoundTrip);
        }
        Ok(parsed)
    }

    /// Computes a domain-separated 32-byte BLAKE3 digest of this award's canonical CBOR bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AwardDerivationError`] if canonical serialization fails.
    pub fn canonical_digest(&self) -> Result<Hash, AwardDerivationError> {
        let bytes = self.to_canonical_cbor()?;
        Ok(domain_hash("desk:exp:floor-award:v1", &[&bytes]))
    }

    pub(super) fn validate_fields(&self) -> Result<(), AwardDerivationError> {
        if self.schema_version != FLOOR_AWARD_SCHEMA_V1 {
            return Err(AwardDerivationError::UnsupportedSchemaVersion(
                self.schema_version.clone(),
            ));
        }
        if self.law_version != FLOOR_AWARD_LAW_V1 {
            return Err(AwardDerivationError::UnsupportedLawVersion(
                self.law_version.clone(),
            ));
        }
        for (field, val) in [
            ("subject_branch", self.subject_branch.as_str()),
            ("writer_tag", self.writer_tag.as_str()),
            ("room_id", self.room_id.as_str()),
            ("round_id", self.round_id.as_str()),
            ("winning_slot_id", self.winning_slot_id.as_str()),
            ("lease_id", self.lease_id.as_str()),
            ("winner_agent_id", self.winner_agent_id.as_str()),
        ] {
            check_ident(field, val)?;
        }
        if let Some(inv) = &self.invocation_id {
            check_ident("invocation_id", inv)?;
        }
        if let AwardSourceRefV1::TicketedReceipt {
            receipt_ref_bytes, ..
        } = &self.source_ref
            && receipt_ref_bytes.len() != CAUSAL_TICK_RECEIPT_REF_LEN
        {
            return Err(AwardDerivationError::InvalidSourceCoordinate(format!(
                "ticketed receipt_ref_bytes must be {CAUSAL_TICK_RECEIPT_REF_LEN} bytes, got {}",
                receipt_ref_bytes.len()
            )));
        }
        if self.source_ref.worldline_tick_after() == 0 {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "worldline_tick_after must be > 0".to_owned(),
            ));
        }
        Ok(())
    }

    pub(super) fn to_canonical_value(&self) -> CanonicalValueV1 {
        let src_val = match &self.source_ref {
            AwardSourceRefV1::ApplicationWitnessed {
                subject_worldline,
                worldline_tick_after,
                commit_hash,
                state_root,
                receipt_digest,
                patch_digest,
            } => cmap(vec![
                ("commit_hash", cbytes(commit_hash)),
                ("patch_digest", cbytes(patch_digest)),
                ("posture", ctext("application_witnessed")),
                ("receipt_digest", cbytes(receipt_digest)),
                ("state_root", cbytes(state_root)),
                ("subject_worldline", cbytes(subject_worldline)),
                ("worldline_tick_after", cu64(*worldline_tick_after)),
            ]),
            AwardSourceRefV1::TicketedReceipt {
                receipt_ref_bytes,
                state_root,
                patch_digest,
            } => cmap(vec![
                ("patch_digest", cbytes(patch_digest)),
                ("posture", ctext("ticketed_receipt")),
                ("receipt_ref_bytes", cbytes(receipt_ref_bytes)),
                ("state_root", cbytes(state_root)),
            ]),
        };

        cmap(vec![
            ("epoch", cu64(self.epoch)),
            ("invocation_id", copt_text(self.invocation_id.as_deref())),
            ("law_version", ctext(&self.law_version)),
            ("lease_id", ctext(&self.lease_id)),
            ("room_id", ctext(&self.room_id)),
            ("round_id", ctext(&self.round_id)),
            ("schema_version", ctext(&self.schema_version)),
            ("source_ref", src_val),
            ("subject_branch", ctext(&self.subject_branch)),
            ("winner_agent_id", ctext(&self.winner_agent_id)),
            ("winning_slot_id", ctext(&self.winning_slot_id)),
            ("writer_tag", ctext(&self.writer_tag)),
        ])
    }

    pub(super) fn from_canonical_value(
        val: &CanonicalValueV1,
    ) -> Result<Self, AwardDerivationError> {
        let entries = as_exact_map(val, "FloorAwardV1", 12)?;
        let src_entries = as_map(req_val(entries, "source_ref")?, "AwardSourceRefV1")?;
        let posture = req_text(src_entries, "posture")?;
        let source_ref = match posture {
            "application_witnessed" => {
                if src_entries.len() != 7 {
                    return Err(AwardDerivationError::MalformedCanonicalStructure(
                        "application_witnessed source_ref requires 7 fields".to_owned(),
                    ));
                }
                AwardSourceRefV1::ApplicationWitnessed {
                    subject_worldline: req_fixed_bytes::<32>(src_entries, "subject_worldline")?,
                    worldline_tick_after: req_u64(src_entries, "worldline_tick_after")?,
                    commit_hash: req_fixed_bytes::<32>(src_entries, "commit_hash")?,
                    state_root: req_fixed_bytes::<32>(src_entries, "state_root")?,
                    receipt_digest: req_fixed_bytes::<32>(src_entries, "receipt_digest")?,
                    patch_digest: req_fixed_bytes::<32>(src_entries, "patch_digest")?,
                }
            }
            "ticketed_receipt" => {
                if src_entries.len() != 4 {
                    return Err(AwardDerivationError::MalformedCanonicalStructure(
                        "ticketed_receipt source_ref requires 4 fields".to_owned(),
                    ));
                }
                AwardSourceRefV1::TicketedReceipt {
                    receipt_ref_bytes: req_fixed_bytes::<CAUSAL_TICK_RECEIPT_REF_LEN>(
                        src_entries,
                        "receipt_ref_bytes",
                    )?
                    .to_vec(),
                    state_root: req_fixed_bytes::<32>(src_entries, "state_root")?,
                    patch_digest: req_fixed_bytes::<32>(src_entries, "patch_digest")?,
                }
            }
            other => {
                return Err(AwardDerivationError::MalformedCanonicalStructure(format!(
                    "unknown source_ref posture '{other}'"
                )));
            }
        };

        Ok(Self {
            schema_version: req_text(entries, "schema_version")?.to_owned(),
            law_version: req_text(entries, "law_version")?.to_owned(),
            source_ref,
            subject_branch: req_text(entries, "subject_branch")?.to_owned(),
            writer_tag: req_text(entries, "writer_tag")?.to_owned(),
            room_id: req_text(entries, "room_id")?.to_owned(),
            epoch: req_u64(entries, "epoch")?,
            round_id: req_text(entries, "round_id")?.to_owned(),
            winning_slot_id: req_text(entries, "winning_slot_id")?.to_owned(),
            lease_id: req_text(entries, "lease_id")?.to_owned(),
            winner_agent_id: req_text(entries, "winner_agent_id")?.to_owned(),
            invocation_id: opt_text(entries, "invocation_id")?,
        })
    }
}
