//! Typed errors and refusal records for Desk's Echo Project host.

use std::fmt;

use desk_project_warp::{AtomError, AtomLawpackError, LawpackError, ValidationError};

/// Structured record explaining why a project host entered the fail-closed `Refused` state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRefusal {
    /// Stable error category code.
    pub code: &'static str,
    /// Stable diagnostic detail without plaintext attachment payloads.
    pub detail: String,
}

impl fmt::Display for HostRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

/// Typed failure boundary for [`crate::ProjectHostSession`] operations.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HostError {
    /// Operation attempted before verified Echo `open()` completed (`F-9`).
    NotReady,
    /// Project host transitioned to fail-closed `Refused` due to Echo WAL/provenance verification
    /// or replay failure (`F-5`).
    Refused(HostRefusal),
    /// Another writer holds the exclusive Echo WAL writer-head lease for this project root (`F-6`).
    WriterHeadBusy {
        /// Stable factual detail from Echo's WAL lease boundary.
        detail: String,
    },
    /// Caller supplied invalid attachment inputs; host remains in its prior healthy state.
    InvalidInput {
        /// Stable factual detail.
        detail: String,
    },
    /// Read-only `echo.warp@1` lawpack obstruction.
    Lawpack(LawpackError),
    /// Read-only `echo.warp.atom@1` atom lawpack obstruction.
    AtomLawpack(AtomLawpackError),
    /// Underlying canonical atom error.
    Atom(AtomError),
    /// Underlying domain validation error.
    Validation(ValidationError),
    /// Filesystem or host boundary I/O error.
    Io {
        /// Failing stage.
        stage: &'static str,
        /// Stable diagnostic detail.
        detail: String,
    },
}

impl HostError {
    /// Stable machine-readable error code for JSON-lines IPC propagation.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotReady => "NotReady",
            Self::Refused(_) => "Refused",
            Self::WriterHeadBusy { .. } => "WriterHeadBusy",
            Self::InvalidInput { .. } | Self::Validation(_) => "InvalidInput",
            Self::Lawpack(err) => err.code(),
            Self::AtomLawpack(err) => err.code(),
            Self::Atom(_) => "InvalidAtom",
            Self::Io { .. } => "HostIoError",
        }
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotReady => f.write_str("project echo worldline is not open and verified"),
            Self::Refused(refusal) => write!(f, "project echo worldline refused: {refusal}"),
            Self::WriterHeadBusy { detail } => {
                write!(
                    f,
                    "project writer-head lease is held by another writer: {detail}"
                )
            }
            Self::InvalidInput { detail } => {
                write!(f, "invalid project attachment input: {detail}")
            }
            Self::Lawpack(err) => write!(f, "echo.warp@1 lawpack error: {err}"),
            Self::AtomLawpack(err) => write!(f, "echo.warp.atom@1 lawpack error: {err}"),
            Self::Atom(err) => write!(f, "canonical atom error: {err}"),
            Self::Validation(err) => write!(f, "validation error: {err}"),
            Self::Io { stage, detail } => write!(f, "host I/O error at {stage}: {detail}"),
        }
    }
}

impl std::error::Error for HostError {}

impl From<LawpackError> for HostError {
    fn from(value: LawpackError) -> Self {
        Self::Lawpack(value)
    }
}

impl From<AtomLawpackError> for HostError {
    fn from(value: AtomLawpackError) -> Self {
        Self::AtomLawpack(value)
    }
}

impl From<AtomError> for HostError {
    fn from(value: AtomError) -> Self {
        Self::Atom(value)
    }
}

impl From<ValidationError> for HostError {
    fn from(value: ValidationError) -> Self {
        Self::Validation(value)
    }
}
