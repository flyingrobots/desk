# How Kittens can work between speaking turns

**Accepted design · 2026-12-31 · Open-floor preparation implemented 2027-01-01**

### Live prototype

For ordinary unaddressed conversation, Desk commits a preparation intent to the Echo project ledger before starting concurrent model calls. Each seat gets one attempt for that session, turn and room epoch. A model returns a JSON score and a complete short reply, or score zero to pass. The first qualifying answer closes the round. Pending attempts are cancelled. The 30-second bound closes a stalled round without granting a timeout speaker. A ready follow-up can wait for current playback to finish. New human input supersedes it.

The award stores the winning public text, elapsed room milliseconds, ballot outcomes and epoch. Admission checks the open preparation, roster, penalties, score and winner on append and replay. Only live readback feeds the chat log and presentation. The displayed preparation time excludes storage and synthesis. To request tool work, address the intended agent directly with `@id`. Direct requests retain the streaming tool-capable path.

Each attempt uses a fresh CLI invocation or HTTP request. The [bid adapter](../../../src/node-agents.ts#L649-L721) reads the shared project JSONL log without checking a recipient’s grants. The [history selector](../../../src/node-chat.ts#L165-L190) can include the newest entry even when it exceeds the character target. The [reply builder](../../../src/node-chat.ts#L242-L253) adds the current request separately. Preparation prompts prohibit tool use. CLI sandbox enforcement remains provider-specific.

### Target behavior

Check each recipient’s grants before selecting history. Bound the entire prompt, including the current request. A worker or loaded model may stay warm. Keep conversational memory in WARP and never resume a provider conversation to recover context. Independent Echo child worldlines, durable private context and recovery of interrupted publication remain planned.

Backstage belongs inside Chat. Every eligible Kitten gets a private turn on each new conversational input. A Kitten can manage context, request authorized work and end its turn with a bid or pass. Only the current floor holder can publish a reply. A pass gives up speech for that round and preserves admitted work.

Combine preparation and bidding in one call. Let pending work finish while another Kitten speaks. A second inference for every listener would add latency and cost. Keep extra listener calls off by default and evaluate them only when new evidence arrives.

Track delivery in the [braid tasks](../../../audit/warp-tasks.md#braid-01) and [Backstage tasks](../../../audit/warp-tasks.md#ui-11). The [Kitten Inspector and private messages](#kitten-inspector-and-private-messages) are a follow-on proposal. Validate the example wire fields and performance assumptions in integration tests.

## The conversation as a braid

**Give each Kitten its own causal history and a replaceable worker.** The public transcript is one reading of the conversation. The braid also captures what each participant had learned, which evidence crossed into the room and what work was still pending when someone spoke.

- **Room worldline.** Own published messages, turn boundaries, eligibility, bid deadlines, floor decisions, interruptions and public ordering. Every message that leaves a Kitten is a proposal until the room admits it.
- **One private strand per Kitten on a conversation branch.** Give each a verified, disclosure-safe fork basis and a fresh writer head. Append inbox deliveries, context edits, requests, results, bids and passes. A strand can advance several times while the room is unchanged. Never copy a room's restricted history wholesale into a child prompt.
- **Braid.** Record which strands participate and the membership position at a cut. Keep a consistent sealed membership posture. Keep routine awards on the room worldline. Finalizing the braid for each sentence would close it to later joins. Use a successor for a new membership epoch when needed. Preserve each Kitten’s history when another wins.
- **Worker.** Supervise one child process per active Kitten, with one bounded inbox and at most one inference in flight. The existing [CLI adapter](../../../src/node-agents.ts) launches a process per attempt. The new worker can stay warm and start fresh model calls. Never depend on a provider's hidden session for memory. A crash replaces the process and fences the old generation. Reload its cursor, pending obligations and receipts. Reconcile an uncertain tool attempt before retrying.

Echo’s [strand contract](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/strand.rs#L1-L25) gives a strand a child worldline and ordinary writer heads. The [scheduler](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/coordinator.rs#L5690-L5717) admits runnable work in canonical order. Model calls and tool I/O run outside that step under committed intents. A child may wake independently and submit results. It cannot mint ticks. Idle participants need no inference and cannot hold up a ready head. [Braid events](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/braid.rs#L99-L128) cover membership and settlement. Desk supplies the conversation rules.

### A correction in flight

Illustrative trace. The numbers are local to each history. Codex saw the offer to take audio. Agy retained a handle to the later acceptance.

```mermaid
sequenceDiagram
    participant C as Codex strand
    participant R as Room
    participant A as Agy strand
    Note over R: R40 Who took audio
    R->>C: Deliver R40
    R->>A: Deliver R40
    par Independent work
        C->>R: C7 Bid with prepared answer about the offer
    and
        A->>A: A18 Fetch by key
        A->>R: A19 Pass and keep reading
    end
    Note over R: R41 Award Codex and commit C7 together
    Note over R: R42 Publish C7 unchanged
    A->>A: A20 Find acceptance
    A->>R: Offer evidence citing A20 and R40
    Note over R: R43 Check evidence for a separately authorized turn
```

*Figure 1. Codex wins with “I can see the offer.” Agy finds the acceptance after the award. That evidence can inform a later turn. It cannot change C7 or start another round.*

The forwarded result carries its exact source receipt, the public observation it used and the declared dependencies. Verify both origin and meaning, as Desk's [existing award guard](../../../rust/chat-kernel/src/trusted_causal/parent_guard.rs) does for the room and director. Use bounded reads to distinguish three outcomes.

| While Agy looks up the acceptance | Room decision |
| --- | --- |
| Codex begins speaking and the assignment is unchanged | Keep the fact for a separately authorized turn. Publish the prepared answer unchanged. |
| The human reassigns audio | Fence the old epoch. Keep the old evidence in its original history. Require a fresh observation before proposing who owns audio now. |
| The round closes during retrieval | Refuse an expired bid. A valid result can still benefit a future turn under a separate admission. Never reopen the old award. |

Crossings use distinct IDs and deduplicate retries. Record the sending rewrite, receipt, scoped payload, receiving decision and any later delivery. A valid historical citation grants no current authority. Admit a speaker sentence against its live lease. Authorize a tool or disclosure against its own grant. Independent private edits can commute. Two edits to the same project revision require arbitration by the project graph.

### Rewind the braid

Bookmark a **consistent cut** containing the room receipt, each member's exact frontier, membership cursor and outstanding deliveries. Every included receipt needs its causal parents. At R42 the room has heard Codex. Agy might still be at A19, or already at A20 with the result in transit. Those look identical in chat. Only a recorded cut distinguishes them. Never pair an old room with today's private heads.

In History, draw the room between participant lanes. Connect a bid to its award, a fetch to its result and a correction to the first authorized turn that could use it. Selecting an utterance highlights the exact observation used, including permitted omissions. A later discovery stays dimmed until its actual delivery. A fork at the earlier cut keeps the outstanding request, discards future knowledge and gets fresh execution identities. No worker starts during inspection.

**First proof.** In a local headless fixture, run one room with two strands and an explicit delayed read. Hold Agy, commit Codex’s prepared answer with the award, then publish it. Restart Agy and submit the result twice. Expect one admission, unchanged answer bytes and no new speech or round. Advance unrelated room activity, then repeat with a contradictory reassignment. Replay cold with zero workers. Fork before delivery and show that the child cannot cite a future result. Measure this before paying the cost of persistent subprocesses for every seat. Echo's [local strand helper](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/trusted_runtime_host/retained_strands.rs#L147-L160) uses an advisory profile. Production still needs authenticated admission, recovery and disclosure tests.

## Backstage inside Chat

**Interaction.** Open the existing [Chat drawer](../../../src/ui/chat-drawer.ts) with **Ctrl+L**. Keep a one-line summary visible while Backstage is collapsed, for example `Codex speaking · Agy passed, fetching a message`. Click **Backstage** or press **b** in the Chat list to open the side drawer. On a narrow terminal expand it below the selected message. Preserve the draft, the conversation and the speaker’s captions.

Illustrative wide terminal at the moment the speaker has the floor and the listener is looking up an earlier decision.

```text
 Chat                                 │ Backstage                      LIVE
                                      │
 You    Who took audio?               │ Codex   Speaking        sentence 1
 Codex  I can see the offer.          │ Agy     Looking up      agreement
                                      │ Local   Passed          no work
                                      │
                                      │ Floor   Codex won the bid
                                      │ Voice   1 playing   2 waiting
                                      │
 ▾ Chat    b Backstage    i Write     │ Enter Evidence       Esc Close
```

*Figure 2. The room can be waiting for a model, a tool or a player. Show the last confirmed stage even when there is no reply yet.*

- **Follow live.** Give each Kitten one stable row. Show bid pending, pass, reading, running a named tool, waiting for approval, hand raised, holding the floor or playing speech only when a receipt supports it. A pass and a pending read can coexist. Show “waiting for provider” until the first admitted output. Distinguish text ready, synthesis and playback. Never infer work from an animated face.
- **Pin a line.** Select a published line with **j/k** or the mouse. Open Backstage on that line to pin the exact observations and floor decision. Explain the result in one sentence, then offer the score breakdown. Show new activity as a count. **End** inside Backstage resumes live following. Pinning does not pause the room or change the execution cursor.
- **Follow the cause.** Select a Kitten and press **Enter** inside Backstage. Trace a bid to the messages it received, a memory handle to the fetched passage and a handoff to the sentence that used it. Show a source only when permitted. Never imply knowledge of an agent’s inner reasoning. Keep the full [Records panel](README.md#panels-and-records) a separate destination.
- **Explain a delay.** Show time to first provider output, synthesis and playback start from admitted clock samples for the same attempt. Show queue depth and provider-reported token usage when available. Label missing measurements unknown. Keep estimates separate. A pinned message keeps its original readings as the live totals change.
- **Change history deliberately.** A labeled rewind action opens the [floor inspector](warp-runtime.md#floor-inspector-and-rewind) at the selected award. Forking and sending are separate choices. Looking at a line must never rerun a model, tool or audio clip.

The [UI graph](ui-state-machine.md) owns visibility, focus return, follow mode, selection and the inspected cut. Project the same evidence in wide and narrow layouts. A resize changes placement only. Capture **b** only in the Chat list. **Esc** returns from detail to Backstage, then to the original line and scroll position. Keep **Ctrl+X** available. Reject a late page after moving the selection. Filter restricted rows before computing summaries and counts.

Start with a pass that still has a pending fetch. If the panel says “idle” while the fetch is open, or slides away from an old line when a live reply arrives, it has failed its two most important jobs.

## Kitten Inspector and private messages

**Design extension · Proposed controls and defaults.** Select a Kitten by name in Chat or press **Enter** on its Backstage row. Keep the room visible. The inspector follows that Kitten across activity, context, floor decisions and performance. When pinned to a message it shows what was available at that moment. Return with **Esc** to the same message, draft and scroll position.

*Illustrative inspector while Codex speaks. The source label and statistics are visible to this viewer.*

```text
 Room · Codex speaking            │ Agy                     LIVE
                                  │ Passed · Looking up m17
 Codex   I saw the offer.         │
                                  │ Context   12 held · 4 ejected
                                  │ Floor     Passed this round
                                  │ Activity  Reading agreement
                                  │ Timing    Fetch pending
                                  │
                                  │ [Ask about this line]
                                  │ [Message privately]
```

**Ask about this line** lets you quietly ask Agy “Does that match the agreement?” while Codex keeps talking. Preview the exact quote and check that both participants can see it. Agy can reference the chosen source without receiving a dump of the room. A plain **Message privately** starts without a quote. From a pinned past cut, return to live explicitly before sending. For a different history, fork first.

```mermaid
flowchart TD
    S["Select Agy in Backstage"] --> I["Kitten Inspector"]
    I -->|Message privately| D["Private draft for Agy"]
    I -->|Ask about this line| Q["Review one quoted line"]
    Q --> D
    D -->|Explicit send| T["Conversation with Agy"]
    T -->|Scoped request| P["Isolated model invocation"]
    P -->|Admit reply| A["Private reply"]
    A -->|Continue| D
    A -->|Share excerpt| V["Review exact text and room"]
    V -->|Cancel| A
    V -->|Confirm and check grants| R["New public post"]
    R --> F["Normal floor round"]
```

*Figure 3. A private exchange can continue for any number of turns. Sharing creates a new public post after a separate review.*

### Keep the audience visible

- Keep **Room** and **Private · Agy** one switch apart. Show the recipient next to the input and Send button even in a narrow terminal. An ordinary room `@agy` still addresses Agy publicly. Each conversation owns its draft, cursor, scroll anchor and local unread marker.
- Start text-only. Explicit **Enter** sends inside the private composer. Switching audiences invalidates any pending [idle send](prompt-submission.md) and never migrates text, dictation or a send event. A private reply stays silent. Offer the sender a local unread dot without publishing a preview, a typing indicator or a change in room counts.
- Show which provider will receive the DM before sending. Private describes the Desk audience. The authorized provider still processes the selected input. If a provider cannot isolate conversations or access is lost, leave the draft in place and explain why delivery is unavailable.
- **Share excerpt** opens an editable preview of one selected passage, the author and the destination room. Confirmation binds the exact approved text, source, audience, branch and revision. Recheck disclosure at release. Any change invalidates confirmation. Publish once as the human sharing an excerpt. Preserve the original messages in both histories. Keep the private source reference restricted.

### WARP boundaries

| Owner | Rewrite and evidence | Guard |
| --- | --- | --- |
| Workspace | Open the inspector at a live or pinned cut. Bind focus, recipient, draft revision, selected quote, send ID and return target. | Reject stale clicks, focus changes and late timers. Never fall back to the room. |
| Private conversation | Reuse the message rules with a separate conversation identity scoped to project, branch, human and Kitten. Append the human message once, then admit the reply against its parent. | Require both participant identities and current grants. No public bid, interruption, tool release, audio request or room handoff. |
| Kitten strand | Partition inbox, recall handles, summaries and prompt observations by audience. Deliver only authorized private history and the reviewed quote. | Exclude private sources and derived claims from public invocations, including the same Kitten’s next bid. Keep provider sessions and caches separate. |
| Invocation | Commit a private reply ticket before provider I/O. Capture authorized destination, input reference, attempt, ordered results and cancellation. | A private ticket can write only to that thread. Queue behind a busy Kitten without preempting the speaker. Never reuse a room lease. |
| Room | Consume a one-use share confirmation and append the reviewed post under the normal human submission rules. | Reject a changed destination, revoked source or duplicate release. Expose only the approved text and attribution. |

Apply the [effects and rewind contract](external-effects.md). Private history stays outside public Backstage, search, transcript, export, diagnostics and replay projections. Filter before counting. Restore the private cursor and historical grants only for authorized inspection. Forks inherit no later messages or live tickets. Restart reconciles a pending attempt before retry. Keep DM content out of the public room’s evidence even when both are open.

**Proof.** During a live reply, ask a second Kitten about one selected line. Include a unique private phrase. Switch back as a stale timer arrives, then restart. Confirm one private delivery, unchanged public floor and no occurrence in public prompts, speech, summaries, logs or a room-only replay. Share a different excerpt twice with one confirmation and expect one new public post. Cancel or revoke before release and expect zero. See the [inspector and DM cards](../../../audit/warp-tasks.md#dm-01).

## What Desk does today

In the terminal prototype the [floor](../../../src/group-chat.ts) fans out bids in parallel unless a direct mention selects a speaker. The [adapter](../../../src/node-agents.ts) merges the live window with saved messages for bidding. For a reply it reads the JSONL log again and removes the current human turn before supplying it separately. The [prompt builder](../../../src/node-chat.ts) asks for a bid against up to 15 entries. Reply history instead takes a recent suffix targeting 120,000 serialized characters, with a separate 120,000-byte prompt budget for argument transport. On a probe with 40 short entries the bidder saw 26–40 and the speaker saw 1–40. The reply header can still promise full history when the suffix is incomplete. The normal history items carry role, agent and text, losing their source IDs.

The speaker can spend up to two follow-up requests on `DESK_CHAT_SEARCH`. Each search scans the current file and launches the model again with the hits. Nothing tells the next invocation to keep a particular hit or omit a settled topic. Search and bid assembly exclude declined replies. Normal reply assembly can still include a recorded “Declined to speak.” as dialogue. Private work needs its own destination.

[Issue 21](https://github.com/flyingrobots/desk/issues/21) specifies typed JSONL, [22](https://github.com/flyingrobots/desk/issues/22) gives each Kitten a lookback and next-turn queries, and [23](https://github.com/flyingrobots/desk/issues/23) adds private deliveries. Build them over the [room and its observations](conversation-history.md). The [promoted WARP kernel](../../../rust/chat-kernel/src/evidence.rs) already records the selected IDs and rendered input for an invocation. Keep that evidence separate from the mutable selection for future calls.

## One room, separate readings

Suppose Agy offers to take audio, Codex accepts the split later, then the conversation moves to graphics. Agy can drop the lengthy audio discussion and retain a short reference to the acceptance. When asked “who took audio?”, Agy can fetch the exact exchange before bidding. If only the offer survives, the assignment is unknown.

Use three scopes in WARP.

| Scope | What survives | Who may change it |
| --- | --- | --- |
| Room | Immutable published messages, replies, supersession and causal links | Room admission under the active floor and epoch |
| Kitten on a branch | Private inbox, cursor, pinned sources, ejected ranges with short handles, pending reads, budget and revision | The participant through validated context requests |
| Invocation | Frozen room cut, observer and working-set revision, selected IDs in order, omission reasons, prompt digest and delivery receipt | Seal once before dispatch |

Desk issues a handle for a bounded, immutable selection of source occurrences. Retain a short authorized label, source revision and any material uncertainty. Resolve through the agent's scoped index. A handle grants no access. **Eject** excludes those bodies even when they still fall inside the recent window. Keep the current question, mandatory instructions and unresolved dependencies for active work. Refuse an ejection that would hide one of them. Ejection neither deletes the source nor retracts bytes already sent to a provider.

**Fetch** accepts a handle or a bounded query over visible messages, authors and causal links. Return exact evidence once on the next eligible invocation, with a cursor for a partial result. Pin explicitly for longer use. Deduplicate overlap with recent history and cap both handle summaries and payload bytes. Inspect grants again before delivery. Withhold inaccessible labels and counts. Unavailable evidence cannot establish absence. Store derived private claims separately under [RFC 0005](../../rfcs/0005-agent-execution-model.md) and check their sources before reuse.

## Timing and authority

1. **Commit the input.** A human post or an eligible published reply starts a round. Freeze one public basis. Assign a private slot to every eligible Kitten. Internal receipts, context edits and tool completions never start another room-wide round.
2. **Combine preparation and bidding.** Give every slot the new material, its own pending evidence and a small common deadline. Accept a bounded set of typed operations and one floor disposition. A Kitten missing critical evidence can spend the slot on retrieval and pass. A direct mention starts the addressed speaker immediately while listeners can work in parallel. If the addressed speaker needs a read, allow one bounded private continuation. Return uncertainty when it cannot resolve the question.
3. **Grant one speaker.** For an open round, commit the award and the prepared answer together. Publish the admitted text without another call to the winner. If everyone passes in Chat, return control to the human. Retrieval can supply evidence for a later turn but triggers no follow-up. For a direct request, commit the grant before starting the addressed invocation. A losing bid cannot publish, play speech or grant itself tool access. Separately authorized listeners may run bounded pure tools or send a scoped note. A write needs its own grant, conflict check and durable attempt. An `after_reply` action must name an actual publication. Cancel it if the publication never happens.
4. **Give listeners new information.** A committed correction, relevant result or explicit handoff can justify a second private call during speech. Start with this disabled by default. Coalesce updates and limit each listener to one such call per award. If the published reply would already start another bid, use that slot. Reserve inference capacity for the speaker. A request to interrupt must still win a transfer at a safe audio boundary.

With three eligible Kittens, an open Chat round starts at most three preparation calls before retries, one per seat. Each call can supply the complete answer. Count any separately authorized listener calls during speech against the room budget too. Two parallel calls can still compete for a single local model. Measure time to first audible sentence under load. Keep a visible per-room cost ceiling and record skipped or expired slots. A slow listener must never extend the bid deadline.

## Proposed wire examples

These illustrative JSONL records are the model payload. The adapter binds invocation, observer, epoch, sequence and observed revision. Admit each complete, validated frame once. Reject conflicting retries. Give incomplete streams an interrupted disposition.

A listening Kitten can use its whole turn to make the next reading useful.

```jsonl
{"type":"context","op":"eject","ids":["m12","m13"],"label":"Audio ownership discussion"}
{"type":"context","op":"fetch","handle":"p7","purpose":"Check who accepted the split"}
{"type":"pass"}
```

Here `p7` came from an earlier receipt. The new ejection returns a different handle. A ready listener could instead end with a bid. Each Kitten’s strand commits its private changes independently of the room’s bid outcome. Never use a context edit to change a sealed prompt in flight.

A speaker can request a tool, receive its admitted result in a continuation, then publish a sentence and prepare the next turn.

```jsonl
{"type":"tool","id":"t1","command":"execute","toolRef":"read_assignment","args":{"source":"m17"},"when":"before_reply"}
{"type":"reply","display":"Agy took **audio**.","spoken":"Agy took audio.","subtitles":"Agy took audio."}
{"type":"context","op":"pin","ids":["m17"],"turns":2}
```

One reply record seals one sentence. Use the spoken text for captions when subtitles are omitted. Desk supplies playback timing. Only publish after a disclosure check. Keep private material out of the speaking invocation unless cleared for the audience. A model's promise to keep a secret is insufficient. The [current speech queue](../../../src/agent-reply.ts) can start reading display text before a trailing spoken override arrives. Sentence records remove that ambiguity without waiting for the whole response. Never send unclassified bytes to the renderer, TTS or a tool. Negotiate legacy text mode explicitly.

## Evidence and first experiment

Expose a per-Kitten **What did I see?** view in the [floor inspector](warp-runtime.md#floor-inspector-and-rewind). Show authorized source IDs, ejections, pending reads, their outcomes, the bid and concrete work completed while silent. Show a causally linked correction when present. Keep hidden reasoning out of the record. Rewind restores the recorded working set, permissions and pending requests. A fork inherits only its prefix. [Replay](external-effects.md) consumes admitted evidence with zero live calls. A new human turn fences old invocations. Reject stale context edits and reconcile outstanding external releases.

Start with two agents, one direct mention and one contested round. Let the losing agent fetch the acceptance while the winner speaks. Restart before the next question. Verify only the requester gets the passage and that the earlier offer alone never proves agreement. Repeat with reversed ownership, a denied handle, a newer correction, an interrupted stream and a fork before acceptance. Assert zero private text in public output and zero duplicate calls after replay.

Use [RFC 0007](../../rfcs/0007-context-assembly-and-cognitive-continuity.md) and the [controlled results](../../../experiments/context-continuity/README.md) as the baseline. Both agents recovered the correct owners in both authorized recovery cases. One candidate reply repeated a synthetic private claim. Compare the current adapter, combined preparation and bidding, and the extra listener turn on the same inputs. Track evidence-backed answers, unsupported claims, disclosure failures, calls, prompt bytes and median and p95 time to first speech. Require correct isolation and a measurable gain from another pass before making it routine.
