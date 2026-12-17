---
title: "Desk native host and authenticated invocation boundary"
summary: "Assess the smallest experiment that separates a deterministic worker, launch host, and acknowledgment verifier."
type: explanation
visibility: private
created: 2026-12-17
related:
  - 0007-context-assembly-and-cognitive-continuity.md
  - 0008-witnessed-delegation-and-handoff.md
---

# Desk native host and authenticated invocation boundary

December 17, 2026 · Design assessment for RFC 0010 · No implementation authorized

The next experiment should establish whether an independent observer can
verify that a response came through a host-bound channel for one isolated
subprocess and that its acknowledgment covers the exact handoff and required
attachments. Use a deterministic worker and synthetic grants. Preserve Echo
and the SQLite reference from RFC 0009. The change under test is the
invocation and verifier boundary.

James accepted RFC 0009 Gates 0–1 and Gate 3 as reported within the bounded
native experimental scope, pending independent reproduction. The Gate 3
observer matched all 720 reference arrival orders and intentionally left an
acknowledgment without authenticated details unknown. The Gate 3 bundle
contains the unchanged Gates 0–1 bundle. Gates 2 and 4 remain deferred.
Further RFC 0009 experimental work is closed pending independent reproduction.

## Existing contracts

| Owner | Existing boundary | What RFC 0010 still needs to demonstrate |
| --- | --- | --- |
| Desk | RFC 0007 and the injected capture port associate an invocation ID with prompt bytes, output chunks and process exit. The current agent adapter starts a CLI with inherited environment and a distinct pipe set. | A durable pre-launch attempt, a channel tied to the launched worker, bounded isolation and separately verified acknowledgment. A PID or conversation ID alone cannot carry these claims. |
| Echo | Public native APIs recover exact witnessed envelopes, typed outcomes and causal receipt history after restart. The tested storage marker establishes an Echo transition at its receipt. | A Desk-facing native adapter and evidence records that distinguish the operation the marker stores from the provenance of the enclosed claim. |
| Remit | The pinned evaluator reconstructs a decision from evidence and trust inputs and can verify decision receipts. | Synthetic issuer and receiving-host enforcement remain separate. A Remit decision does not issue a grant or authenticate a subprocess. |
| Ambyte | Admission binds reviewed executable evidence to a request. The receiving host owns current authority. | The deterministic worker uses no general-purpose Ambyte execution bridge. Carry the same separation into any later governed operation. |

_Table 1. Reused contracts and experimental gaps._

Inspection pins are Desk `ead42eb` at [invocation capture](../../src/invocation-capture.ts)
and [subprocess launch](../../src/node-agents.ts), Echo
`d35b68a24e35fa89bec46b2b88e59d343d1e457e` at
`crates/warp-core/src/trusted_runtime_host.rs:1461,7113,7126`, Remit
`f9c4e17388470bf4ed795ae57301053ab8e689e9` at `src/lib.rs:10,329`,
and Ambyte's admission topic. The [native recovery fixture](../../experiments/echo-handoff-restart/README.md)
and [observer fixture](../../experiments/echo-handoff-differential/README.md)
document the observed scope.

## Roles and evidence flow

1. **Native host registers an attempt.** Before spawn, retain the immutable
   handoff and intended participant, exact required member identities,
   delegation and parent invocation, fresh host-issued invocation ID,
   approved executable digest, policy basis and resource ceilings. The
   registration records intent. Keep the host's process handle and bounded
   channel association as runtime evidence. A spawn failure or unknown
   launch remains distinct from accepted work.
2. **Issuer and host check the synthetic grant.** Reuse the closed Remit
   fixture where its question applies. Record its decision apart from a
   synthetic grant issued by the fixture authority. At admission and before
   work release, enforce the exact attempt, operation, basis and reserved
   budget. The worker has no ambient authority, issuer key or direct effect
   channel.
3. **Worker receives bytes over a private inherited channel.** Launch a
   pinned deterministic executable directly with a fixed argv, explicit
   minimal environment, private working directory, no inherited unrelated
   descriptors, and bounded input, output, time and resources. Choose one
   platform isolation profile and test its network and filesystem denials.
   A working directory and a fresh process do not provide confinement.
   Pair each invocation with its own inherited channel and fresh challenge.
   Deliver instructions and attachment bytes, withholding the expected
   digest and test oracle from the worker. The worker returns an explicit
   acknowledgment with digests derived from bytes read. Treat it as a
   worker report until verified.
4. **A separately provisioned verifier checks and attests.** Give the
   verifier the retained bytes, expected commitments, the attributable
   launch and channel transcript, and the returned frame. Check complete
   framing, channel association, executable, invocation, challenge, each
   member's digest and disposition, and exact scope. The host is trusted
   for OS launch and channel observations. Preserve its records and state
   whether the verifier obtains channel evidence from a trusted broker or
   from the launch host. A verifier cannot independently reconstruct a
   private pipe interaction from its occupant's claim.
5. **Observer verifies independently.** Use a verifier public key pinned
   outside Echo and the worker's records. A separate verifier process
   signs the exact judgment with a signing key inaccessible to the
   worker, launch host and observer under the measured isolation profile.
   Verify the signature and expected type, attempt, participant, challenge,
   executable, verifier identity, handoff and required members before
   treating acknowledgment as established. Keep the trust decision distinct
   from the artifact's integrity. Sign only a bounded experimental record
   with an existing reviewed signature library. No shared encoding or
   digest domain is registered by this design.
6. **Host releases deterministic work and records the outcome.** Require
   explicit acceptance and a current synthetic grant. For the initial work,
   choose one pure operation such as counting bytes in the attachment.
   Capture start, returned bytes, exit and any interruption separately.
   Validate against an independently computed expected result. Receipt
   recovery and transcript replay never initiate work.

A signed verifier judgment supports exact byte delivery and an attributed
worker response within the tested host trust model. The proof does not cover
comprehension, provider internals or protection from a malicious OS or launch
host. If process separation cannot exclude key access on the chosen platform,
report weaker local fixture authentication and leave independent key custody
open.

## Candidate controls

| Case | Independent expected observation |
| --- | --- |
| Successful worker | Exact retained and worker-computed member digests match. The verifier gives an attributable judgment. The observer validates the deterministic result independently after acceptance and current admission. |
| Wrong channel, replay or changed bytes | Substitute a worker response, reuse a signed acknowledgment under another invocation, change a member or remove the required attachment, or present an untrusted key. Reject or keep the dependent acknowledgment unresolved. A matching actor label and exact original artifact digest alone are insufficient. |
| Loss or revocation | Interrupt the worker before a complete frame, revoke the grant after acknowledgment, and lose the launch response. Preserve each evidenced event and explicit gaps. No start follows incomplete prerequisites and no second launch follows replay. |
| Exit without valid result | A zero exit or a committed Echo marker cannot promote the worker's claimed result to validated. Preserve execution and evidence separately. |
| Cold observation | Recover original material and typed runtime disposition from Echo, then verify the separately signed acknowledgment with the pinned public key. Keep missing ContractReceipt evidence visible. Verify replay commits no new launch, grant or effect. |
| Control isolation | Check that the worker cannot read unrelated paths, use the network, reach the verifier key or inherit a different invocation's channel. Retain platform controls and actual denials. |

_Table 2. Proposed experiment controls. They have not been run._

## Review decision

Approve or amend the host's launch-observation trust, the verifier's
independent key custody and the worker isolation profile before implementing
the slice. The smallest slice has one native Rust composition root, one
deterministic worker subprocess, one separately provisioned verifier and an
offline observer. Use the demonstrated Echo retain/recover route and keep
SQLite as an independent reference. No LLM, live grant, production
integration, external effect or broader storage dependency is authorized
by this assessment.

## Colophon

Codex prepared this design assessment for owner review.
