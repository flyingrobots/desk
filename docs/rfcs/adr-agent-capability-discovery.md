---
title: "Accept a shared operation catalog and actionable refusals"
type: adr
status: accepted
visibility: private
date: 2026-12-18
decision_owner: James Ross
related: [0014-agent-capability-discovery.md]
---

# Accept a shared operation catalog and actionable refusals

**James Ross ratified [RFC 0014](0014-agent-capability-discovery.md) without amendment on December 18, 2026.** The reviewed RFC retains its original proposal text. This record establishes acceptance. Release and deployment decisions remain separate.

## Context

Desk can ask for Ambyte source and then reject a conforming response because its active adapter requires an expression. A file read, a source commit and a successful compilation also have different consequences. The person at F6 and the agent need a consistent way to tell what they can request and what already happened.

## Decision

Accept [RFC 0014 · What can this agent do here?](0014-agent-capability-discovery.md), Editor’s Edition, with SHA-256 `47503dbde4a3774ad77f539e6b6b632fac526a42baafdd025f3f4a0f9ca7f506` over its exact UTF-8 Markdown bytes. The digest identifies the reviewed document. The host independently decides every invocation.

1. Resolve a bounded, caller-scoped operation catalog once per turn. Use it for ordinary chat, guided tools and F6. Discovery alone must cause zero new project ticks, content reads or player calls.
2. Generate examples from the active input contract. Separate built-in file access from file authoring, and standalone bundles from live host requests. Recheck all bindings, budgets and grants at dispatch.
3. Preserve literal paths and tagged identities. Report a missing revision separately from an absent path only within the caller’s visible scope. Keep hidden targets private. Preserve coverage on every bounded answer.
4. Record each successful phase even if a later phase fails. Return a safe next action scoped to the last observed state. Never retry an uncertain effect automatically.

## Delivery gates

Begin with the failing baseline, a comparison-only resolver and adapter tests. Switch the three consumers together after Table 4 of the RFC passes. Require evidence of zero example/parser discrepancies, zero disclosures across denied lookups and zero effects from discovery. Leave an unverified route unavailable. If resolution fails in production, preserve ordinary chat and existing receipts.

## Consequences

Desk owns the resolver, views and dispatch checks. The file runner owns lookup errors. Compiler and host adapters preserve diagnostic and outcome evidence. Unsupported recipes disappear, and explicit source reads can require another step. A user can still ask to save text when execution is unavailable.

A larger prompt would preserve the current mismatches. Trying an operation to discover whether it exists could spend a budget or change a project. Keep the current execution boundary. This decision grants no live Taskalisk observer, graph traversal, directory enumeration, binary pipelines, Studio execution or additional host privileges. Separate review remains necessary for any expansion of authority.

## Appendices

### Reproduction path note

RFC 0014’s reproduction appendix writes `node probe-capabilities.mjs /path/to/trusted/desk` without a directory prefix; the reviewed RFC bytes remain unmodified to preserve its bound SHA-256 above. In this repository the script lives at `evidence/probe-capabilities.mjs`: run `node evidence/probe-capabilities.mjs /path/to/trusted/desk` from the repository root, or run `node probe-capabilities.mjs /path/to/trusted/desk` with `evidence/` as the working directory. See [Desk and Studio observations](../../evidence/README.md) for the full reproduction steps.

### Colophon

Codex prepared this decision record on December 18, 2026.
