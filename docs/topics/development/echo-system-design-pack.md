# Echo System Design Pack

Use this template to design a system whose application state lives in a WARP graph and whose transitions run through Echo. Copy this file into the target project. Replace the bracketed fields, adapt the diagram, and remove the author instructions and sample. Keep a reason for every inapplicable section. One pack may cover several features that share an authority boundary.

## Why write a pack?

Suppose a timer sends a message. A developer inspecting the final graph can see the message. Can they tell whether a key, an overdue timer or a retry sent it? Could they rewind one step, type another word and explore the result without sending the message twice?

The design must let a second implementer answer those questions with the host disconnected. Write the smallest complete trace first. Walk it forward, cut it in half during an external call, then change one input. Each fact needed to resolve those three cases belongs in the pack.

## How the world meets WARP

A **cut** identifies a precise point in committed graph history. A **rewrite** applies a versioned rule to a bounded part of that graph. An **observation** reports something learned outside the rule. An **effect intent** records a request to act outside the graph. Only live execution can turn that request into an attempt.

```mermaid
flowchart TD
    X["External actor or sensor"] -->|command or sample| A["Admit against a named graph cut"]
    A -->|invalid| N["Refusal without release"]
    A -->|valid| C["Commit rewrite and intents"]
    C -->|readback| V["Pure view"]
    C -->|live claim only| F["Check current authority and fence"]
    F -->|authorized| H["Adapter performs bounded I/O"]
    H -->|result or failure| A
    T["Recorded input during reproduction"] --> A
```

*Conceptual flow.* A user can request an action. A sensor can supply a value. Both enter admission. A committed rewrite may produce zero or more intents. An adapter reports the outcome later through another admission. During reproduction the recorded values replace live sources and the release path stays disconnected.

A pure projection can be rebuilt from the cut. If a value can change the next decision, such as whether a frame was presented before a click, capture it as input. Define where the guarantee ends. Replaying a transcript may be possible even when recreating the microphone signal is deliberately impossible.

## Worked example for authors

*Illustrative trace, not an execution result.* A composer sends after 2,000 ms of inactivity. Its room can request a remote reply. The clock is monotonic within epoch 4. Times below are integer milliseconds. Each row is the next committed cut.

| Cut | External input or internal cause | Rewrite and evidence | External effect |
| --- | --- | --- | --- |
| 1 | Editor event 7 at 100, insert “Hi” into empty draft | Create revision 8 and deadline D due at 2,100 | Request wake D at 2,100 |
| 2 | Wake D at 2,110 and Enter in the same admitted batch | Explicit send wins. Consume revision 8 once and cancel D. Link submission S to immutable “Hi” | None. Posting S to a room graph is a graph operation |
| 3 | Room receipt for S and committed award | Bind reply intent I to room cut, speaker and exact prompt P | None until a live claim |
| 4 | Current authority permits dispatch | Commit claim A for I and the selected endpoint, model and request P | Adapter sends P. Crash before acknowledgment leaves A uncertain |
| 5 | Provider response for A, sequence 1, final text “Hello” | Commit reply once. Repeated identical result has no new effect | None |

To inspect cut 1, show “Hi” and the pending deadline without arming a timer. To reproduce through cut 5, feed the recorded events and compare roots and intent identities with zero dispatches. To branch at cut 1, replace the original next input with an edit at 2,000. D becomes stale. A request for a different prompt needs new evidence. Recovering the original at cut 4 requires reconciliation before any retry. A fork cannot unsend P.

## Copyable design record

### 1. Outcome and authority

**[System name, owner, date, status, baseline revision, target runtime and rule versions]**

[Describe a starting state, user action, visible change and next action. Identify the existing writer, evidence for current behavior, proposed owner, invariants and exclusions. Link adjacent packs. State which old writer disappears at cutover.]

### 2. Graph model and states

[Draw the graph with labeled edges and a Mermaid state, flow or sequence diagram. Show one rejection and an in-flight race. Explain the diagram in text. Mark live-only arrows. Render for all supported themes.]

| Node or edge | Stable key, types, units and bounds | Owning graph and authorized writers | Lifetime, cardinality and invariant |
| --- | --- | --- | --- |
| [entity] | [identity and revision] | [owner and scope] | [what must always hold] |

[Name the cut coordinate, genesis, previous and resulting roots, and references across graphs. Define publication order, receipt checks and repair after a partial transfer.]

### 3. Inputs and observations

List every source of nondeterminism, including human intent, samples, clocks, random draws, configuration, device changes, provider replies, errors and scheduling choices. Distinguish each from an internal decision. Include external reads even when nothing gets written.

| Source and trust | Captured fields, units and limits | Ordering, deduplication and freshness | Privacy and replay source |
| --- | --- | --- | --- |
| [actor or adapter] | [exact value or immutable reference, format, error] | [ID, epoch, sequence, observed basis, tie rule] | [retention, access, redaction, missing-data behavior] |

### 4. Rewrite rules

| Trigger and rule version | Guards, bounded reads and grants | Atomic writes, new intents and receipt | Refusal, conflict or cancellation |
| --- | --- | --- | --- |
| [external or derived] | [expected revision and scope] | [before → after] | [duplicate, stale and racing paths] |

[Specify deterministic ordering and numeric policy. Show what happens if commit fails. Identify the disposable caches and prove that a missed frame or a restart cannot change a decision.]

### 5. External effects

| Committed cause and target | Exact outbound values and budget | Live release and revocation | Returned evidence and limits |
| --- | --- | --- | --- |
| [intent and adapter] | [payload, units, identity, occurrence] | [grant, claim, attempt, stop and retry] | [result, failure, unknown, partial progress, what it proves] |

[For every call, distinguish planned, claimed, dispatched, acknowledged and observed. Identify irreversible disclosures. Describe crash after claim, lost reply, duplicate delivery, late success after cancellation and emergency shutdown. Give any compensation its own authorized intent. Never infer exactly-once physical execution from graph deduplication.]

### 6. Laws and capabilities

[Map each rule to existing Echo operations, pure computation, an Ambyte lawpack if needed, and the host adapter. For each pack give coordinate, status, typed exports, bounded footprint, obstructions, pins, target, provider, verifier and conformance cases. Identify who authenticates inputs, who can deny dispatch and what stays disabled without support. A declaration cannot grant permission.]

### 7. Replay, rewind and recovery

| Operation | Evidence and permitted work | Stop condition |
| --- | --- | --- |
| Inspect or seek | [verified snapshot and patches, visibility today] | [invalid cut, missing or withheld payload] |
| Reproduce | [original rules and ordered external inputs, expected roots, zero live effects] | [first difference and how to locate it] |
| Fork | [parent cut, intervention, recomputed decisions, matching policy for recorded replies] | [changed request or absent evidence] |
| Recover or resume live | [fence old owner, reconcile real effects, revalidate grants, new epochs] | [unknown release, denied authority or incompatible schema] |

[Restore the permissions, consumption, expiry, delegations and law versions effective at the cut. Test a child before and after a revocation. Identify which rules operate entirely within branch history. Separately model present access to retained evidence and permission for new external effects. A historical permission can survive a fork even when a real device is no longer available.]

[Specify how to restore logical time and deadlines, including sleep or clock resets. List which external resources and execution rights a child cannot inherit. Describe the outside consequences of effects released after the selected cut. Separate historical device observations from live status.]

### 8. Evidence and delivery

[Supply an ordered trace with concrete values and expected graph changes. Include a counterexample for each invariant. Name the test entry point, fixture, assertions, side-effect counters and reproducible verification steps. Separate proposed tests from observed results.]

| Increment | Prerequisite and reason | Disabled or safe intermediate behavior | Acceptance evidence and retirement of old path |
| --- | --- | --- | --- |
| [independently testable change] | [needed contract] | [failure behavior] | [test and expected result] |

### Review before implementation

- [ ] A reviewer can locate the owner and causal chain for every visible change.
- [ ] Every outside value has a type, trust boundary, storage policy and replay disposition.
- [ ] Every outward action has a prior durable decision and separately observed outcome.
- [ ] A grant revoked after the fork point remains effective on the child until its own rules change it. Historical authority alone cannot release a real effect.
- [ ] A reviewer can cut the trace before and after a claim, rewind and fork without duplicating an effect.
- [ ] The tests cover denied access, stale input, reversed arrival, lost evidence, restart and a run with all live adapters disconnected.
- [ ] The plan names unresolved assumptions and the evidence required to enable each route.
