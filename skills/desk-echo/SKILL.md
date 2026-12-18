---
name: desk-echo
description: Concise runtime model and execution boundaries for Echo in Desk.
---

Echo is Desk’s deterministic execution and history engine. Currently, Echo draft editing is opt-in behind `DESK_ECHO_PILOT=1`, recording committed edits, readback, and verifiable receipts/ticks through Echo’s trusted text host; Desk’s planned SDK also compiles agent-authored Ambyte programs against pinned lawpacks to run inside Echo against an observed basis. Inside Echo, execution is strictly deterministic over explicit inputs and basis, bounded by declared read/write footprints and resource budgets, and confined with no arbitrary host effects (no ambient filesystem, network, clock, randomness, or shell side effects).
