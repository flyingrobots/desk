# WARP runtime after the title screen

**Local design proposal · 2026-12-31 · [Migration plan](../../../audit/warp-plan.md)**

The [session](session-lifecycle.md) owns lifetime and effect release. The room owns messages and speaking rights. The [workspace UI](ui-state-machine.md) owns focus, drafts and selections. Every operation below starts from a verified graph decision. Hosts supply observations, perform authorized I/O and render projections. This proposal changes no shipping behavior.

| System | Existing work and proposed migration rows |
| --- | --- |
| [Floor arbitration and bidding](#floor-arbitration-and-bidding) | #26, #115, #141 · rows 4, 6, 9 |
| [Agent invocation and streaming](#agent-invocation-and-streaming) | #21, #23, #86, #114, #116, #138 · rows 6–7 |
| [Voice input and transcription](#voice-input-and-transcription) | #113, #121 · rows 5, 10 |
| [Speech synthesis and playback](#speech-synthesis-and-playback) | #86, #123 · row 8 |
| [Studio and ambient music](#studio-and-ambient-music) | #70, #74–76, #81–86, #91–93, #117–118 · row 15 |
| [Typing sounds](#typing-sounds) | #86, #121 · row 11 |
| [Settings](#settings) | #119–122 · row 14 |
| [Timers and cancellation](#timers-and-cancellation) | Row 2 · shared prerequisite of rows 4–11, 13 and 15 |
| [Visual state and reactions](#visual-state-and-reactions) | #85, #121 · rows 3, 13 |

## Shared graph contract

Read the [external effects and rewind contract](external-effects.md) and [lawpack plan](../sdk-and-lawpacks/warp-lawpacks.md) alongside each boundary table. The tables add domain fields to the shared evidence records. Restore graph permissions at the selected tick for every system. Check current authority separately for a new live effect.

Use the session command and attempt schema throughout. Names here describe proposed graph roles. Diagrams show representative paths. The cancellation and recovery rules apply from every live state.

- **Command → decision → intent.** Validate the actor, session epoch, resource revision and command ID. Commit the state change and any intents together. Across graphs, consume a verified source receipt exactly once under its project, worldline and cut. Retain a pending transfer until the target acknowledges it. Never assume two graphs commit atomically.
- **Intent → attempt → observations.** Require the durable ticket and applied receipt before claiming work. Bind the attempt to its origin, policy revision and applicable leases. Check again at dispatch. Deduplicate observations by attempt, producer epoch and sequence. Conflicting duplicates fail closed. A lost acknowledgment leaves an uncertain attempt for reconciliation.
- **Readback → view.** A request to play, capture or install establishes pending work. Only a matching observation establishes the device or process state. Keep failure, cancellation and uncertainty visible. A dropped frame cannot change the next decision.
- **Recovery.** Reproduction consumes recorded evidence with adapters disabled. Recovery at the live head fences the old owner, reconciles releases and obtains fresh presentation leases. Rewind restores the old state, including grants and pending work. Physical attempts stay bound to the worldline and generation that released them.

## Floor arbitration and bidding

| Boundary | Values and authority |
| --- | --- |
| External input | Bidder identity, seat, request ID, [score in integer tenths](../../../experiments/group-chat-graph-model/rust-kernel/src/admission.rs) up to 100 or pass, hand priority, arrival order, deadline sample and errors. A committed human message is an internal trigger. |
| Live effect and result | Only a committed slot requests a bid. Send the bounded context, allowed response shape and cutoff. Capture response, timeout or cancellation against the slot. Award and transfer are graph rewrites. |
| Replay and rewind | Restore eligible seats and grants, replay bid values and recompute the winner. A changed context requires new bid evidence. An old award cannot start a live call. |

Extend the [room kernel](../../../audit/warp-chat.md) with a versioned floor policy. A round links its triggering message, room epoch, eligible seat snapshot, ordered direct requests, bid slots and deadline. A single current floor edge points to a lease with holder, generation and cause. A bid slot permits a bid or pass. The same model call may also propose private work under the Kitten’s participation grant. Admit these separately so an expired bid cannot reopen a round and a pass cannot erase a pending read.

```mermaid
stateDiagram-v2
    Idle --> Bidding : ordinary turn
    Idle --> Awarded : eligible direct request
    Bidding --> Awarded : resolve winner
    Bidding --> Idle : all pass
    Awarded --> Speaking : begin generation
    Speaking --> Yielding : grant interruption
    Yielding --> Awarded : transfer lease
    Speaking --> Idle : release
    Speaking --> Idle : human preempts
```

1. Start on an accepted human post, including a final voice turn. Use zero human debounce and jitter, a 1 s bid cap and a 400 ms automatic follow-up delay. These are the proposed live overrides for the [slower kernel defaults](../../../experiments/group-chat-graph-model/rust-kernel/src/policy.rs). Composer idle time is separate.
2. Serve eligible direct requests in mention order, once per seat. Report unavailable targets. Otherwise open parallel slots. Resolve when all finish or time expires. Treat missing and invalid bids as passes. Proposed tie rule uses highest valid score, then stable seat order. All-pass returns to idle. Bound automatic handoffs by the recorded bot-turn ceiling. Only a new human turn resets it.
3. A listener can attach a reaction or a time-limited request to interrupt the current lease. Reactions grant no speech. Rank eligible requests by policy priority then seat order. At a permitted sentence boundary, fence the holder and pause playback. Require confirmed pause or stop before transferring audible output. Expire competing hands on transfer. A confirmed human takeover immediately revokes both claims.
4. Preserve interrupted content and the verified position. After an interjection, the prior speaker needs a fresh award to continue. A reversible listening pause can resume the original attempt only while its lease remains valid. On uncertain pause keep new speech queued and offer text.

**Proof.** Permute bid arrivals, tie two listeners and race the winning hand against human input. Headless and terminal runs must agree on the award for the same admitted evidence. A losing slot cannot launch a reply.

### Floor inspector and rewind

**Required for the workspace.** Open the same inspector from [Backstage in Chat](kitten-turns.md#backstage-inside-chat) or History. A pinned line resolves its own award. Rewind seeks the preceding contested award on this branch. Resolve the immutable cut, round, observed bids, scores, penalties, eligibility, winner and lease. Inspect each Kitten’s authorized [reading and silent actions](kitten-turns.md). Label missing evidence. A bid can explain why a Kitten asked to speak. It cannot reveal an answer that was never generated. Offer **Fork before award** and a fresh direct request. Keep the parent intact and the child offline until explicit activation with current authority.

Use the [browser experiment](../../../experiments/group-chat-graph-model/README.md#rewind-a-floor-decision) to audition the transition independently. In Desk, a verified seek supplies both endpoint IDs for the visual effect. Sweep scan lines over the graph, split color edges briefly and settle on the evidence. Respect reduced motion and instant mode. Frames cannot choose an award or advance logical time.

For literal reverse playback, retain at most three seconds of permitted, rendered Desk output in a volatile buffer at the final mix. Tag spans with session, worldline, generation, cut range, sample rate, channel layout and exclusive end frame. Keep raw microphone input, protected material and the preview itself out of the buffer. A separate player process needs to join the mix before its output can be included. Never record device loopback.

- **Input.** A live request to hear the transition names an authorized span and output. A seek by itself is silent. Check current disclosure, mute, playback state and grant before copying the eligible tail and again before release.
- **Effect.** Commit a new, bounded audition intent under the live session. Apply the [release contract](external-effects.md). Reverse frame order within each channel, fade the edges and ramp the speed up and down. Record the exact span, profile, attempt, start, progress and outcome. Keep the samples out of history. Missing audio stays unavailable.
- **Stop and replay.** A superseding seek, stop, branch change, revocation, mute or suspension fences the attempt and clears the buffer. Never transfer a player handle into the inspected cut or child. Offline replay reconstructs the decision, dispositions and visual projection with no fresh sound or provider work.

## Agent invocation and streaming

| Boundary | Values and authority |
| --- | --- |
| External input | Provider or worker identity, delivery acknowledgment, ordered frame kind, exact retained body or reference, sequence, completion code, usage, tool result and failure. A model request for a tool is untrusted input. |
| Live effect and result | A claimed slot or award releases a pinned model, prompt, parameters, budget and permitted tools to one destination. Each tool call, continuation or cancel has a separate ID, arguments, receipt and outcome. |
| Replay and rewind | Rebuild provisional and final text from matched frames. Restore the grants that governed each tool decision. An altered prompt, tool argument or occurrence cannot borrow the old result. |

Each invocation points to one authorization (a private participation slot, a floor lease or an authorized continuation), a [context observation](conversation-history.md), actor revision, provider capability, tool grants and attempt. Bind CLI and HTTP adapters to the same request evidence. Refuse dispatch on a mismatched room cut or expired authorization. The [accepted Kitten turn design](kitten-turns.md) lets eligible listeners work under a separate budget. Only a speaking lease can publish a reply.

```mermaid
stateDiagram-v2
    Planned --> Claimed : verify ticket
    Claimed --> Streaming : provider accepts
    Streaming --> ToolPending : admitted request
    ToolPending --> Streaming : authorized continuation
    Streaming --> Published : commit final reply
    Streaming --> Aborted : fault or revocation
    Claimed --> Uncertain : acknowledgment lost
```

- Admit ordered typed frames for visible text, spoken text, tool requests, diagnostics and completion. Track the next expected sequence. Hold gaps within a bounded buffer and deadline, then fail incomplete streams. Never render unclassified bytes. For legacy mixed text, hold ambiguous control prefixes until classification. Unsupported directives produce a visible error without speech or execution.
- Commit visible deltas to a provisional reply before display. Seal complete speakable sentences with stable IDs and source ranges as they arrive. Flush a valid final fragment once. Preserve the already exposed prefix on failure with an interrupted disposition. A partial reply cannot masquerade as a completed message.
- Bind each tool call to its invocation, call ID, arguments and capability revision. Admit the result before issuing a continuation ticket. Enforce a recorded call and time budget. Reject stale results. Commit final content, provenance, transcript edges and any typed handoff together. Release generation rights while tracking outstanding playback separately. Gate the next audible speaker on the presentation lease.

**Proof.** Split a control across chunks, replay a duplicate, lose a chunk and cancel during a tool call. Verify early visible text, one tool effect at most, no leaked directives and no stale final publication.

## Voice input and transcription

| Boundary | Values and authority |
| --- | --- |
| External input | Mic command, device and route changes, permission result, readiness, onset and silence samples in stream frames with sample rate, segment, echo verdict, confidence if used, final text and error. |
| Live effect and result | Capture intent names host, device, mode, format, limits and grant. Decode intent names model, language, utterance and transient buffer range. Record observed start, segment results and device close separately. |
| Replay and rewind | Restore the grant and endpoint decisions using admitted features and text. No raw audio, unaccepted words, device open or fresh decoding. A changed decoder needs new source material. |

Use the [voice submission protocol](prompt-submission.md). A capture attempt binds explicit consent, selected input host and device, model revision, draft basis and presentation generation. A local decoder processes transient samples. Keep raw audio out of graph history. Admit readiness, speech boundaries, transcript revisions, errors and release observations.

```mermaid
stateDiagram-v2
    Idle --> Preparing : explicit mic intent
    Preparing --> Listening : device and model ready
    Preparing --> Failed : denied or timed out
    Listening --> Decoding : endpoint
    Listening --> Idle : cancel or no speech
    Decoding --> Review : review mode
    Decoding --> Submitted : valid auto send
    Review --> Submitted : confirm
    Decoding --> Idle : stale or canceled
```

Show the actual capture host before opening the mic. Audio output routing alone proves nothing about input availability. Distinguish model startup, permission denial, missing input and device loss. Give preparation a policy deadline. On failure close resources, retain the draft and offer explicit retry or typing.

Arm the 500 ms silence deadline only after detected speech. Renew the segment on resumed speech. Join endpoint and final transcript for the same segment in either order. Manual finish selects review. Auto-send requires a current draft, nonempty final text and the enabled policy. Route both through the ordinary submission ID. Escape cancels and fences late decoding. Continuous mode requires a live grant and a new utterance ID each time.

During playback, admit echo classification and human onset separately. Pause provisionally, classify ambiguous speech for review and surrender the floor only on confirmed takeover. Keep output paused if safe resume cannot be established.

**Proof.** Feed synthetic silence, resumed speech, playback echo and out-of-order finals. Deny permission and stall model startup. Each attempt ends visibly, releases capture and yields at most one submission.

## Speech synthesis and playback

| Boundary | Values and authority |
| --- | --- |
| External input | Engine readiness, audio result or error, player acknowledgment, output route changes, progress in frames and sample rate, pause or stop position, underrun and end. |
| Live effect and result | Release exact sentence, language, voice revision, rate and synthesis settings. Bind playback to the resulting audio ID, format, gain, device, offset and generation. Capture each adapter’s outcome independently. |
| Replay and rewind | Recover queue order, reported progress and captions. Without retained audio bytes, exact audio review is unavailable. Listening requires a new playback intent. |

A speech queue belongs to one presentation generation and speaker. Each entry links a sealed sentence, voice revision, synthesis attempt, audio reference and playback attempt. Keep separate sequence numbers for synthesis and playback. Prefetch within a bounded queue while the provider continues.

```mermaid
stateDiagram-v2
    Queued --> Synthesizing : claim sentence
    Synthesizing --> Ready : audio available
    Ready --> Playing : observed start in order
    Playing --> Paused : pause confirmed
    Paused --> Playing : authorized resume
    Playing --> Done : observed end
    Playing --> Stopping : revoke
    Stopping --> Stopped : stop confirmed
    Synthesizing --> Failed : engine error
```

Release the first ready sentence as soon as it is next in order and holds the audible channel. Later synthesis completions cannot overtake it. Apply backpressure at the queue limit. If synthesis fails, keep text visible, mark the failed sentence and allow a deliberate retry while authorized. Never restart an uncertain sentence automatically.

Advance captions and the speaking indicator from admitted player progress. With sentence-only progress, highlight the sentence without inventing word timings. On interruption revoke pending starts, cancel queued synthesis and stop or pause the current attempt. A precise resume needs the same valid attempt and verified offset. Restore any music attenuation when the last active speech claim ends.

**Proof.** Finish sentence two before one. Observe one begin before provider completion. Race stop with a delayed start acknowledgment. Verify ordered captions, no subsequent starts and preserved text on device failure.

## Studio and ambient music

| Boundary | Values and authority |
| --- | --- |
| External input | UI or MCP command with actor, batch order and units, source revision, observed transport frame, route, rate, output coverage and error. A parsed room directive cites its committed frame. |
| Live effect and result | Issue validated arrangement reference, render profile, tempo map, loop, gains, exact start frame, generation and replacement policy. Capture render, launch, measured output and stop as separate facts. |
| Replay and rewind | Restore arrangement, ambient policy and playhead at the cut. Recompute schedules with the pinned numerical profile. A fork can edit the arrangement silently. Audition needs fresh release. |

Route UI controls, room directives, jam tools, MCP and session startup through one transport command path. The graph owns track and arrangement revisions, tempo map, loop bounds, mixer channels, ambient policy, pending replacement and output generation. Keep the desired transport separate from observed track, position and device status. See the [playback traces](../../../audit/warp-playback.md).

```mermaid
stateDiagram-v2
    Silent --> Starting : admitted play
    Starting --> Running : matching start
    Starting --> Stopping : superseded
    Running --> Running : mix or tempo applied
    Running --> Stopping : stop or replace
    Stopping --> Silent : confirmed
    Stopping --> Unknown : timeout
    Unknown --> Silent : reconcile
```

Completed JSONL Studio proposals and standalone fences share whole-batch validation. Refusals carry a field path and the zero-based action index when a member fails. Only an entire standalone fence can enter the existing legacy release route, which still owns transport release and drawer mutation. Structured turns expose the normalized proposal and report verified release unavailable, pending [playback intents](https://github.com/flyingrobots/desk/issues/82) and the [fenced dispatcher](https://github.com/flyingrobots/desk/issues/84). See the [wire examples](../sdk-and-lawpacks/README.md#structured-proposals).

Resolve saved material against an authorized project revision. Validate the entire ordered action batch, units, bounds and capabilities before changing the arrangement. Reject a malformed batch as a unit. Keep diagnostics out of speech. Commit valid edits and issue distinct transport intents. A device failure leaves the accepted edit intact and the transport visibly degraded.

Proposed default uses one foreground music source with ambient as fallback. Speech and typing have independent gain channels. Entering an active session may request ambient when enabled. Changing views leaves transport alone. A foreground play replaces pending ambient. Stop clears queued starts. Require observed silence or a verified generation fence before replacement. If stop is uncertain, reconcile the old handle first. Suspend revokes output. Resume requires fresh authorization under the current policy.

Anchor beat position to an admitted transport sample, tempo revision and logical time. Apply tempo and loop edits at a recorded boundary. Update the anchor there so dependent notes agree across a tempo change. Tag simulated progress separately from device observations.

**Proof.** Submit equivalent UI and MCP commands. Compare the resulting transport plans. Race mute and foreground play against ambient startup, then deliver the old acknowledgment. No stale generation becomes current.

## Typing sounds

| Boundary | Values and authority |
| --- | --- |
| External input | Use the existing key or Kitten event and admitted timestamp. Only synth readiness, queue acceptance, dropped notes, available frame positions and failures need new adapter input. |
| Live effect and result | When a group becomes due, release its ID, target frame and rate, instrument, MIDI pitches, velocity, pan, gain and duration with explicit units. Capture accepted, skipped, stopped or unknown by generation. |
| Replay and rewind | Restore spacing, transport phase and instrument mapping. Compare planned notes without sending any. Never drain historical notes into a live synth. |

A note group references an accepted composer event or visible Kitten delta, source channel, mapping revision, transport anchor, target tick and presentation generation. Store the resolved pitches, instruments, gain, pan and duration. Avoid a second log of typed characters. Editing and submission proceed without waiting for the beat.

```mermaid
stateDiagram-v2
    Input --> Skipped : muted or ineligible
    Input --> Scheduled : map note group
    Scheduled --> Released : due and authorized
    Scheduled --> Dropped : stale or late
    Released --> Finished : synth completion
    Released --> Stopping : mute or suspend
```

Preserve the prototype’s key mapping, Enter chord, space and delete accents, separate human and Kitten levels and speaker rate limit. Exclude hidden input, control frames, repeated delivery of the same delta and rejected edits. A successful Enter consumes the composer event once.

**Proposed quantization.** With a running transport, round up to the next sixteenth-note boundary, keeping an exact boundary unchanged. At 120 BPM the grid is 125 ms. An event 130 ms after beat zero targets 250 ms. Mixed mode chooses a voice from a versioned table indexed by subdivision within the beat. A fixed instrument overrides that choice. Without a reliable beat, release immediately. Keep the grid and mapping configurable.

Bound simultaneous voices with stable input ordering. Drop a missed slot beyond the configured lateness budget. Recompute unreleased groups on tempo changes from their original event times. Fence the previous schedule first. Mute, stop and suspension invalidate pending notes and request release of active voices.

**Proof.** Replay the same input trace around a beat boundary and a tempo change. Compare target ticks and instrument IDs. Exercise mute before release and verify zero synth calls during replay.

## Settings

| Boundary | Values and authority |
| --- | --- |
| External input | User edits, scope, base revision, external configuration or capability snapshot, device permissions, model versions, installation confirmation and source identity. |
| Live effect and result | Apply a validated diff to named resources or request discovery or installation by exact target and digest. Capture effective revision, returned catalog, denial, partial application and errors separately. |
| Replay and rewind | Restore preferences and graph permissions at the cut, including an earlier grant on a fork. Display historical capability evidence separately from current availability. No probing or installation during replay. |

A settings draft points to a base revision and scope. Separate project defaults, participant overrides and temporary session overrides. Resolve in that order within the caller’s permissions. A session override cannot grant a capability. Record the resolved revision on each dependent decision. Store credential references only.

```mermaid
stateDiagram-v2
    Current --> Editing : open draft
    Editing --> Current : discard
    Editing --> Conflict : stale revision
    Conflict --> Editing : rebase
    Editing --> Committed : validate and apply
    Committed --> Active : observed effective
    Committed --> Degraded : apply failed
    Degraded --> Committed : explicit retry
```

| Change | When it takes effect |
| --- | --- |
| Model, voice or participant profile | Pin existing work to its snapshot. Use the new revision for the next invocation or speech queue. |
| Mute, mic disable or permission loss | Immediately fence affected work and issue stop requests. Keep actual device status pending until observed. |
| Input timing or beat grid | Replace affected deadlines or schedules atomically. Require a fresh edit before a changed idle policy can send an existing draft. |
| Theme, motion or visual seed | Reproject from the new revision without changing room decisions. |
| Device or installed model | Discover capabilities under a session attempt. Require a supported selection before activation. |

Treat host files as import inputs. An external change can propose a new revision. It cannot silently alter active work. Validate types, ranges, scope and cross-field constraints on Apply. Reject stale saves with a field diff. Rebase only after review. Retain desired and effective revisions on adapter failure. Retry against the current revision or commit a compensating change.

Installation requires a separate explicit confirmation bound to the exact package and target. A disabled installer cannot spawn. Record the outcome even if the panel closed. Verify discovery again before marking the capability available.

**Proof.** Race two editors, change host config during generation and fail device activation. Verify stable in-flight settings, visible conflict and no accidental installation.

## Timers and cancellation

| Boundary | Values and authority |
| --- | --- |
| External input | Clock source and epoch, monotonic integer milliseconds, batch order, wake ID, cancellation command and target. Capture UTC milliseconds and offset only when wall time affects behavior or a displayed timestamp. |
| Live effect and result | Arm or withdraw wakeups with clock domain, deadline ID, generation and due time. Send cancellation to each released attempt by ID. Capture actual wake, stop acknowledgment, error or unknown outcome. |
| Replay and rewind | Restore logical time, grant expiry and deadlines. Recompute due work from recorded wakes. Wall-clock jumps cannot fire relative timers. Rebase remaining durations on a fresh monotonic anchor at live activation. |

Each deadline links an owner, purpose, resource revision, generation, logical due time and deterministic ordering key. A host wakeup supplies an elapsed-time observation. WARP validates the clock epoch and monotonic advance, then decides which deadlines are due. A render tick carries no scheduling authority.

```mermaid
stateDiagram-v2
    Armed --> Fired : due and current
    Armed --> Canceled : revoke
    Armed --> Replaced : new generation
    Fired --> Consumed : admit once
    Fired --> Suppressed : basis changed
```

| Owner | Deadline and invalidation |
| --- | --- |
| Composer | 2 s since last accepted edit. Enter submits immediately. Escape, replacement or successful submission invalidates the timer. |
| Utterance | 500 ms after speech ends. Renewed speech replaces the segment deadline. |
| Room | Bid cap, follow-up and hand expiry belong to a round or lease. A new human turn fences old work. |
| Attempt | Startup, stream gap, tool and stop deadlines belong to one attempt. A timeout cannot prove an external process stopped. |
| Presentation | Beat slots and reaction expiry cite a presentation generation. Suspension invalidates both. |

For a single admitted batch, apply revocations and explicit human controls before automatic sends, then process remaining due work by due time and stable ID. Recheck the resource basis before consuming each deadline. Across batches use committed order. An already committed send cannot be undone by a later key. Duplicate or early wakes do nothing. A late wake consumes each live deadline at most once. Skip obsolete animation and note slots.

Cancellation commits the fence and stop intents together. Propagate to dependent timers, bids, streams, tool continuations, capture and output within that scope. Preserve unrelated work. Record late external results for reconciliation without reopening authority. On owner change, invalidate presentation timers. Reconcile surviving turn deadlines against trusted elapsed evidence before rearming. If time is uncertain, hold automatic sends for review.

**Proof.** Freeze rendering and advance a fake clock. Race Enter with idle, renew speech at the endpoint and repeat a wake after recovery. Compare outcomes and effect counts with a continuously rendered run.

## Visual state and reactions

| Boundary | Values and authority |
| --- | --- |
| External input | Resize, presented layout, external reaction and target, sampled level with units and source, missing telemetry, seed or recorded random draw. Reuse admitted stream and playback evidence. |
| Live effect and result | A presentation lease authorizes terminal output for a selected projection, dimensions, theme, asset versions and tick. Capture presentation revision or output failure if it affects input. Pure animation emits no domain command. |
| Replay and rewind | Restore reactions and expiry at the same logical time. Rebuild from the seed and permitted historical data. Missing measurements remain unknown. No recapture or historical terminal writes. |

The UI graph links each avatar to an actor revision, appearance, admitted activity and reaction records. A reaction carries actor, target message or lease, kind, start, expiry and seed. A raised hand is a room request with a visual projection. Drawing it cannot grant the floor.

```mermaid
stateDiagram-v2
    Neutral --> Thinking : admitted work
    Thinking --> Replying : visible delta
    Replying --> Speaking : observed audio
    Speaking --> Paused : pause observed
    Paused --> Speaking : resume observed
    Speaking --> Neutral : playback ends
    Replying --> Neutral : text only completion
    Thinking --> Neutral : canceled
```

Derive each indicator from the narrowest available evidence. Show bidding from an open slot, thinking from an active invocation, replying from admitted text and speaking from observed player start. Thinking and playback may overlap. The diagram illustrates one foreground indicator. Keep concurrent badges independent and clear each only when its own source ends. A delayed completion from one attempt cannot clear another.

Derive poses, motion and reaction decay from the seed, admitted clock sample, viewport and appearance revision. Use local interpolation only for intermediate pixels. Reduced motion renders a stable pose. Label decorative waveforms as simulated. Require measured samples for level meters. Pending capture, permission denial and observed recording must look distinct.

**Proof.** Drop every frame and reopen the view at the same cut. Compare visible reactions, speaker, transport, focus and selection. Assert identical awards, timer consumption and dispatch counts with rendering disabled.

## Integration order and release checks

The [migration plan](../../../audit/warp-plan.md#proposed-missing-tasks) assigns shared evidence and live release to rows 17–18 and rewind to rows 19–21. Follow the lawpack proof in rows 22–23 before exposing the new authored room operation.

1. Establish session ownership, scoped deadlines, settings snapshots and capability discovery. Bind the room kernel to real seats. Require recovered graph history before live context reads.
2. Exercise submission → award → invocation → committed partial text through the real Desk entry point. Remove the host winner path. Add sentence playback, then race interjections and voice capture against it.
3. Bind Studio and ambient to the shared transport. Add note scheduling and derive visual state from verified readback. Remove direct adapter calls from views, shortcuts and tools.
4. Run migration row 16 with legacy stores disabled. Restart after intent, claim and acknowledgment separately. Compare the room transcript, context selections, floor, settings and presentation evidence. Require zero external calls on cold replay. Measure edit-to-paint, submit-to-first-text, first-text-to-audio and interruption-to-observed-pause independently.
