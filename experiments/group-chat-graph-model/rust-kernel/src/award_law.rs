//! Pure versioned domain observation law `derive_floor_award` (`flyingrobots/desk#127`, Gate A / A.1 §4).
//!
//! Derives canonical [`FloorAwardV1`] bytes strictly from a pre-transition [`WarpState`],
//! an applied [`AppliedAwardTransition`], and a post-transition [`WarpState`] — never from
//! fixture labels, DOM state, or mutable side tables. Keeps show revision, cue ID, and request ID
//! in a separate [`DirectorRequestBindingV1`] envelope so chat domain facts remain decoupled
//! from presentation scheduling.

#![deny(clippy::arithmetic_side_effects)]

use core::fmt;

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use serde::{Deserialize, Serialize};
use warp_core::{
    CAUSAL_TICK_RECEIPT_REF_LEN, CausalTickReceiptRef, GlobalTick, Hash, TickReceipt,
    TickReceiptDisposition, WarpId, WarpState, WarpTickPatchV1, WorldlineId, WorldlineState,
    WorldlineTick,
};

use crate::cbor_atoms::{FloorPhase, LeaseGrantBasis};
use crate::ids::domain_hash;
use crate::room_view::RoomSnapshot;
use crate::rules::{CMD_RESOLVE_BIDS, rule_id_for_name};
use crate::schema::lease_node_id;

/// Canonical schema version string for [`FloorAwardV1`].
pub const FLOOR_AWARD_SCHEMA_V1: &str = "desk.exp.floor_award/v1";
/// Canonical derivation law version string for [`derive_floor_award`].
pub const FLOOR_AWARD_LAW_V1: &str = "desk.exp.derive_floor_award/v1";
/// Canonical schema version string for [`DirectorRequestBindingV1`].
pub const DIRECTOR_REQUEST_BINDING_SCHEMA_V1: &str = "desk.exp.director_request_binding/v1";
/// Canonical schema version string for [`BoundFloorAwardEnvelopeV1`].
pub const BOUND_FLOOR_AWARD_ENVELOPE_SCHEMA_V1: &str = "desk.exp.bound_floor_award_envelope/v1";
/// Canonical generated-contract rule name for `OP_RESOLVE_BIDS` (`0x4348_0004` = `1128792068`)
/// when installed through `TrustedRuntimeHost::register_contract_package` (`A.1.2`).
pub const CONTRACT_CMD_RESOLVE_BIDS: &str =
    "cmd/contract/434841545f434f4e54524143545f534348454d415f56315f3834354235333130/1128792068/resolveBids";

/// Maximum encoded byte length accepted for one [`FloorAwardV1`] or [`BoundFloorAwardEnvelopeV1`].
pub const MAX_AWARD_ENVELOPE_BYTES: usize = 8 * 1024;
/// Maximum byte length of any identifier string inside [`FloorAwardV1`] or [`DirectorRequestBindingV1`].
pub const MAX_AWARD_IDENTIFIER_LEN: usize = 128;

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
        let bytes = encode_canonical_cbor_v1(&val).map_err(|e| {
            AwardDerivationError::CanonicalEncoding(e.to_string())
        })?;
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

    fn validate_fields(&self) -> Result<(), AwardDerivationError> {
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

    fn to_canonical_value(&self) -> CanonicalValueV1 {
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

    fn from_canonical_value(val: &CanonicalValueV1) -> Result<Self, AwardDerivationError> {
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

/// Transition evidence passed into [`derive_floor_award`] (§4.1–4.2).
pub struct AppliedAwardTransition<'a> {
    /// Root room `WarpId`.
    pub warp_id: WarpId,
    /// Known room participant handles in seat order.
    pub participant_ids: &'a [String],
    /// Expected subject worldline ID (`WorldlineId`).
    pub expected_worldline_id: WorldlineId,
    /// Expected human-readable subject branch (`"w0"`).
    pub expected_branch: &'a str,
    /// Expected writer tag (`"default"`).
    pub expected_writer_tag: &'a str,
    /// Actual subject worldline ID of the transition.
    pub actual_worldline_id: WorldlineId,
    /// Actual human-readable subject branch of the transition.
    pub actual_branch: &'a str,
    /// Actual writer tag of the transition.
    pub actual_writer_tag: &'a str,
    /// Worldline frontier tick after the transition (`> 0`).
    pub worldline_tick_after: WorldlineTick,
    /// Global commit tick if executed under a runtime coordinator (`None` on direct engine commit).
    pub commit_global_tick: Option<GlobalTick>,
    /// Snapshot commit hash (`[u8; 32]`).
    pub commit_hash: Hash,
    /// Native `TickReceipt` emitted by Echo for this transition.
    pub receipt: &'a TickReceipt,
    /// Native `WarpTickPatchV1` emitted by Echo for this transition.
    pub patch: &'a WarpTickPatchV1,
    /// Optional ticketed `CausalTickReceiptRef` when executed through `TrustedRuntimeHost`.
    pub ticketed_receipt_ref: Option<CausalTickReceiptRef>,
}

/// Typed fail-closed errors returned by [`derive_floor_award`] and canonical codecs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AwardDerivationError {
    /// Subject `WorldlineId` did not match expected branch identity.
    WorldlineMismatch {
        /// Expected 32-byte worldline ID.
        expected: WorldlineId,
        /// Observed 32-byte worldline ID.
        actual: WorldlineId,
    },
    /// Human-readable branch name did not match expected branch.
    BranchMismatch {
        /// Expected branch name.
        expected: String,
        /// Observed branch name.
        actual: String,
    },
    /// Writer head tag did not match expected writer.
    WriterMismatch {
        /// Expected writer tag.
        expected: String,
        /// Observed writer tag.
        actual: String,
    },
    /// Room ID changed across `before`/`after` or disagreed with binding selector.
    RoomMismatch {
        /// Expected room ID.
        expected: String,
        /// Observed room ID.
        actual: String,
    },
    /// Source coordinate or ticketed `CausalTickReceiptRef` disagreed with the transition.
    InvalidSourceCoordinate(String),
    /// `WarpTickPatchV1` failed digest validation or failed to transform `before` into `after`.
    PatchVerificationFailed(String),
    /// `TickReceipt` contained zero applied `cmd/chat/resolve_bids` entries (e.g. `NoMatch` or rejected).
    NoAppliedResolveBids {
        /// Number of receipt entries inspected.
        entry_count: usize,
    },
    /// `TickReceipt` had multiple applied entries, leaving award attribution ambiguous.
    AmbiguousAppliedTransition {
        /// Count of applied entries in the receipt.
        applied_count: usize,
    },
    /// Pre-transition room did not have an active `BidRound` in `Bidding` phase.
    MissingPreTransitionRound,
    /// Completed `BidRound` resolved to `Idle` with no qualifying winner.
    NoLeaseAwarded {
        /// Retired round ID.
        round_id: String,
    },
    /// Post-transition lease already existed in `before` rather than being newly created by `patch`.
    PreexistingLease {
        /// Unchanged lease ID.
        lease_id: String,
    },
    /// Post-transition lease basis, epoch, round, or holder was inconsistent with `before` and `patch`.
    InconsistentLeaseState(String),
    /// Selector ordinal or consecutive-bot precondition did not match.
    SelectorMismatch(String),
    /// Room state reading failed.
    RoomDecode(String),
    /// Unsupported schema version string.
    UnsupportedSchemaVersion(String),
    /// Unsupported derivation law version string.
    UnsupportedLawVersion(String),
    /// Identifier was empty or exceeded [`MAX_AWARD_IDENTIFIER_LEN`].
    InvalidIdentifier {
        /// Field name.
        field: &'static str,
        /// Detail string.
        detail: String,
    },
    /// Canonical CBOR payload exceeded [`MAX_AWARD_ENVELOPE_BYTES`].
    PayloadTooLarge {
        /// Actual byte count.
        actual: usize,
        /// Maximum allowed byte count.
        limit: usize,
    },
    /// Canonical CBOR encoding failed.
    CanonicalEncoding(String),
    /// Canonical CBOR decoding failed (malformed, trailing, duplicate keys, or non-canonical).
    CanonicalDecoding(String),
    /// Structural shape inside canonical CBOR did not match the pinned schema.
    MalformedCanonicalStructure(String),
    /// Decoded value did not re-encode to identical bytes.
    NonCanonicalRoundTrip,
}

impl fmt::Display for AwardDerivationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorldlineMismatch { expected, actual } => {
                write!(
                    f,
                    "subject worldline mismatch: expected {expected:?}, got {actual:?}"
                )
            }
            Self::BranchMismatch { expected, actual } => {
                write!(
                    f,
                    "subject branch mismatch: expected '{expected}', got '{actual}'"
                )
            }
            Self::WriterMismatch { expected, actual } => {
                write!(
                    f,
                    "subject writer mismatch: expected '{expected}', got '{actual}'"
                )
            }
            Self::RoomMismatch { expected, actual } => {
                write!(f, "room id mismatch: expected '{expected}', got '{actual}'")
            }
            Self::InvalidSourceCoordinate(detail) => {
                write!(f, "invalid award source coordinate: {detail}")
            }
            Self::PatchVerificationFailed(detail) => {
                write!(f, "tick patch verification failed: {detail}")
            }
            Self::NoAppliedResolveBids { entry_count } => write!(
                f,
                "tick receipt contained no applied cmd/chat/resolve_bids rule across {entry_count} entries"
            ),
            Self::AmbiguousAppliedTransition { applied_count } => write!(
                f,
                "ambiguous transition with {applied_count} applied receipt entries"
            ),
            Self::MissingPreTransitionRound => {
                write!(f, "pre-transition state lacked an active bidding round")
            }
            Self::NoLeaseAwarded { round_id } => {
                write!(f, "round '{round_id}' resolved without awarding a lease")
            }
            Self::PreexistingLease { lease_id } => write!(
                f,
                "post-transition lease '{lease_id}' already existed before patch"
            ),
            Self::InconsistentLeaseState(detail) => {
                write!(f, "inconsistent post-transition lease state: {detail}")
            }
            Self::SelectorMismatch(detail) => write!(f, "award selector mismatch: {detail}"),
            Self::RoomDecode(detail) => write!(f, "room state decode failed: {detail}"),
            Self::UnsupportedSchemaVersion(ver) => {
                write!(f, "unsupported award schema version: {ver}")
            }
            Self::UnsupportedLawVersion(ver) => {
                write!(f, "unsupported award derivation law version: {ver}")
            }
            Self::InvalidIdentifier { field, detail } => {
                write!(f, "invalid identifier '{field}': {detail}")
            }
            Self::PayloadTooLarge { actual, limit } => {
                write!(f, "award payload {actual} bytes exceeds {limit}-byte limit")
            }
            Self::CanonicalEncoding(detail) => {
                write!(f, "canonical cbor encoding failed: {detail}")
            }
            Self::CanonicalDecoding(detail) => {
                write!(f, "canonical cbor decoding failed: {detail}")
            }
            Self::MalformedCanonicalStructure(detail) => {
                write!(f, "malformed canonical award structure: {detail}")
            }
            Self::NonCanonicalRoundTrip => {
                write!(
                    f,
                    "decoded award payload did not re-encode to identical canonical bytes"
                )
            }
        }
    }
}

impl std::error::Error for AwardDerivationError {}

/// Derives a canonical [`FloorAwardV1`] strictly from `(before, applied_transition, after)` (§4.2).
///
/// Enforces:
/// 1. Exact worldline, branch, writer, and `worldline_tick_after > 0` coordinates (plus full
///    `CausalTickReceiptRef` field agreement when `ticketed_receipt_ref` is supplied).
/// 2. `WarpTickPatchV1::validate_digest()` AND applying `patch` to a clone of `before` yields the
///    exact `state_root` of `after`.
/// 3. Exactly one `Applied` receipt entry in `TickReceipt`, and its `rule_id` equals
///    `rule_id_for_name("cmd/chat/resolve_bids")` (`Rejected` / `NoMatch` or other rules fail closed).
/// 4. `before` had an active `BidRound` in `FloorPhase::Bidding` with `active_lease == None`.
/// 5. `after` retired that `BidRound`, entered `FloorPhase::Typing` at the same `epoch`, and created
///    a brand-new `FloorLease` node (verified absent in `before` and upserted in `patch`) whose
///    `LeaseGrantBasis::ResolvedRound` names the retired `round_id` and a valid bidder slot belonging
///    to `holder_agent_id`.
/// 6. `invocation_id` is included ONLY if `after` actually committed an `Invocation` node (`None`
///    immediately after `cmd/chat/resolve_bids`).
///
/// # Errors
///
/// Returns a typed [`AwardDerivationError`] if any precondition or invariant fails.
#[expect(
    clippy::too_many_lines,
    reason = "sequentially enforces all 6 award derivation preconditions and bid winner recomputation"
)]
pub fn derive_floor_award(
    before: &WarpState,
    applied_transition: &AppliedAwardTransition<'_>,
    after: &WarpState,
) -> Result<FloorAwardV1, AwardDerivationError> {
    if applied_transition.actual_worldline_id != applied_transition.expected_worldline_id {
        return Err(AwardDerivationError::WorldlineMismatch {
            expected: applied_transition.expected_worldline_id,
            actual: applied_transition.actual_worldline_id,
        });
    }
    if applied_transition.actual_branch != applied_transition.expected_branch {
        return Err(AwardDerivationError::BranchMismatch {
            expected: applied_transition.expected_branch.to_owned(),
            actual: applied_transition.actual_branch.to_owned(),
        });
    }
    if applied_transition.actual_writer_tag != applied_transition.expected_writer_tag {
        return Err(AwardDerivationError::WriterMismatch {
            expected: applied_transition.expected_writer_tag.to_owned(),
            actual: applied_transition.actual_writer_tag.to_owned(),
        });
    }
    if applied_transition.worldline_tick_after.as_u64() == 0 {
        return Err(AwardDerivationError::InvalidSourceCoordinate(
            "worldline_tick_after cannot be 0".to_owned(),
        ));
    }

    // Validate patch digest and verify `before + patch == after.state_root()`!
    applied_transition
        .patch
        .validate_digest()
        .map_err(|e| AwardDerivationError::PatchVerificationFailed(e.to_string()))?;
    let mut replayed_after = before.clone();
    applied_transition
        .patch
        .apply_to_state(&mut replayed_after)
        .map_err(|e| AwardDerivationError::PatchVerificationFailed(e.to_string()))?;
    let before_root = warp_state_root(before)?;
    let expected_after_root = warp_state_root(after)?;
    let replayed_after_root = warp_state_root(&replayed_after)?;
    if replayed_after_root != expected_after_root {
        return Err(AwardDerivationError::PatchVerificationFailed(format!(
            "before + patch root {} != after root {}",
            hex::encode(replayed_after_root),
            hex::encode(expected_after_root)
        )));
    }
    if before_root == expected_after_root {
        return Err(AwardDerivationError::PatchVerificationFailed(
            "state_root did not change across transition".to_owned(),
        ));
    }

    // Verify TickReceipt has single unambiguous Applied `cmd/chat/resolve_bids` (or its generated
    // `TrustedRuntimeHost` contract rule `CONTRACT_CMD_RESOLVE_BIDS`) entry!
    let resolve_rule_id = rule_id_for_name(CMD_RESOLVE_BIDS);
    let contract_resolve_rule_id = rule_id_for_name(CONTRACT_CMD_RESOLVE_BIDS);
    let entries = applied_transition.receipt.entries();
    let applied_entries: Vec<_> = entries
        .iter()
        .filter(|e| matches!(e.disposition, TickReceiptDisposition::Applied))
        .collect();
    if applied_entries.is_empty() {
        return Err(AwardDerivationError::NoAppliedResolveBids {
            entry_count: entries.len(),
        });
    }
    if applied_entries.len() > 1 {
        return Err(AwardDerivationError::AmbiguousAppliedTransition {
            applied_count: applied_entries.len(),
        });
    }
    let applied_rule_id = applied_entries[0].rule_id;
    if applied_rule_id != resolve_rule_id && applied_rule_id != contract_resolve_rule_id {
        return Err(AwardDerivationError::NoAppliedResolveBids {
            entry_count: entries.len(),
        });
    }

    let receipt_digest = applied_transition.receipt.digest();
    let patch_digest = applied_transition.patch.digest();

    let source_ref = if let Some(tref) = applied_transition.ticketed_receipt_ref {
        if tref.worldline_id != applied_transition.actual_worldline_id {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt worldline_id mismatch".to_owned(),
            ));
        }
        if tref.worldline_tick_after != applied_transition.worldline_tick_after {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt worldline_tick_after mismatch".to_owned(),
            ));
        }
        if let Some(gt) = applied_transition.commit_global_tick
            && tref.commit_global_tick != gt
        {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt commit_global_tick mismatch".to_owned(),
            ));
        }
        if tref.commit_hash != applied_transition.commit_hash {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt commit_hash mismatch".to_owned(),
            ));
        }
        if tref.receipt_content_digest != receipt_digest {
            return Err(AwardDerivationError::InvalidSourceCoordinate(
                "ticketed receipt receipt_content_digest mismatch".to_owned(),
            ));
        }
        AwardSourceRefV1::from_ticketed(tref, expected_after_root, patch_digest)
    } else {
        AwardSourceRefV1::ApplicationWitnessed {
            subject_worldline: *applied_transition.actual_worldline_id.as_bytes(),
            worldline_tick_after: applied_transition.worldline_tick_after.as_u64(),
            commit_hash: applied_transition.commit_hash,
            state_root: expected_after_root,
            receipt_digest,
            patch_digest,
        }
    };

    // Decode `before` and `after` RoomSnapshots from their GraphStores!
    let before_store = before
        .store(&applied_transition.warp_id)
        .ok_or_else(|| AwardDerivationError::RoomDecode("missing before GraphStore".to_owned()))?;
    let after_store = after
        .store(&applied_transition.warp_id)
        .ok_or_else(|| AwardDerivationError::RoomDecode("missing after GraphStore".to_owned()))?;

    let pre_room = RoomSnapshot::read_from_store(before_store, applied_transition.participant_ids)
        .map_err(|e| AwardDerivationError::RoomDecode(format!("before: {e}")))?;
    let post_room = RoomSnapshot::read_from_store(after_store, applied_transition.participant_ids)
        .map_err(|e| AwardDerivationError::RoomDecode(format!("after: {e}")))?;

    if pre_room.room_id != post_room.room_id {
        return Err(AwardDerivationError::RoomMismatch {
            expected: pre_room.room_id,
            actual: post_room.room_id,
        });
    }

    if pre_room.floor.phase != FloorPhase::Bidding {
        return Err(AwardDerivationError::MissingPreTransitionRound);
    }
    let Some(pre_round) = &pre_room.active_round else {
        return Err(AwardDerivationError::MissingPreTransitionRound);
    };
    if pre_room.active_lease.is_some() {
        return Err(AwardDerivationError::PreexistingLease {
            lease_id: pre_room
                .active_lease
                .map_or_else(String::new, |l| l.lease_id),
        });
    }

    if post_room.active_round.is_some() {
        return Err(AwardDerivationError::InconsistentLeaseState(
            "active_round still present after cmd/chat/resolve_bids".to_owned(),
        ));
    }

    let Some(post_lease) = &post_room.active_lease else {
        return Err(AwardDerivationError::NoLeaseAwarded {
            round_id: pre_round.round_id.clone(),
        });
    };

    // Ensure the lease node was genuinely absent in `before_store` and newly created in `after_store`!
    let lnode = lease_node_id(&post_lease.lease_id);
    if before_store.node(&lnode).is_some() {
        return Err(AwardDerivationError::PreexistingLease {
            lease_id: post_lease.lease_id.clone(),
        });
    }
    if after_store.node(&lnode).is_none() {
        return Err(AwardDerivationError::InconsistentLeaseState(
            "post_lease node missing from after GraphStore".to_owned(),
        ));
    }

    if post_room.floor.phase != FloorPhase::Typing {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "expected FloorPhase::Typing after award, got {:?}",
            post_room.floor.phase
        )));
    }
    if post_room.floor.epoch != pre_room.floor.epoch || post_lease.epoch != pre_round.epoch {
        return Err(AwardDerivationError::InconsistentLeaseState(
            "epoch mismatch across floor, retired round, and awarded lease".to_owned(),
        ));
    }

    let LeaseGrantBasis::ResolvedRound {
        round_id: basis_round_id,
        winning_slot_id,
    } = &post_lease.basis
    else {
        return Err(AwardDerivationError::InconsistentLeaseState(
            "awarded lease basis is not ResolvedRound".to_owned(),
        ));
    };
    if basis_round_id != &pre_round.round_id {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "lease basis round_id '{basis_round_id}' != retired round '{}'",
            pre_round.round_id
        )));
    }

    let Some(winning_slot) = pre_room.active_slots.get(winning_slot_id) else {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "winning_slot_id '{winning_slot_id}' did not exist in retired round"
        )));
    };
    if winning_slot.agent_id != post_lease.holder_agent_id {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "winning slot agent '{}' != lease holder '{}'",
            winning_slot.agent_id, post_lease.holder_agent_id
        )));
    }

    // Recompute the winning bid slot from pre-transition scores, recency penalty, threshold, and seat tie-breaking (`R-6`)!
    let recomputed_winner = pre_room
        .recompute_round_winner()
        .map_err(AwardDerivationError::InconsistentLeaseState)?;
    if recomputed_winner.as_ref()
        != Some(&(post_lease.holder_agent_id.clone(), winning_slot_id.clone()))
    {
        return Err(AwardDerivationError::InconsistentLeaseState(format!(
            "awarded lease ({}, {}) disagreed with recomputed round winner {:?}",
            post_lease.holder_agent_id, winning_slot_id, recomputed_winner
        )));
    }

    let committed_inv = match (&post_lease.active_invocation_id, &post_room.active_invocation) {
        (Some(lid_inv), Some(inv)) if lid_inv == &inv.invocation_id => Some(inv.invocation_id.clone()),
        (None, None) => None,
        _ => {
            return Err(AwardDerivationError::InconsistentLeaseState(
                "mismatched active_invocation_id on post_lease vs post_room".to_owned(),
            ));
        }
    };

    let award = FloorAwardV1 {
        schema_version: FLOOR_AWARD_SCHEMA_V1.to_owned(),
        law_version: FLOOR_AWARD_LAW_V1.to_owned(),
        source_ref,
        subject_branch: applied_transition.actual_branch.to_owned(),
        writer_tag: applied_transition.actual_writer_tag.to_owned(),
        room_id: post_room.room_id,
        epoch: post_lease.epoch,
        round_id: pre_round.round_id.clone(),
        winning_slot_id: winning_slot_id.clone(),
        lease_id: post_lease.lease_id.clone(),
        winner_agent_id: post_lease.holder_agent_id.clone(),
        invocation_id: committed_inv,
    };
    award.validate_fields()?;
    Ok(award)
}

fn check_ident(field: &'static str, val: &str) -> Result<(), AwardDerivationError> {
    if val.is_empty() || val.len() > MAX_AWARD_IDENTIFIER_LEN {
        return Err(AwardDerivationError::InvalidIdentifier {
            field,
            detail: format!("length {} outside 1..={MAX_AWARD_IDENTIFIER_LEN}", val.len()),
        });
    }
    Ok(())
}

/// Computes the canonical `WarpState` root hash via `WorldlineState`.
///
/// # Errors
///
/// Returns [`AwardDerivationError::PatchVerificationFailed`] if `WorldlineState::try_from` fails.
pub fn warp_state_root(state: &WarpState) -> Result<Hash, AwardDerivationError> {
    WorldlineState::try_from(state.clone())
        .map(|wl| wl.state_root())
        .map_err(|e| AwardDerivationError::PatchVerificationFailed(e.to_string()))
}

fn ctext(s: &str) -> CanonicalValueV1 {
    CanonicalValueV1::Text(s.to_owned())
}

fn copt_text(s: Option<&str>) -> CanonicalValueV1 {
    match s {
        Some(v) => CanonicalValueV1::Text(v.to_owned()),
        None => CanonicalValueV1::Null,
    }
}

fn cbytes(bytes: &[u8]) -> CanonicalValueV1 {
    CanonicalValueV1::Bytes(bytes.to_vec())
}

fn cu64(n: u64) -> CanonicalValueV1 {
    CanonicalValueV1::Integer(i128::from(n))
}

fn cu32(n: u32) -> CanonicalValueV1 {
    CanonicalValueV1::Integer(i128::from(n))
}

fn cmap(mut pairs: Vec<(&str, CanonicalValueV1)>) -> CanonicalValueV1 {
    pairs.sort_by(|(ka, _), (kb, _)| ka.len().cmp(&kb.len()).then_with(|| ka.as_bytes().cmp(kb.as_bytes())));
    CanonicalValueV1::Map(
        pairs
            .into_iter()
            .map(|(k, v)| (CanonicalValueV1::Text(k.to_owned()), v))
            .collect(),
    )
}

fn as_map<'a>(
    val: &'a CanonicalValueV1,
    context: &'static str,
) -> Result<&'a [(CanonicalValueV1, CanonicalValueV1)], AwardDerivationError> {
    match val {
        CanonicalValueV1::Map(entries) => Ok(entries.as_slice()),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "{context}: expected CBOR map"
        ))),
    }
}

fn as_exact_map<'a>(
    val: &'a CanonicalValueV1,
    context: &'static str,
    expected_len: usize,
) -> Result<&'a [(CanonicalValueV1, CanonicalValueV1)], AwardDerivationError> {
    let entries = as_map(val, context)?;
    if entries.len() != expected_len {
        return Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "{context}: expected {expected_len} map entries, found {}",
            entries.len()
        )));
    }
    Ok(entries)
}

fn req_val<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<&'a CanonicalValueV1, AwardDerivationError> {
    for (k, v) in entries {
        if let CanonicalValueV1::Text(ks) = k
            && ks == key
        {
            return Ok(v);
        }
    }
    Err(AwardDerivationError::MalformedCanonicalStructure(format!(
        "missing required key '{key}'"
    )))
}

fn req_text<'a>(
    entries: &'a [(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<&'a str, AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Text(s) => Ok(s.as_str()),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected text for key '{key}'"
        ))),
    }
}

fn opt_text(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<Option<String>, AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Null => Ok(None),
        CanonicalValueV1::Text(s) => Ok(Some(s.clone())),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected text or null for key '{key}'"
        ))),
    }
}

fn req_u64(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<u64, AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Integer(n) => u64::try_from(*n).map_err(|_| {
            AwardDerivationError::MalformedCanonicalStructure(format!(
                "out-of-range u64 for key '{key}'"
            ))
        }),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected integer for key '{key}'"
        ))),
    }
}

fn req_u32(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<u32, AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Integer(n) => u32::try_from(*n).map_err(|_| {
            AwardDerivationError::MalformedCanonicalStructure(format!(
                "out-of-range u32 for key '{key}'"
            ))
        }),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected u32 integer for key '{key}'"
        ))),
    }
}

fn req_fixed_bytes<const N: usize>(
    entries: &[(CanonicalValueV1, CanonicalValueV1)],
    key: &str,
) -> Result<[u8; N], AwardDerivationError> {
    match req_val(entries, key)? {
        CanonicalValueV1::Bytes(b) => <[u8; N]>::try_from(b.as_slice()).map_err(|_| {
            AwardDerivationError::MalformedCanonicalStructure(format!(
                "expected {N} bytes for key '{key}', got {}",
                b.len()
            ))
        }),
        _ => Err(AwardDerivationError::MalformedCanonicalStructure(format!(
            "expected byte string for key '{key}'"
        ))),
    }
}
