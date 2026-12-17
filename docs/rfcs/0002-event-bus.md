---
title: "RFC 0002: Event Bus"
summary: "Route typed messages through one-way endpoints with bounded delivery and explicit failure."
type: decision
status: draft
visibility: private
authors: [James Ross]
created: 2026-12-16T17:30:00-08:00
---

# RFC 0002 · Event Bus

**Editor’s Edition · Proposed for review**

A user types into Desk while two views follow the draft. One view keeps up. The other stalls. The editor must be able to submit the next edit, the healthy view must keep receiving changes, and the stalled view must learn that it missed something.

Desk needs two messaging primitives to do this. A point-to-point channel carries an instruction to one receiver. A fan-out channel offers a message to each matching subscription. Both have bounded queues. Each makes failure visible to the party that can act on it.

**Decision requested.** Adopt these primitives inside Desk. Migrate the draft bridge first. Keep terminal input and rendering on Bijou’s runtime bus. Exercise the same ports with a terminal-free consumer before considering extraction.

## Contents

- [1. Ownership](#1-ownership)
- [2. Endpoints](#2-endpoints)
- [3. Admission and delivery](#3-admission-and-delivery)
- [4. Dispatch and shutdown](#4-dispatch-and-shutdown)
- [5. Routes and future exchanges](#5-routes-and-future-exchanges)
- [6. Acceptance](#6-acceptance)
- [Appendices](#appendices)

```mermaid
mindmap
  root((Event Bus))
    Typed endpoints
    Bounded delivery
    Dispatch and shutdown
    Routes and exchanges
```

_Figure 0.1. The main parts of this proposal, shown in the order a reader encounters them._

## 1. Ownership

The application creates channels at startup and gives each component only the endpoints it needs. A component can use those endpoints without knowing which bus created them.

```mermaid
flowchart TD
    UI["Wesley UI binding"] -->|Intent| Bridge["Wasm adapter"]
    Bridge -->|Send| Command["Command queue"]
    Command -->|Receive| Host["Execution host · RFC 0003"]
    Host -->|Committed readback| Observer["Observation · RFC 0004"]
    Observer -->|Publish| Topic["Fan-out channel"]
    Topic --> A["View subscription"]
    Topic --> B["Inspector subscription"]
    A --> Bridge
    Bridge -->|Projection| UI
```

_Figure 1.1. The draft path from UI intent through execution and observation to independent subscribers._

The host owns execution. Observation interprets committed readings and constructs projection updates. Messaging moves opaque typed values. Adapters validate and translate at boundaries. Presentation owns interaction and rendering.

A bus instance owns its queues, admission policy and lifecycle. Crossing into another instance requires an explicit route with source and destination endpoints. No component receives a global registry. No channel name confers authority.

## 2. Endpoints

Each endpoint grants a specific operation.

| Endpoint | Permitted operation | Constraint |
| --- | --- | --- |
| `Sender<T>` | Offer a command | May be shared among authorized producers |
| `Receiver<T>` | Take the next command | Exactly one designated receiver |
| `Publisher<T>` | Offer a publication | Cannot acquire consumer privileges through this handle |
| `SubscriptionFactory<T>` | Register a consumer within its assigned scope | Held by the composition root or a delegated service |
| `Subscription<T>` | Receive, inspect delivery status and dispose | Cannot publish, widen scope or create sibling subscriptions |

_Table 2.1. Endpoint operations and the authority associated with each handle._

Illustrative Rust wiring follows. The names describe roles and leave allocation and scheduling choices open.

```rust
let (send, receive) = bus.command::<ReplaceDraft>(command_limits);
let (publish, subscriptions) = bus.fanout::<DraftUpdate>(topic_limits);

let editor = EditorPort { send };
let host = HostPort { receive };
let observation = ObservationPort { publish };
let inspector = InspectorPort { updates: subscriptions.subscribe()? };
```

_Listing 2.1. Illustrative Rust wiring gives each component the endpoint its role requires._

The Wasm adapter exposes only the corresponding application operations. In particular, the editor cannot publish a successful edit or drive the Echo scheduler. A subscriber that needs recovery obtains a separate observation port.

## 3. Admission and delivery

Declare positive queue limits, a message-size limit, a maximum subscription count and a drain budget before opening a channel. The producer or codec supplies a bounded representation for variable-size values. Charge retained payloads as well as queue entries. Reject registration when its reserved capacity cannot be provided.

### Commands

A successful send transfers one message into the queue. A rejected send transfers none. Admission and its ordering position are decided together.

| Result | Consequence |
| --- | --- |
| `Accepted` | The receiver may take this message once. Execution remains pending. |
| `Full` | No queue slot is available. The caller retains the input. |
| `TooLarge` | The value exceeds the declared bound. |
| `NoReceiver` | No handler is attached. |
| `Closed` | The channel no longer accepts work. |

_Table 3.1. Command admission results and their consequences for the caller._

A channel preserves admission order. Concurrent producers cannot infer that order from wall-clock timestamps. Different channels have independent orders. The receiver owns a command after taking it. The bus never retries it. A caller needing a domain result must use an explicit result contract.

### Publications

Determine membership once at publication. Each live matching subscription gets one logical copy in order, even if several of its selectors match. Two distinct subscriptions owned by the same component each get a copy. Immutable storage may be shared.

Each subscription owns a bounded queue and a delivery status. If a complete message will not fit, discard that subscription’s pending values, mark it **Gapped** and stop accepting values for it. Continue offering the publication to the others. A publication with no subscribers succeeds and creates no backlog.

The gap is sticky and observable outside the data queue. A consumer can inspect it even when no further publication occurs. Wake waiting consumers on a status transition. A consumer already running may finish its current callback. No subsequent data callback may begin on that subscription. Recovery creates a new subscription.

A publication rejected before fan-out, including an oversized value, returns a failure to the producer. Provide a publisher operation to invalidate affected subscriptions without queuing data. RFC 0004 requires this operation when a committed change cannot be published. If the affected set is unknown, invalidate the entire topic.

## 4. Dispatch and shutdown

The first adapter runs a serialized, non-reentrant drain. A turn takes a bounded set of ready deliveries, visits consumers fairly and yields to the host when its budget expires. Work enqueued by a callback waits for a later turn. Release queue locks and Rust borrows before crossing into consumer code.

Disposal takes effect before the next callback starts, including callbacks already selected for a turn. Release queued values and registrations. Repeated disposal is harmless. Isolate a reported callback failure or JavaScript exception by terminating the affected subscription and exposing the failure. A callback that blocks the only thread can still stall that thread. Queue isolation provides no preemption.

On orderly shutdown, stop command admission, drain admitted commands through the attached receiver, then close publications and notify subscribers. An abrupt receiver loss closes its channel and exposes the number of abandoned queued commands to the owner. The application must treat unconfirmed outcomes as unresolved. In-memory delivery offers no crash recovery.

## 5. Routes and future exchanges

An optional address matcher compares whole segments. Observation defines the address vocabulary and encoding. The bus never opens a model payload to discover its fields. A mutation spanning multiple fields travels as one value through the observation protocol.

| Exchange | Composition | Contract still required |
| --- | --- | --- |
| Request/reply | Request and reply channels | One responder, correlation scoped to the connection lifetime, deadline and at-most-once completion |
| Duplex | Opposing channels | Independent closure rules |
| Streaming response | Request and correlated item stream | Ordering, terminal result and cancellation |
| Scatter/gather | Fan-out plus aggregator | Membership, reduction and partial failure |

_Table 5.1. Future exchanges and the rules each composition must define._

A late reply cannot reopen a completed request. Timeout ends the wait and makes no assertion about rollback. A disconnect fails outstanding waits bound to that connection. A future network adapter owns framing, multiplexing, peer authorization and validation before local admission. These exchanges and network transport remain outside the first implementation.

## 6. Acceptance

Use these cases to verify the generic bus and the draft migration.

- [ ] Deliver a non-model value through the same primitives without linking Echo, Wasm, Wesley UI or Bijou into messaging.
- [ ] Compile-fail an attempt to publish through a subscription or duplicate the designated receiver.
- [ ] Fill a command queue and verify that rejected commands never reach the handler.
- [ ] Overflow one subscriber and observe its gap without a later publication. Verify uninterrupted ordered delivery to a healthy peer.
- [ ] Publish A, enqueue B from A’s first callback and verify that every continuing subscriber sees A before B.
- [ ] Dispose a selected callback before invocation and isolate a throwing subscriber.
- [ ] Verify bounded draining, registration limits, oversized publication handling and receiver loss.
- [ ] Run the draft bridge alongside Bijou’s independent input and render loop.

## Appendices

### Related proposals

[RFC 0003](0003-echo-application-execution.md) defines what establishes a committed edit. [RFC 0004](0004-model-observation-and-projections.md) defines what a projection can safely display after a delivery gap.

### Colophon

Written by James Ross on December 16, 2026. Codex (GPT-6) prepared the editorial formatting for review. The proposal and its verification plan remain drafts.
