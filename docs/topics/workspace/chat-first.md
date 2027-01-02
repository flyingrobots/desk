# Chat as the default workspace

**Accepted milestone · 2027-01-02.** Keep the title screen. Make a quiet, text-first group chat the next default workspace. Start with [#113](https://github.com/flyingrobots/desk/issues/113). A message you send must survive even when nobody answers.

The [current workspace](README.md) still opens Cosmos. Build live Chat behind an opt-in preset until [CHAT-01 through CHAT-04](#delivery-order) pass together in Rune and Bijou. Keep the shared [UI graph](ui-state-machine.md), [conversation history](conversation-history.md) and [fresh model calls](kitten-turns.md#live-prototype). Speech and the animated scenes remain optional. WARP Drive and CHAT-05 can proceed separately.

## Try the read-only prototype

After `just setup`, run `just chat-replay` from the repository root. The first run builds the group-chat WebAssembly demo if missing. Run `bash experiments/group-chat-graph-model/build.sh` again after changing the kernel. The preview reads the wallet scenario, without launching agents, audio or the live room.

Use Left and Right to seek through WARP history and F4 to flip between cells and native controls. Start at cut 19. Press Left four times to see the bids and pass, then Right once to see the lease holder. Click a portrait or press 1, 2 or 3. The first click fans out its layers. Subsequent clicks shift the palette and then morph the symbol. Each layer starts slightly later and settles after a damped bounce. The timing follows [Bairui Su’s Observable sketch](https://observablehq.com/d/f5b43aa4166d7dea). The preview derives offsets and palettes from the agent and click count for repeatable playback. Rune honors Reduce Motion. Bijou draws the outlines in Braille. The presentation graph retains the chosen form across seeks and F4. Floor labels follow the selected room cut. This offline scenario has no speech playback, so only explicit input triggers the animation. The transcript shows the latest lines that fit. The live composer, scrollback, expandable activity and presets below remain planned.

### Parley Dial

The three slices follow roster order clockwise from the top. A filled slice marks the author of the latest published message. The center lights for a human message and never opens the microphone. A thin rim in Rune or denser shading in Bijou marks the agent who holds the floor. These are replay cues. They do not measure audio.

From cut 19, press Right three times for Local, five more for Codex and another five for Agy. Go backwards to retrace the sequence. Click a slice to flash it and shift that agent’s portrait without changing the room. The graphite finish and illuminated arcs take inspiration from [Paul Buffa’s chart](https://observablehq.com/@pstuffa/neumorphism-pie-chart).

## One live conversation

Connect the [thread block](../../../src/ui/chat-thread.ts) to the live room. Start with the parts of CHAT-01 through CHAT-03 needed for one complete exchange. Use the same WARP message IDs for live display, scrollback and replay. Keep the JSONL log out of the rendering path. Rune and Bijou should show the same conversation.

1. **Write.** Focus the composer on entry. Show the intended recipients before sending. Enter sends once, Shift+Enter inserts a newline and a pause leaves the draft alone. Keep dictation available. Leave music, speech, the dial and animated portraits off by default in Chat.
2. **Read.** Show the committed human message immediately. Under it, show one quiet line of confirmed activity. Replace it with the answer or a specific outcome. Put scores, timing and cancellation details behind **Activity**. Keep Stop and the next draft usable throughout.
3. **Know whose turn it is.** For ordinary room questions, publish one qualifying [prepared answer](kitten-turns.md#live-prototype) and return control to the human. A direct mention addresses only that person. An explicit request for several people gives each a separate opportunity to answer. A fast reply must never erase another requested turn. Quiet mode should suppress unsolicited follow-ups and interjections.

**Acceptance exercise.** Send one message, “@grok @codex please check this change”, while Local is stalled. Verify both recipients before sending. Let Grok finish first and start typing a follow-up. Codex must still answer or show a specific outcome. Neither reply may steal focus, move a reader away from earlier messages or erase the draft. Stop a pending attempt and deliver its result late. Reopen the conversation and verify the same messages in the same order, with no duplicate model or audio effects.

Measure send to visible human message, first confirmed activity and first readable answer separately. Check a failed provider and an all-pass round as well. Promote Chat to the default only after the entry checks below pass.

## First minute

Enter the room and type immediately. See who is present, who answered and why someone stayed silent. Keep the answer readable even when several agents are working. Open activity only when the outcome needs an explanation.

```text
 Desk / Project                  Chat ▾    Codex · Grok · Local
 ──────────────────────────────────────────────────────────────
                              You  Can both of you check this?
                                   @codex  @grok

 Grok     The second write can finish after the worker exits.
          ▸ 2 files inspected · 1 failed test         [Changes]

          ▸ Activity · Codex unavailable
 ──────────────────────────────────────────────────────────────
 [＋]  Message the room…                         [Mic] [Send]
```

This example shows two explicit recipients. Expanding **Activity** shows what happened to each request in tick order. A timeout, an unavailable model and a pass have different labels. Selecting a pass shows its recorded reason or “No reason supplied”. The agent’s name opens its inspector. A private conversation requires a separate, visibly addressed thread and scoped read permissions.

Use one centered reading column. On wide windows the activity drawer docks beside it. In narrow windows the drawer overlays the thread and restores focus on close. Leave the composer and Stop reachable during a reply. A long answer wraps naturally without a fixed-height card or a second click to read it.

## One room, two independent choices

| Preset | Main surface | Defaults for a new profile |
| --- | --- | --- |
| Chat | Transcript, compact roster and inline floor summary | Static, quiet, explicit send |
| Lounge | Same transcript with animated presence and a visible ledger | Ambient background, typing feedback and speech |
| Cosmos | Existing spatial scene with transcript overlay | Meshes, music and speech |

Changing preset preserves explicit user overrides, active calls, draft, selection, scroll anchor, participants and room identity. Changing renderer with F4 preserves the preset. Neither operation grants microphone access, resubmits a prompt or restarts a worker. Respect reduced motion across both faces. Keep the title experience separate.

```mermaid
flowchart LR
  I[Input or observed host event] --> R[WARP rewrite]
  R --> U[Workspace revision]
  U --> P[Preset and renderer]
  U --> A[Anchor, focus and expanded turn IDs]
  U --> T[Authorized room cut]
  T --> M[Messages and public activity]
  P --> B[Wesley blocks]
  A --> B
  M --> B
  B --> J[Bijou cells]
  B --> N[Rune controls]
```

Capture viewport geometry, key or pointer action, target ID and observed revision at ingress. Record preset, renderer, focus and anchor changes in the workspace. Store the anchor as a message ID and text offset so reflow can relocate it. Follow the tail only while already there. When reading earlier turns, show a count and a jump-to-latest action. Keep the anchor stable during streaming, resize and face changes.

Only committed effect requests may reach ports. Record completion, refusal, timeout or cancellation against the request ID. Reject stale approvals. Replay renders historical results without opening links, running tools, playing speech or starting capture. A fork retains historical permissions but must obtain live authority for new effects under the [external effects contract](external-effects.md).

## Component choices

Reviewed all 21 [AI Elements patterns](https://ui.shadcn.com/docs/ai-elements) in both Base and Radix. The following are Desk design choices. Each row groups patterns that can share a Wesley block.

| Inspiration | Desk block | Implementation direction |
| --- | --- | --- |
| [Chat](https://ui.shadcn.com/docs/ai-elements/base/chat), [Message](https://ui.shadcn.com/docs/ai-elements/base/message) | Thread and Turn | Bijou viewportSurface and markdown. Rune list rows with measured, selectable text. Keep the user prompt compact and give long answers the full text column. |
| [Prompt Input](https://ui.shadcn.com/docs/ai-elements/base/prompt-input), [Suggestion](https://ui.shadcn.com/docs/ai-elements/base/suggestion) | Composer | Reuse TextEntry and button bindings. Suggestions fill an editable draft. Only a submit intent can send it. |
| [Chain of Thought](https://ui.shadcn.com/docs/ai-elements/base/chain-of-thought), [Reasoning](https://ui.shadcn.com/docs/ai-elements/base/reasoning), [Subagent](https://ui.shadcn.com/docs/ai-elements/base/subagent) | Turn activity | Use progressiveDisclosureBlock and Rune Collapsible. Show public execution events and delegated results only. Never request private reasoning. |
| [Plan](https://ui.shadcn.com/docs/ai-elements/base/plan), [Queue](https://ui.shadcn.com/docs/ai-elements/base/queue), [Task](https://ui.shadcn.com/docs/ai-elements/base/task) | Work list | Use badge, progressBar and Rune ListRow. Distinguish proposed steps, queued requests and observed work. No invented percentages. |
| [Tool](https://ui.shadcn.com/docs/ai-elements/base/tool), [Confirmation](https://ui.shadcn.com/docs/ai-elements/base/confirmation) | Action request | Show target, scope and effect before approval. Use a Bijou modal and Rune action buttons. Bind approval to one pending request and revision. |
| [Terminal](https://ui.shadcn.com/docs/ai-elements/base/terminal), [Stack Trace](https://ui.shadcn.com/docs/ai-elements/base/stack-trace), [Test Results](https://ui.shadcn.com/docs/ai-elements/base/test-results) | Result | Use a bounded viewport and expandable failures. Sanitize control sequences. Rune ansi-log is optional. Show exit status and omitted line count. |
| [File Tree](https://ui.shadcn.com/docs/ai-elements/base/file-tree), [Checkpoint](https://ui.shadcn.com/docs/ai-elements/base/checkpoint) | Change set | Pair tree and renderDiff with Rune FileTree and diff. Select a file at the recorded tick. Preview a cut before explicitly branching. |
| [Inline Citation](https://ui.shadcn.com/docs/ai-elements/base/inline-citation), [Sources](https://ui.shadcn.com/docs/ai-elements/base/sources) | Evidence | Number references in the text. Use inspectorDrawer and Rune link controls with keyboard access. Resolve against the turn’s captured sources. |
| [Context](https://ui.shadcn.com/docs/ai-elements/base/context), [Model Selector](https://ui.shadcn.com/docs/ai-elements/base/model-selector) | Kitten inspector | Show the selected agent’s reported usage and available models. Use a meter and menus. Unknown usage stays unknown. Apply changes to future invocations. |

The [block contract](../../../src/blocks/view.ts) and [Rune adapter](../../../packages/bijou-rune/src/blocks.rs) already cover labels, buttons, panels, inputs and meters. An input role currently paints a container. Keep composition and cursor ownership in the shared editor. Rune Kit exports Collapsible, ListRow and FileTree, but the adapter needs explicit lowering and action bindings before Desk can use them directly. Both Rust manifests disable Kit defaults. Measure the cost of optional Markdown, terminal and timeline features before enabling them. Start with shared text runs and existing controls.

## Delivery order

The [Taskalisk delivery plan](../../../audit/live-chat-plan.md) covers CHAT-01 through CHAT-04. Its [issue packet](../../../audit/live-chat-issues.md) includes the seven structured-turn tasks R01 through R07 and the live protocol check C23. [Milestone #177](https://github.com/flyingrobots/desk/issues/177) includes the [sequencing edges](../../../audit/live-chat-plan.md#intentional-order). The live room stays opt-in at [#200](https://github.com/flyingrobots/desk/issues/200) until [#207](https://github.com/flyingrobots/desk/issues/207) passes.

1. **Keep the message** ([#113](https://github.com/flyingrobots/desk/issues/113)). Prove [one committed human post before preparation](prompt-submission.md#first-live-check) through the live entry point. In parallel, [#108](https://github.com/flyingrobots/desk/issues/108) proves the draft receipt. [#179](https://github.com/flyingrobots/desk/issues/179) correlates the two after #108 and [#178](https://github.com/flyingrobots/desk/issues/178) land.
2. **Confirm the room contract** ([#208](https://github.com/flyingrobots/desk/issues/208)). Compare the integrated #113 receipt with the [landed #26 audit](../../../audit/warp-chat.md), the promoted kernel and prepared replies. Record who can commit a post, offer an answer, grant the floor and cancel an attempt.
3. **Explain who speaks** ([#115](https://github.com/flyingrobots/desk/issues/115), after [#208](https://github.com/flyingrobots/desk/issues/208) and [#41](https://github.com/flyingrobots/desk/issues/41)). Validate structured replies in [#21](https://github.com/flyingrobots/desk/issues/21) before setting the provider bounds in [#41](https://github.com/flyingrobots/desk/issues/41). Use those bounds for the floor. Replay ordered proposals, explicit invitations and cancellations. Each requested recipient gets a visible outcome. A prepared winner needs no second inference.
4. **Reopen the conversation** ([#114](https://github.com/flyingrobots/desk/issues/114), after [#208](https://github.com/flyingrobots/desk/issues/208), [#115](https://github.com/flyingrobots/desk/issues/115) and [#107](https://github.com/flyingrobots/desk/issues/107)). Settle the floor vocabulary in #115 first. Recover the transcript, search results and authorized context from Echo alone. Start the recovery prerequisites [#79](https://github.com/flyingrobots/desk/issues/79) and [#106](https://github.com/flyingrobots/desk/issues/106) independently of the floor work.
5. **Make Chat the default.** Exercise the four cards below on the same live room. Verify focus, scroll position and draft recovery across renderer changes. Resume without generating replies or playing audio again.

### Workspace checks

- [ ] **CHAT-01 · Room projection.** Map a verified room cut into ordered turns, roster and floor facts. Test two bidders, one pass, timeout, interruption and late completion. Compare headless and rendered IDs. The [current reader](../../../src/node-chat.ts) reverses JSONL records for browsing. Keep that browser for inspection and remove its authority over the live transcript.
- [ ] **CHAT-02 · Read and reply.** Compose Thread, Turn and Composer in [the workspace](../../../src/desk-app.ts). Test an empty room, multiline paste, wide glyphs, long code, scrollback during streaming and one submission per Enter. Check both faces at 80×24 and a maximized window.
- [ ] **CHAT-03 · Explain this turn.** Expand the inline floor summary into the ledger. Show participants even when nobody wins. Test keyboard and pointer navigation, a worker dying mid-turn and a rejected approval. A missing completion must stay visible.
- [ ] **CHAT-04 · Make Chat the entry default.** Commit the preset on first entry. Restore on resume. Test Chat → Cosmos → Lounge → Chat during generation with an unsent draft, then F4 in each preset. Verify no duplicate worker, audio or message effects. Keep Chat usable without scene assets.
- [ ] **CHAT-05 · Inspect and branch.** Add scoped context, source and file views, then checkpoint preview and fork. Test offline replay with zero live calls and private messages excluded from room readback.

Ship the first four together as the default experience. Keep the existing entry path until those checks pass.
