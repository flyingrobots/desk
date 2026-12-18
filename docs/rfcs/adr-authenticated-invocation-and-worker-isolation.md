---
title: "Accept authenticated invocation and worker isolation for Desk"
type: adr
status: accepted
visibility: private
date: 2026-12-17
decision_owner: James Ross
related: [0010-authenticated-invocation-and-worker-isolation.md]
---

# Accept authenticated invocation and worker isolation for Desk

**Accepted by James Ross · December 17, 2026 · Architecture only**

Desk adopts [RFC 0010 · Authenticated Invocation and Worker
Isolation](0010-authenticated-invocation-and-worker-isolation.md). This decision establishes the design boundary. James Ross separately
authorized the bounded experiment on December 17, 2026, with the RFC's
controls and weaker verdicts when guarantees cannot be established.

## Context

RFC 0009 established bounded native Echo recovery and reported differential
observer conformance. Independent review reproduced the observer against
archived recovered records with fresh fixture tags, including the deliberate
acknowledgment divergence. Independent native cold-restart reproduction
remains pending. Gates 2 and 4 remain deferred.

## Decision

1. Use a host-issued invocation bound to a dedicated isolated worker channel.
   Explicitly trust the launch host for its OS observations.
2. Bind delivery acknowledgment to a fresh acknowledgment challenge and
   required member commitments. Release a separate fresh work challenge
   only after acceptance and current authority enforcement.
3. Supply the offline observer with an independent expected invocation and
   trusted verifier key. A correctly signed historical bundle for another
   invocation cannot answer the requested question.
4. Require measured key custody under the bounded Linux VM profile.
   Preserve rejected unauthenticated evidence separately from conflicting
   authenticated judgments. Use the local-fixture fallback verdict if
   independent key custody cannot be demonstrated.
5. Keep Echo storage, attributed acknowledgment, Remit evaluation, issuer
   grant, host enforcement, worker execution and independent validation
   distinct. Preserve the separate ContractReceipt unavailability and the
   unchanged SQLite reference.

## Alternatives and consequences

Capture alone remains useful for diagnosis. It does not bind verified
delivery to the intended attempt. A single acknowledgment challenge
leaves a deterministic answer susceptible to computation before work
release. Shared-process authentication reproduces the earlier fixture
boundary and cannot establish separately provisioned key custody.

The selected profile adds role provisioning, verification and independent
reproduction effort. The experiment establishes only the claims supported
by its pinned host, isolation measurements and evidence. A subsequent
owner decision reviews those boundaries before any production integration,
LLM invocation, live delegation or real external effect.

## Ratification record

The SHA-256 digest of the exact accepted RFC bytes is `499304f065145bb89b82492f186e4f0c4974fe249c86fa56929c7a12cb5193d9`.
The digest identifies the ratified text and conveys no authorization.
