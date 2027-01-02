# Live Chat issue packet

**Proposed · 2027-01-02.** [Read the delivery plan](live-chat-plan.md). This packet is a review copy. It changes no GitHub data. The milestone reuses 17 existing issues. The 30 additional bodies below are in Taskalisk RFC filing order. A number from the offline preview must never appear in a GitHub change.

## Existing edges

Each arrow goes from prerequisite to dependent. The command changes the dependent’s frontmatter. No edge is removed. Hold each affected child pending approval and a fresh live plan.

**[#113](https://github.com/flyingrobots/desk/issues/113) → [#26](https://github.com/flyingrobots/desk/issues/26) · sequencing only**

Review the real human post receipt before freezing the room contract.

```sh
taskalisk edit --add-edge "flyingrobots/desk#113->flyingrobots/desk#26"
```

**[#21](https://github.com/flyingrobots/desk/issues/21) → [#41](https://github.com/flyingrobots/desk/issues/41) · sequencing only**

Set provider limits after the structured reply format settles, so a cap cannot truncate a valid proposal.

```sh
taskalisk edit --add-edge "flyingrobots/desk#21->flyingrobots/desk#41"
```

**[#41](https://github.com/flyingrobots/desk/issues/41) → [#115](https://github.com/flyingrobots/desk/issues/115) · contract**

The floor needs a bounded proposal with distinct timeout and pass outcomes.

```sh
taskalisk edit --add-edge "flyingrobots/desk#41->flyingrobots/desk#115"
```

**[#115](https://github.com/flyingrobots/desk/issues/115) → [#114](https://github.com/flyingrobots/desk/issues/114) · sequencing only**

Settle the floor event vocabulary before switching the history readers.

```sh
taskalisk edit --add-edge "flyingrobots/desk#115->flyingrobots/desk#114"
```

**[#114](https://github.com/flyingrobots/desk/issues/114) → [#22](https://github.com/flyingrobots/desk/issues/22) · contract**

Lookback and causal queries need authorized history at one Echo cut.

```sh
taskalisk edit --add-edge "flyingrobots/desk#114->flyingrobots/desk#22"
```

**[#115](https://github.com/flyingrobots/desk/issues/115) → [#23](https://github.com/flyingrobots/desk/issues/23) · contract**

Handoffs require the recorded queue and speaker lease.

```sh
taskalisk edit --add-edge "flyingrobots/desk#115->flyingrobots/desk#23"
```

## Acceptance corrections

These two section replacements keep legacy controls and timeout vocabulary from defining the new interaction. All other sections stay unchanged. Apply them only after the respective edge changes have been read back.

### #41

```markdown
## Acceptance
- [ ] A stalled bidder reaches the recorded preparation deadline. A responsive participant may still present a valid prepared answer. Test the boundary with a fake provider and clock.
- [ ] A timed-out bid has no raised hand. The room retains timeout, voluntary pass, provider failure and invalid output as distinct outcomes. A late result cannot award itself the floor.
- [ ] The token and byte budget accepts a complete valid structured bid. A truncated record cannot become a fallback speaker. The focused tests and npm test pass.
```

### #115

```markdown
## Acceptance
- [ ] The current floor-mode action, a prepared offer, an explicit invitation, a grant, a queued follow-up and Stop each commit an Echo tick. F4 only switches the renderer.
- [ ] Each named recipient receives an ordered outcome. A pass or timeout never invites a substitute. An open round grants at most one qualifying prepared answer without a second model call.
- [ ] Replaying the recorded observations reconstructs floor mode, proposal order, invitations, leases, cancellations and delivery order without invoking candidates. A stale completion cannot publish.
- [ ] npm test passes including test/floor-modes.test.mjs with the real room adapter.
```

## Milestone

**Title** · Milestone: Make live Chat the default workspace

This is the complete creation body. After creation replace only `NEW` in the milestone’s `.id` with the returned issue number. Run Taskalisk doctor and check the result before adding membership.

````markdown
```yaml
.dag: issue-dag/2
.id: flyingrobots/desk#NEW
.kind: container
.children: [flyingrobots/desk#113, flyingrobots/desk#26, flyingrobots/desk#21, flyingrobots/desk#41, flyingrobots/desk#108, flyingrobots/desk#109, flyingrobots/desk#115, flyingrobots/desk#106, flyingrobots/desk#107, flyingrobots/desk#114, flyingrobots/desk#116, flyingrobots/desk#22, flyingrobots/desk#23, flyingrobots/desk#111, flyingrobots/desk#120, flyingrobots/desk#121, flyingrobots/desk#123]
```

## Outcome
After the existing title, a new Desk session opens a quiet live conversation. A person can direct a question to two participants, type the next message during a reply, inspect every invitation and reopen the same thread in Rune or Bijou.

## Out of scope
CHAT-05 inspection and branching, private user DMs, continuous recording and a persistent model conversation stay outside this milestone. WARP Drive stays under flyingrobots/desk#45. Studio and Echo dependencies retain their existing owners.

## Done when
- [ ] Each explicit submission commits once before inference. A withheld, refused or repeated post cannot launch a duplicate attempt.
- [ ] Eligible agents prepare structured replies from fresh, authorized inputs. Only an awarded speaker publishes. A silent slot can use an independently authorized command or arrange private recall.
- [ ] The room accounts for every requested participant. Stalls, cancellation and optional audio cannot block typing or hide the public result.
- [ ] Headless, Rune and Bijou traces agree on public IDs and order. Reopening with caches removed releases no effects. Switching faces preserves the room, draft and reader position.
- [ ] A clean launch opens Chat after the title. An existing preference still wins.
````

### Roadmap membership

The proposed frontmatter for [#98](https://github.com/flyingrobots/desk/issues/98) follows. Resolve `NEW` and review the numbered block before applying it. Leave the rest of the body unchanged.

```yaml
.dag: issue-dag/2
.id: flyingrobots/desk#98
.kind: container
.children: [flyingrobots/desk#45, flyingrobots/desk#73, flyingrobots/desk#87, flyingrobots/desk#88, flyingrobots/desk#94, flyingrobots/desk#95, flyingrobots/desk#NEW]
```

### Task membership

Each new task joins the milestone after its number is known. Here is the complete first membership change for C01. The milestone number replaces `NEW`, and the returned task number replaces `C01`. Review the numbered block before applying it. Render roadmap views before and after each membership change. Append each subsequent task once to the last verified block, showing the complete resolved frontmatter each time.

```yaml
.dag: issue-dag/2
.id: flyingrobots/desk#NEW
.kind: container
.children: [flyingrobots/desk#113, flyingrobots/desk#26, flyingrobots/desk#21, flyingrobots/desk#41, flyingrobots/desk#108, flyingrobots/desk#109, flyingrobots/desk#115, flyingrobots/desk#106, flyingrobots/desk#107, flyingrobots/desk#114, flyingrobots/desk#116, flyingrobots/desk#22, flyingrobots/desk#23, flyingrobots/desk#111, flyingrobots/desk#120, flyingrobots/desk#121, flyingrobots/desk#123, flyingrobots/desk#C01]
```

The final membership should be the 17 initial children followed by these RFC rows in filing order.

[C01](#c01) · [C02](#c02) · [C03](#c03) · [C04](#c04) · [C05](#c05) · [C06](#c06) · [C07](#c07) · [C08](#c08) · [R01](#r01) · [R02](#r02) · [C11](#c11) · [C09](#c09) · [C10](#c10) · [R05](#r05) · [R06](#r06) · [C12](#c12) · [C13](#c13) · [C14](#c14) · [C15](#c15) · [C16](#c16) · [R04](#r04) · [R07](#r07) · [C17](#c17) · [C18](#c18) · [C22](#c22) · [C19](#c19) · [C20](#c20) · [R03](#r03) · [C23](#c23) · [C21](#c21)

## Issue bodies

Taskalisk produced creation previews for [C01](#c01), [R01](#r01), [C11](#c11), [C16](#c16). Each preview has all its prerequisite numbers. Review each title and body independently. The approved creation command inserts one `.id` line with the returned GitHub reference. Creation does not authorize execution.

For a held row, `flyingrobots/desk#Cxx` or `flyingrobots/desk#Rxx` denotes a missing issue number. These are deliberately invalid references. Recompile with all filed mappings, substitute the actual references and preview the exact resolved body before requesting approval. Never drop an unfiled parent to make a row pass.

## C01

**Title** · Bind one room to the live session

Creation preview available.

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#26]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C01
rfc_row_sha256: d3591e93cc5a1206806828d9975156241657747127d263a73b6e227d7bad65a7
```

## Outcome
An accepted title exit resolves exactly one authorized room for the active project.

## Scope
`src/desk-application.ts`, `rust/chat-kernel/src/trusted_host.rs`, `test/floor-modes.test.mjs`. Estimate · 85 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] `flyingrobots/desk#26` — The room contract names the project, worldline and authorization basis.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Replay enter twice then resume. Both observations name one room and one roster.
- [ ] Substitute another project or a stale root. Entry stays unavailable with zero provider calls.

## Background
`audit/live-chat-plan.md` row C01 · CHAT-01. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
A session rewrite binds the project, participant, epoch and verified room root. Resume checks that binding before restoring a view.

## Test plan
- Add both acceptance cases under `C01` in `test/floor-modes.test.mjs`. Run `npm run build:ui` followed by `node --test test/floor-modes.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Room binding on session entry. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C01 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C01 and identifies the verified room binding on session entry in the trace.
````

## C02

**Title** · Correlate a submitted draft with one room message

Held for [C01](#c01).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C01, flyingrobots/desk#108]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C02
rfc_row_sha256: 2314b176db28fdca8cab152d85b2896b107ac51c4d11887a658ded7febb1ea6e
```

## Outcome
A submitted draft revision identifies one accepted message across retries.

## Scope
`src/desk-app.ts`, `src/node-agents.ts`, `test/floor-modes.test.mjs`. Estimate · 80 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C01 — The room key scopes submission identity.
- [ ] `flyingrobots/desk#108` — The draft tick supplies the immutable revision.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Deliver one submission twice across a lost acknowledgement. Verify one room message and the same receipt.
- [ ] Change the payload under its ID or type new text before the receipt. Reject the mismatch and preserve newer edits.

## Background
`audit/live-chat-plan.md` row C02 · CHAT-02. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The draft receipt and post share a submission ID distinct from the conversational turn ID. Lost acknowledgements trigger a read by ID. Only the matching revision clears.

## Test plan
- Add both acceptance cases under `C02` in `test/floor-modes.test.mjs`. Run `npm run build:ui` followed by `node --test test/floor-modes.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Draft to room receipt correlation. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C02 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C02 and identifies the verified draft to room receipt correlation in the trace.
````

## C03

**Title** · Project an authorized live thread

Held for [C01](#c01).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C01, flyingrobots/desk#114]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C03
rfc_row_sha256: b8ea61d72bd9233df331d3fa4260744e3e33f8d7e0573874ac15c4b4066345c4
```

## Outcome
One authorized observation supplies the complete public Chat view at a named cut.

## Scope
`src/ui/chat-thread.ts`, `src/node-chat.ts`, `test/room-ledger.test.mjs`. Estimate · 95 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C01 — The binding fixes which room may be read.
- [ ] `flyingrobots/desk#114` — History supplies bounded messages at a verified revision.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Compare ordered IDs and floor state against the headless observation for empty, populated and all-pass rooms.
- [ ] Mix epochs or deny access. Refuse the view without reading JSONL or leaking private offers.

## Background
`audit/live-chat-plan.md` row C03 · CHAT-01. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
A bounded query joins message IDs, authors, roster and public floor disposition at one root. Denial, incomplete coverage and an empty room have separate representations.

## Test plan
- Add both acceptance cases under `C03` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Public room observation. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C03 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C03 and identifies the verified public room observation in the trace.
````

## C04

**Title** · Render the live thread through shared Wesley blocks

Held for [C03](#c03).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C03]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C04
rfc_row_sha256: 3d618d8d80a5e9b02b94342199b5116dcece54b76489fc1b2d55733261682eab
```

## Outcome
A single thread block presents the same ordered conversation in Rune and Bijou.

## Scope
`src/ui/chat-thread.ts`, `packages/bijou-rune/src/blocks.rs`, `experiments/rune-block/live.test.mjs`. Estimate · 95 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C03 — Both faces need the same public observation.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Compare message IDs, author labels and line order in headless, native and cell captures at 80×24 and a maximized viewport.
- [ ] Resize through wide glyphs, a long code block and an empty thread. No row disappears beneath the composer.

## Background
`audit/live-chat-plan.md` row C04 · CHAT-01. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The existing preview block consumes the live projection. Stable message IDs key wrapping, author labels and the compact roster. Both renderers share the same block tree.

## Test plan
- Add both acceptance cases under `C04` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Shared thread block. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C04 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C04 and identifies the verified shared thread block in the trace.
````

## C05

**Title** · Keep the reader anchored during new replies

Held for [C04](#c04).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C04]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C05
rfc_row_sha256: a47d4a9e0306657a73977e93982adfa47a3ec2dfcee07cf9a16524c00f10fa97
```

## Outcome
A reader away from the bottom stays on the selected text during reflow.

## Scope
`src/ui/chat-thread.ts`, `src/ui/view-focus.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 80 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C04 — The measured thread exposes stable rows for a text offset.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Scroll up during a reply, append two deltas and resize. The same text remains visible. Jump to latest resumes following.
- [ ] Invalidate the anchor by changing authorized coverage. Show the nearest permitted position without revealing a hidden message.

## Background
`audit/live-chat-plan.md` row C05 · CHAT-02. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
A UI rewrite records message ID, text offset and follow state from observed scrolling. Layout derives the visible range from that position.

## Test plan
- Add both acceptance cases under `C05` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Workspace scroll anchor. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C05 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C05 and identifies the verified workspace scroll anchor in the trace.
````

## C06

**Title** · Focus a graph-owned multiline composer

Held for [C01](#c01).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C01, flyingrobots/desk#109]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C06
rfc_row_sha256: a2837afd579556f97424dfa7e3d9ee65c96907e80082a862f8f73b325c3d17b6
```

## Outcome
The focused composer retains a graph-backed draft while replies arrive.

## Scope
`src/blocks/text-entry.ts`, `src/ui/view-focus.ts`, `src/desk-app.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 95 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C01 — The active room owns the editable draft.
- [ ] `flyingrobots/desk#109` — Rejected edits must remain inside the Echo route.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Type a wide character, paste two lines, press Shift+Enter and pause beyond two seconds. Verify one unsent draft in both renderers.
- [ ] Reject an edit at the draft limit. Preserve the prior selection and show the refusal without a fallback writer.

## Background
`audit/live-chat-plan.md` row C06 · CHAT-02. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
Text, paste and Shift+Enter use the existing draft rewrite. The editor projects cursor, focus, selection and revision. A reply cannot move focus.

## Test plan
- Add both acceptance cases under `C06` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Composer revision and focus. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C06 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C06 and identifies the verified composer revision and focus in the trace.
````

## C07

**Title** · Preview the intended recipients before sending

Held for [C06](#c06).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C06, flyingrobots/desk#115]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C07
rfc_row_sha256: c45e397ed072a39878914f8ccd359bfacccfc74c02bb3b7a4ce0317a1c2ea550
```

## Outcome
The composer identifies the requested participants from the current roster.

## Scope
`src/group-chat.ts`, `src/ui/chat-thread.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 70 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C06 — Addressing starts from a verified draft.
- [ ] `flyingrobots/desk#115` — Preview must use the same routing policy as admission.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Preview two named agents, a duplicate and an absent seat. Compare the ordered recipients with the accepted request.
- [ ] Change the roster before sending. A changed recipient set requires renewed confirmation. No hard-coded pair receives “both”.

## Background
`audit/live-chat-plan.md` row C07 · CHAT-02. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The preview projects the room resolver over draft text and roster revision. Direct mentions retain order. Unknown or ambiguous recipients stay visible for correction.

## Test plan
- Add both acceptance cases under `C07` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Recipient preview. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C07 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C07 and identifies the verified recipient preview in the trace.
````

## C08

**Title** · Send the active draft exactly once

Held for [C02](#c02), [C07](#c07), [C04](#c04).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C02, flyingrobots/desk#C07, flyingrobots/desk#C04]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C08
rfc_row_sha256: 792ca56fbb0dde5e779dbc664e0bb16e32c778a0ddb1efca55eb7ee3200ac85b
```

## Outcome
An explicit send consumes the reviewed draft once.

## Scope
`src/desk-app.ts`, `src/blocks/text-entry.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 85 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C02 — The post receipt settles a send.
- [ ] Row C07 — The visible recipients must match the send basis.
- [ ] Row C04 — Verify the human post in the same visible thread that will show the answer.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Race Enter and the button, then press Enter on the empty composer. Verify one submission and one visible human post before the first model response.
- [ ] Refuse the send while a new draft is open. Recover the rejected text separately without erasing the new draft.

## Background
`audit/live-chat-plan.md` row C08 · CHAT-02. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
Enter and the Send action request the same graph transition. The graph records pending content before dismissal. Typing a follow-up creates a separate revision.

## Test plan
- Add both acceptance cases under `C08` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Explicit send command. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C08 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C08 and identifies the verified explicit send command in the trace.
````

## R01

**Title** · Admit a structured stream one record at a time

Creation preview available.

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#115, flyingrobots/desk#116]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/R01
rfc_row_sha256: 61c614e16999061d8d6b6666b6939718f61bdfb6beafc7dcee0d0f879a1720b8
```

## Outcome
Every accepted agent frame has a unique receipt scoped to one attempt.

## Scope
`src/agent-reply.ts`, `src/node-agents.ts`, `src/room-ledger.ts`, `test/room-ledger.test.mjs`. Estimate · 90 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] `flyingrobots/desk#116` — The attempt supplies actor, request ID and recorded provider observations.
- [ ] `flyingrobots/desk#115` — The current epoch and slot determine who may propose output.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Admit reply, tool, handoff, message, context and a single terminal bid or pass per preparation. A bid binds a valid integer score and prepared reply reference. Split a multibyte record at every boundary and confirm one receipt per sequence.
- [ ] Truncate a tail, repeat a sequence with changed bytes or inject a directive as prose. Preserve an interrupted prefix without raw display, audio or execution.

## Background
`audit/live-chat-plan.md` row R01 · typed turns. `docs/topics/workspace/kitten-turns.md` defines the interaction.

## Approach
The adapter frames the JSONL protocol from #21 across arbitrary byte splits. Admission checks sequence, observer, cut and byte budget. Plain-text mode is negotiated before dispatch and has no executable directives.

## Test plan
- Add both acceptance cases under `R01` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Versioned frame admission. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for R01 links to its acceptance trace. No default changes in this task.

## Risks
A private frame could leak through a public surface. Inspect transcript, activity and playback after rejection.

## Definition of Done
The pull request links the before and after evidence for R01 and identifies the verified versioned frame admission in the trace.
````

## R02

**Title** · Publish only the authorized display stream

Held for [R01](#r01).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#R01, flyingrobots/desk#114]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/R02
rfc_row_sha256: 0fef5975780af30271014fdbd078f6d2e726f1808d55993d7d8a146d7e30b689
```

## Outcome
Only the floor holder’s display text reaches the transcript.

## Scope
`src/agent-reply.ts`, `src/ui/chat-thread.ts`, `src/node-agents.ts`, `test/room-ledger.test.mjs`. Estimate · 70 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row R01 — Only admitted records have trusted sequence and speaker identity.
- [ ] `flyingrobots/desk#114` — Verified history owns provisional and final text.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Hold the next sentence. Verify that the first authorized sentence is already visible once and matches the terminal transcript after release.
- [ ] Feed an unawarded reply or a context frame. No draft or control text becomes public.

## Background
`audit/live-chat-plan.md` row R02 · typed turns. `docs/topics/workspace/kitten-turns.md` defines the interaction.

## Approach
An awarded direct attempt may publish a validated sentence before completion. Prepared answers stay private until award. A sealed reply retains its accepted prefix on interruption.

## Test plan
- Add both acceptance cases under `R02` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Public sentence projection. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for R02 links to its acceptance trace. No default changes in this task.

## Risks
A private frame could leak through a public surface. Inspect transcript, activity and playback after rejection.

## Definition of Done
The pull request links the before and after evidence for R02 and identifies the verified public sentence projection in the trace.
````

## C11

**Title** · Fence a cancelled reply at its recorded attempt

Creation preview available.

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#115, flyingrobots/desk#116]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C11
rfc_row_sha256: 085ab41e456079e43fc75cab172cfb7fc2de979e0a3e6c26e624d4562ae30289
```

## Outcome
A committed stop prevents a cancelled attempt from publishing late output.

## Scope
`src/node-agents.ts`, `src/room-ledger.ts`, `test/agents.test.mjs`. Estimate · 95 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] `flyingrobots/desk#115` — The active lease identifies the attempt to revoke.
- [ ] `flyingrobots/desk#116` — The attempt record and outcome identify the external worker.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Race stop before dispatch, during output and after completion. Verify no stale publication or cancellation of the next turn.
- [ ] Lose the abort acknowledgement and restart. Keep the attempt uncertain with no automatic retry.

## Background
`audit/live-chat-plan.md` row C11 · CHAT-03. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
A cancellation rewrite revokes publication before the adapter aborts. Late completion settles evidence only. Emergency stop remains available during storage failure.

## Test plan
- Add both acceptance cases under `C11` in `test/agents.test.mjs`. Run `npm run build:ui` followed by `node --test test/agents.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Cancellation receipt. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C11 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C11 and identifies the verified cancellation receipt in the trace.
````

## C09

**Title** · Settle one prepared answer for an open question

Held for [R01](#r01), [R02](#r02), [C11](#c11).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#R01, flyingrobots/desk#R02, flyingrobots/desk#C11]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C09
rfc_row_sha256: 3a396272a9043bd420f0be5ed9c0d35ae91eedf5543008b8c8b5e6d2b901d26f
```

## Outcome
An undirected Chat question produces at most one prepared public answer.

## Scope
`src/group-chat.ts`, `src/room-ledger.ts`, `rust/chat-kernel/src/award_law.rs`, `test/room-ledger.test.mjs`. Estimate · 85 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row R01 — The current floor may award only a verified proposal from the structured protocol.
- [ ] Row R02 — Publication of the winner uses the admitted display stream.
- [ ] Row C11 — An unfinished speech attempt must be revocable without losing private work.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Hold one provider indefinitely and reverse two qualified arrivals. Each trace publishes only its first eligible answer with no second inference.
- [ ] Expire all slots or submit an invalid draft. No timeout speaker, losing draft or automatic follow-up appears.

## Background
`audit/live-chat-plan.md` row C09 · CHAT-03. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
Chat selects the first qualifying answer in recorded order. The award binds the prepared text. Unfinished speech proposals are cancelled while separately granted work retains its scope.

## Test plan
- Add both acceptance cases under `C09` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Quiet open-round policy. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C09 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C09 and identifies the verified quiet open-round policy in the trace.
````

## C10

**Title** · Preserve every explicit invitation

Held for [C09](#c09), [C07](#c07).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C09, flyingrobots/desk#C07]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C10
rfc_row_sha256: 901417cadc6bb6d70bfd17545f7ab87e9ef12a0066cf06871a496f3247b75596
```

## Outcome
Each explicitly requested agent receives exactly one public outcome.

## Scope
`src/group-chat.ts`, `rust/chat-kernel/src/admission.rs`, `test/room-ledger.test.mjs`. Estimate · 75 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row C09 — Sequence. Verify the single-speaker path before exercising multiple invitations.
- [ ] Row C07 — Sequence. Settle the roster and mention-order examples in the preview before testing the invitation queue.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Address Grok then Codex while Local stalls. Let Grok yield. Codex still receives its invitation and Local receives none.
- [ ] Retry the first completion after the second award. Keep the latter valid and preserve separate pass, unavailable and timeout outcomes.

## Background
`audit/live-chat-plan.md` row C10 · CHAT-03. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The room consumes a deduplicated queue in mention order. A yield ends only the current opportunity. No uninvited agent fills an unavailable seat.

## Test plan
- Add both acceptance cases under `C10` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Direct invitation queue. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C10 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C10 and identifies the verified direct invitation queue in the trace.
````

## R05

**Title** · Eject context behind an opaque handle

Held for [R01](#r01).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#22, flyingrobots/desk#R01]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/R05
rfc_row_sha256: 3dcb56b3e7a9f10b95ae63dbdbc4c9519172a3fb16940848a36fd1323245466b
```

## Outcome
An ejected range leaves one participant’s next prompt while its authorized source stays intact.

## Scope
`src/echo-context.ts`, `src/node-chat.ts`, `test/room-ledger.test.mjs`. Estimate · 85 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] `flyingrobots/desk#22` — Each participant has its own bounded lookback.
- [ ] Row R01 — Context commands require an admitted private frame.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Eject a recent range, pin a distinct source for two turns and compare prompts for two participants. The transcript stays unchanged.
- [ ] Attempt to eject the current question or use a foreign handle. Refuse without exposing text, counts or labels.

## Background
`audit/live-chat-plan.md` row R05 · typed turns. `docs/topics/workspace/kitten-turns.md` defines the interaction.

## Approach
A private rewrite binds the handle to a source selection, branch and participant. It filters recent text before packing and preserves protected sources. A pin has a bounded lifetime.

## Test plan
- Add both acceptance cases under `R05` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Scoped context handle. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for R05 links to its acceptance trace. No default changes in this task.

## Risks
A private frame could leak through a public surface. Inspect transcript, activity and playback after rejection.

## Definition of Done
The pull request links the before and after evidence for R05 and identifies the verified scoped context handle in the trace.
````

## R06

**Title** · Fetch older evidence on the next fresh turn

Held for [R05](#r05).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#R05]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/R06
rfc_row_sha256: fa576739b853e8787a80f853dabd7ed5670a241175a868acbf7a3d8b18d457f6
```

## Outcome
A valid recall request delivers authorized evidence once on the next eligible invocation.

## Scope
`src/echo-context.ts`, `src/node-chat.ts`, `src/node-agents.ts`, `test/room-ledger.test.mjs`. Estimate · 85 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row R05 — The handle names an immutable selection with bounded visibility.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Request evidence and pass. Restart, then verify the next eligible prompt contains the exact passage once and the following prompt omits it.
- [ ] Revoke the grant or exhaust the byte budget. Distinguish denied or partial reads from absence without exposing inaccessible details.

## Background
`audit/live-chat-plan.md` row R06 · typed turns. `docs/topics/workspace/kitten-turns.md` defines the interaction.

## Approach
A fetch or query resolves against its source cut. The next prompt rechecks disclosure, deduplicates overlap and records a bounded cursor. A delivered result never edits a running prompt.

## Test plan
- Add both acceptance cases under `R06` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Private evidence delivery. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for R06 links to its acceptance trace. No default changes in this task.

## Risks
A private frame could leak through a public surface. Inspect transcript, activity and playback after rejection.

## Definition of Done
The pull request links the before and after evidence for R06 and identifies the verified private evidence delivery in the trace.
````

## C12

**Title** · Build each new invocation from an authorized room cut

Held for [R06](#r06).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#R06, flyingrobots/desk#23]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C12
rfc_row_sha256: 7d612cb5db8142b5ee4fff7a49c061cd9b1dc275df82d96b363b4f9ac8ba73bc
```

## Outcome
Each model attempt begins with only the authorized context for that participant.

## Scope
`src/node-chat.ts`, `src/node-agents.ts`, `test/agents.test.mjs`. Estimate · 80 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row R06 — Fresh prompts must include authorized one-time recall.
- [ ] `flyingrobots/desk#23` — Private deliveries must reach the intended recipient once.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Give two recipients different read grants at the same cut. Compare retained input IDs and observe two fresh provider calls.
- [ ] Revoke access between preparation and release. Deny dispatch and omit other participants’ private proposals from replay.

## Background
`audit/live-chat-plan.md` row C12 · CHAT-03. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The invocation binds input digest, recipient and room cut to a fresh CLI invocation or HTTP request. Warm model weights confer no conversation memory.

## Test plan
- Add both acceptance cases under `C12` in `test/agents.test.mjs`. Run `npm run build:ui` followed by `node --test test/agents.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Invocation context reference. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C12 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C12 and identifies the verified invocation context reference in the trace.
````

## C13

**Title** · Show a quiet status line for each turn

Held for [C03](#c03).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C03, flyingrobots/desk#116]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C13
rfc_row_sha256: 912b7ad8fea90aa46224495caa3fe10bcdf6373020d4eb0cc090f655161adcfd
```

## Outcome
One compact status line explains a turn while no answer is visible.

## Scope
`src/ui/room-ledger.ts`, `src/ui/chat-thread.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 65 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row C03 — The current cut supplies the public participants and disposition.
- [ ] `flyingrobots/desk#116` — Invocation evidence distinguishes activity from an unconfirmed launch.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Compare the line at preparation, award, reply, all-pass and timeout. A pass stays distinct from a stalled or failed worker.
- [ ] Deliver a duplicated or out-of-order event. No extra join or invented speech appears.

## Background
`audit/live-chat-plan.md` row C13 · CHAT-03. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
A pure projection maps confirmed turn events to concise labels. After a reply, details collapse behind Activity. The line never claims success for missing evidence.

## Test plan
- Add both acceptance cases under `C13` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Inline activity summary. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C13 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C13 and identifies the verified inline activity summary in the trace.
````

## C14

**Title** · Expand an authorized turn ledger

Held for [C13](#c13).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C13]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C14
rfc_row_sha256: 451d6c3a69f4b505a16c6cef4da47709922a4c3257b189bbe2cacfff1aa399a4
```

## Outcome
Activity reveals the authorized sequence behind a single turn.

## Scope
`src/ui/room-ledger.ts`, `src/ui/view-focus.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 85 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row C13 — The inline status identifies the turn whose evidence is requested.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Expand a mixed round with a pass, timeout and winner. Compare order, reasons and timing with public receipts. Closing returns focus to the opener.
- [ ] Revoke a read while open. Exclude private answers, raw prompts and ungranted details from both renderers.

## Background
`audit/live-chat-plan.md` row C14 · CHAT-03. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
A UI rewrite binds expansion to a turn and room cut. The drawer docks or overlays according to observed width. Keyboard and pointer reach the same action.

## Test plan
- Add both acceptance cases under `C14` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Expanded activity view. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C14 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C14 and identifies the verified expanded activity view in the trace.
````

## C15

**Title** · Expose Stop while composing a follow-up

Held for [C11](#c11), [C13](#c13).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C11, flyingrobots/desk#C13]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C15
rfc_row_sha256: fee742b88978c16f5b2be79b49e1ba520143ad54ca29a6cbcbe6452d522db347
```

## Outcome
Stop remains reachable while the next draft has focus.

## Scope
`src/blocks/shortcuts.ts`, `src/desk-app.ts`, `src/ui/chat-thread.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 65 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row C11 — The action requires an attempt-scoped cancellation command.
- [ ] Row C13 — The status identifies the current target.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Stop a reply by keyboard and then in a separate trace by pointer. Both retain the unsent draft and settle once.
- [ ] Race an old click with a new award. It cannot stop the newer holder or present an unconfirmed exit as success.

## Background
`audit/live-chat-plan.md` row C15 · CHAT-03. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The Stop control and Ctrl+X bind the same observed attempt. Pending cancellation renders immediately from the admitted intent and settles from readback.

## Test plan
- Add both acceptance cases under `C15` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Stop action target. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C15 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C15 and identifies the verified stop action target in the trace.
````

## C16

**Title** · Persist the quiet Chat preset

Creation preview available.

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#121]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C16
rfc_row_sha256: feae3a630c5dff8faa54b018d99e78174ed6c360aed25dff6f6d1126ad58c39b
```

## Outcome
Chat opens with explicit send and quiet presentation unless an authorized override exists.

## Scope
`src/ui/settings.ts`, `src/desk-app.ts`, `test/settings.test.mjs`. Estimate · 80 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] `flyingrobots/desk#121` — The settings projection owns effective workspace preferences.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Inspect first-use defaults and restore a saved override after restarting. The default path issues no audio or microphone start.
- [ ] Open an old profile and deny a settings write. Retain the last verified preset without local shadow state.

## Background
`audit/live-chat-plan.md` row C16 · CHAT-04. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
One versioned preset selects a static roster and explicit send. It disables unsolicited follow-ups, interjections, music, typing sounds and speech by default. The choice confers no device permission.

## Test plan
- Add both acceptance cases under `C16` in `test/settings.test.mjs`. Run `npm run build:ui` followed by `node --test test/settings.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Chat preset defaults. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C16 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C16 and identifies the verified chat preset defaults in the trace.
````

## R04

**Title** · Authorize a timed tool directive exactly once

Held for [R01](#r01), [R02](#r02).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#R01, flyingrobots/desk#111, flyingrobots/desk#R02]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/R04
rfc_row_sha256: 62e11067a5ab5dd9fec3f5548d4d488a712cc61ce2279eb0d6acabb03485d7c2
```

## Outcome
A typed tool command can execute only under its own grant at the declared time.

## Scope
`src/pure-tool-protocol.ts`, `src/node-pure-tools.ts`, `src/node-agents.ts`, `test/room-ledger.test.mjs`. Estimate · 95 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row R01 — Each command needs a verified frame identity.
- [ ] `flyingrobots/desk#111` — Pure tool execution returns an admitted result.
- [ ] Row R02 — After-reply commands require a verified publication.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Exercise each timing on a fake port and compare intent, durable attempt, result and publication order. Replay emits zero calls.
- [ ] Deny a grant, duplicate an ID or lose the floor before publication. No duplicate, unauthorized or orphaned after-reply action executes.

## Background
`audit/live-chat-plan.md` row R04 · typed turns. `docs/topics/workspace/kitten-turns.md` defines the interaction.

## Approach
An allowlisted command binds tool reference, arguments, request ID and when. Immediate work needs its own authority. Before-reply results permit a bounded fresh continuation. After-reply work requires the matching publication.

## Test plan
- Add both acceptance cases under `R04` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Typed command timing. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for R04 links to its acceptance trace. No default changes in this task.

## Risks
A private frame could leak through a public surface. Inspect transcript, activity and playback after rejection.

## Definition of Done
The pull request links the before and after evidence for R04 and identifies the verified typed command timing in the trace.
````

## R07

**Title** · Let a silent participant finish private work

Held for [R04](#r04), [R06](#r06), [C09](#c09), [C12](#c12).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#R04, flyingrobots/desk#R06, flyingrobots/desk#23, flyingrobots/desk#C09, flyingrobots/desk#C12]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/R07
rfc_row_sha256: 4be03bf36829b4a332efbc7d295dee8244b456eaed387383e5a935bf31d01c4d
```

## Outcome
A listener can finish permitted private work without publishing or delaying the winner.

## Scope
`src/group-chat.ts`, `src/room-ledger.ts`, `docs/topics/workspace/kitten-turns.md`, `test/room-ledger.test.mjs`. Estimate · 105 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row R04 — Tool work requires independently authorized attempts.
- [ ] Row R06 — Recall must survive a pass.
- [ ] `flyingrobots/desk#23` — Private messages need the recipient inbox.
- [ ] Row C09 — The open round must close without waiting for listeners.
- [ ] Row C12 — Delivery to a listener must be checked against the next fresh prompt.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Race three slots. One wins, one requests memory and passes, one sends an authorized private note. Observe one public answer and exactly one private delivery to each intended next prompt.
- [ ] Reject self-granted tools and unauthorized handoffs. No private event reopens bidding, triggers speech or starts a second room round.

## Background
`audit/live-chat-plan.md` row R07 · typed turns. `docs/topics/workspace/kitten-turns.md` defines the interaction.

## Approach
Each eligible Kitten gets a private participation slot. A pass or lost bid ends speech eligibility only. Cancel unneeded proposals while retaining already admitted context operations, reads and scoped deliveries.

## Test plan
- Add both acceptance cases under `R07` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Listener settlement. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for R07 links to its acceptance trace. No default changes in this task.

## Risks
A private frame could leak through a public surface. Inspect transcript, activity and playback after rejection.

## Definition of Done
The pull request links the before and after evidence for R07 and identifies the verified listener settlement in the trace.
````

## C17

**Title** · Mount live Chat behind the workspace selector

Held for [C04](#c04), [C08](#c08), [C16](#c16), [C10](#c10), [C12](#c12), [C15](#c15), [R02](#r02), [R07](#r07).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C04, flyingrobots/desk#C08, flyingrobots/desk#C16, flyingrobots/desk#C10, flyingrobots/desk#C12, flyingrobots/desk#C15, flyingrobots/desk#R02, flyingrobots/desk#R07]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C17
rfc_row_sha256: 9d4b39e64ef385719cd264da4ea32b6660a60f2a7f7dcf5c8832aa80ebcfd38e
```

## Outcome
Selecting Chat after the title opens the real bound room.

## Scope
`experiments/rune-block/window.mjs`, `src/desk-application.ts`, `src/desk-app.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 100 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C04 — The selected face needs a live thread.
- [ ] Row C08 — The composer must submit to the bound room.
- [ ] Row C16 — Selection must restore verified defaults.
- [ ] Row C10 — Directed turns must route correctly.
- [ ] Row C12 — Live dispatch needs a bounded prompt.
- [ ] Row C15 — The workspace must expose cancellation.
- [ ] Row R02 — The live display needs the authorized sentence stream.
- [ ] Row R07 — Silent work must be isolated from public presentation.

## Safe intermediate state
The selector requires an explicit choice. First entry still uses the previous default.

## Acceptance
- [ ] From the normal title path select Chat and submit a message through the existing live adapter using a controlled provider. Both faces show the committed ID.
- [ ] Fail room verification or remove scene assets. A failed binding shows unavailable without synthetic history or dispatch. Chat needs no scene assets.

## Background
`audit/live-chat-plan.md` row C17 · CHAT-04. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The selector changes a workspace projection on the existing session. Live entry uses the authorized thread and input blocks. The wallet replay fixture stays isolated.

## Test plan
- Add both acceptance cases under `C17` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Opt-in workspace selection. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C17 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C17 and identifies the verified opt-in workspace selection in the trace.
````

## C18

**Title** · Restore a conversation across presentation changes

Held for [C17](#c17), [C05](#c05), [C14](#c14).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C17, flyingrobots/desk#C05, flyingrobots/desk#C14]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C18
rfc_row_sha256: 3260aea12d11e78f5b9cddabc9ff5f93acb961f003bd3c1ba84c9ec55aeb41dd
```

## Outcome
A change of face or preset preserves the active conversation.

## Scope
`experiments/rune-block/window.mjs`, `src/ui/view-focus.ts`, `src/desk-app.ts`, `experiments/rune-block/live.test.mjs`. Estimate · 95 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C17 — The selector supplies a mounted live conversation.
- [ ] Row C05 — The reader position has a durable identity.
- [ ] Row C14 — An open drawer has a recorded focus target.

## Safe intermediate state
Chat remains opt-in. A failure blocks default entry.

## Acceptance
- [ ] During generation switch Chat → Cosmos → Lounge → Chat and flip F4 in both directions. Check identical room, attempt and draft IDs with no duplicate effects.
- [ ] Resize a narrow drawer while changing faces. Focus returns to the correct control and F4 never awards the floor.

## Background
`audit/live-chat-plan.md` row C18 · CHAT-04. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The presentation rewrite keeps the room, attempt, draft, scroll position and prior focus together. F4 switches faces. Workspace selection uses a distinct command.

## Test plan
- Add both acceptance cases under `C18` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Presentation handoff. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C18 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C18 and identifies the verified presentation handoff in the trace.
````

## C22

**Title** · Review a final dictated draft in Chat

Held for [C06](#c06).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C06]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C22
rfc_row_sha256: bdb3bd009f9b30fc1261f10cfee5ce0809eb60f9434a63d1d23bb401ce465786
```

## Outcome
A final dictation result enters the same editable Chat draft as typed text.

## Scope
`src/dictation.ts`, `src/desk-app.ts`, `src/blocks/text-entry.ts`, `test/floor-modes.test.mjs`. Estimate · 65 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C06 — The composer owns the current reviewed draft.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Inject partial, final and duplicate final observations with a fake input port. Check one editable draft with no automatic publication.
- [ ] Revoke permission or type during capture. Preserve typed bytes and reject stale results without storing raw audio.

## Background
`audit/live-chat-plan.md` row C22 · CHAT-02. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
A verified utterance reference supplies the sealed text under current permission. A result cannot overwrite a newer revision. Only explicit send publishes in quiet Chat. Unavailable capture stays disabled.

## Test plan
- Add both acceptance cases under `C22` in `test/floor-modes.test.mjs`. Run `npm run build:ui` followed by `node --test test/floor-modes.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Draft utterance admission. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C22 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C22 and identifies the verified draft utterance admission in the trace.
````

## C19

**Title** · Prove the live two-recipient conversation

Held for [C17](#c17), [C14](#c14), [C22](#c22).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C17, flyingrobots/desk#C14, flyingrobots/desk#C22]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C19
rfc_row_sha256: 73506f852cf09949b492cca187b0519ec656f1998999fbb01a4de3928c85a3ff
```

## Outcome
One reproducible trace explains a direct conversation in both renderers.

## Scope
`experiments/rune-block/live.test.mjs`, `test/floor-modes.test.mjs`. Estimate · 90 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C17 — The real entry path must exist.
- [ ] Row C14 — The exercise verifies each recipient’s final evidence.
- [ ] Row C22 — The input trace includes review of a sealed synthetic utterance.

## Safe intermediate state
Chat remains opt-in. A failure blocks default entry.

## Acceptance
- [ ] Address Grok then Codex with Local stalled. Type while Grok answers. Repeat with reviewed synthetic dictation. Match outcomes and draft content across native, cell and headless traces.
- [ ] Repeat with one requested worker dying, all agents passing and a late cancelled response. No fallback reply, lost draft or duplicate effects.

## Background
`audit/live-chat-plan.md` row C19 · CHAT-04. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
An integration fixture drives the title, live workspace and controlled providers with a recorded schedule. Timestamps measure submit to visible post, confirmed activity and first readable text separately.

## Test plan
- Add both acceptance cases under `C19` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Live acceptance fixture. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C19 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C19 and identifies the verified live acceptance fixture in the trace.
````

## C20

**Title** · Prove an offline reopen from Echo alone

Held for [C19](#c19), [C05](#c05).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C19, flyingrobots/desk#C05]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C20
rfc_row_sha256: 7ee8534ef3bcc665e6d37eb1cb8f4b06a404df8c39dcdfd3984ce5165384a6ee
```

## Outcome
Reopening a saved room reproduces its authorized transcript without live effects.

## Scope
`test/room-ledger.test.mjs`, `experiments/rune-block/live.test.mjs`. Estimate · 100 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C19 — Sequence. Freeze the accepted live trace before checking restart parity.
- [ ] Row C05 — The recovered window must resolve the authorized anchor.

## Safe intermediate state
Chat remains opt-in. A failure blocks default entry.

## Acceptance
- [ ] Save an all-pass turn and a successful reply. Reopen and compare message IDs, order and anchor against the original verified cut. Count zero model, tool and audio releases.
- [ ] Interrupt publication or revoke a grant before reopening. Preserve uncertainty and exclude denied content without redispatch.

## Background
`audit/live-chat-plan.md` row C20 · CHAT-04. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
A fresh-process test opens the same persisted project with derived caches and legacy JSONL removed from a disposable copy. Recorded grants govern historical decisions. Current disclosure checks still restrict reads.

## Test plan
- Add both acceptance cases under `C20` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Cold reopen fixture. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C20 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C20 and identifies the verified cold reopen fixture in the trace.
````

## R03

**Title** · Route speech and captions from the same published sentence

Held for [R02](#r02).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#R02, flyingrobots/desk#123]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/R03
rfc_row_sha256: bee2b0ffd1c4e80aae5e698c569456ed2d50a23ac294ca09c23ab181f83c3084
```

## Outcome
Each opted-in playback segment matches the published sentence and its subtitle.

## Scope
`src/agent-reply.ts`, `src/speech.ts`, `src/desk-app.ts`, `test/room-ledger.test.mjs`. Estimate · 70 changed lines including tests.

## Out of scope
Default entry belongs to C21. Private user DMs belong to CHAT-05.

## Prerequisites
- [ ] Row R02 — The published sentence supplies the sole public source.
- [ ] `flyingrobots/desk#123` — Speech needs a witnessed playback attempt.

## Safe intermediate state
The current default stays in place. Exercise this change through an isolated trace before live selection.

## Acceptance
- [ ] Use three distinct strings. Check display, a fake speech port and captions independently, then omit subtitles to verify the fallback.
- [ ] Mute speech or interrupt it mid-sentence. The transcript survives. Reopen offline with zero playback calls.

## Background
`audit/live-chat-plan.md` row R03 · typed turns. `docs/topics/workspace/kitten-turns.md` defines the interaction.

## Approach
The reply carries separate display, spoken and subtitle values. Absent subtitles use spoken text. Desk owns playback timing. Text renders without waiting for synthesis.

## Test plan
- Add both acceptance cases under `R03` in `test/room-ledger.test.mjs`. Run `npm run build:ui` followed by `node --test test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Sentence to caption binding. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for R03 links to its acceptance trace. No default changes in this task.

## Risks
A private frame could leak through a public surface. Inspect transcript, activity and playback after rejection.

## Definition of Done
The pull request links the before and after evidence for R03 and identifies the verified sentence to caption binding in the trace.
````

## C23

**Title** · Prove structured replies through the live adapter

Held for [C17](#c17), [R03](#r03), [C19](#c19).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C17, flyingrobots/desk#R03, flyingrobots/desk#C19]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C23
rfc_row_sha256: 44b06f262710a123fc1dec2f4854fc5c36ebd07279fd72f8e9f8caf95f4e05ea
```

## Outcome
A recorded live conversation reproduces the same public and private outcomes from the structured protocol.

## Scope
`test/agents.test.mjs`, `test/openai-agent.test.mjs`, `test/room-ledger.test.mjs`. Estimate · 95 changed lines including tests.

## Out of scope
Default entry belongs to C21. New workspace modes stay outside this milestone.

## Prerequisites
- [ ] Row C17 — The opt-in live entry point supplies the real adapter and listener path.
- [ ] Row R03 — Display, narration and subtitles have separate destinations.
- [ ] Row C19 — Sequence. Check split protocol records on the same live fixture after the two-recipient baseline passes.

## Safe intermediate state
Chat remains opt-in. A failure blocks default entry.

## Acceptance
- [ ] One response uses different display, spoken and subtitle strings, an after-reply command and a context edit. A listener fetches and passes. Verify one publication and a fresh prompt with the expected private evidence.
- [ ] Replay malformed, truncated and cancelled variants. Count zero offline dispatches and zero exposed command frames on both faces.

## Background
`audit/live-chat-plan.md` row C23 · CHAT-04. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
Controlled CLI and HTTP sources emit the same split records. The trace compares authorized display, optional speech, command receipts, inbox deliveries and next-turn input against their projections.

## Test plan
- Add both acceptance cases under `C23` in `test/agents.test.mjs`. Run `npm run build:ui` followed by `node --test test/agents.test.mjs test/openai-agent.test.mjs test/room-ledger.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Protocol parity fixture. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The evidence for C23 links to its acceptance trace. No default changes in this task.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C23 and identifies the verified protocol parity fixture in the trace.
````

## C21

**Title** · Make Chat the first workspace after the title

Held for [C18](#c18), [C23](#c23), [C20](#c20).

````markdown
```yaml
.dag: issue-dag/2
.kind: task
.type: task
.blocked_by: [flyingrobots/desk#C18, flyingrobots/desk#C23, flyingrobots/desk#C20]
.size_hours: 1
rfc: audit/live-chat-plan.md#1/C21
rfc_row_sha256: c416415b91cb0952c62c46a1292a769f8fc177fc17f379c8df1239651927da1f
```

## Outcome
A new session enters Chat by default after the existing title screen.

## Scope
`src/desk-application.ts`, `experiments/rune-block/window.mjs`, `docs/topics/workspace/README.md`, `experiments/rune-block/live.test.mjs`. Estimate · 65 changed lines including tests.

## Out of scope
Inspector and branching (CHAT-05) stay separate.

## Prerequisites
- [ ] Row C18 — Switching and restoration must preserve the same session.
- [ ] Row C23 — Structured response parity is a release condition.
- [ ] Row C20 — Offline restart is a release condition.

## Safe intermediate state
A saved workspace preference still wins. Existing rooms reopen with the same identities.

## Acceptance
- [ ] Launch the ordinary window and terminal in clean profiles. Enter once, type immediately and inspect the first verified Chat cut. Resume a saved Cosmos session without switching it.
- [ ] A repeated title action or missing history cannot create a second room. Verify the previous entry policy can be restored without discarding conversation history.

## Background
`audit/live-chat-plan.md` row C21 · CHAT-04. `docs/topics/workspace/chat-first.md` defines the interaction.

## Approach
The first-entry rewrite chooses Chat only for an unconfigured session. An existing choice wins on resume. The title remains unchanged and the other presets stay selectable.

## Test plan
- Add both acceptance cases under `C21` in `experiments/rune-block/live.test.mjs`. Run `npm run build:ui` followed by `node --test experiments/rune-block/live.test.mjs`.
- Repeat the same input trace with a delayed or duplicate final observation. Compare admitted IDs and dispositions. Offline replay releases zero effects.

## Contracts touched
Default entry policy. Additive behavior for live Chat. Historical receipts keep their original interpretation.

## Docs and changelog
The workspace controls guide documents first entry and restoring another preset.

## Risks
A stale observation could change a later turn. Verify correlation across restart and replay.

## Definition of Done
The pull request links the before and after evidence for C21 and identifies the verified default entry policy in the trace.
````
