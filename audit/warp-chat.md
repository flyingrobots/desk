# Admit Desk conversations through the WARP room

Use the promoted Echo group-chat kernel for the live room. Bind its worldline to the Desk project and let the host execute only work issued by committed room transitions. Keep the text pilot for draft edits. Retire JSONL as an input to ongoing conversations after a verified import.

This is the design recommendation for [Desk #26](https://github.com/flyingrobots/desk/issues/26), dated 2026-12-31. It changes no runtime behavior.

## Verified human post contract after #113

The live Desk recorder grants floor preparation or a direct decision only against the latest committed human submission in the recorder’s session. A reader can identify that submission across restart. Publishing a reply requires additional authority. This [C00 audit for #208](https://github.com/flyingrobots/desk/issues/208) uses [revision `50bbac1`](https://github.com/flyingrobots/desk/tree/50bbac16412acdc285641df3e12ecc740c2f6e2a), whose tree `602b149bb4013ccc25844d16fc077de198524918` matches integrated #113 at `355e65a073061f3301a8a357bbb17e8a21e1f42d`. The earlier #26 inventory below retains its original baseline.

| Evidence | Writer and reader at the audited revision |
| --- | --- |
| Submission and turn | Enter allocates a submission UUID and retains it for an unchanged retry. The recorder allocates a turn UUID or accepts the previous turn for a burst. It commits a `human:local` project activity containing normalized text, ordered mentions, target, projection and submission ID. Several submissions can share a turn. Read the human activity with its corresponding committed tick (`src/desk-app.ts:844`, `src/node-agents.ts:795`). |
| Project, worldline and observed cut | The project event names its project and previous commit. Append and replay check this chain. The projection hashes project name, state root and log path. Each `openAgents` creates a new room session. The human fact carries neither an independently addressable room worldline nor the composer’s observed draft cut. [#178](https://github.com/flyingrobots/desk/issues/178) owns session-to-room binding and [#179](https://github.com/flyingrobots/desk/issues/179) owns draft revision correlation (`src/node-project.ts:312,403`, `src/node-agents.ts:767`). |
| Floor release | `verifyHumanPost` checks the exact fact and returns `{submissionId, commitId}`. Under `desk.human-post.v1`, preparation and decision check that reference, the human actor, session, turn, committed posture and cancellation history. `authorizeFloor` commits the linked desk intent and rereads the latest matching preparation or decision before dispatch. A turn string alone confers no release. These are project activity receipts. The separate Rust `TicketedMutationReceiptV1` has no demonstrated role on this path (`src/room-ledger.ts:128,145`, `src/desk-app.ts:446`, `src/node-agents.ts:828`, `rust/chat-kernel/src/trusted_host.rs:40`). |
| Stop | The app checks its in-memory burst generation and floor epoch across async boundaries. A committed Stop can revoke the pending submission ID and prior human reference together. A failed Stop blocks release in the running recorder until reconciliation. Its pending evidence can be lost on process exit. The human receipt contains no durable cancellation epoch or provider attempt ID (`src/desk-app.ts:327,466,876`, `src/node-agents.ts:863`). |

Run these commands in order at the audited revision with its local build dependencies. The floor tests use Desk’s key-input path, a fixture draft engine, the real recorder and controlled providers.

```sh
npm run build:ui
node --test test/floor-modes.test.mjs
node --test test/room-ledger.test.mjs
```

The build passed and the suites passed 63/63 and 14/14 tests respectively. Commit IDs below identify this run. New runs allocate fresh IDs.

| Input or delivery | Observed disposition |
| --- | --- |
| `hello`, then both providers pass | One human post, no mentions. Both bids observed committed tick `2da1b677b65d0535716a6a4c6b5da1b1a9eeb004093b08a12efb604250507e43` before either returned a pass. A fresh process read the identical post with the chat log removed (`test/floor-modes.test.mjs:1663`). |
| `@codex hello` | One human post with text `hello` and mentions `['codex']`. The single controlled start received its turn after commit `2af16d172bda01495a3654905b3e584d98e85990922f9994af4e983783e7491b`. No bid ran (same test). |
| Refusal, delayed receipt and redelivery | A refused second post left the first post and newer draft intact, with zero provider calls or floor decisions. Stop during admission rejected stale preparation and direct decision. Releasing the old acknowledgement after Stop launched only the fresh direct turn. Identical human redelivery reused one post, a second submission ID shared the turn, and changed content under that ID failed (`test/floor-modes.test.mjs:1423,1723,1748,1801`). |

**Publication remains blocked.** A controlled recorder probe submitted `s208` twice on turn `t208`, verified its one human commit, committed a direct award, then committed Stop. The old award failed `verifyRoomRelease`. Delivering `recordRoom({kind: 'reply', id: 'local'}, 't208')` twice after Stop nevertheless committed two reply markers, `81a2954cc63fbe168bdce0a05fec8cd476e0c82897c80595fbf5eee1b05f7a1d` and `127af4235d2156975f9d3ff07420e0c792021508ce513de87243bfcfe10ba636`. These markers contain no answer text. A fresh recorder read the identical five ticks in order (`human, decision, cancel, reply, reply`), rejected reuse of the human receipt and launched the configured local provider zero times.

Thread readers must wait for [#187’s display authority](https://github.com/flyingrobots/desk/issues/187) and [#188’s attempt fence](https://github.com/flyingrobots/desk/issues/188) before treating a reply marker as permission to publish. The probe counted provider launches on project readback. Full transcript replay, fork, grant changes and zero releases across all effect types remain outside this proof. [#204 owns the offline reopen proof](https://github.com/flyingrobots/desk/issues/204).

## Evidence

I traced the post-title terminal path at `90bec05248741b97cfe6c19cbd80f028c6473054` with `git grep` and inspected the local prototype and kernel branches with `git show`. Paths below refer to that baseline unless qualified. The inventory groups stores by who can change a decision. It covers application state and host inputs, excluding title rendering, third-party internals and development fixtures. This is static evidence. I did not run providers, test hardware or measure tick latency.

| Store or decision | Current authority and evidence |
| --- | --- |
| Session, navigation and views | The host retains the Cosmos session and screen stack, focus, palette, editor layers, drawer state, notifications, stage animation, settings and output buffers in `src/desk-application.ts:110–120` and `src/desk-app.ts:85–122`. Parley history reads host records separately in `src/parley-history.ts:22–59`. |
| Input, draft and submission | Terminal edits and paste dispatch through the host in `src/desk-app.ts:1346–1348`. `src/open-draft-engine.ts:18–47` selects the Echo pilot or legacy core. Echo checks readback against its latest receipt in `experiments/echo-draft/src/lib.rs:123–134`. Text or attempt limits can select local state at lines 205–227. Submission at lines 101–104 goes to a separate prompt queue. |
| Room and floor | `src/desk-app.ts:173–202,357–359` owns timers, burst membership and pending turn IDs. `src/group-chat.ts:540–551,621–677,730–844` owns history, epochs, aborts, mentions, parallel bids, score selection and typing delay. Flash expiration releases the next turn in `src/desk-app.ts:931–959`. The current controller supersedes assumptions about F4 modes in older task descriptions. |
| History and context | `src/node-chat.ts:49–52,83,114,147,165,304` selects, reads, searches, appends, bounds and displays a host log. `src/node-agents.ts:379–381,436,589–643` uses it for prompts, search and merged bid windows. `src/desk-app.ts:697–718` can continue after recording fails. All-pass human turns reach JSONL via `src/node-agents.ts:705–707`. |
| Invocation and results | `src/desk-terminal.ts:70–85` opens agents without a capture observer. HTTP, subprocesses, model discovery and bidding run in `src/node-agents.ts:129,222,572,676`. Project activity records a digest at lines 337–341. Tool replies, passes and final replies append separately at lines 349–351, 497–499 and 517–519. A surviving digest cannot reconstruct missing conversation text. |
| Project and editor | `src/node-project.ts:96–118,130–198` queues changes, replays numbered tick directories, checks prior commits, evaluates files, commits through an Echo host, publishes artifacts and caches state. The host rotates sessions every 128 entries. `src/ui/project-editor.ts:94–119` sends edits and forks from editor state. The graph schema in `rust/project-warp/src/lib.rs:1` alone establishes no live room binding. |
| Profiles, capabilities and tools | Config, discovery and identity sync are separate in `src/node-agents.ts:712–747`. `src/kittens.ts:55–74` prepares identity files. Jim and mesh assets come from host paths in `src/node-jim.ts:34` and `src/node-bunny.ts:22–43`. The tool shelf and compilation workspace live on disk. The verification activity precedes the shelf link in `src/node-pure-tools.ts:473–483,529–540`. |
| Audio and Studio | `src/desk-app.ts:760–781` dispatches speech and interprets Studio actions. Native playback, setup, worker and temporary files live in `src/node-speech.ts:55–108` and `src/node-kokoro.ts:34–40,76`. Ambient telemetry and child lifetime live in `src/node-ambient.ts:60–109,302–332`. The external jam entry point starts another process in `scripts/desk-jam-mcp.mjs:28`. |

The local prototype `e956650` adds microphone capture, draft auto-send, key and reply sounds, and narration before the final reply (`src/desk-app.ts:1112,1363–1380,1788–1803`). Its scheduler uses immediate human and mention dispatch, a one-second bid deadline and a 400 ms bot delay (`src/group-chat.ts:4–12,790–846`). These decisions still live in TypeScript. Uncommitted interjection experiments are excluded.

## Proposed graph contract

Reuse the kernel promoted on `b1f5bee` under `rust/chat-kernel`. The baseline implementation under `experiments/group-chat-graph-model/rust-kernel/src/` defines room atoms in `cbor_atoms.rs:147–304`, relationships in `schema.rs:32–70`, rules in `rules.rs:47–63` and batch admission in `admission.rs:125,475`. The ticketed host in `trusted_host.rs:14,137–143` supplies a starting point for admission. Its in-memory journal requires a durable integration.

| Graph owner | Reuse and extensions |
| --- | --- |
| Project and room | Bind project ID to room worldline, genesis, policy revision and verified cut. Qualify every reference by that binding. Seed participants from admitted identity revisions. Keep the kernel's transcript, floor and participant edges. |
| Transcript | Keep immutable messages, author, sequence, origin, mentions, head, tail and next/previous edges. Add a turn ID, display and spoken content references, disposition and explicit causal parents. A reply points to its human turn and generating invocation. A handoff points to its originating message and target. A pass records an outcome without adding speech. |
| Kitten inbox | Each [Kitten strand](../docs/topics/workspace/kitten-turns.md) owns its inbox, lookback revision, cursor, ejected sources and outstanding reads. Delivery edges point to visible messages. Resolve each query at one admitted cut, enforce recipient access before traversal, order by sequence and stable ID, bound depth, bytes and results, then record selected IDs, omissions and prompt digest. Searches and the drawer read the same authorized projection. |
| Floor | Reuse the epoch, logical deadline, consecutive count, ordered mention requests, bid rounds, one slot per eligible participant, lease and invocation. Add explicit yield, presentation hold and interruption dispositions. Link every award to the request or sealed round that justified it. |
| Work and effects | Bind each invocation to a private participation slot, speaking lease or authorized continuation, with actor revision, context cut and attempt. Bind ordered stream chunks to that attempt. Link a speech or tool intent to admitted content and record host observations by attempt and sequence. Keep content retrievable under access policy. A hash alone cannot serve replay. |

## Admission and execution

1. Extend the Desk Echo adapter to submit a basis-bound draft reference and immutable text to the room. Validate project, worldline, actor, current basis, size and idempotency key. Commit `post_human_message` once before bidding, including the all-pass case. Clear the matching draft only after acceptance. A failed commit retains the draft and issues no work.
2. Feed elapsed time as admitted observations. Run `evaluate_debounce`, `record_bid`, `expire_bids` and `resolve_bids` through the kernel. A direct request bypasses bidding. Version the prototype timings explicitly because `policy.rs:50–57` defaults to slower waits. Specify timeout fallback, ties, bot ceiling and human priority in the rule package. A view stall cannot award the floor.
3. Release a private turn from a committed participation slot. Include a bid when eligible. Allow continuations under a separate bounded authorization. Require a valid floor lease for `begin_generation` and every public reply. Require a durable ticket and applied receipt before dispatch. Admit response chunks against the active epoch and sequence before exposing text or authorizing speech. Keep diagnostics and control frames separate. Commit `post_bot_reply`, transcript edges and handoff state together. Rebuild model context from that cut.
4. Admit stop, supersession and lease expiry even during playback. Revoke the old attempt before issuing cancellation effects. Reject late chunks and completions for publication. An interjection needs its own floor grant linked to the interrupted lease, observed pause and explicit resume or discard. Human input takes priority. Device completion establishes only the reported playback outcome.
5. Install versioned room rewrites and bounded read queries with declared footprints and participant grants. Require the standard WARP lawpack to validate graph references and the file boundary to retain immutable attachments under authorized revisions. Keep `std.files` evaluation separate from room admission. Bind receipts to prior and resulting roots. Persist the room journal and project reference with recoverable publication, refusing mismatched cuts. Rebuild projections without executing providers, tools or audio.

## Follow-up work and acceptance

Existing issue numbers refer to [Desk’s backlog](https://github.com/flyingrobots/desk/issues). The integration slices below are proposals.

- **Room binding.** After kernel promotion and this schema decision, install the kernel for real configured profiles. Remove the TypeScript winner path at cutover. Replay a mention, a tied bid, a timeout and a superseding human turn with identical awards in headless and terminal runs.
- **Submission.** Connect #108 to #113 with one stable submission ID. Cover blank input, duplicate Enter, stale drafts, failed persistence and all-pass rounds. #109 and #110 retire local draft escape paths.
- **[History and context](../docs/topics/workspace/conversation-history.md).** #114 requires #107 for recovery and the room schema for reads. Import a frozen JSONL prefix once under an explicit project binding. Preserve source offsets and dispositions, quarantine malformed entries and mark unknown causal links. Compare context, drawer and search after restart with the log absent. #22 can then extend authorized look-back.
- **Dispatch.** Join #115's committed floor to #116's witnessed requests. Cover bids, discovery, CLI, HTTP and tool follow-ups. Cancel during a race and verify zero stale publications. #21 and #23 supply typed directives and handoffs.
- **Streaming.** After dispatch binding, add chunk admission and connect #123's speech observations. Exercise cancellation mid-sentence, replay without audio and simultaneous interjections. Measure time to first admitted text and first playback observation before tuning batch sizes. Never batch across a cancellation boundary.
- **Cutover.** Require cold replay with matching roots and no duplicate effects after crashes between intent, dispatch, observation and publication. Hold uncertain attempts for reconciliation. Keep the old log read-only for recovery. Block rollout if either store can independently decide the next turn.
