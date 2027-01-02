//! Version-one project journals identify each entry by a full-atom Echo edit.
//! The draft graph has independent rules and therefore different commit IDs.

use super::js_error;
use warp_wasm::trusted_edit_host::{Committed, EditSession, MAX_TEXT_BYTES, View};
use wasm_bindgen::prelude::*;

const SEGMENT_ENTRIES: usize = 128;

/// One bounded journal segment. A failed commit requires replay from disk.
#[wasm_bindgen]
pub struct ProjectSegment(Option<EditSession>);

impl ProjectSegment {
    pub(super) fn open() -> Result<Self, JsError> {
        let session = EditSession::open("").map_err(js_error)?;
        let initial = read_complete(&session)?;
        if !initial.text.is_empty() || initial.basis.worldline_tick != 0 {
            return Err(JsError::new("Echo project segment did not open empty"));
        }
        Ok(Self(Some(session)))
    }
}

#[wasm_bindgen]
impl ProjectSegment {
    /// Replace the complete event atom at the current verified Echo basis.
    ///
    /// # Errors
    ///
    /// Refuses a stopped or full segment, an invalid edit or inconsistent readback.
    pub fn commit(&mut self, text: &str) -> Result<js_sys::Object, JsValue> {
        let mut session = self
            .0
            .take()
            .ok_or_else(|| JsError::new("Echo project segment stopped"))?;
        if session.history().len() >= SEGMENT_ENTRIES || text.len() > MAX_TEXT_BYTES {
            return Err(JsError::new("Echo project segment limit exceeded").into());
        }
        let before = read_complete(&session)?;
        if before.text == text {
            return Err(JsError::new("Echo project event did not change").into());
        }
        let commit = session
            .propose(&before.basis, 0, before.total_len, text)
            .map_err(|error| js_error(error.kind()))?;
        let after = read_complete(&session)?;
        if session.history().last() != Some(&commit)
            || commit.basis_before != before.basis
            || commit.basis_after != after.basis
            || commit.receipt.worldline_tick_after != after.basis.worldline_tick
            || after.basis.worldline_tick
                != u64::try_from(session.history().len()).map_err(js_error)?
            || after.text != text
        {
            return Err(JsError::new("Echo project commit and complete readback disagree").into());
        }
        let tick = tick_artifact(&commit)?;
        self.0 = Some(session);
        Ok(tick)
    }
}

fn read_complete(session: &EditSession) -> Result<View, JsError> {
    let view = session
        .read(0, MAX_TEXT_BYTES)
        .map_err(|error| js_error(error.kind()))?;
    if view.offset != 0 || view.truncated || view.text.len() != view.total_len {
        return Err(JsError::new("Echo returned an incomplete project reading"));
    }
    Ok(view)
}

fn tick_artifact(commit: &Committed) -> Result<js_sys::Object, JsValue> {
    let receipt = &commit.receipt;
    let artifact = js_sys::Object::new();
    for (key, value) in [
        ("posture", JsValue::from_str(&receipt.posture)),
        ("commitId", JsValue::from_str(&receipt.commit_id)),
        (
            "stateRootBefore",
            JsValue::from_str(&receipt.state_root_before),
        ),
        (
            "stateRootAfter",
            JsValue::from_str(&receipt.state_root_after),
        ),
        (
            "worldlineTickAfter",
            JsValue::from_str(&receipt.worldline_tick_after.to_string()),
        ),
        (
            "basisDigestBefore",
            JsValue::from_str(&commit.basis_before.digest),
        ),
        (
            "basisDigestAfter",
            JsValue::from_str(&commit.basis_after.digest),
        ),
        (
            "basisTickBefore",
            JsValue::from_str(&commit.basis_before.worldline_tick.to_string()),
        ),
        (
            "startByte",
            JsValue::from_f64(f64::from(u32::try_from(commit.start).map_err(js_error)?)),
        ),
        (
            "endByte",
            JsValue::from_f64(f64::from(u32::try_from(commit.end).map_err(js_error)?)),
        ),
        (
            "insertedBytes",
            JsValue::from_f64(f64::from(u32::try_from(commit.inserted).map_err(js_error)?)),
        ),
    ] {
        js_sys::Reflect::set(&artifact, &JsValue::from_str(key), &value)?;
    }
    Ok(artifact)
}
