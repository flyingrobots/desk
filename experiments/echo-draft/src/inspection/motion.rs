//! UTF-16 editor offsets over extended grapheme clusters.
#![deny(clippy::arithmetic_side_effects)]

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase", try_from = "String")]
pub(super) enum Key {
    Left,
    Right,
    Home,
    End,
}

// Serde's default unit variant decoder also permits {"left":null}.
impl TryFrom<String> for Key {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "home" => Ok(Self::Home),
            "end" => Ok(Self::End),
            _ => Err("unknown draft inspection key"),
        }
    }
}

fn advance(start: u32, cluster: &str) -> Option<u32> {
    start.checked_add(u32::try_from(cluster.encode_utf16().count()).ok()?)
}

pub(super) fn position(text: &str, from: u32, key: Key, initial: bool) -> Option<u32> {
    let mut start = 0;
    let mut left = 0;
    let mut home = 0;
    let mut clusters = text.graphemes(true).peekable();
    while let Some(&cluster) = clusters.peek() {
        let end = advance(start, cluster)?;
        if from < end {
            // Insertion may have joined both sides of the original editor
            // offset. A split surrogate is never an observed scalar boundary.
            if from != start {
                let offset = usize::try_from(from.checked_sub(start)?).ok()?;
                if !initial || matches!(cluster.encode_utf16().nth(offset)?, 0xdc00..=0xdfff) {
                    return None;
                }
                left = start;
            }
            break;
        }
        if cluster.ends_with('\n') {
            home = end;
        }
        left = start;
        start = end;
        clusters.next();
    }
    if clusters.peek().is_none() && from != start {
        return None;
    }
    match key {
        Key::Left => Some(left),
        Key::Right => advance(start, clusters.next().unwrap_or_default()),
        Key::Home => Some(home),
        Key::End => clusters
            .take_while(|c| !c.ends_with('\n'))
            .try_fold(start, advance),
    }
}
