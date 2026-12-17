---
title: "Decision note: Settings change delivery"
summary: "Resolve whether Desk publishes individual field events or one atomic change set for each settings mutation."
type: decision
status: draft
visibility: private
created: 2026-12-16
related: [0001-settings.md, 0002-event-bus.md, 0004-model-observation-and-projections.md]
---

# Decision note: Settings change delivery

**Recommendation.** Adopt RFC 0004’s atomic change set as the observation contract. Keep field-level subscriptions. They select which fields appear in a delivered change set. Once approved, revise RFC 0001 to match.

## Problem

[RFC 0001’s runtime flow](0001-settings.md#follow-a-setting-at-runtime) describes one event per changed field. [RFC 0004’s publication contract](0004-model-observation-and-projections.md#5-publish-one-committed-change-at-a-time) describes one change set per committed model mutation, filtered for each subscription. These behave the same for a single-field mutation. They diverge when Rust commits two fields together.

Suppose one command changes both theme and cursor visibility. A workspace subscriber must see the new values together. A theme-only subscriber needs only the theme. Separate deliveries can expose an intermediate combination, and a delivery gap can leave the workspace with half the change. A shared revision tells the workspace that two deliveries belong together only if it also knows when that revision is complete.

## Options and tradeoffs

| Option | Benefit | Cost |
| --- | --- | --- |
| Publish each field independently | Small messages and simple exact-field notifications. | An instance subscriber can observe partial state. Recovery must account for a partially applied mutation. |
| Send field messages with an explicit batch boundary | Allows a large change to travel as several messages while the projection still applies once. | Consumers must stage fragments, detect missing pieces, and discard incomplete batches. This adds buffering and protocol state. |
| Deliver one filtered change set per subscription | Preserves atomic updates with the same field, instance, and type subscription paths. | Every delivered set must fit the channel budget. Loss or oversize requires a fresh scoped snapshot. |
| Send a complete scoped snapshot after every mutation | Simplifies the consumer to replacing the displayed value. | Repeats unchanged data and costs more to build and transfer as scopes grow. |

_Table 1. Delivery choices for one committed mutation. They differ in where atomicity is enforced and what recovery costs._

Atomic change sets fit the current settings scope and the existing plan for bounded delivery. Fragmented batches are worth revisiting if a real model routinely exceeds its message budget.

## Recommended contract

Observation constructs a complete change set after Rust commits. It matches a subscriber’s selectors, takes their union, removes out-of-scope fields, and offers the result as one message. A subscription with no matching fields receives no update. All retained fields install together at the same revision. The generic bus carries the payload and reports delivery gaps, as proposed in [RFC 0002](0002-event-bus.md).

If the complete filtered message cannot be delivered, invalidate that subscription and reopen from a consistent snapshot. A healthy subscription can continue. This allows a field-only observer to remain current even when a wider subscription needs recovery.

The acceptance case is one mutation that changes two fields. The instance subscriber receives one update with both fields, the field subscriber receives one update with its selected field, and neither renderer observes an intermediate combination or receives a sibling value outside its scope.

## Decision requested

Use RFC 0004 as the normative observation contract and align RFC 0001’s runtime description and diagrams to it. Keep per-field lookups and subscriptions as consumer conveniences over that contract.

## Appendices

### Colophon

Drafted on December 16, 2026 by Codex (GPT-6) for human review. The options compare the written RFC contracts. The acceptance case is proposed and has not been run.
