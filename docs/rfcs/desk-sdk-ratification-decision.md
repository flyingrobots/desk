---
title: "Decision note: Desk SDK ratification"
summary: "Ratify RFC 0006 and record the experimental scope for the Desk SDK and Ambyte pipeline composition."
type: decision
status: accepted
visibility: private
created: 2026-12-16
related: [0006-desk-sdk-and-lawpack-architecture.md]
---

# Decision note: Desk SDK ratification

James Ross approved the [Desk SDK and Lawpack Architecture RFC](0006-desk-sdk-and-lawpack-architecture.md) with two amendments. RFC 0006 retains its RFC classification and establishes compositional closure as a long-term requirement.

| Decision | Ruling |
| --- | --- |
| Application-owned lawpacks, importable pure modules and shared executable catalog | Approved |
| Preserve the compiler’s `ImportedIntent` refusal | Approved |
| Companion Ambyte typed pipeline language proposal | Approved |
| Gates 0–2 | Authorized |
| Gates 3–4 implementation | Pending the companion Ambyte proposal |
| Nested composition | Required as a long-term design objective. The first experiment uses leaf operations. |
| Effectful and streaming pipelines | Deferred |

_Table 1. Ratification scope for RFC 0006._

Gate 0 is the first practical gate. Establish a supported, reproducible Ambyte/Echo producer-consumer pairing and verify pure execution of the resulting artifact. The differing provider digests establish artifact difference. Compatibility requires an execution witness.

The companion proposal must carry this principle.

**Composition must be closed under the same contractual obligations as its constituents.**

## Colophon

Codex (GPT-6) recorded James Ross’s ratification on December 16, 2026.
