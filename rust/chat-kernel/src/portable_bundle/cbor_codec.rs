//! Deterministic `edict.canonical-cbor/v1` and WAL frame/commit wire codecs.

#![deny(clippy::arithmetic_side_effects)]

use echo_edict_canonical::{CanonicalValueV1, decode_canonical_cbor_v1, encode_canonical_cbor_v1};
use warp_core::causal_wal::{
    Lsn, PayloadCodecId, PayloadSchemaId, TransactionLocalIndex, WalCompressionKind,
    WalDurabilityMode, WalFrame, WalFrameHeader, WalFrameTrailer, WalRecordKind, WalRecordPayload,
    WalRedactionPosture, WalSegmentId, WalTransactionCommit, WalTransactionId, WalTransactionKind,
    WriterEpochId,
};

use super::bundle_manifest::{
    PortableWalCommitV1, PortableWalFrameV1, PresentationEvidenceBundleV1,
};
use super::cbor_bounds::validate_cbor_prealloc_bounds;
use super::{
    MAX_BUNDLE_WAL_COMMITS, MAX_BUNDLE_WAL_FRAMES, MAX_PRESENTATION_BUNDLE_BYTES,
    PortableBundleError,
};

fn record_kind_to_code(k: WalRecordKind) -> u8 {
    k.stable_code()
}

fn record_kind_from_code(code: u8) -> Result<WalRecordKind, PortableBundleError> {
    match code {
        1 => Ok(WalRecordKind::SubmissionAcceptedRecorded),
        2 => Ok(WalRecordKind::SubmissionAcceptanceEvidenceRecorded),
        3 => Ok(WalRecordKind::RuntimeLawWitnessRecorded),
        4 => Ok(WalRecordKind::RuntimeAdmissionTicketIssued),
        5 => Ok(WalRecordKind::TicketedRuntimeIngressRecorded),
        6 => Ok(WalRecordKind::TickReceiptRecorded),
        7 => Ok(WalRecordKind::RuntimeStateDeltaRecorded),
        8 => Ok(WalRecordKind::ReceiptCorrelationRecorded),
        9 => Ok(WalRecordKind::ReadingEnvelopeRetained),
        10 => Ok(WalRecordKind::RetainedMaterialRefRecorded),
        11 => Ok(WalRecordKind::SchedulerFaultQuarantined),
        12 => Ok(WalRecordKind::TrustedRuntimeControlRecorded),
        13 => Ok(WalRecordKind::CheckpointPublicationRecorded),
        14 => Ok(WalRecordKind::MaterializationIntentRecorded),
        15 => Ok(WalRecordKind::MaterializationEffectObserved),
        16 => Ok(WalRecordKind::RecoveryPostureRecorded),
        17 => Ok(WalRecordKind::TopologyStrandForkRecorded),
        18 => Ok(WalRecordKind::TopologyStrandDropRecorded),
        19 => Ok(WalRecordKind::TopologyBraidEventRecorded),
        20 => Ok(WalRecordKind::TopologyBraidShellRetained),
        21 => Ok(WalRecordKind::TopologySuffixImportRecorded),
        22 => Ok(WalRecordKind::SubmissionEnvelopeRetained),
        23 => Ok(WalRecordKind::CausalAnchorFactRecorded),
        24 => Ok(WalRecordKind::CausalAnchorAdmissionReceiptRecorded),
        25 => Ok(WalRecordKind::ExecutableOperationPackageInstalled),
        26 => Ok(WalRecordKind::ExecutableOperationExecutionRecorded),
        27 => Ok(WalRecordKind::ExecutableOperationStateDeltaRecorded),
        28 => Ok(WalRecordKind::ExecutableOperationActionOutcomeRecorded),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unsupported WalRecordKind code {code}"
        ))),
    }
}

fn tx_kind_to_code(k: WalTransactionKind) -> u8 {
    k.stable_code()
}

fn tx_kind_from_code(code: u8) -> Result<WalTransactionKind, PortableBundleError> {
    match code {
        1 => Ok(WalTransactionKind::SubmissionIntake),
        2 => Ok(WalTransactionKind::SchedulerTick),
        3 => Ok(WalTransactionKind::RuntimePosture),
        4 => Ok(WalTransactionKind::Checkpoint),
        5 => Ok(WalTransactionKind::MaterializationOutbox),
        6 => Ok(WalTransactionKind::TopologyIntent),
        7 => Ok(WalTransactionKind::CausalAnchorAdmission),
        8 => Ok(WalTransactionKind::ExecutableOperationInstallation),
        9 => Ok(WalTransactionKind::ExecutableOperationTick),
        10 => Ok(WalTransactionKind::ExternalActionRequest),
        11 => Ok(WalTransactionKind::ExternalActionClaim),
        12 => Ok(WalTransactionKind::ExternalActionSettlement),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unsupported WalTransactionKind code {code}"
        ))),
    }
}

fn durability_to_code(d: WalDurabilityMode) -> u8 {
    match d {
        WalDurabilityMode::StrictFilesystem => 1,
        WalDurabilityMode::StrictObjectStore => 2,
        WalDurabilityMode::Buffered => 3,
        WalDurabilityMode::ReadOnlyRecovery => 4,
        WalDurabilityMode::Disabled => 5,
    }
}

fn durability_from_code(code: u8) -> Result<WalDurabilityMode, PortableBundleError> {
    match code {
        1 => Ok(WalDurabilityMode::StrictFilesystem),
        2 => Ok(WalDurabilityMode::StrictObjectStore),
        3 => Ok(WalDurabilityMode::Buffered),
        4 => Ok(WalDurabilityMode::ReadOnlyRecovery),
        5 => Ok(WalDurabilityMode::Disabled),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unknown WalDurabilityMode code {code}"
        ))),
    }
}

fn compression_to_code(c: WalCompressionKind) -> u8 {
    match c {
        WalCompressionKind::None => 0,
    }
}

fn compression_from_code(code: u8) -> Result<WalCompressionKind, PortableBundleError> {
    match code {
        0 => Ok(WalCompressionKind::None),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unknown WalCompressionKind code {code}"
        ))),
    }
}

fn redaction_to_code(r: WalRedactionPosture) -> u8 {
    match r {
        WalRedactionPosture::Present => 1,
        WalRedactionPosture::DigestOnly => 2,
        WalRedactionPosture::RetainedRef => 3,
        WalRedactionPosture::Encrypted => 4,
        WalRedactionPosture::RedactedByPolicy => 5,
    }
}

fn redaction_from_code(code: u8) -> Result<WalRedactionPosture, PortableBundleError> {
    match code {
        1 => Ok(WalRedactionPosture::Present),
        2 => Ok(WalRedactionPosture::DigestOnly),
        3 => Ok(WalRedactionPosture::RetainedRef),
        4 => Ok(WalRedactionPosture::Encrypted),
        5 => Ok(WalRedactionPosture::RedactedByPolicy),
        _ => Err(PortableBundleError::WalStructuralInvalid(format!(
            "unknown WalRedactionPosture code {code}"
        ))),
    }
}

impl PortableWalFrameV1 {
    #[must_use]
    pub(crate) fn from_wal_frame(f: &WalFrame) -> Self {
        Self {
            wal_version: f.header.wal_version,
            writer_epoch: f.header.writer_epoch.as_hash(),
            segment_id: f.header.segment_id.as_u64(),
            lsn: f.header.lsn.as_u64(),
            transaction_id: f.header.transaction_id.as_hash(),
            transaction_local_index: f.header.transaction_local_index.as_u32(),
            header_record_kind_code: record_kind_to_code(f.header.record_kind),
            payload_len: f.header.payload_len,
            payload_digest: f.header.payload_digest,
            payload_codec_id: f.header.payload_codec_id.as_hash(),
            payload_schema_id: f.header.payload_schema_id.as_hash(),
            header_payload_schema_version: f.header.payload_schema_version,
            canonical_encoding_version: f.header.canonical_encoding_version,
            digest_domain: f.header.digest_domain,
            compression_kind_code: compression_to_code(f.header.compression_kind),
            redaction_posture_code: redaction_to_code(f.header.encryption_or_redaction_posture),
            previous_frame_digest: f.header.previous_frame_digest,
            header_checksum: f.header.header_checksum,
            payload_record_kind_code: record_kind_to_code(f.payload.kind),
            payload_schema_version: f.payload.schema_version,
            payload_canonical_bytes: f.payload.canonical_bytes.clone(),
            frame_checksum: f.trailer.frame_checksum,
        }
    }

    pub(crate) fn to_wal_frame(&self) -> Result<WalFrame, PortableBundleError> {
        // Construct `WalFrame { header, payload, trailer }` directly (NOT `WalFrame::new`)
        // so `frame.validate_integrity()` verifies the ORIGINAL producer checksums!
        Ok(WalFrame {
            header: WalFrameHeader {
                wal_version: self.wal_version,
                writer_epoch: WriterEpochId::from_hash(self.writer_epoch),
                segment_id: WalSegmentId::from_raw(self.segment_id),
                lsn: Lsn::from_raw(self.lsn),
                transaction_id: WalTransactionId::from_hash(self.transaction_id),
                transaction_local_index: TransactionLocalIndex::from_raw(
                    self.transaction_local_index,
                ),
                record_kind: record_kind_from_code(self.header_record_kind_code)?,
                payload_len: self.payload_len,
                payload_digest: self.payload_digest,
                payload_codec_id: PayloadCodecId::from_hash(self.payload_codec_id),
                payload_schema_id: PayloadSchemaId::from_hash(self.payload_schema_id),
                payload_schema_version: self.header_payload_schema_version,
                canonical_encoding_version: self.canonical_encoding_version,
                digest_domain: self.digest_domain,
                compression_kind: compression_from_code(self.compression_kind_code)?,
                encryption_or_redaction_posture: redaction_from_code(self.redaction_posture_code)?,
                previous_frame_digest: self.previous_frame_digest,
                header_checksum: self.header_checksum,
            },
            payload: WalRecordPayload {
                kind: record_kind_from_code(self.payload_record_kind_code)?,
                schema_version: self.payload_schema_version,
                canonical_bytes: self.payload_canonical_bytes.clone(),
            },
            trailer: WalFrameTrailer {
                frame_checksum: self.frame_checksum,
            },
        })
    }
}

impl PortableWalCommitV1 {
    #[must_use]
    pub(crate) fn from_wal_commit(c: &WalTransactionCommit) -> Self {
        Self {
            writer_epoch: c.writer_epoch.as_hash(),
            transaction_id: c.transaction_id.as_hash(),
            transaction_kind_code: tx_kind_to_code(c.transaction_kind),
            first_lsn: c.first_lsn.as_u64(),
            last_lsn: c.last_lsn.as_u64(),
            record_count: c.record_count,
            records_root: c.records_root,
            affected_frontiers_root: c.affected_frontiers_root,
            previous_committed_transaction_digest: c.previous_committed_transaction_digest,
            durability_mode_code: durability_to_code(c.durability_mode),
            schema_version: c.schema_version,
            commit_digest: c.commit_digest,
        }
    }

    pub(crate) fn to_wal_commit(&self) -> Result<WalTransactionCommit, PortableBundleError> {
        Ok(WalTransactionCommit {
            writer_epoch: WriterEpochId::from_hash(self.writer_epoch),
            transaction_id: WalTransactionId::from_hash(self.transaction_id),
            transaction_kind: tx_kind_from_code(self.transaction_kind_code)?,
            first_lsn: Lsn::from_raw(self.first_lsn),
            last_lsn: Lsn::from_raw(self.last_lsn),
            record_count: self.record_count,
            records_root: self.records_root,
            affected_frontiers_root: self.affected_frontiers_root,
            previous_committed_transaction_digest: self.previous_committed_transaction_digest,
            durability_mode: durability_from_code(self.durability_mode_code)?,
            schema_version: self.schema_version,
            commit_digest: self.commit_digest,
        })
    }
}

fn json_to_canonical(v: &serde_json::Value) -> Result<CanonicalValueV1, PortableBundleError> {
    match v {
        serde_json::Value::Null => Ok(CanonicalValueV1::Null),
        serde_json::Value::Bool(b) => Ok(CanonicalValueV1::Bool(*b)),
        serde_json::Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                Ok(CanonicalValueV1::Integer(i128::from(u)))
            } else if let Some(i) = n.as_i64() {
                Ok(CanonicalValueV1::Integer(i128::from(i)))
            } else {
                Err(PortableBundleError::CanonicalCodec(
                    "floats forbidden in canonical CBOR".to_owned(),
                ))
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

impl PresentationEvidenceBundleV1 {
    fn validate_caps(&self) -> Result<(), PortableBundleError> {
        if self.wal_frames.len() > MAX_BUNDLE_WAL_FRAMES {
            return Err(PortableBundleError::CollectionExceedsCap {
                field: "wal_frames",
                actual: self.wal_frames.len(),
                limit: MAX_BUNDLE_WAL_FRAMES,
            });
        }
        if self.wal_commits.len() > MAX_BUNDLE_WAL_COMMITS {
            return Err(PortableBundleError::CollectionExceedsCap {
                field: "wal_commits",
                actual: self.wal_commits.len(),
                limit: MAX_BUNDLE_WAL_COMMITS,
            });
        }
        Ok(())
    }

    /// Encodes this bundle into strict deterministic `edict.canonical-cbor/v1` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`PortableBundleError`] if field bounds or canonical CBOR encoding fail.
    pub fn to_canonical_cbor(&self) -> Result<Vec<u8>, PortableBundleError> {
        self.validate_caps()?;
        let json_val = serde_json::to_value(self)
            .map_err(|e| PortableBundleError::CanonicalCodec(e.to_string()))?;
        let canonical = json_to_canonical(&json_val)?;
        let bytes = encode_canonical_cbor_v1(&canonical)
            .map_err(|e| PortableBundleError::CanonicalCodec(e.to_string()))?;
        if bytes.len() > MAX_PRESENTATION_BUNDLE_BYTES {
            return Err(PortableBundleError::BundleTooLarge {
                actual: bytes.len(),
                limit: MAX_PRESENTATION_BUNDLE_BYTES,
            });
        }
        Ok(bytes)
    }

    /// Decodes and validates a [`PresentationEvidenceBundleV1`] from canonical CBOR bytes, enforcing
    /// size/count bounds before allocation and strict canonical round-trip byte equality.
    ///
    /// # Errors
    ///
    /// Returns [`PortableBundleError`] on oversized, truncated, non-canonical, or schema-mismatched bytes.
    pub fn from_canonical_cbor(bytes: &[u8]) -> Result<Self, PortableBundleError> {
        if bytes.len() > MAX_PRESENTATION_BUNDLE_BYTES {
            return Err(PortableBundleError::BundleTooLarge {
                actual: bytes.len(),
                limit: MAX_PRESENTATION_BUNDLE_BYTES,
            });
        }
        validate_cbor_prealloc_bounds(bytes)?;
        let canonical = decode_canonical_cbor_v1(bytes)
            .map_err(|e| PortableBundleError::CanonicalCodec(e.to_string()))?;
        let json_val = canonical_to_json(&canonical);
        let parsed: Self = serde_json::from_value(json_val)
            .map_err(|e| PortableBundleError::CanonicalCodec(e.to_string()))?;
        parsed.validate_caps()?;
        let reencoded = parsed.to_canonical_cbor()?;
        if reencoded != bytes {
            return Err(PortableBundleError::CanonicalCodec(
                "non-canonical CBOR byte encoding".to_owned(),
            ));
        }
        Ok(parsed)
    }
}
