---
title: "RFC 0002: Event Bus"
summary: "Define channels, message exchanges, and transport boundaries for Desk models, network traffic, and other consumers."
type: rfc
status: proposed
visibility: private
created: 2026-12-16T17:30:00-08:00
---

# RFC 0002: Event Bus

**Status: Proposed for review**

Give Desk a generic Event Bus for routing typed messages. A channel declares who sends and receives, what exchange it supports, and what delivery guarantees apply. Model changes, command handlers, and network traffic can use the same channel abstractions across separate bus instances.

Desk’s current Wasm bridge publishes draft updates to TypeScript. That is the first migration example. The [settings RFC](0001-settings.md) describes the next example, where a subscriber can follow one field, an instance, or a model type.

## Bus and adapter boundaries

The bus routes admitted messages. A Wasm adapter moves them between Rust and TypeScript, and a network adapter validates peer traffic and maps it to authorized local channels. The application explicitly connects routes across bus instances.

```mermaid
flowchart TD
    Peer["Network peer"] <--> NetworkAdapter["Network adapter"]
    NetworkAdapter <--> NetworkBus["Network bus"]
    NetworkBus -->|Explicit route| AppBus["Application bus"]
    AppBus --> Handler["Rust command handlers"]
    Handler --> Model["Rust models"]
    Model -->|Committed field changes| AppBus
    AppBus --> WasmAdapter["Wasm adapter"]
    WasmAdapter --> Consumers["TypeScript projections and other subscribers"]
```

_Figure 1. Network and application buses can share the same abstractions. Adapters own the boundaries they cross._

Each bus instance can have its own lifecycle, capacity, and routing policy. Bijou’s runtime bus still handles terminal input and rendering messages inside the UI.

## Channel contracts

Direction, delivery, exchange, and transport sharing are independent properties. Request/reply is a bidirectional exchange that can use two one-way routes. A one-way channel can deliver a message to a single handler or fan it out to many subscribers.

| Dimension | Choices | Meaning |
| --- | --- | --- |
| Direction | One-way or bidirectional | Routes allow traffic in one direction or both. |
| Delivery | Point-to-point or fan-out | One designated consumer receives a message, or every matching subscriber receives a copy. |
| Exchange | Command, publish/subscribe, or request/reply | Send an instruction, distribute an event, or await a correlated reply. |
| Transport | Dedicated or multiplexed | A connection carries one logical channel or several identified channels. |

_Table 1. Independent properties of channels, exchanges, and transport._

A one-way command reports whether it was accepted for delivery. A completed command may produce a domain event for interested subscribers. When the caller needs a result for that specific invocation, use request/reply. The handler contract declares the reply and error types.

## Model events and subscriptions

When a connected model changes, Rust emits a field-change event after committing the mutation. Each event carries the model type, instance ID, field path, effective value, and revision. Channel identity selects the delivery contract, while the path selects events within a channel.

```mermaid
flowchart LR
    Model["Rust settings model"] --> Event["/settings/desk/appearance/theme"]
    Event --> Channel["Model changes channel"]
    Channel --> Type["/settings<br/>All settings instances"]
    Channel --> Instance["/settings/desk<br/>All fields on one instance"]
    Channel --> Field["/settings/desk/appearance/theme<br/>One field"]
```

_Figure 2. A single theme change reaches type, instance, and field subscribers._

Match paths by segment. For example, a subscription to `/settings/desk` includes the theme event and excludes the sibling instance `/settings/desktop`. Each matching subscription receives one copy. Adapters share one segment encoding so instance IDs remain unambiguous.

Model channels can offer an initial snapshot plus changes. Capture the snapshot and its position in the stream together, then deliver later events in order. A new instance subscriber receives the current values of all fields in scope. If one mutation changes several fields, the events share a revision and the stream marks the batch boundary so subscribers can apply the complete change together.

## Request/reply and multiplexing

A request carries a correlation ID. The reply carries that same ID and returns a value or an error. The caller has a deadline, and the adapter releases pending state on completion, cancellation, or disconnect. A late reply cannot complete a closed request.

```mermaid
sequenceDiagram
    participant Caller
    participant Bus
    participant Handler
    Caller->>Bus: Request with correlation ID 42
    Bus->>Handler: Deliver request 42
    alt Reply arrives before deadline
        Handler-->>Bus: Reply with ID 42
        Bus-->>Caller: Complete request 42
    else Deadline expires
        Bus-->>Caller: Complete request 42 with timeout
        Handler-->>Bus: Late reply 42
        Note over Bus: Request 42 is already closed
    end
```

_Figure 3. A correlation ID links one caller to one result even when many requests are outstanding._

Multiplexing belongs to the transport adapter. Each frame carries the logical channel identity. On receipt, the adapter separates frames and routes each message according to its own channel contract.

```mermaid
flowchart LR
    Events["Event channel"] --> Send["Sending adapter"]
    Requests["Request channel"] --> Send
    Replies["Reply channel"] --> Send
    Send --> Wire["One connection<br/>Frames identify their channel"]
    Wire --> Receive["Receiving adapter"]
    Receive --> Subscribers["Local subscribers"]
    Receive --> Responder["Request handler"]
    Receive --> Pending["Pending request by correlation ID"]
```

_Figure 4. Event, request, and reply channels share one connection while retaining their delivery and exchange rules._

## Delivery guarantees

Start with in-process delivery and bounded buffering. Each channel declares its capacity, overflow behavior, and lifecycle before accepting traffic.

| Concern | Proposed first behavior |
| --- | --- |
| Ordering | Preserve admission order per channel. Model revisions identify committed changes. Ordering across channels is independent. |
| Backpressure | Reject new commands or requests when admission capacity is exhausted. A model subscriber that overruns its buffer needs a fresh snapshot before it applies more changes. |
| Subscription lifecycle | Disposal stops future deliveries and releases the subscriber’s resources. Isolate a subscriber failure from other subscribers. |
| Request lifecycle | Complete a request at most once. On disconnect, fail outstanding requests that depended on that connection. |
| Network admission | Validate message types and authorize the peer’s routes before forwarding to a local bus. |
| Recovery | Start with an in-memory bus and model snapshot recovery. Durable delivery and retransmission first need their own channel contracts. |

_Table 2. The first delivery guarantees and where they apply._

These guarantees let a slow view recover its projection without weakening the command or network paths.

## First implementation and review

Build point-to-point commands and path-based model pub/sub over the existing Wasm bridge first. Migrate draft events, then wire settings. Define the request/reply and multiplexing contracts now and exercise them when Desk adds its first request/reply or network consumer.

1. A committed Rust mutation reaches all three subscription scopes. A similarly named sibling receives no event.
2. A subscriber joining during an update receives a consistent snapshot followed by later changes.
3. A slow subscriber recovers from overflow, and disposal releases its resources.
4. A test consumer with no terminal dependency uses the same bus contract.
5. In the network slice, interleaved channels remain separate and replies arriving out of order complete the right requests.

The decision for review is the first implementation boundary. The proposed slice proves the model stream and channel abstraction before bringing in a network transport.

## Appendices

### Shared glossary

Use these terms consistently across the model, UI, and network code.

| Term | Meaning |
| --- | --- |
| Event Bus | An instance that routes typed messages according to declared channel contracts. |
| Channel | A named logical route with a declared message type and delivery contract. |
| Exchange | The interaction over one or more channels, such as publish/subscribe or request/reply. |
| Subscription path | The scope of a model event subscription, from a model type to one field. |
| Correlation ID | The identifier that ties a reply to its request. |
| Multiplexing | Carrying several logical channels over a shared connection. |
| Adapter | The component that translates and validates messages at a boundary. |

_Table 3. Vocabulary for the bus and its consumers._

### Colophon

Drafted on December 16, 2026 by Codex for human review. The current Wasm draft bridge is the existing reference point.
