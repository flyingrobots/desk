# Conversation history and Kitten context

**Design proposal · [Group chat migration](../../../audit/warp-chat.md) · #26, #107, #114 and #22**

The WARP room owns the conversation. Each published message is an immutable node. History shows what the room published. Context records what one Kitten could see and what Desk selected for one bid or reply.

The promoted [message payload](../../../rust/chat-kernel/src/cbor_atoms.rs#L181-L207) already carries text, sequence, author, time, epoch, mentions and origin. The transcript tracks its head and tail. The [context builder](../../../rust/chat-kernel/src/room_view.rs#L649-L675) takes the latest 15 messages by default and pins an older direct mention when needed. Live Desk still uses [JSONL](../../../src/node-chat.ts) and [host prompt assembly](../../../src/node-agents.ts). The steps below describe the proposed cutover.

```mermaid
flowchart TD
    A["Accepted typed or spoken turn"] --> R["WARP room transcript"]
    B["Committed Kitten reply"] --> R
    R --> C["Room revision and recipient access"]
    C --> D["Chat drawer and search"]
    C --> I["Kitten inbox and lookback"]
    I --> O["Recorded context for one invocation"]
    O --> G["Authorized generation"]
    G --> B
```

## 1. Publish once in the room (#26)

Bind [typed and voice submission](prompt-submission.md) to the same human turn ID. Commit the message, author, sequence, previous and next links, transcript endpoints and recipient deliveries together. Resolve retries by submission ID. If everyone passes, keep the human message and record each pass as an invocation outcome. A failed commit releases no bids.

Link each reply to its triggering turn and generating invocation. Preserve the source message and target for a handoff or interjection. Store separate references for displayed and spoken content. Link playback observations to the reply so the drawer can distinguish interrupted speech from a retracted message. Drafts, partial transcripts and speculative output stay outside published history.

## 2. Recover and switch live readers (#107 and #114)

1. Verify durable room recovery first. Pause legacy writes, bind the source to a project and room, and freeze the log at a byte offset. Record the source identity, prefix digest and import progress in WARP.
2. Import in source order. Deduplicate by source identity and offset across restarts. Preserve dispositions, mark missing causal links unknown and quarantine malformed records with their offsets. Refuse a changed prefix or mismatched project.
3. Compare message order, drawer pages, search hits and prompt selections against fixtures. Account explicitly for differences between the legacy character budget and the kernel message window. Block activation on unexplained differences.
4. Switch publication, bids, replies, history tools and the drawer together. Disable JSONL writes and fallback reads. On recovery failure, surface the error and hold dispatch until the room recovers. Rebuild disposable indexes from the graph.

## 3. Read one room revision (#114)

Bind each read to the project, room, recipient and committed revision. Enforce access before traversal, including pinned mentions and causal parents. Order by sequence with message ID as the tie-breaker. Bound traversal depth, bytes and result count. Filter search hits before computing counts or snippets.

The [UI graph](ui-state-machine.md) owns the drawer query, selected message and page cursor. Keep pages on the same revision while new messages arrive. Refresh explicitly to advance. Reject foreign cursors and invalidate stale pages when access changes. Parley receipts remain a separate projection under #25.

## 4. Give each Kitten a lookback policy (#22)

[#21](https://github.com/flyingrobots/desk/issues/21) is the recorded prerequisite. Integrate with the authorized room reads in [#114](https://github.com/flyingrobots/desk/issues/114) before enabling live lookback.

Track delivery edges, a read cursor and a versioned lookback policy per participant. Start with the kernel default. Select recent visible messages, deduplicate any visible pinned origin and apply a hard byte budget. Reserve space for the triggering message first. If it cannot fit, record the failure and hold the invocation. Advance the cursor only when the observation commits.

Record the revision, actor and policy versions, selected IDs in prompt order, pin, omissions and reasons, retrievable prompt reference and digest. Keep restricted evidence out of recipient-visible results. Bind the observation to the invocation before provider dispatch. Record delivery separately so replay can distinguish an assembled prompt from a sent one.

For example, at message 40 the default window covers messages 26–40 when all are visible and fit. A direct mention at message 12 can appear once ahead of that window. A Kitten without access to 12 receives no hint about it. Message 41 cannot change either recorded observation.

The [accepted Kitten turn design](kitten-turns.md) extends the per-Kitten policy with explicit ejection, recall handles and private work during a floor round. A context directive changes the next eligible reading. It cannot edit a sealed observation.

For [private messages](kitten-turns.md#kitten-inspector-and-private-messages), bind each reading and derived memory to the conversation audience as well as the Kitten. A public mention is still public. Exclude private turns from the room's history, prompt assembly and inspector even when the same Kitten participates in both.

## What crosses the history boundary?

Apply the [external effects contract](external-effects.md). A room append and a query over a retained cut are internal operations. A real import, disclosure or provider delivery crosses a boundary.

| Source | Outbound request | Captured answer and replay |
| --- | --- | --- |
| Import selection and explicit project binding | Read the named frozen prefix with its offset and byte limit | Retain authorized bytes or immutable reference, digest, offsets, parse outcomes and omissions. Never reopen a mutable log on rewind |
| Drawer input, search text or Kitten request | Resolve a bounded page from room, cut, actor, policy, cursor, filters and limits | Retain ordered IDs, omissions and cursor. Rebuild against the historical grant and revisions. Apply present viewer access before disclosing content |
| Bid or reply authorization | Deliver the sealed prompt to the selected provider with recipient, tool catalog, profile and request ID | Bind acknowledgment, delivery uncertainty or denial to the exact bytes and attempt. [Streaming](warp-runtime.md#agent-invocation-and-streaming) owns later outcomes |

Rewind restores inbox cursors, lookback policy, message visibility and permission consumption. A child at an earlier tick sees no future messages or revocations from its parent. Recompute context if any input changes. A prior disclosure remains in the external release history even when the selected transcript predates it.

## Cutover checks

| Exercise | Required result |
| --- | --- |
| Restart midway through import, then restart with JSONL absent | Stable message IDs, no duplicates and identical drawer, search and context results at the same revision |
| Race voice retry with an all-pass turn | One human message survives restart and no synthetic reply appears |
| Change one Kitten’s policy while another is bidding | Only future observations for the changed Kitten use the new revision |
| Revoke access during pagination or before dispatch | No stale page, hidden snippet or unauthorized prompt leaves Desk |
| Replay an interrupted reply offline | Recover published text, observed playback and prompt evidence with zero provider or audio calls |
