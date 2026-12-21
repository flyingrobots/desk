---
title: "RFC 0016 · Interactive Patches"
summary: "Review a Git change through reproducible behavior, follow a decision to source, and send a counterexample back to the author."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-20
related: ["flyingrobots/desk#140", "flyingrobots/desk#145", "flyingrobots/desk#146"]
---

# RFC 0016 · Interactive Patches

> Show me what your code changes.

A contributor sends a collision fix. Open it in Desk. The first screen shows two
balls approaching a wall. One passes through. One bounces. Drag the timeline backward
until they meet. Select the first different decision. Desk opens the comparison that
changed, in the exact source blobs used to build both runs.

Now change the velocity. If the fix breaks, send the author that execution with a
comment attached to the failed decision. The author opens your example at the same
instant, publishes another revision and shows what happened to your counterexample.

**The first release targets instrumented Echo applications with a supported replay
profile.** Other patches open in source review. Keep the complete Git diff one action
away, including every changed file for which there is no execution evidence.

## Decision requested

Build a PR-independent exchange and review experiment in Desk. Authorize design work
across Echo, git-warp and Axio. Require separate upstream reviews for implementation.
Start with one real Git change, two independently built executables, one recorded tape
and a reviewer on a second machine. No GitHub account, open pull request or running
author service is required to inspect, challenge or return a revision.

Keep the useful responsibilities of a pull request explicit. A proposal names a
target. People deliberate and authorize. A policy evaluator checks evidence. A
maintainer integrates the exact reviewed result. The first experiment ends with a
local, advisory decision and an optional separately authorized installation into a
disposable Git repository. It grants no production merge or publication authority.

[Portable replays](https://github.com/flyingrobots/desk/pull/145) supply the run
contract. [Cinematic debugging](https://github.com/flyingrobots/desk/pull/146)
supplies the interaction. Both are proposals. This RFC adds the binding to source,
the review conversation, revision succession and the decision about what may land.

## The review surface

| Action | Result | When unavailable |
| --- | --- | --- |
| Watch | Play a named captured scenario with its coverage and evidence status. | Show source and the missing profile or artifact. |
| Compare | Scrub A and B together. Jump to the first changed input, rule evaluation, decision, state or invariant separately. | Expose the unmatched interval. Never align unrelated ticks by position. |
| Why | Traverse checked value dependencies and open the responsible operation in source. | Show the strongest supported attribution and its gap. |
| Challenge | Supply a new input and execute it against both builds. Save even a failed hypothesis. | Keep the question as an unexecuted request. |
| Verify | Independently derive the transitions, comparison and policy receipt. | Identify which claim could not be established. |
| Modify | Try an intervention, then create a real Git revision and regenerate evidence. | Keep the intervention as an experiment. |
| Accept | Record a reviewer’s scoped decision against one immutable revision. | Keep inspection available. Never move a ref as a side effect. |

The opening summary reports observed changes, unchanged cases, regressions, missing
runs and unexercised source. Always name the denominator. Group by scenario and
invariant before showing individual frames. Permit a source-first preference. A
reviewer examining an API, license, dependency or build script may reasonably start there.

## What exists and what has to change

### Echo owns execution evidence

A [tick receipt entry](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/receipt.rs) identifies a canonical
rule family, scope hash, scoped node and disposition. The
[observed executor](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/rule.rs) and footprint machinery give us
a place to instrument reads and effects. These fields alone cannot tell which expression
produced a value. Two versions can share a rule ID. A branch can change a decision
without writing a field. Counting graph nodes cannot establish causal completeness.

[Provenance replay and fork](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/provenance_store.rs) can recover
recorded state and copy a prefix. Reapplying the old patches after changing code
would repeat the old result. Use fresh execution for the candidate. Preserve
[receipt history completeness](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/crates/warp-core/src/causal_receipt_history.rs)
including legacy or obstructed pages. Never upgrade partial attribution to complete.

### Desk has the first viewer and verifier

At [#140](https://github.com/flyingrobots/desk/pull/140), the
[comparison code](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/history.rs) separates input, decision and root divergence.
Its normalized summaries are useful for display. Compare canonical input bytes for
evidence. The [presentation bundle](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/portable_bundle/bundle_manifest.rs) and
[historical anchor check](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/verifier/check_anchor.rs) demonstrate a domain-specific
boundary. A trusted chat tip does not establish a source build, correct fix or approval.
The [recovery test](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/tests/portable_bundle_tests.rs) expects restored writer refusal.
Retain that test. Challenge can start two new isolated hosts without writing to A.

### git-warp owns distributed review history

At [v20 source](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/package.json), the [public API](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/index.ts) and
[getting started guide](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/docs/topics/getting-started.md) support authored intents
and bounded reads. [Staged attachments](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/examples/attachments.mjs) demonstrate
streaming retained bytes. A [retained write receipt](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/src/domain/api/RetainedWriteReceipt.ts)
records publication and custody in that repository. It does not prove peer delivery,
reviewer authority or crash-proof archival retention.

Use git-warp for claims and relationships. Git owns source objects. Echo owns
transitions. A git-warp patch, a Git source change and an Echo tick patch have separate
types and IDs. Never interpret one as another.

### Axio owns independent policy evaluation

The [merge contract](https://github.com/flyingrobots/axio/blob/a612fa42d2b82d4ec1a108b304096b23ba91b49a/crates/axio-core/src/contract.rs) requires a pull request
number in both subject and observation. The [example](https://github.com/flyingrobots/axio/blob/a612fa42d2b82d4ec1a108b304096b23ba91b49a/examples/ci-for-ci-policy/bundle.json)
also binds repository, target, base, head and integration. The
[obligation registry](https://github.com/flyingrobots/axio/blob/a612fa42d2b82d4ec1a108b304096b23ba91b49a/crates/axio-core/src/registry.rs) defines outcome vocabulary.
[Receipt verification](https://github.com/flyingrobots/axio/blob/a612fa42d2b82d4ec1a108b304096b23ba91b49a/crates/axio-core/src/verify.rs) checks the decision against
the supplied inputs. It does not execute either build. Respect the
[offline and shadow-only deployment boundary](https://github.com/flyingrobots/axio/blob/a612fa42d2b82d4ec1a108b304096b23ba91b49a/README.md).

Add a first-class patch subject upstream. Never manufacture PR number zero or disguise
a replay result as a CI badge. A real PR may link to a patch revision through a
provider adapter. It cannot silently change the subject of a prior decision.

## What exactly is being reviewed?

Use a stable proposal ID for discussion and immutable revision IDs for everything
that carries evidence. The following records are proposed, not existing wire types.

| Record | Required binding |
| --- | --- |
| Source revision | Repository identity, Git object format, target ref, exact base B, contributor head H, intended integration commit I, their tree IDs, parent revisions and integration method |
| Build record | Source revision and side, tree, build recipe, complete resolved inputs, toolchain, target, flags, evaluator, executable digest, source index digest and builder provenance |
| Run | Build, scenario, initial state, replay profile, ordered external tape, captured interval, receipt anchors and recoverable evidence closure |
| Comparison | Pair of run IDs, alignment rule, projection, invariant set, first differences, outcomes and uncovered ranges |
| Submission | Revision, build pair, comparison inventory, declared omissions and transitive object manifest |
| Review event | Exact submission, author, typed target, body or attachment, prior event references and authority evidence where required |
| Evaluation | Submission, target observation, policy version, accepted producer set, review basis, comparison reports and evaluation time |

For a fast-forward require I = H. For other cases materialize and retain the proposed
integration commit before review. Compare **B against I**, including conflict resolution.
Offer B-to-H and H-to-I views separately. Do not certify a head-only run for a different
integration. A rebase, squash, changed target or replacement merge commit creates a new
revision. Retain the old one and explain the differences.

Content-address each record under a versioned type domain over canonical body bytes.
No self IDs. Source revision precedes builds, builds precede runs, and submission
precedes reviews. Later evidence creates a successor submission. A decision references
a frozen review basis and is appended after it. Supersession and responses point
backward. This avoids a digest cycle and permits multiple competing revisions.

### One offline exchange

Use a versioned manifest and typed length-delimited objects. Carry a prerequisite-free
Git bundle for the small public fixture, the build inputs allowed for redistribution,
replay objects, source indexes, comparison reports and a portable review snapshot.
A Git bundle can disclose reachable history. Preview the exact disclosure inventory.
Exclude private dependencies, unrelated refs, working files, credentials and developer
paths. Refuse a public export when the required closure cannot safely be disclosed.

Declare **standalone**, **requires named base** or **inspection only**. Check the
claimed level by importing into an empty store with network access disabled and only
the declared local tools available. Never silently consult the author’s cache.
An incremental response names its required parent objects. Allow the recipient to
request a complete response instead. Pin original bytes through the review’s retention
period. Release only unshared references. Identify missing objects after expiry.

Opening a submission parses bounded data only. No checkout hooks, build scripts,
network loads, provider plugins or submitted binaries run on open. Separate playback
of retained projections from execution under an approved local profile. Require
explicit authorization and an isolated, resource-bounded builder for candidate code.
No credentials, external effects or ambient checkout writes. A digest supplied by the
author identifies bytes. Independent source and build verification requires a trusted
external anchor or a local rebuild and an explicit comparison result.

## Click a changed behavior and open the source

This is the highest-risk feature. Prove it before building the full review UI.

### Upstream Echo proposal

1. Give each instrumented rule implementation a build-local ID and each meaningful
   operation a stable logical key. The collision example uses `collision.hit` and
   `collision.hit.far_bound`. A logical key is a correspondence hint across builds.
   Always resolve through the implementation and build actually executed.
2. Emit a build-time source index from rule registration plus explicit operation
   annotations or compiler spans. Map implementation, operation and occurrence to
   repository, tree, raw path, Git blob ID and half-open byte range. Include expansion
   and generator chains where available. Validate spans against exact blob bytes.
   Derive display lines on demand. Use a detached build record to bind index and
   executable digests without embedding a self-referential digest in the binary.
3. Add an opt-in observed evaluation trace. Bind invocation, candidate ordinal,
   scope, rule ID, implementation, operation, read versions, selected operands,
   branch outcome and produced effect IDs. Record evaluated false predicates and
   distinguish short-circuited operations. Bind local computations to their input
   operations. Exclude private raw values unless the disclosure profile permits them.
4. Bind trace identity to the decided candidate and run. Start with a separately
   checked sidecar recomputed during replay. If native commitment is needed, introduce
   a versioned evidence extension with compatibility vectors. Preserve historical
   receipt bytes. Instrumentation on and off must agree on application outcomes.
   Missing or truncated sidecars reduce attribution coverage.
5. In Desk traverse from the first changed field to its writer or changed control
   decision, then to evaluated operations. Resolve each side independently. Intersect
   verified spans with the canonical B-to-I edit ranges. Open both source blobs
   alongside the values at that step. Reverse navigation lists scenarios exercising
   a selected hunk and outcomes that changed.

A source index can lie while its line numbers are valid. Regenerate it from the
reviewed tree in an independent build or require an approved builder’s attestation.
Check operation identities against the executed trace. An unchecked index is a
navigation hint only. Never let a renderer assign itself verified attribution.

| Evidence available | UI claim |
| --- | --- |
| Checked operation trace and source span intersect an edit | Evaluated changed expression |
| Operation traced to unchanged code with a changed upstream input | Unchanged consumer. Show the upstream path. |
| Rule and registration only | Rule location. No expression claim. |
| Deleted operation | Show its original span and deletion. Do not invent a replacement line. |
| Several plausible producers or generated code without an origin | Show candidates or generated span with the unresolved boundary. |
| Missing build binding or mismatched blob | Disable verified jump. Keep full source review available. |

An executed edit need not be the cause. Distinguish **executed**, **on the dependency
path** and **isolated by intervention**. Reserve the last label for a controlled rerun
with the specified change alone. A patch touching several rules may support only a set
of candidate causes. Test a decoy changed line in the same function.

## Compare two programs without borrowing the answer

Freeze exogenous inputs and the scenario contract before collecting candidate outcomes.
Run both from the declared origin in independent hosts. Record clocks, randomness and
external responses at the profile boundary. Match requests by identity and occurrence.
If a new request lacks a recorded answer, stop with **Input required**. Supplying it
creates a distinct experiment. Never replay an external side effect.

Align by stable domain action, occurrence and entity identity. Keep unmatched actions
visible. Report the first changed input, evaluation, disposition, observed value and
invariant separately. Different binaries may have different roots and schedules.
Use exact replay checks within a build and a reviewed semantic projection between
builds. Do not quietly change the comparator after a mismatch.

The verifier reconstructs A and I from trusted inputs, recomputes comparisons and
checks every required case. Its independent scenario inventory comes from reviewer
policy, not the contributor’s gallery. Count missing, incompatible, inconclusive,
unchanged, fixed and newly failing cases separately. Preserve passing controls.
A valid comparison may demonstrate a regression. A faithful replay of a bug is a
successful reproduction and a failed application invariant.

### Challenge, modify and resume

A challenge changes an input on both sides. An intervention changes one rule under
a named evaluator. A modification creates a Git successor. Keep these distinct.
A reviewer can start fresh hosts at genesis, change the input and return a new pair
without mutating the imported archive. A checked prefix is an optimization only when
the changed program is compatible with the entire retained basis.

For true continuation, propose an Echo API that reconstructs submission coverage from
committed evidence, verifies pending work and the exact parent cut, then authorizes
an isolated child with fresh local grants. Keep the restored parent read-only.
Do not expose an unchecked coverage attestation. Test missing acknowledgments,
ambiguous outstanding effects, missing dependencies, revoked grants and restart.
This upstream work need not block fresh execution or source modification.

A successful slider experiment is a hypothesis. To submit it, materialize the source
edit in a separate worktree, create a new commit and rebuild. Verify the actual program
against the original and every retained reviewer challenge. Report disagreement with
the preview. Never transfer the preview’s acceptance to the commit.

## The conversation travels with the patch

Implement a generated review domain on git-warp v20. Use immutable event nodes and
typed edges, with content-addressed attachments for bounded evidence and references
to larger retained objects. A writer publishes through a lane and checks the retained
write receipt. Read at a fixed review basis and require completed, unobstructed reads
before evaluating it. A local write receipt proves neither global visibility nor that
the claimed actor is an authorized reviewer.

| Event | Target and effect |
| --- | --- |
| Comment | Bind submission, comparison, side, worldline, decision, cut, entity, operation and optional blob span. Store the human question separately. |
| Challenge | Attach the new tape, expected property and both observed results. Link the originating question. |
| Response | Cite the challenge and the successor run that addresses it. Preserve the failing run. |
| Disposition | Record accepted, contested, dismissed with reason or withdrawn under the reviewer policy. Never erase an objection. |
| Approval | Bind exact submission, reviewer identity, policy and reviewed basis. A successor requires a fresh decision. |

A returning reviewer opens the original comment at the original cut. Offer a proposed
correspondence on a successor only when supported by evidence. A moved, deleted or
ambiguous operation stays anchored to the old run. Never silently retarget a comment.

Two reviewers may approve and object offline. Union admitted events by identity,
retain both, and compute the decision under policy. Never select the last timestamp
as the verdict. An unresolved blocking objection or conflicting disposition prevents
a positive recommendation. A response alone cannot dismiss its own challenge.
Authenticate principals independently of writer labels.

**Upstream git-warp request.** First prove a two-replica exchange with existing
intents, receipts, attachments and bounded observers. Specify a portable review
snapshot containing the admitted writer tips, law and schema identities, observation
basis, event closure and attachment inventory. Check whether a fresh replica can verify
and re-open precisely that basis. If public APIs cannot export it, add a bounded
export/import operation with typed missing-history and unsupported-law results.
Never make a mutable projection or an unchecked JSON dump authoritative.

An offline peer cannot know about unseen objections. Display **Reviewed through this
basis**. For integration require the maintainer’s current designated review frontier,
required reviewer attestations and target observation. If that basis is unavailable,
the result stays provisional. A later objection changes the current recommendation
without rewriting the old receipt.

## Axio evaluates the proposal independently

Propose `axio.patch.input/1` and `axio.patch.decision/1` alongside the existing
merge profile. Reuse canonical JCS, deterministic evaluation, explain and exact-byte
receipt verification. Preserve merge-v1 fixtures unchanged. Add adapter and registry
conformance tests before treating the new semantics as supported.

The new subject binds submission ID, source revision, repository, target, B, H, I,
review frontier and required scenario inventory digest. Every observation binds that
subject, producer, attempt, evidence reference, result and coverage. Trusted producer
sets, reviewer grants, evaluation time, policy and expected anchors come from the
recipient. An author cannot satisfy independent review by declaring a second writer.

| Proposed obligation | Required independent evidence |
| --- | --- |
| Source binding | Git objects and actual integration tree match both build records. |
| Reproduction | Required baseline failures and passing controls reproduce. Both builds match their own retained runs. |
| Behavioral contract | Candidate satisfies the declared oracle on every required case. No missing or silently skipped case. |
| Attribution | Coverage meets the profile’s declared level. The demo requires one independently checked expression jump. |
| Challenges | All required counterexamples were rerun. No unresolved blocking disposition at the selected frontier. |
| Review | Required independent reviewers approved this submission under the applicable grants. |

Desk’s trusted adapters verify evidence and emit observations. Axio evaluates those
observations. Reproducing a decision receipt does not authenticate its producers.
Distinguish a valid negative decision, insufficient evidence and invalid input.
None permits installation. Keep disagreements visible even when another check fails.
Test a perfectly reproducible pair built from the wrong tree, a dropped failing case,
a stale approval and a receipt generated under a more permissive policy.

### Acceptance and installation are separate actions

A reviewer can accept the design while an obligation remains open. Show the human
decision and the policy result independently. At installation re-read the designated
review basis, policy and target. In the disposable local experiment require a valid
fast-forward to I and update the target conditionally on the expected B. Abort on
change. Do not claim that a Git compare-and-set also locks a distributed review graph.

For this experiment freeze an explicitly scoped review snapshot and record what was
checked immediately before the local update. Record success, refusal or uncertain
outcome separately and reconcile by reading the resulting ref. A production adapter
needs its own authorization, concurrency and recovery design. Axio stays offline and
advisory. No merge bot or live enforcement is proposed here.

## First demonstration · The fix that almost works

Use RFC 0014’s ball, x = 100 before impact, incoming displacement 14 and contact
bounds 106 through 112. Ship actual commits, not a pair of runtime switches.

1. **Original.** Endpoint 114 skips the wall. QA attaches the run.
2. **First patch.** Widen the far-bound check to 114. The author’s example bounces.
   Click the decision and open the exact edited comparison. Label this one passing
   example. The full matrix is still outstanding.
3. **Challenge.** A second person increases displacement to 15 on both builds.
   Endpoint 115 defeats the patch. Save the failure and ask “Why does speed decide
   whether the wall exists?” Return the anchored review event offline.
4. **Successor.** Remove the far-bound check under the fixture’s left-approach
   precondition. Rebuild. The reviewer’s case now reflects to x = 97. The original
   and first patch remain inspectable. Jump to the deleted comparison on the old side.
5. **Verify.** Sweep starting centers 0…105 and incoming displacements 0…32.
   Compare against independent one-unit motion with reversal at contact. Inspect
   failures by speed. Run review and policy checks separately from the sweep.

| Build | Cases | Expected disagreements | Previously passing cases broken |
| --- | ---: | ---: | ---: |
| Baseline | 3,498 | 325 | N/A |
| Wider endpoint window | 3,498 | 276 | 0 |
| Corrected approach rule | 3,498 | 0 | 0 |

These are arithmetic expectations for a bounded stationary wall. They provide no
evidence about moving walls, general physics engines or unrelated source changes.
The author’s first patch must fail the full policy even if the reviewer says nothing.

## Delivery gates

| Gate | Owner and proof required |
| --- | --- |
| G0 · Source jump | Echo and Desk. Build the three Git revisions. Resolve a divergent decision to a checked operation span. Reject a decoy line, forged index, wrong blob and stale executable. |
| G1 · Portable pair | Desk. On a clean second machine replay the supplied case offline and challenge it with an unannounced speed. Verify tape equality, preserve failures and reject a missing run. |
| G2 · Review round trip | git-warp and Desk. Two replicas exchange a question, objection, concurrent approval and response in opposite orders. Reopen original coordinates after restart. Check missing attachment and partial frontier behavior. |
| G3 · Independent verdict | Axio. Evaluate the dedicated subject with no PR number. Verify exact receipt bytes. Deny the first fix, stale revision, omitted challenge and wrong integration. Preserve existing merge behavior. |
| G4 · Modify and return | Desk. Materialize the successor as Git, rebuild, rerun all 3,498 cases and the returned challenge. Demonstrate approval invalidation and a target moving before installation. |
| G5 · Second domain | Desk and Echo. Review a chat policy change from RFC 0015 using the same submission, source, discussion and decision contracts. Prove an eligibility change can leave the winner unchanged. |

G2 and G3 can start with frozen fixtures. Require G0 before investing in the complete
viewer. If operation attribution fails, ship rule navigation with an explicit limit.
If the clean receiver needs the author’s machine, withhold standalone status. If
git-warp cannot establish the requested review basis, keep comments readable and
withhold approval claims. If Axio lacks the new profile, show **Not evaluated**.

## Source baseline and editorial status

The implementation survey pins Echo `845b5319`, git-warp `8bcaaf1d`, Axio
`a612fa42` and Desk’s open #140 at `11c8e061`. Links above target those snapshots.
James Ross proposed interactive patches. Codex drafted this design. The bounded
arithmetic was checked separately. No cross-repository build, portable review exchange
or live integration is claimed.
