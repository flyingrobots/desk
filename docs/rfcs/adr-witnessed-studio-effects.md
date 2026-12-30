---
title: "Accept witnessed Studio effects"
type: adr
status: accepted
visibility: private
date: 2026-12-18
decision_owner: James Ross
related: [0012-witnessed-studio-effects.md]
---

# Accept witnessed Studio effects

**James Ross ratified [RFC 0012](0012-witnessed-studio-effects.md) without amendment on December 18, 2026.** The reviewed RFC retains its original proposal text. This record establishes acceptance. Release and deployment decisions remain separate.

## Context

A completed reply can propose a Studio action. A committed conversation entry establishes what the model said. The host still has to validate the request, dispatch it and report what the player actually did. Either the host or the history projection can fail independently of the other.

## Decision

Accept [RFC 0012 · What played?](0012-witnessed-studio-effects.md), Editor’s Edition, bound to SHA-256 `34452609de320450ff7b32f6220bde40cac902fa0982208c515ff9bac0c398b4` of the exact RFC Markdown bytes. Authorize implementation of one bounded, one-shot track behind a local switch. Later operations must pass the same evidence tests before they can make equivalent claims.

1. Require a committed intent, serialized release, fresh authorization and a stable attempt identity for each new start. A stopped or withdrawn attempt cannot begin after the stop or withdrawal won release ordering.
2. Validate an entire batch before its first mutation. Hold one transport generation at a time. Reject an ambiguous replacement and keep emergency stop available independently of persistence.
3. Commit observations in subsequent ticks. Reconstruct status from authenticated evidence. A render, a process launch, observed output and a listener report have independent meanings.
4. Keep real-time work outside the tick. Replaying the project produces zero device effects. An unresolved release remains unresolved until further evidence arrives.
5. Use the same rules in chat, speech, UI, Jam and automation. Exclude simulated waveforms from live meters. Retain explicit missing telemetry and failure states.

## Decision gate

Require D18’s one-note case at a named build with a missing-player control, stale telemetry, duplicate delivery, recovery and stop races. Keep the native backend at its actual observation level. Record adoption separately from release evidence. If the release fence cannot survive restart, disable starts and retain stop plus inspection.

## Consequences

The operator may see “unknown” after a crash. That protects the operator from an unexpected encore. Storage and replay now include a small amount of bounded evidence for every attempt. Reverting the feature must preserve the evidence and leave unresolved actions inert.

## Revision policy

A change to the reviewed text requires a new digest and decision. Codex prepared this record on December 18, 2026.
