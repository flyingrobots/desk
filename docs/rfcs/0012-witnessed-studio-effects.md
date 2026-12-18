---
title: "RFC 0012 · What played?"
summary: "Record a request in Echo, release one bounded host attempt and retain the strongest observation the player can defend."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-18
related: [0013-studio-numerical-contract.md, 0014-agent-capability-discovery.md, adr-witnessed-studio-effects.md]
---

# RFC 0012 · What played?

**Editor’s Edition · Proposed for review**

A Kitten saves one note. It asks Desk to play it twice. The second time the player is missing. Close Desk, disconnect the speakers and reopen the project. The user should be able to select each attempt, see the same score on both, inspect what happened to each and hear nothing during recovery.

Start with that demonstration. If the second attempt causes the agent to rewrite the score, Desk has failed to tell it where the problem is.

## Decision

Give Desk one typed path from an authenticated request to a local action. Echo records the validated intent and later admits evidence of the outcome. A host dispatcher handles the external work between commits. Every point at which the operator, another Kitten or an automation can see a status must use the same evidence rules. Keep motion, metering and device timing outside the deterministic tick.

The first live operation is a single, bounded, one-shot track. Route existing ambient and Jam commands through equivalent controls before advertising them as witnessed. Keep drawer visibility and decorative animation local. Preserve an immediate user stop even when the history store is unavailable. Reconcile the resulting evidence when possible. Failure to persist must block new starts and must never prevent a local stop.

## The defect

The [documented reply protocol](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/topics/sdk-and-lawpacks/README.md#L20-L22) asks the host to act outside the compiler. [Desk sets its playing flag before calling an optional player](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/desk-app.ts#L518-L575). [An unavailable synth can return without a callback](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-ambient.ts#L173-L201). [The drawer can animate without samples](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/ui/synth-studio-drawer.ts#L82-L141).

The accompanying [probes](../../evidence/README.md) show an invalid replacement losing its play while retaining its stop, raw controls surviving speech cleanup, Jam reporting a missing player as running, and a superseded process supplying telemetry. They establish reachable failure modes. No playback trace binds any one of them to the screenshot session.

## One request

1. **Parse once.** Only a completed successful turn from the authenticated producer can propose actions. Reject partial, failed, cancelled, conflicting or duplicate terminal frames. Never interpret quoted examples, tool results, captions, prior messages or replay as controls. Route structured directives from [Desk #21](https://github.com/flyingrobots/desk/issues/21) and manual actions through the same validator. Until migration ends, accept only the documented standalone fence on an eligible reply. Quarantine malformed control material from speech, report a bounded diagnostic and keep an inspectable local original under the user’s policy.
2. **Validate the whole proposal.** Use [RFC 0013](0013-studio-numerical-contract.md) at every entrance. Check version, units, target, required capabilities, budget, all members, order, conflicts and grants before any mutation. For v1 allow at most one transport operation and bounded display edits. Reject a play plus stop in either order. A replacement is one explicit operation with a target generation. A bad batch dispatches nothing. Preflight the new renderer and player before interrupting an existing performance. Where possible, prepare the exact render first. A later failure may leave partial external effects. Report each observed step.
3. **Record.** Bind project, caller, immutable score revision, plan digest, policy/profile identity, grant reference, selected output, request kind and expected basis. Allocate a host ID and deduplicate on project, authenticated completed turn or UI event, directive ordinal and operation version. Commit the association with the full payload digest. The same key and digest return existing state. A changed payload under that key is a conflict. Two deliberate plays use distinct event identities. For an inline score, retain the validated bytes with the intent or require a saved revision first. A timeline entry containing the words “play it” cannot substitute for this record.
4. **Release once.** Read back the committed request. A single serialized owner must durably reserve the attempt and fence the current transport generation. Revalidate revocation, destination, stop requests, profile and actor scope at release. Serialize release against cancellation and grant withdrawal. Persist the release marker before the first possible launch. A race won by cancellation produces zero launches. A race won by launch can only promise an attempted stop until the player acknowledges it. Lost or ambiguous ownership disables release.
5. **Observe.** Receive adapter evidence bound to the request, attempt, plan digest and generation over a host-controlled channel. Bind rendered byte digest, frame count, sample rate, channel layout and nonzero count when available. Verify the exact bytes passed to the player. An unrelated callback, a model’s assertion or the fact that an artifact exists cannot promote a playback claim.
6. **Admit and project.** Append an authenticated observation in a new project tick. Use the original request link and the current project basis. If another edit advanced the basis, retry only the recorded observation admission after checking its identity. Never rerun the effect to fix persistence. Link the intent and outcome commits in the history projection. A suppressed, delayed or lost projection must leave the authoritative records readable.

### What the user sees

| Evidence | Permitted wording | What it establishes |
| --- | --- | --- |
| Saved revision | Saved | The named bytes can be read back |
| Recorded intent | Requested | An admitted request exists |
| Finite render, digest and count | Rendered · 22,050 frames | This buffer exists. Label zero-signal output separately |
| Child launch confirmed | Player launched | The operating system reported launch |
| First buffer accepted | Output accepted | A particular backend accepted specific frames |
| Backend reports output progress | Playing · reported by backend | Fresh progress for this attempt and output only |
| Normal process exit | Player exited · 0 | The process ended successfully at its own boundary |
| Failure or loss | Failed at stage, or outcome unknown | Display the last established fact and safe next action |
| Listener response | James reported hearing it | A separate attributed report |

*Table 1. These are observations with different sources. A backend can skip levels. A zero exit cannot imply progress or human hearing.*

The current [native path](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/rust/src/bin/desk-synth.rs#L71-L95) can supply rendered samples and process events. Keep `afplay` at that level unless a stronger source exists. Show an explicitly labeled render preview independent of the live meter. With no fresh telemetry show “No output data.” Use frame progress for playback position. Pause freezes it. Without a valid transport position keep the bar, beat and chord unknown. Give the transport key one explicit current target. A stale process can add historical evidence to its own attempt only.

## Record contract

Version three distinct record types independently. Initial names below are illustrative. Retain canonical bytes privately and project a redacted status through a versioned Parley-vous schema. Keep public records free of track text, raw samples, absolute paths and capability tokens. Visibility is checked for each recipient.

| Record | Minimum binding |
| --- | --- |
| `EffectRequest` | Project, actor, event key, request ID, operation, payload digest, artifact ref, target, basis, policy, grant ref and budget |
| `EffectAttempt` | Request ID and digest, attempt ID, owner epoch, generation, adapter build, release state, target and cancellation fence |
| `EffectObservation` | Attempt and request identity, producer, sequence, stage, measurements with units, status or bounded reason, proof reference and observer scope |

*Table 2. Store the new Echo commit ID in the surrounding receipt. A payload cannot contain its own future commit digest.*

Use closed schemas, bounded integer sizes and canonical encodings. Demonstrate a bounded path before shipping. Proposed pilot limits are one release per request, 32 retained milestones per attempt, 4 KiB per observation and 512 bytes of diagnostic text. Reserve capacity for failure and terminal observations before launch. Coalesce high-frequency meter data in the UI. Never silently discard a contradictory result to fit a limit. If terminal evidence cannot be saved, keep the attempt unresolved and suspend new launches. [RFC 0014](0014-agent-capability-discovery.md) exposes the effective limits.

## Crashes, retries and disagreement

| Last durable point | Restart behavior |
| --- | --- |
| Intent absent | No dispatch. Historical chat remains ordinary text |
| Intent recorded, no release | Show pending or cancelled. Require fresh user action before making sound |
| Attempt released, outcome missing | Mark unknown. Query the same adapter identity only under fresh authority. Never auto-replay |
| Observation stored in the local journal only | Verify and admit the same observation once without invoking the player |
| Outcome committed, projection missing | Rebuild the projection by immutable identity with all device adapters disabled |

*Table 3. The proposal promises at most one authorized dispatch per request under a durable single owner. A nontransactional audio device cannot promise exactly-once sound.*

Deduplicate on attempt, producer and sequence. Two payloads for one observation identity form a conflict. Preserve both privately, quarantine a conflicting success and require independent reconciliation. Late observations may refine an unknown outcome through a new linked record. Preserve the prior uncertainty in history. A crash after an irreversible effect can leave an irreducible unknown. An encore is a new decision. Ordinary playback refuses if the required durable reservation, bounds or release fence cannot be demonstrated.

## Red to green

- D01–D02 inventory the paths. D03–D04 remove partial dispatch and silent fallback. D12 checks the separate Jam startup path.
- D05–D08 prove one parser, pinned input, one committed request and one fenced release. Race cancellation, approval withdrawal, a superseding track and two dispatchers against every release boundary.
- D09–D11 verify child error, broken stdin, timeout, normal and abnormal exit, stale telemetry, projection loss, contradictory evidence, missing binary and local emergency stop. The drawer, history, speech and agent-visible state must agree about the strongest fact.
- D18 uses a known, nonzero, single-note render. Retain the same revision on a second run with the player removed. Check both histories after cold recovery, instrument adapter calls and require zero replay launches. A fake can establish protocol order. Require a separate supported-machine trace for any claim of real backend progress.
- Keep live automation off until a candidate build passes these cases with named dependencies, counts and independently readable traces. Rollback disables new releases, preserves local stop and leaves old requests inspectable. Migrate existing uncorrelated entries as legacy claims.

## Alternatives and consequences

Putting device work in the tick would make recovery capable of playing the track again. Treating every nonempty waveform as success makes a render indistinguishable from output. Retaining separate intent and outcome records costs storage and introduces visible pending states. It also lets a person reopen a project and find the exact step that needs attention.

## Colophon

Codex drafted this design on December 18, 2026. It extends the [native host experiment](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/rfcs/0010-authenticated-invocation-and-worker-isolation.md) with a proposed consumer. No sign-off or live playback test is asserted.
