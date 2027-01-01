# Music Studio on WARP

**Proposal · Desk design baseline `4c65104` · pending review**

Make **F8** the place to answer three questions about a track. What is playing? What can I change? What did the Kitten just do?

Start with a real, editable arrangement in the terminal. Select a lane and a range, mute it for one pass, ask a Kitten for an alternative, then compare the two versions over exactly the same bars. Keep the version you like. The chat message, proposed edit and resulting song revision stay linked.

## First interaction

*Proposed terminal view. The blocks represent occupied bars, not a waveform. The example assumes a player capable of reporting its render boundary.*

```text
 F8  STUDIO   North Window                  [Stop]  120 BPM   4/4
 Saved r18    Player r17 · bar 8            Change queued · bar 10
 ARRANGE      MIX      CHANGES                    Loop  7–10
                   05   06   07  >08   09   10   11   12
   1  Drums   M S  ==== ==== ==== ==== ==== ==== ==== ====
 > 2  Bass    M S  ==== ==== [=== ==== ==== ===] .... ....
   3  Pad     M S  .... .... ==== ==== ==== ==== ==== ====
   4  Lead    M S  .... .... .... .... .... ++++ ++++ ++++
 Selection   Bass · bars 7–10        1 pending suggestion
 Enter Inspect   M Mute   S Solo   L Loop   K Ask   ? Keys
```

1. Open Studio and point to the Bass lane. Use **↑/↓** for lane and **←/→** for bar. Extend the selection with **Shift+←/→** or drag across the ruler. Moving the cursor is silent.
2. Press **L** to set a rehearsal loop for the selection. Press **M** to mute the selected lane for monitoring. The UI labels the override **Monitor only**. The saved arrangement stays intact.
3. Press **K** to open a normal composer with a removable selection chip. Ask “Leave more room for the voice here.” The request carries the selected lane, bars, revision and permitted context. The Kitten receives no ability to start playback from the chip.
4. Open **Changes**. Inspect the proposed edits and choose **Hear A**, **Hear B**, **Keep B** or **Discard**. Each audition is a fresh request. Keeping B commits a revision. Closing the panel never accepts a suggestion.
5. If a change misses the next render boundary, keep its highlight and show the actual target bar. If the backend cannot switch at a verified boundary, show **Saved · restart to hear**. Offer **Restart from selection** only when the player can honor the range.

**First shipping slice.** Load a saved track, show its real lanes, select a lane, compare the original with a muted preview while stopped, and keep or discard the edit. Render each preview through the existing one-shot path after validation. This works without promising live seek, sample-accurate switching or a new sound engine.

## What to change first

| Current evidence | Proposed improvement |
| --- | --- |
| The [drawer](../../../src/ui/synth-studio-drawer.ts) derives a pattern with `stepPatternBar`, cycles a chord label and can draw `fallbackWave`. Custom playback shows patch summaries. | Draw occupancy from actual notes. Label missing analysis and measurements. Hide decorative notes and guessed chords in the editor. |
| [Desk controls](../../../src/desk-app.ts) toggle ambient or stop a custom track. The four knobs affect ambient parameters. | Give ambient and the selected song distinct panels. Put lane mute, solo and focused-range audition next to the material they affect. |
| [TrackSpecInput](../../../src/studio-bridge.ts) is a flat patch array plus indexed notes. A chat action can replace a whole track. | Assign stable musical identities on import. Let a Kitten propose a change to one clip without resubmitting the rest. |
| [Jam MCP](../../../scripts/desk-jam-mcp.mjs) keeps local channel state and sends commands. [desk-jam](../../../rust/src/bin/desk-jam.rs) renders the following bar while the current file plays. | Route every caller through one command contract. Distinguish accepted, scheduled, rendered, applied and observed output. A successful pipe write establishes delivery to the pipe only. |

## The song graph

Keep the **score**, the **performance** and the **editor** independently addressable. A project owns immutable song revisions. A session owns playback attempts, monitor overrides and queued transitions. A workspace owns selection and review state. A room owns the conversation that requested an edit.

```mermaid
flowchart TD
    P["Project"] -->|contains| S["Song"]
    S -->|head| V["Revision 18"]
    V -->|parent| B["Revision 17"]
    V -->|uses| T["Tempo and meter"]
    V -->|places| L["Lane version"]
    L -->|plays through| H["Patch version"]
    L -->|contains| C["Clip placement"]
    C -->|references| N["Pattern version"]
    N -->|owns| E["Note event"]
    A["Kitten proposal"] -->|based on| B
    A -->|accepted by edit| V
    U["Workspace selection"] -->|targets stable ID| E
```

*Illustrative slice.* Revision 18 accepts one proposal against 17. A lane places a versioned pattern through a patch. The UI resolves its selected event by stable identity against a named revision. Cross-graph arrows represent verified references. Unchanged content can be shared across revisions.

| Record | Identity and values | Rewrite invariant |
| --- | --- | --- |
| Song and revision | Song ID, head, parent revision, author, edit ID, exact project cut, tempo, meter, loop and effect settings | Compare the expected head. Append a revision and move the head in one project rewrite. Preserve the old root. |
| Lane and patch | Stable lane ID, order, name, patch version, saved mix and automation references | Sorting a lane never changes the instrument of its notes. A renderer channel is a temporary export index. |
| Clip and pattern | Placement ID, start and length in ticks, pattern ID and version, loop count | Edit this placement by default. Fork a shared pattern on local edit. Changing all linked repeats requires an explicit scope and preview. |
| Note event | Stable event ID, local start, positive duration, MIDI pitch and velocity under a pinned scale | Validate bounds and overlap policy before publication. Preserve coincident notes as separate IDs. Never round an imported off-grid note silently. |
| Proposal | Base song revision, actor, normalized operations, affected IDs, source message and invocation, rationale and status | A suggestion has no write or play authority. Recheck the selected scope, grants and versions at acceptance. |
| Performance | Session, source revision, mix overrides, requested range, loop iteration, generation, render profile, attempt and last evidence | A queued plan cannot claim it is playing. Only one foreground music generation may own the output. |
| Studio view | Surface instance, focused control, mode, lane ID, range, zoom, scroll, selected proposal and layout generation | A redraw has no editing rights. Restoring a cursor cannot seek the player or send a prompt. |

**Keep history proportional to edits.** For a pitch change create a new event version, a changed pattern and new references along the affected path. Retain the stable note ID. Store PCM and long immutable blobs outside the hot graph under bounded content references. Avoid committing a node per sample, pixel or empty grid cell.

### From the current track format

- Import through an authorized project attachment revision using `std.files@1`. Preserve the original bytes. Generate deterministic initial IDs from the source revision, entity kind and original ordinal. Reuse the ID map on subsequent saves. Keep duplicate notes distinct.
- Start with one lane per patch, one pattern per lane and a common placement origin. Use the source BPM and ticks per beat. Record the assumed 4/4 meter when the input omits it. Leave empty lanes visible.
- Lower a selected revision to a sorted channel map and validated track plan. Preserve delay, reverb and release tails. Test import → export → import for musical equivalence including simultaneous notes. Keep edit identities in the project even when the export format lacks them.
- Respect the selected backend’s limits. The current bridge accepts at most eight patches and 64 notes per track input. Validate before normalization. Reject an unrepresentable edit with the actual limit and the affected IDs. Never truncate, substitute a demo track or silently clamp at the adapter.
- Start with explicit integer units for note ticks, milliseconds, MIDI values and gain in thousandths. Distinguish legacy fractional gain from integer gain using a source profile. Require the [Studio numerical contract](../../rfcs/adr-studio-numerical-contract.md) at admission and native decode.

## Editing in the terminal

Use the existing drawer for transport and mix. Provide an expanded arrangement surface using the same selection when the user needs detail. Preserve **Tab** and **Shift+Tab** for cycling workspace focus. Bind the following shortcuts only while Studio owns the event and no editor or modal captures it.

| Control | Intended action | Guard and feedback |
| --- | --- | --- |
| **F8**, **Esc** | Focus Studio, then dismiss one active layer at a time | Restore the prior focus. Changing views never starts or stops music. |
| **1**, **2**, **3** | Arrange, Mix, Changes | Keep one lane selection across views. At narrow widths show one lane plus its inspector and a text range. |
| **Enter** on a lane | Open the clip inspector | Show start, length, patch and event count. Select a note row for pitch, start, duration and velocity. |
| **Enter** on a field, arrows, **Enter** | Begin a draft, adjust one value and commit | Show old and new values with units. Escape abandons the draft. Dragging a value commits once on release. |
| **M**, **S**, **L** | Monitor mute, solo and range loop | Solo masks other lanes. Explicit mute still wins. Show silent output as a valid state. Provide **Save mix** to publish supported overrides. |
| **Space** or transport button | Play from the selected origin or stop | Keep Stop available during startup and unknown state. Offer Pause only when the player can report a resumable offset. |
| **K** | Ask a Kitten about this selection | Attach an immutable selection chip. Require explicit send for a proposed edit request. Preserve the existing draft. |
| **U**, **Shift+U** | Undo or redo a committed edit | Submit a new inverse or reapplication against the current head. A conflicting edit opens review. |
| Mouse, keyboard or command palette | Select, extend, inspect, commit or cancel | All routes produce the same typed commands. Ignore pointer releases from retired layouts. Provide a keyboard equivalent for every gesture. |

*Proposed inspector and review example. Values illustrate one edit, not a music transcription.*

```text
 CHANGES   #P6   Kitten Ada   based on r17       [View chat]
 Bass / clip c4 / bars 7–10                         1 change
   event e21    duration    4 ticks  ->  2 ticks
   unchanged    pitch · velocity · start · all other lanes
 [Hear A]   [Hear B]   [Keep B]   [Discard]        Esc Back
```

The current revision might have changed since Ada answered. If a user also edited event e21, show **Base / Yours / Proposed** with both values and require a choice. For disjoint edits, build a new preview on the latest revision and ask for acceptance again. Validate the entire operation list before publishing. Never accept half a suggestion.

## How a live edit reaches the player

```mermaid
sequenceDiagram
    actor User
    participant UI as Studio view
    participant W as WARP
    participant P as Player adapter
    User->>UI: Accept edit while bar 8 plays
    UI->>W: Apply proposal against revision 17
    W->>W: Commit revision 18 and pending change
    W-->>UI: Saved 18, current plan 17
    P->>W: Generation 4 sealed through bar 9
    W->>W: Commit plan 18 for bar 10
    W->>P: Release claimed replacement for bar 10
    alt Boundary confirmed
        P->>W: Applied at bar 10 with frame and rate
        W-->>UI: Plan 18 applied
    else No reliable confirmation
        W-->>UI: Application unknown, stop available
    end
```

*Proposed player contract.* A commit can succeed while playback remains on the previous plan. Target the first unsealed bar that also meets the backend’s lead time. If the player seals it before acceptance, record the rejection and replan visibly. The current Jam interface needs a correlated boundary acknowledgment before live replacement can be advertised.

Use distinct coordinates for WARP history, musical position and audio time. Bar labels are one-based. Store half-open tick ranges. At 120 BPM, 4/4, four ticks per beat and 44,100 frames per second, one bar is 16 ticks or 88,200 frames. A tick is 5,512.5 frames. Derive each boundary from the segment origin using checked rational arithmetic and the pinned rounding rule. Rounding each tick independently drifts. A tempo change starts a new segment with its own exact anchor.

A seek moves a transport cursor. A graph rewind changes which committed revision is under inspection. A loop wraps the musical position and increments its iteration. Use generation, iteration and absolute output frame together to reject stale observations at the same musical bar.

## External evidence and rewind

Apply the [Desk boundary contract](external-effects.md) to all callers, including keyboard, pointer, Kitten directives, MCP and ambient startup.

| Source | Captured input | Committed effect and returned values |
| --- | --- | --- |
| Editor or agent | Actor, command ID, scope, selected IDs, base revision, operation values and units | Project rewrite or review proposal. A separate save/export intent carries target and exact revision. Capture written revision, denial or partial result. |
| Clock and player | Clock epoch and monotonic sample, sample rate, generation, rendered-through frame, first mutable bar, reported device position and coverage | Commit a plan with revision, frame range, gains, profile, loop policy and generation. Bind release to a stable attempt. Record applied frame, refusal, loss or unknown. |
| Audition | Chosen versions, range, common start state, pre-roll, output route and level | Release one fresh audition per choice. Capture render identity, start, stop and output coverage. Atomically arbitrate with active music. |
| Ambient, speech and typing | Source preference, speech activity, beat anchor, note group and effective levels | Separate monitor gains from the saved mix. Restore gain after the last speech claim. Cancel obsolete notes on replacement. |
| Stop or device loss | Target generation, reason and last known position | Fence pending starts first. Record actual stop or unknown. Emergency halt remains available during persistence failure. |

**A/B comparison.** For the first version stop before audition and render A and B from a common origin with identical tempo, route and gain. Include pre-roll to reproduce sustained notes and effect tails. If a common state cannot be established, label the result **Independent previews**. A seamless live switch needs verified renderer state and a compatible player. Compare with the [counterfactual listening proposal](../../rfcs/0017-listen-to-a-counterfactual.md).

**Rewind.** Restore the song, selection, permission state, mix and pending changes at the selected cut. An authorized fork before a revocation retains the earlier branch-local grant. Inspect and reproduce silently. Replaying history never sends MCP commands, plays a WAV or asks the Kitten again. A new audition requires fresh output authority. Returning to live operation reconciles physical releases even when they occurred after the selected cut.

## History and remix in F8

[Desk #8](https://github.com/flyingrobots/desk/issues/8) already specifies causal composition edits, exact historical TrackSpec reconstruction and a scrubber. Use that issue as the owner. Its [project prerequisite](https://github.com/flyingrobots/desk/issues/3) still applies. Keep musical types in Desk and Studio so Echo remains domain neutral. Resolve old Synth SDK names against the [current bundle pins](../sdk-and-lawpacks/README.md) before implementation.

*Proposed history strip inside Changes. The two cursors are independent.*

```text
 SONG HISTORY     1 Bass ─── [2 Add pad] ─── 3 Add bells · head
 Selected edit    2 of 3    Ada · patch added   [Show diff]
 Audition range   bars 5–8  · stopped           [Hear this cut]
 Left/Right Edit    Home/End First/Last    F Fork remix    Esc Back
```

- Focus the history strip to move by causal edit with arrows or a click. Show author, operation, parent and the exact selected revision. Disable movement at either end. Empty history offers no audition or fork. A single revision is selectable.
- Reconstruct the exact historical track with its original patch, note, BPM, effects and numerical profile. A changed head cannot substitute for a missing dependency. Show the missing reference. Scrubbing alone makes no sound and leaves the live head intact.
- **Hear this cut** explicitly requests one fresh audition. **F** asks for a child name and confirms the parent cut. Restore the branch’s permissions there. Commit the next edit on the child. Returning to the original reveals the unchanged later edits.
- Exercise three commits in order. Add a bass part, a pad patch, then bell events. Selecting commit two must include the pad and exclude the bells. Reopen and compare its canonical TrackSpec with the original second commit. Move or delete a note and change BPM, a patch and an effect on a remix. Each edit must have its own recoverable cause.

## Three related listening proposals

These open planning issues have separate outcomes. The ordinary edit review above intentionally shows the author. Keep each experiment subject to its own decision.

**[Blind comparison of saved takes · #65](https://github.com/flyingrobots/desk/issues/65).** Pin both revisions, identical tempo map, meter, passage length, frame rate and pre-roll. Preserve rests. Refuse mismatched timing in the first experiment. Render both in advance. Apply gain to monitoring only, attenuating to a common measured loudness with shared peak headroom. Disable matching when measurements are unreliable or a take is silent. Use a shared frame cursor and a short bounded crossfade for mid-phrase switching. If synchronized playback is unavailable, label ordinary sequential previews separately. Store A/B assignment, range, levels, render pins and private preference. Keep names out of labels, accessible descriptions, speech and filenames until explicit reveal. Keyboard A/B switches announce only the chosen letter. Reopen after both heads advance and verify the exact same takes.

**[Last Bar · #103](https://github.com/flyingrobots/desk/issues/103).** For a first relay, fix meter, tempo, key and a monophonic instrument. Reject pickups, ties across cuts and hidden controller state. Four players each add four bars. The next receives only the final bar’s ordered relative events, agreed constraints and a blank four-bar canvas in a fresh context. Exclude project browsing, conversation, tool history, filenames and narration. Label any unisolated session open-book. Offer a text event list, preview, pass, branch from handoff and decline reveal. A confirmed reveal builds a separate arrangement from immutable takes. Verify identical handoff inputs for distinct hidden openings with identical final bars.

**[One changed decision · #142](https://github.com/flyingrobots/desk/issues/142).** Follow [RFC 0017](../../rfcs/0017-listen-to-a-counterfactual.md). Pin the parent at the end of bar 16, including frame mapping, room context, sustained voices and effect state or reproducible pre-roll. Change just the drum mute. Start comparison at bar 15, identify the first changed event and verify the original after offline restart. If the band generates four new bars, label that result a new performance. It cannot isolate the mute decision.

## Delivery and proof

| Increment | Demonstration | Keep disabled until verified |
| --- | --- | --- |
| 1. Read the score | Open a saved fixture in F8. Match every lane and occupied bar to its source, including a note crossing a bar. Resize without moving selection. | Invented patterns, unsourced meters and unsupported fields |
| 2. Edit while stopped | Edit duration, patch and FX. Reopen, scrub to the second of three commits, audition on request and fork without moving the parent. | Live replacement |
| 3. Compare with a Kitten | Request a change, preview both versions, accept one revision, then reproduce a same-event conflict. | Autonomous acceptance and unattended playback |
| 4. Perform live | Demonstrate the bar 8 → 10 case, delayed acknowledgment, stop race and missing player. Repeat through UI and MCP. | Live switch on adapters without boundary evidence |

The [Ambyte plan](../sdk-and-lawpacks/warp-lawpacks.md) keeps panel descriptions in `desk.studio@1` and proposes `desk.performance@1` for bounded operations. Reuse verified Studio authoring bundles. An authored plan cannot open a device. The [witnessed effects decision](../../rfcs/adr-witnessed-studio-effects.md) limits the first implementation proof to one-shot playback. Treat expanded performance modes as proposed work requiring their own evidence.
