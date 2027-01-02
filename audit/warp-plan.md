# WARP authority after the title screen

Desk needs one authoritative path from entering the workspace to leaving it. A committed participation slot authorizes private preparation. An award controls public release. A direct invitation requires its own award before generation. A cached winner cannot authorize any of these actions.

This is a **local migration proposal**, dated 2026-12-31. The baseline is local main `90bec05`. The prototype at `e956650` is seven commits ahead and contains extra input and audio paths. The paused interjection edits are excluded. No behavior changes with this plan.

See the [WARP runtime design](../docs/topics/workspace/warp-runtime.md) for the nine host systems, their state diagrams and cutover checks. See the [boundary contract](../docs/topics/workspace/external-effects.md) for evidence and rewind and the [lawpack plan](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md) for proposed authoring surfaces.

**Accepted for Chat · 2026-12-31.** [Backstage and independent Kitten turns](../docs/topics/workspace/kitten-turns.md) are required for the workspace. Rows 3, 4 and 6 cover the drawer, private strands and one public speaker. Rows 19–21 must restore a consistent cut across the room and strands, including deliveries in transit. Follow the [implementation checklist](warp-tasks.md#braid-01) for scope and evidence. The terminal implementation is pending.

## Authority at the December 31 baseline

For subsequent changes see the [design and issue map](design-issues.md), including the promoted kernel and prepared replies.

Read the [chat design](warp-chat.md), [host inventory](warp-host.md) and [playback traces](warp-playback.md) for evidence. The table classifies authority over the user-visible operation. A Rust crate, a separate experiment or a later activity receipt alone cannot establish that authority. References use baseline lines unless marked prototype.

| System | Current authority and evidence | Existing Desk work |
| --- | --- | --- |
| Enter, suspend, resume, leave, retained session | Host stack and callbacks, `src/desk-application.ts:119–166,349–399` | #71 inventories it |
| Keyboard, mouse, paste, focus, drawers, palette, view stack, resize, help, notifications | Host input and model, `src/desk-app.ts` update and view, `src/ui/view-focus.ts` | #100 covers one key conflict |
| Draft, review, send | Partial. Default Echo draft edits have receipts. Fallback, submit and legacy engine paths escape them. `src/open-draft-engine.ts:19–49`, `experiments/echo-draft/src/lib.rs:101–104,205–227` | #108–110 |
| Time, idle send, cancellation, speaker deadlines | Host scheduler and UI frame time, `src/desk-app.ts:923–958`, prototype lines 972–1001 and 1173 | #41, #42, #115 |
| Voices, profiles, settings, model discovery, setup | Partial. Kitten files enter project history. Host config and settings still direct behavior. `src/kittens.ts:55–85`, `src/desk-app.ts:510–546` | #119–122 |
| Human turn, transcript, search, look-back, context, handoff | [Transcript and context modeled in the experimental WARP room](../docs/topics/workspace/conversation-history.md). Live integration pending. Separate JSONL records, in-memory bursts and project activity hashes, `src/node-chat.ts:83–158`, `src/node-agents.ts` | #21–24, #26, #113–114 |
| Bids, mentions, lease, award, interruption | TypeScript room at `src/desk-app.ts:357,718`. The experiment has real Echo rules but no shipping binding | #26, #115, #141 |
| Provider and tool dispatch, output, errors, streaming | Host CLI and HTTP callbacks, `src/desk-app.ts:273,395`, `src/desk-terminal.ts` | #21, #116, #138 |
| Project, files, attachments, recovery | Partial. Echo text commits plus local event replay and separately published files, `src/node-project.ts:43–61,130–198` | #3–7, #79, #106–107, #159–162 |
| Disk grants, imports, export, embedded Jim | Host boundaries, project commits on some file operations, `src/project-files.ts`, `src/node-jim.ts` | #34–44, #124 |
| Ambyte tools, capabilities, shelf, releases | Partial. Host evaluation and retained files alongside project activity, `src/node-pure-tools.ts:406–431,531–537` | #36, #77–80, #111–112 |
| Chat and Parley history drawers | Host reads from different stores, `src/node-chat.ts`, `src/parley-history.ts` | #25, #114 |
| Studio, ambient, transport, jam, MCP | Host command paths and player observations, `src/desk-app.ts:794–800,969`, `src/node-ambient.ts`, `scripts/desk-jam-mcp.mjs` | #70, #74–76, #81–86, #91–93, #117–118 |
| TTS, captions, speaker reactions | Direct speech service and callbacks, `src/desk-app.ts:760`, prototype lines 193 and 1376 | #123 |
| Mic, endpoint, draft insertion, typing and Kitten sounds | Prototype host processes, `src/node-dictation.ts`, `src/node-typing.ts`, `src/desk-app.ts:1112,1363,1788–1800` | Additional rows below |
| Knots, meshes, starfield, waveform, status, FPS | Host rendering, prototype `src/desk-app.ts:1826–1853` and `src/ui/`. Separate observed claims from decorative animation | #60, #85 |

## Migration contract

1. Start the graph at the transition out of the title screen, before initializing participants or requesting any devices. Represent every logical UI transition including preferences, selections, pending text, open views and timers. Commit a session basis with project, room and participant identities. Link existing project and chat worldlines by verified coordinates. Refuse a missing or mismatched basis.
2. Admit every external command and observation through a typed rewrite. Bind ordered payloads, units, errors, policy and provenance to the receipt. Commit intents before ordinary effects. Require a serialized claim and feed results back through admission. Preserve emergency stop during storage loss. A stale or duplicated input cannot publish, spawn, play, save or advance the floor.
3. Derive the view from graph readback. Rendering, physical I/O and pure computation remain host work. Commit their controlling inputs and every observation that influences behavior. No frame callback owns a timeout. Replaying a session with rendering disabled must reconstruct the same decisions without external effects.
4. Upgrade one route at a time behind an explicit local selection. For a migrated route, disable its old writer. A missing kernel must report unavailable. Never fall through to local arbitration. Legacy imports require an explicit source identity, durable checkpoint and idempotent retry.

## Existing work to reuse

The [January 1 issue map](design-issues.md#repository-coverage) records the Taskalisk snapshot. Local cards, GitHub issue state and live integration are tracked separately.

- Local inventory train — #26, #70 and #71 were trusted frontier tasks. This train covers evidence and planning only.
- Chat — #26 and #113 feed #115. #26 and #107 feed #114. #21 and #86 are open prerequisites of #116. #86 also precedes #123. Update #115's old mode vocabulary against the actual room before implementation. #41 still needs provider-level checks even with prototype timeouts.
- Project — #106 and #79 feed #107. PRs #167 and #166 landed the disk projection (#159) and lifecycle (#160). Reuse those for #161, then #162. PR #168 promoted [the room kernel](../rust/chat-kernel/Cargo.toml) under #141. Verify live binding separately.
- Settings — use #120 to enumerate all current and prototype controls under the post-title requirement, then #121. A display-only control still has a graph-owned effective value. #122 governs installation authority separately.
- Playback — #70 feeds #82. #81 and #82 feed #84. #83 and #84 feed #86. Preserve #117, #118 and their external prerequisites. Limit this migration to supported routes. Future provider integrations, new file capabilities and counterfactual demos retain their own backlogs.

## Proposed missing tasks

The table is Taskalisk RFC input. Bare row numbers identify proposed work. A hash identifies an existing Desk issue. The dependencies describe required contracts, not shared file ownership. Drafting never changes GitHub.

| # | Task | Depends on | Done when |
| --- | --- | --- | --- |
| 1 | **Bind Cosmos to a WARP session.** Establish lifecycle, scoped effect IDs and verified readback. | #71, 17 | Boot, suspend, resume and leave through the real application. A callback from the previous session cannot affect the new owner. |
| 2 | **Drive deadlines from admitted time.** Bind clocks, random choices and cancellation to a session basis. | 1 | Repeat one input trace at different frame rates and with no renderer. The same deadlines fire once in the same order. |
| 3 | **Project workspace interaction from WARP.** Cover focus, navigation, drawers, commands, paste, resize, selections and notices. | 1 | Replay a keyboard and mouse trace across all views. Hidden views cannot issue commands. Restored focus and selections match. |
| 4 | **Bind the promoted chat kernel to Cosmos.** Load the real room rules with configured seats and versioned policy. | 2, #26, #141 | A real workspace round yields a verifiable room receipt. Reject wrong cuts and missing kernels. Test the legacy Cosmos policy with zero human wait, zero jitter, a one-second bid cap and a follow-up after 400 ms. For Chat, use the recorded room policy. |
| 5 | **Bind submission to a single human turn.** Carry the accepted draft basis through Enter and optional idle submission. | 2, #108, #113 | The default policy arms no timer. After opt-in, Enter racing the two-second typing deadline yields one committed turn. A stale draft or failed commit launches zero bids. All-pass history survives. |
| 6 | **Enforce the floor lease.** Replace TypeScript selection with committed preparation slots and an award that releases one answer or authorizes direct generation. | 4, 5, 18, #115, #116 | Exercise mentions, parallel bids, timeout, all-pass and supersession in the running app. Reject a forged winner. Replay invokes zero providers. |
| 7 | **Admit streaming presentation by invocation.** Bind deltas, sentence order, tool boundaries and cancellation to the live lease. | 6 | Display a committed partial reply before completion. Drop duplicate, stale, diagnostic and control bytes. Search and tool messages never become speech. |
| 8 | **Gate spoken sentences on committed stream state.** Correlate captions, progress, completion and cancellation. | 7, #123 | Observe a fake player start one sentence before the final reply. Stop, suspend and supersession prevent later speech. Replay calls no player. |
| 9 | **Arbitrate interjections in the room kernel.** Admit reactions, hands, interruption, pause and resume against the current lease. | 8, #121 | Two listeners race. One wins, the other expires and human input preempts both. Replay reproduces who held the floor and the observed playback position. |
| 10 | **Admit local dictation attempts.** Scope capture, endpoint detection, transcription, review and cancellation to a draft revision. | 5, #121 | Synthetic audio exercises silence, denial, cancellation and late transcripts. Only one accepted transcript can send. No raw mic archive or mic access on replay. |
| 11 | **Authorize live instrument notes.** Bind keyboard and Kitten notes to admitted input, tempo, settings and playback attempts. | 3, 7, #86, #121 | A deterministic trace yields the same note schedule. Mute and cancel prevent stale notes. Replaying triggers no synth writes. |
| 12 | **Project receipt history from scoped evidence.** Bind the Parley drawer to admitted Desk records and selection state. | 3, #25 | A missing or foreign receipt cannot masquerade as a project tick. Replaying restores selection without scanning mutable files. |
| 13 | **Derive visual claims from WARP.** Bind appearance, visual seeds, clock samples, avatar state and transport status to readback. | 2, 3, #85, #121 | Drop all frames and compare graph outcomes. Simulated waveform, loading and device activity remain distinguishable. |
| 14 | **Admit capability discovery.** Bind profile reads, model lists, loaded assets, device capabilities and setup to a session. | 1, #119, #122 | Change config after admission. Existing invocations keep the admitted revision. A disabled installer never spawns. A retained installer requires explicit consent and a correlated result. |
| 15 | **Control background audio through playback intents.** Cover ambient startup, suspend, resume, gains and transport updates across UI and tool paths. | 1, #86, #118, #121 | Enter, mute, switch views and suspend during startup. No process starts before intent. Late acknowledgments cannot revive a stopped generation. |
| 16 | **Verify post-title authority end to end.** Exercise the real entry point through restart, rewind and offline replay across all migrated routes. | 9, 10, 11, 12, 13, 14, 15, 21, #110, #111, #112, #114, #117, #124, #162 | Disable legacy stores and writers. Verify each live effect has a prior intent and correlated result. Rewind through a grant change and loss of acknowledgment. Reproduce without dispatch and reject old launches on live continuation. |
| 17 | **Capture reproducible boundary records.** Define versioned external inputs, historical grants, ordered results, immutable references and intent records. | #71 | A fixture distinguishes denied, missing and unknown observations, round-trips ordered values and units and excludes secrets and raw audio. |
| 18 | **Serialize real releases across worldlines.** Bind live attempts and revocations to an independent WARP registry. | 1, #84 | Race stop against release, restart after claim, rewind before dispatch and deliver a late result. No duplicate release or cross-branch authority. Emergency stop survives storage failure. |
| 19 | **Inspect and reproduce a session cut.** Verify linked cuts and run pinned rules against the recorded inputs. | 2, #107 | Seek genesis and both sides of a revocation. Compare roots and intent order. Report first divergence or missing evidence with zero live dispatches. |
| 20 | **Fork a verified cut offline.** Restore branch-local permissions and recompute from an explicit intervention. | 19 | The earlier grant survives in one child and the later denial in another. Changing a prompt stops at missing input. The parent stays intact. |
| 21 | **Activate a historical child safely.** Check live authority and reconcile releases before resuming with a new epoch. | 18, 20 | A pre-revocation branch permits its local operation, a denied device stays closed and a spent external effect stays spent. No inherited auto-send or launch. |
| 22 | **Prove one pure room lawpack operation.** Pin the full Ambyte to Echo toolchain and run a bounded round fixture. | #26 | Verify the result against the pinned kernel. Refuse an incompatible digest or profile. No lease or device effect is possible. |
| 23 | **Admit a room request through the verified profile.** Bind the candidate to authenticated inputs and the authoritative rule. | 4, 22 | Deny a stale candidate without awarding the floor. Reproduce an eligible request at the original cut. Keep unsupported graph operations disabled. |

## How to use the draft

The [implementation checklist](warp-tasks.md) splits these rows into short tasks with local IDs. Use the table above for Taskalisk RFC input. The checklist links to existing issues and carries the detailed test plans.

Run `taskalisk rfc --rfc audit/warp-plan.md --repo flyingrobots/desk` from the repository root. This previews the rows. A row ready for filing may still have open prerequisites. Only filed issues enter the live DAG. Preserve row references until real issue IDs are available.

Rows 17–21 cover evidence, live dispatch and branching. Row 18 gates every new external release path, including setups and devices, before live activation. Earlier rows may run with inert adapters. Rows 22–23 prove the first authoring route. Apply the [lawpack verification plan](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md#build-and-verification-plan) independently to each additional public operation before advertising it. Pure projections and private kernel rules do not depend on the room authoring experiment.

Separate the kernel library from production activation. Row 4 must include the promoted code or equivalent verified extraction. Keep the binding inactive until rows 5 and 6 authorize real dispatch. Row 14 must supply the verified profile revision before enabling dynamic profiles. Require #114 before switching live context reads. Existing GitHub prerequisites remain authoritative for filed work.

## Local train policy

Use Taskalisk for dependency evidence and Symphony for isolated worker branches. Board independent tasks only. Verify the combined train locally, run a fresh Baker Street review on its exact commit and repair findings until READY. Advance local main only to that reviewed commit. Keep the prototype and unrelated open PRs separate. No push, CI wait, issue mutation or remote merge is part of this plan.

The task table proposes additional coverage. It cannot establish runtime conformance. Start with session admission and the promoted kernel alongside the existing submission and observation work. Recheck the local base, issue contracts and live entry points before each implementation train.
