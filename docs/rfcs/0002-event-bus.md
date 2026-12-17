---
title: "RFC 0002: Event Bus"
summary: "Compose exchanges from one-way typed channels and keep model observation outside the bus."
type: rfc
status: proposed
visibility: private
created: 2026-12-16T17:30:00-08:00
---

# RFC 0002: Event Bus

**Status: Proposed for review**

Desk’s Event Bus routes opaque typed messages through one-way channels. Model observation is a separate protocol that uses those channels to report committed changes. The application wires both together and passes each component only the Rust handles it needs. An observer receives changes through a subscriber handle. Publishing authority stays with the component that owns the model.

## Four layers

Start with modules in the existing Desk project. Messaging and observation can live under the same Rust crate, with the existing Wasm and TypeScript code serving as adapters and presentation. The composition root is where the application creates channels and connects the ports.

| Layer | Owns |
| --- | --- |
| Messaging | Typed channels, admission, delivery, bounded buffering, and endpoint lifecycle. |
| Observation | Model identity, revisions, committed field changes, mutation batches, atomic snapshots with stream positions, and projection recovery. |
| Adapters | Boundary translation, validation, and explicit routing between bus instances. Wasm is the first adapter. Network adapters can later handle framing and multiplexing. |
| Presentation | Views and interaction. Bijou’s runtime bus continues to handle terminal input and rendering messages. |

_Table 1. Responsibilities by layer. The application connects the ports at startup._

```mermaid
flowchart TD
    subgraph Presentation["Presentation"]
        View["Bijou views and runtime bus"]
    end
    subgraph Adapters["Adapters"]
        Wasm["Wasm adapter"]
        Network["Future network adapter"]
    end
    subgraph Observation["Observation"]
        Service["Settings service and model"]
        Stream["Snapshots and committed changes"]
    end
    subgraph Messaging["Messaging"]
        Commands["Point-to-point command channel"]
        Events["Fan-out event channel"]
        Other["Other typed channels"]
    end
    Root["Application composition root"]
    Root -.->|Injects endpoints| Wasm
    Root -.->|Injects endpoints| Service
    View -->|User intent| Wasm
    Wasm -->|Send| Commands
    Commands -->|Receive| Service
    Service -->|After commit| Stream
    Stream -->|Publish| Events
    Events -->|Subscribe| Wasm
    Wasm -->|Project state| View
    Network -.->|Explicit route| Other
```

_Figure 1. Desk composes its layers through scoped endpoints. The messaging layer treats model changes, chat messages, and completed jobs as typed payloads._

Multiple independent bus instances can share these primitives. Routing between instances is explicit. A future network adapter can attach to its own bus and forward selected traffic to the application bus.

## Compose exchanges from one-way channels

Messaging provides two primitive delivery shapes. A **point-to-point** channel delivers each admitted message to one consumer. A **fan-out** channel delivers a copy to each matching subscriber. Both move messages in one direction. Higher-level exchanges specify how several channels work together.

| Exchange | Composition | Additional contract |
| --- | --- | --- |
| Command | One point-to-point channel | Admission reports accepted or rejected. The handler owns the command’s effect. |
| Publish/subscribe | One fan-out channel | The producer publishes once. Each matching subscription receives a copy. |
| Request/reply | One request channel and one reply channel | Exactly one responder for each request. A correlation ID pairs a reply with its request. The caller’s deadline bounds the exchange. |
| Duplex | Two opposing one-way channels | Each side has its own send and receive endpoints. |
| Streaming response | One request channel and a correlated response stream | The exchange defines item order, completion, errors, and cancellation. |
| Scatter/gather | A fan-out request and an explicit reply aggregator | The exchange specifies responder membership, reduction, deadline, and partial-failure rules. |

_Table 2. Valid exchanges are built from one-way channels. Each exchange adds only the rules it needs._

A request/reply contract has one designated responder. An exchange that contacts several responders must say which responses count and when gathering ends. Membership may be fixed at dispatch or governed by another explicit rule. Transport multiplexing can carry any of these logical channels over one connection without changing the exchange contract.

```mermaid
sequenceDiagram
    participant Caller
    participant Requests as Request channel
    participant Handler
    participant Replies as Reply channel
    Caller->>Requests: Request with correlation ID 42
    Requests->>Handler: Deliver request 42
    Handler->>Replies: Reply with correlation ID 42
    Replies->>Caller: Complete request 42
    Note over Caller,Replies: After timeout or cancellation a late reply cannot complete the request
```

_Figure 2. Request/reply composes two one-way channels with an explicit correlation rule._

## Express authority with Rust handles

The composition root creates and connects the channels. Components depend on their ports rather than receiving a bus-wide registry. These proposed signatures illustrate which operations each component is allowed to perform.

```rust
struct SettingsController {
    commands: Sender<SettingsCommand>,
}

struct SettingsView {
    changes: Subscriber<SettingsChange>,
}

struct SettingsService {
    commands: Receiver<SettingsCommand>,
    changes: Publisher<SettingsChange>,
}

// In the composition root
let (commands, handler) = bus.command::<SettingsCommand>(command_capacity);
let (changes, observers) = bus.fanout::<SettingsChange>(change_capacity);
let controller = SettingsController { commands };
let view = SettingsView { changes: observers.subscribe() };
let service = SettingsService { commands: handler, changes };
```

_Listing 1. Illustrative Rust API. The service can receive commands and publish changes. The view can only subscribe to changes._

Keep endpoint construction and privileged wiring outside component APIs. A controller can request changes through its sender. The settings service owns the model and the publisher. A view cannot obtain a publisher from its subscriber. A TypeScript adapter can expose an equally narrow subscription port across Wasm.

## Observe models over messaging

Observation owns the contract between a model and its projections. After a mutation commits, the protocol publishes a change with model type, instance ID, field path, effective value, and revision. Changes from one mutation share a revision and have an explicit batch boundary. Observation applies each batch together when a projection requires a consistent view.

The bus can use a reusable **segment-prefix routing strategy** on message addresses. Observation chooses the model address format. For example, `/settings/desk` is an instance address and `/settings/desk/appearance/theme` is a field address. Matching compares whole segments, so `/settings/desktop` is a different instance.

```mermaid
flowchart LR
    Model["Committed settings mutation"] --> Protocol["Observation builds a field-change event"]
    Protocol --> Address["/settings/desk/appearance/theme"]
    Address --> Route["Segment-prefix routing strategy"]
    Route --> Type["/settings"]
    Route --> Instance["/settings/desk"]
    Route --> Field["/settings/desk/appearance/theme"]
```

_Figure 3. Observation gives the address its model meaning. The routing strategy only compares address segments._

Observation captures a snapshot and its stream position atomically, then applies later changes in order. On a model subscription overrun, observation stops applying deltas and requires a fresh snapshot. Messaging reports the delivery gap through its generic overflow contract. Revision checks and snapshot retrieval stay in observation.

```mermaid
stateDiagram-v2
    [*] --> AwaitingSnapshot
    AwaitingSnapshot --> FollowingChanges: Accept snapshot and position
    FollowingChanges --> FollowingChanges: Apply next committed batch
    FollowingChanges --> AwaitingSnapshot: Delivery gap
    FollowingChanges --> [*]: Unsubscribe
    AwaitingSnapshot --> [*]: Unsubscribe
```

_Figure 4. Projection recovery belongs to observation. The bus reports a delivery gap without knowing what the consumer does next._

## Delivery and first implementation

Start with in-memory delivery. The messaging contract preserves admission order on a logical channel and defines queue capacity, admission rejection, and overrun notification. Different channels and bus instances have independent ordering. Adapters own transport behavior, including multiplexing and any future network admission or reconnect rules.

Implement point-to-point and fan-out channels with role-specific Rust endpoints, then put the draft model on the observation protocol across the existing Wasm bridge. The [settings RFC](0001-settings.md) provides the next consumer. Network implementation, streaming response, and scatter/gather can wait for a concrete caller.

1. Deliver a non-model message through the same messaging primitives as a model change.
2. Verify that observer code cannot obtain a publishing operation from its Rust endpoint.
3. Verify type, instance, and field path matches, including exclusion of similarly named siblings.
4. Join during a committed update and receive a consistent snapshot followed by later batches.
5. Force a delivery gap and verify that observation recovers with a snapshot.
6. Verify that Bijou’s runtime bus still routes terminal input and rendering independently.

The first slice proves the boundary between the generic bus and the model-specific protocol over Wasm.

## Appendices

### Shared glossary

| Term | Meaning |
| --- | --- |
| Model | The domain representation owned and changed by Rust. |
| Observation | The protocol that exposes committed model changes and supplies consistent snapshots. |
| Event Bus | An instance that routes typed messages under declared delivery contracts. |
| Channel | A one-way typed route with point-to-point or fan-out delivery. |
| Exchange | A communication pattern made from one or more channels. |
| Endpoint | A typed handle that grants a specific operation, such as sending or subscribing. |
| Composition root | Application startup code that creates channels and passes endpoints to components. |
| Multiplexing | An adapter carrying multiple logical channels over one connection. |

_Table 3. The terminology distinguishes the bus, the observation protocol, and the application’s wiring._

### Colophon

Drafted on December 16, 2026 by Codex for human review. This RFC describes a proposed design. The existing Wasm draft bridge is the reference point for migration.
