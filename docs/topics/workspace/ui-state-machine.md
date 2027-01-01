# Desk UI state machine on WARP

**Design proposal · 2026-12-31 · Local design branch at `632a6ea` · [Migration row 3](../../../audit/warp-plan.md#proposed-missing-tasks)**

Give each [session](session-lifecycle.md) one authoritative workspace UI subgraph. WARP decides which surface owns an input, what changes, and what work to request. Bijou turns verified readback into terminal cells. The session still owns lifetime and effect release. The room still owns speaking rights.

**Try this as a design test.** Press **i**, type a draft, place the cursor halfway through it and press **F2**. Settings takes focus. Press **Esc**. The same draft, selection and cursor return. Press **Esc** again. The composer closes and retains its draft. Only the next **Esc** can ask to return to the title, assuming the workspace is otherwise clear. Replaying those inputs without drawing a frame must produce the same result.

The [Chat-first delivery plan](chat-first.md) applies this model to the default room, Lounge and Cosmos across both renderers.

## 1. Model independent dimensions

The graph stores the base view, open surfaces, underlying focus, modal stack and input mode independently. Opening a drawer does not destroy the view beneath it. A modal temporarily captures input without replacing the underlying focus. This avoids enumerating every possible combination.

```mermaid
flowchart TB
 S["Session · phase and owner epoch"] -->|owns| U["Workspace UI · revision"]
 U -->|shows| V["Base view"]
 U -->|orders| R["Focus ring"]
 R -->|contains| P["Open surface instances"]
 U -->|focuses| F["One eligible surface"]
 F -->|identifies| P
 U -->|stacks| M["Modal frames"]
 M -->|restore to| P
 U -->|uses| L["Layout · geometry and revision"]
 P -->|selects| B["Bound record or draft"]
 P -->|awaits| A["Request · target and generation"]
```

| Record | Authoritative fields | Constraint |
| --- | --- | --- |
| Workspace UI | Session ID, UI revision, routing revision, rule version, base view | Exactly one per session. Keep it in the session worldline so lifecycle and UI changes can commit atomically. |
| Base view | Workspace, Agent Output, Theme Playground or Synth Stage | One selected destination. Switching destinations records what to restore. |
| Surface | Stable kind, unique instance ID, visibility, local mode, selection key, scroll anchor, revision | Reopening allocates a new instance. A closing animation gives no input rights. |
| Focus ring | Ordered eligible surface IDs and one focused ID | Main is the fallback. No duplicate IDs or references to retired surfaces. |
| Modal frame | Instance ID, kind, allowed actions, return target, confirmation ID when applicable | Only the top frame captures input. Stale confirmation IDs cannot authorize another prompt. |
| Composer | Open flag, editing or pending mode, draft basis, cursor and selection, optional submission ID | A mode of Main. The draft engine owns text. Positions must be valid for the referenced draft. |
| Layout | Terminal dimensions, layout revision, ordered hit regions and coordinate convention | Derive regions from admitted geometry and a versioned layout rule. Pointer events cite the layout actually shown. |
| Request | Request ID, surface instance, subject, generation, source basis, status | Only the current request for that instance and subject can change its projection. |

The graph sketch shows reference roles. The focus edge identifies an existing surface. It does not create a second copy of the panel. The effective input owner is the top modal, otherwise the focused surface in an active workspace. A suspended workspace retains its focus but owns no terminal input.

## 2. A small, observable state machine

This diagram projects just Main, the composer and Settings. The two Settings states are snapshots of the same drawer over different underlying modes. They are useful test cases, not extra stored states. Assume no other surfaces or pending deadline in this example.

```mermaid
stateDiagram-v2
    [*] --> Browse
    Browse --> Compose : i
    Compose --> Browse : Escape keeps draft
    Compose --> Pending : Enter
    Pending --> Browse : accepted
    Pending --> Compose : refused
    Browse --> SettingsOverBrowse : F2
    SettingsOverBrowse --> Browse : dismiss settings
    Compose --> SettingsOverCompose : F2
    SettingsOverCompose --> Compose : dismiss settings
    state "Settings over workspace" as SettingsOverBrowse
    state "Settings over composer" as SettingsOverCompose
```

| Input | Guard | Rewrite |
| --- | --- | --- |
| **i** | Main or Chat owns a compose action | Focus Main, open the composer and restore a cursor valid at the current draft basis. |
| **F2** | Workspace shortcuts allowed | Open or focus Settings. If already focused, dismiss it and restore the previous eligible surface. |
| **Tab** or **Shift+Tab** | No modal or exclusive editor binding | Move one position around the committed ring, moving toward the previous entry for Tab and the next for Shift+Tab. Do not reorder surfaces. |
| **Enter** in the composer | Nonblank draft and no pending submission | Freeze the draft basis and submission ID. Close the editable layer immediately. While pending, consume repeated submits without issuing work. |
| Submission result | Exact pending ID and basis | On acceptance clear only the submitted revision. On refusal retain text and restore editing with a visible error. A newer modal keeps capture. |
| **Esc** | A dismissible owner exists | Dismiss exactly one layer. Keep the draft. Never forward the same key to the newly exposed owner. |

**Focus restoration.** Opening a new panel records the current target. If that target disappears, walk back through surviving predecessors, then use Main. Cycling to an existing panel updates the focused ID without adding another ring entry. Closing an unfocused panel removes its references without moving focus. Commit retirement and retargeting in one rewrite.

**Idle submission.** With the two-second typing delay in prototype `3541163`, opening a modal or moving focus away from the composer cancels its pending idle deadline. Restoring focus alone never sends. Require a fresh edit or explicit Enter. A manual submit and a due deadline compete for the same draft revision and can produce only one submission ID.

## 3. Route an event once

This diagram covers workspace input and session confirmations after first entry. The title shell handles first entry and the session handles resume. A title key cannot reach the retained composer.

```mermaid
flowchart TD
    I["Input with observed basis"] --> C{"Current owner and target?"}
    C -->|No| X["Reject without effects"]
    C -->|Yes| M{"Modal captures input?"}
    M -->|Yes| T["Top modal only"]
    M -->|No| L{"Workspace active?"}
    L -->|No| X
    L -->|Yes| K{"Input class"}
    K -->|Shortcut| G["Scoped command"]
    K -->|Key or paste| F["Focused owner"]
    K -->|Pointer| P["Hit test committed layout"]
    G --> A{"Permitted here?"}
    T --> A
    F --> A
    P --> A
    A -->|No| X
    A -->|Yes| W["Commit one rewrite and its intents"]
```

The terminal adapter reports a normalized key, paste, pointer or resize event. It attaches the observed session ID, owner epoch, event ID and relevant basis. The graph resolves the action using the committed routing table. An adapter cannot submit an arbitrary winning target.

1. Deduplicate by event ID and content before testing freshness. Return the earlier disposition on an identical retry. Reject a reused ID with different content.
2. Check owner epoch and routing revision. Advance the routing revision when focus, capture, input mode or bindings change. A new speech sample or unrelated history refresh cannot invalidate a keystroke. Sequence rapid edits against their draft predecessors so bursts of typing do not share a stale text basis.
3. Give a modal first refusal. Block unhandled input, including paste and pointer events. A confirmation accepts only its declared actions. **Ctrl+C** may replace a return confirmation with a quit confirmation in one commit.
4. Outside a modal, resolve reserved commands, then owner-specific bindings. Printable text belongs to an active text editor before ordinary accelerators. In particular, a typed tilde must insert text. Paste is a single insertion, never a sequence of shortcuts.
5. Hit-test pointer input at the presented layout revision. Reject a click after a resize invalidates that revision. Ignore decorative animation offsets. A click can focus a surface and select a row in one transaction.
6. Commit one disposition, changed graph records and any intent references together. Validate the resulting graph before publication. On failure keep the prior readback and issue no host action.

| UI area | Proposed routing contract |
| --- | --- |
| Commands, return and quit | **Ctrl+K** opens Commands. Confirmations have exclusive capture. Committing a confirmed transition updates the session and retires the modal together. |
| Settings, Chat, Records, Studio | **F2**, **Ctrl+L**, **Ctrl+P** and **F8** address independent surfaces. Open state, focus, selection, pending reads and effective settings are distinct facts. |
| [Backstage inside Chat](kitten-turns.md#backstage-inside-chat) | **b** from the focused Chat list opens live activity or pins a selected message. Preserve the draft and list cursor. A pinned inspection cannot seek the running room. |
| [Kitten Inspector and DMs](kitten-turns.md#kitten-inspector-and-private-messages) | **Enter** on a Backstage row opens that Kitten. Separate the room and private drafts. Bind every send to the displayed audience and current draft revision. |
| Debug palette and destinations | **F5** opens a capturing picker. Committing a destination dismisses the picker atomically. Records is a drawer destination. Synth Stage and Studio controls are distinct. |
| Project and Jim | **F7** opens the project surface. Model it as an explicit target. Jim takes exclusive editing ownership while active. A file save is a project intent bound to a revision. |
| Tools, agents and speech | A tool shortcut requests an authorized invocation. **Ctrl+X** requests cancellation for the current work ID. The UI can show pending cancellation but cannot declare that a process stopped. |
| Mic and dictation | A capture overlay binds the attempt to the original draft and target. Cancel, suspension or retirement revokes insertion rights. A late transcript never enters a different editor. |
| Notices, captions and visuals | Represent message identity, lifetime, dismissal, speaker and observed progress in graph state. Derive pixels, blink phase, stars and interpolation from committed settings, seeds and time. |

## 4. Late work cannot steal the UI

Opening Records, closing it, then immediately opening it again creates two requests for the same drawer kind. Checking only the name or an open flag would accept the wrong result.

```mermaid
sequenceDiagram
    participant T as Terminal
    participant U as WARP UI
    participant H as History adapter
    T->>U: Open Records
    U->>H: Read A for instance 4
    T->>U: Close Records
    U->>U: Retire instance 4
    T->>U: Open Records again
    U->>H: Read B for instance 5
    H-->>U: Result A for instance 4
    U-->>H: Stale, no view change
    H-->>U: Result B for instance 5
    U->>U: Commit snapshot and selection
    U-->>T: Render instance 5
```

Apply the same rule to Chat search, project loading, model lists, previews and setup. A completion must match the active request ID, instance, subject and source basis. Match the latest generation even if the drawer stayed open. Retain a selection by stable record ID across refresh. If it vanished, select the nearest valid successor, then predecessor, then nothing. A completion may update data behind a modal. It cannot take focus or dismiss the modal.

Background domain facts remain independent of a retired view. A confirmed project save can still update project history after its editor closes. Its old callback cannot reopen Jim or move the cursor. The next editor reads the committed project revision.

## 5. Restore and replay

A confirmed return to title closes transient modals, preserves the workspace and draft reference, cancels idle send and retires input capture. Resume revalidates references, applies newly observed geometry and restores a valid focus target before enabling input. Cold recovery additionally fences the old owner and discards process handles. Never restore a live microphone, a pending destructive confirmation or a right to replay an effect.

For the same accepted trace and rule version, compare selected view, ordered surface IDs, focused owner, modal frames, draft basis, cursor, selections and intent IDs at each cut. A headless run and a slow terminal must agree. Live animation can skip frames. Any value that affects a decision must first be admitted, including time and geometry.

### What enters and leaves the terminal

Use the [external effects contract](external-effects.md). Keep routing separate from captured input.

| Captured external values | Derived decision and outbound values | Result and rewind |
| --- | --- | --- |
| Key code, modifiers, repeat, normalized text or bounded paste reference, focus and edit basis | Resolve binding or insert one edit. Forward only a committed domain request with target and basis | Recompute the owner from historical focus and permissions. Never read the live clipboard during replay |
| Pointer action, button, cell coordinates, scroll delta, surface and presented layout ID | Recompute the hit from recorded geometry. Reject stale layouts | Retain presentation acknowledgment or unknown status. Suppress clicks without a verified layout |
| Resize, terminal capabilities, width policy and color depth | Commit layout and a bounded presentation lease. Render cells, cursor and mode changes from that revision | Capture presented layout, write error or detach if it influences routing. A write cannot prove a human saw it |
| Panel query, cursor and subject | Issue scoped data request with instance, generation and result limit | Retain authorized page or reference, ordering, omissions and errors. Never reopen external sources on seek |

Render through a standing, revocable presentation intent. A rewind viewer uses its own session. Its clicks and window size cannot change historical focus or consume an old confirmation. On live activation present a fresh layout before accepting pointer input.

## 6. Cutover from the current host

The current implementation splits authority among the [screen stack](../../../src/domain/desk-state-stack.ts), [shell router](../../../src/desk-application.ts#L318-L345), [focus helpers](../../../src/ui/view-focus.ts) and [workspace reducer](../../../src/desk-app.ts#L1459-L1628). The [debug palette](../../../src/ui/debug-palette.ts) defines the existing destinations. Today Project is outside the focus union and the tilde shortcut runs before editor handling. Explicit Project focus, exclusive debug capture and editor-first printable keys are proposed changes. Dictation and idle-send behavior reference prototype `3541163`, outside this design branch.

**First slice.** After session entry exists, migrate Main, composer, Settings, Commands and return confirmation together. Exercise the opening example through the real terminal application with a real WARP store and counting adapters. Use the existing [launch tests](../../../test/launch-flow.test.mjs) as compatibility evidence. Compare a shadow projection while the host still owns a route. At cutover disable its host writer. Refuse unavailable graph routes rather than silently switching authority.

| Acceptance trace | Required observation |
| --- | --- |
| Open Settings over the composer, dismiss it, then press Escape again | Cursor and draft survive. Each key dismisses one layer. |
| Paste and click behind a quit confirmation | Neither event changes underlying state or emits an effect. |
| Enter races an idle deadline, followed by repeated Enter | One submission. Refusal restores the original text. |
| Resize between mouse-down and activation | No action on a different row or surface. |
| Close and reopen Records, then deliver responses out of order | Only the second instance updates. Focus stays put. |
| Suspend with a draft and an open drawer, then resume at a smaller size | No automatic send. Restore valid selection and focus within the new bounds. |
| Kill the host after committing an intent, then replay without a renderer | The same UI cut is recovered. No provider, player, file write or device starts. |

**Decision requested for implementation.** Adopt one graph-owned routing transaction per input and make the terminal a projection plus an input adapter. Defer additional surfaces until the first slice passes with the old writers disabled.
