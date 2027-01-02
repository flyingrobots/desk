//! One session-local WARP worldline for editing and submitting human prompts.
//! The only cache is a text-free projection of verified native receipts.

mod atoms;
mod readback;
mod rules;

use warp_core::{
    EdgeRecord, Engine, EngineBuilder, GraphStore, IngressEnvelope, IngressTarget, NodeRecord,
    SchedulerKind, WorldlineId, WorldlineState, make_edge_id, make_intent_kind, make_node_id,
    make_type_id, make_warp_id,
};

use atoms::{ACTOR, CONTENT, HEAD, Head, Input, edit};
pub(super) use atoms::{Command, Disposition};

pub(super) struct Tick {
    pub commit_id: String,
    pub state_root_before: String,
    pub state_root_after: String,
    pub revision: u64,
    pub digest_before: String,
    pub digest_after: String,
    pub revision_before: u64,
    pub replaced_bytes: u32,
    pub inserted_bytes: u32,
}

pub(super) struct View {
    pub text: String,
    pub submission: Option<String>,
    pub basis: String,
    pub revision: u64,
    pub commit_id: Option<String>,
}

pub(super) struct Draft {
    engine: Engine,
    state: WorldlineState,
    ticks: Vec<Tick>,
}

// Echo's state root covers precisely the nodes reachable from the root.
fn content_edge() -> EdgeRecord {
    EdgeRecord {
        id: make_edge_id(CONTENT),
        from: make_node_id(HEAD),
        to: make_node_id(CONTENT),
        ty: make_type_id("desk/draft/has-content/v1"),
    }
}

impl Draft {
    pub(super) fn open() -> Result<Self, String> {
        let mut store = GraphStore::new(make_warp_id("desk/draft/v1"));
        let genesis = Head {
            revision: 0,
            disposition: Disposition::Applied,
        }
        .encode()
        .ok_or("cannot encode draft genesis")?;
        for (label, value) in [(HEAD, genesis), (CONTENT, edit(""))] {
            let node = make_node_id(label);
            store.insert_node(
                node,
                NodeRecord {
                    ty: make_type_id(label),
                },
            );
            store.set_node_attachment(node, Some(value));
        }
        store.insert_edge(make_node_id(HEAD), content_edge());
        let state = WorldlineState::from_root_store(store, make_node_id(HEAD))
            .map_err(|e| e.to_string())?;
        let mut engine = EngineBuilder::from_state(state.warp_state().clone(), *state.root())
            .scheduler(SchedulerKind::Radix)
            .workers(1)
            .build()
            .map_err(|e| e.to_string())?;
        for rule in rules::registered() {
            engine
                .register_rule(rule)
                .map_err(|_| "cannot register draft rules")?;
        }
        let session = Self {
            engine,
            state,
            ticks: Vec::new(),
        };
        session.read()?;
        Ok(session)
    }

    pub(super) fn read(&self) -> Result<View, String> {
        let cut = readback::cut(&self.state)?;
        let revision = self.state.current_tick().as_u64();
        if cut.head.disposition != Disposition::Applied || cut.head.revision != revision {
            return Err("draft revision does not match Echo".into());
        }
        let commit_id = self
            .state
            .last_snapshot()
            .map(|snap| hex::encode(snap.hash));
        match self.ticks.last() {
            None if revision == 0 && cut.draft.is_empty() && commit_id.is_none() => {}
            Some(tick)
                if tick.revision == revision
                    && tick.digest_after == cut.digest
                    && tick.state_root_after == hex::encode(self.state.state_root())
                    && commit_id.as_ref() == Some(&tick.commit_id) => {}
            _ => return Err("draft reading does not match verified history".into()),
        }
        Ok(View {
            basis: cut.basis(),
            text: cut.draft,
            submission: cut.submitted.map(|(prompt, _)| prompt),
            revision,
            commit_id,
        })
    }

    pub(super) fn tick(&self, index: usize) -> Option<&Tick> {
        self.ticks.get(index)
    }

    pub(super) fn admit(
        &mut self,
        observed_basis: Option<String>,
        command: Command,
    ) -> Result<Disposition, String> {
        let input = Input {
            actor: ACTOR.into(),
            observed_basis,
            command,
        };
        let event = self.ingress(&input)?;
        // Echo materializes ingress even for a refused command. Commit to a
        // candidate so that such a refusal cannot change the live ancestry.
        let mut candidate = self.state.clone();
        let result = self
            .engine
            .commit_with_state(&mut candidate, std::slice::from_ref(&event))
            .map_err(|e| e.to_string())?;
        let (old, next) =
            readback::verify(&self.state, &candidate, &event, &input.command, &result)?;
        if next.head.disposition == Disposition::Applied {
            self.ticks.push(Tick {
                commit_id: hex::encode(result.snapshot.hash),
                state_root_before: hex::encode(self.state.state_root()),
                state_root_after: hex::encode(result.snapshot.state_root),
                revision: next.head.revision,
                digest_before: old.digest,
                digest_after: next.digest,
                revision_before: old.head.revision,
                replaced_bytes: old.bytes,
                inserted_bytes: next.bytes,
            });
            self.state = candidate;
        }
        Ok(next.head.disposition)
    }

    fn ingress(&self, input: &Input) -> Result<IngressEnvelope, String> {
        let vars = echo_wasm_abi::encode_cbor(input).map_err(|e| e.to_string())?;
        let bytes =
            echo_wasm_abi::pack_intent_v1(input.command.op(), &vars).map_err(|e| e.to_string())?;
        Ok(IngressEnvelope::local_intent(
            IngressTarget::DefaultWriter {
                worldline_id: WorldlineId::from_bytes(*self.state.root().warp_id.as_bytes()),
            },
            make_intent_kind("echo.intent/eint-v1"),
            bytes,
        ))
    }
}
