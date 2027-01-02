# One WARP turn for typing and voice

**Design proposal · 2026-12-31 · Local design branch at `ba582b4` · [Migration plan, rows 5, 8 and 10](../../../audit/warp-plan.md#proposed-missing-tasks)**

Use the existing WARP room for both input methods. **The session decides when the human has a message ready. The room decides whether to accept it and who speaks next.** A person can interrupt playback before they finish speaking. An interruption alone never creates a chat message.

## Where the kernel starts

The promoted room kernel defines [HumanPost](../../../rust/chat-kernel/src/evidence.rs#L63-L71) with a human author and text. [Admission](../../../rust/chat-kernel/src/admission.rs#L1117-L1147) checks the actor and carries a submission ID. The [room entries](../../../rust/chat-kernel/src/admission.rs#L1743-L1804) bind that ID to message identity, sequence, epoch and mentions. Reuse this path. The durable retry guarantees below are proposed requirements for the live binding.

The [draft rules](../../../experiments/echo-draft/src/draft/rules.rs) admit edits and submissions against the same observed basis. The draft head links to the content atom so the state root commits to the text. `cmd/desk/prompt.submit/v1` writes the prompt and resulting draft in one tick. Clearing requires an exact match to the draft or an explicit address prefix and prompt that reconstruct it at an address boundary. For example, “both of you—please check” keeps the dash in the prompt. The rule rejects a split inside “yourselves”. The host still identifies the addressee. A queued send cannot supply a prefix or clear the active draft. The [draft adapter](../../../src/echo-draft-engine.ts) checks the resulting basis and commit ID against the tick before returning the submission receipt.

Typing, pasting and paused dictation project the proposed edit only after the draft engine confirms it. Receipt loss keeps the previous text, basis and observed cursor together. When an edit rotates to another Echo session, the old session remains available for inspection until confirmation or disposal. Inspection requires an Echo-backed basis. The [composer migration](https://github.com/flyingrobots/desk/issues/183) still owns moving the active selection into WARP.

If submission stops the draft pilot, [the pilot](../../../experiments/echo-draft/src/lib.rs) retains the pre-commit reading so a failed receipt cannot erase the last confirmed source. It opens a separate inspection worldline with immutable nodes for that source basis and text. The [TypeScript adapter](../../../src/draft-inspection.ts) sends an observed key and position. It cannot supply a new source text, a destination or a patch.

The [observed WARP rule](../../../experiments/echo-draft/src/inspection/rule.rs) `cmd/desk/draft.inspect/v1` checks the local actor, source basis, previous inspection commit and UTF-16 position. The first motion starts at the editor’s observed offset. When an insertion combines characters across that offset, Left and Right reach the corresponding edge of the grapheme. Later motions require the exact position in the inspection head. Only that head can change. The [inspection runtime](../../../experiments/echo-draft/src/inspection.rs) verifies the receipt, patch, source and resulting head before returning a position. Refusals discard the candidate.

Inspection has no external effect port and cannot reopen the stopped editor or submit a message. An offline replay can repeat the same input trace from the same frozen source. The view lasts only for this session.

The [live room](../../../src/desk-app.ts) waits for a verified human post before an agent can prepare or answer. [The recorder](../../../src/node-agents.ts) commits the normalized text, mentions, target and submission ID as a `human:local` activity in the Echo project. Several messages can share a conversational turn. Each submission has a distinct ID. If the acknowledgement is lost, the recorder checks the published post by that ID and verifies its contents before returning the turn. The `desk.human-post.v1` rule binds preparation and the floor decision to the latest verified submission and commit in that session and turn. Desk checks this reference again before calling a provider. Legacy history remains readable without granting permission to speak.

Stop revokes both the latest verified post and any pending continuation in the same burst. If Echo cannot confirm the cancellation, Desk stops the provider immediately and blocks new releases in that room. On the next submission the recorder looks for the exact Stop in verified history. It records a missing Stop before accepting the new post. If storage is still unavailable, the draft stays available for retry. This emergency interlock lives in the running room. A process exit before publication can lose the pending evidence. A new session cannot use the old session’s posts to authorize work.

A diagnostic log failure cannot undo the post. When a recovered post needs a context copy, Desk checks its submission ID and project/log identity before appending. Concurrent copies to one log are serialized within a process. This check does not coordinate separate Desk processes.

To exercise this boundary with the local Echo build, run `npm run build:ui` followed by `node --test --test-timeout=30000 test/floor-modes.test.mjs test/room-ledger.test.mjs`. The [live room tests](../../../test/floor-modes.test.mjs) check commit order against controlled providers and reopen the project in a fresh process without `chat.jsonl`. On “Could not save or verify message”, press Enter on the unchanged restored draft to retry the same submission. Editing starts a distinct submission. A late refusal leaves newer drafts and project comments alone. Ctrl+X stops pending admission even during dictation. A workspace without agent profiles keeps the editor preview out of shared chat history. The proof covers the human post only. Full transcript recovery, room scheduling and continuous voice admission remain separate work.

## Submission boundary

The [Chat milestone](chat-first.md) specifies that Chat starts with explicit send. Enter submits and Shift+Enter inserts a newline. A pause leaves the draft intact. Apply the typing timer below only when the graph records that the user enabled auto-send.

**Confirmed defaults in prototype `3541163`.** Send typed chat after **2 seconds** without an edit. Send voice after **500 ms** of silence and a final transcript. **Enter** sends immediately. Each edit restarts the typing timer. Voice never waits for the typing timer.

```mermaid
flowchart TD
    T["Enter or typed idle"] --> D["Accepted draft revision"]
    M["Mic attempt"] --> P["Partial transcript"]
    P -->|preview only| UI["Composer overlay"]
    M --> E["Endpoint and final transcript"]
    E -->|review| D
    E -->|auto| V["Sealed utterance"]
    D -->|send| S["Session submission intent"]
    V --> S
    S -->|one stable ID| H["Room HumanPost"]
    H -->|refused| R["Retain for review"]
    H -->|committed| A["Transcript entry and floor epoch"]
    A --> B["Eligible room work"]
    A --> C["Acknowledge matching input"]
```

A draft edit creates a basis before any send trigger. The diagram's top-left arrow means **select that revision**. A voice transcript accepted for review becomes an ordinary editable draft. It requires explicit send. Live voice may instead submit one sealed utterance when no draft is in progress.

| Graph owner | Records and responsibilities |
| --- | --- |
| [Workspace UI](ui-state-machine.md) | Composer instance, draft basis, selection, review mode, preview and pending submission reference. Render partial words separately from accepted text. |
| [Session](session-lifecycle.md) | Capture grant, attempt and utterance IDs, endpoint policy, clock observations, playback fence, submission intent and delivery status. |
| [Room](../../../audit/warp-chat.md) | Registered participant, accepted message, turn lineage, mentions, floor epoch, bids, leases and interruption dispositions. |

1. **Freeze one source.** Enter consumes the selected draft revision. When auto-send is enabled, the typing deadline competes for that same revision. The first valid rewrite creates a submission ID and immutable content reference. A later event for that revision returns the existing disposition. Equal words deliberately sent on a later revision form a new turn.
2. **Bind the request.** Persist session, room, actor, source kind, draft revision or utterance ID, accepted text reference, digest, policy version and submission ID. The adapter maps this intent into the room envelope. Voice and typed messages use identical mention and floor rules. Dictated slash commands require explicit review before tool routing.
3. **Commit once.** The room checks the submission ID and bound content before applying a new post. An identical retry returns the existing receipt. A changed payload under the same ID is a conflict. A durable accepted turn survives even if all agents pass.
4. **Acknowledge by receipt.** Close the editing layer on send but keep its content recoverable. Clear only the matching source after verified room acceptance. Preserve newer edits. On refusal restore the rejected text for review. On timeout query the room by submission ID before retrying. Never allocate a second ID merely because an acknowledgment was lost.

**Proposed private route.** [Kitten DMs](kitten-turns.md#kitten-inspector-and-private-messages) bind a separate conversation and recipient at draft creation. Keep this route text-only with explicit send. Switching destinations cancels idle submission. A late voice result, timer or retry cannot move a message to another audience. Confirming a shared excerpt creates a separate public submission.

## Voice has its own lifecycle

Keep **Ctrl+D** as explicit one-shot dictation. Offer continuous conversation separately, off by default, with a visible mic indicator and a persistent stop control. Only a user action in an active session can open capture. Device readiness, speech detection, partials, endpoints and final words are observations. The host recognizer cannot post directly.

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> Starting : explicit mic action
    Starting --> Listening : device ready
    Starting --> Off : denied or failed
    Listening --> Speaking : near speech
    Speaking --> Gap : silence begins
    Gap --> Speaking : voice returns
    Gap --> Finalizing : endpoint accepted
    Speaking --> Finalizing : finish manually
    Finalizing --> Review : manual or uncertain
    Finalizing --> Pending : auto and eligible
    Review --> Pending : explicit send
    Review --> Off : discard
    Pending --> Review : refused
    Pending --> Off : one shot accepted
    Pending --> Listening : live mode accepted
```

The diagram shows the successful paths and common exits. Pending tracks the submission, independently of whether the device remains open. In one-shot mode release the device at capture completion. In live mode start a fresh utterance ID for the next utterance. A prior post awaiting a receipt must not make the mic deaf. Keep at most one additional utterance in review while that post is unresolved. Do not reorder or silently drop speech.

- **Endpoint.** Start with 500 ms of detected silence after speech. Cancel the deadline if speech resumes before the boundary. Bind endpoint and final decoding to the same utterance and segment revision. Require both before auto-send, in either arrival order. Never add a second typing delay. A manual finish always selects review.
- **Partial words.** Replace the preview only with a newer sequence for the same attempt. No bidding, history, tools or speech synthesis from a preview. A revised or duplicated final cannot mutate an accepted post.
- **Mixed input.** If a draft exists, insert final dictation at the captured selection only when its basis still matches. Otherwise preserve the draft and offer the transcript separately. Never send a half-written draft because the mic went quiet.
- **Cancellation.** Escape cancels the current capture. Ctrl+X fences capture and active room work. Stopping live mode, device loss, suspension, quit or ownership change revokes capture and rejects late results. After cancellation or suspension require an explicit mic action to restart. Reconcile any already released post by ID.
- **Privacy.** Use bounded local audio buffers. Persist accepted text and required decision evidence under session policy. Keep raw audio and unaccepted hypotheses out of durable history by default. Render transient hypotheses from a scoped, expiring session projection. Replay reconstructs decisions without recreating discarded previews.

## Talking over an agent

Suppose an agent says “The meeting is Thursday” and you say “Wait, Friday.” Desk should pause the agent as soon as it detects near-end speech. It should not wait through the entire utterance and another half-second before yielding.

```mermaid
sequenceDiagram
    participant H as Human mic
    participant S as Session WARP
    participant R as Room WARP
    participant P as Player
    H->>S: Near speech begins
    S->>P: Request pause at current attempt
    P-->>S: Paused at observed position
    alt False start or acknowledgment
        S->>P: Resume if lease still valid
    else Human takes the floor
        S->>R: Request interruption of current work
        R-->>S: Prior work fenced
        S->>P: Stop old attempt
        H->>S: Endpoint and final words
        S->>R: HumanPost with submission ID
        R-->>S: Committed turn receipt
    end
```

**Listen and speak concurrently.** Input and output are independent state machines. A reversible pause belongs to presentation. A confirmed takeover belongs to floor arbitration. Give a human takeover priority over a simultaneous agent interjection. Keep a short acknowledgment out of the transcript only when the admitted policy classifies it as a backchannel. Treat ambiguous words as reviewable speech, particularly short corrections such as “No.”

**Fence before resuming.** Resume only the same still-valid playback attempt at a verified position. A stale pause acknowledgment cannot revive a cancelled speaker. If the player cannot resume precisely, leave it stopped and keep the reply visible. If a confirmed takeover yields no usable transcript, show that outcome and leave the floor idle. Never invent a message or silently restart the interrupted generation.

**Require echo control.** Gate hands-free speakerphone mode on a verified echo-reference path or isolated audio route. If the route changes or echo suppression becomes unreliable, stop automatic voice submission and expose manual dictation. Never treat the agent's own playback as a new human turn.

## Submission evidence across time

Use the [external effects contract](external-effects.md). The send decision always belongs to a rewrite. A wakeup or final transcript supplies evidence for that decision.

| Source | Values to admit | Consequence and returned evidence |
| --- | --- | --- |
| Typing, paste, Enter or review | Event ID, observed draft and selection, normalized edit or accepted content reference, mode and monotonic sample | Commit draft and deadline changes. A wake request names its generation and due time. Capture actual wake time or cancellation |
| Voice | Explicit start or finish, route, utterance and segment, speech boundaries, echo classification, endpoint, final text or failure | [Capture and decoding](warp-runtime.md#voice-input-and-transcription) require attempts. Keep preview content transient. A sealed transcript supplies the text basis |
| Pause or takeover | Onset evidence, policy, targeted speaker and playback attempt | Request pause, resume or stop with generation and offset. Record actual disposition, position and units, including unavailable position |
| Accepted send | Internal decision consuming one source and producing a submission ID | Room transfer returns message ID, epoch, receipt or refusal. Only a subsequent bid slot or award can cause a provider call |

Rewind before send restores the editable revision, timer and permissions at that point. A recorded wake can trigger the same logical send offline. No provider, device or live timer runs. Editing on a fork invalidates the old wake and any dependent transcript insertion or provider response. On live activation require a new edit or explicit send before releasing an inherited draft.

## First live check

[PR #176](https://github.com/flyingrobots/desk/pull/176) closed [#113](https://github.com/flyingrobots/desk/issues/113). The [all-pass and direct tests](../../../test/floor-modes.test.mjs#L1663) exercise the real [recorder](../../../src/node-agents.ts#L795-L840) and [submission path](../../../src/desk-app.ts#L842-L904) with a disposable Echo project and controlled agents. Rerun the [prepared reply checks](../../../test/room-ledger.test.mjs#L213) alongside them. Use the following checks when changing the room contract.

| Exercise | Evidence to keep |
| --- | --- |
| Hold the human post commit, then let every agent pass | Count zero provider calls before verified acceptance. Read one Echo message with the submitted text, submission ID, turn ID and tick. |
| Reopen the all-pass project in a fresh process without `chat.jsonl` | Recover exactly one copy of that human post from Echo with zero live effects. |
| Address one agent directly | Verify the matching human receipt precedes the first invocation, even when no bidding takes place. |
| Admit one prepared answer | The answer refers to the original turn. One human message and one public answer appear. No second request goes to the winner. |
| Refuse a second post or fail its verification | Keep the refusal visible. Count zero provider starts. The first post’s receipt cannot authorize the second. |
| Lose the acknowledgement of an accepted post | Read the post by submission ID before retrying. Repeating that submission must leave exactly one human post. A conversational turn ID alone cannot establish acceptance. |
| Stop while admission is pending | A late receipt can establish that the post exists. It cannot revive a cancelled attempt or change the next turn. Keep the next draft intact. |

For #113, include the all-pass tick and the reopened post in the pull request and run `npm test`. [#114](https://github.com/flyingrobots/desk/issues/114) restores the full transcript, including replies and passes, and checks search after restart.

[#179](https://github.com/flyingrobots/desk/issues/179) joins the draft revision receipt from #108 to the room post after #178 binds the room. Deliver the same submission twice across a lost acknowledgement and verify the same receipt. Reject a changed payload under that ID. Clear only the matching draft revision and preserve newer edits.

## Acceptance and rollout

| Admitted trace | Expected result |
| --- | --- |
| Enter races idle send, then Enter repeats | One human post and one room transition. |
| Speech pauses for 490 ms, continues, then ends | One utterance. The first deadline is stale. |
| Endpoint precedes final, then reverse the order | One identical post in either run, without a second delay. |
| A user types over a partial transcript | No overwritten or automatically submitted draft. |
| Playback alone reaches the mic | No human post, takeover or feedback loop. |
| Human correction races an agent interjection | Human wins. Stale speech progress cannot restore the old lease. |
| Pause request fails or a device disappears | UI reports the observed state. No false claim of successful pause. |
| Suspend during decoding, then resume | No late insertion, automatic mic reopen or queued speech. |
| Lose the receipt after a room commit, then recover | Resolve the same message ID with zero duplicate provider dispatches. |
| Replay with adapters disabled | Same accepted text, floor decisions and dispositions. Zero audio or network calls. |

**Build order.** Bind the submitted draft to the real room first, then route one-shot dictation through that same boundary. Exercise interruption with synthetic capture and a counting player before enabling continuous listening. Measure onset-to-pause, endpoint-to-commit and commit-to-first-audio separately. Validate echo rejection on actual devices before enabling hands-free auto-send.
