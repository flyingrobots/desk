---
title: "RFC 0019 · Cinematic Debugging"
summary: "Follow a computation, inspect why a decision happened and change one assumption to watch it happen differently."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-20
related: ["flyingrobots/desk#140", "flyingrobots/desk#141", "flyingrobots/desk#145"]
---

# RFC 0019 · Cinematic Debugging

> A developer should be able to ask a computation why it did something and what it
> would have done differently.

Agy bid 95. Codex bid 88. Codex got the floor. Select Agy’s bid and ask **Why?**

The camera brings two recent messages into view. One is Agy’s. Follow its authorship
edge to the penalty, then watch 95 become 75. The qualifying line is 85.

Grab the penalty and drag it down from 20. At 10, Agy reaches the line. Codex still
wins. Keep dragging. At 7, both scores read 88. Agy takes the floor.

**Why did the tie go to Agy?** Select the tie. The camera brings the two seat numbers
into view. The same tool that explained the original decision can explain the alternative.

## Decision requested

Extend the group-chat experiment in [PR #140](https://github.com/flyingrobots/desk/pull/140)
with a continuous timeline, evidence-backed commentary and a live policy control. Start
with the wallet fixture through its third award. Keep production Desk unchanged. Use
the collision fixture from [RFC 0018](https://github.com/flyingrobots/desk/pull/145)
as the second domain before committing to a public extension API.

Cinematic debugging means the viewport follows relevant changes and the application
can explain them in context. A recorded walkthrough is one way to use it. A developer
dragging backward, pinning an entity or changing a policy gets the same facilities.
The questions belong to the developer. The system owes them inspectable answers.

## The first minute

| Gesture | Visible response | Evidence to open |
| --- | --- | --- |
| Pause on the third award and select the losing bid | Keep the winner visible. Bring the losing bid and qualifying line alongside it. | Pre-award slot, post-award lease and transition receipt |
| Ask Why | Follow the two-message window, penalty and threshold. | Exact message IDs, authors, policy and consecutive bot count |
| Drag the penalty through 10 | Agy becomes eligible. The winning lease stays with Codex. | Both adjusted scores and the eligibility comparison |
| Drag through 7 | A second lease appears on the alternative side. Seat order explains the tie. | Both seat records and the tie rule |
| Drag back to 20, then undo and redo | The original stays fixed. The alternative tracks the selected value. | Policy delta, input equality and evaluated result |
| Scrub back across the award | Both sides show the pending round. Move forward and see the decision again. | Exact pre- and post-cuts on each side |

No Run button, rebuild, scripted winner switch or model call. Accept any integer in
the supported range. Ask a spectator to choose it. The original remains available
while the alternative evaluates. A pending result must never appear under a new value.

## What #140 already does

This review targets [11c8e061](https://github.com/flyingrobots/desk/tree/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/), an open PR at inspection time. The links pin
the reviewed code. Tests listed here were read, not executed for this proposal.

| Existing implementation | Reuse and remaining work |
| --- | --- |
| [Graph camera](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/graph-view.js) and [browser checks](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/verify-browser.mjs) | Follow Activity, readable zoom, overlay-safe framing, manual camera control and **g** to resume already exist. Extend the target from recent activity to a selected explanation across paired views. |
| [Observation projections](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/observation.rs), [transport](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/transport.js) and [choreography tests](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/tests/cinematic_choreography.rs) | Rust supplies cards, retired nodes and choreography. JavaScript selects progressive explanations by event class and stage. Extract domain rules from the player and bind every factual substitution to evidence. |
| [Director rules](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/director/rule_observe.rs), [rehearsal](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/kernel/rehearsal.rs) and [pointer](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/pointer-witness.js) | Scene 04 already has a pure display playhead and a scrub slider. It selects committed director cuts and evaluates a pointer. Generalize seeking to the subject graph, transcript, inspector and paired decisions. |
| [History](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/history.rs) | Live cut forks, cold replay and comparison already distinguish input, decision and root changes. The comparison is within a universe. Its normalized input summary is insufficient to establish byte equality between independent runs. |
| [Award derivation](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/award_law/derive.rs) and [room view](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/room_view.rs) | Recompute the winning slot from pre-transition evidence and check the lease. Add a derivation for each losing candidate and the decisive comparison. |
| [Bundle tests](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/tests/portable_bundle_tests.rs) and [cold verifier](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/verifier/check_chat_reexec.rs) | Keep imported history read-only. The pinned writer-resumption test expects `AdmissionCoverageUnestablished`. A new isolated run can answer What If without restoring writer authority. |

The wallet walkthrough and the portable Scene 04 evidence have different scopes.
[Scene 04](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/fixtures.rs) takes the first 16 wallet batches. Its ticketed
[host helper](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/trusted_host/stepping.rs) also rebuilds that fixture and selects those
batches. A recording that ends at c16 cannot testify about the interruption at c18 or
the refused reply at c19. Use the longer local walkthrough for that example. Require
new capture and verification coverage before advertising it on an imported report.

### Fix the observation coordinate first

[GroupChatKernel::observe](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/kernel/observe.rs) falls back to the active line when
a worldline name cannot be resolved. Tick lookup takes the first matching cut.
[Query variables](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/observation.rs) can independently select a line and cut. A refusal
can advance room history without advancing the Echo tick. A valid-looking answer from
the wrong cut defeats the entire interaction. Track [#141](https://github.com/flyingrobots/desk/issues/141).

Resolve one explicit subject coordinate before evaluating a query. Bind the session,
worldline, cut ordinal, decision record identity, Echo tick, commit and root. Include
the query identity and variables in the observation binding. For a refusal, carry the
attempt record alongside the unchanged state witness. A commit by itself cannot
establish that an attempt occurred. Reject unknown lines, conflicting selectors,
ambiguous tick-only queries and out-of-range cuts. Compare queries bind both sides.
Keep an explicit live-frontier mode for ordinary navigation. Never substitute it for a
missing historical coordinate.

## Three ways to move through one event

1. **Application time** locates an input or timer in the domain. Several decisions can
   share a timestamp. The third bid batch and its resolution both use 7,950 ms.
2. **Causal order** identifies prerequisites and their outcomes. Preserve concurrency.
   The order in which cards appear cannot establish a dependency.
3. **Presentation time** allocates attention. Expand an atomic batch into seven stages
   or compress uneventful intervals. Neither operation creates an application tick.

Index a shot by subject coordinate, explanation revision, stage ID and fractional
progress. Store the selected question separately. A stage is a view of evidence.
Show **one committed transition** across its ribbon. The pre-state and post-state are
real cuts. Intermediate scores, fades and moving edges are labeled explanation graphics.
A user pausing halfway through a fade can fork only at an identified real boundary.

Keep the existing distinction between a witnessed director decision and a local camera
move. A committed focus can have its own director receipt and a subject parent. Hover,
pan, resize, speed, stage selection and scrub never submit director or chat mutations.
Replaying the pointer proves what focus was recorded. It says nothing about where a
person looked. Local follow mode can be turned off without invalidating that evidence.

### Continuous seek

Build a bounded index of cuts, shot intervals and evidence references from the verified
range. Choose the interval containing the playhead with a stable boundary convention
[start, end), clamping the final endpoint to the final stage. Use the cut ordinal to
break timestamp ties. Recompute stage visibility from coordinates on every seek.
Never depend on replaying animation callbacks in forward order.

On pointer movement coalesce work to one display update per frame. Resolve the subject
and optional alternative, then publish graph, transcript, explanation, inspector,
playhead and camera targets as one view revision. Discard outdated asynchronous results.
A slow read may keep the last complete view with a pending label. Never mix the lease
from one cut with commentary from another. Stepping must land on the same view as
scrubbing to that coordinate. A missing counterpart shows **No corresponding event**.

Align paired views by stable scenario action and occurrence, then by domain stage.
Do not zip by tick, array position or elapsed animation time. Preserve unmatched events.
In guided playback reveal the winner only at the appropriate stage. In direct inspection
the user can jump straight to the result or open the complete evidence.

## Why is an evidence query

The user selects an entity, transition or field. Resolve the question against a
specific version. Traverse recorded dependencies to the nearest decisive comparison,
then allow expansion to earlier reads. Keep the evaluated operands visible. A footprint
shows possible interference. It cannot establish the arithmetic that decided a bid.

For the third wallet award use c15’s live slots and recent authors, the c16 transition
and the resulting lease. Retired slots must retain links to their pre-state. The
[executable rule](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/rules/bidding.rs) uses saturating subtraction, an inclusive threshold,
descending adjusted score and ascending seat on ties. [Policy](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/policy.rs) uses
integer tenths. Keep that unit visible throughout the demonstration.

| Claim | Required evidence |
| --- | --- |
| Agy was penalized | Last two message references at the pre-cut, their authors, window length and matching participant identity |
| Agy scored 75 | Raw 95, policy penalty 20, membership result and saturating subtraction |
| The threshold was 85 | Base 70, escalation 15, one consecutive bot and matching round threshold |
| Codex received the lease | Codex 88, Agy 75, Local pass, all slot dispositions, winning slot and post-cut holder |
| Agy wins an 88–88 tie | Both eligible scores, [seat 1 versus seat 2](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/bootstrap.rs), tie rule and the alternative lease |

Generate three separate claims for eligibility, ranking and award. A bid can clear
the threshold and lose. An incomplete candidate set can support arithmetic on one
score without establishing a winner. A pending slot blocks a final decision.
Distinguish a recorded fact, a checked derivation, a hypothetical result and an
author’s note. If evidence runs out, show the missing reference and stop there.
Do not infer a model’s motivation or present a template as a causal witness.

## Commentary belongs to the application

Provide a versioned, read-only extension interface. The application author supplies
the vocabulary, trigger and suggested framing. The debugger owns evidence resolution,
validation, layout, accessibility and user control. Start with installed Rust providers
and declarative rendering data. A shared replay cannot install executable extensions.

| Proposed interface | Responsibility |
| --- | --- |
| `ExplanationProviderV1` | Declare profile, supported schema versions, event predicates, question kinds and provider revision. Match facts rather than scenario names or cut numbers. |
| `EvidenceReaderV1` | Read bounded typed facts at explicit coordinates. Return a value with its source or a typed obstruction. No writes, network, clock or ambient room head. |
| `ClaimV1` | Name a subject, relation, operands, source references, derivation ID and result. Factual text renders only from validated claims. |
| `ShotV1` | Reference claims, focus targets, visible edges, stage order, duration hint, accessible summary and optional intervention control. |
| `InterventionV1` | Name the allowed field, units, range, old value, scope and execution adapter. The UI requests execution separately from explaining it. |

For example, an award provider can return this **illustrative** recipe. Symbols resolve
through the selected transition. They are not literal graph paths or a wire schema.

```yaml
on: floor.award
question: why_candidate_lost
read: [pre.recent_authors, pre.slot, pre.policy, pre.round, post.lease]
claims:
  - id: adjusted
    derive: floor.adjusted_score.v1
    inputs: [pre.slot, pre.recent_authors, pre.policy]
  - id: eligible
    derive: floor.meets_threshold.v1
    inputs: [adjusted, pre.round.threshold]
shots:
  - focus: [pre.slot, pre.recent_authors]
    reveal: [adjusted]
  - focus: [pre.slot, pre.round]
    reveal: [eligible]
```

*Listing 1. Two shots explain qualification. Ranking and lease attribution require
the remaining slots and a separate checked claim.*

Resolve the provider by profile and revision. Validate references, types, acyclicity
of derivations and declared resource limits. A trusted checker recomputes the
derivation independently of the submitted result. A fabricated score with valid
citations fails. Unknown providers fall back to the raw inspector. Conflicting
explanations remain distinguishable by author and revision. Keep unverified prose
in an annotation layer. Never treat a director’s valid focus receipt as proof of
every sentence displayed beside it.

Limit each initial request to 64 claims, 256 references, 16 shots and depth 16.
Cancel obsolete work. Exceeding a bound produces a partial result with an expansion
option. Cache by full coordinate, question kind, query identity and canonical bound
variables (the observation binding), provider and verification revision so requests
with different candidate or target bindings at the same decision record do not
collide.

### Camera contract

- User drag or zoom takes precedence. Free Camera survives seeks and recomputations.
  **g** resumes following. Pinned selections survive automatic shot changes.
- Frame the selected subject and the current decisive operands inside the usable
  viewport. Respect the existing readable zoom floor. When targets cannot fit, use
  a linked inset or successive shots instead of shrinking everything.
- Preserve common anchors across worlds. Keep A stationary while B changes. During a
  drag, avoid restarting a fly-to animation on every sample. Cancel motion on new input.
- Provide keyboard seeking, previous and next claim, numeric value entry, reduced
  motion and a textual dependency list. Announce settled decisions, not every frame.
  Never require color or camera movement to convey a change.

## What If is an execution request

The wallet control changes **one policy parameter at genesis**. In [history](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/history.rs)
the floor policy is fixed when the universe is created. [Trusted boot](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/trusted_host/boot.rs)
currently supplies the default policy to the two-world host. A different penalty can
change the genesis root before it changes anyone’s behavior. A live input fork and a
policy rerun are distinct operations.

| Gesture | Execution | Honest label |
| --- | --- | --- |
| Send a different message at a historical cut | Existing live child mechanism where supported | Input fork |
| Change recency penalty | Fresh isolated host with a new genesis policy and the same recorded batches | Policy rerun from start |
| Change a collision predicate | RFC 0018 evaluator and recorded control tape at its supported boundary | Rule intervention |
| Inspect a recovered archive | Read-only reconstruction until sufficient inputs and a compatible runner exist | Replay only |

A parameter change leaves the evaluator artifact unchanged. Record policy identity
separately from contract identity. If a future control changes executable law, bind
the changed artifact and its compatibility requirements too.

### The smallest working implementation

1. Capture the first 16 [wallet batches](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/fixtures.rs) once. Retain the original order,
   identities, bid values, pass, message text, times and jitter. Derive a canonical
   input digest covering every field. Never regenerate the tape from the edited run.
2. Establish A under the default policy. Create a fresh B with the same room and
   participants and only `recency_penalty_tenths` replaced. Thread the policy through
   both the subject and trusted host paths. Replace the rehearsal helper’s fixture
   lookup with a bounded supplied-batch entry point. Keep the existing default wrapper.
3. Execute the batches through the real award path. Recompute the award from pre-state,
   compare the ticketed lease and derive B’s own focus from B’s award. Do not copy
   the original winner, director observation or pointer into B. Detect any mismatch
   between the interactive projection and the trusted execution.
4. Compare policy, input tape, first changed evaluation, first changed award and first
   changed root separately. Align the third award by round and batch identity. Record
   the actual earliest difference, including earlier rounds if they differ.
5. Stop at the award. A later Codex completion is bound to Codex’s lease. Never give it
   to Agy. Continuing past a changed request requires compatible recorded input or a
   new declared intervention. Mark the missing continuation explicitly.
6. Keep previews ephemeral. **Keep this run** saves the reference to A, change,
   policy and tape identities, B’s evidence and the comparison. It never changes A.
   Reopen in a fresh reader and repeat the comparison before marking it verified.

### The slider is an executable specification

Use the fixture’s integer scale from 0 through 20. Agy’s raw score is 95, Codex’s
is 88, Local passes and only Agy is recent. The third-round threshold is 85.

| Penalty | Agy adjusted | Qualification | Award and reason |
| --- | ---: | --- | --- |
| 20 | 75 | Below | Codex alone qualifies |
| 11 | 84 | Below | Codex alone qualifies |
| 10 | 85 | Meets | Codex has the higher score |
| 8 | 87 | Meets | Codex has the higher score |
| 7 | 88 | Meets | Agy wins the seat tie |
| 6 | 89 | Meets | Agy has the higher score |
| 0 | 95 | Meets | Agy has the higher score |

Check all 21 values against an independent oracle and the actual engine. This table
is an expectation, never a lookup table for the viewer. Change the participants’
seat order in a separate control. It must change the tied result without changing
eligibility. Perturb the recorded bid in another fixture to move both breakpoints.
This catches commentary keyed to the original numbers.

### Keep the feedback loop immediate

Run evaluations off the rendering thread. Give each request a generation, baseline
ID, tape ID, engine profile and edit digest. Accept results only for the active request.
Coalesce rapid slider events and cache completed runs. Undo restores an identified
result. A failed evaluation leaves the last valid pair labeled with its actual values.

Target p95 under 100 ms from a settled change to an evaluated decision and under one
60 Hz frame for a warm seek. Measure 100 edits and 100 seeks on a named reference
machine, separately reporting cold startup, cache hits, misses, cancellations and errors.
If full evidence verification takes longer, show **Evaluated · verification pending**.
A local arithmetic preview may move score markers but cannot award a lease or claim a
verified branch. Failure withdraws the affected claim and exposes the discrepancy.

## Imported reports and independent verification

Do not weaken [compatibility checks](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/verifier/check_compatibility.rs). They compare
the supplied floor policy and genesis roots with externally expected values. B should
fail under A’s unchanged policy. The independent reader takes trusted A, the user’s
explicit delta and the approved local evaluator. It derives the expected B policy and
genesis itself, then verifies B’s history, award, director parent and comparison.
It must never accept B’s own self-declared expectations as authority.

Prove whether the existing portable bundle preserves every input required by the
supplied-batch path. Test with a non-default bid and the built-in wallet constructor
disabled. If any observation, timing or identity is unavailable, return **Missing replay
input** and add a versioned RFC 0018 capture adapter. Never fill a gap from the demo
fixture. Imported reports remain read-only. Re-execution uses a separate local host
with external effects disabled. No Echo writer-resume change is required for that design.

## Second domain and stopping rules

For the ball-through-wall case, start from the violated invariant. Follow the ball
into the pre-step position, incoming velocity, candidate endpoint and failed comparison.
Select the far-bound check and remove it. Keep the recorded controls fixed. A and B
must agree up to contact. Scrubbing backward reunites the two paths. The physics
provider supplies contact geometry and arithmetic. The same player handles claims,
camera ownership, seeking, stale work and paired inspection. If the player needs to
know what a bid or a wall is, revise the extension boundary.

## Delivery gates

Each gate requires named tests, a revision and retained results. The proposed changes
can land on the experiment branch or after #140 merges. This document is independent.

| Gate | Implementation and decisive test |
| --- | --- |
| G0 · Coordinates | Resolve #141 for the supported queries. Reject unknown lines and conflicting cuts. Distinguish c18 from c19 even when the state root agrees. |
| G1 · Why | Implement the award provider. Prove every displayed operand from c15 and c16. Change a cited value, remove a slot and forge a commentary result. Each affected claim must fail visibly. |
| G2 · What If | In parallel with G1, run the 21-value Rust matrix with the original tape. Verify no-op parity, threshold and tie edges, seat reversal, changed bids, original immutability and no continuation under the wrong lease. |
| G3 · Interaction | Join G1 and G2. Seek in random order and compare with forward playback. Race slow and fast edits. Preserve Free Camera, keyboard use, reduced motion and guided stage visibility. Assert no application writes during navigation. |
| G4 · Handoff | Open a non-default capture offline in a fresh instance. Re-execute independently, reject an undeclared second policy edit and an A focus on B. Verify saved results after restart. |
| G5 · Generality | Exercise the collision provider without adding domain conditions to the player. Measure latency and have a second developer explain and change an unfamiliar result. |

Stop the public demo at the highest supported claim. A verified historical explanation
can ship without imported intervention. A local policy rerun can ship without portable
continuation. Neither earns an imported fork badge. A rehearsed animation cannot stand
in for an evaluated result.

### Colophon

James Ross defined cinematic debugging as a camera that follows the computation with
application-authored commentary. Codex drafted this proposal after reviewing PR #140
and checking the slider arithmetic independently. Runtime behavior, browser timings
and imported alternative execution remain to be demonstrated.
