---
title: "RFC 0004: Model Observation and Projections"
summary: "Keep Desk projections consistent with committed readings across filtering, subscription races and delivery loss."
type: decision
status: draft
visibility: private
authors: [James Ross]
created: 2026-12-16
---

# RFC 0004 · Model Observation and Projections

**Proposed for review**

A user edits a draft while an inspector is opening. The inspector requests a snapshot of A. The user types B. The notification for B arrives first. If the inspector paints A when the snapshot finally arrives, it has moved backward without losing a single message.

Desk must make that sequence impossible.

**Decision requested.** Give observation sole responsibility for turning committed readings into scoped snapshots and atomic updates. Start with one live draft. Prove the protocol with the Wesley UI binding and an independent inspector. Use settings to test filtering and model lifecycle before generalizing the implementation.

## Contents

- [1. The law a projection must satisfy](#1-the-law-a-projection-must-satisfy)
- [2. Where the protocol lives](#2-where-the-protocol-lives)
- [3. Keep the identities distinct](#3-keep-the-identities-distinct)
- [4. Open a subscription without a race](#4-open-a-subscription-without-a-race)
- [5. Publish one committed change at a time](#5-publish-one-committed-change-at-a-time)
- [6. Loss and recovery](#6-loss-and-recovery)
- [7. Historical readings](#7-historical-readings)
- [8. Evidence required for acceptance](#8-evidence-required-for-acceptance)
- [Appendices](#appendices)

```mermaid
mindmap
  root((Model observation))
    Projection law
    Snapshot and stream position
    Atomic updates
    Loss and recovery
```

_Figure 0.1. The main parts of this proposal, shown in the order a reader encounters them._

## 1. The law a projection must satisfy

For a fixed scope and source history, applying all matching updates after a snapshot through a chosen committed position must produce the same value as a fresh authoritative reading of that scope at that position.

```text
apply(snapshot(scope, p), updates(scope, p < position <= q))
    = project(scope, reading(q))
```

_Listing 1.1. The required equivalence between incremental updates and a fresh authoritative reading._

Compare values, presence and model identities. Delivery metadata may differ. The law requires a consistent starting cut, a single ordered history and uninterrupted coverage. Once any condition fails, stop incremental application.

The first experiment checks this law while the host holds the selected head stable. It makes no assumption that an arbitrary past reading is available.

## 2. Where the protocol lives

The execution host supplies committed readings for observation to project.

```mermaid
flowchart TD
    Host["Echo adapter · RFC 0003"] -->|Receipt and complete readback| Source["Observation source"]
    Source -->|Capture at one cut| Snapshot["Scoped snapshot"]
    Source -->|Filter one committed change set| Stream["Bounded delivery · RFC 0002"]
    Snapshot --> Projector["Projection owner"]
    Stream --> Projector
    Projector -->|Atomic replacement| Binding["Wesley UI binding"]
    Projector -->|Delivery gap| Recovery["Discard generation and reopen"]
    Recovery --> Source
```

_Figure 2.1. Observation turns committed readings into scoped snapshots and atomic updates._

The execution host establishes which changes committed. Observation owns selection, attribution, recovery and the correspondence between a reading and the stream. The bus reports delivery status. The projection owner installs a complete immutable value before notifying views. Renderers receive that value and emit user intent.

The projection owner may live in TypeScript. The serialized decision to capture a cut lives with the Rust source. No JavaScript callback runs inside that decision.

## 3. Keep the identities distinct

The draft pilot uses separate identifiers for an edit basis, a commit, a snapshot cut, a display revision and a subscription generation.

| Question | Answer for the draft pilot |
| --- | --- |
| Which draft did the user see? | The live session and Echo edit host’s opaque Basis containing digest and worldline tick |
| Which transition produced a changed value? | The host’s Committed result, including its receipt and before/after bases |
| Which changes does the snapshot include? | The observation source’s cut in its serialized publication order |
| What does the existing UI display? | Draft text and the compatible session-local revision starting at zero |
| Is this delivery still valid? | The current subscription generation and RFC 0002 delivery status |

_Table 3.1. Distinct identities and positions used by the draft observation protocol._

A cut is a boundary in a source’s publication order. It may be implemented by registering a queue under the same serialization used to capture the reading. No new durable counter or commit identifier is required. For the pilot, the session and draft revision can describe the cut because the host publishes one replacement per changed commit in order.

A generation identifies one attempt to open a subscription. A fresh handle with distinct object identity is sufficient. It grants no execution authority. Never use revision gaps to infer loss on a filtered stream. If an adapter cannot preserve FIFO ordering and surface gaps, it must add an equivalent continuity check or refuse the binding.

## 4. Open a subscription without a race

Expose one operation, conceptually `observe(scope)`, returning a snapshot, a subscription and a means of disposing both. Independent calls to “read current value” and “subscribe from now” cannot implement this guarantee without coordination.

1. Validate the requested scope against the consumer’s observation port. Reserve bounded queue and snapshot capacity. Fail explicitly if either is unavailable.
2. Within the source’s serialized turn, capture a complete immutable reading and its cut, and register the subscription for later publications. A commit cannot fall between these actions. Release the turn before delivery.
3. Buffer later matching change sets on that subscription while the snapshot crosses Wasm. Do not apply them yet.
4. At installation, verify that the generation still owns the projection and the subscription is live. Install the snapshot once. Drain buffered updates in order.
5. If the generation was disposed, replaced or gapped, discard its pending installation. A newer generation always wins, regardless of arrival order.

The source serializes committed readback, publication and subscription opening. If a commit is known but readback is incomplete, the source cannot certify a current snapshot. Wait within the configured budget or return unavailable. Never label the preceding value current.

### The opening race

This example follows two subscription generations while the first snapshot is in flight.

| Step | Source | Inspector |
| --- | --- | --- |
| 1 | Capture A and register generation 7 | Await snapshot |
| 2 | Commit B | Buffer B |
| 3 | Commit C into a full one-entry queue | Generation 7 becomes gapped |
| 4 | Capture C for generation 8 | Install C |
| 5 | The original snapshot of A arrives | Discard generation 7 without painting A |

_Table 4.1. Generation checks prevent a delayed snapshot from replacing a newer projection._

This case belongs in the Wasm integration suite. A test that always completes the snapshot synchronously cannot establish the guarantee.

## 5. Publish one committed change at a time

For the draft, retain the RFC 0003 host result and validate the complete readback against its resulting basis. Publish one replacement containing the projected text, compatibility revision and opaque basis. Keep commit attribution available at the source. The initial empty reading has no fabricated receipt. An identical replacement at the current basis produces no update.

**The mutation determines the unit of atomicity. The subscription determines the scope of visibility.** The [accepted settings delivery decision](settings-change-delivery-decision.md) establishes these invariants as the normative observation contract for Desk.

- One committed model mutation produces one logical change set containing the instance identity, revision, original commit attribution and all effective field changes.
- Each matching subscription receives at most one filtered change set per mutation. Union overlapping selectors and deduplicate selected fields. Empty matches produce no delivery.
- Filter before subscriber queue admission and before adapter serialization. Charge the subscriber’s budget against the filtered change set and keep unselected fields inside the observation source.
- Make all selected changes visible atomically with their original commit attribution.
- When the affected scope is known, invalidate only the subscribers whose delivery failed. Recover from committed readings without re-executing the mutation.

| Subscription | One commit changes theme and contrast |
| --- | --- |
| `/settings` | One update containing both fields and the instance identity |
| `/settings/desk` | One update containing both fields |
| `/settings/desk/appearance/theme` | One update containing only theme |
| `/settings/desktop` | No update |

_Table 5.1. One committed settings change produces one update per matching subscription, restricted to its scope._

Internally use vectors of segments. For display and interchange, escape a literal tilde as `~0` and a literal slash as `~1` within each segment. Split before decoding, decode once and reject malformed escapes. Compare decoded segments exactly. An instance named `desk/a` occupies one segment written `desk~1a`. Never match by raw string prefix.

If the filtered change set exceeds one subscriber’s delivery budget, invalidate that subscription and continue delivering to subscribers whose payloads fit. Fragmented delivery is a deferred optimization that requires its own protocol decision.

### Presence and lifecycle

An instance snapshot distinguishes absent from present with an empty value. Creation supplies the initial selected values. Deletion removes the instance and invalidates its descendants, including field-only projections. Recreating a logical ID requires a distinguishable incarnation or a reset of affected subscriptions before reuse. A removed field differs from a field whose value is null.

An instance or field subscription may remain live while its target is absent. A new instance in scope then becomes visible through creation. A type snapshot must cover all selected instances at one consistent cut. If the source cannot provide that cut, decline the scope. Cross-model transactions are outside this proposal.

## 6. Loss and recovery

A projection starts with a snapshot and returns to that step if it loses coverage.

```mermaid
stateDiagram-v2
    [*] --> Opening
    Opening --> Live: Install current snapshot
    Opening --> Stale: Gap or invalid reading
    Live --> Stale: Lost coverage or failed apply
    Stale --> Opening: Fresh subscription
    Stale --> Unavailable: Recovery budget exhausted
    Unavailable --> Opening: Explicit retry
    Opening --> Disposed: Close
    Live --> Disposed: Close
    Stale --> Disposed: Close
    Unavailable --> Disposed: Close
    Disposed --> [*]
```

_Figure 6.1. A projection that loses coverage reopens or becomes unavailable when its recovery budget runs out._

A gap, failed decode, failed atomic apply or unverified readback makes the affected projection stale. Dispose its subscription, discard unapplied data and revoke the generation. Retain the last verified value only with an explicit stale indication. Keep tentative input separate. Disable submission against an unverified basis until reconciliation.

If publication fails before fan-out, the producer invalidates every affected subscription through the out-of-band operation in RFC 0002. When a commit lacks a trustworthy readback, stop additional writes as required by RFC 0003. A failure confined to one consumer never halts the writer.

For the pilot, allow one automatic reopen per loss episode. A gap during that attempt moves the projection to unavailable. An explicit retry starts a new episode. A successful installation and catch-up ends the episode. This prevents an oversized snapshot or persistently slow consumer from spinning the host.

Recovery reads committed state. It never resubmits the edit, advances its revision, repeats an external effect or issues a scheduler command. A slow consumer may skip intermediate revisions during recovery. An audit consumer requiring every transition needs a separate retained-history contract.

## 7. Historical readings

The first port follows one live source. A future historical port must pin an explicit coordinate and return the resolved identity and evidence posture supported by Echo. It must never silently fall forward to the current head. A pinned reading does not subscribe to live updates. Switching sources or histories requires a new generation and snapshot.

The trusted edit session[^source-1] provides a bounded current view. Its retained bases alone do not establish historical read support. When using the observation ABI[^source-2], preserve the returned artifact and inspect its reading envelope. A partial, obstructed or ambiguous reading cannot satisfy this RFC’s complete-snapshot contract. Do not synthesize an artifact for the demo view.

## 8. Evidence required for acceptance

The draft pilot verifies live observation over Wasm. The settings follow-up covers selector behavior and model lifecycle.

### Draft pilot

- [ ] Run the opening race above across the actual Wasm bridge and prove no obsolete snapshot reaches the renderer.
- [ ] Compare the Wesley UI projection and a terminal-free consumer with a fresh complete read at the same held head.
- [ ] Force loss with no subsequent message. Verify stale detection, bounded recovery and continued healthy delivery.
- [ ] Fail publication after a confirmed commit. Recover the committed text without another submission or revision increment.
- [ ] Dispose during opening and while a callback is queued. Verify no subsequent installation and no retained registration.
- [ ] Reopen after a session replacement with identical text and revision. Reject all deliveries from the former session.

### Settings follow-up

- [ ] Commit a two-field mutation. Verify one logical change set, one atomic update for an instance subscriber, and the original commit attribution on the delivered update.
- [ ] Combine overlapping type, instance and field selectors in one subscription. Verify one delivery with each selected field exactly once. Exercise escaped selectors and verify an empty match sends nothing.
- [ ] Inspect the payload at queue admission and the serialized bytes at the adapter. Verify a field-only subscription receives only the selected field and is charged only for its filtered payload.
- [ ] Make the broad subscriber’s filtered change set exceed its delivery budget while the narrow subscriber’s filtered set fits. Verify only the broad subscriber becomes stale, the narrow subscriber stays current, and recovery leaves the mutation execution count unchanged.
- [ ] Skip unrelated revisions, delete and recreate an instance, and distinguish absence, null and empty text.
- [ ] Generate seeded sequences of mutations, joins, disposal, delays and overflow. At each quiescent checkpoint, compare every live projection with a fresh scoped reading. Save the seed and shortest failing trace on mismatch.

**Adoption boundary.** Passing the draft checks establishes one live observation path. The settings checks establish the general selector and lifecycle contract. Neither establishes durable replay, historical availability or cross-model atomicity.

## Appendices

### References

The related proposals and pinned Echo sources define the boundaries used here.

- [RFC 0002 · Event Bus](0002-event-bus.md)
- [RFC 0003 · Echo Application Execution](0003-echo-application-execution.md)
- Echo trusted edit host[^source-1]
- Echo observation ABI[^source-2]

### Colophon

Written by James Ross on December 16, 2026. Codex (GPT-6) prepared the editorial formatting for review. The proposal and its verification plan remain drafts.

[^source-1]: [1] flyingrobots/echo, “Trusted edit host,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/crates/warp-wasm/src/trusted_edit_host.rs). Shows the text session, basis checks, and readback.

[^source-2]: [2] flyingrobots/echo, “Observation and dispatch ABI,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/crates/echo-wasm-abi/src/kernel_port.rs). Defines the observation, reading, and dispatch types.
