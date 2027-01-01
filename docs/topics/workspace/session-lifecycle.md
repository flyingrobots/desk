# Desk session lifecycle on WARP

**Design proposal · 2026-12-31 · Local baseline `631c6a7` · Taskalisk proposal [row 1](../../../audit/warp-plan.md#proposed-missing-tasks)**

Make a WARP session the authority for everything that happens after **Enter** on the title screen. The session owns workspace lifetime, admits input and authorizes effects. The room owns who gets to speak. The project owns files and revisions. The terminal renders their verified readbacks.

The key distinction is **leaving the workspace versus ending the session**. Suppose you ask a question, press **Ctrl+K**, choose **Return to title screen** and confirm. An agent can finish answering silently. Press **Enter** again and the answer is there, alongside your draft. Desk never starts reading the backlog aloud. Confirming **Quit Desk** ends that session.

## 1. Which state is Desk in?

The title screen can appear with no session or with a suspended one. The first Enter creates a session. Enter from Suspended resumes the same ID. Opening a confirmation changes the modal stack only. Escape dismisses it without changing the lifecycle.

```mermaid
stateDiagram-v2
    [*] --> Opening : Enter creates session
    Opening --> Active : bindings verified
    Opening --> Blocked : binding refused
    Blocked --> Opening : retry with new attempt
    Active --> Suspended : confirm return to title
    Suspended --> Active : Enter resumes session
    Active --> Closing : confirm quit
    Suspended --> Closing : confirm quit
    Opening --> Closing : cancel entry
    Blocked --> Closing : abandon
    Closing --> Closed : dispositions committed
    Closed --> [*]
```

| Phase | What the user sees | Permitted work |
| --- | --- | --- |
| Opening | Entering the workspace | Verify bindings and admit setup observations. No participant or audio starts yet. |
| Active | Cosmos and its current overlays | Route input to the committed focus target. Release only eligible attempts. |
| Suspended | Title screen | Finish the submitted human turn, settle reads and retain results. No mic, audio, idle send, new tool side effects or autonomous follow-up turns. |
| Blocked | Entry failure with retry or exit | Inspect the failure or retry the failed binding with a new attempt ID. Never switch to a second room controller. |
| Closing | Closing status | Revoke leases, request cleanup and record outstanding outcomes. No new ordinary work. |
| Closed | Terminal released | Read history only. A new entry gets a new session ID. |

**Policy choice.** A human submission accepted before suspension may still need bids or generation. Allow only that turn's bounded remaining work, including explicitly requested speakers. Freeze autonomous continuation until resume. A reply requiring a new external tool waits for a fresh decision. This tightens current background behavior and prevents an unattended chain of calls.

## 2. What exists in the graph?

The picture shows one session with one attempt. A session can have many attempts. Arrows crossing worldlines represent verified references. They do not assume a transaction spanning multiple engines.

```mermaid
flowchart TB
    S["Session · id, phase, owner epoch"]
    S -->|binds| P["Project ref · worldline and cut"]
    S -->|binds| R["Room ref · worldline and cut"]
    S -->|retains| W["Workspace · draft, focus, settings"]
    S -->|governs| L["Presentation lease · generation"]
    S -->|authorizes| A["Attempt · id, kind, status"]
    A -->|requires for audio| L
    A -->|cites| B["Basis · source receipt"]
    O["Observation · attempt id, sequence"] -->|reports on| A
```

| Record | Required identity and state | Rule |
| --- | --- | --- |
| Session | Project-scoped session ID, phase, owner epoch, revision, policy version, logical time | Exactly one current owner may admit work. A revision changes on every session commit. |
| Binding | Project or room ID, worldline, genesis, cut, receipt and root | Verify the target and parent relationship before advancing the reference. A matching tick number alone is insufficient. |
| Workspace | Draft reference and basis, selected views, focus, modal stack, settings revision, pending deadlines | Restore by readback. Persist accepted choices even when their only effect is visual. Never persist process handles. |
| Presentation lease | Session ID, owner epoch, generation, capabilities and revocation state | Only Active may hold a live lease. Each activation allocates a fresh generation. Microphone use also requires explicit user intent. |
| Attempt | Unique ID, kind, source receipt, payload reference, scope, status and optional lease | A turn-scoped provider can outlive presentation. A playback or capture attempt cannot. |
| Observation | Attempt ID, producer epoch, sequence, outcome, evidence reference | Match the expected attempt and scope. Record terminal outcomes once. Never infer that the user heard audio from a player acknowledgment. |

Use immutable attempt and observation identities. A view can cache a projection keyed by its committed basis. Evicting the cache cannot change future decisions. Raw microphone samples stay in bounded host buffers by default. Record the authorized capture, endpoint decision, accepted transcript and disposition under the workspace retention policy.

## 3. How a transition commits

Each command carries a unique command ID, actor, session ID, owner epoch, expected basis and typed payload. The basis includes the relevant resource revision, such as the draft revision for an idle send. The initial entry uses the project session registry and a unique entry ID before a session exists.

1. Resolve the command ID first. Return the original receipt on an identical retry. Reject reuse with different content.
2. Validate ownership, phase, target binding and affected revisions. Require the currently displayed confirmation ID for a destructive transition. Reject stale input without releasing work.
3. Commit the rewrite and any effect intents together. Publish only from verified readback. A failed commit leaves the previous state authoritative. If creating Opening itself fails, remain at the title with an error and no session.
4. Claim each releasable attempt once against its current scope. Recheck fences at the adapter boundary. If revocation wins, skip dispatch. If dispatch wins, request cancellation and observe the result. An uncertain release cannot be blindly retried.
5. Admit observations through the same command path. Check attempt identity and monotonic sequence rather than requiring an unchanged global head. An unrelated cursor move must not invalidate an incoming answer.

| Command | Required state | Committed result |
| --- | --- | --- |
| Enter fresh | No retained session for this entry | Allocate Opening once. Concurrent duplicate Enter returns the same session. |
| Bind or retry | Opening or Blocked respectively | Verify cuts and create the first lease on success. A retry returns to Opening. |
| Confirm return | Active with matching modal | Enter Suspended, revoke presentation, clear modals and unsubmitted send deadlines, retain draft and queue stop intents. |
| Enter retained | Suspended with verified bindings | Enter Active, apply observed terminal geometry, restore focus and issue a new lease. Restore ambient preference through a fresh intent only. |
| Confirm quit | Active or Suspended with matching modal | Enter Closing and fence new submissions and dispatch. Cancel pending room work and drain cleanup. |
| Cancel entry or abandon | Opening or Blocked | Enter Closing and invalidate pending binding work. |
| Seal | Closing with a disposition for every attempt | Commit Closed and retain the final verified cut. Unknown outcomes stay explicitly unknown. |

Use two independent fences. The owner epoch changes on takeover. The presentation generation changes on activation. Returning to the title revokes only the latter, so an authorized provider can still report its result. Closing also fences new work for the whole session.

The session never chooses a speaker. The room kernel commits a request or award. The session validates that receipt, binds it to the active project and authorizes the corresponding host attempt. The host returns a result keyed by attempt. The room accepts it only against the matching invocation. Advance the session's room reference after verifying that commit. If publication fails between commits, reconcile by immutable command ID before releasing further work.

## 4. What happens when a reply races suspension?

Here A is a provider call. B is speech already playing. Only B depends on presentation lease 7. At resume the retained answer is visible under lease 8.

```mermaid
sequenceDiagram
    participant UI as Terminal
    participant S as Session WARP
    participant R as Room WARP
    participant H as Host
    R->>S: Generation intent with award receipt
    S->>H: Release provider attempt A
    UI->>S: Confirm return to title
    S->>S: Suspend and revoke audio lease 7
    S->>H: Stop speech B under lease 7
    S-->>UI: Title with retained session
    H->>S: Late progress for B
    S-->>H: Stale progress ignored
    H->>S: Provider result for A
    S->>R: Admit result against live invocation
    R-->>S: Accepted message at new cut
    S->>S: Retain text and suppress speech
    UI->>S: Enter
    S-->>UI: Workspace at new cut with lease 8
```

Suspension commits before the title projection appears. Stop is a request, not proof that a device stopped. A matching terminal stop acknowledgment may settle B after revocation. Old progress cannot animate a speaker or reopen the device. If A finishes before suspension instead, the reply remains committed and any speech already authorized is fenced with B.

**Time belongs to the session.** The host reports clock observations. The graph orders them and fires due deadlines once. Renderer frames consume readback. Dropping every frame cannot delay bidding, trigger a send or award a turn. On resume an unsent draft requires a fresh edit or Enter. A long absence must never count as typing inactivity.

## 5. What survives a crash?

Recovery is an admission procedure for an existing session. These checkpoints describe the recovery worker. They do not add competing lifecycle phases. A process crash cannot commit its own death.

```mermaid
stateDiagram-v2
    [*] --> Verify : reopen existing session
    Verify --> Unavailable : invalid history or busy owner
    Unavailable --> Verify : repair or retry
    Verify --> Ended : sealed session
    Verify --> Reconcile : acquire new owner epoch
    Reconcile --> Reconcile : resolve outstanding attempt
    Reconcile --> Held : outcome uncertain
    Held --> Reconcile : evidence or explicit disposition
    Reconcile --> Restore : no unresolved attempts
    Restore --> Suspended : previously active or suspended
    Restore --> Blocked : incomplete entry
    Restore --> Closing : quit already committed
```

- Verify the last durable cut, room and project references and receipt chain. A missing binding, a foreign project or a live competing owner blocks entry. Keep the last known draft accessible only through verified readback.
- Acquire ownership by a conditional registry rewrite after the former owner has been fenced. Advance the owner epoch and revoke inherited presentation leases. Two recovering terminals cannot both win. Elapsed wall time alone does not establish ownership.
- At the latest live head, reconcile each issued attempt against its receipt and host evidence. An unclaimed intent can be reconsidered under current policy. A claim without a proven outcome is held for reconciliation. A new attempt after failure requires an explicit retry. Preserve the target’s idempotency key when reconciling an earlier dispatch. Historical cuts confer no release rights.
- Restore a previously active session silently to Suspended. Require Enter to activate it. Interrupted opening becomes Blocked. Interrupted closing continues cleanup. Never reopen a sealed session.
- Replay performs zero network calls, tool runs, microphone starts or playback. Live reconciliation is a separate authorized operation. If the graph cannot commit during emergency teardown, the host still stops devices and releases terminal resources. Recovery must show the unresolved state.

### Lifecycle inputs, effects and rewind

Apply the [external effects contract](external-effects.md) at entry, including the first Enter. Record these values along with the shared envelope.

| External source | Outbound request after commit | Observation to retain |
| --- | --- | --- |
| Enter, resume, retry or confirmation with actor, terminal, entry generation and modal ID | Bind the named project, room and registry entry against expected roots | Actual bindings, verified roots, receipts and errors. Distinguish competing ownership from missing history |
| Startup, disconnect or capability change with host ID and producer epoch | Probe the requested terminal and device capabilities under the named attempt | Geometry in cells, supported modes, availability and error |
| Return, cancel, quit or recovery with affected generation | Withdraw presentation, cancel named attempts and release handles by resource and generation | Per-attempt stop or release acknowledgment, last sequence and unknown outcomes. Process death may leave no observation |

Rewind restores the phase, actor grants, revocations, logical time and pending intents at the cut. Inspect historical Active without activating it. Reproduce with the recorded binding answers. A child inherits the old graph permissions. The live registry still fences competing owners and tracks already released work. Reconcile before accessing those resources. Test a rewind across a permission change and a lost acknowledgment.

## 6. Where the implementation changes

The [workspace controls](README.md) and [launch-flow tests](../../../test/launch-flow.test.mjs) describe the behavior to preserve. The following evidence is from local main at `631c6a7`. This document proposes new graph rules. It does not claim they already ship.

| Current path | Proposed replacement |
| --- | --- |
| [Terminal boot](../../../src/desk-terminal.ts#L63-L95) opens adapters before Enter. [Agent setup](../../../src/node-agents.ts) can perform discovery and identity synchronization. | Keep inert shell preparation outside the session. Defer stateful initialization, network discovery, project writes and device starts until an Opening or Active receipt explicitly permits them. |
| [Application shell](../../../src/desk-application.ts#L116-L180) retains Cosmos in memory and [forwards events behind the title](../../../src/desk-application.ts#L378-L408). | Replace saved-model authority with a retained session reference. Route only permitted background events by scope. Title input cannot leak into the workspace. |
| [Quit and return](../../../src/desk-application.ts#L246-L268) dispatch directly from host actions. | Require committed confirmation, lifecycle transition and effect revocation. A pre-entry quit with no session stays a shell operation. |
| [Cosmos audio](../../../src/desk-app.ts#L1028-L1058) uses a local suspension flag. [Room time](../../../src/desk-app.ts#L923-L959) advances from UI updates. | Gate device calls on presentation leases. Move clock admission out of frame rendering. |
| [Room design](../../../audit/warp-chat.md) identifies the promoted kernel and the separate TypeScript controller. | Bind the real room by verified cut. Reject host-selected winners on migrated routes. |

## 7. Acceptance for the first local train

Use the real terminal application reducer, a real WARP session store and counting adapters. Compare the ordered receipts, readbacks and attempted effects separately. The following are proposed tests.

| Trace | Required observation |
| --- | --- |
| Enter twice during slow binding, then fail and retry | One session, no early provider or player, new binding attempt and exactly one active lease. |
| Open return confirmation, paste, dismiss | No draft mutation, no lease revocation and unchanged focus after dismissal. |
| Return during a pending bid, then receive a reply | One allowed turn settles silently. No unsolicited continuation. Enter restores that answer once. |
| Return during capture, then send late transcript and audio callbacks | No draft insertion, idle send or revived playback. Matching cleanup observations settle once. |
| Reorder resume, stale quit confirmation and old owner callbacks | New lease survives. No stale action closes the session or changes the current speaker. |
| Crash before claim, after claim and after room commit | No duplicate effect. Recover committed results by ID. Hold uncertain attempts for a decision. |
| Race two recovery owners, then replay with no frames | One owner wins. Replay matches the verified cut and invokes zero external adapters. |
| Quit while suspended, then restart | No hidden work resumes. Closed remains sealed. An unresolved effect is visible as unresolved. |

**Recommended first slice.** Implement Enter, confirmed return, resume and quit against a durable session registry with inert adapters. Prove duplicate admission, stale callback rejection and cold restoration before migrating any live effect. Then attach admitted time, workspace routing and the room kernel in the [migration plan](../../../audit/warp-plan.md#proposed-missing-tasks). Keep the prototype checkout separate until each path passes its own cutover tests.
