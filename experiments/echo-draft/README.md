# Echo draft pilot

Interactive Desk runs [registered draft rewrites](src/draft/rules.rs) on Echo at revision `845b53191fa487233b6e99f51af0c02551cdb06b`. Only the non-interactive `desk status` check can select the in-memory draft engine with `DESK_ECHO_PILOT=0`.

The draft head has an edge to its content. Echo’s state root therefore covers the text, including a submitted prompt when the active draft stays unchanged. `cmd/desk/draft.replace/v1` and `cmd/desk/prompt.submit/v1` share that graph. The [readback check](src/draft/readback.rs) verifies the committed result before publication. Oversized edits leave the previous reading intact.

The pilot allows 256 committed ticks per session and a 256 KiB content atom. The host still rotates sessions near the limit. [Issue #109](https://github.com/flyingrobots/desk/issues/109) tracks continuous editing on one worldline. See [prompt receipts and limits](../../docs/topics/records/README.md#find-a-receipt).

## Project history

The [project journal](src/project.rs) keeps its original Echo text graph. Each 128-entry segment records complete events, with the previous commit ID in the next event. Changing the graph used to recompute these receipts would break old projects. Desk verifies the whole stored tick on replay. The [compatibility test](../../test/project.test.mjs) opens a two-event journal from `843dc07`, appends one event and checks that a modified original fails verification.

## Run the experiment

Use the Rust and wasm-bindgen versions from Desk’s normal build. Build the pilot, then launch it with the dropped-publication injection enabled.

```sh
npm run test:echo-pilot
DESK_ECHO_PILOT=1 DESK_ECHO_DROP_FIRST=1 npm start
```

_Listing 1. Build and test the Node/Wasm pilot, then deliberately skip its first draft publication._

Press `i` and type a short synthetic draft, then close and reopen the editor. The first successful edit commits through Echo. When the adapter skips that publication, it reads the current Echo value and sends the recovered reading to Desk. The recovery path calls read without submitting another edit.

## Inspect a stopped draft

The Node entry exports only `PilotDraft`. Its `openInspection(basis)` method creates a read-only view over the pilot’s current or pre-commit reading. Desk requests the last confirmed basis. No caller can inject text or select a destination through this port. Only `inspect(command)` and disposal are exposed on the returned handle. The [inspection rule](src/inspection/rule.rs) owns movement, including grapheme boundaries and the expected predecessor. The pilot tests compare a 43-key rendered trace to independent headless replay and exercise invalid commands at the Wasm boundary.

## Observed results

The original Node/Wasm run at Echo `139823a1` used Rust 1.97.1, wasm-bindgen 0.2.130, and Node 26.13.1. The built pilot’s native Wasm export list keeps 20 of the 42 original exports. The Node entry exposes only the Desk pilot class. The restricted Wasm removes the upstream trusted control, scheduler metadata, and standalone edit functions from the callable module.

In the original pilot run, four integration checks passed. The Desk/Bijou driver received revisions 0, 1, and 2 across an initial read, a recovered first edit, and a clear. Reopening retained the draft. A separate Wasm-port check round-tripped Unicode and rejected stale, foreign, and oversized edits. A deterministic input replay across fresh sessions reproduced the checked commit IDs.

The pilot Wasm measured 10,105,254 bytes. The normal Desk Wasm measured 24,901 bytes. The four-test Node process reported 139,640,832 bytes maximum resident set size. These measurements describe the test run and artifacts, separate from live editor performance.

## Limits of the evidence

The Rex keyboard check used ASCII input. The installed Bijou key parser returned an unknown key for an emoji in the driver. Unicode passed at the Wasm command boundary. The simulated loss exercises a skipped publication and immediate synchronous readback. It does not exercise a bounded asynchronous queue or the full observation protocol in [RFC 0004](../../docs/rfcs/0004-model-observation-and-projections.md). Historical readback, an unresolved host failure after commit, and edit-to-render benchmarking remain separate checks. The pilot’s Echo host keeps history in memory. The later [Desk experiment results](../ambyte-echo/README.md#draft-observation-and-historical-readback) add bounded asynchronous recovery in the test harness and record the historical text port gap.

The separate [RFC 0005 compatibility gate](../../docs/rfcs/0005-agent-execution-model.md#7-evidence-and-rollout) reached source preflight. At the pinned revisions, Ambyte’s checked-in provider declares digest `422514fd53eac6cbf0677c61e6239a3f447b04e9a8a17ef3032e12cfa30d1b98` and Echo’s checked-in provider declares `42ae7448f9c0f30ab84cbf3e1c2a18858ea4ee306d5ba17b2efe586affe7f514`. The documented public compiler witness requires a guarded Docker worker and pinned input inventory. The original preflight stopped before a build. A later [Gate 0 witness](../ambyte-echo/README.md) compiled and executed a pure operation using a different explicitly pinned pair.
