//! Isolated inspection worldline over an immutable confirmed draft.
//! Only the inspection head is writable. No effect ports are registered.

mod motion;
mod rule;

use serde::{Deserialize, Deserializer, Serialize};
use warp_core::{
    AtomPayload, AttachmentKey, AttachmentValue, CommitOutcome, EdgeRecord, Engine, EngineBuilder,
    GraphStore, IngressEnvelope, IngressTarget, NodeRecord, SchedulerKind, TickReceiptDisposition,
    WarpOp, WorldlineId, WorldlineState, compute_commit_hash_for_receipt, make_edge_id,
    make_intent_kind, make_node_id, make_type_id, make_warp_id,
};

const BASIS: &str = "desk/inspection/source-basis/v1";
const TEXT: &str = "desk/inspection/source-text/v1";
const HEAD: &str = "desk/inspection/head/v1";
const RULE: &str = "cmd/desk/draft.inspect/v1";
const OP: u32 = 0x4449_0001;

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Command {
    #[serde(rename = "type")]
    kind: String,
    source: String,
    #[serde(
        default,
        deserialize_with = "previous_id",
        skip_serializing_if = "Option::is_none"
    )]
    previous: Option<String>,
    from: u32,
    key: motion::Key,
}

// Omission denotes genesis. Explicit null is not a commit identity.
fn previous_id<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

#[derive(Deserialize, Serialize)]
struct Head {
    command: Command,
    cursor: u32,
}

#[derive(Serialize)]
struct Reading {
    #[serde(flatten)]
    command: Command,
    cursor: u32,
    #[serde(rename = "commitId")]
    commit_id: String,
}

fn atom(label: &str, bytes: Vec<u8>) -> AttachmentValue {
    AttachmentValue::Atom(AtomPayload::new(make_type_id(label), bytes.into()))
}

fn contents<'a>(label: &str, attachment: &'a AttachmentValue) -> Option<&'a [u8]> {
    let AttachmentValue::Atom(atom) = attachment else {
        return None;
    };
    (atom.type_id == make_type_id(label)).then_some(atom.bytes.as_ref())
}

pub(super) struct Inspection {
    engine: Engine,
    state: WorldlineState,
}

// Bind both immutable source slots into the reachable state at genesis.
fn source_edge(label: &str) -> EdgeRecord {
    EdgeRecord {
        id: make_edge_id(label),
        from: make_node_id(HEAD),
        to: make_node_id(label),
        ty: make_type_id("desk/inspection/observes/v1"),
    }
}

impl Inspection {
    pub(super) fn new(source: &str, text: &str) -> Result<Self, String> {
        if source.is_empty() || source.len() > 512 {
            return Err("invalid draft inspection basis".into());
        }
        let mut store = GraphStore::new(make_warp_id("desk/inspection/v1"));
        for label in [BASIS, TEXT, HEAD] {
            store.insert_node(
                make_node_id(label),
                NodeRecord {
                    ty: make_type_id(label),
                },
            );
        }
        for (label, value) in [(BASIS, source), (TEXT, text)] {
            store.insert_edge(make_node_id(HEAD), source_edge(label));
            store.set_node_attachment(
                make_node_id(label),
                Some(atom(label, value.as_bytes().to_vec())),
            );
        }
        let state = WorldlineState::from_root_store(store, make_node_id(HEAD))
            .map_err(|e| e.to_string())?;
        let mut engine = EngineBuilder::from_state(state.warp_state().clone(), *state.root())
            .scheduler(SchedulerKind::Radix)
            .workers(1)
            .build()
            .map_err(|e| e.to_string())?;
        engine
            .register_rule(rule::inspect())
            .map_err(|_| "cannot register draft inspection rule")?;
        Ok(Self { engine, state })
    }

    pub(super) fn inspect(&mut self, command: &str) -> Result<Option<String>, String> {
        if command.len() > 4096 || !command.trim_start().starts_with('{') {
            return Ok(None);
        }
        let Ok(command) = serde_json::from_str::<Command>(command) else {
            return Ok(None);
        };
        let event = self.ingress(&command)?;
        // Echo materializes ingress even when a guard declines a write. Keep
        // that candidate off the live frontier so a refusal cannot move the
        // parent commit or change replay of the accepted keys.
        let mut candidate = self.state.clone();
        let outcome = self
            .engine
            .commit_with_state(&mut candidate, &[event])
            .map_err(|e| e.to_string())?;
        let Some(head) = readback(&self.state, &candidate, &outcome)? else {
            return Ok(None);
        };
        if head.command != command {
            return Err("inspection readback command mismatch".into());
        }
        let reading = Reading {
            command: head.command,
            cursor: head.cursor,
            commit_id: hex::encode(outcome.snapshot.hash),
        };
        let result = serde_json::to_string(&reading).map_err(|e| e.to_string())?;
        self.state = candidate;
        Ok(Some(result))
    }

    fn ingress(&self, command: &Command) -> Result<IngressEnvelope, String> {
        let prior = self.state.last_snapshot().map(rule::Prior::from);
        let vars = echo_wasm_abi::encode_cbor(&("human:local", command, prior))
            .map_err(|e| e.to_string())?;
        let intent = echo_wasm_abi::pack_intent_v1(OP, &vars).map_err(|e| e.to_string())?;
        Ok(IngressEnvelope::local_intent(
            IngressTarget::DefaultWriter {
                worldline_id: WorldlineId::from_bytes(*self.state.root().warp_id.as_bytes()),
            },
            make_intent_kind("echo.intent/eint-v1"),
            intent,
        ))
    }
}

fn readback(
    before: &WorldlineState,
    after: &WorldlineState,
    outcome: &CommitOutcome,
) -> Result<Option<Head>, String> {
    let snap = &outcome.snapshot;
    let warp = before.root().warp_id;
    let [entry] = outcome.receipt.entries() else {
        return Err("missing draft inspection receipt".into());
    };
    outcome.patch.validate_digest().map_err(|e| e.to_string())?;
    let commit_id = compute_commit_hash_for_receipt(
        &snap.state_root,
        &snap.parents,
        &snap.patch_digest,
        snap.policy_id,
        Some(&outcome.receipt),
    );
    if entry.disposition != TickReceiptDisposition::Applied
        || entry.rule_id != *blake3::hash(RULE.as_bytes()).as_bytes()
        || snap.tx != outcome.receipt.tx()
        || snap.root != *before.root()
        || snap.parents != before.last_snapshot().map(|s| s.hash).as_slice()
        || snap.hash != commit_id
        || snap.patch_digest != outcome.patch.digest()
        || snap.decision_digest != outcome.receipt.digest()
        || snap.state_root != after.state_root()
        || after.last_snapshot().map(|s| s.hash) != Some(commit_id)
    {
        return Err("unverified draft inspection commit".into());
    }
    let genesis = before
        .initial_state()
        .store(&warp)
        .ok_or("missing inspection genesis")?;
    let old = before
        .store(&warp)
        .ok_or("missing prior inspection state")?;
    let current = after
        .store(&warp)
        .ok_or("missing committed inspection state")?;
    for label in [BASIS, TEXT] {
        let id = make_node_id(label);
        if !current
            .edges_from(&snap.root.local_id)
            .any(|edge| edge == &source_edge(label))
            || genesis.node_attachment(&id) != current.node_attachment(&id)
        {
            return Err("inspection changed the draft source".into());
        }
    }
    let id = make_node_id(HEAD);
    if old.node_attachment(&id) == current.node_attachment(&id) {
        return Ok(None);
    }
    let slot = AttachmentKey::node_alpha(*after.root());
    let matches_head = outcome.patch.ops().iter().any(|op| matches!(op,
        WarpOp::SetAttachment { key, value } if *key == slot && value.as_ref() == current.node_attachment(&id)
    ));
    if !matches_head {
        return Err("inspection head disagrees with committed patch".into());
    }
    let bytes = current
        .node_attachment(&id)
        .and_then(|a| contents(HEAD, a))
        .ok_or("missing inspection head")?;
    echo_wasm_abi::decode_cbor(bytes)
        .map(Some)
        .map_err(|e| e.to_string())
}
