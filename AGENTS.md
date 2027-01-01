# Desk engineering rules

## EVERYTHING must be a graph rewrite

From the action that leaves the title screen onward, WARP owns every application decision and state transition. This includes the UI, drafts, time, permissions, chat, Kittens, model calls, tools, files, settings, devices, audio and cancellation. It also covers the retained session while the title is visible. Apply this rule to prototypes, shortcuts, tests of production paths and failure handling.

1. Identify the owning graph, actor, rule version, observed basis, bounded reads, guards and atomic writes. Reuse the existing room, project and session models. Give each fact one authoritative writer.
2. Admit outside commands and observations through typed rewrites. Record the values, ordering, units and provenance needed to reproduce decisions. Include clock samples, random choices, device permissions, process results and errors. Keep credentials and raw microphone buffers out of history.
3. Commit an effect intent before ordinary I/O. Require verified readback, a durable attempt, current authority and a revocation check before release. Admit results through subsequent rewrites. Logging a direct host action afterwards violates this rule.
4. Derive views and disposable caches from verified cuts. Pure math, rendering and device work can run outside Echo under the graph’s decisions. A callback, animation frame, host timer or local flag must never decide application behavior. If the graph route fails, report it unavailable. Never fall back to a second writer.
5. Restore graph permissions at the selected tick, including on a fork. Inspect and reproduce with live effects disabled. Keep real releases and current disclosure checks separate from rewound state. Reconcile uncertainty before retrying. Never inherit live handles or dispatch rights from history.
6. Keep emergency stop available if storage fails. It may only halt work or release resources. Block new starts and reconcile the evidence gap through WARP.

For a new system or changed boundary, use the [Echo System Design Pack](docs/topics/development/echo-system-design-pack.md). Follow the [external effects contract](docs/topics/workspace/external-effects.md) and [Ambyte lawpack plan](docs/topics/sdk-and-lawpacks/warp-lawpacks.md). Extend the [runtime designs](docs/topics/workspace/warp-runtime.md) where they already own the behavior.

Before calling a migration complete, exercise the real entry point. Demonstrate a committed cause before each effect, rejection without release, cancellation racing completion, crash recovery and rewind across a grant change. Compare the same trace headless and rendered. Assert zero live calls during offline replay and fork. Identify and retire the former host writer. Report remaining host authority explicitly.
