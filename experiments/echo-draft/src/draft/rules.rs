//! Observed WARP commands for the single draft worldline. Admission,
//! submission, and the editor result are one decision at one verified cut.

use warp_core::{
    AttachmentKey, AttachmentValue, ConflictPolicy, ExecutionGraphView, Footprint, GraphView, Hash,
    NodeId, NodeKey, PatternGraph, RewriteRule, RuleExecutor, TickDelta, WarpId, WarpOp,
    make_node_id, matches_eint_op, observed_eint_vars_for_op, runtime_ingress_eint_read_footprint,
};
use warp_wasm::trusted_edit_host::MAX_TEXT_BYTES;

use super::atoms::{
    ACTOR, CONTENT, Command, Cut, Disposition, HEAD, Head, Input, Submission, Text, edit,
};

const REPLACE: u32 = 0x4444_0001;
const SUBMIT: u32 = 0x4444_0002;
const TICK_LIMIT: u64 = 256;

impl Command {
    pub(super) fn op(&self) -> u32 {
        match self {
            Self::Replace { .. } => REPLACE,
            Self::Submit { .. } => SUBMIT,
        }
    }
}

pub(super) fn id(op: u32) -> Hash {
    *blake3::hash(name(op).as_bytes()).as_bytes()
}

fn name(op: u32) -> &'static str {
    match op {
        REPLACE => "cmd/desk/draft.replace/v1",
        _ => "cmd/desk/prompt.submit/v1",
    }
}

pub(super) fn registered() -> [RewriteRule; 2] {
    [rule::<REPLACE>(), rule::<SUBMIT>()]
}

fn rule<const OP: u32>() -> RewriteRule {
    RewriteRule {
        id: id(OP),
        name: name(OP),
        left: PatternGraph { nodes: Vec::new() },
        matcher: |view, scope| matches_eint_op(view, scope, OP),
        executor: RuleExecutor::observed(execute::<OP>),
        compute_footprint: footprint,
        factor_mask: 0,
        conflict_policy: ConflictPolicy::Abort,
        join_fn: None,
    }
}

pub(super) fn slot(warp_id: WarpId, label: &str) -> AttachmentKey {
    AttachmentKey::node_alpha(NodeKey {
        warp_id,
        local_id: make_node_id(label),
    })
}

fn footprint(view: GraphView<'_>, scope: &NodeId) -> Footprint {
    let mut fp = runtime_ingress_eint_read_footprint(view, scope);
    let warp = view.warp_id();
    for label in [HEAD, CONTENT] {
        fp.n_read.insert_with_warp(warp, make_node_id(label));
        fp.a_read.insert(slot(warp, label));
        fp.a_write.insert(slot(warp, label));
    }
    fp
}

fn execute<const OP: u32>(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    delta: &mut TickDelta,
) {
    let Some((head, content)) = evaluate(view, scope, OP) else {
        return;
    };
    delta.emit(WarpOp::SetAttachment {
        key: slot(view.warp_id(), HEAD),
        value: Some(head),
    });
    if let Some(content) = content {
        delta.emit(WarpOp::SetAttachment {
            key: slot(view.warp_id(), CONTENT),
            value: Some(content),
        });
    }
}

fn evaluate(
    view: &mut ExecutionGraphView<'_, '_>,
    scope: &NodeId,
    op: u32,
) -> Option<(AttachmentValue, Option<AttachmentValue>)> {
    view.node(scope)?;
    let vars = observed_eint_vars_for_op(view, scope, op)?;
    let input: Input = echo_wasm_abi::decode_cbor(vars).ok()?;
    if input.actor != ACTOR || input.command.op() != op {
        return None;
    }
    let head = make_node_id(HEAD);
    let content = make_node_id(CONTENT);
    view.node(&head)?;
    view.node(&content)?;
    let cut = Cut::decode(
        view.node_attachment(&head)?,
        view.node_attachment(&content)?,
    )?;
    if cut.head.disposition != Disposition::Applied {
        return None;
    }
    let mut revision = cut.head.revision;
    let (disposition, next) = match decide(&input, &cut)? {
        Ok(next) => {
            revision = revision.checked_add(1)?;
            (Disposition::Applied, Some(next))
        }
        Err(reason) => (reason, None),
    };
    Some((
        Head {
            revision,
            disposition,
        }
        .encode()?,
        next,
    ))
}

type Decision = Result<AttachmentValue, Disposition>;

fn decide(input: &Input, cut: &Cut) -> Option<Decision> {
    if input.observed_basis.as_deref() != Some(&cut.basis()) {
        return Some(Err(Disposition::Stale));
    }
    let exhausted = cut.head.revision >= TICK_LIMIT;
    match &input.command {
        Command::Replace { text } => {
            if text.complete() == Some(&cut.draft) {
                return Some(Err(Disposition::Unchanged));
            }
            if exhausted || usize::try_from(text.byte_count).ok()? > MAX_TEXT_BYTES {
                return Some(Err(Disposition::EditRefused));
            }
            Some(Ok(edit(text.complete()?)))
        }
        Command::Submit {
            prompt,
            clear_draft,
            omitted_prefix,
        } => {
            let refusal = Some(Err(Disposition::PromptRefused));
            let Some(prompt) = prompt.complete() else {
                return refusal;
            };
            let clear = clear_draft.unwrap_or(prompt == cut.draft);
            if exhausted
                || prompt.chars().all(blank)
                || !matches_source(&cut.draft, prompt, clear, omitted_prefix.as_ref())
            {
                return refusal;
            }
            let submitted = Submission {
                revision: cut.head.revision.checked_add(1)?,
                prompt: prompt.to_owned(),
                clear_draft: clear,
                draft: if clear {
                    String::new()
                } else {
                    cut.draft.clone()
                },
            }
            .encode()?;
            let AttachmentValue::Atom(payload) = &submitted else {
                return None;
            };
            if payload.bytes.len() > MAX_TEXT_BYTES {
                return refusal;
            }
            Some(Ok(submitted))
        }
    }
}

fn blank(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn separator(c: char) -> bool {
    blank(c) || matches!(c, ',' | ':' | '!' | '?')
}

// room-address.ts also recognizes "both of you" at a word boundary.
// Keep any following punctuation in the prompt, without permitting a
// caller to split the word "you" from e.g. "yourselves".
fn pair_boundary(prefix: &str, prompt: &str) -> bool {
    let Some((call, pair)) = prefix.split_at_checked(prefix.len().saturating_sub("of you".len()))
    else {
        return false;
    };
    pair.eq_ignore_ascii_case("of you")
        && call.ends_with(separator)
        && call
            .trim_end_matches(separator)
            .rsplit(separator)
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("both"))
        // JS /\b/iu also folds long s and the Kelvin sign to ASCII word characters.
        && !prompt.starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '\u{017f}' | '\u{212a}'))
}

// A queued submission has no authority to claim a prefix of the active draft.
fn matches_source(draft: &str, prompt: &str, clear: bool, omitted: Option<&Text>) -> bool {
    if !clear {
        return omitted.is_none();
    }
    let Some(prefix) = omitted else {
        return draft == prompt;
    };
    let Some(prefix) = prefix.complete() else {
        return false;
    };
    let boundary =
        prefix.is_empty() || prefix.ends_with(separator) || pair_boundary(prefix, prompt);
    boundary && draft.strip_prefix(prefix) == Some(prompt)
}
