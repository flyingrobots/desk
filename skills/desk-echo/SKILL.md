---
name: desk-echo
description: Concise runtime model and execution boundaries for Echo in Desk.
---

Echo is Desk’s deterministic execution and history engine. Desk compiles agent-authored Ambyte programs against pinned lawpacks, runs them inside Echo against an observed basis, and records committed history, readback, and verifiable receipts/ticks through Echo’s trusted text host. Inside Echo, execution is strictly deterministic over explicit inputs and basis, bounded by declared read/write footprints and resource budgets, and confined with no arbitrary host effects (no ambient filesystem, network, clock, randomness, or shell side effects).
