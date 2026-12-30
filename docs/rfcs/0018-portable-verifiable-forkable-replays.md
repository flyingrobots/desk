---
title: "RFC 0018 · Portable, Verifiable, Forkable Replays"
summary: "Turn a QA report into a reproducible failure, an editable alternative history and a regression test."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-20
related: [0011-ambyte-project-files.md, 0008-witnessed-delegation-and-handoff.md]
---

# RFC 0018 · Portable, Verifiable, Forkable Replays

A ball passes through a wall. QA presses **Report bug**. A developer on another machine
opens the attachment, sees the ball pass through the wall at step 31 and inspects the
transition from preceding cut 30 (cursor 30, entry 29). They change one predicate. Two balls
now follow the same path until one bounces and the other sails through. Scrub either
direction. The two worlds stay in sync.

Press **Create regression test** and attach the exported file so the ticket contains the
inputs that broke the game, the rule that failed and a check the next build can run.

> What if every application had a save game? And what if you could attach it to a ticket?

## Decision requested

Adopt this RFC as the experiment plan under `experiments/portable-replay/` and authorize
**Gate G0** (the headless Rust collision fixture and rule intervention on pinned Echo) as the
first implementation step. Implementation code lands in separate pull requests rather than
this RFC pull request. Gates G1–G6 (portable handoff, branching, inspector, browser viewer,
CI regression and public rehearsal) remain conditional on recorded exit evidence and explicit
go/no-go approval at each gate. Propose shared Echo interfaces upstream only after
demonstrating which operations cannot be expressed through the pinned public host. Require
a second consumer ([RFC 0017](https://github.com/flyingrobots/desk/pull/144)) before stabilizing a
general format.

The acceptance test across the full staged experiment is a handoff. A second person receives
only the exported file and a compatible, independently installed viewer. With the sender
offline and no source checkout, they reproduce the failure, change the rule, save the child
and send it back. The sender can verify the relationship without trusting the recipient’s
screen recording.

This is a proposal (`visibility: private` applies to this draft RFC; any G6 external fixture
or report publication requires separate publication review). All new type names, controls,
commands and performance targets below are design choices. No general process snapshot,
arbitrary code hot reload, automatic GitHub posting or universal replay guarantee is assumed.

## The ninety-second demonstration

| Time | What the developer does | What the system must actually do |
| --- | --- | --- |
| 0–15 s | Boost the ball through the wall. Press Report bug. | Seal the run (in the browser Wasm viewer or native Desk capture) and download a real attachment. Keep the failing state visible. |
| 15–30 s | Open that file in a clean viewer on a second machine. | Re-execute from origin without the creator’s cache. Mark the first failing step. |
| 30–45 s | Drag backward to step 31. Select the ball. | Show the transition from cut 30 (cursor 30, entry 29) into step 31: old position, boost, candidate position, wall and predicate with their source steps. Fade unrelated animation. |
| 45–65 s | Delete one comparison in the rule editor while inspecting step 31. | Fork from preceding cut 30 (entry 29), commit the rule edit as its own entry 30 in child B, and re-evaluate step 31 (entry 31 in B) under the new rule. Align A and B by step-to-cut index on one time axis. |
| 65–80 s | Sweep back and forth through impact. Create regression test. | Preserve A. Export child B, invariant and reproducible comparison from the viewer. |
| 80–90 s | Open child B on a phone. Change the boost for step 31. | Fork grandchild C from B’s post-rule-edit cut (entry 30 in B) as a single input edit on top of B’s rule edit, carrying the transitive `C -> B -> A` support closure. Label the changed assumption. |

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
| [Provenance store](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/provenance_store.rs) | `ProvenanceService::replay_worldline_state_at` restores a validated base or checkpoint and applies a suffix. `fork` copies an inclusive prefix and rewrites local parent references. | Supply a valid base, retain patches, bind the original parent separately and establish a runnable child host. Copying history alone does not install a different rule. At `845b5319`, `TrustedRuntimeHost::fork_local_operation_strand_v1` (`trusted_runtime_host/retained_strands.rs`) hard-codes `tip.worldline_tick` (cannot fork historical entry 29), `WorldlineRuntime::fork_strand` (`coordinator.rs`) has no WAL-writing wrapper on `TrustedRuntimeHost`, and neither `rewrite_entry_for_fork` nor `fork_strand` rewrites `tick_receipt` or migrates `receipt_correlations` onto `child_worldline_id`. |
| [Checkpoint and fork tests](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/tests/checkpoint_fork_tests.rs) | Compare full and checkpoint recovery. Test divergent suffixes with an unchanged original. | The divergence fixture copies a prefix manually. Exercise the actual service and a fresh recipient process. |
| [Runtime WAL](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/docs/topics/WAL.md) | Distinguish durable acceptance, pending submissions and decided ticks. Use committed evidence for the export boundary. | The documented checkpoint-publication and topology transaction builders are test-only at this revision. Start at genesis. Do not depend on production checkpoint publication. |
| [Causal anchors](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/causal_anchor.rs) and [retained reading boundary](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/docs/adr/0020-retained-reading-storage-and-proof-boundary.md) | Name an export basis and its support. Preserve separate byte, reading and commitment identities. | Walk and pin dependencies. Check actual availability in a clean store. An export anchor alone cannot establish source authenticity. |
| [Receipt history](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/causal_receipt_history.rs) | Walk bounded pages at a fixed frontier. Carry completeness and obstruction evidence. | Traverse every required page. Unbound or legacy attribution cannot support a complete causal explanation. Add application-level value dependencies. Note that `CausalReceiptHistory` validates `worldline_id` on receipts, which currently conflicts with unrewritten forked prefixes at `845b5319`. |
| [Wasm surface](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-wasm/src/lib.rs) | Existing intent dispatch and observations provide host patterns. | Bind a dedicated deterministic simulation and a separate reader. The editor ABI does not supply a game. |

[Desk PR #140](https://github.com/flyingrobots/desk/pull/140) (merged into `main` at
`d93cccd3` with inspected commit `11c8e061` unchanged) provides the closest precedent: its
[manifest](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/portable_bundle/bundle_manifest.rs),
[external policy](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/verifier/trusted_policy.rs),
[cold chat re-execution](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/verifier/check_chat_reexec.rs)
and portable bundle tests (`portable_bundle_tests.rs`, which already pin that writer
resumption on a WAL-restored `TrustedRuntimeHost` fails closed with
`RuntimeError::AdmissionCoverageUnestablished` because
`WorldlineRuntime::attest_complete_witnessed_submissions` is `pub(crate)`).
Reuse the separation between envelope, recovery and domain checks. The chat award law,
participant seeds and director configuration belong to that profile. Do not modify or
silently extend `experiments/group-chat-graph-model`’s chat bundle format;
`experiments/portable-replay/` is not required to decode PR #140 chat bundles for Gates G0–G6.

### The cut that can ruin the demo

Use typed coordinates. In the provenance API, cursor C means entries in [0, C) have
been applied. The fork argument is the **inclusive** last entry. Given exactly one
committed entry per simulation step and no setup entries, the first 30 steps give:

| Question | Answer |
| --- | --- |
| Which state should I inspect? | Cursor 30 |
| Which entry should I pass to fork? | Entry 29 |
| Which transition should I re-evaluate? | Entry 30, simulation step 31 |

At cursor zero create a fresh genesis instance. Never subtract from zero. An admitted rule
edit is committed as its own Echo entry immediately after cut 30 (entry 30 in child B,
shifting simulation step 31 to entry 31 in B, giving 37 committed entries in B vs 36 in A).
This lets a grandchild C fork from B’s post-rule-edit cut (entry 30 in B) with a single
input edit while preserving B’s rule edit. Real bootstrap, administrative, rule-edit or
rejected work invalidates a 1:1 entry-to-step mapping. Record an explicit step-to-cut index,
resolve the actual entry from it, and align synchronized scrubbing across A, B and C via the
step-to-cut index rather than raw entry indices. Reject a missing cut, wrong line,
out-of-range cursor or split transaction. Test empty, first, middle and tip cuts.

## A falsifiable collision fixture

Simulate the horizontal axis with checked signed 64-bit integers (`i64`, transported
canonically across the Wasm/JS boundary via `BigInt` or exact 64-bit integers rather than
lossy 53-bit `Number`). Reject arithmetic overflow deterministically with an explicit
`Arithmetic overflow` status; never wrap or saturate. Draw a circle of radius 2
at a fixed height. The wall spans x = 108 through 110. Contact from the left occurs at
center x = 106 (`near = 106`) and the far contact boundary is 112 (`far = 112`). The ball
starts at x = 10 with velocity +3. Advance one logical step per recorded command. Display
speed is independent.

Steps 1–30 coast. At step 31 apply a +11 impulse before integration. Coast through
step 36. There is one wall and no left boundary. The first version accepts only a
left-side approach, positive impact velocity and at most one impact per step.
The host-side left-approach guard is `x <= near && v_in > 0` (inclusive of exact contact
`x == 106`), and the allowed-side invariant is `x <= near` (`x <= 106`). Apply collision
logic only when `x <= near && v_in > 0`. Moving away is free.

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
the center remains on the allowed side (`x <= near`, i.e., `x <= 106`) after every step.
Independently verify position and velocity without calling the edited predicate. Use a
one-unit-at-a-time stepping oracle — checking contact (`pos == near && dir > 0`) **both
before and after** each unit move so it handles both exact-contact arrivals (`x + v == 106`)
and exact-contact departures (`x == 106, v > 0`) — as the bounded G0 calibration reference
over the test matrix. For runtime verification over arbitrary checked-`i64` / `BigInt`
inputs (Step 4, browser viewer and CI), run an equivalent `O(1)` independent
piecewise-linear collision oracle using checked `i64` arithmetic (testing
`x <= near && v_in > 0 && candidate >= near` with checked reflection `2 * near - candidate`
and `-v_in`, handling `v_in = i64::MIN` without signed `.abs()` overflow and rejecting
arithmetic overflow deterministically) that is proven equivalent to the unit-step reference
across G0’s bounded matrix; never run an unbounded `O(|v_in|)` stepping loop on untrusted
attachments. Record the first violation even if the ball later returns.

The initial JavaScript check enumerated `x = 0…105` and incoming displacement `0…32`
(3,498 pairs: A disagreed on 325, B on 0). Because `x = 106` is a reachable exact-contact
state, G0 must extend the bounded Rust arithmetic test to `x = 0…106` and incoming
displacement `0…32` (3,531 pairs, confirming zero disagreements for B and the A disagreement
count including `x = 106` during G0 execution) and include a two-step exact-contact arrival
followed by a positive boost (`step 31 boost = +3 -> (106, -6)`, `step 32 boost = +10 ->
(102, -4)`), alongside one unit past the far boundary, motion away and checked-`i64`
overflow rejection. Zero is a stationary control.
This is a deliberately narrow swept collision example. Diagonal trajectories, moving
walls, multiple contacts and a general physics engine are out of scope.

### Make the edit real

Build a small typed expression editor for the hit predicate. Its v1 grammar accepts only:

- the three named `i64` identifiers `candidate`, `near` and `far` (no integer literals in v1),
- comparison operators `<`, `<=`, `==`, `!=`, `>=` and `>`,
- logical conjunction `&&` (no `||` or `!` in v1), and
- parentheses `(` `)` for grouping.

Parse to a bounded canonical syntax tree. Display the normalized edit. Reject unknown
identifiers, unsupported syntax and excessive depth. Preserve the last good branch with a
visible stale marker on error. The host contains a fixed audited evaluator. The rule tree is
versioned data committed to the application state as its own Echo entry after the cut. An
admitted edit changes that tree before the next simulation step. No uploaded source, dynamic
libraries or arbitrary Wasm execute.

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
raw WARP representation. The GitHub adapter may wrap the unchanged bytes in a single-entry
`.zip` for attachment. Both the offline checker and browser viewer accept raw `.replay.cbor`
files and may directly unwrap a single-entry `.zip`, bounding the **decompressed** CBOR
payload to the profile limit (8 MiB for the ball demo) and rejecting multi-entry archives,
nested archives, zip bombs and path traversal. Manual download and attach is sufficient.
No GitHub token belongs in the viewer.

| Record | Minimum contents |
| --- | --- |
| Manifest | Format, profile, capabilities requested, capture interval, disclosure class, root object IDs and dependency inventory |
| Runtime | Echo revision, app and rule identities, evaluator and schema versions, relevant feature flags, arithmetic profile and permitted target builds |
| Basis | App, session, worldline, genesis or checkpoint reference, frontier, commit, state root and recovery support |
| Ingress | Ordered commands, nondeterministic observations, admission dispositions and release points |
| Evidence | Committed WAL material, receipt coordinates, step-to-cut index, patch references where needed and expected per-step semantic values |
| Explanation | Entity and field IDs, input origins, rule revision, operation IDs, read versions, computed values and write versions |
| Intervention | Topology discriminant (`parent_continuation` for `A -> B` or `sibling_pair` for common-parent pairs like RFC 0017), immediate parent bundle ID and exact source cut, optional `baseline_suffix_ref` (`original_suffix_id` in `sibling_pair` profiles), child worldline/branch identity (distinct from content-addressed `bundle ID`), optional content-addressed `ParentWitness` (required for **Re-executed branch**), expected old value, typed replacement, change class and suffix input policy |
| Regression | Scenario interval, invariant identity, expected baseline failure, comparison scope and candidate evidence references |
| Objects | Typed content IDs, lengths, canonical bytes and transitive references, including actual assets needed for offline replay |

Specify integer field tags, fixed digest domains, lengths, ordering, required fields and
test vectors before freezing v1. Use the existing Echo identity types where applicable.
Hash canonical record bodies without self IDs. Derive the bundle ID over the manifest
including sorted object identities and lengths (so `Intervention` and its `ParentWitness`
are bound inside `bundle ID`, while any external endorsement stays separate outside the
manifest hash). No child ID participates in its own parent. Reject duplicates, ambiguous
encodings, dangling references, cycles in the dependency index and unknown required features.

A portable child must carry its transitive parent support closure — including enough
original material to replay every ancestor hop (`B` and `A` for a grandchild `C -> B -> A`).
Each hop carries one `Intervention` against its immediate parent bundle ID and exact cut.
A thin link to a remote parent is explicitly a dependent reference. The receiver can
reconstruct a portable export from it only after resolving and checking every missing object.
The initial viewer ships the approved runtime separately. Portability means no sender-local
dependencies under a named compatible runtime. An unavailable runtime yields inspection only
where independently supported.

### Trust and disclosure

Treat an attachment as data. The reader accepts only locally installed, allowlisted
profiles. For the ball-demo profile cap raw (and `.zip`-decompressed) input at 8 MiB,
4,096 objects, depth 32, 256 logical steps and 64 predicate nodes, and require `O(1)`
per-step evaluator and oracle work so total decoded work is strictly `O(steps)` even on
adversarial `i64` inputs (any profile that uses a literal unit-stepping loop at runtime must
declare and enforce an explicit per-step `|v_in|` magnitude cap before looping); this 8 MiB
cap is a ball-demo profile limit rather than a global `ReplayBundleV1` ceiling (allowing
audio profiles such as RFC 0017 to declare their own bounded limits). Check lengths before
allocation and bound total decoded work. Run evaluation in a cancellable worker without
filesystem, network, process, credential or effect capabilities. Do not fetch missing URLs.
Render labels as text.

The first public fixture contains synthetic state only. Preview the disclosure inventory
before export. Private adapters exclude credentials, host paths, chat and unrelated
project data by default. If redaction removes required input, downgrade the claim or
produce a separately identified synthetic reproduction. Never claim original replay for
a substituted input. A shared link requires a distinct publication action.

A recipient can verify that a supplied run is internally reproducible without knowing
who captured it. To establish identity with the filed report, supply an expected digest
or trusted tip independently of the file (via an explicit CLI flag or viewer trust-anchor
field, for example from a trusted issue record).
An author-controlled file and matching author-controlled digest alone cannot prove the
event occurred on a particular machine. Keep source attribution separate from execution.

## Recipient algorithm

1. Decode within limits (unwrapping a single-entry `.zip` safely if present), inventory the
   closure and select compatible local profiles. Compare any externally supplied trust
   anchor. Keep errors scoped to the affected claims.
2. Restore committed history read-only. Validate frame order, committed boundaries,
   receipt parents and basis. Resolve each displayed cut against its worldline.
3. Start a second isolated host from the trusted profile and declared genesis. On a
   same-build replay, initialize the isolated host with the bundle’s declared `WorldlineId`
   and genesis/basis identity (mirroring PR #140’s `restore_host.rs` pattern) and assert
   exact outcome, receipt and state-root equality — never minting a fresh `WorldlineId` that
   silently downgrades same-build verification to projection-only checks. Submit only
   ingress. Never install the supplied poststates as computed results. Record the first
   divergence with expected and actual values. An incomplete suffix cannot pass.
4. Run the independent invariant over every step. A successfully reproduced bug shows
   **Replay matched** and **Wall crossed at step 31** together. This is success for
   reproduction and failure for the application.
5. For a child (or multi-hop grandchild `C -> B -> A`), recursively resolve each immediate
   parent by its full coordinate and `parent_bundle_id`. For each hop, verify the unchanged
   prefix: for a **Re-executed branch**, separate (a) **manifest and bundle record binding**
   (valid across both same-build and cross-build native Rust ↔ Wasm verification) —
   validating that the manifest-hashed `ParentWitness` matches the resolved parent bundle’s
   declared `parent_bundle_id`, `parent_worldline_id`, `parent_cut_entry`,
   `parent_cut_commit_hash`, `parent_cut_state_root` and `prefix_ingress_digest`, and
   replaying the parent’s exact genesis, rule revision and ordered admitted prefix stream
   through `parent_cut_entry` (never relying on cut-30 semantic projection alone) — from
   (b) **locally recomputed Echo commit/state-root equality** against `ParentWitness`, which
   is asserted on same-build replays (and on cross-target replays only once bit-for-bit Echo
   parity is separately measured and claimed); on explicitly declared cross-build comparisons
   (such as native Rust vs Wasm before root parity is claimed), assert canonical
   simulation-value equality across the replayed prefix and suffix while keeping the
   bundle-recorded `ParentWitness` identity check intact. Recompute the single permitted tree
   edit or input edit, re-run the suffix and validate its commitments. Reject any single hop
   that combines rule and input edits or adds an unpermitted edit, even with consistent
   outputs.
6. Return structured results for `integrity`, `source binding`, `reconstruction`,
   `execution`, `explanation coverage`, `intervention` and `invariant`. Each channel reports
   a canonical status (`PASS`, `PARTIAL`, `MISMATCH`, `UNVERIFIED`, `BLOCKED`,
   `NOT_APPLICABLE`), a reason and the first relevant coordinate. Map `Arithmetic overflow`
   and `Input required` to `execution: BLOCKED` (with explicit reason codes), an expected
   baseline wall crossing on A to `execution: PASS` with `invariant: MISMATCH` (distinguished
   from an unexpected candidate failure by `Regression`), and an omitted external trust
   anchor to `source binding: UNVERIFIED` (reserving `NOT_APPLICABLE` for channels
   inapplicable to the bundle class, such as `intervention` on a root run A). Run all
   independent checks. Mark blocked dependents explicitly.

Compare state under a named canonical-value projection strictly for explicitly declared
cross-worldline or cross-build comparisons (including native Rust vs Wasm builds from the
same commit, which are treated as distinct target builds compared on canonical simulation
values unless bit-for-bit Echo state-root/receipt parity across targets is separately
measured and claimed). The child has a different identity and commit sequence because of the
edit. Do not demand identical commit hashes across worlds. Compare the prefix in the source
coordinate system and compare the child’s rewritten references under the declared mapping.
Record first input, rule, state and invariant differences separately. A same-build mismatch
must never be hidden by switching to a weaker projection.

### Fork mechanics and fallback

On pinned Echo `845b5319` and Desk `main` (`d93cccd3`), four inspectable constraints prevent
native non-tip durable continuation:

1. `TrustedRuntimeHost::fork_local_operation_strand_v1`
   (`crates/warp-core/src/trusted_runtime_host/retained_strands.rs`) hard-codes
   `tip.worldline_tick` and cannot fork historical entry 29 of a 36-entry run.
2. `WorldlineRuntime::fork_strand` (`crates/warp-core/src/coordinator.rs`) supports non-tip
   `fork_tick` but has no WAL-writing wrapper on `TrustedRuntimeHost` (calling it through
   `into_parts()`/`runtime_mut()` bypasses WAL durability).
3. Merged Desk PR #140 (`portable_bundle_tests.rs`) already pinned that recipient writer
   resumption on a WAL-restored `TrustedRuntimeHost` fails closed with
   `RuntimeError::AdmissionCoverageUnestablished` (`WorldlineRuntime::attest_complete_witnessed_submissions`
   is `pub(crate)`).
4. `rewrite_entry_for_fork` (`provenance_store.rs`) and `fork_strand` (`coordinator.rs`) do
   not rewrite `tick_receipt` or migrate `receipt_correlations` onto `child_worldline_id`,
   conflicting with `CausalReceiptHistory`’s `worldline_id` checks.

Gate G2 therefore baselines on **Re-executed branch** for pinned Echo `845b5319` rather than
treating native continuation as an open G2 experiment, and records those four constraints as
the concrete upstream Echo gap checklist (accompanied by the smallest failing two-lineage
recovery fixture). Do not mutate a live host’s backing store behind its scheduler.

To construct a **Re-executed branch**, start a second isolated host at genesis, replay the
resolved parent’s declared genesis, initial rule revision and exact ordered admitted prefix
stream through the named cut (including any mid-prefix committed rule-edit entries, such as
entry 30 in child B when forking grandchild C, never relying on cut-30 semantic-projection
equality alone), and then either admit a rule edit as its own committed entry before the next
simulation action (37 entries in B) or substitute the edited command at the target simulation
step for an input edit (37 entries in C). Seal a content-addressed `ParentWitness` binding
the resolved immediate parent bundle’s recorded `parent_bundle_id`, `parent_worldline_id`,
`parent_cut_entry`, `parent_cut_commit_hash`, `parent_cut_state_root` and
`prefix_ingress_digest` (covering that complete ordered admitted prefix stream through
`parent_cut_entry`) **inside the child’s `Intervention` record and `Manifest` hash** (outside
Echo’s native child WAL, not outside the bundle’s content-addressed manifest) — enabling
cross-build verifiers to validate parent identity without claiming unmeasured cross-target
Echo root parity — and label it **Re-executed branch**. Withhold the claim of a native Echo
continuation until Echo can bind and recover that parent natively.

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
comparison returned false. Distinguish missing field evidence (**Partial explanation**,
status `PARTIAL`) from contradictory or tampered explanation values (**Explanation mismatch /
Tampered**, status `MISMATCH`).
An unrelated decorative spinner must never enter the slice. Find the earliest failure
by scanning the bounded trace, since violations need not be monotonic.

## Turn the ticket into a regression

Export an immutable original fixture, profile, input tape and independently reviewed
invariant. A generated test references an installed runner and declarative data only.
CI runs two lanes with fresh state and disabled effects using a **declarative rule-tree
baseline** model for the G5 ball fixture:

- **Baseline** executes the installed runner against the fixture’s immutable buggy rule tree
  (stored as declarative data inside the fixture) on the unchanged input tape, proving the
  fixture and invariant still detect step-31 failure even after the collision fix lands on
  `main`. Disclose explicitly that this data-level Baseline validates rule-tree regressions
  rather than arbitrary non-tree Rust code bugs; a schema bump requires explicit reviewed
  fixture re-anchoring or retirement rather than silent skipping. A missing failure,
  incomplete replay or incompatible profile invalidates the fixture.
- **Candidate** runs the actual candidate product build’s compiled default rule from genesis
  on the unchanged tape. Require full coverage, oracle agreement and zero violations.
  Shortening the run or weakening the invariant fails.

Emit a comparison receipt binding the original ID, candidate build, input digest,
invariant version, covered range, first divergence and result. A future Axio adapter
can evaluate it. The claim is limited to this scenario and any named additional test
matrix. A green fixture cannot establish global collision correctness.

## The flight handoff

A developer bookmarks a verified cut, selected entity, active invariant, annotations and
an uncommitted hypothesis. **Workspace overlays are deferred post-G6**; when introduced,
they live in an optional non-simulation sidecar excluded from simulation hashes so opening
the overlay preserves conflicting hypotheses as siblings and never merges them.

The ball profile supports continuation only at settled step boundaries with an empty
pending queue. A general resumable profile additionally needs scheduler and timer state,
pending submissions and result correlations, random stream position, compatible tool
and asset revisions, explicit handling of outstanding effects and fresh local grants.
If an effect may already have happened, require reconciliation before continuing.
With missing continuation evidence offer replay and disable live resume. Do not serialize
an OS process, a model’s hidden state or the sender’s credentials.

## Delivery gates

Each gate requires executable evidence. Record the revision, build profile, commands,
fixture IDs, results and any missing observations. Implementation code lands in separate
PRs; this RFC authorizes **Gate G0** first, and advancing past G0 requires recorded exit
evidence and explicit maintainer authorization for each subsequent gate.

| Gate | Depends on | Exit evidence |
| --- | --- | --- |
| G0 · Two runs | None | Headless Rust fixture on the pinned Echo host. Run A, discard the host, re-execute from inputs and change the predicate on a fresh run. Check step 31, the extended 3,531-pair oracle matrix (`x = 0…106, d = 0…32`) confirming equivalence between the unit-step reference and the `O(1)` runtime oracle, the two-step exact-contact arrival + positive-boost test, non-overflowing large-boost (`i64::MAX / 2`) and `v_in = i64::MIN` termination without panic, checked-`i64` overflow rejection and cursor conversion. |
| G1 · Handoff | G0 | Export from committed evidence (including single-entry `.zip` safety bounds). A second process with an empty store, declared `WorldlineId` restoration and network disabled reproduces A solely from the file and approved runtime. Record every external access. |
| G2 · Branch | G1 | Baselined on **Re-executed branch** for Echo `845b5319` with manifest-hashed `ParentWitness`. Child export reopens independently; parent survives unchanged; verify single edit and 2-hop chained `C -> B -> A` verification; reject single-hop double edits and substituted parents; publish the four-item upstream Echo gap fixture. |
| G3 · Inspector | G0 | Recompute the field trace headlessly. Query the ball entity via the inspector API, exclude the spinner, identify the failed comparison and distinguish **Partial explanation** (`PARTIAL`) from tampered **Explanation mismatch** (`MISMATCH`). |
| G4 · Browser | G2, G3 | Native producer and Wasm reader agree on canonical simulation values. Demonstrate pointer-click ball inspection, synchronized step-to-cut seek, a live expression edit, verifiable child-bundle and regression export from the browser/Wasm viewer, and a 2-hop chained boost change (`C -> B -> A`) on another device. |
| G5 · Regression | G2 | Declarative rule-tree Baseline fails at step 31, compiled Candidate passes, and a G5 calibration run with a deliberately reverted candidate (temporary revert or mutant check, not a permanent failing commit on `main`) fails again. Export the comparison receipt. |
| G6 · Public rehearsal | G4, G5 | A second person completes the ninety-second sequence from a newly generated report (after separate publication review). A returned child verifies offline. Publish measured results before claiming portability. |

Render cached, validated projections while scrubbing. Never re-execute a network request
on pointer movement. Key caches by bundle, branch, profile and cut. Cancel obsolete
evaluations and reject late results by generation. Measure 100 seeks and 100 edits (excluding
no failed samples) as non-blocking G6 benchmark targets — aiming for warm seek within one
60 Hz frame and warm branch update under 100 ms at p95 on a named reference laptop — and
report cold import, peak memory, bundle size, browser versions and mobile timings separately.
If computation lags, show the last verified result and an explicit pending indicator.

### Required negative controls

| Intervention in the test harness | Gate | Expected result |
| --- | --- | --- |
| Drop an ingress item, duplicate a step or truncate a committed suffix | G0, G1 | Incomplete or mismatched execution at the first affected coordinate |
| Apply recorded patches while disabling the collision rule | G0, G1 | Reconstruction may pass. Independent execution must fail. |
| Fork at entry 30 instead of 29 in the simple fixture | G0, G2 | Parent already includes the failing step. Reject the claimed cut (in G0 via cursor-to-entry conversion and cut-precedence checks without requiring native Echo `fork`; in G2 via `ParentWitness` validation). |
| Substitute a different parent with identical projected values (e.g., distinct prefix boosts reaching `(100, +3)` at cut 30) | G2 | Parent binding fails against `ParentWitness` even if both cut-30 projections match. |
| Change the boost as well as the predicate in a single hop and recompute every output | G2 | Child is internally consistent. Single-edit verification fails (`C -> B -> A` requires two separate hops). |
| Tamper with the explanation alone or omit a receipt page | G3 | Distinct statuses: **Explanation mismatch / Tampered** (`MISMATCH`) vs **Partial explanation** (`PARTIAL`). Preserve independent results. |
| Remove the renderer, an asset or the external trust anchor | G1, G4 | Distinct runtime, closure or attribution status. No silent download. |
| Replay with mock email, deployment and payment sinks; attempt resume with historical grant | Post-G6 (first side-effecting / resumable profile) | Zero external effects. A historical grant cannot enable resume. Out of scope for the G0–G6 pure-input ball profile. |
| Seek rapidly while two edits finish in reverse order | G4 | Only the latest branch can replace the displayed result. |
| Freeze the ball, remove the wall or skip the last step to pass CI | G5 | Oracle, immutable fixture or coverage check fails. |

### Scope and stopping rules

If a clean second host cannot reproduce A, stop and preserve the earliest divergent
transition. If native and Wasm execution differ on canonical simulation values, publish the
mismatch and narrow the supported runtime matrix. If only playback works, call it playback.
No prerecorded choice may substitute for a new branch. Keep GitHub automation, hosted
sharing, arbitrary Rust editing, general-purpose checkpoints and cross-application
standardization off the critical path.

Use the [bar-16 jam](https://github.com/flyingrobots/desk/issues/142)
([RFC 0017](https://github.com/flyingrobots/desk/pull/144)) as the second consumer. Share closure
validation, parent binding, intervention accounting (via the `parent_continuation` vs
`sibling_pair` topology discriminant and optional `baseline_suffix_ref` / `original_suffix_id`)
and offline reporting. Keep audio frames, mixer continuity, profile-specific size limits and
listening criteria in the music profile. If the two domains cannot share a field without
weakening its meaning, keep it local.

### Colophon

James Ross proposed sharing a QA failure as an executable ticket and handing an unfinished
investigation to a coworker. Codex drafted the experiment and reviewed the linked sources.
The arithmetic matrix was checked independently in JavaScript. Echo execution, browser
performance, live continuation and the cross-machine rehearsal remain unverified.
