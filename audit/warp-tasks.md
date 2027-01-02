# Desk WARP implementation checklist

246 tasks in 32 features. Each box opens its full instructions. [How to use the cards](#how-to-take-one-task) · [Existing GitHub work](#decisions-and-existing-work) · [Migration coverage](#migration-coverage)

## EV · Evidence and the first real rewrite

- [ ] [EV-01 · Bootstrap an empty session graph](#ev-01) · 105 min
- [ ] [EV-02 · Encode the observed basis](#ev-02) · 65 min
- [ ] [EV-03 · Separate commands from samples](#ev-03) · 85 min
- [ ] [EV-04 · Resolve retained values safely](#ev-04) · 85 min
- [ ] [EV-05 · Admit one command idempotently](#ev-05) · 105 min
- [ ] [EV-06 · Bind an intent to its cause](#ev-06) · 85 min
- [ ] [EV-07 · Record a scoped permission decision](#ev-07) · 85 min
- [ ] [EV-08 · Enforce delegation and consumption](#ev-08) · 85 min
- [ ] [EV-09 · Commit ordered external results](#ev-09) · 85 min

## IO · Durable storage and host bridge

- [ ] [IO-01 · Encode a recoverable commit record](#io-01) · 85 min
- [ ] [IO-02 · Persist before publishing readback](#io-02) · 105 min
- [ ] [IO-03 · Reopen the last verified cut](#io-03) · 105 min
- [ ] [IO-04 · Define the worker request format](#io-04) · 65 min
- [ ] [IO-05 · Serve one local session channel](#io-05) · 105 min
- [ ] [IO-06 · Decode session results in Desk](#io-06) · 65 min
- [ ] [IO-07 · Connect the real worker client](#io-07) · 105 min
- [ ] [IO-08 · Build the headless entry fixture](#io-08) · 85 min

## SES · Session lifecycle

- [ ] [SES-01 · Allocate exactly one opening session](#ses-01) · 65 min
- [ ] [SES-02 · Verify project and room bindings](#ses-02) · 85 min
- [ ] [SES-03 · Consume a matching confirmation](#ses-03) · 65 min
- [ ] [SES-04 · Suspend and resume presentation](#ses-04) · 85 min
- [ ] [SES-05 · Restrict background work](#ses-05) · 65 min
- [ ] [SES-06 · Seal quit and abandoned entry](#ses-06) · 85 min
- [ ] [SES-07 · Fence competing recovery owners](#ses-07) · 105 min
- [ ] [SES-08 · Defer side effects at the title](#ses-08) · 85 min
- [ ] [SES-09 · Bind Enter to the session port](#ses-09) · 85 min
- [ ] [SES-10 · Connect return, resume and quit](#ses-10) · 105 min

## FX · Live effect release and reconciliation

- [ ] [FX-01 · Create durable release identities](#fx-01) · 85 min
- [ ] [FX-02 · Serialize claim against revocation](#fx-02) · 105 min
- [ ] [FX-03 · Introduce a single adapter release port](#fx-03) · 85 min
- [ ] [FX-04 · Order per-attempt observations](#fx-04) · 65 min
- [ ] [FX-05 · Propagate cancellation to dependents](#fx-05) · 85 min
- [ ] [FX-06 · Hold uncertain dispatch after restart](#fx-06) · 85 min
- [ ] [FX-07 · Provide emergency shutdown](#fx-07) · 85 min
- [ ] [FX-08 · Gate real adapters during replay](#fx-08) · 65 min

## CLK · Time, randomness and deadlines

- [ ] [CLK-01 · Admit monotonic samples](#clk-01) · 65 min
- [ ] [CLK-02 · Replace and consume deadlines](#clk-02) · 85 min
- [ ] [CLK-03 · Order simultaneous inputs](#clk-03) · 65 min
- [ ] [CLK-04 · Record deterministic choices](#clk-04) · 65 min
- [ ] [CLK-05 · Connect a frame-independent wake source](#clk-05) · 85 min
- [ ] [CLK-06 · Rebase time after recovery](#clk-06) · 65 min

## UI · Workspace focus, input and navigation

- [ ] [UI-01 · Create workspace readback](#ui-01) · 65 min
- [ ] [UI-02 · Normalize terminal events](#ui-02) · 65 min
- [ ] [UI-03 · Resolve modal capture first](#ui-03) · 85 min
- [ ] [UI-04 · Restore the previous eligible focus](#ui-04) · 65 min
- [ ] [UI-05 · Version layout and hit regions](#ui-05) · 85 min
- [ ] [UI-06 · Commit panel request identity](#ui-06) · 65 min
- [ ] [UI-07 · Route workspace keys through readback](#ui-07) · 85 min
- [ ] [UI-08 · Wire resize and pointer presentation](#ui-08) · 85 min
- [ ] [UI-09 · Restore debug and workspace destinations](#ui-09) · 65 min
- [ ] [UI-10 · Route explicit cancellation](#ui-10) · 65 min
- [ ] [UI-11 · Project Backstage activity for Chat](#ui-11) · 85 min
- [ ] [UI-12 · Open Backstage inside the Chat drawer](#ui-12) · 85 min
- [ ] [UI-13 · Trace a Chat line to the floor decision](#ui-13) · 65 min

## PLAN · Decisions and listening experiments

- [ ] [PLAN-01 · Classify the F2 control inventory](#plan-01) · 65 min
- [ ] [PLAN-02 · Decide the setup boundary](#plan-02) · 45 min
- [ ] [PLAN-03 · Separate diagnostic presentation](#plan-03) · 45 min
- [ ] [PLAN-04 · Design accessible blind comparison](#plan-04) · 65 min
- [ ] [PLAN-05 · Specify a Last Bar round](#plan-05) · 65 min
- [ ] [PLAN-06 · Trace the bar-16 intervention](#plan-06) · 65 min

## CFG · Settings, profiles and capability discovery

- [ ] [CFG-01 · Inventory editable fields](#cfg-01) · 65 min
- [ ] [CFG-02 · Resolve layered settings](#cfg-02) · 65 min
- [ ] [CFG-03 · Apply versioned settings drafts](#cfg-03) · 85 min
- [ ] [CFG-04 · Bind Settings UI to graph drafts](#cfg-04) · 85 min
- [ ] [CFG-05 · Admit Kitten revisions](#cfg-05) · 85 min
- [ ] [CFG-06 · Acquire bounded capability snapshots](#cfg-06) · 85 min
- [ ] [CFG-07 · Filter the operation catalog](#cfg-07) · 85 min
- [ ] [CFG-08 · Share catalog with F6 and prompts](#cfg-08) · 85 min
- [ ] [CFG-09 · Track desired versus effective settings](#cfg-09) · 85 min
- [ ] [CFG-10 · Require confirmation for setup](#cfg-10) · 85 min

## ROOM · Bind the promoted WARP room

- [ ] [ROOM-01 · Verify the promoted kernel surface](#room-01) · 45 min
- [ ] [ROOM-02 · Open a project-scoped room](#room-02) · 85 min
- [ ] [ROOM-03 · Bind seats from admitted profiles](#room-03) · 65 min
- [ ] [ROOM-04 · Version the fast floor policy](#room-04) · 65 min
- [ ] [ROOM-05 · Persist a room receipt chain](#room-05) · 105 min
- [ ] [ROOM-06 · Publish the room reference safely](#room-06) · 85 min
- [ ] [ROOM-07 · Expose the room through the worker](#room-07) · 105 min

## POST · Composer, typing and prompt submission

- [ ] [POST-01 · Bind the editable draft basis](#post-01) · 85 min
- [ ] [POST-02 · Connect typing and paste to Echo](#post-02) · 85 min
- [ ] [POST-03 · Arm idle send only on edits](#post-03) · 65 min
- [ ] [POST-04 · Consume one send source](#post-04) · 85 min
- [ ] [POST-05 · Admit HumanPost through the room](#post-05) · 85 min
- [ ] [POST-06 · Settle the pending composer](#post-06) · 85 min
- [ ] [POST-07 · Remove the second send path](#post-07) · 85 min

## HIST · Conversation, import and context

- [ ] [HIST-01 · Add turn and reply provenance](#hist-01) · 85 min
- [ ] [HIST-02 · Create visible inbox deliveries](#hist-02) · 85 min
- [ ] [HIST-03 · Select a bounded context window](#hist-03) · 85 min
- [ ] [HIST-04 · Seal a prompt observation](#hist-04) · 85 min
- [ ] [HIST-05 · Freeze an import prefix](#hist-05) · 85 min
- [ ] [HIST-06 · Import one recoverable batch](#hist-06) · 105 min
- [ ] [HIST-07 · Implement authorized search pages](#hist-07) · 85 min
- [ ] [HIST-08 · Read Chat from a pinned room page](#hist-08) · 85 min
- [ ] [HIST-09 · Switch provider context and search tools](#hist-09) · 105 min
- [ ] [HIST-10 · Retire live JSONL writes](#hist-10) · 85 min

## BID · Floor arbitration, bidding and leases

- [ ] [BID-01 · Choose direct request or round](#bid-01) · 65 min
- [ ] [BID-02 · Freeze one slot per bidder](#bid-02) · 85 min
- [ ] [BID-03 · Resolve timeout and ties](#bid-03) · 85 min
- [ ] [BID-04 · Cap automatic turns](#bid-04) · 65 min
- [ ] [BID-05 · Issue and supersede a lease](#bid-05) · 85 min
- [ ] [BID-06 · Drive arbitration without rendering](#bid-06) · 85 min

## RUN · Provider dispatch and tool continuations

- [ ] [RUN-01 · Bind requests to permission evidence](#run-01) · 85 min
- [ ] [RUN-02 · Release CLI invocations](#run-02) · 85 min
- [ ] [RUN-03 · Release HTTP invocations](#run-03) · 85 min
- [ ] [RUN-04 · Dispatch bounded parallel bids](#run-04) · 85 min
- [ ] [RUN-05 · Fence active providers on stop](#run-05) · 85 min
- [ ] [RUN-06 · Authorize one typed tool call](#run-06) · 85 min
- [ ] [RUN-07 · Return a tool result through admission](#run-07) · 85 min

## STR · Streaming and final publication

- [ ] [STR-01 · Decode ordered CLI observations](#str-01) · 65 min
- [ ] [STR-02 · Decode HTTP stream observations](#str-02) · 85 min
- [ ] [STR-03 · Bound gaps and conflicting frames](#str-03) · 85 min
- [ ] [STR-04 · Separate prose from directives](#str-04) · 105 min
- [ ] [STR-05 · Expose committed partial text](#str-05) · 85 min
- [ ] [STR-06 · Seal sentences incrementally](#str-06) · 85 min
- [ ] [STR-07 · Publish one final reply](#str-07) · 85 min
- [ ] [STR-08 · Replace the host winner dispatch](#str-08) · 105 min

## BUS · Structured room events and shortcuts

- [ ] [BUS-01 · Decode typed agent directives](#bus-01) · 85 min
- [ ] [BUS-02 · Link an explicit handoff](#bus-02) · 65 min
- [ ] [BUS-03 · Consume a one-shot trigger](#bus-03) · 85 min
- [ ] [BUS-04 · Advance the active queue explicitly](#bus-04) · 65 min

## BRAID · Independent Kitten turns and recall

- [ ] [BRAID-01 · Bind a private strand to each seat](#braid-01) · 105 min
- [ ] [BRAID-02 · Combine silent preparation and bidding](#braid-02) · 85 min
- [ ] [BRAID-03 · Eject context and retain a scoped handle](#braid-03) · 85 min
- [ ] [BRAID-04 · Deliver a recalled passage once](#braid-04) · 85 min
- [ ] [BRAID-05 · Admit a listener contribution once](#braid-05) · 105 min
- [ ] [BRAID-06 · Supervise a replaceable Kitten worker](#braid-06) · 105 min
- [ ] [BRAID-07 · Bookmark a consistent conversation cut](#braid-07) · 105 min
- [ ] [BRAID-08 · Prove the braid behind a live reply](#braid-08) · 85 min

## DM · Kitten Inspector and private messages

- [ ] [DM-01 · Open the Kitten Inspector from Chat](#dm-01) · 85 min
- [ ] [DM-02 · Scope a private conversation to two participants](#dm-02) · 105 min
- [ ] [DM-03 · Keep the private composer on its target](#dm-03) · 85 min
- [ ] [DM-04 · Deliver a silent private reply](#dm-04) · 105 min
- [ ] [DM-05 · Review one excerpt before sharing](#dm-05) · 85 min
- [ ] [DM-06 · Verify private isolation across restart and fork](#dm-06) · 85 min

## SAY · Speech synthesis, captions and playback

- [ ] [SAY-01 · Create the bounded sentence queue](#say-01) · 65 min
- [ ] [SAY-02 · Release one synthesis request](#say-02) · 85 min
- [ ] [SAY-03 · Serialize audible playback](#say-03) · 85 min
- [ ] [SAY-04 · Connect the speech player](#say-04) · 85 min
- [ ] [SAY-05 · Project captions from progress](#say-05) · 65 min
- [ ] [SAY-06 · Fence pause, stop and resume](#say-06) · 85 min
- [ ] [SAY-07 · Enable early speech in the workspace](#say-07) · 85 min

## INT · Interjections and overlapping conversation

- [ ] [INT-01 · Separate a reaction from a hand](#int-01) · 65 min
- [ ] [INT-02 · Rank two listeners deterministically](#int-02) · 65 min
- [ ] [INT-03 · Transfer the audible floor safely](#int-03) · 85 min
- [ ] [INT-04 · Preempt both speakers for a human](#int-04) · 85 min
- [ ] [INT-05 · Route listener requests in Desk](#int-05) · 85 min

## MIC · Voice input and transcription

- [ ] [MIC-01 · Bring over the isolated listener boundary](#mic-01) · 65 min
- [ ] [MIC-02 · Decode bounded listener events](#mic-02) · 65 min
- [ ] [MIC-03 · Admit explicit mic consent](#mic-03) · 85 min
- [ ] [MIC-04 · Release listener startup safely](#mic-04) · 105 min
- [ ] [MIC-05 · Report speech boundaries in frames](#mic-05) · 85 min
- [ ] [MIC-06 · Join endpoint and final transcript](#mic-06) · 85 min
- [ ] [MIC-07 · Protect preview and manual review](#mic-07) · 65 min
- [ ] [MIC-08 · Bind Ctrl+D and Escape](#mic-08) · 85 min
- [ ] [MIC-09 · Bound continuous utterances](#mic-09) · 85 min
- [ ] [MIC-10 · Admit echo evidence](#mic-10) · 85 min
- [ ] [MIC-11 · Connect spoken interruption](#mic-11) · 85 min
- [ ] [MIC-12 · Prove capture privacy on recovery](#mic-12) · 65 min

## MUS · Song graph, revisions and interchange

- [ ] [MUS-01 · Define immutable song revisions](#mus-01) · 85 min
- [ ] [MUS-02 · Represent lanes and patches](#mus-02) · 85 min
- [ ] [MUS-03 · Place patterns and note events](#mus-03) · 85 min
- [ ] [MUS-04 · Validate track units before conversion](#mus-04) · 85 min
- [ ] [MUS-05 · Import a saved track as graph data](#mus-05) · 105 min
- [ ] [MUS-06 · Lower one revision to a bounded plan](#mus-06) · 85 min
- [ ] [MUS-07 · Edit one occurrence of a shared pattern](#mus-07) · 85 min
- [ ] [MUS-08 · Undo by appending an inverse edit](#mus-08) · 65 min
- [ ] [MUS-09 · Save controlled project exports](#mus-09) · 85 min

## PLAY · Transport, ambient and witnessed audio

- [ ] [PLAY-01 · Model desired and observed transport](#play-01) · 65 min
- [ ] [PLAY-02 · Validate an entire Studio batch](#play-02) · 85 min
- [ ] [PLAY-03 · Issue one witnessed track start](#play-03) · 105 min
- [ ] [PLAY-04 · Arbitrate replacements and stop](#play-04) · 85 min
- [ ] [PLAY-05 · Bind ambient to session lifetime](#play-05) · 85 min
- [ ] [PLAY-06 · Apply mix and speech attenuation](#play-06) · 65 min
- [ ] [PLAY-07 · Anchor musical time exactly](#play-07) · 85 min
- [ ] [PLAY-08 · Correlate transport telemetry](#play-08) · 85 min
- [ ] [PLAY-09 · Route Studio chat actions once](#play-09) · 85 min

## ED · Track editor and Kitten collaboration

- [ ] [ED-01 · Show actual occupied bars](#ed-01) · 85 min
- [ ] [ED-02 · Retain a lane and range selection](#ed-02) · 65 min
- [ ] [ED-03 · Wire keyboard and pointer selection](#ed-03) · 85 min
- [ ] [ED-04 · Edit one duration in the inspector](#ed-04) · 85 min
- [ ] [ED-05 · Extend note inspector and undo](#ed-05) · 85 min
- [ ] [ED-06 · Control monitor mute, solo and loop](#ed-06) · 85 min
- [ ] [ED-07 · Audition two stopped revisions](#ed-07) · 105 min
- [ ] [ED-08 · Save an explicit lane mute edit](#ed-08) · 85 min
- [ ] [ED-09 · Attach a selection to a Kitten request](#ed-09) · 85 min
- [ ] [ED-10 · Record a Kitten edit proposal](#ed-10) · 85 min
- [ ] [ED-11 · Review and resolve competing edits](#ed-11) · 105 min

## CUT · Composition history and remix

- [ ] [CUT-01 · Insert, move and delete a note](#cut-01) · 85 min
- [ ] [CUT-02 · Edit patch and effect atoms](#cut-02) · 85 min
- [ ] [CUT-03 · Commit a tempo change](#cut-03) · 65 min
- [ ] [CUT-04 · Expose edit controls in F8](#cut-04) · 85 min
- [ ] [CUT-05 · Reconstruct an exact historical track](#cut-05) · 85 min
- [ ] [CUT-06 · Scrub edits independently of playhead](#cut-06) · 85 min
- [ ] [CUT-07 · Audition a historical commit](#cut-07) · 65 min
- [ ] [CUT-08 · Fork a named remix from F8](#cut-08) · 85 min

## JAM · Native transport and Jam controls

- [ ] [JAM-01 · Reject bad native score input](#jam-01) · 85 min
- [ ] [JAM-02 · Compare bridge and native units](#jam-02) · 85 min
- [ ] [JAM-03 · Confirm Jam readiness](#jam-03) · 85 min
- [ ] [JAM-04 · Move MCP requests behind admission](#jam-04) · 105 min
- [ ] [JAM-05 · Report the first mutable bar](#jam-05) · 85 min
- [ ] [JAM-06 · Schedule a live change visibly](#jam-06) · 85 min
- [ ] [JAM-07 · Prove one witnessed note](#jam-07) · 85 min

## KEY · Typing and Kitten instruments

- [ ] [KEY-01 · Map admitted inputs into note groups](#key-01) · 85 min
- [ ] [KEY-02 · Quantize to the transport grid](#key-02) · 65 min
- [ ] [KEY-03 · Limit Kitten and key bursts](#key-03) · 65 min
- [ ] [KEY-04 · Bind the live synth port](#key-04) · 85 min

## VIS · Visual reactions and truthful status

- [ ] [VIS-01 · Project actor activity](#vis-01) · 65 min
- [ ] [VIS-02 · Expire reactions without frames](#vis-02) · 65 min
- [ ] [VIS-03 · Derive animation from recorded inputs](#vis-03) · 85 min
- [ ] [VIS-04 · Remove false transport indicators](#vis-04) · 65 min

## FILE · Project, Jim, Drive and Records boundaries

- [ ] [FILE-01 · Scope the Records source](#file-01) · 85 min
- [ ] [FILE-02 · Restore Records selection](#file-02) · 65 min
- [ ] [FILE-03 · Project an authorized project page](#file-03) · 85 min
- [ ] [FILE-04 · Bind Jim edits to one revision](#file-04) · 85 min
- [ ] [FILE-05 · Publish a guarded Jim save](#file-05) · 85 min
- [ ] [FILE-06 · Bind one authorized Drive import](#file-06) · 85 min
- [ ] [FILE-07 · Reconcile one explicit Drive export](#file-07) · 85 min
- [ ] [FILE-08 · Retain the result of a pure tool](#file-08) · 85 min

## REW · Replay, permissions, rewind and live continuation

- [ ] [REW-01 · Resolve a verified historical cut](#rew-01) · 85 min
- [ ] [REW-02 · Reproduce decisions from inputs](#rew-02) · 105 min
- [ ] [REW-03 · Restore historical permissions](#rew-03) · 65 min
- [ ] [REW-04 · Fork an offline child](#rew-04) · 105 min
- [ ] [REW-05 · Match recorded external responses](#rew-05) · 85 min
- [ ] [REW-06 · Quiesce before interactive rewind](#rew-06) · 85 min
- [ ] [REW-07 · Activate a selected child](#rew-07) · 105 min
- [ ] [REW-08 · Display evidence gaps in the inspector](#rew-08) · 65 min
- [ ] [REW-09 · Inspect the previous contested award](#rew-09) · 85 min
- [ ] [REW-10 · Ask an alternate speaker on a child](#rew-10) · 85 min
- [ ] [REW-11 · Retain an authorized output tail](#rew-11) · 105 min
- [ ] [REW-12 · Audition a rewind under a fresh grant](#rew-12) · 105 min

## LAW · Ambyte lawpacks and verified operations

- [ ] [LAW-01 · Pin the first executable pairing](#law-01) · 65 min
- [ ] [LAW-02 · Define a bounded room decision surface](#law-02) · 85 min
- [ ] [LAW-03 · Compare a pure candidate with the kernel](#law-03) · 85 min
- [ ] [LAW-04 · Admit a verified candidate request](#law-04) · 85 min
- [ ] [LAW-05 · Attest one Kitten profile](#law-05) · 85 min
- [ ] [LAW-06 · Execute the panel description](#law-06) · 85 min

## ABI · Candidate lawpack conformance slices

- [ ] [ABI-01 · Probe a session deadline view](#abi-01) · 65 min
- [ ] [ABI-02 · Probe a workspace selection](#abi-02) · 65 min
- [ ] [ABI-03 · Probe invocation progress](#abi-03) · 65 min
- [ ] [ABI-04 · Probe a sealed speech request](#abi-04) · 65 min
- [ ] [ABI-05 · Check Studio performance lowering](#abi-05) · 85 min
- [ ] [ABI-06 · Probe one setting patch](#abi-06) · 65 min

## END · Application cutover and release checks

- [ ] [END-01 · Compare fast, slow and headless runs](#end-01) · 85 min
- [ ] [END-02 · Rehearse restart with legacy stores absent](#end-02) · 85 min
- [ ] [END-03 · Verify quiet replay for every device](#end-03) · 85 min
- [ ] [END-04 · Compare Studio entry routes](#end-04) · 85 min
- [ ] [END-05 · Check the final authority inventory](#end-05) · 65 min

## How to take one task

This is a local implementation breakdown of the [23 migration rows](warp-plan.md#proposed-missing-tasks) and [Music Studio proposal](../docs/topics/workspace/music-studio.md). The baseline is the design branch at `5938b78`, including the Studio issue clarifications accompanying this file. A checkbox tracks the slice described below. It neither replaces a GitHub issue nor asserts that its entire acceptance contract is met.

1. Pick one unchecked ID. Search for its exact heading, for example `### EV-01`. Read that feature’s source pointers, the named design and the task card. Follow **Requires** links before starting. The list groups by feature, so an earlier heading can depend on a later one.
2. Check the actual checkout, the linked issue and any existing implementation first. Where a change already landed, verify it against the card and supply the missing evidence. Work under the existing issue. Never open a duplicate solely because this file has a checkbox.
3. Use the smallest change that satisfies the card. The path is a suggested edit point. Look for an equivalent owner before creating a file. A new graph operation includes its type, bounded guard, atomic rewrite, verified readback and registration through the existing command path. Keep unavailable routes disabled. Do not invent a second state store to pass a test.
4. Exercise the named input and its rejection or race. For a bug, capture the failing assertion first. For a new feature, test the observable result. Use real Echo rules and storage with isolated temporary data. Control clocks and adapter outcomes at the boundary. No real microphone, paid provider, remote write, install or audible test is required by these cards.
5. Record the changed paths, exact command, results, relevant IDs or root comparison and remaining limitations in the local handoff. Inspect the staged diff and commit only that task’s files. Check the box after the evidence exists. An unresolved dependency, skipped test, missing worker, synthetic-only proof of a real device claim or unreviewed decision leaves the box open.

### Time and line estimates

Each estimate includes reading the named section, editing one bounded slice, writing focused tests, running them on a prepared checkout and recording results. Estimates are planning judgments. They exclude another task’s work, toolchain installation, a cold dependency build, human review and shared integration waits. LoC counts approximate handwritten additions and changes, split between implementation and tests. Exclude generated files and unchanged imports. Documentation cards count Markdown lines.

The four sizing bands are 45, 65, 85 and 105 minutes. Counts describe a small patch to an available interface. They are estimates, not measurements of the repository. Treat a missing prerequisite as a separate task. When code already exists, retain the ID and reduce the work to verification or a focused correction.

Use a checkpoint at 75 minutes. If the next change requires a separate contract or the full task is likely to exceed 110 minutes, stop at the smallest verified checkpoint, leave the box open and split the remainder before continuing. A short estimate never permits skipping an acceptance test.

### File and test conventions

- Paths start at the repo root. Under **Start here**, links point to checked-in examples. Under **Edit**, an absent path is a proposed addition. Prefer the integrated equivalent if the tree moved. Do not edit generated `dist/` files.
- Proposed session rules live in a separate `rust/session-warp` crate following `rust/project-warp`. Reuse the pinned Echo types, rules and trusted runtime. The proposed worker carries commands and receipts. A headless fixture may submit explicit test inputs directly. Real application tests must traverse the worker and entry point. Keep any test-only harness out of the release surface.
- [PR 168](https://github.com/flyingrobots/desk/pull/168) promoted [the room kernel](../rust/chat-kernel/Cargo.toml). Check the selected revision before editing rules. The live room still needs a verified binding.
- Start the planned application harness with the session worker from IO-05 built locally. Where a Rust card changes a projected value, expose that typed read through the worker before connecting the corresponding TypeScript consumer. Where a TypeScript card requests a rewrite, the owning Rust rule must already exist or be added within that slice. A green test using a substitute rule is insufficient.
- Commands on each card are **planned checks** after implementation. Create or extend the named test target. Name each case after the card ID and the promised behavior. Confirm the runner executes it. Existing regression suites remain required. For mixed-language changes run both affected suites. Desktop tests use `dist/`, so rebuild before running them. Test files under `test/warp/` need explicit invocation because the current npm glob covers only direct children of `test/`. Include those suites in local verification.
- Start with a fresh project P, session S, human H and two eligible seats A and B unless a card says otherwise. Capture the initial cut. Drive one command at a time and record ordered inputs, decisions, intents and observed outcomes. Reopen from durable state for restart tests. Use a controllable barrier for both race orders. A denied command can add restricted refusal evidence but cannot change protected state or release work.
- Follow [Desk’s graph rule](../AGENTS.md), [external evidence contract](../docs/topics/workspace/external-effects.md) and [Echo System Design Pack](../docs/topics/development/echo-system-design-pack.md). Inspection and offline reproduction use zero live adapters. Rewind restores permissions at the chosen tick. Present disclosure and fresh physical action require their own authority.
- **Local integration.** For authorized implementation, recheck the Taskalisk plan, coordinate separate worktrees with Symphony and require a Baker Street READY review of the combined local train before advancing local main. These cards grant no issue edits, live device use, branch merges or remote automation.

### Decisions and existing work

**Accepted design.** [Backstage](../docs/topics/workspace/kitten-turns.md#backstage-inside-chat) and [independent Kitten turns](#braid-01) are part of the workspace. [UI-11](#ui-11) through [UI-13](#ui-13) cover the drawer. [BRAID-08](#braid-08) proves it against a delayed lookup. The [Inspector and private conversation cards](#dm-01) specify a follow-on design. Keep that route disabled until [DM-06](#dm-06) demonstrates isolation.

Use the [design and issue map](design-issues.md) to reconcile these December 31 cards with the current work. Local dependencies and GitHub prerequisites serve different scopes. Re-read current issue scope, test plan, exclusions and dependency metadata before execution. The design branches from local Desk history. A merged prerequisite may still be missing from that checkout.

| Work | How to use the existing issue |
| --- | --- |
| [#8](https://github.com/flyingrobots/desk/issues/8) and [#3](https://github.com/flyingrobots/desk/issues/3) | #8 already owns the song graph and history scrubber. Check #3 for the project substrate. MUS, ED and CUT split that work and the new editing proposals. |
| [#65](https://github.com/flyingrobots/desk/issues/65), [#103](https://github.com/flyingrobots/desk/issues/103), [#142](https://github.com/flyingrobots/desk/issues/142) | Planning only. An attributed edit preview is distinct from blind comparison, a restricted handoff or a verified fork. PLAN-04 through PLAN-06 prepare decisions. |
| [#120](https://github.com/flyingrobots/desk/issues/120), [#122](https://github.com/flyingrobots/desk/issues/122), [#138](https://github.com/flyingrobots/desk/issues/138) | Human decisions gate settings activation, in-app installation and stderr presentation respectively. A draft ADR cannot approve itself. If installation is rejected, retire the route and verify zero spawns instead of implementing it. |
| [#26](https://github.com/flyingrobots/desk/issues/26), [#70](https://github.com/flyingrobots/desk/issues/70), [#71](https://github.com/flyingrobots/desk/issues/71) | Start from the checked-in inventories. Reconcile research outcomes separately from runtime migration. |
| [#91](https://github.com/flyingrobots/desk/issues/91), [#92](https://github.com/flyingrobots/desk/issues/92), [#93](https://github.com/flyingrobots/desk/issues/93), [#118](https://github.com/flyingrobots/desk/issues/118) | Respect the cross-repository Studio prerequisites. Local fixture success cannot certify a renderer or prove a driver’s output. |
| [#107](https://github.com/flyingrobots/desk/issues/107), [#159](https://github.com/flyingrobots/desk/issues/159) through [#162](https://github.com/flyingrobots/desk/issues/162) | Verify durable recovery, confinement and project projections before binding real data. FILE cards own Desk integration only. |
| [#36](https://github.com/flyingrobots/desk/issues/36), [#48](https://github.com/flyingrobots/desk/issues/48), [#69](https://github.com/flyingrobots/desk/issues/69) | Reuse scoped discovery and verified operations. The six independent external integrations retain their own issue plans. ABI cards are optional proofs for new Desk operations. |

**Issue links and local dependencies.** A feature’s related issues include both specific owners and nearby work. Use the issue’s own acceptance criteria when they are stricter than a single local card. For example, combine MUS, CUT and the applicable ED checks before evaluating #8. Prioritize #75 before native score playback, #83 before presenting output claims, and #84 before enabling revocable dispatch. A local ID and a GitHub number are different identifiers.

### Recommended first playable path

Build the EV and IO contracts first. Follow SES until Enter, return, resume and quit work with inert adapters. Add FX and CLK before live work. Bind the room and one typed post, then show the first committed response before enabling speech. For the first music demonstration, start with a saved fixture, show real occupied bars, select one event, edit its duration, reopen, and silently scrub history. Enable explicit audition only after the one-shot evidence gate.

### Migration coverage

Each row links to the first task in the relevant feature groups. The individual cards give the narrower dependencies.

| Plan row | Feature entry points |
| --- | --- |
| 1 | [IO-01](#io-01) Durable storage and host bridge · [SES-01](#ses-01) Session lifecycle |
| 2 | [CLK-01](#clk-01) Time, randomness and deadlines |
| 3 | [UI-01](#ui-01) Workspace focus, input and navigation · [DM-01](#dm-01) Kitten Inspector |
| 4 | [ROOM-01](#room-01) Bind the promoted WARP room · [HIST-01](#hist-01) Conversation, import and context · [BID-01](#bid-01) Floor arbitration, bidding and leases · [BRAID-01](#braid-01) Private strands |
| 5 | [POST-01](#post-01) Composer, typing and prompt submission · [DM-03](#dm-03) Private composer |
| 6 | [HIST-01](#hist-01) Conversation, import and context · [BID-01](#bid-01) Floor arbitration, bidding and leases · [RUN-01](#run-01) Provider dispatch and tool continuations · [BUS-01](#bus-01) Structured room events and shortcuts · [BRAID-02](#braid-02) Silent turns · [DM-04](#dm-04) Private replies |
| 7 | [STR-01](#str-01) Streaming and final publication · [BUS-01](#bus-01) Structured room events and shortcuts |
| 8 | [SAY-01](#say-01) Speech synthesis, captions and playback |
| 9 | [BUS-01](#bus-01) Structured room events and shortcuts · [INT-01](#int-01) Interjections and overlapping conversation |
| 10 | [MIC-01](#mic-01) Voice input and transcription |
| 11 | [KEY-01](#key-01) Typing and Kitten instruments |
| 12 | [HIST-01](#hist-01) Conversation, import and context · [FILE-01](#file-01) Project, Jim, Drive and Records boundaries · [DM-02](#dm-02) Private history |
| 13 | [VIS-01](#vis-01) Visual reactions and truthful status |
| 14 | [PLAN-01](#plan-01) Decisions and listening experiments · [CFG-01](#cfg-01) Settings, profiles and capability discovery |
| 15 | [PLAN-01](#plan-01) Decisions and listening experiments · [MUS-01](#mus-01) Song graph, revisions and interchange · [PLAY-01](#play-01) Transport, ambient and witnessed audio · [ED-01](#ed-01) Track editor and Kitten collaboration · [CUT-01](#cut-01) Composition history and remix · [JAM-01](#jam-01) Native transport and Jam controls |
| 16 | [FILE-01](#file-01) Project, Jim, Drive and Records boundaries · [END-01](#end-01) Application cutover and release checks |
| 17 | [EV-01](#ev-01) Evidence and the first real rewrite · [IO-01](#io-01) Durable storage and host bridge |
| 18 | [FX-01](#fx-01) Live effect release and reconciliation |
| 19 | [IO-01](#io-01) Durable storage and host bridge · [REW-01](#rew-01) Replay, permissions, rewind and live continuation · [BRAID-07](#braid-07) Consistent cuts · [DM-06](#dm-06) Audience isolation |
| 20 | [CUT-01](#cut-01) Composition history and remix · [REW-01](#rew-01) Replay, permissions, rewind and live continuation · [BRAID-07](#braid-07) Consistent cuts · [DM-06](#dm-06) Audience isolation |
| 21 | [REW-01](#rew-01) Replay, permissions, rewind and live continuation · [BRAID-07](#braid-07) Consistent cuts · [DM-06](#dm-06) Audience isolation |
| 22 | [LAW-01](#law-01) Ambyte lawpacks and verified operations · [ABI-01](#abi-01) Candidate lawpack conformance slices |
| 23 | [LAW-01](#law-01) Ambyte lawpacks and verified operations · [ABI-01](#abi-01) Candidate lawpack conformance slices |

## Work on evidence and the first real rewrite

Start here. Reuse the pinned Echo runtime. Session state has a distinct worldline. A TypeScript reducer or a serialized object alone cannot demonstrate the rewrite.

**Start here** · [Design](../docs/topics/workspace/external-effects.md) · Migration rows 17

[`rust/project-warp/src/schema.rs`](../rust/project-warp/src/schema.rs) · [`rust/project-warp/src/atoms.rs`](../rust/project-warp/src/atoms.rs) · [`rust/project-warp/src/rules/rewrite.rs`](../rust/project-warp/src/rules/rewrite.rs) · [`rust/project-warp/tests/schema_and_rewrites.rs`](../rust/project-warp/tests/schema_and_rewrites.rs)

**Related Desk issues** · [#71](https://github.com/flyingrobots/desk/issues/71) · [#107](https://github.com/flyingrobots/desk/issues/107) · [#6](https://github.com/flyingrobots/desk/issues/6)

### EV-01

**Bootstrap an empty session graph** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** No earlier checklist task.

**In scope** · Bootstrap an empty session graph in `rust/session-warp/src/lib.rs`.

**Out of scope** · Workspace UI or a new Echo version.

1. Create the standalone session crate beside project-warp. Match its toolchain, canonical codec, pinned Echo revision and lint policy.
2. Bootstrap one session root with a type distinct from a project root. Expose the verified root for tests.

**Acceptance criteria** · Equal inputs yield the same root. The third graph identifies a different session.

**Test plan** · Start two graphs from identical inputs and a third with a different session ID. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`. Generate and inspect the standalone lockfile before the locked check.

**Tip** · Use ProjectGraphKernel bootstrap as the reference and keep the crate outside the root default build. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · Bootstrap vector with both IDs and roots. Record the passing case name and observed result. Confirm the case ran.

### EV-02

**Encode the observed basis** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-01](#ev-01).

**In scope** · Encode the observed basis in `rust/session-warp/src/basis.rs`.

**Out of scope** · Reading all graphs or trusting a tick number.

1. Represent project, worldline, genesis, cursor, receipt and root with distinct types.
2. Add canonical encode, decode and a comparison that returns which binding differs.

**Acceptance criteria** · Both substitutions fail before any lookup or release.

**Test plan** · Round-trip cursor zero. Change only genesis, then only worldline, keeping the tick constant. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`.

**Tip** · Use an explicit genesis case to avoid subtracting one from zero. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · Golden bytes and two refusal assertions. Record the passing case name and observed result. Confirm the case ran.

### EV-03

**Separate commands from samples** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-02](#ev-02).

**In scope** · Separate commands from samples in `rust/session-warp/src/input.rs`.

**Out of scope** · Domain-specific payload parsing.

1. Tag user commands, clock samples and adapter observations separately. Carry actor or producer, epoch, sequence, batch, order and basis.
2. Bound the typed payload and encode time units explicitly. Reject unknown schema versions before mutation.

**Acceptance criteria** · Only the genuine command passes its gate. Malformed records leave the root unchanged.

**Test plan** · Feed a valid key, a sample without units, an oversized payload and a user event labeled as device evidence. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`.

**Tip** · Bind producer identity at the port. A JSON field cannot authenticate a sensor. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · One valid wire fixture and negative decode cases. Record the passing case name and observed result. Confirm the case ran.

### EV-04

**Resolve retained values safely** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-02](#ev-02).

**In scope** · Resolve retained values safely in `rust/session-warp/src/payload.rs`.

**Out of scope** · Persisting audio buffers, credentials or arbitrary host paths.

1. Define a payload reference with revision, byte length, digest, media type and visibility scope.
2. Resolve through a bounded authorized store. Distinguish missing, expired, corrupt and withheld values internally.

**Acceptance criteria** · Only authorized intact bytes reach the caller. Hidden and absent subjects look alike to outsiders.

**Test plan** · Read the same blob under allowed and denied scopes, then truncate a permitted blob. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`.

**Tip** · Check scope before probing existence. Keep detailed failures restricted. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · Payload status matrix including opaque denial. Record the passing case name and observed result. Confirm the case ran.

### EV-05

**Admit one command idempotently** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [EV-03](#ev-03).

**In scope** · Admit one command idempotently in `rust/session-warp/src/admission.rs`.

**Out of scope** · Timers, network and room operations.

1. Install a minimal Echo rule recording an accepted entry request and its command key in one commit.
2. Resolve identical retries before freshness checks. Reject the same key with different bytes and an old owner with a fresh key.

**Acceptance criteria** · The successful retries return the first receipt. Conflicts add no application mutation.

**Test plan** · Commit X, change an unrelated revision, replay X twice, then change its content. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`.

**Tip** · Use canonical input identity rather than the current head to recognize a retry. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · Receipt equality and mutation count. Record the passing case name and observed result. Confirm the case ran.

### EV-06

**Bind an intent to its cause** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-04](#ev-04), [EV-05](#ev-05).

**In scope** · Bind an intent to its cause in `rust/session-warp/src/intent.rs`.

**Out of scope** · Starting a worker or touching any device.

1. Attach kind, target, occurrence, payload reference, budget and cancel scope to the triggering rewrite.
2. Read back ordered intents with their source receipt. Roll back the entire change on validation failure.

**Acceptance criteria** · No partial batch is visible. The valid pair has distinct occurrence IDs.

**Test plan** · Submit two same-kind actions under one cause. Fail validation on the second, then retry with a corrected batch. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`.

**Tip** · Derive a causal key before commit and bind the resulting receipt on readback to avoid a self-reference. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · Accepted pair and atomic rejection trace. Record the passing case name and observed result. Confirm the case ran.

### EV-07

**Record a scoped permission decision** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-05](#ev-05).

**In scope** · Record a scoped permission decision in `rust/session-warp/src/grants.rs`.

**Out of scope** · OS permission prompts or copying service tokens.

1. Represent grant, denial and revocation as ordered graph facts for actor, operation and subject.
2. Resolve effective permission from the selected cut. Record the policy revision and reason used.

**Acceptance criteria** · Only the intended actor can read at 11. Neither can at 12.

**Test plan** · Grant read at 10, read at 11 and revoke at 12. Query at both 11 and 12 for two actors. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`.

**Tip** · Use a branch-local lookup. A cache keyed just by actor is wrong. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · Two-cut permission table with actor and resource. Record the passing case name and observed result. Confirm the case ran.

### EV-08

**Enforce delegation and consumption** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-07](#ev-07).

**In scope** · Enforce delegation and consumption in `rust/session-warp/src/grants.rs`.

**Out of scope** · Cross-project identity federation.

1. Resolve a bounded parent grant chain and intersect subject, operation, expiry and remaining uses.
2. Consume a one-use grant in the protected rewrite. Abort consumption on failure.

**Acceptance criteria** · No rights expand. One successful contender spends the right once.

**Test plan** · Attempt an enlarged grant, an expired grant, a failed write and two valid contenders for one remaining use. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`.

**Tip** · Compare expiry to admitted logical time and reject delegation cycles. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · Before and after grant balances. Record the passing case name and observed result. Confirm the case ran.

### EV-09

**Commit ordered external results** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-06](#ev-06).

**In scope** · Commit ordered external results in `rust/session-warp/src/observation.rs`.

**Out of scope** · Authorizing the underlying action.

1. Bind each returned fact to its expected attempt, producer epoch, phase and sequence.
2. Deduplicate identical results and retain conflicting evidence separately from the projection.

**Acceptance criteria** · Only one terminal disposition affects the graph. The conflict is inspectable.

**Test plan** · Deliver progress 1, end 2, end 2 again and a conflicting end 2. Send a foreign epoch. Add the case to `rust/session-warp/tests/warp_ev.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ev`.

**Tip** · An obsolete result may settle its own record without granting new rights. [Design](../docs/topics/workspace/external-effects.md) · [Source](../rust/project-warp/src/schema.rs)

**Definition of done** · Observation sequence and terminal count. Record the passing case name and observed result. Confirm the case ran.

## Work on durable storage and host bridge

The proposed bridge uses a native session worker and a narrow TypeScript client. Prefer an equivalent verified host already landed for #107. Never create a second journal for the same graph.

**Start here** · [Design](../docs/topics/workspace/session-lifecycle.md) · Migration rows 1, 17, 19

[`src/node-project.ts`](../src/node-project.ts) · [`src/echo-draft-engine.ts`](../src/echo-draft-engine.ts) · [`experiments/echo-draft/src/lib.rs`](../experiments/echo-draft/src/lib.rs) · [`rust/project-warp/src/lib.rs`](../rust/project-warp/src/lib.rs)

**Related Desk issues** · [#107](https://github.com/flyingrobots/desk/issues/107) · [#160](https://github.com/flyingrobots/desk/issues/160) · [#162](https://github.com/flyingrobots/desk/issues/162)

### IO-01

**Encode a recoverable commit record** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-06](#ev-06).

**In scope** · Encode a recoverable commit record in `rust/session-warp/src/journal.rs`.

**Out of scope** · File I/O and snapshot compaction.

1. Serialize the prior root, rule pins, input, resulting receipt, intent references and sequence as a bounded record.
2. Decode one record at a time and verify continuity before accepting its successor.

**Acceptance criteria** · Only the intact ordered pair verifies.

**Test plan** · Round-trip commits 1 and 2. Swap order, truncate a record and alter the predecessor. Add the case to `rust/session-warp/tests/warp_io.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_io`.

**Tip** · Use an explicit length prefix and enforce its cap before allocation. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/node-project.ts)

**Definition of done** · Successful round-trip and three rejected samples. Record the passing case name and observed result. Confirm the case ran.

### IO-02

**Persist before publishing readback** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [IO-01](#io-01). Use a verified durable port. If #107 is absent, only a fixture can be built until the dependency lands.

**In scope** · Persist before publishing readback in `rust/session-warp/src/journal.rs`.

**Out of scope** · Multi-writer arbitration and live dispatch.

1. Use the approved local persistence port with a temporary isolated project root in tests.
2. Persist the pending record and durability acknowledgment before exposing the verified commit. Hold publication on storage loss.

**Acceptance criteria** · Failed durability yields no visible intent. The durable case remains discoverable by ID.

**Test plan** · Inject failure before append, during flush and after durable write before acknowledgment. Add the case to `rust/session-warp/tests/warp_io.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_io`.

**Tip** · Never continue from an in-memory head ahead of disk. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/node-project.ts)

**Definition of done** · Fault table with last durable root. Record the passing case name and observed result. Confirm the case ran.

### IO-03

**Reopen the last verified cut** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [IO-02](#io-02).

**In scope** · Reopen the last verified cut in `rust/session-warp/src/recovery.rs`.

**Out of scope** · Repairing damaged archives or invoking adapters.

1. Open an existing journal read-only and verify its binding and ordered record chain.
2. Rebuild a fresh graph from accepted entries. Report the bad boundary and hold the session on a torn tail.

**Acceptance criteria** · Clean recovery matches the saved root. Damaged input cannot activate or dispatch.

**Test plan** · Reopen after two writes, after a truncated third write and with a foreign project ID. Add the case to `rust/session-warp/tests/warp_io.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_io`.

**Tip** · Leave original bytes intact for diagnosis. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/node-project.ts)

**Definition of done** · Cold reopen comparison using a fresh process or store. Record the passing case name and observed result. Confirm the case ran.

### IO-04

**Define the worker request format** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-03](#ev-03), [EV-09](#ev-09).

**In scope** · Define the worker request format in `rust/session-warp/src/protocol.rs`.

**Out of scope** · Spawning processes or JSON as graph storage.

1. Define a versioned request and response envelope for command, readback, observation and refusal.
2. Carry canonical payload bytes and represent large integers losslessly across the wire.

**Acceptance criteria** · The cursor stays exact and no invalid frame reaches the rule.

**Test plan** · Round-trip a cursor above 2^53, an invalid tag and an oversized frame. Add the case to `rust/session-warp/tests/warp_io.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_io`.

**Tip** · Reserve stdout for protocol responses and stderr for bounded diagnostics. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/node-project.ts)

**Definition of done** · Shared wire examples for Rust and TypeScript. Record the passing case name and observed result. Confirm the case ran.

### IO-05

**Serve one local session channel** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [IO-03](#io-03), [IO-04](#io-04).

**In scope** · Serve one local session channel in `rust/session-warp/src/bin/session.rs`.

**Out of scope** · Production startup, network listeners or authorization shortcuts.

1. Add a native binary that accepts framed stdin and uses one bounded session store.
2. Route entry, readback and refusal through the verified session API. Close cleanly at EOF.

**Acceptance criteria** · One entry persists. Responses carry the request ID and parse errors cannot dispatch.

**Test plan** · Pipe a valid entry, duplicate and bad frame through the actual executable with a temp store. Add the case to `rust/session-warp/tests/warp_io.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_io`. Build the worker with cargo build --locked --manifest-path rust/session-warp/Cargo.toml --bin session before Node integration.

**Tip** · Use an integration test to exercise the built binary without a shell. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/node-project.ts)

**Definition of done** · Subprocess transcript and reopened root. Record the passing case name and observed result. Confirm the case ran.

### IO-06

**Decode session results in Desk** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [IO-04](#io-04).

**In scope** · Decode session results in Desk in `src/warp/session-port.ts`.

**Out of scope** · Running the native process.

1. Define a narrow submit, observe and read interface. Decode the shared wire vectors into typed results.
2. Reject mismatched request IDs, missing receipts and lossy integer conversion.

**Acceptance criteria** · Both runtimes agree on exact IDs and rejection categories.

**Test plan** · Run the Rust examples through the TS decoder and mutate one field per failure. Add the case to `test/warp/io.test.mjs`. Run `npm run build:ui && node --test test/warp/io.test.mjs`.

**Tip** · Keep big integers out of floating-point conversion. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/node-project.ts)

**Definition of done** · Cross-language fixture checks. Record the passing case name and observed result. Confirm the case ran.

### IO-07

**Connect the real worker client** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [IO-05](#io-05), [IO-06](#io-06).

**In scope** · Connect the real worker client in `src/warp/session-client.ts`.

**Out of scope** · User-facing route selection.

1. Open the approved worker with a scoped store and correlate replies to pending command IDs.
2. Bound pending requests, close handles on exit and reject incomplete responses as uncertain.

**Acceptance criteria** · The original receipt can be retrieved without performing another logical command.

**Test plan** · Start the actual worker, commit one command, then interrupt a response and reopen with the same ID. Add the case to `test/warp/io.test.mjs`. Run `npm run build:ui && node --test test/warp/io.test.mjs`.

**Tip** · Treat a closed pipe as unknown delivery. Do not silently open a replacement writer. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/node-project.ts)

**Definition of done** · Real process integration result and cleanup assertion. Record the passing case name and observed result. Confirm the case ran.

### IO-08

**Build the headless entry fixture** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [IO-07](#io-07).

**In scope** · Build the headless entry fixture in `test/warp/support/session.mjs`.

**Out of scope** · Production behavior or simulated graph decisions.

1. Compose createDeskApplication with the real worker client, isolated storage and counting ports for external calls.
2. Expose helpers for one input, one explicit observation, verified cuts and teardown.

**Acceptance criteria** · The other root stays unchanged. No real device or remote request occurs.

**Test plan** · Start two isolated fixtures. Deliver a command to one and close both. Use `test/warp/io.test.mjs`. Run `npm run build:ui && node --test test/warp/io.test.mjs`.

**Tip** · Borrow testRuntime from launch-flow and replace its fake graph engine for this fixture. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/node-project.ts)

**Definition of done** · Reusable entry fixture with an isolation test. Record the passing case name and observed result. Confirm the case ran.

## Work on session lifecycle

Keep opening, suspension and closing separate. The retained session can finish a bounded accepted turn while hidden.

**Start here** · [Design](../docs/topics/workspace/session-lifecycle.md) · Migration rows 1

[`src/desk-application.ts`](../src/desk-application.ts) · [`src/desk-terminal.ts`](../src/desk-terminal.ts) · [`src/desk-app.ts`](../src/desk-app.ts) · [`test/launch-flow.test.mjs`](../test/launch-flow.test.mjs)

**Related Desk issues** · [#71](https://github.com/flyingrobots/desk/issues/71) · [#160](https://github.com/flyingrobots/desk/issues/160)

### SES-01

**Allocate exactly one opening session** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-05](#ev-05), [IO-02](#io-02).

**In scope** · Allocate exactly one opening session in `rust/session-warp/src/lifecycle.rs`.

**Out of scope** · Binding real participants or devices.

1. Map an entry ID to one session in Opening and assign its initial owner epoch.
2. Coalesce a repeated Enter while binding is pending. Deny a competing project reuse.

**Acceptance criteria** · One opening session and zero presentation leases exist.

**Test plan** · Press Enter twice before a binding reply and submit the same entry for a different project. Add the case to `rust/session-warp/tests/warp_ses.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ses`.

**Tip** · Distinguish a human entry key from the durable entry ID. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · Opening count and refusal receipt. Record the passing case name and observed result. Confirm the case ran.

### SES-02

**Verify project and room bindings** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SES-01](#ses-01), [EV-06](#ev-06).

**In scope** · Verify project and room bindings in `rust/session-warp/src/binding.rs`.

**Out of scope** · Discovering files or launching agents.

1. Request exact project and room coordinates for the opening attempt.
2. Verify each response against its expected root. Enter Blocked on mismatch and allocate a new attempt on retry.

**Acceptance criteria** · Only the matching pair can transition to Active and issue one presentation lease.

**Test plan** · Deliver one foreign room, retry, then deliver the old acknowledgment before valid answers. Add the case to `rust/session-warp/tests/warp_ses.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ses`.

**Tip** · Validate each worldline separately even if both cursors happen to match. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · Blocked to Active trace with generation numbers. Record the passing case name and observed result. Confirm the case ran.

### SES-03

**Consume a matching confirmation** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [SES-02](#ses-02).

**In scope** · Consume a matching confirmation in `rust/session-warp/src/confirmation.rs`.

**Out of scope** · Terminal key handling.

1. Associate a return or quit choice with a modal ID and session revision.
2. Consume exactly that choice once. Reject a stale modal after replacement or dismissal.

**Acceptance criteria** · The session stays Active and no cleanup starts.

**Test plan** · Open return, replace it with quit, then send the old confirmation and cancel the new one. Add the case to `rust/session-warp/tests/warp_ses.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ses`.

**Tip** · Keep transient modal state in the same graph as the lifecycle. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · Modal IDs and unchanged active lease. Record the passing case name and observed result. Confirm the case ran.

### SES-04

**Suspend and resume presentation** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SES-03](#ses-03), [EV-09](#ev-09).

**In scope** · Suspend and resume presentation in `rust/session-warp/src/lifecycle.rs`.

**Out of scope** · Restart after a crash.

1. On confirmed return revoke presentation and pending send rights while retaining draft and workspace references.
2. On Enter revalidate bindings and allocate a fresh generation without reissuing old playback.

**Acceptance criteria** · Only the new generation can affect the workspace. No retained text is automatically sent.

**Test plan** · Return during audio, resume and deliver old progress and a late draft insertion. Add the case to `rust/session-warp/tests/warp_ses.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ses`.

**Tip** · Keep owner epoch separate from presentation generation. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · Lease transition and stale callback assertions. Record the passing case name and observed result. Confirm the case ran.

### SES-05

**Restrict background work** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [SES-04](#ses-04).

**In scope** · Restrict background work in `rust/session-warp/src/suspension.rs`.

**Out of scope** · Scheduling follow-up turns or granting tool access.

1. Remember which accepted human turn was open on suspension.
2. Permit only its eligible participants and replies. Hold new external tools, unsolicited continuations and sound.

**Acceptance criteria** · The reply is stored silently. The other requests remain held.

**Test plan** · Suspend with one pending bid. Deliver that reply, a fresh tool request and an autonomous follow-up. Add the case to `rust/session-warp/tests/warp_ses.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ses`.

**Tip** · Check the turn ID as well as the session ID. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · Allowed and held work matrix. Record the passing case name and observed result. Confirm the case ran.

### SES-06

**Seal quit and abandoned entry** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SES-03](#ses-03), [EV-09](#ev-09).

**In scope** · Seal quit and abandoned entry in `rust/session-warp/src/closing.rs`.

**Out of scope** · Forcing a process to exit.

1. Route quit, opening cancellation and blocked-entry abandonment into Closing.
2. Fence new work and require one terminal or explicit unknown disposition per attempt before Closed.

**Acceptance criteria** · The sealed session stays Closed and the unknown is visible.

**Test plan** · Quit from suspended, reject a new start, settle one attempt as unknown and reopen. Add the case to `rust/session-warp/tests/warp_ses.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ses`.

**Tip** · A missing reply is never a successful stop. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · Closure receipt listing every attempt. Record the passing case name and observed result. Confirm the case ran.

### SES-07

**Fence competing recovery owners** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [SES-04](#ses-04), [SES-06](#ses-06), [IO-03](#io-03).

**In scope** · Fence competing recovery owners in `rust/session-warp/src/ownership.rs`.

**Out of scope** · Physical device reconciliation.

1. Conditionally advance a durable owner epoch only after proving the previous owner is fenced.
2. Restore a previously active session to Suspended, opening to Blocked and closing to cleanup.

**Acceptance criteria** · One claim wins. No old producer can mutate the recovered workspace.

**Test plan** · Interleave two recovery transactions at the same expected epoch. Send a callback from the loser. Add the case to `rust/session-warp/tests/warp_ses.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ses`.

**Tip** · Use the persistence port’s atomic comparison. If absent, stop before enabling takeover. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · Reproducible schedule and restored phase table. Record the passing case name and observed result. Confirm the case ran.

### SES-08

**Defer side effects at the title** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [IO-08](#io-08), [SES-01](#ses-01).

**In scope** · Defer side effects at the title in `src/desk-terminal.ts`.

**Out of scope** · Changing title art or boot timing.

1. Trace eager calls made by terminal boot and split constructor creation from effectful initialization.
2. Pass lazy factories to the selected WARP entry. Keep pre-entry quit available.

**Acceptance criteria** · All three counts remain zero before session admission.

**Test plan** · Boot, paint, wait and quit without Enter. Count agent discovery, project writes and player calls. Add the case to `test/warp/ses.test.mjs`. Run `npm run build:ui && node --test test/warp/ses.test.mjs`.

**Tip** · Check work hidden inside openAgents and openAmbient. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-terminal.ts)

**Definition of done** · Entry fixture showing an inert title. Record the passing case name and observed result. Confirm the case ran.

### SES-09

**Bind Enter to the session port** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SES-08](#ses-08), [SES-02](#ses-02).

**In scope** · Bind Enter to the session port in `src/desk-application.ts`.

**Out of scope** · Room rule selection or audio startup.

1. Use one explicit local route to submit the entry ID and render Opening from readback.
2. Expose Blocked, retry and Active from verified responses. Fail closed if the worker is missing.

**Acceptance criteria** · One Cosmos instance appears after success. Failure displays a retry without host fallback.

**Test plan** · Enter twice, refuse the first binding and retry successfully with the entry fixture. Add the case to `test/warp/ses.test.mjs`. Run `npm run build:ui && node --test test/warp/ses.test.mjs`.

**Tip** · Keep the unselected legacy route isolated until cutover. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · Terminal trace for all three phases. Record the passing case name and observed result. Confirm the case ran.

### SES-10

**Connect return, resume and quit** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [SES-09](#ses-09), [SES-05](#ses-05), [SES-07](#ses-07).

**In scope** · Connect return, resume and quit in `src/desk-application.ts`.

**Out of scope** · Adding new commands or changing shortcuts.

1. Replace retained-model authority with the session reference and route confirmations through the lifecycle rules.
2. Forward only eligible background events and rebuild the workspace on verified resume.

**Acceptance criteria** · Title keys cannot edit the draft. Stale quit is inert. Closed stays sealed.

**Test plan** · Confirm return, send title keys, resume, use stale confirmation, then quit and restart. Add the case to `test/warp/ses.test.mjs`. Run `npm run build:ui && node --test test/warp/ses.test.mjs`.

**Tip** · Use the actual shell reducer, including the path that forwards messages behind the title. [Design](../docs/topics/workspace/session-lifecycle.md) · [Source](../src/desk-application.ts)

**Definition of done** · One complete application trace with session and owner IDs. Record the passing case name and observed result. Confirm the case ran.

## Work on live effect release and reconciliation

Verify the release ordering contract from #84 before enabling real adapters. The release registry is a separate WARP worldline and remains at its live head during rewind.

**Start here** · [Design](../docs/topics/workspace/external-effects.md) · Migration rows 18

[`audit/warp-playback.md`](../audit/warp-playback.md) · [`docs/rfcs/adr-witnessed-studio-effects.md`](../docs/rfcs/adr-witnessed-studio-effects.md) · [`src/desk-terminal.ts`](../src/desk-terminal.ts)

**Related Desk issues** · [#82](https://github.com/flyingrobots/desk/issues/82) · [#83](https://github.com/flyingrobots/desk/issues/83) · [#84](https://github.com/flyingrobots/desk/issues/84) · [#86](https://github.com/flyingrobots/desk/issues/86) · [#116](https://github.com/flyingrobots/desk/issues/116)

### FX-01

**Create durable release identities** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [IO-03](#io-03), [EV-06](#ev-06), [SES-01](#ses-01).

**In scope** · Create durable release identities in `rust/session-warp/src/release.rs`.

**Out of scope** · Dispatch or replaying historical starts.

1. Key a registry entry by origin worldline, receipt, occurrence and resource.
2. Link an attempt to one verified request digest and stable target key.

**Acceptance criteria** · One attempt is recoverable and the changed payload fails.

**Test plan** · Claim an intent twice then change the request under the same key. Add the case to `rust/session-warp/tests/warp_fx.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_fx`.

**Tip** · Never derive identity from the current UI cursor. [Design](../docs/topics/workspace/external-effects.md) · [Source](../audit/warp-playback.md)

**Definition of done** · Registry lookup after reopen. Record the passing case name and observed result. Confirm the case ran.

### FX-02

**Serialize claim against revocation** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [FX-01](#fx-01), [EV-07](#ev-07), [SES-02](#ses-02).

**In scope** · Serialize claim against revocation in `rust/session-warp/src/claim.rs`.

**Out of scope** · Canceling an already started process.

1. Verify source receipt, current grant, owner and lease under the release ordering boundary.
2. Make withdrawal and the right to start contend on the same generation.

**Acceptance criteria** · Stop first yields zero starts. Dispatch first yields one tracked attempt requiring cancellation.

**Test plan** · Force stop first and then dispatch first with a controlled barrier. Add the case to `rust/session-warp/tests/warp_fx.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_fx`.

**Tip** · Do not check permission and later launch in unrelated queue turns. [Design](../docs/topics/workspace/external-effects.md) · [Source](../audit/warp-playback.md)

**Definition of done** · Both schedules with counts. Record the passing case name and observed result. Confirm the case ran.

### FX-03

**Introduce a single adapter release port** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FX-02](#fx-02), [IO-07](#io-07). Keep production release disabled until the resource-specific ordering and revocation tests pass.

**In scope** · Introduce a single adapter release port in `src/warp/release.ts`.

**Out of scope** · Connecting domain adapters.

1. Require a claimed ticket and exact target at the adapter edge.
2. Recheck generation at release and return typed sent, denied or uncertain evidence.

**Acceptance criteria** · No stale or mismatched call reaches the counting target.

**Test plan** · Invalidate between queue and release. Present a ticket to the wrong adapter. Add the case to `test/warp/fx.test.mjs`. Run `npm run build:ui && node --test test/warp/fx.test.mjs`.

**Tip** · Separate the right to release from a report that release happened. [Design](../docs/topics/workspace/external-effects.md) · [Source](../audit/warp-playback.md)

**Definition of done** · Counting adapter contract. Record the passing case name and observed result. Confirm the case ran.

### FX-04

**Order per-attempt observations** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [FX-01](#fx-01), [EV-09](#ev-09).

**In scope** · Order per-attempt observations in `rust/session-warp/src/result.rs`.

**Out of scope** · Closing the whole session.

1. Map acknowledgment, started, progress and terminal outcomes to distinct phases.
2. Correlate late evidence to its originating attempt without reviving output.

**Acceptance criteria** · No phase regresses or changes the new owner’s view.

**Test plan** · Deliver completion before progress, then conflicting completion under a new owner. Add the case to `rust/session-warp/tests/warp_fx.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_fx`.

**Tip** · Allow unknown coverage when a backend lacks progress. [Design](../docs/topics/workspace/external-effects.md) · [Source](../audit/warp-playback.md)

**Definition of done** · Phase and evidence assertions. Record the passing case name and observed result. Confirm the case ran.

### FX-05

**Propagate cancellation to dependents** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FX-02](#fx-02), [FX-04](#fx-04).

**In scope** · Propagate cancellation to dependents in `rust/session-warp/src/cancellation.rs`.

**Out of scope** · Canceling unrelated speakers.

1. Traverse bounded child edges of the selected work and invalidate unreleased starts.
2. Issue one stop per released child and retain late completion as evidence.

**Acceptance criteria** · Only the released child receives stop. The sibling stays usable.

**Test plan** · Cancel a turn with two children and a sibling. Repeat cancel and deliver old success. Add the case to `rust/session-warp/tests/warp_fx.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_fx`.

**Tip** · Derive cancellation from committed causal links. [Design](../docs/topics/workspace/external-effects.md) · [Source](../audit/warp-playback.md)

**Definition of done** · Child dispositions and stop IDs. Record the passing case name and observed result. Confirm the case ran.

### FX-06

**Hold uncertain dispatch after restart** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FX-03](#fx-03), [FX-04](#fx-04), [SES-07](#ses-07).

**In scope** · Hold uncertain dispatch after restart in `rust/session-warp/src/reconciliation.rs`.

**Out of scope** · Blind retry or automatic compensation.

1. Classify unclaimed, claimed and acknowledged attempts against the latest registry on reopen.
2. Allow explicit status lookup or a verified idempotent retry. Hold other uncertain work.

**Acceptance criteria** · No duplicate release. A claim without evidence stays visibly uncertain.

**Test plan** · Crash before claim, after claim and after acknowledgment. Reopen twice. Add the case to `rust/session-warp/tests/warp_fx.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_fx`.

**Tip** · A lost process handle says nothing about target execution. [Design](../docs/topics/workspace/external-effects.md) · [Source](../audit/warp-playback.md)

**Definition of done** · Crash point and dispatch count table. Record the passing case name and observed result. Confirm the case ran.

### FX-07

**Provide emergency shutdown** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FX-03](#fx-03), [FX-05](#fx-05).

**In scope** · Provide emergency shutdown in `src/desk-terminal.ts`.

**Out of scope** · Starting anything during storage failure.

1. Retain only halt and close handles outside the normal release route.
2. On failed persistence halt active devices, block starts and request reconciliation after recovery.

**Acceptance criteria** · The resource is halted and no success is invented. New start stays blocked.

**Test plan** · Fail the stop commit while a counting player runs. Send play again. Add the case to `test/warp/fx.test.mjs`. Run `npm run build:ui && node --test test/warp/fx.test.mjs`.

**Tip** · Never convert the safety interlock into an alternate command path. [Design](../docs/topics/workspace/external-effects.md) · [Source](../src/desk-terminal.ts)

**Definition of done** · Storage-loss and recovery trace. Record the passing case name and observed result. Confirm the case ran.

### FX-08

**Gate real adapters during replay** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [FX-03](#fx-03).

**In scope** · Gate real adapters during replay in `src/warp/release.ts`.

**Out of scope** · Implementing the replay engine.

1. Select a disconnected adapter set for inspect, reproduce and offline fork.
2. Reject accidental device or network requests before constructing a live client.

**Acceptance criteria** · Factory calls and real dispatches are zero in every mode.

**Test plan** · Use a factory that fails on creation and feed each non-live mode a recorded claim. Add the case to `test/warp/fx.test.mjs`. Run `npm run build:ui && node --test test/warp/fx.test.mjs`.

**Tip** · Block constructors as well as methods. [Design](../docs/topics/workspace/external-effects.md) · [Source](../audit/warp-playback.md)

**Definition of done** · Mode-by-mode call counts. Record the passing case name and observed result. Confirm the case ran.

## Work on time, randomness and deadlines

Use integer elapsed milliseconds for relative timers. Wall clock labels cannot advance work.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#timers-and-cancellation) · Migration rows 2

[`src/group-chat.ts`](../src/group-chat.ts) · [`src/desk-app.ts`](../src/desk-app.ts) · [`test/group-chat.test.mjs`](../test/group-chat.test.mjs)

**Related Desk issues** · [#41](https://github.com/flyingrobots/desk/issues/41) · [#115](https://github.com/flyingrobots/desk/issues/115)

### CLK-01

**Admit monotonic samples** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-03](#ev-03), [SES-01](#ses-01).

**In scope** · Admit monotonic samples in `rust/session-warp/src/clock.rs`.

**Out of scope** · OS timer creation.

1. Store clock epoch, monotonic sample, logical time and optional UTC label separately.
2. Advance by nonnegative elapsed delta and reject unexplained epoch changes.

**Acceptance criteria** · Logical time advances exactly 50 ms once.

**Test plan** · Move UTC back a day while monotonic advances 50 ms. Deliver an older sample. Add the case to `rust/session-warp/tests/warp_clk.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_clk`.

**Tip** · Keep the initial sample as an anchor. [Design](../docs/topics/workspace/warp-runtime.md#timers-and-cancellation) · [Source](../src/group-chat.ts)

**Definition of done** · Clock conversion vectors. Record the passing case name and observed result. Confirm the case ran.

### CLK-02

**Replace and consume deadlines** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CLK-01](#clk-01).

**In scope** · Replace and consume deadlines in `rust/session-warp/src/deadline.rs`.

**Out of scope** · Host scheduling.

1. Key deadlines by owner, resource, purpose and generation.
2. Rewrite arm, replace, cancel and consume with a current basis check.

**Acceptance criteria** · Only generation two fires once at 3500.

**Test plan** · Arm at 100 due 2100, replace at 1500 due 3500, wake at both times twice. Add the case to `rust/session-warp/tests/warp_clk.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_clk`.

**Tip** · Compare integer times inclusively at the boundary. [Design](../docs/topics/workspace/warp-runtime.md#timers-and-cancellation) · [Source](../src/group-chat.ts)

**Definition of done** · Deadline state sequence. Record the passing case name and observed result. Confirm the case ran.

### CLK-03

**Order simultaneous inputs** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [CLK-02](#clk-02).

**In scope** · Order simultaneous inputs in `rust/session-warp/src/ordering.rs`.

**Out of scope** · Changing observed order across batches.

1. Admit a batch in a stable order with revocation and explicit controls ahead of automatic sends.
2. Resolve remaining due entries by due time then stable ID and recheck validity.

**Acceptance criteria** · One action wins per resource and committed earlier batches stay final.

**Test plan** · Reverse arrival order for Enter and idle within one batch. Repeat with two separate batches. Add the case to `rust/session-warp/tests/warp_clk.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_clk`.

**Tip** · Record batch membership with the trace. [Design](../docs/topics/workspace/warp-runtime.md#timers-and-cancellation) · [Source](../src/group-chat.ts)

**Definition of done** · Ordering permutation assertions. Record the passing case name and observed result. Confirm the case ran.

### CLK-04

**Record deterministic choices** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-03](#ev-03).

**In scope** · Record deterministic choices in `rust/session-warp/src/choices.rs`.

**Out of scope** · Replacing the random generator globally.

1. Identify each external draw by purpose, source revision and occurrence.
2. Retain the exact draw or derive from a pinned seed and draw index.

**Acceptance criteria** · Matched values repeat. Missing external input halts the computation.

**Test plan** · Request two draws then replay in order and request an extra unmatched draw. Add the case to `rust/session-warp/tests/warp_clk.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_clk`.

**Tip** · Do not consume a random draw for a skipped frame. [Design](../docs/topics/workspace/warp-runtime.md#timers-and-cancellation) · [Source](../src/group-chat.ts)

**Definition of done** · Seed and missing-input case. Record the passing case name and observed result. Confirm the case ran.

### CLK-05

**Connect a frame-independent wake source** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CLK-03](#clk-03), [FX-03](#fx-03).

**In scope** · Connect a frame-independent wake source in `src/warp/wake.ts`.

**Out of scope** · Per-feature timeout policy.

1. Subscribe to the earliest committed due time and arm one revocable wake request.
2. Send measured observations even with rendering disabled. Invalidate replaced wake IDs.

**Acceptance criteria** · Graph deadlines fire in the same order as with continuous rendering.

**Test plan** · Advance a controllable clock with zero frames, delayed wake and a duplicate wake. Add the case to `test/warp/clk.test.mjs`. Run `npm run build:ui && node --test test/warp/clk.test.mjs`.

**Tip** · Use VirtualScheduler as a behavioral reference and avoid sleeps. [Design](../docs/topics/workspace/warp-runtime.md#timers-and-cancellation) · [Source](../src/group-chat.ts)

**Definition of done** · Headless and rendered wake traces. Record the passing case name and observed result. Confirm the case ran.

### CLK-06

**Rebase time after recovery** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [CLK-02](#clk-02), [SES-07](#ses-07).

**In scope** · Rebase time after recovery in `rust/session-warp/src/clock.rs`.

**Out of scope** · Assuming time away means consent to send.

1. Record remaining durations at suspension and fence the previous clock epoch.
2. Anchor surviving turn deadlines to trusted elapsed evidence and hold ambiguous automatic work.

**Acceptance criteria** · No draft sends. Only a verified surviving deadline can resume.

**Test plan** · Resume after an hour away with a pending draft and turn. Try an old wake. Add the case to `rust/session-warp/tests/warp_clk.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_clk`.

**Tip** · Leave uncertain time explicit when changing hosts. [Design](../docs/topics/workspace/warp-runtime.md#timers-and-cancellation) · [Source](../src/group-chat.ts)

**Definition of done** · Old and new clock epochs. Record the passing case name and observed result. Confirm the case ran.

## Work on workspace focus, input and navigation

Treat selection, focus, visibility and modality as independent. Test the i → F2 → Escape example in the UI design.

**Start here** · [Design](../docs/topics/workspace/ui-state-machine.md) · Migration rows 3

[`src/domain/desk-state-stack.ts`](../src/domain/desk-state-stack.ts) · [`src/ui/view-focus.ts`](../src/ui/view-focus.ts) · [`src/ui/desk-commands.ts`](../src/ui/desk-commands.ts) · [`src/ui/debug-palette.ts`](../src/ui/debug-palette.ts) · [`test/launch-flow.test.mjs`](../test/launch-flow.test.mjs)

**Related Desk issues** · [#71](https://github.com/flyingrobots/desk/issues/71) · [#100](https://github.com/flyingrobots/desk/issues/100) · [#124](https://github.com/flyingrobots/desk/issues/124)

### UI-01

**Create workspace readback** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [SES-02](#ses-02).

**In scope** · Create workspace readback in `rust/session-warp/src/workspace.rs`.

**Out of scope** · Painting or opening drawers.

1. Create Main and a base destination with stable surface instance IDs.
2. Project visible surfaces, focus ring, modal stack and routing revision.

**Acceptance criteria** · New instance differs and the ring contains only eligible IDs.

**Test plan** · Open two drawers, retire one and reopen it. Add the case to `rust/session-warp/tests/warp_ui.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ui`.

**Tip** · Use one graph worldline for workspace and lifecycle. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Initial and reopened projections. Record the passing case name and observed result. Confirm the case ran.

### UI-02

**Normalize terminal events** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-03](#ev-03), [UI-01](#ui-01), [IO-06](#io-06).

**In scope** · Normalize terminal events in `src/ui/terminal-keys.ts`.

**Out of scope** · Choosing the winning target in the adapter.

1. Capture key, modifiers, paste, pointer and resize as separate variants.
2. Attach event ID, owner, routing basis and presented layout when relevant.

**Acceptance criteria** · One paste remains one insertion. No key sequence is synthesized.

**Test plan** · Send a paste containing slash and Escape text and a shifted printable key. Add the case to `test/warp/ui.test.mjs`. Run `npm run build:ui && node --test test/warp/ui.test.mjs`.

**Tip** · Retain existing terminal normalization for control keys. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Wire examples for each event variant. Record the passing case name and observed result. Confirm the case ran.

### UI-03

**Resolve modal capture first** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [UI-01](#ui-01), [SES-03](#ses-03).

**In scope** · Resolve modal capture first in `rust/session-warp/src/routing.rs`.

**Out of scope** · Mouse hit testing.

1. Route input exclusively to the top modal and reject actions outside its allowlist.
2. Implement dismissal and replacement with a fresh confirmation ID.

**Acceptance criteria** · Draft and lease are unchanged. Only the new modal can consume its choice.

**Test plan** · Open return, paste, replace with quit, deliver the old confirm and dismiss. Add the case to `rust/session-warp/tests/warp_ui.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ui`.

**Tip** · Check capture before global shortcuts. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Modal action trace. Record the passing case name and observed result. Confirm the case ran.

### UI-04

**Restore the previous eligible focus** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [UI-01](#ui-01).

**In scope** · Restore the previous eligible focus in `rust/session-warp/src/focus.rs`.

**Out of scope** · Changing draft text.

1. Implement show, focus, cycle and dismiss by stable instance ID.
2. On retirement remove dead targets and restore the most recent eligible owner or Main.

**Acceptance criteria** · No focus points at a retired surface. Main is the fallback.

**Test plan** · Focus composer, open F2, close the prior owner, press Escape. Add the case to `rust/session-warp/tests/warp_ui.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ui`.

**Tip** · Separate visibility from effective input ownership. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Ring snapshots before and after retirement. Record the passing case name and observed result. Confirm the case ran.

### UI-05

**Version layout and hit regions** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [UI-01](#ui-01).

**In scope** · Version layout and hit regions in `rust/session-warp/src/layout.rs`.

**Out of scope** · Animated hit targets.

1. Store dimensions in cells, coordinate origin, layout revision and ordered hit regions.
2. Select the top eligible region using the presented revision only.

**Acceptance criteria** · One valid target wins. The stale click makes no change.

**Test plan** · Click a border, overlap two regions, then resize and send a previous-frame click. Add the case to `rust/session-warp/tests/warp_ui.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ui`.

**Tip** · Choose half-open bounds and test the last included cell. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Boundary coordinate cases. Record the passing case name and observed result. Confirm the case ran.

### UI-06

**Commit panel request identity** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [UI-04](#ui-04).

**In scope** · Commit panel request identity in `rust/session-warp/src/panels.rs`.

**Out of scope** · Fetching panel data.

1. Allocate a request per instance, subject and generation.
2. Admit only matching responses and preserve selection by stable item ID.

**Acceptance criteria** · B remains visible. Missing selection moves to successor then predecessor.

**Test plan** · Request A, close and reopen as B, answer B then A. Remove selected row. Add the case to `rust/session-warp/tests/warp_ui.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ui`.

**Tip** · Do not key requests solely by panel name. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Selection and request assertions. Record the passing case name and observed result. Confirm the case ran.

### UI-07

**Route workspace keys through readback** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [UI-02](#ui-02), [UI-03](#ui-03), [UI-04](#ui-04), [SES-09](#ses-09).

**In scope** · Route workspace keys through readback in `src/desk-application.ts`.

**Out of scope** · Specialized panel contents.

1. Submit Ctrl+K, F2, F7, F8, Ctrl+L, Ctrl+P and Tab through the scoped route.
2. Apply only returned focus and visibility. Remove direct mutations for migrated bindings.

**Acceptance criteria** · Only the eligible surface changes. Hidden commands cannot fire.

**Test plan** · Open each surface, cycle focus and repeat under a confirmation. Add the case to `test/warp/ui.test.mjs`. Run `npm run build:ui && node --test test/warp/ui.test.mjs`.

**Tip** · Use existing key spellings from workspace controls. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Shortcut-to-owner table in launch tests. Record the passing case name and observed result. Confirm the case ran.

### UI-08

**Wire resize and pointer presentation** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [UI-05](#ui-05), [UI-07](#ui-07), [FX-03](#fx-03).

**In scope** · Wire resize and pointer presentation in `src/desk-app.ts`.

**Out of scope** · Changing terminal layout styles.

1. Render a committed layout under its presentation lease.
2. Report the presented revision and submit clicks with the observed revision.

**Acceptance criteria** · Only the post-paint click selects a row.

**Test plan** · Drop one frame between resize and click, then paint and click again. Add the case to `test/warp/ui.test.mjs`. Run `npm run build:ui && node --test test/warp/ui.test.mjs`.

**Tip** · Rendering and presentation acknowledgment are separate. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Dropped-frame integration trace. Record the passing case name and observed result. Confirm the case ran.

### UI-09

**Restore debug and workspace destinations** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [UI-07](#ui-07).

**In scope** · Restore debug and workspace destinations in `src/ui/debug-palette.ts`.

**Out of scope** · Adding views.

1. Make F5 a capturing picker with graph-owned selection.
2. Commit a destination and dismiss the picker together. Restore the prior view on cancel.

**Acceptance criteria** · Base destination and focused drawer stay independent.

**Test plan** · Select Agent Output, Theme Playground and Synth Stage, then cancel a change. Add the case to `test/warp/ui.test.mjs`. Run `npm run build:ui && node --test test/warp/ui.test.mjs`.

**Tip** · Records is a drawer even when opened through the picker. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/ui/debug-palette.ts)

**Definition of done** · Destination readbacks from the shell. Record the passing case name and observed result. Confirm the case ran.

### UI-10

**Route explicit cancellation** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [UI-07](#ui-07), [FX-05](#fx-05).

**In scope** · Route explicit cancellation in `src/desk-app.ts`.

**Out of scope** · Treating a request as a completed abort.

1. Translate Ctrl+X into a scoped command naming the current work ID.
2. Render cancellation pending until admitted completion or unknown.

**Acceptance criteria** · One stop request is emitted. Foreign work remains active.

**Test plan** · Cancel twice, then deliver another turn’s completion. Add the case to `test/warp/ui.test.mjs`. Run `npm run build:ui && node --test test/warp/ui.test.mjs`.

**Tip** · Use the target captured with the event. [Design](../docs/topics/workspace/ui-state-machine.md) · [Source](../src/domain/desk-state-stack.ts)

**Definition of done** · Cancellation screenshot text and effect counts. Record the passing case name and observed result. Confirm the case ran.

### UI-11

**Project Backstage activity for Chat** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BRAID-05](#braid-05), [BRAID-07](#braid-07), [SAY-05](#say-05).

**In scope** · Build a read-only room query scoped to an observer and a cut.

**Out of scope** · Drawing the drawer or starting work.

1. Read visible bid, handoff, read, tool, reply and playback records. Keep floor disposition separate from current activity.
2. Return one row per permitted participant in seat order. Derive timings from admitted samples and label unavailable token usage unknown. Include source references. Filter before computing counts.

**Acceptance criteria** · A passing Kitten can still have a pending read. A queued sentence cannot show as playing.

**Test plan** · Replay pass plus fetch, a missing completion, an expired bid, a delayed player, missing usage and an unauthorized handoff. Compare timings against the recorded clock samples. Compare the rows before and after restart. Add the case to `test/warp/ui.test.mjs`. Run `npm run build:ui && node --test test/warp/ui.test.mjs`.

**Tip** · Derive activity from receipts. Leave gaps unknown. [Design](../docs/topics/workspace/kitten-turns.md#backstage-inside-chat) · [Source](../src/ui/chat-drawer.ts)

**Definition of done** · Save the ordered, disclosure-checked rows from both runs. Record the passing case and observed result.

### UI-12

**Open Backstage inside the Chat drawer** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [UI-11](#ui-11), [UI-08](#ui-08), [HIST-08](#hist-08).

**In scope** · Project live and pinned modes inside the existing Chat surface.

**Out of scope** · Changing prompt timing or the Records drawer.

1. Route b only from the focused Chat list and map a click on Backstage to the same intent. Preserve draft, cursor and scroll anchor.
2. Render the activity alongside the selected line when space permits and inline below it otherwise. Keep a pinned cut until End resumes live updates.

**Acceptance criteria** · A newer speaker never steals pinned focus. Escape restores Chat. Typing b still inserts text in the composer.

**Test plan** · Exercise keyboard and click entry, resize across the split, arrive late with an old page, receive a live message, resume and close. Add the case to `test/warp/ui.test.mjs`. Run `npm run build:ui && node --test test/warp/ui.test.mjs`.

**Tip** · Use the measured workspace width after neighboring panels are laid out. [Design](../docs/topics/workspace/kitten-turns.md#backstage-inside-chat) · [Source](../src/ui/chat-drawer.ts)

**Definition of done** · Compare wide and narrow terminal output and the restored UI readback. Record the passing case and observed result.

### UI-13

**Trace a Chat line to the floor decision** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [UI-12](#ui-12), [REW-09](#rew-09).

**In scope** · Connect the selected message and Kitten to authorized causal evidence.

**Out of scope** · Implicit seek, playback, fork or provider release.

1. Resolve the selected line’s exact publication and observation edges. Explain a direct request, scored award or missing evidence truthfully.
2. Allow explicit navigation to the floor inspector. Keep selection, evidence drill-down and rewind as distinct intents.

**Acceptance criteria** · Browsing history leaves the active room head untouched and calls no live adapter.

**Test plan** · Compare two identical replies with different bid parents. Hide one parent and verify no leaked counts or snippets. Press Escape through the layers. Add the case to `test/warp/ui.test.mjs`. Run `npm run build:ui && node --test test/warp/ui.test.mjs`.

**Tip** · Join on receipt identities. Equal text and equal tick numbers can occur on multiple branches. [Design](../docs/topics/workspace/kitten-turns.md#backstage-inside-chat) · [Source](../src/ui/chat-drawer.ts)

**Definition of done** · Show each line resolves its own cause with zero fresh effects. Record the passing case and observed result.

## Work on decisions and listening experiments

These are planning deliverables. Produce the requested decision material, including alternatives and unresolved choices. Do not implement these ideas, mark them approved, edit issues or start a merge as part of these tasks.

**Start here** · [Design](../docs/topics/workspace/music-studio.md#three-related-listening-proposals) · Migration rows 14, 15

[`docs/rfcs/0017-listen-to-a-counterfactual.md`](../docs/rfcs/0017-listen-to-a-counterfactual.md) · [`src/ui/settings.ts`](../src/ui/settings.ts) · [`src/ui/agent-output.ts`](../src/ui/agent-output.ts)

**Related Desk issues** · [#120](https://github.com/flyingrobots/desk/issues/120) · [#122](https://github.com/flyingrobots/desk/issues/122) · [#138](https://github.com/flyingrobots/desk/issues/138) · [#65](https://github.com/flyingrobots/desk/issues/65) · [#103](https://github.com/flyingrobots/desk/issues/103) · [#142](https://github.com/flyingrobots/desk/issues/142)

### PLAN-01

**Classify the F2 control inventory** · 65 min · Est. LoC 65 Markdown

**Requires** No earlier checklist task.

**In scope** · Classify the F2 control inventory in `docs/rfcs/warp-settings-ownership.md`.

**Out of scope** · Changing any setting.

1. Compare the 17 rows in #120 against the selected source revision and account for additions separately.
2. Assign graph ownership to every decision and identify the derived presentation for each field.

**Acceptance criteria** · Every row has one owner, an explanation and a test case. Record the open decision status.

**Test plan** · Trace one cosmetic choice and one effectful choice through save, rewind and resume. Run `git diff --check`. Review all changed links and record the conclusion with the checked revision.

**Tip** · Separate authoritative presentation settings from derived pixels. [Design](../docs/topics/workspace/music-studio.md#three-related-listening-proposals) · [Source](../docs/rfcs/0017-listen-to-a-counterfactual.md)

**Definition of done** · Reviewable ADR draft and field count. Include the source references and mark pending human decisions.

### PLAN-02

**Decide the setup boundary** · 45 min · Est. LoC 35 Markdown

**Requires** No earlier checklist task.

**In scope** · Decide the setup boundary in `docs/rfcs/warp-setup.md`.

**Out of scope** · Running uv or installing software.

1. Compare removal, external instructions and a confirmed installer against #122.
2. Specify failure, revocation and receipt behavior for the proposed option and list the rejected options.

**Acceptance criteria** · No proposal permits hidden installation. The human decision is clearly pending.

**Test plan** · Walk through a missing executable, declined consent and late completion. Run `git diff --check`. Review all changed links and record the conclusion with the checked revision.

**Tip** · Keep the default disabled before ratification. [Design](../docs/topics/workspace/music-studio.md#three-related-listening-proposals) · [Source](../docs/rfcs/0017-listen-to-a-counterfactual.md)

**Definition of done** · Decision table and failure walkthrough. Include the source references and mark pending human decisions.

### PLAN-03

**Separate diagnostic presentation** · 45 min · Est. LoC 35 Markdown

**Requires** No earlier checklist task.

**In scope** · Separate diagnostic presentation in `docs/rfcs/warp-stderr.md`.

**Out of scope** · Modifying the live parser.

1. Compare displaying, hiding and explicitly revealing CLI stderr under #138.
2. Define output, history, privacy, narration and tool handling for each channel.

**Acceptance criteria** · No diagnostic becomes speech or an executable control. A reviewer can locate errors.

**Test plan** · Trace mixed stdout, error fragments and a sensitive diagnostic through the proposed UI. Run `git diff --check`. Review all changed links and record the conclusion with the checked revision.

**Tip** · Capture a synthetic marker rather than real credentials. [Design](../docs/topics/workspace/music-studio.md#three-related-listening-proposals) · [Source](../docs/rfcs/0017-listen-to-a-counterfactual.md)

**Definition of done** · ADR draft with channel matrix. Include the source references and mark pending human decisions.

### PLAN-04

**Design accessible blind comparison** · 65 min · Est. LoC 65 Markdown

**Requires** No earlier checklist task.

**In scope** · Design accessible blind comparison in `docs/topics/workspace/music-studio.md`.

**Out of scope** · Building the player or ranking Kittens.

1. Extend the #65 scenario with pinned equal-length takes, common frame cursor and private A/B assignment.
2. Specify keyboard switch, gain matching fallback, focus and screen-reader output before and after reveal.

**Acceptance criteria** · Author identity stays hidden until reveal. Neither take is overwritten.

**Test plan** · Walk a mid-phrase switch with unequal gain, incompatible tempo, silent take and reopened revisions. Run `git diff --check`. Review all changed links and record the conclusion with the checked revision.

**Tip** · Keep this separate from the attributed Changes panel. [Design](../docs/topics/workspace/music-studio.md#three-related-listening-proposals) · [Source](../docs/rfcs/0017-listen-to-a-counterfactual.md)

**Definition of done** · Anonymous UI trace and refusal table. Include the source references and mark pending human decisions.

### PLAN-05

**Specify a Last Bar round** · 65 min · Est. LoC 65 Markdown

**Requires** No earlier checklist task.

**In scope** · Specify a Last Bar round in `docs/topics/workspace/music-studio.md`.

**Out of scope** · Calling a model or storing real participant material.

1. Write the #103 four-handoff input contract and exact visibility of each participant.
2. Document pass, decline reveal, branch, isolation failure and a text-only walkthrough.

**Acceptance criteria** · Allowed handoff data matches. No hidden marker reaches any route. Inadequate isolation is labeled open-book.

**Test plan** · Compare two synthetic openings with the same final bar and different hidden marker strings. Run `git diff --check`. Review all changed links and record the conclusion with the checked revision.

**Tip** · Use symbolic event IDs and durations for the walkthrough. [Design](../docs/topics/workspace/music-studio.md#three-related-listening-proposals) · [Source](../docs/rfcs/0017-listen-to-a-counterfactual.md)

**Definition of done** · Handoff matrix and no-audio path. Include the source references and mark pending human decisions.

### PLAN-06

**Trace the bar-16 intervention** · 65 min · Est. LoC 65 Markdown

**Requires** No earlier checklist task.

**In scope** · Trace the bar-16 intervention in `docs/topics/workspace/music-studio.md`.

**Out of scope** · Changing the reviewed RFC or launching a new performance.

1. Cross-reference #142 to the exact RFC 0017 cut, pre-roll, effect state and pinned inputs.
2. Specify Show change and distinguish a one-mute fork from a new four-bar response.

**Acceptance criteria** · The original prefix and first changed event are independently checkable. Fresh generation is labeled separately.

**Test plan** · Walk a sustained note across 16, a missing history case and offline reopening. Run `git diff --check`. Review all changed links and record the conclusion with the checked revision.

**Tip** · Use #65 for comparing existing takes only. [Design](../docs/topics/workspace/music-studio.md#three-related-listening-proposals) · [Source](../docs/rfcs/0017-listen-to-a-counterfactual.md)

**Definition of done** · Annotated comparison and evidence checklist. Include the source references and mark pending human decisions.

## Work on settings, profiles and capability discovery

Compare #119–122 and the prototype before adding fields. Keep proposal, grant, installation and observed capability as four separate states.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#settings) · Migration rows 14

[`src/ui/settings.ts`](../src/ui/settings.ts) · [`src/kittens.ts`](../src/kittens.ts) · [`src/node-agents.ts`](../src/node-agents.ts) · [`test/settings.test.mjs`](../test/settings.test.mjs) · [`docs/rfcs/adr-agent-capability-discovery.md`](../docs/rfcs/adr-agent-capability-discovery.md)

**Related Desk issues** · [#36](https://github.com/flyingrobots/desk/issues/36) · [#119](https://github.com/flyingrobots/desk/issues/119) · [#120](https://github.com/flyingrobots/desk/issues/120) · [#121](https://github.com/flyingrobots/desk/issues/121) · [#122](https://github.com/flyingrobots/desk/issues/122)

### CFG-01

**Inventory editable fields** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-03](#ev-03).

**In scope** · Inventory editable fields in `src/ui/settings.ts`.

**Out of scope** · Changing saved preferences.

1. List each current control with scope, type, range and default. Mark prototype-only fields separately.
2. Represent the inventory as typed descriptors and assert each visible control has one.

**Acceptance criteria** · No visible field lacks a validator. Unknown keys are rejected.

**Test plan** · Enumerate current panel controls and try a duplicate descriptor and an unknown key. Add the case to `test/warp/cfg.test.mjs`. Run `npm run build:ui && node --test test/warp/cfg.test.mjs`.

**Tip** · Compare the same file at 3541163 for voice and typing options. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/ui/settings.ts)

**Definition of done** · Descriptor coverage test and source list. Record the passing case name and observed result. Confirm the case ran.

### CFG-02

**Resolve layered settings** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-07](#ev-07).

**In scope** · Resolve layered settings in `rust/session-warp/src/settings.rs`.

**Out of scope** · Persistence outside WARP.

1. Resolve project defaults, participant overrides and temporary session overrides in that order.
2. Record source revisions per effective field and cap values by authority.

**Acceptance criteria** · Only allowed values change. Overrides cannot create permissions.

**Test plan** · Overlay a theme, voice and forbidden capability grant. Add the case to `rust/session-warp/tests/warp_cfg.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_cfg`.

**Tip** · Use explicit unset rather than a falsy-value fallback. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/ui/settings.ts)

**Definition of done** · Precedence cases including zero gain. Record the passing case name and observed result. Confirm the case ran.

### CFG-03

**Apply versioned settings drafts** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CFG-02](#cfg-02).

**In scope** · Apply versioned settings drafts in `rust/session-warp/src/settings.rs`.

**Out of scope** · Adapter reconfiguration.

1. Open a draft at the current revision and validate each edited field and cross-field constraint.
2. Commit a valid changed diff atomically, skip no-ops and return conflicts for review.

**Acceptance criteria** · No partial update. A stale editor receives a field-level conflict.

**Test plan** · Save concurrent edits, apply an invalid patch and write the same value twice. Check zero ticks for invalid and repeated values. Add the case to `rust/session-warp/tests/warp_cfg.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_cfg`.

**Tip** · A rebase requires human review. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/ui/settings.ts)

**Definition of done** · Conflicting save fixture. Record the passing case name and observed result. Confirm the case ran.

### CFG-04

**Bind Settings UI to graph drafts** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CFG-01](#cfg-01), [CFG-03](#cfg-03), [UI-07](#ui-07). Obtain the recorded #120 decision before activating changed settings ownership.

**In scope** · Bind Settings UI to graph drafts in `src/ui/settings.ts`.

**Out of scope** · Installer execution.

1. Map open, edit, apply and cancel to graph commands using descriptor keys.
2. Read draft, effective values and conflict details independently.

**Acceptance criteria** · Cancel keeps the committed value. Conflict preserves the edit.

**Test plan** · Use F2 to edit gain to zero, cancel, then save with a stale basis. Add the case to `test/warp/cfg.test.mjs`. Run `npm run build:ui && node --test test/warp/cfg.test.mjs`.

**Tip** · Avoid writing host configuration on every keystroke. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/ui/settings.ts)

**Definition of done** · Panel trace for discard and stale save. Record the passing case name and observed result. Confirm the case ran.

### CFG-05

**Admit Kitten revisions** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-04](#ev-04), [EV-07](#ev-07), [SES-02](#ses-02).

**In scope** · Admit Kitten revisions in `rust/session-warp/src/profiles.rs`.

**Out of scope** · Model enumeration.

1. Bind a participant to a verified identity attachment and profile revision.
2. Reject mismatched project or revision and preserve historical bindings.

**Acceptance criteria** · Old work still references A. Only later work sees B.

**Test plan** · Attach profile A, replace it with B, then replay a previously bound invocation. Add the case to `rust/session-warp/tests/warp_cfg.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_cfg`.

**Tip** · A digest alone cannot provide the old profile bytes. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/ui/settings.ts)

**Definition of done** · Two-revision identity trace. Record the passing case name and observed result. Confirm the case ran.

### CFG-06

**Acquire bounded capability snapshots** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CFG-05](#cfg-05), [FX-03](#fx-03), [FX-04](#fx-04).

**In scope** · Acquire bounded capability snapshots in `src/node-agents.ts`.

**Out of scope** · Auto-install or credential storage.

1. Move one model-list discovery behind a scoped probe with deadline and item cap.
2. Admit provider identity, available models and partial or failed coverage.

**Acceptance criteria** · Only the current allowed page becomes selectable.

**Test plan** · Return two models, an oversized page and a stale reply after profile change. Add the case to `test/warp/cfg.test.mjs`. Run `npm run build:ui && node --test test/warp/cfg.test.mjs`.

**Tip** · Start with the existing openAgents discovery path. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/node-agents.ts)

**Definition of done** · Discovery call counts and observed catalog. Record the passing case name and observed result. Confirm the case ran.

### CFG-07

**Filter the operation catalog** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CFG-05](#cfg-05), [EV-07](#ev-07).

**In scope** · Filter the operation catalog in `rust/session-warp/src/catalog.rs`.

**Out of scope** · Running any listed operation.

1. Intersect installed operations, parser support, caller scope and granted profiles at one cut.
2. Return a bounded catalog with explicit unsupported and unavailable states.

**Acceptance criteria** · No unauthorized tool names or host probes escape during projection.

**Test plan** · Resolve twice for two actors with different grants. Include a withheld tool. Add the case to `rust/session-warp/tests/warp_cfg.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_cfg`.

**Tip** · Reuse the frozen turn catalog across consumers. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/ui/settings.ts)

**Definition of done** · Per-actor projections and zero-effect counters. Record the passing case name and observed result. Confirm the case ran.

### CFG-08

**Share catalog with F6 and prompts** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CFG-06](#cfg-06), [CFG-07](#cfg-07), [UI-06](#ui-06).

**In scope** · Share catalog with F6 and prompts in `src/node-agents.ts`.

**Out of scope** · Changing parser grammar.

1. Pass the same revision to F6 and both agent authoring prompts.
2. Remove static claims for unsupported routes. Generate examples from the selected input shape.

**Acceptance criteria** · All surfaces agree. Discovery from committed data causes zero external calls.

**Test plan** · Compare names and parse the shown examples with one disabled model. Add the case to `test/warp/cfg.test.mjs`. Run `npm run build:ui && node --test test/warp/cfg.test.mjs`.

**Tip** · Compare the active parser rather than just two strings. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/node-agents.ts)

**Definition of done** · Catalog equality and example parser test. Record the passing case name and observed result. Confirm the case ran.

### CFG-09

**Track desired versus effective settings** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CFG-03](#cfg-03), [FX-04](#fx-04), [CLK-02](#clk-02), [CFG-04](#cfg-04).

**In scope** · Track desired versus effective settings in `rust/session-warp/src/apply.rs`.

**Out of scope** · Creating installer packages.

1. On apply emit per-resource intents while retaining last observed effective values.
2. Immediately fence disabled devices and replace affected timing generations.

**Acceptance criteria** · Failed apply stays degraded. No pending draft auto-sends from a preference change.

**Test plan** · Mute during playback, deny a device change and revise idle delay mid-draft. Add the case to `rust/session-warp/tests/warp_cfg.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_cfg`.

**Tip** · Correlate each observation to the desired revision. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/ui/settings.ts)

**Definition of done** · Pending, degraded and applied cases. Record the passing case name and observed result. Confirm the case ran.

### CFG-10

**Require confirmation for setup** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CFG-09](#cfg-09), [SES-03](#ses-03), [FX-03](#fx-03), [CFG-06](#cfg-06). Only implement if #122 explicitly selects a confirmed in-app installer.

**In scope** · Require confirmation for setup in `src/desk-terminal.ts`.

**Out of scope** · Installing a package in tests.

1. Bind a separate confirmation to exact package, target, digest and settings revision.
2. Release only the matching permitted setup attempt and request discovery after completion.

**Acceptance criteria** · Only the matching request starts once. Success alone never marks the package available.

**Test plan** · Use a counting installer with disabled, stale, canceled and accepted requests. Add the case to `test/warp/cfg.test.mjs`. Run `npm run build:ui && node --test test/warp/cfg.test.mjs`.

**Tip** · Panel dismissal cannot erase an already released attempt. [Design](../docs/topics/workspace/warp-runtime.md#settings) · [Source](../src/ui/settings.ts)

**Definition of done** · Setup release matrix and discovery follow-up. Record the passing case name and observed result. Confirm the case ran.

## Work on the promoted WARP room binding

Work in `rust/chat-kernel`, promoted in #168. Verify its interfaces against the live caller before marking the binding complete.

**Start here** · [Design](../docs/topics/workspace/conversation-history.md) · Migration rows 4

[`audit/warp-chat.md`](../audit/warp-chat.md) · [`rust/chat-kernel/src/trusted_host.rs`](../rust/chat-kernel/src/trusted_host.rs) · [`rust/chat-kernel/src/policy.rs`](../rust/chat-kernel/src/policy.rs)

**Related Desk issues** · [#26](https://github.com/flyingrobots/desk/issues/26) · [#141](https://github.com/flyingrobots/desk/issues/141) · [#115](https://github.com/flyingrobots/desk/issues/115)

### ROOM-01

**Verify the promoted kernel surface** · 45 min · Est. LoC 35 Markdown

**Requires** No earlier checklist task. Record the actual promoted source revision. Block subsequent G tasks if the kernel is absent.

**In scope** · Verify the promoted kernel surface in `audit/warp-chat.md`.

**Out of scope** · Merging a branch or porting the kernel.

1. Compare the available promoted revision against the experiment for bootstrap, admission, journal, policy and award APIs.
2. Record exact symbols, package revision and any missing prerequisite in the audit.

**Acceptance criteria** · Every required operation has a verified source or explicit blocker. Kernel edits wait for actual integration.

**Test plan** · Inspect the promoted manifest and run its existing floor scoring suite on an integrated checkout. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test floor_scoring_and_mentions`. Review all changed links and record the conclusion with the checked revision.

**Tip** · Use `git show 19ec19d:rust/chat-kernel/Cargo.toml` to identify the promoted crate. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../audit/warp-chat.md)

**Definition of done** · Revision and baseline test result or precise unavailable dependency. Include the source references and mark pending human decisions.

### ROOM-02

**Open a project-scoped room** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ROOM-01](#room-01), [EV-02](#ev-02).

**In scope** · Open a project-scoped room in `rust/chat-kernel/src/bootstrap.rs`.

**Out of scope** · Creating a different transcript schema.

1. Parameterize bootstrap with admitted project, room, actor list and genesis.
2. Refuse hard-coded demo participants and foreign room references in the workspace path.

**Acceptance criteria** · Their references remain disjoint and cross-binding fails.

**Test plan** · Bootstrap two projects with the same room label and swap one binding. Add the case to `rust/chat-kernel/tests/warp_room.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_room`.

**Tip** · Keep existing demo fixtures valid under their own profile. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../audit/warp-chat.md)

**Definition of done** · Two project isolation cases. Record the passing case name and observed result. Confirm the case ran.

### ROOM-03

**Bind seats from admitted profiles** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [ROOM-02](#room-02), [CFG-05](#cfg-05).

**In scope** · Bind seats from admitted profiles in `rust/chat-kernel/src/admission.rs`.

**Out of scope** · Changing bid scores.

1. Map one configured participant revision to one stable seat.
2. Reject duplicate seat IDs and unavailable identities before committing the roster.

**Acceptance criteria** · The eligible snapshot contains exactly the verified roster.

**Test plan** · Use two real profile fixtures, duplicate a seat and retire one identity. Add the case to `rust/chat-kernel/tests/warp_room.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_room`.

**Tip** · Keep ordering explicit before computing a tie. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../audit/warp-chat.md)

**Definition of done** · Roster order and invalid seat cases. Record the passing case name and observed result. Confirm the case ran.

### ROOM-04

**Version the fast floor policy** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [ROOM-02](#room-02).

**In scope** · Version the fast floor policy in `rust/chat-kernel/src/policy.rs`.

**Out of scope** · Changing draft timing or other profiles.

1. Add a named Chat policy with no post-submit delay or jitter. Bound parallel preparations at 30 seconds. Allow an earlier award on the first qualifying answer. Return control to the human after one open reply.
2. Bind the policy identity to the opening room receipt.

**Acceptance criteria** · The new profile opens immediately and historical policy bytes remain reproducible.

**Test plan** · Run a post at time zero under the new and old profiles. Check each deadline. Add the case to `rust/chat-kernel/tests/warp_room.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_room`.

**Tip** · Keep optional keyboard idle submission outside room policy. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../audit/warp-chat.md)

**Definition of done** · Policy vector and legacy comparison. Record the passing case name and observed result. Confirm the case ran.

### ROOM-05

**Persist a room receipt chain** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [ROOM-02](#room-02), [IO-02](#io-02).

**In scope** · Persist a room receipt chain in `rust/session-warp/src/room_store.rs`.

**Out of scope** · Editing the project journal format.

1. Wrap admitted room records with a typed room origin and preceding verified root.
2. Reuse the journal framing and verify the restored room against its own kernel on reopen.

**Acceptance criteria** · Clean roots match. Corruption holds the room unavailable.

**Test plan** · Append a post and a bid, reopen, then substitute a record from another room. Add the case to `rust/session-warp/tests/warp_room.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_room`.

**Tip** · Use the promoted trusted host as admission authority. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../audit/warp-chat.md)

**Definition of done** · Room journal restart fixture. Record the passing case name and observed result. Confirm the case ran.

### ROOM-06

**Publish the room reference safely** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ROOM-05](#room-05), [IO-03](#io-03), [SES-02](#ses-02).

**In scope** · Publish the room reference safely in `rust/session-warp/src/transfer.rs`.

**Out of scope** · Simulating an atomic cross-graph commit.

1. Keep a pending receipt transfer until the session verifies its referenced room commit.
2. Reconcile interrupted publication by immutable command ID before new room dispatch.

**Acceptance criteria** · The session advances once and the room has one post.

**Test plan** · Crash after room commit and before session update. Recover twice. Add the case to `rust/session-warp/tests/warp_room.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_room`.

**Tip** · Do not compare cursor numbers across graphs. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../audit/warp-chat.md)

**Definition of done** · Two-store crash schedule. Record the passing case name and observed result. Confirm the case ran.

### ROOM-07

**Expose the room through the worker** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [ROOM-03](#room-03), [ROOM-04](#room-04), [ROOM-06](#room-06), [IO-07](#io-07).

**In scope** · Expose the room through the worker in `src/warp/session-client.ts`.

**Out of scope** · Switching the live winner path.

1. Expose bootstrap and one read through the typed worker protocol using the promoted room binding.
2. Verify policy, roster, cut and receipt in returned data. Disable the route on missing kernel.

**Acceptance criteria** · One verified room opens or a visible refusal occurs with no local controller.

**Test plan** · Start a real application fixture with a bound room and repeat with an unavailable kernel. Add the case to `test/warp/room.test.mjs`. Run `npm run build:ui && node --test test/warp/room.test.mjs`.

**Tip** · Register the matching Rust request variants in the worker as needed. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../audit/warp-chat.md)

**Definition of done** · Worker round-trip and no-fallback proof. Record the passing case name and observed result. Confirm the case ran.

## Work on composer, typing and prompt submission

Reuse existing draft receipts and the room HumanPost operation. The 500 ms typing behavior in older audit traces is historical. The target keyboard delay is 2,000 ms.

**Start here** · [Design](../docs/topics/workspace/prompt-submission.md) · Migration rows 5

[`src/echo-draft-engine.ts`](../src/echo-draft-engine.ts) · [`src/open-draft-engine.ts`](../src/open-draft-engine.ts) · [`src/desk-engine.ts`](../src/desk-engine.ts) · [`experiments/echo-draft/src/lib.rs`](../experiments/echo-draft/src/lib.rs) · [`test/prompt.test.mjs`](../test/prompt.test.mjs)

**Related Desk issues** · [#108](https://github.com/flyingrobots/desk/issues/108) · [#109](https://github.com/flyingrobots/desk/issues/109) · [#110](https://github.com/flyingrobots/desk/issues/110) · [#113](https://github.com/flyingrobots/desk/issues/113) · [#100](https://github.com/flyingrobots/desk/issues/100)

### POST-01

**Bind the editable draft basis** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [UI-01](#ui-01), [EV-04](#ev-04).

**In scope** · Bind the editable draft basis in `rust/session-warp/src/composer.rs`.

**Out of scope** · Copying a second authoritative text buffer.

1. Attach a verified draft revision, length, cursor, selection and instance to Main.
2. Validate cursor boundaries and carry the expected predecessor across consecutive edits.

**Acceptance criteria** · Only valid ranges on the selected draft survive.

**Test plan** · Insert an emoji, edit beside it and submit an obsolete selection. Add the case to `rust/session-warp/tests/warp_post.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_post`.

**Tip** · Match the draft engine’s offset convention at the adapter boundary. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/echo-draft-engine.ts)

**Definition of done** · Unicode cursor and stale basis tests. Record the passing case name and observed result. Confirm the case ran.

### POST-02

**Connect typing and paste to Echo** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [POST-01](#post-01), [UI-02](#ui-02), [UI-07](#ui-07).

**In scope** · Connect typing and paste to Echo in `src/echo-draft-engine.ts`.

**Out of scope** · Sending content.

1. Forward normal edits and one bounded paste through the draft owner and publish verified basis changes.
2. Preserve Shift+Enter and Ctrl+O newline handling. Report unavailable Echo without a silent fallback.

**Acceptance criteria** · Text is exact. No tool or submit event fires.

**Test plan** · Type a tilde, paste slash text and add a newline in a single composer. Add the case to `test/warp/post.test.mjs`. Run `npm run build:ui && node --test test/warp/post.test.mjs`.

**Tip** · Test a dropped draft notification against explicit readback. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/echo-draft-engine.ts)

**Definition of done** · Composer readback and zero post count. Record the passing case name and observed result. Confirm the case ran.

### POST-03

**Arm idle send only on edits** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [POST-01](#post-01), [CLK-02](#clk-02), [UI-04](#ui-04).

**In scope** · Arm idle send only on edits in `rust/session-warp/src/idle.rs`.

**Out of scope** · Voice endpoint detection.

1. Schedule a 2000 ms deadline on a nonblank accepted edit with matching focus only if the graph records that the user enabled auto-send.
2. Cancel on a new edit, empty content, blur, modal, Escape, suspension or disabling auto-send.

**Acceptance criteria** · Only the final eligible wake can request send. Refocus alone never rearms.

**Test plan** · Under the default policy, edit and pause for 3500 ms. Expect no wake and an unsent draft. Enable auto-send and verify that the toggle alone schedules nothing. Edit at 0 and 1500 ms. Wake at 2000, 3499 and 3500 ms. Repeat with a modal and with auto-send disabled before the final wake. Add the case to `rust/session-warp/tests/warp_post.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_post`.

**Tip** · Navigation must not reset or create an edit. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/echo-draft-engine.ts)

**Definition of done** · Deadline and focus matrix. Record the passing case name and observed result. Confirm the case ran.

### POST-04

**Consume one send source** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [POST-03](#post-03), [CLK-03](#clk-03), [EV-06](#ev-06).

**In scope** · Consume one send source in `rust/session-warp/src/submission.rs`.

**Out of scope** · Delivering a room message.

1. Freeze content, author, source, draft revision and policy into a stable submission ID.
2. Let Enter and idle consume the same revision once. Refuse blank or closed composer events.

**Acceptance criteria** · One immutable send exists. The same words on a later edit get a different ID.

**Test plan** · Interleave Enter with an exact-deadline wake and repeat Enter after dismissal. Add the case to `rust/session-warp/tests/warp_post.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_post`.

**Tip** · Use the revision as part of identity rather than just the text. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/echo-draft-engine.ts)

**Definition of done** · One-send race proof. Record the passing case name and observed result. Confirm the case ran.

### POST-05

**Admit HumanPost through the room** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [POST-04](#post-04), [ROOM-03](#room-03), [ROOM-06](#room-06).

**In scope** · Admit HumanPost through the room in `rust/chat-kernel/src/admission.rs`.

**Out of scope** · Starting bids or TTS.

1. Validate actor, project, room, content limit and immutable submission key.
2. Invoke the existing human post rule and return message ID, epoch and receipt for identical retries.

**Acceptance criteria** · One message is stored. Altered reuse is refused.

**Test plan** · Post once, repeat after a later room change and reuse the key with changed text. Add the case to `rust/chat-kernel/tests/warp_post.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_post`.

**Tip** · Inspect the admission layer where submission identity already exists. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/echo-draft-engine.ts)

**Definition of done** · Real kernel retry and conflict tests. Record the passing case name and observed result. Confirm the case ran.

### POST-06

**Settle the pending composer** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [POST-05](#post-05), [POST-02](#post-02), [ROOM-07](#room-07).

**In scope** · Settle the pending composer in `src/desk-app.ts`.

**Out of scope** · Changing arbitration policy.

1. Close editing on accepted send intent while retaining recoverable content.
2. Clear only the matching revision on acknowledgment. Restore rejected text or offer it beside newer edits.

**Acceptance criteria** · No newer edits disappear and no duplicate message is posted.

**Test plan** · Lose one reply, type a newer draft and return the old receipt. Repeat with refusal. Add the case to `test/warp/post.test.mjs`. Run `npm run build:ui && node --test test/warp/post.test.mjs`.

**Tip** · Query by submission ID before retry. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/echo-draft-engine.ts)

**Definition of done** · Lost-ack and refusal UI traces. Record the passing case name and observed result. Confirm the case ran.

### POST-07

**Remove the second send path** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [POST-06](#post-06), [CLK-05](#clk-05), [UI-03](#ui-03).

**In scope** · Remove the second send path in `src/open-draft-engine.ts`.

**Out of scope** · Deleting the separate experimental demo.

1. Bind Enter, idle and explicit review to the single admitted submission route in the application.
2. Disconnect the migrated route from the legacy prompt queue and direct calls on record failure.

**Acceptance criteria** · Each valid gesture posts once. A failed commit produces zero room or provider actions.

**Test plan** · Exercise i, edit, wait, reopen and press Enter. Fail a graph commit in a second run. Add the case to `test/warp/post.test.mjs`. Run `npm run build:ui && node --test test/warp/post.test.mjs`.

**Tip** · Count both the pilot callback and the room port. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/open-draft-engine.ts)

**Definition of done** · Application trace with legacy writer disabled. Record the passing case name and observed result. Confirm the case ran.

## Work on conversation, import and context

Coordinate with #114 and #22. Keep JSONL import opt-in and isolated from new room activity. Search and the drawer use the same authorized projection.

**Start here** · [Design](../docs/topics/workspace/conversation-history.md) · Migration rows 4, 6, 12

[`src/node-chat.ts`](../src/node-chat.ts) · [`src/node-agents.ts`](../src/node-agents.ts) · [`src/ui/chat-drawer.ts`](../src/ui/chat-drawer.ts) · [`rust/chat-kernel/src/room_view.rs`](../rust/chat-kernel/src/room_view.rs) · [`test/chat-tools.test.mjs`](../test/chat-tools.test.mjs)

**Related Desk issues** · [#22](https://github.com/flyingrobots/desk/issues/22) · [#26](https://github.com/flyingrobots/desk/issues/26) · [#107](https://github.com/flyingrobots/desk/issues/107) · [#114](https://github.com/flyingrobots/desk/issues/114)

### HIST-01

**Add turn and reply provenance** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [POST-05](#post-05).

**In scope** · Add turn and reply provenance in `rust/chat-kernel/src/cbor_atoms.rs`.

**Out of scope** · Reordering published messages.

1. Extend versioned message data with turn, display and spoken references, originating invocation and disposition.
2. Write explicit parent links for reply and handoff. Preserve missing legacy parents as unknown.

**Acceptance criteria** · Three messages preserve sequence and point to the expected causes.

**Test plan** · Append human, reply and handoff, then inspect head, tail and predecessor links. Add the case to `rust/chat-kernel/tests/warp_hist.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_hist`.

**Tip** · Use a new schema revision so old payloads still decode. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-chat.ts)

**Definition of done** · Round-trip transcript with parent checks. Record the passing case name and observed result. Confirm the case ran.

### HIST-02

**Create visible inbox deliveries** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [HIST-01](#hist-01), [EV-07](#ev-07).

**In scope** · Create visible inbox deliveries in `rust/chat-kernel/src/admission.rs`.

**Out of scope** · Prompt formatting.

1. Attach recipient delivery edges when a message is admitted.
2. Exclude denied participants and record passes as invocation outcomes without new text.

**Acceptance criteria** · Only A has a delivery and exactly one human message remains.

**Test plan** · Publish a private turn to A and make every eligible agent pass. Add the case to `rust/chat-kernel/tests/warp_hist.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_hist`.

**Tip** · Keep the inbox cursor distinct from the transcript tail. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-chat.ts)

**Definition of done** · Visibility counts and all-pass restart case. Record the passing case name and observed result. Confirm the case ran.

### HIST-03

**Select a bounded context window** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [HIST-02](#hist-02).

**In scope** · Select a bounded context window in `rust/chat-kernel/src/room_view.rs`.

**Out of scope** · Calling the provider.

1. Filter by grant before traversal. Reuse the latest 15 visible messages and one authorized direct origin.
2. Pin a per-participant policy revision. Enforce count, depth and byte budgets before exposing content.

**Acceptance criteria** · A gets 12 once plus 26–40 if they fit. B gets no evidence of 12. Oversize blocks delivery.

**Test plan** · Publish 40 messages with a mention at 12. Hide 12 from B. Try a trigger larger than budget. Add the case to `rust/chat-kernel/tests/warp_hist.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_hist`.

**Tip** · Reserve space for the trigger first. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-chat.ts)

**Definition of done** · Ordered IDs and omission categories. Record the passing case name and observed result. Confirm the case ran.

### HIST-04

**Seal a prompt observation** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [HIST-03](#hist-03), [EV-04](#ev-04), [CFG-07](#cfg-07).

**In scope** · Seal a prompt observation in `rust/chat-kernel/src/observation.rs`.

**Out of scope** · Marking a provider delivery.

1. Bind selected IDs, permitted omissions, actor revision, catalog, cut and retrievable prompt bytes to one invocation.
2. Advance the inbox cursor only after the observation commits.

**Acceptance criteria** · The old prompt remains byte-identical. The failed write cannot advance the cursor.

**Test plan** · Append message 41 after selection, change policy and fail a later observation write. Add the case to `rust/chat-kernel/tests/warp_hist.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_hist`.

**Tip** · Keep delivery acknowledgment separate from assembly. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-chat.ts)

**Definition of done** · Prompt digest and cursor comparison. Record the passing case name and observed result. Confirm the case ran.

### HIST-05

**Freeze an import prefix** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ROOM-05](#room-05), [EV-04](#ev-04), [FX-03](#fx-03).

**In scope** · Freeze an import prefix in `src/node-chat.ts`.

**Out of scope** · Automatic startup import or deleting JSONL.

1. Require a selected project, room and quiescent legacy writer. Capture byte length, source ID, bytes and digest.
2. Bind a checkpoint to this exact prefix and reject a changed or mismatched source.

**Acceptance criteria** · The suffix is excluded. The changed prefix cannot resume the import.

**Test plan** · Freeze a temporary multi-byte log, append a suffix, then modify one earlier byte. Add the case to `test/warp/hist.test.mjs`. Run `npm run build:ui && node --test test/warp/hist.test.mjs`.

**Tip** · Count bytes rather than JavaScript string length. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-chat.ts)

**Definition of done** · Immutable prefix and mismatch result. Record the passing case name and observed result. Confirm the case ran.

### HIST-06

**Import one recoverable batch** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [HIST-05](#hist-05), [HIST-01](#hist-01).

**In scope** · Import one recoverable batch in `rust/session-warp/src/import.rs`.

**Out of scope** · Guessing causal parents.

1. Map a bounded page of legacy records to room entries keyed by source and byte offset.
2. Quarantine malformed records and advance a durable checkpoint only through settled offsets.

**Acceptance criteria** · Exactly two valid messages survive with original offsets and one quarantine record.

**Test plan** · Import valid, malformed, valid. Crash after posting the last entry and retry. Add the case to `rust/session-warp/tests/warp_hist.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_hist`.

**Tip** · Use the transfer retry key across the checkpoint gap. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-chat.ts)

**Definition of done** · Batch restart and quarantine assertions. Record the passing case name and observed result. Confirm the case ran.

### HIST-07

**Implement authorized search pages** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [HIST-02](#hist-02).

**In scope** · Implement authorized search pages in `rust/chat-kernel/src/room_view.rs`.

**Out of scope** · A persistent full-text index.

1. Apply actor visibility, search filter, stable ordering and page cap at one cut.
2. Bind page cursors to query, subject and revision. Refuse cross-actor reuse.

**Acceptance criteria** · Counts and snippets omit the hidden hit. The appended item waits for refresh.

**Test plan** · Hide one match, query twice and append another match between pages. Add the case to `rust/chat-kernel/tests/warp_hist.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_hist`.

**Tip** · Check permission before computing totals. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-chat.ts)

**Definition of done** · Cursor isolation and pagination tests. Record the passing case name and observed result. Confirm the case ran.

### HIST-08

**Read Chat from a pinned room page** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [HIST-07](#hist-07), [UI-06](#ui-06), [ROOM-07](#room-07).

**In scope** · Read Chat from a pinned room page in `src/ui/chat-drawer.ts`.

**Out of scope** · Changing Records history.

1. Request the page for the current drawer instance and selection.
2. Persist query and selection in workspace state. Invalidate stale responses on revoked access.

**Acceptance criteria** · No stale or hidden row appears. Refresh preserves valid selection.

**Test plan** · Close and reopen during search, revoke one recipient and return the old page. Add the case to `test/warp/hist.test.mjs`. Run `npm run build:ui && node --test test/warp/hist.test.mjs`.

**Tip** · Render only admitted page content. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/ui/chat-drawer.ts)

**Definition of done** · Drawer test with delayed responses. Record the passing case name and observed result. Confirm the case ran.

### HIST-09

**Switch provider context and search tools** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [HIST-04](#hist-04), [HIST-07](#hist-07), [ROOM-07](#room-07).

**In scope** · Switch provider context and search tools in `src/node-agents.ts`.

**Out of scope** · Changing transport credentials.

1. Replace JSONL reads in bid and reply assembly with the frozen observation.
2. Route the existing search tool through the same authorized query. Explain any legacy character-budget difference in a fixture.

**Acceptance criteria** · All readers use the selected graph cut. No fallback read occurs.

**Test plan** · Remove the temporary log after import and compare bid prompt, reply prompt and search output after restart. Add the case to `test/warp/hist.test.mjs`. Run `npm run build:ui && node --test test/warp/hist.test.mjs`.

**Tip** · Compare boundedHistory and assemblePromptWithContext explicitly. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-agents.ts)

**Definition of done** · Three reader parity cases. Record the passing case name and observed result. Confirm the case ran.

### HIST-10

**Retire live JSONL writes** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [HIST-06](#hist-06), [HIST-08](#hist-08), [HIST-09](#hist-09), [POST-07](#post-07).

**In scope** · Retire live JSONL writes in `src/node-chat.ts`.

**Out of scope** · Removing the explicit importer.

1. Disconnect appendChatMessage and all-pass backup writes on the migrated route.
2. Treat room failure as a held turn and allow only verified recovery.

**Acceptance criteria** · Both turns appear once from WARP. No log append or fallback dispatch occurs.

**Test plan** · Run an accepted post and an all-pass turn with the log path unwritable. Restart and search. Add the case to `test/warp/hist.test.mjs`. Run `npm run build:ui && node --test test/warp/hist.test.mjs`.

**Tip** · Instrument the old writer to fail on access. [Design](../docs/topics/workspace/conversation-history.md) · [Source](../src/node-chat.ts)

**Definition of done** · Reopen test with both legacy ports disabled. Record the passing case name and observed result. Confirm the case ran.

## Work on floor arbitration, bidding and leases

Preserve the promoted kernel as the single winner authority. Use explicit score tenths and policy identity. Verify #115 before enabling live dispatch.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · Migration rows 4, 6

[`src/group-chat.ts`](../src/group-chat.ts) · [`test/group-chat.test.mjs`](../test/group-chat.test.mjs) · [`rust/chat-kernel/tests/floor_scoring_and_mentions.rs`](../rust/chat-kernel/tests/floor_scoring_and_mentions.rs) · [`rust/chat-kernel/src/award_law.rs`](../rust/chat-kernel/src/award_law.rs)

**Related Desk issues** · [#26](https://github.com/flyingrobots/desk/issues/26) · [#41](https://github.com/flyingrobots/desk/issues/41) · [#115](https://github.com/flyingrobots/desk/issues/115)

### BID-01

**Choose direct request or round** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [ROOM-04](#room-04), [POST-05](#post-05).

**In scope** · Choose direct request or round in `rust/chat-kernel/src/admission.rs`.

**Out of scope** · Starting any provider.

1. Feed committed mentions into existing direct-request logic in textual order.
2. Deduplicate eligible seats, report missing targets and bypass bidding for a valid direct request.

**Acceptance criteria** · Direct queue contains A and B once. Only the ordinary post opens bids.

**Test plan** · Post with A, A, B plus one unavailable seat, then a separate ordinary post. Add the case to `rust/chat-kernel/tests/warp_bid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_bid`.

**Tip** · Use the kernel’s parsed mentions. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Two route decisions and slot counts. Record the passing case name and observed result. Confirm the case ran.

### BID-02

**Freeze one slot per bidder** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BID-01](#bid-01), [ROOM-03](#room-03), [HIST-04](#hist-04).

**In scope** · Freeze one slot per bidder in `rust/chat-kernel/src/rules.rs`.

**Out of scope** · Selecting a floor winner.

1. Bind each slot to round epoch, eligible seat, context reference and expiry.
2. Accept one bounded prepared answer with a score in integer tenths, or an explicit pass. Reject missing text on a positive score, foreign identity and altered retries.

**Acceptance criteria** · Only valid slots count. Invalid input cannot add a vote.

**Test plan** · Submit scores 0, 100 and 101 plus a second seat impersonation. Add the case to `rust/chat-kernel/tests/warp_bid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_bid`.

**Tip** · Check the existing SubmittedBidValue bounds. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Slot decision matrix. Record the passing case name and observed result. Confirm the case ran.

### BID-03

**Resolve timeout and ties** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BID-02](#bid-02), [CLK-03](#clk-03).

**In scope** · Resolve timeout and ties in `rust/chat-kernel/src/award_law.rs`.

**Out of scope** · Scheduling host timers.

1. Use admitted time and event order. Award the first qualifying prepared answer once. Preserve explicit passes, failures, timeouts and cancellations as different outcomes.
2. On expiry, close outstanding slots. A late proposal cannot reopen the round. Never launch a fallback speaker.

**Acceptance criteria** · Replay of the same ordered observations awards the same seat. Reversing two qualifying arrivals changes the winner. An all-pass or timed-out round has no winner.

**Test plan** · Reverse two qualifying proposals with equal timestamps but distinct admission order. Expire an absent seat at the deadline. Run all-pass and a late completion. Add the case to `rust/chat-kernel/tests/warp_bid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_bid`.

**Tip** · Check one millisecond before and exactly at the recorded deadline. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Two tie schedules and timeout evidence. Record the passing case name and observed result. Confirm the case ran.

### BID-04

**Cap automatic turns** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [BID-03](#bid-03).

**In scope** · Version the turn limit in [room policy](../rust/chat-kernel/src/policy.rs#L58) and update [reply admission](../rust/chat-kernel/src/admission.rs#L2227-L2239). The current rule can suspend outstanding requests when the count reaches three. Preserve that rule for historical replay.

**Out of scope** · Interjection requests.

1. Apply the ceiling only to discretionary turns. Count each committed discretionary reply and reset the count only on human input. Chat allows no discretionary follow-up.
2. Serve explicit requests in mention order even at the ceiling. Record a separate outcome for each requested seat. A pass, timeout or unavailable seat cannot consume the next invitation.

**Acceptance criteria** · Every explicit request has an outcome, including those beyond the ceiling. The ceiling blocks further discretionary turns until the next human post.

**Test plan** · With a ceiling of three, address four Chat participants. Let the first three reply. Verify that the fourth still receives an invitation, all four outcomes appear in order and no automatic turn follows. Repeat with a pass in the middle. For a policy permitting a 400 ms follow-up, wake at 399 and 400 ms, reach the ceiling and post as human. Add the cases to `rust/chat-kernel/tests/warp_bid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_bid`.

**Tip** · An acknowledgment or frame must never reset the count. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Ceiling and reset assertions. Record the passing case name and observed result. Confirm the case ran.

### BID-05

**Issue and supersede a lease** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BID-03](#bid-03), [EV-07](#ev-07).

**In scope** · Issue and supersede a lease in `rust/chat-kernel/src/rules.rs`.

**Out of scope** · Network requests.

1. Bind the unique holder and generation to the committed award or direct request.
2. Fence on human supersession, expiry and holder retirement. Allow `begin_generation` only for an authorized direct request. Publish a prepared answer from its award.

**Acceptance criteria** · Only the current direct recipient obtains a generation receipt. A prepared award needs zero further model calls.

**Test plan** · Attempt a forged holder, a previous generation and the current winner. Add the case to `rust/chat-kernel/tests/warp_bid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_bid`.

**Tip** · Keep a bid authorization narrower than a reply lease. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Lease admission trace. Record the passing case name and observed result. Confirm the case ran.

### BID-06

**Drive arbitration without rendering** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BID-04](#bid-04), [BID-05](#bid-05), [CLK-05](#clk-05), [ROOM-07](#room-07).

**In scope** · Drive arbitration without rendering in `src/desk-app.ts`.

**Out of scope** · Switching provider adapters.

1. Forward post and clock receipts to the kernel and project its ordered slot or award decisions.
2. Disconnect frame-driven room advancement and flash expiration from the isolated WARP route.

**Acceptance criteria** · Identical awards and follow-up times. No TypeScript winner is consumed.

**Test plan** · Compare the same mention, timeout and tie trace with no frames and slow frames. Add the case to `test/warp/bid.test.mjs`. Run `npm run build:ui && node --test test/warp/bid.test.mjs`.

**Tip** · Use inert ports until the invocation path is ready. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Headless versus terminal receipt comparison. Record the passing case name and observed result. Confirm the case ran.

## Work on provider dispatch and tool continuations

Use #116’s authenticated invocation boundary where available. Keep the host’s authentication evidence separate from the model’s text. Use local fixtures without credentials.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · Migration rows 6

[`src/node-agents.ts`](../src/node-agents.ts) · [`src/agents.ts`](../src/agents.ts) · [`src/invocation-capture.ts`](../src/invocation-capture.ts) · [`src/node-pure-tools.ts`](../src/node-pure-tools.ts) · [`test/openai-agent.test.mjs`](../test/openai-agent.test.mjs) · [`test/agents.test.mjs`](../test/agents.test.mjs)

**Related Desk issues** · [#21](https://github.com/flyingrobots/desk/issues/21) · [#41](https://github.com/flyingrobots/desk/issues/41) · [#86](https://github.com/flyingrobots/desk/issues/86) · [#116](https://github.com/flyingrobots/desk/issues/116)

### RUN-01

**Bind requests to permission evidence** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BID-05](#bid-05), [HIST-04](#hist-04), [CFG-07](#cfg-07), [FX-02](#fx-02).

**In scope** · Bind requests to permission evidence in `rust/session-warp/src/invocation.rs`.

**Out of scope** · Network and process code.

1. Seal one exact context, profile revision, model, tool catalog and budget against a private slot, generation receipt or scoped continuation.
2. Reject mismatched actors, stale awards and attempts to upgrade a slot into a reply.

**Acceptance criteria** · Only the correct role and basis create an invocation intent.

**Test plan** · Swap the context between two actors and try generation under a bid slot. Add the case to `rust/session-warp/tests/warp_run.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_run`.

**Tip** · Use separate variants for bid and reply. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Request snapshots and rejected substitutions. Record the passing case name and observed result. Confirm the case ran.

### RUN-02

**Release CLI invocations** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [RUN-01](#run-01), [FX-03](#fx-03).

**In scope** · Release CLI invocations in `src/node-agents.ts`.

**Out of scope** · Remote HTTP or parsing response frames.

1. Prepare the bounded argument vector, working scope and input reference from the sealed request.
2. Gate the existing spawn call through the release port and capture launch failure or success without secrets.

**Acceptance criteria** · Only the permitted fixture starts. Missing executable is a recorded failure.

**Test plan** · Use a fixture executable, revoke just before release and try a missing executable. Add the case to `test/warp/run.test.mjs`. Run `npm run build:ui && node --test test/warp/run.test.mjs`.

**Tip** · Keep shell disabled and distinguish stderr from model content. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Spawn counts and sanitized outcome record. Record the passing case name and observed result. Confirm the case ran.

### RUN-03

**Release HTTP invocations** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [RUN-01](#run-01), [FX-03](#fx-03).

**In scope** · Release HTTP invocations in `src/node-agents.ts`.

**Out of scope** · Model discovery.

1. Bind the selected endpoint, body reference, allowed model and deadline to a claimed request.
2. Gate the completion fetch and capture request status, response opening and network uncertainty.

**Acceptance criteria** · No stale request escapes. A lost response never triggers an implicit retry.

**Test plan** · Use a controlled transport to return success, denial and connection loss after send. Add the case to `test/warp/run.test.mjs`. Run `npm run build:ui && node --test test/warp/run.test.mjs`.

**Tip** · Never persist the authorization header. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Request-body comparison and status matrix. Record the passing case name and observed result. Confirm the case ran.

### RUN-04

**Dispatch bounded parallel bids** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [RUN-02](#run-02), [RUN-03](#run-03), [BID-06](#bid-06), [HIST-09](#hist-09), [BID-02](#bid-02).

**In scope** · Dispatch bounded parallel bids in `src/desk-app.ts`.

**Out of scope** · Starting the winning reply.

1. Launch each eligible slot through its provider port with the committed deadline.
2. Admit prepared answers, passes and failures. Cancel unfinished preparations on award or expiry. Preserve separately authorized reads.

**Acceptance criteria** · All eligible bids can overlap. Late results cannot change the award.

**Test plan** · Delay one of three slots past the cap and reorder the other two. Add the case to `test/warp/run.test.mjs`. Run `npm run build:ui && node --test test/warp/run.test.mjs`.

**Tip** · Use controllable completions instead of sleeps. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Concurrent launch and winner trace. Record the passing case name and observed result. Confirm the case ran.

### RUN-05

**Fence active providers on stop** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [RUN-02](#run-02), [RUN-03](#run-03), [FX-05](#fx-05), [UI-10](#ui-10).

**In scope** · Fence active providers on stop in `src/node-agents.ts`.

**Out of scope** · Interrupting unrelated sessions.

1. Map cancellation to the exact child process or HTTP abort handle.
2. Record observed exit or unknown. Fence late stdout and response bytes from publication.

**Acceptance criteria** · No post-cancel output is published. Each relevant handle closes once.

**Test plan** · Cancel before spawn, during streaming and just after completion. Add the case to `test/warp/run.test.mjs`. Run `npm run build:ui && node --test test/warp/run.test.mjs`.

**Tip** · Existing AbortSignal state alone cannot establish worker termination. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Per-phase cancellation fixture. Record the passing case name and observed result. Confirm the case ran.

### RUN-06

**Authorize one typed tool call** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [RUN-01](#run-01), [CFG-07](#cfg-07), [EV-07](#ev-07).

**In scope** · Authorize one typed tool call in `rust/session-warp/src/tools.rs`.

**Out of scope** · Automatic execution of free text.

1. Validate tool ID, typed args, current grant, remaining calls and time against the pinned catalog.
2. Allocate one invocation child by call ID and argument digest.

**Acceptance criteria** · One eligible child exists. Changed reuse and exhausted calls fail.

**Test plan** · Send the same call twice, change its arguments, then exhaust the budget. Add the case to `rust/session-warp/tests/warp_run.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_run`.

**Tip** · A string that looks like a command has no privileges. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Tool admission decisions and remaining budget. Record the passing case name and observed result. Confirm the case ran.

### RUN-07

**Return a tool result through admission** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [RUN-06](#run-06), [FX-03](#fx-03), [FX-04](#fx-04).

**In scope** · Return a tool result through admission in `src/node-pure-tools.ts`.

**Out of scope** · Changing the Ambyte compiler.

1. Bind the existing worker port to the child ticket and capture verified public result or obstruction.
2. Commit result before asking for one continuation. Reject after supersession.

**Acceptance criteria** · At most one eligible continuation appears. Uncertain work remains held.

**Test plan** · Lose a response, deliver duplicate results and cancel the parent before completion. Add the case to `test/warp/run.test.mjs`. Run `npm run build:ui && node --test test/warp/run.test.mjs`.

**Tip** · Exclude internal worker diagnostics from prompt content. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-pure-tools.ts)

**Definition of done** · Child receipt and continuation count. Record the passing case name and observed result. Confirm the case ran.

## Work on streaming and final publication

Every partial result is scoped to an invocation. Keep a provisional reply separate from the final transcript. Reject unsupported control content instead of reading it aloud.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · Migration rows 7

[`src/node-agents.ts`](../src/node-agents.ts) · [`src/agent-reply.ts`](../src/agent-reply.ts) · [`src/speech-chunks.ts`](../src/speech-chunks.ts) · [`src/studio-bridge.ts`](../src/studio-bridge.ts) · [`test/studio-bridge.test.mjs`](../test/studio-bridge.test.mjs)

**Related Desk issues** · [#21](https://github.com/flyingrobots/desk/issues/21) · [#23](https://github.com/flyingrobots/desk/issues/23) · [#81](https://github.com/flyingrobots/desk/issues/81) · [#116](https://github.com/flyingrobots/desk/issues/116) · [#138](https://github.com/flyingrobots/desk/issues/138)

### STR-01

**Decode ordered CLI observations** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [RUN-02](#run-02). Preserve diagnostics separately while #138 is open. Do not change user-facing stderr policy without its decision.

**In scope** · Decode ordered CLI observations in `src/node-agents.ts`.

**Out of scope** · Sentence detection.

1. Accumulate UTF-8 safely across stdout chunks and assign ordered sequence per attempt.
2. Emit typed output, diagnostics and exit observations through admission.

**Acceptance criteria** · Valid text reconstructs once. Diagnostics and decode errors stay outside visible text.

**Test plan** · Split an emoji across buffers, interleave stderr and end with an incomplete sequence. Add the case to `test/warp/str.test.mjs`. Run `npm run build:ui && node --test test/warp/str.test.mjs`.

**Tip** · Keep the existing StringDecoder boundary. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Split-byte and stderr fixtures. Record the passing case name and observed result. Confirm the case ran.

### STR-02

**Decode HTTP stream observations** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [RUN-03](#run-03).

**In scope** · Decode HTTP stream observations in `src/node-agents.ts`.

**Out of scope** · Retry policy.

1. Buffer transport fragments until a complete protocol event is available.
2. Emit ordered text, finish and usage records. Mark missing terminal marker incomplete.

**Acceptance criteria** · Every valid split yields identical events. Early EOF never publishes success.

**Test plan** · Split an event at every byte boundary and close a second stream early. Add the case to `test/warp/str.test.mjs`. Run `npm run build:ui && node --test test/warp/str.test.mjs`.

**Tip** · Exercise the existing incomplete LM Studio stream case. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Transport event vectors. Record the passing case name and observed result. Confirm the case ran.

### STR-03

**Bound gaps and conflicting frames** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-09](#ev-09), [RUN-01](#run-01), [CLK-02](#clk-02).

**In scope** · Bound gaps and conflicting frames in `rust/session-warp/src/stream.rs`.

**Out of scope** · Classifying prose.

1. Track next sequence, pending bytes and a gap deadline per invocation.
2. Drain contiguous frames once and stop an incomplete stream at the size or time limit.

**Acceptance criteria** · Valid content is ordered once. Conflicts and missing frames produce explicit outcomes.

**Test plan** · Deliver 1,3,2,2 and a conflicting 2. Repeat without 2 through timeout. Add the case to `rust/session-warp/tests/warp_str.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_str`.

**Tip** · Count pending bytes even when the gap is never filled. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Reordered frame and gap tests. Record the passing case name and observed result. Confirm the case ran.

### STR-04

**Separate prose from directives** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [STR-01](#str-01), [STR-02](#str-02), [STR-03](#str-03), [BUS-01](#bus-01).

**In scope** · Separate prose from directives in `rust/session-warp/src/classify.rs`.

**Out of scope** · Executing Studio actions.

1. Recognize complete typed text, speech and tool frames. Hold ambiguous legacy fence prefixes across chunks.
2. Admit only safe visible or spoken spans. Quarantine invalid and unfinished control blocks.

**Acceptance criteria** · No control bytes enter captions, speech or visible prose. An error remains inspectable.

**Test plan** · Split a desk-studio fence at each character and include an unsupported operation and diagnostic. Add the case to `rust/session-warp/tests/warp_str.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_str`.

**Tip** · Use the audit’s malformed batch as a negative fixture. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Prefix split and unsupported operation tests. Record the passing case name and observed result. Confirm the case ran.

### STR-05

**Expose committed partial text** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [STR-04](#str-04), [UI-07](#ui-07), [RUN-05](#run-05).

**In scope** · Expose committed partial text in `src/desk-app.ts`.

**Out of scope** · Final transcript insertion.

1. Attach provisional text to the active invocation and project admitted ranges to Agent Output.
2. Leave failed or canceled prefixes visibly interrupted without appending a completed message.

**Acceptance criteria** · First text appears before completion and the canceled suffix is absent.

**Test plan** · Hold final delivery, paint after the first accepted delta, cancel and inject another delta. Add the case to `test/warp/str.test.mjs`. Run `npm run build:ui && node --test test/warp/str.test.mjs`.

**Tip** · Inspect visible terminal cells, not only the reducer’s buffer. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Before-final and after-cancel frames. Record the passing case name and observed result. Confirm the case ran.

### STR-06

**Seal sentences incrementally** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [STR-04](#str-04).

**In scope** · Seal sentences incrementally in `rust/session-warp/src/sentence.rs`.

**Out of scope** · Audio generation.

1. Track a cursor per spoken stream and emit stable sentence IDs with their source ranges.
2. Flush one eligible remainder on valid completion and suppress tool or diagnostic content.

**Acceptance criteria** · Two complete sentences and one tail seal once in order.

**Test plan** · Split punctuation across frames, include a tool fragment and deliver completion twice. Add the case to `rust/session-warp/tests/warp_str.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_str`.

**Tip** · Compare speechChunks with the same complete string. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Sentence ID and range vectors. Record the passing case name and observed result. Confirm the case ran.

### STR-07

**Publish one final reply** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [STR-03](#str-03), [STR-04](#str-04), [HIST-01](#hist-01), [BID-05](#bid-05).

**In scope** · Publish one final reply in `rust/chat-kernel/src/rules/messages.rs`.

**Out of scope** · Playback completion.

1. Verify active epoch, lease, final sequence and immutable display and spoken references.
2. Commit post_bot_reply, causal links and handoff disposition atomically.

**Acceptance criteria** · A valid final appends once. Stale or conflicting attempts cannot create another reply.

**Test plan** · Duplicate the final, change its text, then race human supersession. Add the case to `rust/chat-kernel/tests/warp_str.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_str`.

**Tip** · Keep outstanding speech distinct from generation completion. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Final message count and parent links. Record the passing case name and observed result. Confirm the case ran.

### STR-08

**Replace the host winner dispatch** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [STR-05](#str-05), [STR-07](#str-07), [RUN-04](#run-04), [RUN-07](#run-07), [HIST-10](#hist-10), [BUS-02](#bus-02).

**In scope** · Replace the host winner dispatch in `src/desk-app.ts`.

**Out of scope** · Adding new floor modes.

1. Publish the verified prepared answer once. For direct requests, drive generation from the verified award and route typed tool frames through RUN-07.
2. Disable the migrated GroupChatRoom winner callback and host burst timers.

**Acceptance criteria** · The open round publishes once without a second model call. The direct request starts one generation. An all-pass turn retains the human message and reports the outcome.

**Test plan** · Send an ordinary turn, direct mention and all-pass through the real entry fixture with a failing legacy callback. Add the case to `test/warp/str.test.mjs`. Run `npm run build:ui && node --test test/warp/str.test.mjs`.

**Tip** · Check for hidden dispatch in both submit and completion handlers. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/node-agents.ts)

**Definition of done** · Three application traces with host winner disabled. Record the passing case name and observed result. Confirm the case ran.

## Work on structured room events and shortcuts

The event bus carries receipt references. It never decides transitions. Compare the old mode language in #42 with the admitted lease and queue model.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · Migration rows 6, 7, 9

[`src/agent-reply.ts`](../src/agent-reply.ts) · [`src/agents.ts`](../src/agents.ts) · [`test/agents.test.mjs`](../test/agents.test.mjs)

**Related Desk issues** · [#21](https://github.com/flyingrobots/desk/issues/21) · [#23](https://github.com/flyingrobots/desk/issues/23) · [#24](https://github.com/flyingrobots/desk/issues/24) · [#42](https://github.com/flyingrobots/desk/issues/42)

### BUS-01

**Decode typed agent directives** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [STR-03](#str-03).

**In scope** · Decode typed agent directives in `src/agent-reply.ts`.

**Out of scope** · Executing any requested operation.

1. Decode bounded JSONL reply, tool, handoff, context, bid and pass variants at complete line boundaries.
2. Reject malformed lines. Keep display, speech and optional subtitles together per sentence. Keep tool commands and context edits out of all three.

**Acceptance criteria** · Only supported directives reach admission and no metadata enters speech.

**Test plan** · Split each valid variant across reads. Include an invalid line and a tool with when. Add the case to `test/warp/bus.test.mjs`. Run `npm run build:ui && node --test test/warp/bus.test.mjs`.

**Tip** · Use the typed display and spoken payloads in [#21](https://github.com/flyingrobots/desk/issues/21). A control-only event cannot enter speech. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/agent-reply.ts)

**Definition of done** · Six directive fixtures and failure cases. Record the passing case name and observed result. Confirm the case ran.

### BUS-02

**Link an explicit handoff** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [BUS-01](#bus-01), [BID-01](#bid-01), [HIST-01](#hist-01).

**In scope** · Link an explicit handoff in `rust/chat-kernel/src/rules/messages.rs`.

**Out of scope** · Broadcasting a new turn to every agent.

1. Resolve an eligible target from the committed roster and link to the requesting message.
2. Enqueue one specific request and enforce the current automatic-turn budget.

**Acceptance criteria** · Only a valid target receives one request. A missing recipient is visible.

**Test plan** · Repeat a handoff, address a missing target and exhaust the budget. Add the case to `rust/chat-kernel/tests/warp_bus.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_bus`.

**Tip** · Use the same room operation for #23 and an explicit mention. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/agent-reply.ts)

**Definition of done** · Causal parent and queue assertions. Record the passing case name and observed result. Confirm the case ran.

### BUS-03

**Consume a one-shot trigger** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BUS-01](#bus-01), [RUN-06](#run-06), [FILE-08](#file-08).

**In scope** · Consume a one-shot trigger in `rust/session-warp/src/trigger.rs`.

**Out of scope** · Arbitrary shell commands.

1. Bind a verified effect request to a scoped event kind, actor and expiry.
2. Consume the registration atomically with its child intent after grant recheck.

**Acceptance criteria** · One child is requested. Duplicate or malformed registrations do no work.

**Test plan** · Register for one speaker ending. Deliver the event twice and a second turn. Reject an unverified program. Add the case to `rust/session-warp/tests/warp_bus.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_bus`.

**Tip** · Apply #24 only to approved operations. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/agent-reply.ts)

**Definition of done** · Trigger consumption and denial trace. Record the passing case name and observed result. Confirm the case ran.

### BUS-04

**Advance the active queue explicitly** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [BID-05](#bid-05), [SAY-06](#say-06), [UI-07](#ui-07).

**In scope** · Advance the active queue explicitly in `src/desk-app.ts`.

**Out of scope** · Restoring obsolete floor modes.

1. Resolve the scoped advance command against the current playback and remaining eligible speakers.
2. Fence the current attempt and ask the kernel to advance without discarding the rest.

**Acceptance criteria** · One transition is consumed and remaining hands survive. No double audio starts.

**Test plan** · Advance during a held reply, repeat the old gesture and inspect the queue. Add the case to `test/warp/bus.test.mjs`. Run `npm run build:ui && node --test test/warp/bus.test.mjs`.

**Tip** · Use #42 for the goal and check shortcut conflicts before binding. [Design](../docs/topics/workspace/warp-runtime.md#agent-invocation-and-streaming) · [Source](../src/agent-reply.ts)

**Definition of done** · Before and after queue and stop receipt. Record the passing case name and observed result. Confirm the case ran.

## Work on independent Kitten turns and recall

**Start here** · [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid) · Migration rows 4, 6, 19–21

### BRAID-01

**Bind a private strand to each seat** · 105 min · Est. LoC 70 implementation + 55 test

**Requires** [ROOM-03](#room-03), [ROOM-05](#room-05).

**In scope** · Create one verified child per participant and branch. Start in `rust/chat-kernel/src/bootstrap.rs`.

**Out of scope** · Live workers or provider calls.

1. Bind the seat, branch, authorized fork basis and fresh writer head. Record a sealed member reference in the braid.
2. Deduplicate the binding by identity. Recover the same member and cursor when reopening the room.

**Acceptance criteria** · Two seats have separate heads. Restart creates no additional members.

**Test plan** · Open twice, reopen cold, then try the same label under another actor and a forged fork basis. Add the case to `rust/chat-kernel/tests/warp_braid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_braid`.

**Tip** · Start with the pinned strand contract. A process ID cannot identify a participant. [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid)

**Definition of done** · Record both heads, membership cursor and rejection evidence. Record the case and observed result.

### BRAID-02

**Combine silent preparation and bidding** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BRAID-01](#braid-01), [BID-02](#bid-02), [RUN-04](#run-04), [BUS-01](#bus-01).

**In scope** · Bind a private slot to each eligible seat at a conversational input. Start in `rust/chat-kernel/src/rules/bidding.rs`.

**Out of scope** · Unconditional second listener passes.

1. Reuse the same authorized observation for preparation and a bid. A direct mention bypasses the contest while others may work.
2. Admit private operations separately. Close only the bid right at the deadline. Never start a new room round for an internal result.

**Acceptance criteria** · One slot per seat. A late bid loses and a pending permitted read survives. No silent slot can publish.

**Test plan** · Drive a mention, a contested round, a duplicate bid and a pass with an outstanding read. Compare awards under permuted arrival. Add the case to `rust/chat-kernel/tests/warp_braid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_braid`.

**Tip** · Cap the round once. Never wait for listeners to finish a tool. [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid)

**Definition of done** · Record slot counts and one winner or an explicit all-pass result. Record the case and observed result.

### BRAID-03

**Eject context and retain a scoped handle** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BRAID-01](#braid-01), [HIST-04](#hist-04), [BUS-01](#bus-01).

**In scope** · Change one Kitten’s next reading through a validated context directive. Start in `rust/chat-kernel/src/room_view.rs`.

**Out of scope** · Deleting messages or altering a sealed prompt.

1. Bind ordered source IDs, observer, audience and revision to a short handle. Protect the current question and unresolved dependencies.
2. Exclude ejected bodies from later windows even when recent. Retain bounded labels and authorized pins.

**Acceptance criteria** · Only the requester loses the selected bodies. The room transcript stays intact.

**Test plan** · Eject a recent passage, retry, reopen and compare both observers. Try to eject the active question. Add the case to `rust/chat-kernel/tests/warp_braid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_braid`.

**Tip** · Check budget after deduplicating pins and recent items. [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid)

**Definition of done** · Save before and after selections plus the unchanged earlier prompt digest. Record the case and observed result.

### BRAID-04

**Deliver a recalled passage once** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BRAID-03](#braid-03), [HIST-07](#hist-07).

**In scope** · Fulfil a handle or a bounded causal query on the next eligible reading. Start in `rust/chat-kernel/src/room_view.rs`.

**Out of scope** · Shared memory and similarity ranking.

1. Check actor, branch, audience, budget and grant before resolving the ordered passage. Return a cursor for a partial result.
2. Consume delivery only with the committed reading. Recheck authority before dispatch. Preserve an explicit pin until expiry.

**Acceptance criteria** · A pass can preserve a fetch. A denied handle reveals no source label or count.

**Test plan** · Reopen mid-fetch, revoke before release and test two opposite agreements from the continuity fixture. Add the case to `rust/chat-kernel/tests/warp_braid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_braid`.

**Tip** · A missing acceptance must leave ownership unknown. [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid)

**Definition of done** · Compare selected IDs and consumption across duplicate and denied delivery. Record the case and observed result.

### BRAID-05

**Admit a listener contribution once** · 105 min · Est. LoC 70 implementation + 55 test

**Requires** [BRAID-02](#braid-02), [BRAID-04](#braid-04), [RUN-07](#run-07), [BUS-02](#bus-02).

**In scope** · Deliver an authorized result across strands while another Kitten speaks. Start in `rust/chat-kernel/src/rules/messages.rs`.

**Out of scope** · Editing a live provider prompt or granting speech.

1. Resolve the exact parent receipt and verify the payload, audience, grants, source dependencies and current epoch.
2. Deduplicate by crossing ID. Route accepted evidence to the next reading or separately authorized continuation. Fence superseded work.

**Acceptance criteria** · A valid result may cross after an unrelated update. A contrary reassignment blocks the stale claim.

**Test plan** · Race a lookup against reassignment, replay the result twice and pair a valid parent with an altered payload. Add the case to `rust/chat-kernel/tests/warp_braid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_braid`.

**Tip** · Follow the experimental award guard. A real receipt alone cannot validate the asserted fact. [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid)

**Definition of done** · Record one authorized delivery and each refusal with no extra speech. Record the case and observed result.

### BRAID-06

**Supervise a replaceable Kitten worker** · 105 min · Est. LoC 70 implementation + 55 test

**Requires** [BRAID-01](#braid-01), [RUN-05](#run-05), [FX-06](#fx-06).

**In scope** · Bind one active child to a graph-owned seat and generation. Start in `src/node-agents.ts`.

**Out of scope** · Persisting a model session as memory.

1. Claim a witnessed worker launch and bind a bounded inbox. Permit one in-flight inference per seat.
2. Admit exit, fence old output and reconcile pending effects before restoring the cursor under a fresh generation.

**Acceptance criteria** · A stalled child cannot hold the scheduler. Replacement cannot repeat a released tool.

**Test plan** · Use an isolated local child. Pause one seat, advance the other, terminate the paused child, restart and deliver the old result. Use `test/warp/braid.test.mjs`. Run `npm run build:ui && node --test test/warp/braid.test.mjs`.

**Tip** · Keep model I/O outside the scheduler tick. Use the existing adapter release port. [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid)

**Definition of done** · Show two generations, one surviving strand and zero repeated attempts. Record the case and observed result.

### BRAID-07

**Bookmark a consistent conversation cut** · 105 min · Est. LoC 70 implementation + 55 test

**Requires** [BRAID-01](#braid-01), [REW-01](#rew-01), [HIST-04](#hist-04).

**In scope** · Store a room receipt, membership cursor, participant frontiers and in-flight deliveries. Start in `rust/chat-kernel/src/history.rs`.

**Out of scope** · Live activation or fetching missing data.

1. Bind the cut to the authorized observation. Require causal closure for all included receipts.
2. Restore each participant at its recorded frontier. Keep later results out of the earlier reading and hide restricted metadata.

**Acceptance criteria** · Identical public transcripts can have distinct pending lookups. A missing parent blocks inspection of the dependent fact.

**Test plan** · Capture R42 at A19 and A20, reopen both, omit a cited parent, then try a foreign branch. Add the case to `rust/chat-kernel/tests/warp_braid.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_braid`.

**Tip** · Use the correction diagram. The visible room tick alone is ambiguous. [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid)

**Definition of done** · Save both cuts and compare their authorized pending deliveries. Record the case and observed result.

### BRAID-08

**Prove the braid behind a live reply** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [BRAID-05](#braid-05), [BRAID-06](#braid-06), [BRAID-07](#braid-07), [STR-08](#str-08), [REW-04](#rew-04), [UI-13](#ui-13).

**In scope** · Drive the two-Kitten correction scenario from the actual Chat entry point. Start in `test/warp/braid.test.mjs`.

**Out of scope** · A real provider or device.

1. Hold one lookup while the other seat publishes. Pin the line in Backstage. Restart the listener and submit its result twice.
2. Reopen offline and fork before delivery. Compare speaker, input observation and pending work with a headless run.

**Acceptance criteria** · One result crosses. Live arrivals leave the pinned reading intact. Offline runs release nothing.

**Test plan** · Repeat with a contradictory human correction. Record calls, prompt bytes and time to first admitted sentence using a controlled clock. Use `test/warp/braid.test.mjs`. Run `npm run build:ui && node --test test/warp/braid.test.mjs`.

**Tip** · Use the same fixture with the drawer hidden. UI refresh must have no scheduling effect. [Design](../docs/topics/workspace/kitten-turns.md#the-conversation-as-a-braid)

**Definition of done** · Record matching receipts and forbidden-port counters for both runs. Record the case and observed result.

## Work on Kitten Inspector and private messages

**Start here** · [Design](../docs/topics/workspace/kitten-turns.md#kitten-inspector-and-private-messages) · Migration rows 3, 5, 6, 12, 19–21

### DM-01

**Open the Kitten Inspector from Chat** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [UI-12](#ui-12), [UI-13](#ui-13).

**In scope** · Inspect one permitted Kitten at the active or pinned cut. Start in `src/ui/chat-drawer.ts`.

**Out of scope** · Sending a DM or changing the selected floor.

1. Map Enter on the selected row and a name click to the same graph intent. Bind the participant ID, audience and cut.
2. Show permitted activity, context, floor and timing details. Restore the original anchor on Escape.

**Acceptance criteria** · The pinned line keeps its source data while live activity advances. Missing measurements read unknown.

**Test plan** · Open from live and pinned rows, resize, change seats and deliver an old detail page. Use `test/warp/dm.test.mjs`. Run `npm run build:ui && node --test test/warp/dm.test.mjs`.

**Tip** · Check attribution by identity even when two profiles share a label. [Design](../docs/topics/workspace/kitten-turns.md#kitten-inspector-and-private-messages)

**Definition of done** · Compare both input paths and verify the draft and anchor survive. Record the case and observed result.

### DM-02

**Scope a private conversation to two participants** · 105 min · Est. LoC 70 implementation + 55 test

**Requires** [BRAID-01](#braid-01), [HIST-01](#hist-01), [HIST-02](#hist-02), [EV-07](#ev-07).

**In scope** · Reuse message admission with a distinct private conversation ID. Start in `rust/chat-kernel/src/rules/messages.rs`.

**Out of scope** · Broadcasting, room mentions or ambient listening.

1. Bind project, branch, human and Kitten. Validate membership before resolving or appending a message.
2. Commit a private message once with an explicit parent. Partition inbox, history, search and unread projections by audience.

**Acceptance criteria** · The recipient alone gets a delivery. Public sequence, floor, counters and summaries do not change.

**Test plan** · Post identical text in public and private. Reopen as each participant and a third seat. Compare IDs and counts. Add the case to `rust/chat-kernel/tests/warp_dm.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_dm`.

**Tip** · A private thread is separate from a Kitten’s own working memory. [Design](../docs/topics/workspace/kitten-turns.md#kitten-inspector-and-private-messages)

**Definition of done** · Record the two authorized views and an unchanged public projection. Record the case and observed result.

### DM-03

**Keep the private composer on its target** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [DM-01](#dm-01), [DM-02](#dm-02), [POST-06](#post-06).

**In scope** · Bind draft, send, return focus and reviewed quote to a private target. Start in `src/desk-app.ts`.

**Out of scope** · Voice input and idle submission in DMs.

1. Show recipient and provider beside the composer. Keep a separate draft per destination. A selected line is included only after quote review and access checks.
2. Cancel idle timers on a switch. Require explicit Enter with the same draft, audience and branch. Preserve unsent text on refusal.

**Acceptance criteria** · A stale timer, voice result or repeated Enter cannot send to a different audience. Public mentions still address the room.

**Test plan** · Switch at the typing deadline, paste an @mention, change the target and replay the previous confirmation. Use `test/warp/dm.test.mjs`. Run `npm run build:ui && node --test test/warp/dm.test.mjs`.

**Tip** · Disable send if the private recipient cannot be established. [Design](../docs/topics/workspace/kitten-turns.md#kitten-inspector-and-private-messages)

**Definition of done** · Show one private receipt and the original public draft restored. Record the case and observed result.

### DM-04

**Deliver a silent private reply** · 105 min · Est. LoC 70 implementation + 55 test

**Requires** [DM-02](#dm-02), [BRAID-04](#braid-04), [BRAID-06](#braid-06), [RUN-01](#run-01), [STR-03](#str-03).

**In scope** · Authorize a text reply scoped to the private thread and its isolated provider context. Start in `src/node-agents.ts`.

**Out of scope** · Speech, tool execution, public handoff or interruption.

1. Bind a private ticket and fresh provider context to the recipient. Include only permitted private turns and approved quotes. Refuse unsupported isolation.
2. Admit the response to the original thread once. Separate caches, memory handles and summaries from public calls by the same Kitten.

**Acceptance criteria** · The public speaker continues. The next room prompt contains no private text or derived claim.

**Test plan** · Hold the recipient busy, release it, switch views during streaming and check the next public bid and reply. Test an unavailable provider. Use `test/warp/dm.test.mjs`. Run `npm run build:ui && node --test test/warp/dm.test.mjs`.

**Tip** · A private ticket never authorizes room publication. [Design](../docs/topics/workspace/kitten-turns.md#kitten-inspector-and-private-messages)

**Definition of done** · Record isolated prompt IDs, one private reply and zero floor or playback actions. Record the case and observed result.

### DM-05

**Review one excerpt before sharing** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [DM-03](#dm-03), [DM-04](#dm-04), [POST-05](#post-05).

**In scope** · Expose an explicit human-authored share from a private reply. Start in `src/ui/chat-drawer.ts`.

**Out of scope** · Automatic forwarding or copying a whole thread.

1. Preview the exact approved text, attribution and room. Bind a one-use confirmation to source, destination, branch and revision.
2. Recheck disclosure. Submit through the normal human room entry and keep the private source link restricted.

**Acceptance criteria** · Cancel, edit, retarget or revoke yields no post under the old confirmation. Identical retry gives one receipt.

**Test plan** · Share one of two passages, retry twice and inspect the public transcript, prompt and provenance. Use `test/warp/dm.test.mjs`. Run `npm run build:ui && node --test test/warp/dm.test.mjs`.

**Tip** · Keep the private original intact. Mark an edited passage as edited. [Design](../docs/topics/workspace/kitten-turns.md#kitten-inspector-and-private-messages)

**Definition of done** · Show one reviewed public post and no neighboring text or private link. Record the case and observed result.

### DM-06

**Verify private isolation across restart and fork** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [DM-05](#dm-05), [BRAID-08](#braid-08).

**In scope** · Check conversation isolation from entry through replay. Start in `test/warp/dm.test.mjs`.

**Out of scope** · Claims about external provider retention.

1. Use unique synthetic phrases for an unshared line and an approved excerpt. Send during a room reply and reopen before completion.
2. Check room-only prompts, summaries, diagnostics, export, speech and Backstage. Fork before the DM and replay without workers.

**Acceptance criteria** · Only the confirmed excerpt appears publicly. The child sees no future DM. Reproduction starts no external work.

**Test plan** · Repeat with a revoked grant and pending send. Verify no public badge, count or private source ID leaks. Use `test/warp/dm.test.mjs`. Run `npm run build:ui && node --test test/warp/dm.test.mjs`.

**Tip** · Inspect both the sender’s private view and a room-only observer. Check derived records too. [Design](../docs/topics/workspace/kitten-turns.md#kitten-inspector-and-private-messages)

**Definition of done** · Retain the access matrix, receipt comparison and forbidden-port counters. Record the case and observed result.

## Work on speech synthesis, captions and playback

Keep #123 synthesis work and #86 player evidence separate. A synthesized file, process launch, observed output and listener report are distinct facts.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#speech-synthesis-and-playback) · Migration rows 8

[`src/node-speech.ts`](../src/node-speech.ts) · [`src/speech.ts`](../src/speech.ts) · [`src/speech-chunks.ts`](../src/speech-chunks.ts) · [`src/node-kokoro.ts`](../src/node-kokoro.ts) · [`docs/rfcs/adr-witnessed-studio-effects.md`](../docs/rfcs/adr-witnessed-studio-effects.md)

**Related Desk issues** · [#86](https://github.com/flyingrobots/desk/issues/86) · [#123](https://github.com/flyingrobots/desk/issues/123)

### SAY-01

**Create the bounded sentence queue** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [STR-06](#str-06), [CFG-09](#cfg-09).

**In scope** · Create the bounded sentence queue in `rust/session-warp/src/speech.rs`.

**Out of scope** · Calling a synthesizer.

1. Bind each sealed sentence to a voice revision, speaker, sequence and presentation generation.
2. Limit in-flight entries with backpressure. Deduplicate enqueue by sentence ID.

**Acceptance criteria** · Only two entries become eligible. The third waits without losing text.

**Test plan** · Fill a two-entry queue, repeat the first item and submit a third. Add the case to `rust/session-warp/tests/warp_say.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_say`.

**Tip** · Pin the voice before later settings changes. [Design](../docs/topics/workspace/warp-runtime.md#speech-synthesis-and-playback) · [Source](../src/node-speech.ts)

**Definition of done** · Ordered queue and pressure test. Record the passing case name and observed result. Confirm the case ran.

### SAY-02

**Release one synthesis request** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SAY-01](#say-01), [FX-03](#fx-03).

**In scope** · Release one synthesis request in `src/node-speech.ts`.

**Out of scope** · Playing audio.

1. Split preparation from playback and send exact sentence, engine, language, rate and voice to the selected adapter.
2. Return an immutable audio reference, format and duration when known, or an explicit failure.

**Acceptance criteria** · One audio result or one failure is committed. No player starts here.

**Test plan** · Use a deterministic audio fixture and simulate an unavailable engine. Add the case to `test/warp/say.test.mjs`. Run `npm run build:ui && node --test test/warp/say.test.mjs`.

**Tip** · Ensure temporary file lifetime outlasts a queued reference. [Design](../docs/topics/workspace/warp-runtime.md#speech-synthesis-and-playback) · [Source](../src/node-speech.ts)

**Definition of done** · Synthesis fixture and cleanup check. Record the passing case name and observed result. Confirm the case ran.

### SAY-03

**Serialize audible playback** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SAY-02](#say-02), [FX-04](#fx-04).

**In scope** · Serialize audible playback in `rust/session-warp/src/playback.rs`.

**Out of scope** · Interjection policy.

1. Grant the audible channel only to the next ready sequence with a valid generation.
2. Keep later ready entries waiting. Record terminal disposition before advancing.

**Acceptance criteria** · Playback order is 1 then 2 and no two entries own the channel.

**Test plan** · Finish synthesis 2 before 1 and deliver duplicate end for 1. Add the case to `rust/session-warp/tests/warp_say.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_say`.

**Tip** · Treat failure as an explicit sequence disposition. [Design](../docs/topics/workspace/warp-runtime.md#speech-synthesis-and-playback) · [Source](../src/node-speech.ts)

**Definition of done** · Out-of-order queue trace. Record the passing case name and observed result. Confirm the case ran.

### SAY-04

**Connect the speech player** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SAY-03](#say-03), [FX-03](#fx-03), [FX-07](#fx-07).

**In scope** · Connect the speech player in `src/node-speech.ts`.

**Out of scope** · Microphone input.

1. Claim the audio reference with exact output route, gain and frame offset.
2. Capture launch, observed progress, end, error and missing telemetry under the playback attempt.

**Acceptance criteria** · A process launch alone never claims audible output. Handles are released once.

**Test plan** · Simulate launch without progress, output failure and normal completion. Add the case to `test/warp/say.test.mjs`. Run `npm run build:ui && node --test test/warp/say.test.mjs`.

**Tip** · Keep player and synthesis attempt IDs distinct. [Design](../docs/topics/workspace/warp-runtime.md#speech-synthesis-and-playback) · [Source](../src/node-speech.ts)

**Definition of done** · Playback evidence matrix. Record the passing case name and observed result. Confirm the case ran.

### SAY-05

**Project captions from progress** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [SAY-04](#say-04), [STR-05](#str-05).

**In scope** · Project captions from progress in `src/desk-app.ts`.

**Out of scope** · Inventing word-level timing.

1. Select the sentence matching admitted playback and its spoken reference.
2. Use sentence-level highlighting when finer samples are unavailable. Retain text on failure.

**Acceptance criteria** · Caption follows reported speech. Missing progress stays explicit.

**Test plan** · Give different spoken and displayed text and omit progress on a second attempt. Add the case to `test/warp/say.test.mjs`. Run `npm run build:ui && node --test test/warp/say.test.mjs`.

**Tip** · Use the spoken payload rather than reconstructing from display text. [Design](../docs/topics/workspace/warp-runtime.md#speech-synthesis-and-playback) · [Source](../src/node-speech.ts)

**Definition of done** · Caption cells and missing-progress case. Record the passing case name and observed result. Confirm the case ran.

### SAY-06

**Fence pause, stop and resume** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SAY-04](#say-04), [FX-05](#fx-05).

**In scope** · Fence pause, stop and resume in `rust/session-warp/src/playback.rs`.

**Out of scope** · Changing speaker priority.

1. Record pause request, observed position in frames, rate and generation.
2. Permit resume only for a valid attempt and known precise offset. Invalidate pending starts on stop.

**Acceptance criteria** · Neither invalid resume starts. A valid exact offset can resume once.

**Test plan** · Pause, supersede, receive a late acknowledgment and request resume. Repeat with unknown offset. Add the case to `rust/session-warp/tests/warp_say.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_say`.

**Tip** · Keep the visible reply when resuming is impossible. [Design](../docs/topics/workspace/warp-runtime.md#speech-synthesis-and-playback) · [Source](../src/node-speech.ts)

**Definition of done** · Position and generation cases. Record the passing case name and observed result. Confirm the case ran.

### SAY-07

**Enable early speech in the workspace** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SAY-05](#say-05), [SAY-06](#say-06), [STR-08](#str-08), [SES-05](#ses-05), [PLAY-03](#play-03).

**In scope** · Enable early speech in the workspace in `src/desk-app.ts`.

**Out of scope** · Audio quality tuning.

1. Subscribe to committed sentence intents and remove completed-reply speech dispatch on the selected route.
2. Gate speech on active presentation even when background generation may finish.

**Acceptance criteria** · The first sentence starts early. No repeat or backlog speech occurs.

**Test plan** · Hold the provider final while a sentence starts. Suspend before the next sentence and resume. Add the case to `test/warp/say.test.mjs`. Run `npm run build:ui && node --test test/warp/say.test.mjs`.

**Tip** · Test silent text-only mode too. [Design](../docs/topics/workspace/warp-runtime.md#speech-synthesis-and-playback) · [Source](../src/node-speech.ts)

**Definition of done** · Application timeline with final held open. Record the passing case name and observed result. Confirm the case ran.

## Work on interjections and overlapping conversation

Build against the selected kernel. The uncommitted interjection prototype is outside this plan. No worker needs to read or overwrite it.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · Migration rows 9

[`src/group-chat.ts`](../src/group-chat.ts) · [`src/desk-app.ts`](../src/desk-app.ts) · [`rust/chat-kernel/src/rules/leases.rs`](../rust/chat-kernel/src/rules/leases.rs) · [`docs/topics/workspace/prompt-submission.md`](../docs/topics/workspace/prompt-submission.md)

**Related Desk issues** · [#42](https://github.com/flyingrobots/desk/issues/42) · [#115](https://github.com/flyingrobots/desk/issues/115) · [#123](https://github.com/flyingrobots/desk/issues/123)

### INT-01

**Separate a reaction from a hand** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [BID-05](#bid-05), [CLK-02](#clk-02).

**In scope** · Separate a reaction from a hand in `rust/chat-kernel/src/rules/leases.rs`.

**Out of scope** · Audio pause.

1. Attach a reaction or expiring interruption request to an eligible listener and current lease.
2. Reject self-interruptions and expire requests at the lease boundary.

**Acceptance criteria** · Only the valid hand is eligible. The holder never changes on a reaction.

**Test plan** · Submit a reaction, a valid hand and an expired hand under the same speaker. Add the case to `rust/chat-kernel/tests/warp_int.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_int`.

**Tip** · Keep cheap reactions separate from generation rights. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Candidate set and unchanged lease. Record the passing case name and observed result. Confirm the case ran.

### INT-02

**Rank two listeners deterministically** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [INT-01](#int-01).

**In scope** · Rank two listeners deterministically in `rust/chat-kernel/src/award_law.rs`.

**Out of scope** · Changing normal bid scoring.

1. At an eligible sentence boundary compare active hands by recorded priority then seat.
2. Select one pending successor and expire competing hands on transfer.

**Acceptance criteria** · Winner is stable for a tie and follows policy for unequal priorities.

**Test plan** · Reverse two equal-priority arrivals then raise the second priority. Add the case to `rust/chat-kernel/tests/warp_int.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_int`.

**Tip** · Retain the winning request as evidence. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Permutation tests with winning cause. Record the passing case name and observed result. Confirm the case ran.

### INT-03

**Transfer the audible floor safely** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [INT-02](#int-02), [SAY-06](#say-06).

**In scope** · Transfer the audible floor safely in `rust/session-warp/src/yield_floor.rs`.

**Out of scope** · Resuming the old generation.

1. Fence old output and request pause or stop before starting the new speaker.
2. Bind the observed disposition to the pending successor. Hold new audio on uncertainty.

**Acceptance criteria** · At most one audible attempt remains eligible. Text can remain visible.

**Test plan** · Race a pause acknowledgment with lease replacement and a lost acknowledgment. Add the case to `rust/session-warp/tests/warp_int.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_int`.

**Tip** · Do not confuse an issued pause with an observed one. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Pause and transfer race trace. Record the passing case name and observed result. Confirm the case ran.

### INT-04

**Preempt both speakers for a human** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [INT-03](#int-03), [POST-05](#post-05), [FX-05](#fx-05).

**In scope** · Preempt both speakers for a human in `rust/chat-kernel/src/rules/leases.rs`.

**Out of scope** · Detecting speech onset.

1. Consume a confirmed human takeover for the current room epoch.
2. Revoke old and pending claims. Require a fresh award for the displaced speaker after an interjection.

**Acceptance criteria** · The human wins. No former speaker can resume from a stale lease.

**Test plan** · Deliver a human correction and two hands at the same boundary, then old completion. Add the case to `rust/chat-kernel/tests/warp_int.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_int`.

**Tip** · Allow a takeover with no final transcript to leave the room idle. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/group-chat.ts)

**Definition of done** · Three-way race and idle outcome. Record the passing case name and observed result. Confirm the case ran.

### INT-05

**Route listener requests in Desk** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [INT-04](#int-04), [SAY-07](#say-07), [RUN-06](#run-06).

**In scope** · Route listener requests in Desk in `src/desk-app.ts`.

**Out of scope** · Training agents to interrupt.

1. Admit a bounded typed request from an eligible listener through the room route.
2. Render raised, expired and granted dispositions. Release only the winner.

**Acceptance criteria** · The displayed winner and actual audible channel agree with the receipts.

**Test plan** · Send two hands, let one expire and inject a human turn during transition. Add the case to `test/warp/int.test.mjs`. Run `npm run build:ui && node --test test/warp/int.test.mjs`.

**Tip** · Use the committed policy and boundary rather than text matching. [Design](../docs/topics/workspace/warp-runtime.md#floor-arbitration-and-bidding) · [Source](../src/desk-app.ts)

**Definition of done** · Interactive overlap trace. Record the passing case name and observed result. Confirm the case ran.

## Work on voice input and transcription

Reference commit 3541163 contains src/dictation.ts, src/node-dictation.ts and rust/listen. Port only the named pieces. Native checks require a prepared local toolchain. Routine tests never start the microphone.

**Start here** · [Design](../docs/topics/workspace/prompt-submission.md) · Migration rows 10

[`src/desk-app.ts`](../src/desk-app.ts) · [`src/ui/settings.ts`](../src/ui/settings.ts) · [`test/launch-flow.test.mjs`](../test/launch-flow.test.mjs) · [`docs/topics/workspace/warp-runtime.md`](../docs/topics/workspace/warp-runtime.md)

**Related Desk issues** · [#113](https://github.com/flyingrobots/desk/issues/113) · [#121](https://github.com/flyingrobots/desk/issues/121) · [#123](https://github.com/flyingrobots/desk/issues/123)

### MIC-01

**Bring over the isolated listener boundary** · 65 min · Est. LoC 20 integration + 15 test

**Requires** No earlier checklist task.

**In scope** · Bring over the isolated listener boundary in `rust/listen`.

**Out of scope** · Model download or opening capture.

1. Inspect the prototype manifest, lockfile, capture, endpoint and main modules. Reuse that isolated crate unchanged if already available.
2. Keep it out of Wasm builds and retain synthetic endpoint tests. Record missing build inputs explicitly.

**Acceptance criteria** · The helper builds separately and no test opens hardware.

**Test plan** · Run only the listener unit tests with no model or microphone. Verify the root workspace members stay unchanged. Add the case to `rust/listen/src/endpoint.rs`. Run `cargo test --locked --manifest-path rust/listen/Cargo.toml`. Count the reused, unchanged helper separately.

**Tip** · Treat imported unchanged files as reuse. Record imported volume separately from changed logic. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Pinned source list and isolated listener test result. Record the passing case name and observed result. Confirm the case ran.

### MIC-02

**Decode bounded listener events** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-03](#ev-03).

**In scope** · Decode bounded listener events in `src/node-dictation.ts`.

**Out of scope** · Process launch.

1. Adapt the prototype response schema for readiness, level, transcript and error into typed observations.
2. Associate each response with attempt and segment. Reject oversized text, invalid level or reused sequence.

**Acceptance criteria** · Only well-formed current observations reach the graph.

**Test plan** · Send a ready response, level 2, a 16001-character string and an old segment. Add the case to `test/warp/mic.test.mjs`. Run `npm run build:ui && node --test test/warp/mic.test.mjs`.

**Tip** · Preserve distinct loading, opening and listening labels. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Listener wire fixtures. Record the passing case name and observed result. Confirm the case ran.

### MIC-03

**Admit explicit mic consent** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SES-04](#ses-04), [CFG-09](#cfg-09), [EV-07](#ev-07).

**In scope** · Admit explicit mic consent in `rust/session-warp/src/capture.rs`.

**Out of scope** · Automatic listening at launch.

1. Bind explicit start to actor, selected host, device, model, capture mode, presentation generation and draft basis.
2. Default continuous mode off. Fence capture on route change, denial or grant loss.

**Acceptance criteria** · Exactly one eligible start intent exists. Output routing gives no input permission.

**Test plan** · Request capture from a suspended session and from a stale route, then allow an explicit current request. Add the case to `rust/session-warp/tests/warp_mic.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_mic`.

**Tip** · Name the actual mic host in the confirmation. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Host and device consent matrix. Record the passing case name and observed result. Confirm the case ran.

### MIC-04

**Release listener startup safely** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [MIC-01](#mic-01), [MIC-02](#mic-02), [MIC-03](#mic-03), [FX-03](#fx-03), [CLK-05](#clk-05).

**In scope** · Release listener startup safely in `src/node-dictation.ts`.

**Out of scope** · Endpoint and idle-send policy.

1. Gate launch and device open separately and correlate readiness to the active attempt.
2. Use graph deadlines to distinguish missing binary, model timeout, permission denial and device loss. Cancel and dispose handles.

**Acceptance criteria** · Both failures end visibly. No stale callback reopens capture.

**Test plan** · Feed an inert listener that stalls before ready and another that denies open. Send delayed ready after Escape. Add the case to `test/warp/mic.test.mjs`. Run `npm run build:ui && node --test test/warp/mic.test.mjs`.

**Tip** · A model-ready message does not mean the microphone is open. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Startup failure cases and close counts. Record the passing case name and observed result. Confirm the case ran.

### MIC-05

**Report speech boundaries in frames** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MIC-01](#mic-01).

**In scope** · Report speech boundaries in frames in `rust/listen/src/endpoint.rs`.

**Out of scope** · Changing the 500 ms policy.

1. Expose onset, end of voiced samples and resumed speech with segment number and sample rate.
2. Emit bounded observations from the helper. Leave the decision to submit to Desk.

**Acceptance criteria** · Reported frame offsets match the synthetic input. Silence alone produces no utterance.

**Test plan** · Feed silence, speech and two separated bursts at two sample rates. Add the case to `rust/listen/src/endpoint.rs`. Run `cargo test --locked --manifest-path rust/listen/Cargo.toml`.

**Tip** · Do not store raw frames in the journal. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Frame-offset vectors and protocol example. Record the passing case name and observed result. Confirm the case ran.

### MIC-06

**Join endpoint and final transcript** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MIC-03](#mic-03), [MIC-05](#mic-05), [CLK-03](#clk-03).

**In scope** · Join endpoint and final transcript in `rust/session-warp/src/endpoint.rs`.

**Out of scope** · Inserting text into the draft.

1. Arm 500 ms silence only after speech and replace the deadline on renewed voice.
2. Join the current segment’s final text and endpoint in either order. Consume once.

**Acceptance criteria** · Only an eligible segment with nonempty final text yields one candidate.

**Test plan** · Try 499 ms and 500 ms, resume at 499, reverse final and wake, duplicate final. Add the case to `rust/session-warp/tests/warp_mic.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_mic`.

**Tip** · A final string cannot prove silence by itself. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Boundary and reordering cases. Record the passing case name and observed result. Confirm the case ran.

### MIC-07

**Protect preview and manual review** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [MIC-02](#mic-02), [POST-01](#post-01).

**In scope** · Protect preview and manual review in `rust/session-warp/src/dictation.rs`.

**Out of scope** · Submitting speech automatically.

1. Keep partial words in a scoped expiring preview and persist only decision evidence.
2. On manual finish or uncertainty create a review draft at the captured selection if still current.

**Acceptance criteria** · Preview cannot post or overwrite new edits. Stale final is offered separately.

**Test plan** · Replace a partial twice, change draft basis and deliver the original final. Add the case to `rust/session-warp/tests/warp_mic.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_mic`.

**Tip** · Use the prototype insertSpeech spacing examples. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Selection, spacing and privacy tests. Record the passing case name and observed result. Confirm the case ran.

### MIC-08

**Bind Ctrl+D and Escape** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MIC-04](#mic-04), [MIC-06](#mic-06), [MIC-07](#mic-07), [POST-06](#post-06).

**In scope** · Bind Ctrl+D and Escape in `src/desk-app.ts`.

**Out of scope** · Hands-free mode.

1. Route Ctrl+D start and manual finish through current workspace ownership. Display host, readiness and errors.
2. On Escape release capture and retire insertion rights. Submit eligible final speech through the shared submission ID.

**Acceptance criteria** · Existing text enters review. Eligible empty-draft speech posts without the typing delay. Canceled text never inserts.

**Test plan** · Dictate over an existing draft, dictate into an empty composer and cancel mid-decode. Add the case to `test/warp/mic.test.mjs`. Run `npm run build:ui && node --test test/warp/mic.test.mjs`.

**Tip** · Use terminal events and the synthetic helper. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Three one-shot interaction traces. Record the passing case name and observed result. Confirm the case ran.

### MIC-09

**Bound continuous utterances** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MIC-08](#mic-08), [SES-05](#ses-05).

**In scope** · Bound continuous utterances in `rust/session-warp/src/conversation.rs`.

**Out of scope** · Echo suppression algorithms.

1. Require an active explicit continuous grant and allocate a fresh ID after each utterance.
2. Keep one additional utterance in review while a post is unsettled. Pause intake visibly at capacity.

**Acceptance criteria** · No reordering, hidden drop or automatic reopening occurs.

**Test plan** · Delay the first receipt, finish a second utterance, offer a third and suspend. Add the case to `rust/session-warp/tests/warp_mic.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_mic`.

**Tip** · Keep receipt state independent of whether the device is open. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Pending, review and capacity cases. Record the passing case name and observed result. Confirm the case ran.

### MIC-10

**Admit echo evidence** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MIC-06](#mic-06), [SAY-04](#say-04).

**In scope** · Admit echo evidence in `rust/session-warp/src/echo_route.rs`.

**Out of scope** · Claiming real acoustic performance from fixtures.

1. Bind isolation or echo-reference evidence to the actual capture and playback routes.
2. Reject playback-only detections. On unknown or changed route disable automatic send and retain manual review.

**Acceptance criteria** · Echo creates no human post. An unverified route falls back to review.

**Test plan** · Feed known playback, near speech and an unplug event during output. Add the case to `rust/session-warp/tests/warp_mic.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_mic`.

**Tip** · Test a short correction such as No separately from a backchannel. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Classification table with route changes. Record the passing case name and observed result. Confirm the case ran.

### MIC-11

**Connect spoken interruption** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MIC-09](#mic-09), [MIC-10](#mic-10), [INT-05](#int-05).

**In scope** · Connect spoken interruption in `src/desk-app.ts`.

**Out of scope** · Physical echo calibration.

1. On admitted near speech request reversible pause and correlate the observed offset.
2. Route confirmed takeover to the room. Resume only a verified false start with valid position.

**Acceptance criteria** · Human priority holds. No fabricated message or stale speaker restart occurs.

**Test plan** · Race a human with a raised hand, an ambiguous word and a takeover with no final text. Add the case to `test/warp/mic.test.mjs`. Run `npm run build:ui && node --test test/warp/mic.test.mjs`.

**Tip** · Separate onset latency from time to final transcript. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Synthetic overlap timeline and no-output counters. Record the passing case name and observed result. Confirm the case ran.

### MIC-12

**Prove capture privacy on recovery** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [MIC-11](#mic-11), [FX-08](#fx-08).

**In scope** · Prove capture privacy on recovery in `test/warp/mic.test.mjs`.

**Out of scope** · Live device trials or model downloads.

1. Seed synthetic sample and preview markers that never appear in accepted text.
2. Inspect persisted records and reopen under disconnected ports.

**Acceptance criteria** · No raw sample or discarded preview survives. Accepted text occurs once. No mic is reopened.

**Test plan** · Suspend during capture, during decode and just after acceptance. Reproduce each retained cut. Use `test/warp/mic.test.mjs`. Run `npm run build:ui && node --test test/warp/mic.test.mjs`.

**Tip** · Inspect retained payloads as well as top-level receipts. [Design](../docs/topics/workspace/prompt-submission.md) · [Source](../src/desk-app.ts)

**Definition of done** · Negative marker checks and replay counts. Record the passing case name and observed result. Confirm the case ran.

## Work on song graph, revisions and interchange

Use typed additions to the project graph. Keep saved content independent of transport state. Test with synthetic note events and no audio hardware.

**Start here** · [Design](../docs/topics/workspace/music-studio.md) · Migration rows 15

[`src/studio-bridge.ts`](../src/studio-bridge.ts) · [`rust/project-warp/src/schema.rs`](../rust/project-warp/src/schema.rs) · [`rust/project-warp/src/rules.rs`](../rust/project-warp/src/rules.rs) · [`test/studio-bridge.test.mjs`](../test/studio-bridge.test.mjs) · [`docs/rfcs/adr-studio-numerical-contract.md`](../docs/rfcs/adr-studio-numerical-contract.md)

**Related Desk issues** · [#3](https://github.com/flyingrobots/desk/issues/3) · [#8](https://github.com/flyingrobots/desk/issues/8) · [#91](https://github.com/flyingrobots/desk/issues/91)

### MUS-01

**Define immutable song revisions** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-02](#ev-02).

**In scope** · Define immutable song revisions in `rust/project-warp/src/song.rs`.

**Out of scope** · Playback and mix overrides.

1. Introduce a song head and versioned revision with parent, actor, edit ID and tempo profile.
2. Install one project rewrite that appends a revision only if the expected head matches.

**Acceptance criteria** · The first two revisions remain addressable. The stale write changes no root.

**Test plan** · Create a song, append r2, then submit a different write against r1. Add the case to `rust/project-warp/tests/warp_mus.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_mus`.

**Tip** · Follow existing typed schema and bounded footprints. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · Head comparison and parent edge assertions. Record the passing case name and observed result. Confirm the case ran.

### MUS-02

**Represent lanes and patches** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-01](#mus-01).

**In scope** · Represent lanes and patches in `rust/project-warp/src/lanes.rs`.

**Out of scope** · Rendering DSP samples.

1. Tie stable lane identity and order to independent immutable patch versions.
2. Derive the renderer channel map only at projection time.

**Acceptance criteria** · Only the edited lane changes sound configuration. Channel order stays deterministic.

**Test plan** · Reorder two lanes and change one patch. Inspect both old and new revisions. Add the case to `rust/project-warp/tests/warp_mus.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_mus`.

**Tip** · A renderer index must never be the durable lane ID. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · Lane reorder and patch sharing cases. Record the passing case name and observed result. Confirm the case ran.

### MUS-03

**Place patterns and note events** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-02](#mus-02).

**In scope** · Place patterns and note events in `rust/project-warp/src/pattern.rs`.

**Out of scope** · Piano roll rendering.

1. Model pattern version, placement origin, length, repeat count and distinct events with local integer ticks.
2. Validate positive duration and bounded expansion before writing any edges.

**Acceptance criteria** · Both event IDs survive repetition. Invalid input leaves the old root.

**Test plan** · Place a pattern twice with two equal events and try a zero duration. Add the case to `rust/project-warp/tests/warp_mus.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_mus`.

**Tip** · Count occurrences and IDs separately. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · Placement expansion fixture. Record the passing case name and observed result. Confirm the case ran.

### MUS-04

**Validate track units before conversion** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** No earlier checklist task.

**In scope** · Validate track units before conversion in `src/studio-bridge.ts`.

**Out of scope** · Broad replacement of existing parsers.

1. Add an explicit strict input profile for editing with named gain scale and checked numeric bounds.
2. Reject fractional tick loss, excess channels, excessive tail and clamped values before existing conversion.

**Acceptance criteria** · Legal boundaries survive unchanged. Invalid material is rejected intact.

**Test plan** · Try 8 and 9 patches, 64 and 65 notes, unknown gain units and an overlong release. Add the case to `test/warp/mus.test.mjs`. Run `npm run build:ui && node --test test/warp/mus.test.mjs`.

**Tip** · Compare current normalizeUnit behavior for 1 and 2. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · Numerical boundary table. Record the passing case name and observed result. Confirm the case ran.

### MUS-05

**Import a saved track as graph data** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [MUS-03](#mus-03), [MUS-04](#mus-04), [EV-04](#ev-04).

**In scope** · Import a saved track as graph data in `rust/project-warp/src/import_song.rs`.

**Out of scope** · Host path lookup or playback.

1. Read a verified project attachment and preserve original bytes, tempo, effects and loop flags.
2. Create one lane per patch and derive IDs from source revision, entity kind and ordinal. Mark assumed meter.

**Acceptance criteria** · IDs are stable, equal notes stay distinct and the blank lane remains visible.

**Test plan** · Import the same fixture twice with duplicate notes and one empty lane. Add the case to `rust/project-warp/tests/warp_mus.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_mus`.

**Tip** · Preserve the source tick resolution. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · Imported graph assertions and source identity. Record the passing case name and observed result. Confirm the case ran.

### MUS-06

**Lower one revision to a bounded plan** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-05](#mus-05).

**In scope** · Lower one revision to a bounded plan in `rust/project-warp/src/score_plan.rs`.

**Out of scope** · Native audio release.

1. Flatten clip occurrences with a stable channel map and preserve tick and effect units.
2. Apply backend limits to the expanded result. Reject overflow with offending IDs.

**Acceptance criteria** · Equivalent supported tracks survive. Over-budget plans never silently shorten.

**Test plan** · Round-trip an imported track, then repeat its pattern past the note cap. Add the case to `rust/project-warp/tests/warp_mus.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_mus`.

**Tip** · Compare musical values independently of temporary channel indices. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · Round-trip and expanded-limit cases. Record the passing case name and observed result. Confirm the case ran.

### MUS-07

**Edit one occurrence of a shared pattern** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-03](#mus-03).

**In scope** · Edit one occurrence of a shared pattern in `rust/project-warp/src/edit_note.rs`.

**Out of scope** · Multi-event selection or automation.

1. Address a note by placement, event and base revision. Copy the shared pattern version on local edit.
2. Publish the duration change and affected path while preserving the other placement.

**Acceptance criteria** · Only the selected occurrence changes. Both old placements remain intact on the parent.

**Test plan** · Change e21 from four ticks to two in one of two placements. Try a stale edit. Add the case to `rust/project-warp/tests/warp_mus.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_mus`.

**Tip** · Require an explicit separate scope for editing all linked repeats. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · Before and after path identities. Record the passing case name and observed result. Confirm the case ran.

### MUS-08

**Undo by appending an inverse edit** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [MUS-07](#mus-07).

**In scope** · Undo by appending an inverse edit in `rust/project-warp/src/inverse.rs`.

**Out of scope** · Rewriting shared history.

1. Record enough previous value and expected subject version for an inverse operation.
2. Append undo and redo as new revisions or surface a same-field conflict.

**Acceptance criteria** · Normal undo restores musical values. Conflicting undo does not overwrite the later edit.

**Test plan** · Edit, undo and redo, then repeat undo after another actor changes the event. Add the case to `rust/project-warp/tests/warp_mus.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_mus`.

**Tip** · Compare lineage as well as notes. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · Revision chain and conflict test. Record the passing case name and observed result. Confirm the case ran.

### MUS-09

**Save controlled project exports** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-06](#mus-06), [EV-07](#ev-07).

**In scope** · Save controlled project exports in `src/project-files.ts`.

**Out of scope** · Disk export or overwriting the original attachment.

1. Serialize the selected plan with explicit source and target revision and authorize the standard file operation.
2. Return the verified written revision and keep editor identities in the project.

**Acceptance criteria** · Only an authorized save advances the target. The original source remains available.

**Test plan** · Save a new attachment, simulate a base mismatch and reopen the saved version. Add the case to `test/warp/mus.test.mjs`. Run `npm run build:ui && node --test test/warp/mus.test.mjs`.

**Tip** · Use the existing evaluateFiles path through authenticated invocation. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/studio-bridge.ts)

**Definition of done** · File receipt and musical equivalence case. Record the passing case name and observed result. Confirm the case ran.

## Work on transport, ambient and witnessed audio

Begin with the bounded one-shot evidence from #92. Check #82–86 and #118 at integration. Keep advanced live controls unavailable until their own gates pass.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · Migration rows 15

[`src/node-ambient.ts`](../src/node-ambient.ts) · [`src/desk-app.ts`](../src/desk-app.ts) · [`src/studio-bridge.ts`](../src/studio-bridge.ts) · [`rust/src/bin/desk-synth.rs`](../rust/src/bin/desk-synth.rs) · [`audit/warp-playback.md`](../audit/warp-playback.md) · [`docs/rfcs/adr-witnessed-studio-effects.md`](../docs/rfcs/adr-witnessed-studio-effects.md)

**Related Desk issues** · [#60](https://github.com/flyingrobots/desk/issues/60) · [#70](https://github.com/flyingrobots/desk/issues/70) · [#74](https://github.com/flyingrobots/desk/issues/74) · [#81](https://github.com/flyingrobots/desk/issues/81) · [#82](https://github.com/flyingrobots/desk/issues/82) · [#83](https://github.com/flyingrobots/desk/issues/83) · [#84](https://github.com/flyingrobots/desk/issues/84) · [#85](https://github.com/flyingrobots/desk/issues/85) · [#86](https://github.com/flyingrobots/desk/issues/86) · [#92](https://github.com/flyingrobots/desk/issues/92) · [#118](https://github.com/flyingrobots/desk/issues/118)

### PLAY-01

**Model desired and observed transport** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [EV-06](#ev-06), [EV-09](#ev-09).

**In scope** · Model desired and observed transport in `rust/session-warp/src/transport.rs`.

**Out of scope** · Launching a process.

1. Represent source revision, desired state, pending replacement, observed state and generation separately.
2. Move to Starting on intent and Running only on matching evidence.

**Acceptance criteria** · Stopped generation stays retired. The UI can distinguish pending from running.

**Test plan** · Request play, delay start, stop, then return the old acknowledgment. Add the case to `rust/session-warp/tests/warp_play.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_play`.

**Tip** · Avoid a single playing Boolean. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/node-ambient.ts)

**Definition of done** · Generation transition cases. Record the passing case name and observed result. Confirm the case ran.

### PLAY-02

**Validate an entire Studio batch** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-04](#mus-04), [PLAY-01](#play-01).

**In scope** · Validate an entire Studio batch in `src/studio-bridge.ts`.

**Out of scope** · Executing parsed actions.

1. Route UI and typed chat requests through one normalized action decoder with explicit units.
2. Reject malformed or ambiguous batches before the first mutation and keep invalid controls out of speech.

**Acceptance criteria** · Invalid batches produce zero effects and an inspectable reason.

**Test plan** · Try a mixed valid and invalid pair, 17 actions and a valid 16-action batch. Add the case to `test/warp/play.test.mjs`. Run `npm run build:ui && node --test test/warp/play.test.mjs`.

**Tip** · Preserve legacy final-fence parsing as input only. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/studio-bridge.ts)

**Definition of done** · Batch refusal and control leakage tests. Record the passing case name and observed result. Confirm the case ran.

### PLAY-03

**Issue one witnessed track start** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [MUS-06](#mus-06), [PLAY-01](#play-01), [FX-03](#fx-03). Verify #75, #82–84 and the selected native numerical contract before enabling any live start.

**In scope** · Issue one witnessed track start in `src/node-ambient.ts`.

**Out of scope** · Live editing or automatic looping.

1. Bind immutable score plan, target profile, gain, range and generation to a claim.
2. Adapt playTrack to report exact launch, failure and terminal observations by attempt.

**Acceptance criteria** · One eligible start, no device success inferred from launch, one explicit unavailable result.

**Test plan** · Run one synthetic event through a counting player and the missing-player path. Add the case to `test/warp/play.test.mjs`. Run `npm run build:ui && node --test test/warp/play.test.mjs`.

**Tip** · Count both native and fallback launch ports. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/node-ambient.ts)

**Definition of done** · Single-event and missing-player traces. Record the passing case name and observed result. Confirm the case ran.

### PLAY-04

**Arbitrate replacements and stop** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [PLAY-03](#play-03), [FX-05](#fx-05), [FX-07](#fx-07).

**In scope** · Arbitrate replacements and stop in `rust/session-warp/src/transport.rs`.

**Out of scope** · Mix effects.

1. Queue one replacement and invalidate previous pending starts on stop.
2. Wait for observed silence or verified generation fencing before the next release.

**Acceptance criteria** · No revival or overlapping music. Uncertain stop blocks conflicting output.

**Test plan** · Start A, queue B, request stop, then acknowledge A. Repeat with stop timeout. Add the case to `rust/session-warp/tests/warp_play.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_play`.

**Tip** · Preserve emergency halt during storage failure. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/node-ambient.ts)

**Definition of done** · Two replacement schedules. Record the passing case name and observed result. Confirm the case ran.

### PLAY-05

**Bind ambient to session lifetime** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [PLAY-04](#play-04), [SES-04](#ses-04), [CFG-09](#cfg-09).

**In scope** · Bind ambient to session lifetime in `src/desk-app.ts`.

**Out of scope** · Changing the ambient generator.

1. Emit a fresh ambient start only for active enabled sessions without foreground music.
2. On mute or suspend revoke pending ambient. Do not restart on drawer navigation.

**Acceptance criteria** · At most one source owns foreground. Only a fresh permitted generation resumes.

**Test plan** · Toggle setting while startup is held, change views, play a track, suspend and resume. Add the case to `test/warp/play.test.mjs`. Run `npm run build:ui && node --test test/warp/play.test.mjs`.

**Tip** · Inspect eager start in both boot and settings routes. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/desk-app.ts)

**Definition of done** · Ambient lifecycle call sequence. Record the passing case name and observed result. Confirm the case ran.

### PLAY-06

**Apply mix and speech attenuation** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [PLAY-05](#play-05), [SAY-04](#say-04).

**In scope** · Apply mix and speech attenuation in `rust/session-warp/src/mix.rs`.

**Out of scope** · Writing to the song revision.

1. Keep saved level, session override and active speech claims separate with explicit gain scale.
2. Compute one effective gain and restore it when the last speech claim ends.

**Acceptance criteria** · The final level equals the latest user preference. No saved patch changes.

**Test plan** · Overlap two speech claims, change master level and close them in reverse. Add the case to `rust/session-warp/tests/warp_play.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_play`.

**Tip** · Keep zero gain valid. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/node-ambient.ts)

**Definition of done** · Level timeline with overlapping speech. Record the passing case name and observed result. Confirm the case ran.

### PLAY-07

**Anchor musical time exactly** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [PLAY-01](#play-01), [CLK-01](#clk-01).

**In scope** · Anchor musical time exactly in `rust/session-warp/src/beat.rs`.

**Out of scope** · PCM generation.

1. Represent meter, ticks per beat, rate and tempo segments with rational conversion from a shared origin.
2. Compute half-open bar ranges and wrap loop iteration without resetting absolute output position.

**Acceptance criteria** · The first bar spans 88200 frames. No cumulative tick rounding or reversed frame occurs.

**Test plan** · At 120 BPM and 44100 Hz compare 16 ticks at four ticks per beat, then cross a tempo change. Add the case to `rust/session-warp/tests/warp_play.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_play`.

**Tip** · One tick spans 5512.5 frames in this fixture. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/node-ambient.ts)

**Definition of done** · Golden frame vectors across tempo and loop boundaries. Record the passing case name and observed result. Confirm the case ran.

### PLAY-08

**Correlate transport telemetry** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [PLAY-03](#play-03), [PLAY-07](#play-07).

**In scope** · Correlate transport telemetry in `src/node-ambient.ts`.

**Out of scope** · Drawing a simulated signal.

1. Tag returned telemetry with generation, coverage, frame position, rate and origin.
2. Reject stale or impossible samples and retain unknown when the adapter lacks position.

**Acceptance criteria** · Only current evidence can update the playhead or level display.

**Test plan** · Deliver an old WAVE slice after replacement, a malformed slice and a valid new slice. Add the case to `test/warp/play.test.mjs`. Run `npm run build:ui && node --test test/warp/play.test.mjs`.

**Tip** · Use parseWaveLine and selectTelemetrySlice without upgrading their evidence level. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/node-ambient.ts)

**Definition of done** · Telemetry provenance and stale sample checks. Record the passing case name and observed result. Confirm the case ran.

### PLAY-09

**Route Studio chat actions once** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [PLAY-02](#play-02), [PLAY-04](#play-04), [STR-08](#str-08).

**In scope** · Route Studio chat actions once in `src/desk-app.ts`.

**Out of scope** · MCP scheduling.

1. Consume the accepted typed batch linked to the reply and resolve project paths under the caller’s cut.
2. Remove the alternate host execution path for declined, canceled or failed work.

**Acceptance criteria** · Only one authorized intent is released. No stale control reaches speech or player.

**Test plan** · Supply a valid direct action and its duplicate parsed fence, then cancel a different reply. Add the case to `test/warp/play.test.mjs`. Run `npm run build:ui && node --test test/warp/play.test.mjs`.

**Tip** · Check both msg.studioActions and fallback parsing. [Design](../docs/topics/workspace/warp-runtime.md#studio-and-ambient-music) · [Source](../src/desk-app.ts)

**Definition of done** · Chat-to-player integration counts. Record the passing case name and observed result. Confirm the case ran.

## Work on track editor and Kitten collaboration

The mockups and proposed controls live in Music Studio on WARP. Ship stopped previews before live replacements. Refuse unsupported controls visibly.

**Start here** · [Design](../docs/topics/workspace/music-studio.md) · Migration rows 15

[`src/ui/synth-studio-drawer.ts`](../src/ui/synth-studio-drawer.ts) · [`src/desk-app.ts`](../src/desk-app.ts) · [`src/ui/synth-stage.ts`](../src/ui/synth-stage.ts) · [`test/workspace-scene.test.mjs`](../test/workspace-scene.test.mjs)

**Related Desk issues** · [#8](https://github.com/flyingrobots/desk/issues/8) · [#65](https://github.com/flyingrobots/desk/issues/65) · [#85](https://github.com/flyingrobots/desk/issues/85) · [#118](https://github.com/flyingrobots/desk/issues/118)

### ED-01

**Show actual occupied bars** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-06](#mus-06), [PLAY-07](#play-07), [UI-06](#ui-06). Require a verified project attachment and song graph under #3 and #8 before live editing.

**In scope** · Show actual occupied bars in `src/ui/synth-studio-drawer.ts`.

**Out of scope** · Live transport switching.

1. Project note spans onto half-open visible bar ranges for each stable lane.
2. Replace stepPatternBar and guessed chords in arrangement mode with occupancy and unknown states.

**Acceptance criteria** · Only bars intersecting an actual event light up.

**Test plan** · Render an empty lane, a note ending at a bar line and one spanning it. Add the case to `test/warp/ed.test.mjs`. Run `npm run build:ui && node --test test/warp/ed.test.mjs`.

**Tip** · Compute intersections rather than note starts alone. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Fixed-width rendered rows. Record the passing case name and observed result. Confirm the case ran.

### ED-02

**Retain a lane and range selection** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [ED-01](#ed-01), [UI-05](#ui-05).

**In scope** · Retain a lane and range selection in `rust/session-warp/src/studio_view.rs`.

**Out of scope** · Seeking or triggering notes.

1. Store lane ID, anchor bar, end bar, view mode and zoom independently of playhead.
2. Resolve lane removal to an eligible successor and preserve stable IDs under reorder.

**Acceptance criteria** · The range normalizes correctly. No playback intent exists.

**Test plan** · Select bars 7–10 backward and reorder the lane list. Add the case to `rust/session-warp/tests/warp_ed.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ed`.

**Tip** · Convert one-based bar labels to half-open ticks only once. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Normalized selection assertions. Record the passing case name and observed result. Confirm the case ran.

### ED-03

**Wire keyboard and pointer selection** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ED-02](#ed-02), [UI-08](#ui-08).

**In scope** · Wire keyboard and pointer selection in `src/ui/synth-studio-drawer.ts`.

**Out of scope** · Dragging musical notes.

1. Map arrows, shifted range extension and ruler drag to the same selection rewrite.
2. Keep modes 1, 2 and 3 scoped to Studio. Collapse to one lane on narrow terminals.

**Acceptance criteria** · Same committed selection. No stale hit or shortcut leakage to the composer.

**Test plan** · Select identical ranges by mouse and keyboard, resize and release an old drag. Add the case to `test/warp/ed.test.mjs`. Run `npm run build:ui && node --test test/warp/ed.test.mjs`.

**Tip** · Keep Tab for workspace focus. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Wide and narrow terminal cell tests. Record the passing case name and observed result. Confirm the case ran.

### ED-04

**Edit one duration in the inspector** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ED-03](#ed-03), [MUS-07](#mus-07).

**In scope** · Edit one duration in the inspector in `src/ui/synth-studio-drawer.ts`.

**Out of scope** · Batch editing.

1. Use Enter to select an event and begin a graph-owned value draft.
2. Show old and new tick counts. Escape discards and Enter submits a guarded edit.

**Acceptance criteria** · One revision changes only the selected occurrence. No preview mutation leaks.

**Test plan** · Change e21 from four to two, cancel once and retry successfully. Add the case to `test/warp/ed.test.mjs`. Run `npm run build:ui && node --test test/warp/ed.test.mjs`.

**Tip** · Do not commit individual arrow increments as song edits. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Readback after discard and commit. Record the passing case name and observed result. Confirm the case ran.

### ED-05

**Extend note inspector and undo** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ED-04](#ed-04), [MUS-08](#mus-08).

**In scope** · Extend note inspector and undo in `src/ui/synth-studio-drawer.ts`.

**Out of scope** · Adding a piano roll.

1. Reuse the draft control for pitch, start and velocity with explicit units.
2. Bind U and Shift+U to inverse and redo only when the inspector owns focus.

**Acceptance criteria** · Invalid edits stay local. Valid musical values round-trip through history.

**Test plan** · Try an illegal pitch, adjust velocity and undo then redo. Add the case to `test/warp/ed.test.mjs`. Run `npm run build:ui && node --test test/warp/ed.test.mjs`.

**Tip** · Handle out-of-date event IDs visibly. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Field boundary and undo tests. Record the passing case name and observed result. Confirm the case ran.

### ED-06

**Control monitor mute, solo and loop** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ED-03](#ed-03), [PLAY-06](#play-06).

**In scope** · Control monitor mute, solo and loop in `rust/session-warp/src/monitor.rs`.

**Out of scope** · Permanent mix automation.

1. Store M, S and L overrides against stable lane and range references.
2. Compute solo mask first and explicit mute last. Preserve a valid silent output.

**Acceptance criteria** · Only the expected lanes remain and the saved score is unchanged.

**Test plan** · Solo two lanes, mute one, then both and inspect the saved revision. Add the case to `rust/session-warp/tests/warp_ed.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_ed`.

**Tip** · Keep monitoring independent of source edits. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Mix-mask and loop assertions. Record the passing case name and observed result. Confirm the case ran.

### ED-07

**Audition two stopped revisions** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [ED-06](#ed-06), [PLAY-04](#play-04), [MUS-06](#mus-06).

**In scope** · Audition two stopped revisions in `src/desk-app.ts`.

**Out of scope** · Seamless switching.

1. Resolve A and B from the same range, origin, pre-roll, gain and render profile.
2. Issue distinct live claims on Hear A and Hear B. Label unmatched states as independent previews.

**Acceptance criteria** · No overlapping release. Comparable requests differ only by the intended edit and identity.

**Test plan** · Attempt B during A, then stop A and compare equal-range requests. Add the case to `test/warp/ed.test.mjs`. Run `npm run build:ui && node --test test/warp/ed.test.mjs`.

**Tip** · Hide unsupported range restart instead of silently playing the full song. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/desk-app.ts)

**Definition of done** · A/B plan comparison and stop ordering. Record the passing case name and observed result. Confirm the case ran.

### ED-08

**Save an explicit lane mute edit** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ED-06](#ed-06), [MUS-09](#mus-09).

**In scope** · Save an explicit lane mute edit in `rust/project-warp/src/mix_edit.rs`.

**Out of scope** · Persisting temporary solo state.

1. Translate Save mix into a proposal for supported lane mute changes at the selected base.
2. Validate the whole set and append a revision while retaining raw events.

**Acceptance criteria** · Only explicit supported changes persist. Unmute restores original events.

**Test plan** · Toggle mute, discard, then keep and reopen. Try unsupported overrides. Add the case to `rust/project-warp/tests/warp_ed.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_ed`.

**Tip** · Lower mute to suppressed output while keeping the source notes. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Saved versus monitor-only comparison. Record the passing case name and observed result. Confirm the case ran.

### ED-09

**Attach a selection to a Kitten request** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ED-03](#ed-03), [POST-07](#post-07), [HIST-04](#hist-04).

**In scope** · Attach a selection to a Kitten request in `src/desk-app.ts`.

**Out of scope** · Sending on idle or delegating playback.

1. Bind K to a removable reference with revision, lane and range in a review composer.
2. Preserve existing text and require explicit send. Limit disclosure to authorized selected content.

**Acceptance criteria** · The original chip stays pinned. No unauthorized notes or automatic request leave.

**Test plan** · Change selection before send and try a denied lane. Add the case to `test/warp/ed.test.mjs`. Run `npm run build:ui && node --test test/warp/ed.test.mjs`.

**Tip** · Scope the chip separately from ordinary draft text. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/desk-app.ts)

**Definition of done** · Captured request and denial result. Record the passing case name and observed result. Confirm the case ran.

### ED-10

**Record a Kitten edit proposal** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ED-09](#ed-09), [RUN-06](#run-06), [MUS-07](#mus-07).

**In scope** · Record a Kitten edit proposal in `rust/project-warp/src/proposal.rs`.

**Out of scope** · Mutating the head on receipt.

1. Validate bounded typed operations against the chip and store base, event IDs, rationale, invocation and author.
2. Project a before and after view without moving the song head or launching audio.

**Acceptance criteria** · Only the in-scope suggestion appears. The song and player stay unchanged.

**Test plan** · Submit a duration edit, an out-of-range edit and a playback request. Add the case to `rust/project-warp/tests/warp_ed.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_ed`.

**Tip** · A proposal is data until a separate acceptance. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Proposal provenance and immutable head. Record the passing case name and observed result. Confirm the case ran.

### ED-11

**Review and resolve competing edits** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [ED-10](#ed-10), [ED-07](#ed-07).

**In scope** · Review and resolve competing edits in `src/ui/synth-studio-drawer.ts`.

**Out of scope** · Automatic merging.

1. Render Base, Yours and Proposed for conflicting event values. Require a new preview for disjoint rebases.
2. Wire Keep, Discard and View chat. Accept a validated batch with one head comparison.

**Acceptance criteria** · No lost edit or partial batch. Closing never accepts. A matching choice advances once.

**Test plan** · Change the same field midway, accept twice and close a different suggestion. Add the case to `test/warp/ed.test.mjs`. Run `npm run build:ui && node --test test/warp/ed.test.mjs`.

**Tip** · Recheck grants at acceptance even after a successful preview. [Design](../docs/topics/workspace/music-studio.md) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Conflict and duplicate-acceptance trace. Record the passing case name and observed result. Confirm the case ran.

## Work on composition history and remix

These slices work toward Desk #8. Store score history in the Desk project. A musical bar, a causal commit and a player frame are different coordinates.

**Start here** · [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · Migration rows 15, 20

[`src/ui/synth-studio-drawer.ts`](../src/ui/synth-studio-drawer.ts) · [`src/studio-bridge.ts`](../src/studio-bridge.ts) · [`docs/rfcs/0017-listen-to-a-counterfactual.md`](../docs/rfcs/0017-listen-to-a-counterfactual.md)

**Related Desk issues** · [#3](https://github.com/flyingrobots/desk/issues/3) · [#8](https://github.com/flyingrobots/desk/issues/8) · [#142](https://github.com/flyingrobots/desk/issues/142)

### CUT-01

**Insert, move and delete a note** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-07](#mus-07).

**In scope** · Insert, move and delete a note in `rust/project-warp/src/edit_note.rs`.

**Out of scope** · Changing Echo core.

1. Extend the single-event operation with insert, reposition and remove against an expected event version.
2. Append one change per gesture and retain the old event on historical reads.

**Acceptance criteria** · Identities remain distinct and earlier placements still resolve.

**Test plan** · Add two identical events, move one, then remove the other. Add the case to `rust/project-warp/tests/warp_cut.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_cut`.

**Tip** · Reuse the copy-on-write behavior from MUS-07. [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Three edits with old and new coordinates. Record the passing case name and observed result. Confirm the case ran.

### CUT-02

**Edit patch and effect atoms** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-02](#mus-02), [MUS-04](#mus-04).

**In scope** · Edit patch and effect atoms in `rust/project-warp/src/parameters.rs`.

**Out of scope** · New DSP algorithms.

1. Version one patch parameter and the existing delay and reverb settings with explicit unit tags.
2. Create a new scoped revision on each accepted edit. Reject invalid feedback or gain.

**Acceptance criteria** · Both edits have independent parents. The rejected batch is invisible.

**Test plan** · Change cutoff and delay separately, then fail a malformed batch. Add the case to `rust/project-warp/tests/warp_cut.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_cut`.

**Tip** · Retain the exact prior numerical profile. [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Parameter delta and rejection cases. Record the passing case name and observed result. Confirm the case ran.

### CUT-03

**Commit a tempo change** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [PLAY-07](#play-07), [MUS-01](#mus-01).

**In scope** · Commit a tempo change in `rust/project-warp/src/tempo.rs`.

**Out of scope** · Time stretching or changing current playback.

1. Validate BPM against the selected backend and create a new tempo revision.
2. Keep absolute note ticks and deterministic segment origin.

**Acceptance criteria** · Only the new plan’s frame mapping changes.

**Test plan** · Change BPM, inspect the previous plan and refuse an out-of-range request. Add the case to `rust/project-warp/tests/warp_cut.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_cut`.

**Tip** · Branch tempo is independent of monitor position. [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Two tempo plans with unchanged ticks. Record the passing case name and observed result. Confirm the case ran.

### CUT-04

**Expose edit controls in F8** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [ED-04](#ed-04), [CUT-01](#cut-01), [CUT-02](#cut-02), [CUT-03](#cut-03).

**In scope** · Expose edit controls in F8 in `src/ui/synth-studio-drawer.ts`.

**Out of scope** · Live audio automation.

1. Add insert, move, delete and validated patch, BPM and FX edits to the focused inspector.
2. Show units and a before and after value. Commit once on confirmation.

**Acceptance criteria** · Each accepted gesture produces one causal change. Canceled gestures produce none.

**Test plan** · Perform each command from keyboard and cancel a pointer edit after resize. Add the case to `test/warp/cut.test.mjs`. Run `npm run build:ui && node --test test/warp/cut.test.mjs`.

**Tip** · Avoid sending editor keys to the chat composer. [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Gesture-to-edit tests. Record the passing case name and observed result. Confirm the case ran.

### CUT-05

**Reconstruct an exact historical track** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CUT-01](#cut-01), [CUT-02](#cut-02), [CUT-03](#cut-03), [MUS-06](#mus-06), [IO-03](#io-03).

**In scope** · Reconstruct an exact historical track in `rust/project-warp/src/historical_score.rs`.

**Out of scope** · Playback.

1. Resolve the requested commit and its pinned numerical profile, then lower that exact revision.
2. Refuse missing dependencies instead of consulting the latest song.

**Acceptance criteria** · Its canonical TrackSpec matches the saved second version and excludes the bells.

**Test plan** · Build bass, pad, bells in three commits. Reopen and select commit two. Add the case to `rust/project-warp/tests/warp_cut.rs`. Run `cargo test --locked --manifest-path rust/project-warp/Cargo.toml --test warp_cut`.

**Tip** · Include delay and reverb in equality checks. [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Three canonical fixtures before and after reopen. Record the passing case name and observed result. Confirm the case ran.

### CUT-06

**Scrub edits independently of playhead** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CUT-05](#cut-05), [ED-03](#ed-03).

**In scope** · Scrub edits independently of playhead in `src/ui/synth-studio-drawer.ts`.

**Out of scope** · Implicit audition or undo.

1. Put an edit cursor in Changes with Left, Right, Home, End and pointer selection.
2. Render author, operation and original head separately from the selected revision.

**Acceptance criteria** · No out-of-range selection, live head movement or player start.

**Test plan** · Scrub empty, single and three-commit histories and press both ends repeatedly. Add the case to `test/warp/cut.test.mjs`. Run `npm run build:ui && node --test test/warp/cut.test.mjs`.

**Tip** · Move by parent links rather than note ticks. [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Bounds and silent navigation tests. Record the passing case name and observed result. Confirm the case ran.

### CUT-07

**Audition a historical commit** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [CUT-06](#cut-06), [ED-07](#ed-07).

**In scope** · Audition a historical commit in `src/desk-app.ts`.

**Out of scope** · Starting playback on cursor movement.

1. Bind Hear this cut to the selected immutable score and range.
2. Check current playback authority and show refusal for unavailable audio.

**Acceptance criteria** · The first attempt keeps the chosen bytes. The denied request has no player call.

**Test plan** · Select the pad commit, request playback, move the cursor and deny a second request. Add the case to `test/warp/cut.test.mjs`. Run `npm run build:ui && node --test test/warp/cut.test.mjs`.

**Tip** · A past grant explains the score but cannot recreate a device. [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Pinned request and refusal outcome. Record the passing case name and observed result. Confirm the case ran.

### CUT-08

**Fork a named remix from F8** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CUT-06](#cut-06), [MUS-08](#mus-08), [REW-04](#rew-04).

**In scope** · Fork a named remix from F8 in `src/desk-app.ts`.

**Out of scope** · Overwriting the original song.

1. Confirm the selected parent and new child name before allocating a branch.
2. Route the next edit only to the child and let the user inspect either lineage.

**Acceptance criteria** · The parent still contains the bells. The child inherits permissions effective at two.

**Test plan** · Fork at commit two, delete a note and reopen the original third commit. Add the case to `test/warp/cut.test.mjs`. Run `npm run build:ui && node --test test/warp/cut.test.mjs`.

**Tip** · Keep offline creation separate from live activation. [Design](../docs/topics/workspace/music-studio.md#history-and-remix-in-f8) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Parent and child roots after restart. Record the passing case name and observed result. Confirm the case ran.

## Work on native transport and Jam controls

Check the accepted one-shot scope and the upstream Studio gates in #91–93 first. Keep unsupported operations disabled pending independent evidence.

**Start here** · [Design](../docs/topics/workspace/music-studio.md#how-a-live-edit-reaches-the-player) · Migration rows 15

[`rust/src/bin/desk-jam.rs`](../rust/src/bin/desk-jam.rs) · [`rust/src/bin/desk-synth.rs`](../rust/src/bin/desk-synth.rs) · [`scripts/desk-jam-mcp.mjs`](../scripts/desk-jam-mcp.mjs) · [`src/studio-bridge.ts`](../src/studio-bridge.ts)

**Related Desk issues** · [#75](https://github.com/flyingrobots/desk/issues/75) · [#76](https://github.com/flyingrobots/desk/issues/76) · [#83](https://github.com/flyingrobots/desk/issues/83) · [#91](https://github.com/flyingrobots/desk/issues/91) · [#92](https://github.com/flyingrobots/desk/issues/92) · [#93](https://github.com/flyingrobots/desk/issues/93) · [#117](https://github.com/flyingrobots/desk/issues/117)

### JAM-01

**Reject bad native score input** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MUS-04](#mus-04).

**In scope** · Reject bad native score input in `rust/src/bin/desk-synth.rs`.

**Out of scope** · Changing demo sound.

1. Separate explicit demo mode from stdin score decode. Bound bytes and records before allocating.
2. Return a typed failure on malformed input instead of a default score.

**Acceptance criteria** · No invalid input selects demo or reaches playback.

**Test plan** · Supply a valid fixture, a malformed line, empty stdin and one over the limit to the decoder. Add the case to the unit tests beside the native parser or transport handler. Run `cargo test --locked -p desk-core --bin desk-synth`.

**Tip** · Exercise the decoder without spawning afplay. [Design](../docs/topics/workspace/music-studio.md#how-a-live-edit-reaches-the-player) · [Source](../rust/src/bin/desk-jam.rs)

**Definition of done** · Exact-limit and over-limit parser tests. Record the passing case name and observed result. Confirm the case ran.

### JAM-02

**Compare bridge and native units** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [JAM-01](#jam-01), [MUS-06](#mus-06).

**In scope** · Compare bridge and native units in `rust/src/bin/desk-synth.rs`.

**Out of scope** · Changing upstream renderer math.

1. Feed canonical fixture bytes from the bridge to native decode under a pinned unit profile.
2. Compare resulting gain, ticks and frame coordinates before DSP.

**Acceptance criteria** · They map to 0, .001, .002, .65 and 1 at the DSP boundary.

**Test plan** · Check per-thousand gains 0, 1, 2, 650 and 1000 under the correct profile. Add the case to the unit tests beside the native parser or transport handler. Run `cargo test --locked -p desk-core --bin desk-synth`.

**Tip** · Check Studio #3 support before enabling the profile. [Design](../docs/topics/workspace/music-studio.md#how-a-live-edit-reaches-the-player) · [Source](../rust/src/bin/desk-jam.rs)

**Definition of done** · Cross-language golden plan. Record the passing case name and observed result. Confirm the case ran.

### JAM-03

**Confirm Jam readiness** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FX-03](#fx-03).

**In scope** · Confirm Jam readiness in `rust/src/bin/desk-jam.rs`.

**Out of scope** · Claiming audible output.

1. Add an attempt-bound ready response after initialization and separate applied-control reports.
2. Keep startup pending until the response and make timeout or stop terminal for that generation.

**Acceptance criteria** · A stale acknowledgment cannot revive Jam. Readiness never implies sound.

**Test plan** · Exercise a ready fixture, delayed ready and stop before ready. Add the case to the unit tests beside the native parser or transport handler. Run `cargo test --locked -p desk-core --bin desk-jam`.

**Tip** · Test the protocol handler without opening a real device. [Design](../docs/topics/workspace/music-studio.md#how-a-live-edit-reaches-the-player) · [Source](../rust/src/bin/desk-jam.rs)

**Definition of done** · Correlated startup transcript. Record the passing case name and observed result. Confirm the case ran.

### JAM-04

**Move MCP requests behind admission** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [JAM-03](#jam-03), [PLAY-02](#play-02), [FX-03](#fx-03).

**In scope** · Move MCP requests behind admission in `scripts/desk-jam-mcp.mjs`.

**Out of scope** · Changing the MCP tool names.

1. Map tempo, claim channel, patch, notes and mute into one typed session request per tool call.
2. Require committed project intent before writing stdin. Read status from admitted observations.

**Acceptance criteria** · Every authorized write follows its receipt. No local optimistic success survives rejection.

**Test plan** · Invoke each tool with a valid then revoked actor and compare write counts. Add the case to `test/warp/jam.test.mjs`. Run `npm run build:ui && node --test test/warp/jam.test.mjs`.

**Tip** · Keep the existing private channel cache out of status authority. [Design](../docs/topics/workspace/music-studio.md#how-a-live-edit-reaches-the-player) · [Source](../scripts/desk-jam-mcp.mjs)

**Definition of done** · Five operation cases and no-write denial. Record the passing case name and observed result. Confirm the case ran.

### JAM-05

**Report the first mutable bar** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [JAM-03](#jam-03), [PLAY-07](#play-07).

**In scope** · Report the first mutable bar in `rust/src/bin/desk-jam.rs`.

**Out of scope** · Seamless streaming backend replacement.

1. Observe the last rendered bar, generation, frame origin and sample rate before accepting edits.
2. Acknowledge a planned change only for a still-mutable boundary.

**Acceptance criteria** · Nine is unavailable. Ten can be scheduled without claiming device output.

**Test plan** · Render through nine while eight is current. Request nine then ten. Add the case to the unit tests beside the native parser or transport handler. Run `cargo test --locked -p desk-core --bin desk-jam`.

**Tip** · The alternating WAV files represent render-ahead. [Design](../docs/topics/workspace/music-studio.md#how-a-live-edit-reaches-the-player) · [Source](../rust/src/bin/desk-jam.rs)

**Definition of done** · Boundary receipt and stale generation case. Record the passing case name and observed result. Confirm the case ran.

### JAM-06

**Schedule a live change visibly** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [JAM-05](#jam-05), [JAM-04](#jam-04), [PLAY-08](#play-08), [CUT-04](#cut-04).

**In scope** · Schedule a live change visibly in `src/desk-app.ts`.

**Out of scope** · Guaranteeing live switching on unsupported players.

1. Choose the first unsealed bar with sufficient lead time and bind the new revision.
2. Show saved, queued and applied separately. If unsupported offer a restart and never guess.

**Acceptance criteria** · The view reports ten or a later confirmed target. Unknown status remains visible.

**Test plan** · Submit during bar eight with nine sealed. Reject a missed boundary and deliver a late acknowledgment. Add the case to `test/warp/jam.test.mjs`. Run `npm run build:ui && node --test test/warp/jam.test.mjs`.

**Tip** · Use the player’s generation and absolute frame as well as musical bar. [Design](../docs/topics/workspace/music-studio.md#how-a-live-edit-reaches-the-player) · [Source](../rust/src/bin/desk-jam.rs)

**Definition of done** · Terminal trace for deferred and unsupported changes. Record the passing case name and observed result. Confirm the case ran.

### JAM-07

**Prove one witnessed note** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [PLAY-03](#play-03), [PLAY-08](#play-08), [JAM-02](#jam-02), [FX-08](#fx-08).

**In scope** · Prove one witnessed note in `test/warp/jam.test.mjs`.

**Out of scope** · Upgrading the Studio dependency.

1. Drive one synthetic event through the actual score path with an instrumented output port.
2. Capture the intent, render identity, attempt, termination and offline reconstruction.

**Acceptance criteria** · One allowed launch and zero launches on replay. Missing hardware prevents stronger claims.

**Test plan** · Run success, missing backend, delayed stop and offline replay. Use `test/warp/jam.test.mjs`. Run `npm run build:ui && node --test test/warp/jam.test.mjs`.

**Tip** · Require upstream verification before treating #92 or #93 as complete. [Design](../docs/topics/workspace/music-studio.md#how-a-live-edit-reaches-the-player) · [Source](../rust/src/bin/desk-jam.rs)

**Definition of done** · Evidence chain and explicit coverage limits. Record the passing case name and observed result. Confirm the case ran.

## Work on typing and Kitten instruments

Inspect 3541163 for src/typing.ts, src/node-typing.ts and test/typing.test.mjs. Keep inputs responsive even when no instrument exists.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#typing-sounds) · Migration rows 11

[`src/desk-app.ts`](../src/desk-app.ts) · [`rust/src/bin/desk-synth.rs`](../rust/src/bin/desk-synth.rs) · [`test/agents.test.mjs`](../test/agents.test.mjs)

**Related Desk issues** · [#86](https://github.com/flyingrobots/desk/issues/86) · [#91](https://github.com/flyingrobots/desk/issues/91) · [#121](https://github.com/flyingrobots/desk/issues/121)

### KEY-01

**Map admitted inputs into note groups** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [POST-02](#post-02), [CFG-02](#cfg-02).

**In scope** · Map admitted inputs into note groups in `rust/session-warp/src/key_note.rs`.

**Out of scope** · Playing or scheduling notes.

1. Use prototype row, column, modifier and special-key mapping with committed instrument and level settings.
2. Emit resolved pitch, duration, gain and pan per eligible event. Ignore refused edits and duplicate IDs.

**Acceptance criteria** · Only admitted events yield groups. One accepted Enter produces one chord.

**Test plan** · Exercise Shift, Enter, Space, Delete and a rejected key. Add the case to `rust/session-warp/tests/warp_key.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_key`.

**Tip** · Store the event reference without a second raw keystroke log. [Design](../docs/topics/workspace/warp-runtime.md#typing-sounds) · [Source](../src/desk-app.ts)

**Definition of done** · Key vectors and group counts. Record the passing case name and observed result. Confirm the case ran.

### KEY-02

**Quantize to the transport grid** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [KEY-01](#key-01), [PLAY-07](#play-07).

**In scope** · Quantize to the transport grid in `rust/session-warp/src/key_grid.rs`.

**Out of scope** · Adding latency to draft edits.

1. Use checked rational arithmetic to round up to a sixteenth, preserving exact boundaries.
2. Select Mixed by subdivision and use the selected fixed instrument as an override.

**Acceptance criteria** · The first stays at 125 and the next targets 250. Missing beat releases immediately.

**Test plan** · At 120 BPM test 125 and 130 ms with and without a valid beat anchor. Add the case to `rust/session-warp/tests/warp_key.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_key`.

**Tip** · Do not use the screen refresh clock. [Design](../docs/topics/workspace/warp-runtime.md#typing-sounds) · [Source](../src/desk-app.ts)

**Definition of done** · Timing vectors and instrument table. Record the passing case name and observed result. Confirm the case ran.

### KEY-03

**Limit Kitten and key bursts** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [KEY-02](#key-02), [STR-05](#str-05).

**In scope** · Limit Kitten and key bursts in `rust/session-warp/src/key_grid.rs`.

**Out of scope** · Text filtering policy.

1. Use visible accepted deltas and per-speaker timing, excluding diagnostics and whitespace.
2. Implement stable voice limits, lateness drop and rescheduling only for unreleased groups.

**Acceptance criteria** · A superseded schedule cannot fire. No stale note follows mute.

**Test plan** · Burst two speakers, change tempo and mute at the boundary. Add the case to `rust/session-warp/tests/warp_key.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_key`.

**Tip** · Reuse the prototype 125 ms speaker interval as a policy value. [Design](../docs/topics/workspace/warp-runtime.md#typing-sounds) · [Source](../src/desk-app.ts)

**Definition of done** · Voice allocation and stale group assertions. Record the passing case name and observed result. Confirm the case ran.

### KEY-04

**Bind the live synth port** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [KEY-03](#key-03), [JAM-01](#jam-01), [FX-03](#fx-03).

**In scope** · Bind the live synth port in `src/node-typing.ts`.

**Out of scope** · Changing pitch rules.

1. Verify support for live mode before launching a synth and validate packet ranges.
2. Send only authorized groups. Record queue refusal and stop on suspend or stream loss.

**Acceptance criteria** · Typing continues. Denied and replayed events produce no synth writes.

**Test plan** · Simulate unavailable synth, backpressure, mute and cold replay. Add the case to `test/warp/key.test.mjs`. Run `npm run build:ui && node --test test/warp/key.test.mjs`.

**Tip** · A writable pipe provides no evidence of output. [Design](../docs/topics/workspace/warp-runtime.md#typing-sounds) · [Source](../src/desk-app.ts)

**Definition of done** · Packet and zero-write counters. Record the passing case name and observed result. Confirm the case ran.

## Work on visual reactions and truthful status

Separate purely decorative animation from claims about agents or devices. Review #60 and #85 together.

**Start here** · [Design](../docs/topics/workspace/warp-runtime.md#visual-state-and-reactions) · Migration rows 13

[`src/ui/agent-faces.ts`](../src/ui/agent-faces.ts) · [`src/ui/starfield.ts`](../src/ui/starfield.ts) · [`src/ui/braille-waveform.ts`](../src/ui/braille-waveform.ts) · [`src/ui/synth-studio-drawer.ts`](../src/ui/synth-studio-drawer.ts) · [`test/agent-faces.test.mjs`](../test/agent-faces.test.mjs)

**Related Desk issues** · [#60](https://github.com/flyingrobots/desk/issues/60) · [#85](https://github.com/flyingrobots/desk/issues/85) · [#121](https://github.com/flyingrobots/desk/issues/121)

### VIS-01

**Project actor activity** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [STR-05](#str-05), [SAY-05](#say-05), [INT-01](#int-01).

**In scope** · Project actor activity in `src/ui/agent-faces.ts`.

**Out of scope** · Creating bids or advancing playback.

1. Derive badges independently for bidding, thinking, replying, speaking and paused from their source IDs.
2. Clear only the status belonging to a completed attempt.

**Acceptance criteria** · The current speaker stays visible and no status grants the floor.

**Test plan** · Overlap generation and speech. Finish an older attempt late. Add the case to `test/warp/vis.test.mjs`. Run `npm run build:ui && node --test test/warp/vis.test.mjs`.

**Tip** · Use progress evidence for speaking. [Design](../docs/topics/workspace/warp-runtime.md#visual-state-and-reactions) · [Source](../src/ui/agent-faces.ts)

**Definition of done** · Activity matrix and stale end case. Record the passing case name and observed result. Confirm the case ran.

### VIS-02

**Expire reactions without frames** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [INT-01](#int-01), [CLK-02](#clk-02).

**In scope** · Expire reactions without frames in `rust/session-warp/src/reaction.rs`.

**Out of scope** · Animating pixels.

1. Bind actor, target, kind, seed and lifetime to each admitted reaction.
2. Expire it at a logical deadline independent of drawing.

**Acceptance criteria** · Current reaction is gone. Earlier projection restores it without issuing devices.

**Test plan** · Drop all frames across expiry, then restore the prior cut. Add the case to `rust/session-warp/tests/warp_vis.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_vis`.

**Tip** · Raised hands and visible reactions have different rights. [Design](../docs/topics/workspace/warp-runtime.md#visual-state-and-reactions) · [Source](../src/ui/agent-faces.ts)

**Definition of done** · Zero-frame expiry trace. Record the passing case name and observed result. Confirm the case ran.

### VIS-03

**Derive animation from recorded inputs** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [CLK-04](#clk-04), [UI-08](#ui-08), [CFG-09](#cfg-09).

**In scope** · Derive animation from recorded inputs in `src/ui/starfield.ts`.

**Out of scope** · Persisting each frame.

1. Resolve theme, asset version, viewport, reduced motion and seed from a committed basis.
2. Make decorative scene sampling independent of render count and expose a static reduced-motion pose.

**Acceptance criteria** · Same projection at the same basis. No room or timer decisions change.

**Test plan** · Draw the same timestamp after skipping frames and compare with continuous rendering. Add the case to `test/warp/vis.test.mjs`. Run `npm run build:ui && node --test test/warp/vis.test.mjs`.

**Tip** · Exclude real-time FPS from application scheduling. [Design](../docs/topics/workspace/warp-runtime.md#visual-state-and-reactions) · [Source](../src/ui/starfield.ts)

**Definition of done** · Seeded scene and reduced motion cases. Record the passing case name and observed result. Confirm the case ran.

### VIS-04

**Remove false transport indicators** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [PLAY-08](#play-08), [ED-01](#ed-01).

**In scope** · Remove false transport indicators in `src/ui/synth-studio-drawer.ts`.

**Out of scope** · Adding hardware probes.

1. Display pending, confirmed, stopped, stale and unavailable states using observed coverage.
2. Hide fabricated levels and chord labels in the real track view. Label decorative output explicitly.

**Acceptance criteria** · No fake movement or playback claim. Silence remains distinct from unavailable.

**Test plan** · Show startup without samples, expired telemetry and verified silence. Add the case to `test/warp/vis.test.mjs`. Run `npm run build:ui && node --test test/warp/vis.test.mjs`.

**Tip** · Check afplay-only behavior separately. [Design](../docs/topics/workspace/warp-runtime.md#visual-state-and-reactions) · [Source](../src/ui/synth-studio-drawer.ts)

**Definition of done** · Rendered status cells in each evidence state. Record the passing case name and observed result. Confirm the case ran.

## Work on project, Jim, Drive and Records boundaries

These tasks connect Desk to existing contracts. They do not replace the underlying Drive, project durability or worker isolation issue trains. Require their actual accepted interfaces before integration.

**Start here** · [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · Migration rows 12, 16

[`src/node-project.ts`](../src/node-project.ts) · [`src/project-files.ts`](../src/project-files.ts) · [`src/node-jim.ts`](../src/node-jim.ts) · [`src/parley-history.ts`](../src/parley-history.ts) · [`test/parley-history.test.mjs`](../test/parley-history.test.mjs) · [`docs/rfcs/adr-warp-drive.md`](../docs/rfcs/adr-warp-drive.md)

**Related Desk issues** · [#25](https://github.com/flyingrobots/desk/issues/25) · [#35](https://github.com/flyingrobots/desk/issues/35) · [#37](https://github.com/flyingrobots/desk/issues/37) · [#38](https://github.com/flyingrobots/desk/issues/38) · [#39](https://github.com/flyingrobots/desk/issues/39) · [#40](https://github.com/flyingrobots/desk/issues/40) · [#44](https://github.com/flyingrobots/desk/issues/44) · [#77](https://github.com/flyingrobots/desk/issues/77) · [#78](https://github.com/flyingrobots/desk/issues/78) · [#79](https://github.com/flyingrobots/desk/issues/79) · [#80](https://github.com/flyingrobots/desk/issues/80) · [#106](https://github.com/flyingrobots/desk/issues/106) · [#107](https://github.com/flyingrobots/desk/issues/107) · [#111](https://github.com/flyingrobots/desk/issues/111) · [#112](https://github.com/flyingrobots/desk/issues/112) · [#124](https://github.com/flyingrobots/desk/issues/124) · [#159](https://github.com/flyingrobots/desk/issues/159) · [#160](https://github.com/flyingrobots/desk/issues/160) · [#161](https://github.com/flyingrobots/desk/issues/161) · [#162](https://github.com/flyingrobots/desk/issues/162)

### FILE-01

**Scope the Records source** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [EV-04](#ev-04), [FX-03](#fx-03).

**In scope** · Scope the Records source in `src/parley-history.ts`.

**Out of scope** · Chat search.

1. Capture one bounded authorized receipt page with source identity and coverage.
2. Filter foreign or malformed records before serialization and keep receipt IDs distinct from project ticks.

**Acceptance criteria** · Only matching evidence appears. Missing source remains explicit.

**Test plan** · Mix matching, malformed and unrelated records, then remove the source. Add the case to `test/warp/file.test.mjs`. Run `npm run build:ui && node --test test/warp/file.test.mjs`.

**Tip** · Follow #25 and never trust a basename alone. [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · [Source](../src/parley-history.ts)

**Definition of done** · Mixed-source fixture and missing state. Record the passing case name and observed result. Confirm the case ran.

### FILE-02

**Restore Records selection** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [FILE-01](#file-01), [UI-06](#ui-06).

**In scope** · Restore Records selection in `src/ui/history-panel.ts`.

**Out of scope** · Rescanning disk during replay.

1. Bind Ctrl+P page and selected record to a request generation and stable ID.
2. Restore the retained selection after reopen and ignore responses to retired instances.

**Acceptance criteria** · B stays selected. No file reads occur in replay.

**Test plan** · Close A, reopen B, send A last and replay without filesystem access. Add the case to `test/warp/file.test.mjs`. Run `npm run build:ui && node --test test/warp/file.test.mjs`.

**Tip** · Use the same panel request guard as Chat. [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · [Source](../src/node-project.ts)

**Definition of done** · Selection replay count. Record the passing case name and observed result. Confirm the case ran.

### FILE-03

**Project an authorized project page** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [UI-06](#ui-06), [EV-07](#ev-07).

**In scope** · Project an authorized project page in `src/node-project.ts`.

**Out of scope** · Reimplementing #159–162.

1. Read one project cut through a verified scoped projection. Return coverage and a selection cursor.
2. Prevent hidden file disclosure and report unavailable history when recovery fails.

**Acceptance criteria** · No out-of-scope names leak. The cold projection matches the original.

**Test plan** · Request a visible file, denied file and stale revision before and after reopen. Add the case to `test/warp/file.test.mjs`. Run `npm run build:ui && node --test test/warp/file.test.mjs`.

**Tip** · Use #107 and #162 recovery evidence as entry gates. [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · [Source](../src/node-project.ts)

**Definition of done** · Authorized page and restart assertions. Record the passing case name and observed result. Confirm the case ran.

### FILE-04

**Bind Jim edits to one revision** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FILE-03](#file-03), [UI-07](#ui-07).

**In scope** · Bind Jim edits to one revision in `src/node-jim.ts`.

**Out of scope** · External file writes.

1. Associate the editor instance, selection and draft bytes with the selected project revision.
2. Admit text changes through the draft port and retire the instance on close.

**Acceptance criteria** · The new editor is unaffected. Old draft remains tied to its source.

**Test plan** · Edit, close, reopen another file and deliver a late callback. Add the case to `test/warp/file.test.mjs`. Run `npm run build:ui && node --test test/warp/file.test.mjs`.

**Tip** · Reuse the #124 bridge and keep private editor caches disposable. [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · [Source](../src/node-jim.ts)

**Definition of done** · Two-file focus and isolation test. Record the passing case name and observed result. Confirm the case ran.

### FILE-05

**Publish a guarded Jim save** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FILE-04](#file-04), [EV-07](#ev-07).

**In scope** · Publish a guarded Jim save in `src/project-files.ts`.

**Out of scope** · Drive export.

1. Route save through the admitted std.files transaction with expected parent, actor and grant.
2. Retain the draft on a conflict and reconcile the verified project receipt after panel closure.

**Acceptance criteria** · Exactly one revision publishes. Neither callback reopens Jim.

**Test plan** · Race two saves against one base and close the winning editor before acknowledgment. Add the case to `test/warp/file.test.mjs`. Run `npm run build:ui && node --test test/warp/file.test.mjs`.

**Tip** · Verify #106 before using the native transaction. [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · [Source](../src/project-files.ts)

**Definition of done** · Conflict and delayed-save cases. Record the passing case name and observed result. Confirm the case ran.

### FILE-06

**Bind one authorized Drive import** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FILE-03](#file-03), [FX-03](#fx-03).

**In scope** · Bind one authorized Drive import in `src/warp/drive.ts`.

**Out of scope** · Mounts, directory sync or new storage engines.

1. Adapt the approved #35–37 single-file capability to the import command and preserve byte identity.
2. Record encoding, selected subject, byte count and grant outcome as immutable evidence.

**Acceptance criteria** · The retained bytes remain exact. No host reread during replay.

**Test plan** · Import a temporary UTF-8 BOM and CRLF fixture, modify the source and reproduce offline. Add the case to `test/warp/file.test.mjs`. Run `npm run build:ui && node --test test/warp/file.test.mjs`.

**Tip** · Preserve the reviewed WARP Drive constraints. [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · [Source](../src/node-project.ts)

**Definition of done** · Byte equality and denied-import trace. Record the passing case name and observed result. Confirm the case ran.

### FILE-07

**Reconcile one explicit Drive export** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FILE-06](#file-06), [FX-06](#fx-06).

**In scope** · Reconcile one explicit Drive export in `src/warp/drive.ts`.

**Out of scope** · Overwriting an existing path.

1. Bind approved revision and fresh destination to the #38–40 export contract.
2. Persist attempt identity and reconcile uncertain completion before retry.

**Acceptance criteria** · No duplicate export or overwrite occurs. Original project bytes remain unchanged.

**Test plan** · Simulate successful write with lost reply and an existing destination. Add the case to `test/warp/file.test.mjs`. Run `npm run build:ui && node --test test/warp/file.test.mjs`.

**Tip** · Check #44 restart proof before activation. [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · [Source](../src/node-project.ts)

**Definition of done** · Fresh-name and ambiguous-release tests. Record the passing case name and observed result. Confirm the case ran.

### FILE-08

**Retain the result of a pure tool** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [RUN-07](#run-07), [FILE-03](#file-03).

**In scope** · Retain the result of a pure tool in `src/node-pure-tools.ts`.

**Out of scope** · Implementing six independent external provider integrations.

1. Link verified source, compilation result, executable pins and public result to a project receipt.
2. Preserve accepted source on compilation failure and resolve existing releases through Echo history.

**Acceptance criteria** · Source survives failure. Verified reuse requires no fresh build.

**Test plan** · Fail compilation after source commit. Reopen a valid release without shelf JSON. Add the case to `test/warp/file.test.mjs`. Run `npm run build:ui && node --test test/warp/file.test.mjs`.

**Tip** · Follow #77, #80 and #111–112. A digest alone is insufficient. [Design](../docs/topics/workspace/external-effects.md#other-workspace-boundaries) · [Source](../src/node-project.ts)

**Definition of done** · Failure and offline reuse cases. Record the passing case name and observed result. Confirm the case ran.

## Work on replay, permissions, rewind and live continuation

Use non-live ports for every seek, reproduction and offline fork. Test grants on each side of a revocation. Recovery of a live head and continuing a child are different operations.

**Start here** · [Design](../docs/topics/workspace/external-effects.md) · Migration rows 19, 20, 21

[`docs/rfcs/0018-portable-verifiable-forkable-replays.md`](../docs/rfcs/0018-portable-verifiable-forkable-replays.md) · [`rust/chat-kernel/tests/provenance_replay_and_forks.rs`](../rust/chat-kernel/tests/provenance_replay_and_forks.rs) · [`rust/project-warp/tests/lawpack_conformance.rs`](../rust/project-warp/tests/lawpack_conformance.rs)

**Related Desk issues** · [#6](https://github.com/flyingrobots/desk/issues/6) · [#8](https://github.com/flyingrobots/desk/issues/8) · [#107](https://github.com/flyingrobots/desk/issues/107) · [#114](https://github.com/flyingrobots/desk/issues/114) · [#142](https://github.com/flyingrobots/desk/issues/142) · [#162](https://github.com/flyingrobots/desk/issues/162)

### REW-01

**Resolve a verified historical cut** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [IO-03](#io-03), [ROOM-06](#room-06). Require verified Echo history from #107 and the linked project and room cuts.

**In scope** · Resolve a verified historical cut in `rust/session-warp/src/cut.rs`.

**Out of scope** · Changing live state.

1. Bind cursor, worldline, genesis and linked room and project receipts into one verified coordinate.
2. Handle cursor zero explicitly and translate an exclusive cursor to the inclusive last entry where required.

**Acceptance criteria** · Only valid related cuts are readable. No underflow or implicit head substitution.

**Test plan** · Inspect zero, one, last and out-of-range cursors. Swap in a foreign room root. Add the case to `rust/session-warp/tests/warp_rew.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_rew`.

**Tip** · Check the exact Echo API before translating coordinates. [Design](../docs/topics/workspace/external-effects.md) · [Source](../docs/rfcs/0018-portable-verifiable-forkable-replays.md)

**Definition of done** · Coordinate and foreign-cut test table. Record the passing case name and observed result. Confirm the case ran.

### REW-02

**Reproduce decisions from inputs** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [REW-01](#rew-01), [CLK-06](#clk-06), [FX-08](#fx-08).

**In scope** · Reproduce decisions from inputs in `rust/session-warp/src/reproduce.rs`.

**Out of scope** · Seeking by applying already computed patches.

1. Load the original schema, rule pins and ordered external input tape for a bounded session trace.
2. Reexecute and stop at the first different root, receipt or intent order.

**Acceptance criteria** · Intact decisions match exactly. The other runs name their first failure with zero dispatches.

**Test plan** · Replay an intact trace, alter one clock value and remove one pinned rule. Add the case to `rust/session-warp/tests/warp_rew.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_rew`.

**Tip** · Separate verified reproduction from inspection when a rule is missing. [Design](../docs/topics/workspace/external-effects.md) · [Source](../docs/rfcs/0018-portable-verifiable-forkable-replays.md)

**Definition of done** · First-divergence report and call counts. Record the passing case name and observed result. Confirm the case ran.

### REW-03

**Restore historical permissions** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [REW-01](#rew-01), [EV-08](#ev-08).

**In scope** · Restore historical permissions in `rust/session-warp/src/grants.rs`.

**Out of scope** · Granting live device access.

1. Evaluate grant, revocation, usage and logical expiry at the selected cut.
2. Keep access for today’s viewer separate from the historical decision.

**Acceptance criteria** · Earlier branch permissions are intact. The later grant is revoked and protected bytes stay withheld.

**Test plan** · Read at 11 after grant 10 and revoke 12. Repeat at 12, with a spent grant and a denied viewer. Add the case to `rust/session-warp/tests/warp_rew.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_rew`.

**Tip** · Report withheld evidence separately from historical denial. [Design](../docs/topics/workspace/external-effects.md) · [Source](../docs/rfcs/0018-portable-verifiable-forkable-replays.md)

**Definition of done** · Four permission outcomes. Record the passing case name and observed result. Confirm the case ran.

### REW-04

**Fork an offline child** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [REW-02](#rew-02), [REW-03](#rew-03).

**In scope** · Fork an offline child in `rust/session-warp/src/fork.rs`.

**Out of scope** · Live activation.

1. Create a new worldline at the verified cut and record one explicit intervention.
2. Retain logical deadlines, history and grants. Recompute later decisions only from selected inputs.

**Acceptance criteria** · Parent stays unchanged. Children retain different rights and neither triggers a live call.

**Test plan** · Fork before and after revocation, change a draft and compare the original root. Add the case to `rust/session-warp/tests/warp_rew.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_rew`.

**Tip** · Avoid copying the parent’s future decisions into the child. [Design](../docs/topics/workspace/external-effects.md) · [Source](../docs/rfcs/0018-portable-verifiable-forkable-replays.md)

**Definition of done** · Parent and child receipt chains. Record the passing case name and observed result. Confirm the case ran.

### REW-05

**Match recorded external responses** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [REW-04](#rew-04), [HIST-04](#hist-04).

**In scope** · Match recorded external responses in `rust/session-warp/src/match_input.rs`.

**Out of scope** · Invoking a provider on cache miss.

1. Match cause, occurrence, recipient, request bytes, policy, provider and response order.
2. Stop with Input required for an unmatched request and distinguish simulated evidence.

**Acceptance criteria** · Only the correct occurrence reproduces. Changed or missing input stops offline execution.

**Test plan** · Reuse the same prompt twice, change one byte, then remove a retained response. Add the case to `rust/session-warp/tests/warp_rew.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_rew`.

**Tip** · Map shared prefix IDs explicitly across branches. [Design](../docs/topics/workspace/external-effects.md) · [Source](../docs/rfcs/0018-portable-verifiable-forkable-replays.md)

**Definition of done** · Matched, unmatched and missing examples. Record the passing case name and observed result. Confirm the case ran.

### REW-06

**Quiesce before interactive rewind** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [REW-01](#rew-01), [FX-05](#fx-05), [SES-04](#ses-04).

**In scope** · Quiesce before interactive rewind in `src/desk-application.ts`.

**Out of scope** · Taking over another user’s live session.

1. Distinguish a separate read-only inspector from interactive rewind of the current producer.
2. Fence active starts and confirm disposition before switching the interactive view.

**Acceptance criteria** · The pending launch cannot start. Separate inspection leaves the live producer alone.

**Test plan** · Seek during a pending launch and inspect an unrelated running head. Add the case to `test/warp/rew.test.mjs`. Run `npm run build:ui && node --test test/warp/rew.test.mjs`.

**Tip** · Run inspector controls under their own UI session. [Design](../docs/topics/workspace/external-effects.md) · [Source](../docs/rfcs/0018-portable-verifiable-forkable-replays.md)

**Definition of done** · Two-mode dispatch counts. Record the passing case name and observed result. Confirm the case ran.

### REW-07

**Activate a selected child** · 105 min · Est. LoC 75 implementation + 60 test

**Requires** [REW-04](#rew-04), [REW-06](#rew-06), [FX-06](#fx-06), [CLK-06](#clk-06).

**In scope** · Activate a selected child in `rust/session-warp/src/activation.rs`.

**Out of scope** · Automatic device reopening.

1. Confirm which branch to activate. Acquire a new owner and check the latest release registry including later parent effects.
2. Rebind time and retire inherited physical requests while keeping graph-local permissions.

**Acceptance criteria** · No inherited start or duplicate disclosure. Old input settles only the parent.

**Test plan** · Rewind before a real release, activate and send a late parent acknowledgment with OS access now denied. Add the case to `rust/session-warp/tests/warp_rew.rs`. Run `cargo test --locked --manifest-path rust/session-warp/Cargo.toml --test warp_rew`.

**Tip** · A current device refusal does not rewrite the historical permission. [Design](../docs/topics/workspace/external-effects.md) · [Source](../docs/rfcs/0018-portable-verifiable-forkable-replays.md)

**Definition of done** · Activation, denial and late receipt trace. Record the passing case name and observed result. Confirm the case ran.

### REW-08

**Display evidence gaps in the inspector** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [REW-05](#rew-05), [REW-06](#rew-06), [UI-06](#ui-06).

**In scope** · Display evidence gaps in the inspector in `src/ui/history-panel.ts`.

**Out of scope** · Repairing archives.

1. Project the first divergence, blocked input and historical availability as distinct states.
2. Limit restricted content to safe status text and label the selected worldline.

**Acceptance criteria** · The operator sees an actionable status without sensitive data or silent fallback.

**Test plan** · Select a missing blob, corrupt payload and unauthorized record. Add the case to `test/warp/rew.test.mjs`. Run `npm run build:ui && node --test test/warp/rew.test.mjs`.

**Tip** · Do not turn a digest into a claim of complete reproduction. [Design](../docs/topics/workspace/external-effects.md) · [Source](../docs/rfcs/0018-portable-verifiable-forkable-replays.md)

**Definition of done** · Inspector text for each gap. Record the passing case name and observed result. Confirm the case ran.

### REW-09

**Inspect the previous contested award** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [REW-08](#rew-08), [BID-06](#bid-06), [HIST-04](#hist-04).

**In scope** · Start in `src/ui/history-panel.ts`. Add a History command and a room projection for a previous award.

**Out of scope** · Live playback or dispatch.

1. From the selected branch and cut, request the nearest earlier resolved contest. Check the returned cut, receipt and root.
2. Pin the winner, ordered scores, penalties, threshold, eligible alternate seats and permitted observations. Keep the composer shortcut free.

**Acceptance criteria** · The winning row and the evidence explain the result. Missing evidence and the first award disable further navigation honestly.

**Test plan** · Use the Wallet fixture. Move from cut 19 to 16, then to the first contest. Hide one bidder’s observation and check the label and counts for leaks. Add the case to `test/warp/rew.test.mjs`. Run `npm run build:ui && node --test test/warp/rew.test.mjs`.

**Tip** · Agy’s 95 lost 20. Codex’s 88 cleared 85. [Design](../docs/topics/workspace/warp-runtime.md#floor-inspector-and-rewind) · [Source](../src/ui/history-panel.ts)

**Definition of done** · Show the same award IDs headless and on screen. Record the passing case and observed result.

### REW-10

**Ask an alternate speaker on a child** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [REW-09](#rew-09), [REW-04](#rew-04), [REW-07](#rew-07), [BID-01](#bid-01).

**In scope** · Start in `src/ui/history-panel.ts`. Add a deliberate fork action to the inspected award.

**Out of scope** · Generating a reply during inspection.

1. Resolve the pre-award cut on the selected branch. Submit one offline fork intent and expose the resulting child ID.
2. Prepare a new direct request on the child. Require a separate activation and send. Recheck the target seat and grants.

**Acceptance criteria** · Parent evidence stays unchanged. The new answer is labeled as a new request and uses the child’s context.

**Test plan** · Fork before Wallet cut 16. Deny activation, then activate a separate fixture with fresh authority. Assert no earlier provider calls and one newly addressed speaker. Add the case to `test/warp/rew.test.mjs`. Run `npm run build:ui && node --test test/warp/rew.test.mjs`.

**Tip** · The browser fixture shows the interaction. Production needs a separate activation gate. [Design](../docs/topics/workspace/warp-runtime.md#floor-inspector-and-rewind) · [Source](../src/ui/history-panel.ts)

**Definition of done** · Record parent roots before and after, child request ID and adapter counts. Record the passing case and observed result.

### REW-11

**Retain an authorized output tail** · 105 min · Est. LoC 70 implementation + 55 test

**Requires** [PLAY-06](#play-06), [SAY-04](#say-04), [FX-05](#fx-05).

**In scope** · Start in `src/node-speech.ts`. Add a bounded volatile tap at an authorized Desk output port.

**Out of scope** · Combining separate process mixes or recording a microphone.

1. Accept only permitted rendered frames from a named output generation. Record the channel layout, rate, branch, cut span and exclusive end frame.
2. Keep a three-second ring. Exclude preview output. Clear on stop, mute, suspension, revocation, generation or branch change.

**Acceptance criteria** · Only the latest contiguous authorized span is eligible. Unsupported players report unavailable. No PCM reaches persistent history.

**Test plan** · Use an eight-frame stereo ring with ten numbered frames. Check wraparound, mixed generations, denied spans and every clearing event. Add the case to `test/warp/rew.test.mjs`. Run `npm run build:ui && node --test test/warp/rew.test.mjs`.

**Tip** · Use synthetic nonmusical ramps and account in frames per channel. [Design](../docs/topics/workspace/warp-runtime.md#floor-inspector-and-rewind) · [Source](../src/node-speech.ts)

**Definition of done** · Document the maximum allocation, returned span and empty state after revocation. Record the passing case and observed result.

### REW-12

**Audition a rewind under a fresh grant** · 105 min · Est. LoC 70 implementation + 55 test

**Requires** [REW-09](#rew-09), [REW-11](#rew-11), [FX-08](#fx-08), [VIS-03](#vis-03).

**In scope** · Start in `src/desk-app.ts`. Play a permitted reverse span and project the visual transition.

**Out of scope** · Automatic device opens during replay or fallback synthesis.

1. Bind a live audition to the selected tail and destination. Check current grants at release, then reverse frame order per channel with a bounded speed ramp and fades.
2. Drive the transition from the verified endpoints. Honor mute, reduced motion and superseding seeks. Fence delayed callbacks.

**Acceptance criteria** · Mute still permits inspection. Reduced motion skips distortion. Normal seek and replay issue zero audio attempts.

**Test plan** · Compare reversed stereo samples, revoke before release, supersede during play and replay the trace with failing device factories. Add the case to `test/warp/rew.test.mjs`. Run `npm run build:ui && node --test test/warp/rew.test.mjs`.

**Tip** · Use the browser test as a sample oracle. Keep the terminal effect under the session graph. [Design](../docs/topics/workspace/warp-runtime.md#floor-inspector-and-rewind) · [Source](../src/desk-app.ts)

**Definition of done** · Show exact sample order, one live release, a stopped attempt and zero replay effects. Record the passing case and observed result.

## Work on Ambyte lawpacks and verified operations

Planning coordinates are provisional. Start with a single pure operation. Use pinned authoring and verification artifacts. No assumption of supported streaming or nested effectful pipelines.

**Start here** · [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md) · Migration rows 22, 23

[`sdk/desk.lawpack.json`](../sdk/desk.lawpack.json) · [`sdk/desk.application.json`](../sdk/desk.application.json) · [`sdk/studio/lawpack.json`](../sdk/studio/lawpack.json) · [`sdk/kitten/lawpack.json`](../sdk/kitten/lawpack.json) · [`sdk/files/lawpack.json`](../sdk/files/lawpack.json) · [`rust/project-warp/src/lawpack.rs`](../rust/project-warp/src/lawpack.rs) · [`docs/rfcs/desk-sdk-ratification-decision.md`](../docs/rfcs/desk-sdk-ratification-decision.md)

**Related Desk issues** · [#8](https://github.com/flyingrobots/desk/issues/8) · [#26](https://github.com/flyingrobots/desk/issues/26) · [#36](https://github.com/flyingrobots/desk/issues/36) · [#115](https://github.com/flyingrobots/desk/issues/115) · [#118](https://github.com/flyingrobots/desk/issues/118) · [#119](https://github.com/flyingrobots/desk/issues/119) · [#141](https://github.com/flyingrobots/desk/issues/141) · [#161](https://github.com/flyingrobots/desk/issues/161)

### LAW-01

**Pin the first executable pairing** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** No earlier checklist task.

**In scope** · Pin the first executable pairing in `sdk/desk.application.json`.

**Out of scope** · Upgrading dependencies speculatively.

1. Use the existing preparation path to build one pure SDK fixture with pinned inputs.
2. Record compiler, manifest, exports, adapter, target, provider, verifier and runtime identities.

**Acceptance criteria** · Actual execution produces the expected value. Wrong pins refuse.

**Test plan** · Execute the fixture through the real verifier and runtime and retry with the wrong digest. Add the case to `test/warp/law.test.mjs`. Run `npm run build:ui && node --test test/warp/law.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · A successful lawpack build alone is insufficient. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Reproducible execution witness or explicit blocker. Record the passing case name and observed result. Confirm the case ran.

### LAW-02

**Define a bounded room decision surface** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [LAW-01](#law-01), [ROOM-01](#room-01).

**In scope** · Define a bounded room decision surface in `sdk/room/lawpack.json`.

**Out of scope** · Exporting mutations or authority.

1. Declare bounded round, seat, score and candidate values with a pure operation profile.
2. Generate a dedicated local bundle and verify the exact dependency closure.

**Acceptance criteria** · The valid contract builds and the invalid input fails at the documented boundary.

**Test plan** · Compile a valid two-seat fixture and an over-limit seat list under pinned tooling. Add the case to `test/warp/law.test.mjs`. Run `npm run build:ui && node --test test/warp/law.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Start from the existing desk.sdk compute profile. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Manifest, export identities and refusal test. Record the passing case name and observed result. Confirm the case ran.

### LAW-03

**Compare a pure candidate with the kernel** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [LAW-02](#law-02), [BID-03](#bid-03).

**In scope** · Compare a pure candidate with the kernel in `sdk/room/decision.ambyte`.

**Out of scope** · Creating another production winner.

1. Execute a frozen candidate fixture for seats A and B at 70 tenths under the selected policy.
2. Compare the public result to the pinned room rule and keep it advisory.

**Acceptance criteria** · The valid candidate matches the same kernel policy. No lease or provider attempt appears.

**Test plan** · Reverse arrival order, vary one score and try an unavailable profile. Add the case to `test/warp/law.test.mjs`. Run `npm run build:ui && node --test test/warp/law.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Disable the profile if parity cannot be proved. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Toolchain output and independent kernel vector. Record the passing case name and observed result. Confirm the case ran.

### LAW-04

**Admit a verified candidate request** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [LAW-03](#law-03), [BID-05](#bid-05), [REW-03](#rew-03).

**In scope** · Admit a verified candidate request in `rust/chat-kernel/src/admission.rs`.

**Out of scope** · Granting an Ambyte author direct lease writes.

1. Check supplied actor, round basis, result pins and current eligible set against the authoritative room rule.
2. Reject stale candidate evidence before publication. Allow only the rule to grant the lease.

**Acceptance criteria** · The old live request fails. The historical rule reproduces its earlier award without dispatch.

**Test plan** · Revoke A after evaluation, then fork before revocation and re-evaluate. Add the case to `rust/chat-kernel/tests/warp_law.rs`. Run `cargo test --locked --manifest-path rust/chat-kernel/Cargo.toml --test warp_law`.

**Tip** · Check footprint limits before traversing eligibility. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Two-cut conformance receipt. Record the passing case name and observed result. Confirm the case ran.

### LAW-05

**Attest one Kitten profile** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [LAW-01](#law-01), [CFG-05](#cfg-05).

**In scope** · Attest one Kitten profile in `sdk/kitten/lawpack.json`.

**Out of scope** · Changing model-selection policy.

1. Execute the existing identity and attestation contract against one admitted profile.
2. Bind its public result to the profile revision and deny a mismatched actor or bundle.

**Acceptance criteria** · Only the exact actor and version can supply the roster entry.

**Test plan** · Verify a genuine fixture, then change only subject and digest. Add the case to `test/warp/law.test.mjs`. Run `npm run build:ui && node --test test/warp/law.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Use #119’s expected evidence instead of trusting a formatted hash. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Typed identity witness. Record the passing case name and observed result. Confirm the case ran.

### LAW-06

**Execute the panel description** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [LAW-01](#law-01), [ED-01](#ed-01). Verify the required Studio profile from flyingrobots/studio#17 before integration.

**In scope** · Execute the panel description in `sdk/studio/lawpack.json`.

**Out of scope** · Operating a real player.

1. Bind desk.studio panel evaluation to the chosen Studio fixture and expose its verified projection.
2. Feed the projection to F8 and fail closed on incompatible bundle versions.

**Acceptance criteria** · The panel reflects the accepted result. No authored value issues an output claim.

**Test plan** · Render a verified title, change the bundle digest and repeat. Add the case to `test/warp/law.test.mjs`. Run `npm run build:ui && node --test test/warp/law.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Read #118 and its Studio prerequisite before this integration. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Matching panel and negative digest case. Record the passing case name and observed result. Confirm the case ran.

## Work on candidate lawpack conformance slices

Conditional experiments only. For each public caller, prove one bounded leaf or record why it stays private. No new Ambyte pipeline feature or external authority is assumed.

**Start here** · [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md#proposed-packages-and-graph-ownership) · Migration rows 22, 23

[`sdk/desk.lawpack.json`](../sdk/desk.lawpack.json) · [`sdk/desk.application.json`](../sdk/desk.application.json) · [`rust/project-warp/src/lawpack.rs`](../rust/project-warp/src/lawpack.rs) · [`test/desk-sdk.test.mjs`](../test/desk-sdk.test.mjs)

**Related Desk issues** · [#36](https://github.com/flyingrobots/desk/issues/36) · [#118](https://github.com/flyingrobots/desk/issues/118) · [#121](https://github.com/flyingrobots/desk/issues/121)

### ABI-01

**Probe a session deadline view** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [LAW-01](#law-01), [CLK-02](#clk-02).

**In scope** · Probe a session deadline view in `sdk/session/lawpack.json`.

**Out of scope** · Issuing a clock sample.

1. Declare the deadline view over already admitted owner, generation and due-time inputs.
2. Verify one pure result and refuse a foreign owner in the binding.

**Acceptance criteria** · Only the matching active deadline is disclosed.

**Test plan** · Evaluate current and replaced generations for two actors. Add the case to `test/warp/abi.test.mjs`. Run `npm run build:ui && node --test test/warp/abi.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Keep clock advance private to Echo. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md#proposed-packages-and-graph-ownership) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Typed deadline result and denial case. Record the passing case name and observed result. Confirm the case ran.

### ABI-02

**Probe a workspace selection** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [LAW-01](#law-01), [UI-05](#ui-05).

**In scope** · Probe a workspace selection in `sdk/workspace/lawpack.json`.

**Out of scope** · Injecting terminal events.

1. Declare a bounded visible selection over a named surface revision.
2. Verify the exact result against the committed view and reject retired targets.

**Acceptance criteria** · The old selection cannot address the replacement.

**Test plan** · Query before and after a drawer reopens. Add the case to `test/warp/abi.test.mjs`. Run `npm run build:ui && node --test test/warp/abi.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Do not disclose hidden pane data. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md#proposed-packages-and-graph-ownership) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Successful and stale selection cases. Record the passing case name and observed result. Confirm the case ran.

### ABI-03

**Probe invocation progress** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [LAW-01](#law-01), [RUN-01](#run-01).

**In scope** · Probe invocation progress in `sdk/invocation/lawpack.json`.

**Out of scope** · Spawning providers.

1. Declare request identity, phase and permitted progress fields.
2. Bind an authorized observation to the public projection and reject a forged completion.

**Acceptance criteria** · Only scoped progress is returned and no completion can be authored.

**Test plan** · Supply one current and one foreign attempt. Add the case to `test/warp/abi.test.mjs`. Run `npm run build:ui && node --test test/warp/abi.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Avoid exporting raw worker fields. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md#proposed-packages-and-graph-ownership) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Progress projection vectors. Record the passing case name and observed result. Confirm the case ran.

### ABI-04

**Probe a sealed speech request** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [LAW-01](#law-01), [SAY-01](#say-01).

**In scope** · Probe a sealed speech request in `sdk/voice/lawpack.json`.

**Out of scope** · Microphone access or narration.

1. Encode sentence reference, language, voice revision and eligibility inputs.
2. Check one sealed sentence and one preview through the verified leaf.

**Acceptance criteria** · Only the valid case yields a candidate. No player or mic call occurs.

**Test plan** · Try a valid, stale and unsealed sentence. Add the case to `test/warp/abi.test.mjs`. Run `npm run build:ui && node --test test/warp/abi.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Expose references rather than transient audio buffers. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md#proposed-packages-and-graph-ownership) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Voice eligibility vectors. Record the passing case name and observed result. Confirm the case ran.

### ABI-05

**Check Studio performance lowering** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [LAW-06](#law-06), [MUS-06](#mus-06), [PLAY-02](#play-02).

**In scope** · Check Studio performance lowering in `sdk/performance/lawpack.json`.

**Out of scope** · Publishing a new live capability.

1. Use the pinned Studio operation supported by the active provider to validate one bounded mix change.
2. Compare admitted UI and agent requests against the verified public result before applying either.

**Acceptance criteria** · Both valid inputs agree. An unsupported profile has zero direct-player fallback.

**Test plan** · Evaluate the same gain from both routes and try an unsupported profile. Add the case to `test/warp/abi.test.mjs`. Run `npm run build:ui && node --test test/warp/abi.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · Verify the Studio #17 prerequisite in Desk #118. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md#proposed-packages-and-graph-ownership) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Two-route equivalence and disabled-path evidence. Record the passing case name and observed result. Confirm the case ran.

### ABI-06

**Probe one setting patch** · 65 min · Est. LoC 35 implementation + 30 test

**Requires** [LAW-01](#law-01), [CFG-03](#cfg-03).

**In scope** · Probe one setting patch in `sdk/settings/lawpack.json`.

**Out of scope** · Grant changes or setup.

1. Represent one bounded typed setting proposal with base and scope.
2. Compare with the graph validator under valid and stale revisions.

**Acceptance criteria** · Only the actual valid change can produce a tick through the owner.

**Test plan** · Evaluate an unchanged value, invalid value and authorized change. Add the case to `test/warp/abi.test.mjs`. Run `npm run build:ui && node --test test/warp/abi.test.mjs`. Use a prepared pinned SDK kit and the actual compiled witness. A skipped kit test does not count.

**Tip** · An authoring success cannot authorize installation. [Design](../docs/topics/sdk-and-lawpacks/warp-lawpacks.md#proposed-packages-and-graph-ownership) · [Source](../sdk/desk.lawpack.json)

**Definition of done** · Three-case conformance matrix. Record the passing case name and observed result. Confirm the case ran.

## Work on application cutover and release checks

These are integration checks. Run under the actual application with approved, isolated external ports. A passing design example cannot substitute for a shipping path.

**Start here** · [Design](../docs/topics/workspace/external-effects.md#release-tests) · Migration rows 16

[`test/launch-flow.test.mjs`](../test/launch-flow.test.mjs) · [`test/agents.test.mjs`](../test/agents.test.mjs) · [`audit/warp-plan.md`](../audit/warp-plan.md) · [`AGENTS.md`](../AGENTS.md)

**Related Desk issues** · [#71](https://github.com/flyingrobots/desk/issues/71) · [#86](https://github.com/flyingrobots/desk/issues/86) · [#92](https://github.com/flyingrobots/desk/issues/92) · [#110](https://github.com/flyingrobots/desk/issues/110) · [#114](https://github.com/flyingrobots/desk/issues/114) · [#115](https://github.com/flyingrobots/desk/issues/115) · [#116](https://github.com/flyingrobots/desk/issues/116) · [#117](https://github.com/flyingrobots/desk/issues/117) · [#121](https://github.com/flyingrobots/desk/issues/121) · [#123](https://github.com/flyingrobots/desk/issues/123) · [#124](https://github.com/flyingrobots/desk/issues/124) · [#162](https://github.com/flyingrobots/desk/issues/162)

### END-01

**Compare fast, slow and headless runs** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [SES-10](#ses-10), [STR-08](#str-08), [UI-09](#ui-09), [UI-10](#ui-10), [VIS-01](#vis-01), [VIS-02](#vis-02), [VIS-03](#vis-03), [CFG-08](#cfg-08).

**In scope** · Compare fast, slow and headless runs in `test/warp/end.test.mjs`.

**Out of scope** · Benchmark targets.

1. Feed one deterministic launch, focus, draft, bid and final trace into three presentation schedules.
2. Compare equivalent cuts, order, deadlines, winners and final selection.

**Acceptance criteria** · The same admissions produce the same roots and intent order.

**Test plan** · Render every frame, drop alternating frames and render none. Use `test/warp/end.test.mjs`. Run `npm run build:ui && node --test test/warp/end.test.mjs`.

**Tip** · Hold admitted clock samples fixed and compare projection separately. [Design](../docs/topics/workspace/external-effects.md#release-tests) · [Source](../test/launch-flow.test.mjs)

**Definition of done** · Three schedule results and first mismatch reporting. Record the passing case name and observed result. Confirm the case ran.

### END-02

**Rehearse restart with legacy stores absent** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [FILE-02](#file-02), [FILE-05](#file-05), [FILE-07](#file-07), [FILE-08](#file-08), [HIST-10](#hist-10), [REW-07](#rew-07), [REW-08](#rew-08).

**In scope** · Rehearse restart with legacy stores absent in `test/warp/end.test.mjs`.

**Out of scope** · Deleting anyone’s actual history.

1. Prepare an isolated migrated fixture and remove access to test-only old sources.
2. Restart through the terminal entry point and inspect conversation, draft, project, tool and Records state.

**Acceptance criteria** · Intact restore succeeds with no old reads. Corrupt input is held, never silently replaced.

**Test plan** · Reopen intact then corrupt one imported binding and compare behavior. Use `test/warp/end.test.mjs`. Run `npm run build:ui && node --test test/warp/end.test.mjs`.

**Tip** · Deny access at the old ports instead of deleting real files. [Design](../docs/topics/workspace/external-effects.md#release-tests) · [Source](../test/launch-flow.test.mjs)

**Definition of done** · Cold-open trace and forbidden-port counters. Record the passing case name and observed result. Confirm the case ran.

### END-03

**Verify quiet replay for every device** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [MIC-12](#mic-12), [SAY-07](#say-07), [JAM-07](#jam-07), [KEY-04](#key-04), [VIS-04](#vis-04), [FX-07](#fx-07), [PLAY-05](#play-05), [REW-10](#rew-10), [REW-12](#rew-12).

**In scope** · Verify quiet replay for every device in `test/warp/end.test.mjs`.

**Out of scope** · Native acoustic claims.

1. Capture a synthetic session containing output, dictation, keys, interruption and stop at the real UI boundary.
2. Replay twice with all live factories replaced by failing ports.

**Acceptance criteria** · Replay starts zero providers, installers, timers, devices or players.

**Test plan** · Compare claims and observed captions, speech dispositions, note schedules and meter labels. Use `test/warp/end.test.mjs`. Run `npm run build:ui && node --test test/warp/end.test.mjs`.

**Tip** · Include factories that normally initialize eagerly. [Design](../docs/topics/workspace/external-effects.md#release-tests) · [Source](../test/launch-flow.test.mjs)

**Definition of done** · Per-port count table and ordered receipt comparison. Record the passing case name and observed result. Confirm the case ran.

### END-04

**Compare Studio entry routes** · 85 min · Est. LoC 55 implementation + 45 test

**Requires** [PLAY-09](#play-09), [JAM-06](#jam-06), [ED-11](#ed-11), [CUT-07](#cut-07), [CUT-08](#cut-08), [LAW-06](#law-06), [ED-05](#ed-05), [ED-08](#ed-08).

**In scope** · Compare Studio entry routes in `test/warp/end.test.mjs`.

**Out of scope** · Enabling unsupported live features.

1. Pass one equivalent supported edit from drawer, typed directive and MCP and compare normalized plans.
2. Scrub before the edit and inspect its child version with replay adapters disconnected.

**Acceptance criteria** · Musical results agree on authorized requests. Neither invalid request launches playback.

**Test plan** · Revoke one actor before release and reject one stale target. Use `test/warp/end.test.mjs`. Run `npm run build:ui && node --test test/warp/end.test.mjs`.

**Tip** · Separate actor-specific attribution from semantic plan equality. [Design](../docs/topics/workspace/external-effects.md#release-tests) · [Source](../test/launch-flow.test.mjs)

**Definition of done** · Three-route comparison and fork evidence. Record the passing case name and observed result. Confirm the case ran.

### END-05

**Check the final authority inventory** · 65 min · Est. LoC 65 Markdown

**Requires** [END-01](#end-01), [END-02](#end-02), [END-03](#end-03), [END-04](#end-04), [LAW-04](#law-04), [LAW-05](#law-05), [BUS-03](#bus-03), [BUS-04](#bus-04), [BRAID-08](#braid-08). Recheck every upstream gate. A missing proof is a blocker to enabling its route.

**In scope** · Check the final authority inventory in `audit/warp-plan.md`.

**Out of scope** · Declaring unverified features ready or changing remote tickets.

1. Compare each of the 23 proposed rows with its implementation evidence and current linked issues.
2. List every remaining host writer, disabled route, open decision and unsupported adapter at the reviewed SHA. If private conversations are enabled, require [DM-06](#dm-06) as well.

**Acceptance criteria** · Every row names a demonstrated route or a concrete blocker. No unsupported route is presented as complete.

**Test plan** · Sample one actual effect per enabled domain and follow it from input through claim to observed result. Run `taskalisk rfc --rfc audit/warp-plan.md --repo flyingrobots/desk`. Review all changed links and record the conclusion with the checked revision.

**Tip** · Keep authored operation readiness separate from native UI readiness. [Design](../docs/topics/workspace/external-effects.md#release-tests) · [Source](../test/launch-flow.test.mjs)

**Definition of done** · Dated evidence table and remaining blockers. Include the source references and mark pending human decisions.
