---
title: "RFC 0014 · Portable, Verifiable, Forkable Replays"
summary: "Turn a QA report into a reproducible failure, an editable alternative history and a regression test."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-20
related: [0011-ambyte-project-files.md, 0008-witnessed-delegation-and-handoff.md]
---

# RFC 0014 · Portable, Verifiable, Forkable Replays

A ball passes through a wall. QA presses **Report bug**. A developer on another machine
opens the attachment, sees the ball pass through the wall and drags it back to the instant
before impact. They change one predicate. Two balls now follow the same path until one
bounces and the other sails through. Scrub either direction. The two worlds stay in sync.

Press **Create regression test**. The ticket now contains the inputs that broke the game,
the rule that failed and a check the next build can run.

> What if every application had a save game? And what if you could attach it to a ticket?

## Decision requested

Approve a Desk experiment with a Rust application on Echo, an independent offline checker
and a browser viewer. Start with a fixed, instrumented simulation and a portable data file.
Keep the first implementation under `experiments/portable-replay/`. Propose shared Echo
interfaces upstream only after demonstrating which operations cannot be expressed through
the pinned public host. Require a second consumer before stabilizing a general format.

The acceptance test is a handoff. A second person receives only the exported file and a
compatible, independently installed viewer. With the sender offline and no source checkout,
they reproduce the failure, change the rule, save the child and send it back. The sender
can verify the relationship without trusting the recipient’s screen recording.

This is a proposal. All new type names, controls, commands and performance targets below
are design choices. No general process snapshot, arbitrary code hot reload, automatic
GitHub posting or universal replay guarantee is assumed.

## The ninety-second demonstration

| Time | What the developer does | What the system must actually do |
| --- | --- | --- |
| 0–15 s | Boost the ball through the wall. Press Report bug. | Seal the run and download a real attachment. Keep the failing state visible. |
| 15–30 s | Open that file in a clean viewer on a second machine. | Re-execute from origin without the creator’s cache. Mark the first failing step. |
| 30–45 s | Drag backward. Select the ball. | Show the old position, boost, candidate position, wall and predicate with their source steps. Fade unrelated animation. |
| 45–65 s | Delete one comparison in the rule editor. | Evaluate a new rule from the preceding cut. Draw both results on one time axis. |
| 65–80 s | Sweep back and forth through impact. Create regression test. | Preserve A. Export the child, invariant and reproducible comparison. |
| 80–90 s | Open the child on a phone. Change the boost. | Produce a third lineage with a different input. Label the changed assumption. |

No introductory architecture screen. Put **What changed?** next to the playhead.
Show a vertical contact marker and the numeric gap, with keyboard step, jump to failure,
pause and a text equivalent for both paths. Use shape and labels as well as color.
A screenshot or a precomputed second animation cannot pass. Accept a spectator’s boost
value after the viewer has loaded. Recompute the result locally.

## Four operations with different evidence

| Operation | Source of the next state | What successful execution establishes |
| --- | --- | --- |
| Inspect | Recorded commits and retained patches | A historical reading can be reconstructed at a cut. |
| Reproduce | Original law, initial state and recorded external inputs | Independent execution agrees with the recorded run within its declared boundary. |
| Fork | Verified parent cut plus an explicit change | The child follows from that parent under the declared intervention. |
| Resume | Restored continuation plus new authority and live inputs | Someone can do new work from a named point. |

**A recorded patch already contains the result of the old rule.** Applying it again after
editing collision detection preserves the bug. The viewer may use patches to seek. The
alternative future must be computed from inputs. An exported graph alone cannot supply
missing rules, pending work, observations or authorization.

## What Echo provides today

Source baseline [Echo 845b5319](https://github.com/flyingrobots/echo/tree/845b53191fa487233b6e99f51af0c02551cdb06b)
matches [Desk’s draft host](../../experiments/echo-draft/Cargo.toml) and the
[experimental chat kernel](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/Cargo.toml). The links below pin the inspected code.

| Existing evidence | Reuse | Remaining work |
| --- | --- | --- |
| [Provenance store](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/provenance_store.rs) | `ProvenanceService::replay_worldline_state_at` restores a validated base or checkpoint and applies a suffix. `fork` copies an inclusive prefix and rewrites local parent references. | Supply a valid base, retain patches, bind the original parent separately and establish a runnable child host. Copying history alone does not install a different rule. |
| [Checkpoint and fork tests](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/tests/checkpoint_fork_tests.rs) | Compare full and checkpoint recovery. Test divergent suffixes with an unchanged original. | The divergence fixture copies a prefix manually. Exercise the actual service and a fresh recipient process. |
| [Runtime WAL](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/docs/topics/WAL.md) | Distinguish durable acceptance, pending submissions and decided ticks. Use committed evidence for the export boundary. | The documented checkpoint-publication and topology transaction builders are test-only at this revision. Start at genesis. Do not depend on production checkpoint publication. |
| [Causal anchors](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/causal_anchor.rs) and [retained reading boundary](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/docs/adr/0020-retained-reading-storage-and-proof-boundary.md) | Name an export basis and its support. Preserve separate byte, reading and commitment identities. | Walk and pin dependencies. Check actual availability in a clean store. An export anchor alone cannot establish source authenticity. |
| [Receipt history](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/causal_receipt_history.rs) | Walk bounded pages at a fixed frontier. Carry completeness and obstruction evidence. | Traverse every required page. Unbound or legacy attribution cannot support a complete causal explanation. Add application-level value dependencies. |
| [Wasm surface](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-wasm/src/lib.rs) | Existing intent dispatch and observations provide host patterns. | Bind a dedicated deterministic simulation and a separate reader. The editor ABI does not supply a game. |

[Desk PR #140](https://github.com/flyingrobots/desk/pull/140) is an open experiment at
the inspected revision. Its [manifest](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/portable_bundle/bundle_manifest.rs),
[external policy](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/verifier/trusted_policy.rs) and
[cold chat re-execution](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/verifier/check_chat_reexec.rs) are the closest precedent.
Reuse the separation between envelope, recovery and domain checks. The chat award law,
participant seeds and director configuration belong to that profile. Keep its existing
format readable. Do not require that PR to merge or silently extend its schema.

### The cut that can ruin the demo

Use typed coordinates. In the provenance API, cursor C means entries in [0, C) have
been applied. The fork argument is the **inclusive** last entry. Given exactly one
committed entry per simulation step and no setup entries, the first 30 steps give:

| Question | Answer |
| --- | --- |
| Which state should I inspect? | Cursor 30 |
| Which entry should I pass to fork? | Entry 29 |
| Which transition should I re-evaluate? | Entry 30, simulation step 31 |

At cursor zero create a fresh genesis instance. Never subtract from zero. Real bootstrap,
administrative or rejected work can invalidate the one-to-one mapping. Record an explicit
step-to-cut index and resolve the actual entry from it. Reject a missing cut, wrong line,
out-of-range cursor or split transaction. Test empty, first, middle and tip cuts.

## A falsifiable collision fixture

Simulate the horizontal axis with checked signed integers. Draw a circle of radius 2
at a fixed height. The wall spans x = 108 through 110. Contact from the left occurs at
center x = 106 and the far contact boundary is 112. The ball starts at x = 10 with
velocity +3. Advance one logical step per recorded command. Display speed is independent.

Steps 1–30 coast. At step 31 apply a +11 impulse before integration. Coast through
step 36. There is one wall and no left boundary. The first version accepts only a
left-side approach, positive impact velocity and at most one impact per step.
Apply collision logic only for motion toward the wall from the left. Moving away is free.

```diff
- hit = candidate >= near && candidate <= far
+ hit = candidate >= near
```

*Listing 1. The editable clause for a ball starting left of a stationary wall.*

On a hit reflect the remaining distance, using `x_next = 2 * near - candidate`
and `v_next = -v_in`. Otherwise commit the candidate and incoming velocity.
Exact contact reverses velocity. Use the same integrator in both branches.

| Step | Original A | Edited B |
| --- | --- | --- |
| 30 | x = 100, v = +3 | x = 100, v = +3 |
| 31 | x = 114, v = +14 | x = 98, v = −14 |
| 32 | x = 128, v = +14 | x = 84, v = −14 |

The original predicate tests endpoint overlap. A fast ball can finish completely beyond
the wall. A check for overlap at the final position would miss the same bug. Require that
the center remains on the allowed side after every step. Independently advance the ball
one unit at a time, reversing at contact, and compare position and velocity. The oracle
cannot call the edited predicate. Record the first violation even if the ball later returns.

For the bounded arithmetic test enumerate x = 0…105 and incoming displacement 0…32.
Zero is a stationary control. Of 3,498 pairs, A should disagree on 325 and B on zero.
Include exact contact, one unit past the far boundary, motion away and invalid arithmetic.
This is a deliberately narrow swept collision example. Diagonal trajectories, moving
walls, multiple contacts and a general physics engine are out of scope.

### Make the edit real

Build a small typed expression editor for the hit predicate. Accept the three named
integer values, comparisons, conjunction and parentheses. Parse to a bounded canonical
syntax tree. Display the normalized edit. Reject unknown identifiers, unsupported syntax
and excessive depth. Preserve the last good branch with a visible stale marker on error.
The host contains a fixed audited evaluator. The rule tree is versioned data committed
to the application state. An admitted edit changes that tree before the next step.
No uploaded source, dynamic libraries or arbitrary Wasm execute.

This makes changing the predicate a genuine rule intervention without promising Rust
hot reload. Separately run the candidate product build from genesis in CI. A successful
local edit establishes a hypothesis. It cannot certify the eventual source patch.

## Capture before anyone knows there is a bug

An application opts into a replay profile. It owns a deterministic transition function,
a canonical initial state, an ingress adapter, a projection for inspection and a separate
invariant evaluator. Desk supplies capture controls, evidence inspection and sharing.
Echo supplies admission, committed history and reconstruction. Keep the simulation
worldline separate from the viewer’s playhead, selection and camera.

For this fixture retain all 36 steps from genesis. Admit each player action or explicit
coast through a trusted host. Record its sequence, canonical bytes and assigned step.
Record acceptance and outcomes separately. A rejected request may explain what the user
saw even when it produced no state change. Persist the step index only against a decided
boundary. Freeze the export frontier when Report bug is pressed. If work is pending,
wait for a settled cut or offer the last settled cut with a visible gap. Never invent
a completion. A report taken early ends at the captured step.

For longer applications use a bounded rolling window. Keep a verified recovery basis
before the oldest advertised input and pin the required suffix before eviction.
Publish the earliest recoverable cut. If insufficient history survives, offer partial
inspection and identify the gap. Export writes to staging, verifies the closure in
isolation, then publishes atomically. Failure releases temporary pins and leaves the
source untouched. Deduplicate by content and release retained objects only when no
report or child still depends on them.

### What gets replayed

| Boundary | Record | During a fork |
| --- | --- | --- |
| Player controls and logical clock | Ordered, quantized commands and explicit step assignments | Reuse the same tape for a rule-only edit. |
| Randomness | Generator identity and initial state or keyed recorded draws | Reject an unmatched draw unless a new input policy is declared. |
| Model, file or service response | Request identity, occurrence, exact returned value or error and release order | Reuse only when the same request occurs. Never feed an old answer to a different question. |
| Scheduling and timers | Externally visible choices, deadlines and ordered wakeups where needed | Recompute deterministic internal decisions. Stop at an unexplained external choice. |
| External effects | Intent, disposition and observed result | Replay as data. Never repeat the action. |

The ball profile needs only logical steps and player controls. Capture neither hardware
timestamps nor video frames as authoritative state. Every adapter declares its boundary.
If a changed branch produces a request absent from the tape, stop with **Input required**.
A user-supplied answer creates a further recorded intervention. A fresh model call is a
new performance, as in [the jam proposal](https://github.com/flyingrobots/desk/pull/144).

## Portable replay contract

Propose a single canonical CBOR envelope, `ReplayBundleV1`, with a versioned media
identifier. Use `.replay.cbor` during the experiment to avoid conflating the file with a
raw WARP representation. The GitHub adapter may wrap the unchanged bytes in a ZIP for
attachment. Manual download and attach is sufficient. No GitHub token belongs in the viewer.

| Record | Minimum contents |
| --- | --- |
| Manifest | Format, profile, capabilities requested, capture interval, disclosure class, root object IDs and dependency inventory |
| Runtime | Echo revision, app and rule identities, evaluator and schema versions, relevant feature flags, arithmetic profile and permitted target builds |
| Basis | App, session, worldline, genesis or checkpoint reference, frontier, commit, state root and recovery support |
| Ingress | Ordered commands, nondeterministic observations, admission dispositions and release points |
| Evidence | Committed WAL material, receipt coordinates, step-to-cut index, patch references where needed and expected per-step semantic values |
| Explanation | Entity and field IDs, input origins, rule revision, operation IDs, read versions, computed values and write versions |
| Intervention | Parent bundle ID and exact source cut, child identity, expected old value, typed replacement, change class and suffix input policy |
| Regression | Scenario interval, invariant identity, expected baseline failure, comparison scope and candidate evidence references |
| Objects | Typed content IDs, lengths, canonical bytes and transitive references, including actual assets needed for offline replay |

Specify integer field tags, fixed digest domains, lengths, ordering, required fields and
test vectors before freezing v1. Use the existing Echo identity types where applicable.
Hash canonical record bodies without self IDs. Derive the bundle ID over the manifest
including sorted object identities and lengths. Store any external endorsement separately.
No child ID participates in its own parent. Reject duplicates, ambiguous encodings,
dangling references, cycles in the dependency index and unknown required features.

A portable child must carry its parent support closure, including enough original material
to replay A. A thin link to a remote parent is explicitly a dependent reference. The
receiver can reconstruct a portable export from it only after resolving and checking
every missing object. The initial viewer ships the approved runtime separately.
Portability means no sender-local dependencies under a named compatible runtime.
An unavailable runtime yields inspection only where independently supported.

### Trust and disclosure

Treat an attachment as data. The reader accepts only locally installed, allowlisted
profiles. For the demo cap raw input at 8 MiB, 4,096 objects, depth 32, 256 logical
steps and 64 predicate nodes. Check lengths before allocation and bound total decoded
work. Run evaluation in a cancellable worker without filesystem, network, process,
credential or effect capabilities. Do not fetch missing URLs. Render labels as text.

The first public fixture contains synthetic state only. Preview the disclosure inventory
before export. Private adapters exclude credentials, host paths, chat and unrelated
project data by default. If redaction removes required input, downgrade the claim or
produce a separately identified synthetic reproduction. Never claim original replay for
a substituted input. A shared link requires a distinct publication action.

A recipient can verify that a supplied run is internally reproducible without knowing
who captured it. To establish identity with the filed report, obtain an expected digest
or trusted tip independently of the file, for example from a trusted issue record.
An author-controlled file and matching author-controlled digest alone cannot prove the
event occurred on a particular machine. Keep source attribution separate from execution.

## Recipient algorithm

1. Decode within limits, inventory the closure and select compatible local profiles.
   Compare any external anchor. Keep errors scoped to the affected claims.
2. Restore committed history read-only. Validate frame order, committed boundaries,
   receipt parents and basis. Resolve each displayed cut against its worldline.
3. Start a second isolated host from the trusted profile and declared genesis. Submit
   only ingress. Never install the supplied poststates as computed results. Compare
   each outcome, receipt and root where identities match. Record the first divergence
   with expected and actual values. An incomplete suffix cannot pass.
4. Run the independent invariant over every step. A successfully reproduced bug shows
   **Replay matched** and **Wall crossed at step 31** together. This is success for
   reproduction and failure for the application.
5. For a child, resolve the original parent by its full coordinate. Verify the unchanged
   prefix and recompute the exact permitted tree edit or input edit. Re-run the suffix
   and validate its own commitments. Reject any extra edit, even with consistent outputs.
6. Return structured results for integrity, source binding, reconstruction, execution,
   explanation coverage, intervention and invariant. Each has a status, reason and first
   relevant coordinate. Run all independent checks. Mark blocked dependents explicitly.

Compare state under a named projection for different worldlines or builds. The child
has a different identity and may have a different commit sequence because of the edit.
Do not demand identical commit hashes across worlds. Compare the prefix in the source
coordinate system and compare the child’s rewritten references under the declared mapping.
Record first input, rule, state and invariant differences separately. A same-build mismatch
must never be hidden by switching to a weaker projection.

### Fork mechanics and fallback

First prove whether the current host can continue a prefix copied by the provenance
service with a coherent inbox, receipts, authority and durable child history. Test cold
recovery of both lines. Do not mutate a live host’s backing store behind its scheduler.

If the public API cannot do that, start a second isolated host at genesis, execute the
unchanged prefix, compare its semantic projection at the named parent and admit the edit
before the next simulation action. Seal a parent witness outside the run and label it
**Re-executed branch**. This is sufficient for the demo. Withhold the claim of a native
Echo continuation until the host can bind and recover that parent. An upstream request
should include the smallest failing two-lineage recovery fixture.

### Why did the ball move?

At step 31 expose the following value chain. Each arrow must resolve to a concrete
versioned read or local calculation in the recorded evaluation.

```text
x[30] = 100        v[30] = 3        boost[31] = 11
incoming = 14      candidate = 114   near = 106   far = 112
114 >= 106 = true  114 <= 112 = false
hit = false        x[31] = 114       allowed = false
```

*Listing 2. Expected values for the failed step, independent of drawing coordinates.*

Instrument the evaluator to emit this trace and have the reader recompute it. Traverse
last-writer edges backward from the selected field. Use receipt parents for transaction
ancestry. A footprint can identify potential interference but cannot explain which
comparison returned false. Missing field evidence yields **Partial explanation**.
An unrelated decorative spinner must never enter the slice. Find the earliest failure
by scanning the bounded trace, since violations need not be monotonic.

## Turn the ticket into a regression

Export an immutable original fixture, profile, input tape and independently reviewed
invariant. A generated test references an installed runner and declarative data only.
CI runs two lanes with fresh state and disabled effects.

- **Baseline** must reproduce A, including the expected first failure at step 31.
  A missing failure, incomplete replay or incompatible build invalidates the fixture.
- **Candidate** runs the actual candidate from genesis on the unchanged tape. Require
  full coverage, oracle agreement and zero violations. A changed schema needs an
  explicit reviewed mapping. Shortening the run or weakening the invariant fails.

Emit a comparison receipt binding the original ID, candidate build, input digest,
invariant version, covered range, first divergence and result. A future Axio adapter
can evaluate it. The claim is limited to this scenario and any named additional test
matrix. A green fixture cannot establish global collision correctness.

## The flight handoff

A developer bookmarks a verified cut, selected entity, active invariant, annotations and
an uncommitted hypothesis. Keep this workspace overlay outside the simulation. A coworker
can open that exact view offline, reproduce the run and return a child referencing the
original. Preserve conflicting hypotheses as siblings. Opening the file never merges them.

The ball profile supports continuation only at settled step boundaries with an empty
pending queue. A general resumable profile additionally needs scheduler and timer state,
pending submissions and result correlations, random stream position, compatible tool
and asset revisions, explicit handling of outstanding effects and fresh local grants.
If an effect may already have happened, require reconciliation before continuing.
With missing continuation evidence offer replay and disable live resume. Do not serialize
an OS process, a model’s hidden state or the sender’s credentials.

## Delivery gates

Each gate requires executable evidence. Record the revision, build profile, commands,
fixture IDs, results and any missing observations. Keep implementation work separate
from this design decision.

| Gate | Depends on | Exit evidence |
| --- | --- | --- |
| G0 · Two runs | None | Headless Rust fixture on the pinned Echo host. Run A, discard the host, re-execute from inputs and change the predicate on a fresh run. Check step 31, all 3,498 oracle cases and the cursor conversion. |
| G1 · Handoff | G0 | Export from committed evidence. A second process with an empty store and network disabled reproduces A solely from the file and approved runtime. Record every external access. |
| G2 · Branch | G1 | Child export reopens independently. Parent survives unchanged. Verify the single edit, reject a second change, and report whether native continuation or prefix re-execution worked. |
| G3 · Inspector | G0 | Recompute the field trace. Click the ball, exclude the spinner and identify the failed comparison. Handle missing evidence honestly. |
| G4 · Browser | G2, G3 | Native producer and Wasm reader agree on canonical simulation values. Demonstrate synchronized seek, a live expression edit and an unannounced input change on another device. |
| G5 · Regression | G2 | Original fails, candidate passes and a deliberately reverted candidate fails again. Export the comparison receipt. |
| G6 · Public rehearsal | G4, G5 | A second person completes the ninety-second sequence from a newly generated report. A returned child verifies offline. Publish measured results before claiming portability. |

Render cached, validated projections while scrubbing. Never re-execute a network request
on pointer movement. Key caches by bundle, branch, profile and cut. Cancel obsolete
evaluations and reject late results by generation. Target a warm seek within one 60 Hz
frame and a warm branch update under 100 ms at p95 on a named reference laptop. Measure
100 seeks and 100 edits, excluding no failed samples. Report cold import, peak memory,
bundle size, browser versions and mobile timings separately. If computation lags, show
the last verified result and an explicit pending indicator.

### Required negative controls

| Intervention in the test harness | Expected result |
| --- | --- |
| Drop an ingress item, duplicate a step or truncate a committed suffix | Incomplete or mismatched execution at the first affected coordinate |
| Apply recorded patches while disabling the collision rule | Reconstruction may pass. Independent execution must fail. |
| Fork at entry 30 instead of 29 in the simple fixture | Parent already includes the failing step. Reject the claimed cut. |
| Substitute a different parent with identical projected values | Parent binding fails even if both pictures match. |
| Change the boost as well as the predicate and recompute every output | Child is internally consistent. Single-edit verification fails. |
| Tamper with the explanation alone or omit a receipt page | No complete explanation claim. Preserve independent results. |
| Remove the renderer, an asset or the external trust anchor | Distinct runtime, closure or attribution status. No silent download. |
| Replay with mock email, deployment and payment sinks | Zero external effects. A historical grant cannot enable resume. |
| Seek rapidly while two edits finish in reverse order | Only the latest branch can replace the displayed result. |
| Freeze the ball, remove the wall or skip the last step to pass CI | Oracle, immutable fixture or coverage check fails. |

### Scope and stopping rules

If a clean second host cannot reproduce A, stop and preserve the earliest divergent
transition. If native and Wasm execution differ, publish the mismatch and narrow the
supported runtime matrix. If only playback works, call it playback. No prerecorded choice
may substitute for a new branch. Keep GitHub automation, hosted sharing, arbitrary Rust
editing, general-purpose checkpoints and cross-application standardization off the critical path.

Use the [bar-16 jam](https://github.com/flyingrobots/desk/issues/142) as the second
consumer. Share closure validation, parent binding, intervention accounting and offline
reporting. Keep audio frames, mixer continuity and listening criteria in the music profile.
If the two domains cannot share a field without weakening its meaning, keep it local.

### Colophon

James Ross proposed sharing a QA failure as an executable ticket and handing an unfinished
investigation to a coworker. Codex drafted the experiment and reviewed the linked sources.
The arithmetic matrix was checked independently in JavaScript. Echo execution, browser
performance, live continuation and the cross-machine rehearsal remain unverified.
