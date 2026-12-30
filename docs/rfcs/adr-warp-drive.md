---
title: "Accept WARP Drive for explicit file transfers"
type: adr
status: accepted
visibility: private
date: 2026-12-18
decision_owner: James Ross
related: [0015-warp-drive.md]
---

# Accept WARP Drive for explicit file transfers

**James Ross ratified [RFC 0015](0015-warp-drive.md) without amendment on December 18, 2026.** The reviewed RFC retains its original proposal text. This record establishes acceptance. Release and deployment decisions remain separate.

## Decision

Accept [RFC 0015 · WARP Drive](0015-warp-drive.md) for one explicit UTF-8 file at a time, starting with import to an absent project key and export to an absent local name. Admit user-selected bytes through the project file contract. Let the local host publish an approved, immutable revision and record an independently checked readback. Preserve the difference between a committed request, an adapter’s report of publication and evidence of current contents.

This decision binds to RFC SHA-256 `757754959bf35171cae79bf7c9f9043939ad14b359200df9c2becf5fcf663005` over the exact UTF-8 file, including its final newline. A revised proposal needs a fresh digest and review.

## Binding limits

1. Maintain RFC 0011’s project isolation. Require explicit host grants for preview, transfer and disclosure. Keep sandboxing and the existing read and write controls in force.
2. Keep file I/O outside deterministic evaluation. Bind import origin and attachment in one project commit. Record the export request before release and the observed outcome separately. Replay must issue zero host writes.
3. Restrict publication to trusted supported roots with stable handles, exact-byte verification, no-replace publication and explicit durability reporting. Refuse unsupported platforms. An uncertain result requires reconciliation and never licenses automatic retry.
4. Preserve A and C, their ancestry and B’s recorded digest from the opening example through cold restart with transfers disabled and without the original directory (retaining B’s contents is not required). Require the RFC’s limits, authority, conflict, disclosure and interruption checks at the candidate revision before enabling either command.
5. Defer replacement on disk, background synchronization, mounts, binary storage and replication. Project successor imports require the stale-head controls in the RFC. Each later extension must document its incremental authority and failure modes.

## Consequences

Users can take a project back to an ordinary editor without granting a model general filesystem access. They will choose new output names and occasionally reconcile interrupted transfers. The adapter must retain enough evidence to explain an unknown outcome. Existing project files continue to work when the adapter is disabled. Rollback stops new requests, reconciles released attempts under current grants and preserves committed history.

## Revision policy

Any wider filesystem authority needs an explicit later decision.

## Colophon

Codex prepared this decision record on December 18, 2026.
