# How Kittens can work between speaking turns

**Proposal for review.** How can every Kitten keep up without making the room wait for every model twice? Give each eligible participant a private turn on each new conversational input. Let it finish that turn with a bid, a pass or a request for evidence. Only the holder of the floor can publish a reply. A pass gives up speech for that round and preserves admitted work.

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
        C->>R: C7 Bid to answer
    and
        A->>A: A18 Fetch by key
        A->>R: A19 Pass and keep reading
    end
    Note over R: R41 Codex wins
    R->>C: Deliver R41 with lease
    C->>R: C8 Propose a reply under R41
    Note over R: R42 Only offer seen
    A->>A: A20 Find acceptance
    A->>R: Offer evidence citing A20 and R40
    Note over R: R43 Check evidence
    R->>C: Send evidence for next sentence
```

*Figure 1. Agy passes, finds the acceptance and helps Codex finish. Only Codex has a speaking lease.*

The forwarded result carries its exact source receipt, the public observation it used and the declared dependencies. Verify both origin and meaning, as Desk's [existing award guard](../../../experiments/group-chat-graph-model/rust-kernel/src/trusted_causal/parent_guard.rs) does for the room and director. Use bounded reads to distinguish three outcomes.

| While Agy looks up the acceptance | Room decision |
| --- | --- |
| Codex begins speaking and the assignment is unchanged | Admit the supported fact for an authorized continuation or the next reading. An already streaming request cannot absorb new evidence by itself. |
| The human reassigns audio | Fence the old epoch. Keep the old evidence in its original history. Require a fresh observation before proposing who owns audio now. |
| The round closes during retrieval | Refuse an expired bid. A valid result can still benefit a future turn under a separate admission. Never reopen the old award. |

Crossings use distinct IDs and deduplicate retries. Record the sending rewrite, receipt, scoped payload, receiving decision and any later delivery. A valid historical citation grants no current authority. Admit a speaker sentence against its live lease. Authorize a tool or disclosure against its own grant. Independent private edits can commute. Two edits to the same project revision require arbitration by the project graph.

### Rewind the braid

Bookmark a **consistent cut** containing the room receipt, each member's exact frontier, membership cursor and outstanding deliveries. Every included receipt needs its causal parents. At R42 the room has heard Codex. Agy might still be at A19, or already at A20 with the result in transit. Those look identical in chat. Only a recorded cut distinguishes them. Never pair an old room with today's private heads.

In History, draw the room between participant lanes. Connect a bid to its award, a fetch to its result and a correction to the first sentence that could use it. Selecting an utterance highlights the exact observation used, including permitted omissions. A later discovery stays dimmed until its actual delivery. A fork at the earlier cut keeps the outstanding request, discards future knowledge and gets fresh execution identities. No worker starts during inspection.

**First proof.** In a local headless fixture, run one room with two strands and an explicit delayed read. Hold Agy, publish Codex's first sentence, restart Agy and deliver the result twice. Expect one delivery and no duplicate speech. Advance unrelated room activity, then repeat with a contradictory reassignment. Replay cold with zero workers. Fork before delivery and show that the child cannot cite a future result. Measure this before paying the cost of persistent subprocesses for every seat. Echo's [local strand helper](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/trusted_runtime_host/retained_strands.rs#L147-L160) uses an advisory profile. Production still needs authenticated admission, recovery and disclosure tests.

## Backstage inside Chat

**Proposed interaction.** Open the existing [Chat drawer](../../../src/ui/chat-drawer.ts) with **Ctrl+L**. A small activity strip stays useful even when nobody is speaking. Click **Backstage** or press **b** in the Chat list for a side drawer inside Chat. A narrow terminal expands the same information below the selected message. Keep the draft, the conversation and the speaker's captions in place.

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
- **Change history deliberately.** A labeled rewind action opens the [floor inspector](warp-runtime.md#floor-inspector-and-rewind) at the selected award. Forking and sending are separate choices. Looking at a line must never rerun a model, tool or audio clip.

The [UI graph](ui-state-machine.md) owns visibility, focus return, follow mode, selection and the inspected cut. Project the same evidence in wide and narrow layouts. A resize changes placement only. Capture **b** only in the Chat list. **Esc** returns from detail to Backstage, then to the original line and scroll position. Keep **Ctrl+X** available. Reject a late page after moving the selection. Filter restricted rows before computing summaries and counts.

Start with a pass that still has a pending fetch. If the panel says “idle” while the fetch is open, or slides away from an old line when a live reply arrives, it has failed its two most important jobs.

## What Desk does today

In the terminal prototype the [floor](../../../src/group-chat.ts) fans out bids in parallel unless a direct mention selects a speaker. The [adapter](../../../src/node-agents.ts) merges the live window with saved messages for bidding. For a reply it reads the JSONL log again and removes the current human turn before supplying it separately. The [prompt builder](../../../src/node-chat.ts) asks for a bid against up to 15 entries. Reply history instead takes a recent suffix targeting 120,000 serialized characters, with a separate 120,000-byte prompt budget for argument transport. On a probe with 40 short entries the bidder saw 26–40 and the speaker saw 1–40. The reply header can still promise full history when the suffix is incomplete. The normal history items carry role, agent and text, losing their source IDs.

The speaker can spend up to two follow-up requests on `DESK_CHAT_SEARCH`. Each search scans the current file and launches the model again with the hits. Nothing tells the next invocation to keep a particular hit or omit a settled topic. Search and bid assembly exclude declined replies. Normal reply assembly can still include a recorded “Declined to speak.” as dialogue. Private work needs its own destination.

[Issue 21](https://github.com/flyingrobots/desk/issues/21) specifies typed JSONL, [22](https://github.com/flyingrobots/desk/issues/22) gives each Kitten a lookback and next-turn queries, and [23](https://github.com/flyingrobots/desk/issues/23) adds private deliveries. Build them over the [room and its observations](conversation-history.md). The [experimental WARP kernel](../../../experiments/group-chat-graph-model/rust-kernel/src/evidence.rs) already records the selected IDs and rendered input for an invocation. Keep that evidence separate from the mutable selection for future calls.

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
3. **Grant one speaker.** Commit the award before releasing the speaking invocation. Include that Kitten's admitted context changes and ready results. A losing bid cannot publish, play speech or grant itself tool access. Separately authorized listeners may run bounded pure tools or send a scoped note. A write needs its own grant, conflict check and durable attempt. An `after_reply` action must name an actual publication. Cancel it if the publication never happens. If everyone passes but someone requests necessary evidence, schedule at most one follow-up for a designated requester after retrieval. Require a fresh award before speaking. End the round on failure or a second pass.
4. **Give listeners new information.** A committed correction, relevant result or explicit handoff can justify a second private call during speech. Start with this disabled by default. Coalesce updates and limit each listener to one such call per award. If the published reply would already start another bid, use that slot. Reserve inference capacity for the speaker. A request to interrupt must still win a transfer at a safe audio boundary.

With three Kittens and one winner, a normal round needs four calls before retries. Separate preparation, bidding, winner generation and an extra call for both listeners would take nine. Two parallel calls can still compete for a single local model. Measure time to first audible sentence under load. Keep a visible per-room cost ceiling and record skipped or expired slots. A slow listener must never extend the bid deadline.

## Proposed wire examples

These illustrative JSONL records are the model payload. The adapter binds invocation, observer, epoch, sequence and observed revision. Admit each complete, validated frame once. Reject conflicting retries. Give incomplete streams an interrupted disposition.

A listening Kitten can use its whole turn to make the next reading useful.

```jsonl
{"type":"context","op":"eject","ids":["m12","m13"],"label":"Audio ownership discussion"}
{"type":"context","op":"fetch","handle":"p7","purpose":"Check who accepted the split"}
{"type":"pass"}
```

Here `p7` came from an earlier receipt. The new ejection returns a different handle. A ready listener could instead end with a bid. The room commits the private changes independently of the bid outcome. Never use a context edit to change a sealed prompt in flight.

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
