//! Commands and the two attachment slots shared by the draft rules.
//! The content slot is either verbatim editor text or one typed submission.
//! Byte counts and basis digests always describe that entire slot.

use serde::{Deserialize, Serialize};
use warp_core::{AtomPayload, AttachmentValue, echo_operation_atom_value_digest_v1, make_type_id};
use warp_wasm::trusted_edit_host::MAX_TEXT_BYTES;

pub(super) const HEAD: &str = "desk/draft/head/v1";
pub(super) const CONTENT: &str = "desk/draft/content/v1";
const EDIT: &str = "desk/draft/text/v1";
const SUBMITTED: &str = "desk/prompt/submitted/v1";
pub(super) const ACTOR: &str = "human:local";

#[derive(Serialize, Deserialize)]
pub(super) struct Input {
    pub actor: String,
    pub observed_basis: Option<String>,
    pub command: Command,
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Command {
    #[serde(rename = "draft.replace")]
    Replace { text: Text },
    #[serde(rename = "prompt.submit")]
    Submit {
        prompt: Text,
        clear_draft: Option<bool>,
        omitted_prefix: Option<Text>,
    },
}

// Do not copy an unbounded external string into the ingress graph. The
// executor still receives its byte count and owns the size disposition.
#[derive(Serialize, Deserialize)]
pub(crate) struct Text {
    pub byte_count: u64,
    pub value: Option<String>,
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Self {
            byte_count: u64::try_from(text.len()).unwrap_or(u64::MAX),
            value: (text.len() <= MAX_TEXT_BYTES).then(|| text.to_owned()),
        }
    }
}

impl Text {
    pub(super) fn complete(&self) -> Option<&str> {
        let value = self.value.as_deref()?;
        let count = usize::try_from(self.byte_count).ok()?;
        (count == value.len() && count <= MAX_TEXT_BYTES).then_some(value)
    }
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
pub(crate) enum Disposition {
    Applied,
    Stale,
    Unchanged,
    EditRefused,
    PromptRefused,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Head {
    pub revision: u64,
    pub disposition: Disposition,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Submission {
    pub revision: u64,
    pub prompt: String,
    pub clear_draft: bool,
    pub draft: String,
}

pub(super) fn atom(label: &str, bytes: Vec<u8>) -> AttachmentValue {
    AttachmentValue::Atom(AtomPayload::new(make_type_id(label), bytes.into()))
}

impl Head {
    pub fn encode(&self) -> Option<AttachmentValue> {
        Some(atom(HEAD, echo_wasm_abi::encode_cbor(self).ok()?))
    }

    pub fn decode(value: &AttachmentValue) -> Option<Self> {
        let AttachmentValue::Atom(payload) = value else {
            return None;
        };
        if payload.type_id != make_type_id(HEAD) {
            return None;
        }
        echo_wasm_abi::decode_cbor(payload.bytes.as_ref()).ok()
    }
}

impl Submission {
    pub fn encode(&self) -> Option<AttachmentValue> {
        Some(atom(SUBMITTED, echo_wasm_abi::encode_cbor(self).ok()?))
    }
}

pub(super) fn edit(text: &str) -> AttachmentValue {
    atom(EDIT, text.as_bytes().to_vec())
}

pub(super) struct Cut {
    pub head: Head,
    pub digest: String,
    pub bytes: u32,
    pub draft: String,
    pub submitted: Option<(String, bool)>,
}

impl Cut {
    pub fn basis(&self) -> String {
        format!("{}:{}", self.head.revision, self.digest)
    }

    pub fn decode(head: &AttachmentValue, content: &AttachmentValue) -> Option<Self> {
        let head = Head::decode(head)?;
        let AttachmentValue::Atom(payload) = content else {
            return None;
        };
        let raw = payload.bytes.as_ref();
        if raw.len() > MAX_TEXT_BYTES {
            return None;
        }
        let (draft, submitted) = if payload.type_id == make_type_id(EDIT) {
            (std::str::from_utf8(raw).ok()?.to_owned(), None)
        } else if payload.type_id == make_type_id(SUBMITTED) {
            let submission: Submission = echo_wasm_abi::decode_cbor(raw).ok()?;
            if submission.revision != head.revision {
                return None;
            }
            (
                submission.draft,
                Some((submission.prompt, submission.clear_draft)),
            )
        } else {
            return None;
        };
        Some(Self {
            head,
            digest: hex::encode(echo_operation_atom_value_digest_v1(payload.type_id, raw)),
            bytes: u32::try_from(raw.len()).ok()?,
            draft,
            submitted,
        })
    }
}
