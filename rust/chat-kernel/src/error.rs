//! Domain and boundary errors for the group-chat Echo kernel.

use core::fmt;

/// Errors returned while validating inputs, stepping a room, or replaying history.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum KernelError {
    /// Logical batch timestamp moved backward relative to the worldline's last recorded time.
    BackwardTimestamp {
        /// Worldline identifier where the batch was submitted.
        worldline_id: String,
        /// Previous recorded logical timestamp in milliseconds.
        previous_ms: u64,
        /// Attempted batch logical timestamp in milliseconds.
        attempted_ms: u64,
    },
    /// Batch targeted an unknown worldline identifier.
    UnknownWorldline {
        /// Requested worldline identifier.
        worldline_id: String,
    },
    /// Cursor or fork requested a cut index outside the worldline's recorded history.
    UnknownCut {
        /// Worldline identifier.
        worldline_id: String,
        /// Requested cut index.
        cut_index: usize,
        /// Available cut count.
        available_cuts: usize,
    },
    /// Lease-award jitter fell outside the configured policy bounds (`800..=2500` ms).
    InvalidJitterBounds {
        /// Supplied jitter in milliseconds.
        jitter_ms: u64,
        /// Policy minimum jitter in milliseconds.
        min_ms: u64,
        /// Policy maximum jitter in milliseconds.
        max_ms: u64,
    },
    /// Canonical CBOR atom encoding or decoding failed.
    CanonicalAtom {
        /// Context describing which atom failed.
        context: &'static str,
        /// Underlying error message.
        detail: String,
    },
    /// `warp-core` engine or patch execution returned an error.
    EngineFailure {
        /// Operation stage where the failure occurred.
        stage: &'static str,
        /// Underlying error message.
        detail: String,
    },
    /// Observed rule accesses violated declared `Footprint` soundness.
    FootprintSoundness {
        /// Rule name that violated soundness.
        rule_name: &'static str,
        /// Diagnostic description of undeclared accesses.
        detail: String,
    },
    /// Wire request JSON or CBOR payload failed decoding or validation.
    WireDecode {
        /// Boundary name.
        boundary: &'static str,
        /// Diagnostic message.
        detail: String,
    },
    /// Arithmetic overflow occurred while computing a deadline or counter.
    ArithmeticOverflow {
        /// Field being computed.
        field: &'static str,
    },
}

impl fmt::Display for KernelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BackwardTimestamp {
                worldline_id,
                previous_ms,
                attempted_ms,
            } => write!(
                f,
                "backward logical timestamp on {worldline_id}: attempted {attempted_ms} ms after {previous_ms} ms"
            ),
            Self::UnknownWorldline { worldline_id } => {
                write!(f, "unknown worldline {worldline_id}")
            }
            Self::UnknownCut {
                worldline_id,
                cut_index,
                available_cuts,
            } => write!(
                f,
                "unknown cut {cut_index} on {worldline_id} (available cuts: {available_cuts})"
            ),
            Self::InvalidJitterBounds {
                jitter_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "jitter {jitter_ms} ms outside policy range {min_ms}..={max_ms} ms"
            ),
            Self::CanonicalAtom { context, detail } => {
                write!(f, "canonical atom failure in {context}: {detail}")
            }
            Self::EngineFailure { stage, detail } => {
                write!(f, "echo engine failure during {stage}: {detail}")
            }
            Self::FootprintSoundness { rule_name, detail } => {
                write!(f, "footprint soundness failure in {rule_name}: {detail}")
            }
            Self::WireDecode { boundary, detail } => {
                write!(f, "invalid {boundary} payload: {detail}")
            }
            Self::ArithmeticOverflow { field } => {
                write!(f, "arithmetic overflow while computing {field}")
            }
        }
    }
}

impl std::error::Error for KernelError {}
