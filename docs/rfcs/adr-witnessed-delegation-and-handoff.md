---
title: "Accept witnessed delegation and handoff for Desk"
type: adr
status: accepted
visibility: private
date: 2026-12-17
decision_owner: James Ross
related: [0008-witnessed-delegation-and-handoff.md]
---

# Accept witnessed delegation and handoff for Desk

**Accepted · December 17, 2026 · Architecture only**

Desk adopts [RFC 0008 · Witnessed Delegation and Handoff, Editor’s Edition](0008-witnessed-delegation-and-handoff.md). This decision establishes what Desk must be able to substantiate when one participant delegates work to another. Implementation and execution of the proposed trial require a separate owner decision.

The SHA-256 digest of the accepted RFC’s exact UTF-8 Markdown bytes is `b8257432e68a108eeb74a618149ccabbf37fbdb74e917e7a840400c3063f63fc`. This identifies the reviewed document. It conveys no execution authority.

## Context

A coordinator dispatched the Ambyte two-stage interface experiment by passing a temporary file path to a child thread. The coordinator later inspected the report and checked the four retained artifact checksums. Those checks support claims about the retained files. They cannot establish which instruction bytes reached the child before it started, which scope it accepted or which grants the host enforced.

The experiment also produced a useful inconclusive result. Desk must be able to record completed investigative work while leaving the technical proposition unresolved.

## Decision

1. **Retain before dispatch.** Preserve immutable instructions, attachment identities and required dispositions. Persist the intended participant and attempt identity before launch. Keep the storage locator replaceable.
2. **Bind the handoff to an attempt.** Preserve originating principal, parent delegation, proposing invocation and child identity. Require acknowledgment of the exact artifact and a distinct acceptance or decline. Retain the strength of the read evidence.
3. **Separate the authority roles.** Remit evaluates supplied authenticated evidence. An authorized issuer creates the executable grant. The receiving host enforces it at use. Require explicit subdelegation rights and atomic reservation of shared budgets.
4. **Preserve causal prerequisites.** The receiving host must have evidence of acceptance and current admission before execution. Record start separately. An observer may receive the corresponding evidence in any order.
5. **Preserve review history.** Derive each assessment from its evidence cut. Leave missing prerequisites unknown. Record demonstrated violations. Link a revised verdict to the review it supersedes.
6. **Reconcile uncertain outcomes.** Consult the owning host before retrying a launch or effect. A replay or projection rebuild must never initiate work. Interrupted or ambiguous effects remain visible until resolved.

## Alternatives considered

| Alternative | Reason for declining |
| --- | --- |
| Pass only a path or thread ID | A locator does not establish which bytes were delivered. |
| Embed the full prompt and rely on the child’s reply | Capturing a prompt improves attribution but cannot establish independent authorization. |
| Use one ordered status field | Late evidence can erase uncertainty, imply unobserved transitions or hide a violation. |
| Treat process completion as validation | A child can finish its task and correctly report an inconclusive result. |

## Consequences

Desk must retain scoped evidence and support reconciliation across process boundaries. Reviewers may see different evidence cuts. A view must disclose material uncertainty without revealing protected content or metadata.

RFC 0007 establishes today’s subprocess boundary. A path in a captured CLI prompt proves only that the path was supplied. Echo-backed lifecycle recording remains a target. This decision makes no claim about provider internals or deployed host enforcement.

## Next decision

A future request may propose an isolated replay of the delegation pattern with synthetic grants. Require the controls in RFC 0008 §7, including a lost launch response, reordered evidence, an admitted attempt that never starts and a grant issued too late. Return separate findings for delivery, authority, execution and validation.

No implementation, live delegation, production policy change, wire-format registration, retention duration or cross-host trust arrangement is authorized here. The original Ambyte handoff retains its historical evidence gaps.
