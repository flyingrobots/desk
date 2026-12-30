---
title: "RFC 0020 · Interactive Patches"
summary: "Review a Git change through reproducible behavior, follow a decision to source, and send a counterexample back to the author."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-20
related: ["flyingrobots/desk#140", "flyingrobots/desk#145", "flyingrobots/desk#146"]
---

# RFC 0020 · Interactive Patches

> Show me what your code changes.

A contributor sends a collision fix. Open it in Desk. The first screen shows two
balls approaching a wall. One passes through. One bounces. Drag the timeline backward
until they meet. Select the first different decision. Desk opens the comparison that
changed, in the exact source blobs used to build both runs.

Now change the velocity. If the fix breaks, send the author that execution with a
comment attached to the failed decision. The author opens your example at the same
instant, publishes another revision and shows what happened to your counterexample.

**The first release targets instrumented Echo applications with a supported replay
profile, and is gated on closing both Gate G1b (mandatory compile-time and runtime
sandboxing plus retiring the temporary G0 instrumentation flag via verifier-owned
identical-namespace post-expansion injection) and the separate upstream Echo
observed-`RewriteRule::matcher` / `compute_footprint` (and `matcher`-divergence) gate
before accepting untrusted third-party patches in G4 or shipping the first release.**
Gates G0–G3 exercise trusted local fixture code only. Other patches open in source review.
Keep the complete Git diff one action away, including every changed file for which there
is no execution evidence.

## Decision requested

Authorize **Gate G0 (`Source jump`)** — proving expression-level source attribution across
the three collision Git revisions on trusted local fixtures only via a Desk-side prototype
harness over unmodified pinned Echo `845b5319` running on the workspace’s pinned stable
Rust toolchain (`1.100.1`, e.g., via a Desk-side AST rewriter/wrapper pairing Echo’s
`RuleExecutor::Observed` (`exec` / `ExecutionGraphView`) graph-access observation with
verifier-injected whole-crate AST/MIR runtime expression instrumentation and build-time
span extraction into a `workers = 1` non-reentrantly borrowed, thread-safe scoped
collector over `Engine::commit`, dual-build outcome parity, and a verifier-controlled
temporary instrumentation flag/feature paired with static rejection of `#[cfg]` / `cfg!` /
`#[cfg_attr]` / `option_env!` / macro-expanded `#[cfg]` / `build.rs` env inspection; this
temporary flag suffices only for trusted local G0–G3 fixtures and does not defend against
spoofing by untrusted candidates) — plus cross-repository **design** proposals across Echo
(including upstream observed tracing for `RewriteRule::matcher` and `compute_footprint` —
both of which take plain unobserved `GraphView<'a>` at `845b5319` — and
`matcher`-divergence enforcement), git-warp and Axio. Implementation code lands in
separate pull requests, and upstream Echo, git-warp and Axio changes require separate
upstream reviews before upstream adoption. G2 and G3 design/fixture work may start in
parallel on frozen fixtures only; **G1** (the two-machine offline exchange on trusted
local fixtures: one real Git change, two independently built executables, one recorded
tape and a reviewer on a second machine), **G1b** (mandatory compile-time and runtime
sandboxing plus retiring the temporary G0 instrumentation flag in favor of verifier-owned
identical-namespace post-expansion injection via an in-compiler `rustc_driver` /
`RUSTC_WRAPPER` post-expansion AST/HIR/MIR injection pass on a verifier-pinned nightly
`rustc` + `rustc-dev` toolchain — separate from Gate G0’s stable toolchain — that
preserves original Git-blob source spans and macro hygiene under an identical candidate
Cargo feature/`cfg`/env surface before any untrusted candidate or the first release),
**G4** (requiring both G1b and the separate upstream Echo
observed-`matcher`/`compute_footprint` gate before accepting untrusted candidates or
shipping the first release) and **G5** remain gated on G0 exit evidence and explicit
go/no-go approval. No GitHub account, open pull request or running author service is
required to inspect, challenge or return a revision.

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
| Compare | Scrub base (`B`) and candidate (`I`) together. Jump to the first changed input, rule evaluation, decision, state or invariant separately. | Expose the unmatched interval. Never align unrelated ticks by position. |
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

At [#140](https://github.com/flyingrobots/desk/pull/140) (merged into `main` at `d93cccd3`,
preserving inspected commit `11c8e061` unchanged), the
[comparison code](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/history.rs) separates input, decision and root divergence.
Its normalized summaries are useful for display. Compare canonical input bytes for
evidence. The [presentation bundle](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/portable_bundle/bundle_manifest.rs) and
[historical anchor check](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/src/verifier/check_anchor.rs) demonstrate a domain-specific
boundary. A trusted chat tip does not establish a source build, correct fix or approval.
The [recovery test](https://github.com/flyingrobots/desk/blob/11c8e0613ea1963374afef7108530f318ea0d6ff/experiments/group-chat-graph-model/rust-kernel/tests/portable_bundle_tests.rs) expects restored writer refusal.
Retain that test. Challenge can start two new isolated hosts without writing to base (`B`).

### git-warp owns distributed review history

At [v20 source](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/package.json), the [public API](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/index.ts) and
[getting started guide](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/docs/topics/getting-started.md) support authored intents
through `Warp.as(writer).execute(...)` (`AuthoredWarp`) and bounded reads through `Optic`
observers (or legacy read-only `Lane.observe()`). [Staged attachments](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/examples/attachments.mjs) demonstrate
streaming retained bytes on read (`ContentAttachment.open()`), while
`AuthoredWarp.stage(content: string, ...)` stages UTF-8 text only at `8bcaaf1d`. A
[retained write receipt](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/src/domain/api/RetainedWriteReceipt.ts)
records publication and custody in that repository. It does not prove peer delivery,
reviewer authority or crash-proof archival retention, and `git-warp@8bcaaf1d` exports no
principal-authentication surface (`src/domain/trust/*` is unexported) while imposing a
permanent 4,096 writer-ID ceiling per graph.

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
| Source revision | Offline canonical repository identity (e.g., canonical root commit / declared repository URI), Git object format, target ref, exact base `B`, contributor head `H`, intended integration commit `I`, their tree IDs, parent revisions and integration method |
| Build record | Source revision and side (`B` or `I`), tree, build recipe, complete resolved inputs, toolchain, target, flags, evaluator, **both** instrumented and uninstrumented executable digests (with dual-build outcome parity check), source index digest and builder provenance |
| Run | Build, scenario, initial state, replay profile, ordered external tape, captured interval, receipt anchors and recoverable evidence closure |
| Comparison | Pair of run IDs, alignment rule, projection, invariant set, first differences, outcomes and uncovered ranges |
| Submission | Author-published immutable revision, author build pair, initial comparison inventory, declared omissions and transitive object manifest |
| Verification / `VerifierRebuildRecord` | Attached to an existing `Submission` ID (never minting a successor submission): local verifier rebuild provenance, local instrumented/uninstrumented executable digests and locally regenerated `source index digest` from the exact reviewed Git trees (`B` and `I`), semantic replay-equivalence attestation against the author’s retained runs, and independent scenario-sweep/challenge observations |
| Review event | Exact submission, author, typed target, body or attachment, prior event references and authority evidence where required |
| Evaluation | Immutable code/scenario `Subject` (anchored on `Submission` ID, excluding mutable review frontier), source/build tree observations for `B` and `I` (checked by `Source binding` against the immutable `Submission`; live target-ref tip `T` is checked separately at installation against `B`), policy version, accepted producer set, evaluated `review frontier` (scoped to `Review` via per-principal frontier-admitted causal-subgraph projection and to `Challenges` via per-`challenge_id` frontier-admitted causal-subgraph projection — each event carrying its content-addressed `event_id` and explicit causal `parents: [event_id, ...]` within that key’s induced `git-warp` DAG with zero scalar `attempt` compression, while preserving each event’s `reviewed_basis` as provenance), comparison reports and evaluation time |

For a fast-forward require `I = H`. For other cases materialize and retain the proposed
integration commit before review. Compare **`B` against `I`**, including conflict resolution.
Offer `B`-to-`H` and `H`-to-`I` views separately. Do not certify a head-only run for a different
integration. A rebase, squash, changed target or replacement merge commit creates a new
revision. Retain the old one and explain the differences.

Content-address each record under a versioned type domain over canonical body bytes.
No self IDs. Source revision precedes builds, builds precede runs, and submission
precedes reviews. Distinguish immutable author-submitted `Submission` records from
independent verifier evidence (`Verification` / `VerifierRebuildRecord` and Axio
observations): running the 3,498-case policy sweep, rerunning challenges or rebuilding
locally on a reviewer’s machine attaches verification observations to the **existing**
`Submission` ID without invalidating `Approval`s or Axio subject bindings. Mint a
successor `Submission` strictly for author-published revisions or resubmissions that alter
the submitted evidence closure. A decision references
a frozen review basis and is appended after it. Supersession and responses point
backward. This avoids a digest cycle and permits multiple competing revisions.

### One offline exchange

Use a versioned manifest and typed length-delimited objects. Encapsulate
[RFC 0018](https://github.com/flyingrobots/desk/pull/145) canonical CBOR `ReplayBundleV1`
artifacts and Axio canonical JCS JSON inputs/receipts **verbatim** as typed content-addressed
blobs without re-encoding their canonical bytes. Carry a prerequisite-free
Git bundle for the small public fixture, the build inputs allowed for redistribution
(including a pre-vendored Cargo crate closure or declared offline local toolchain/cache so
a clean network-disabled second machine can rebuild offline in G1),
replay objects, source indexes, comparison reports and a portable review snapshot.
A Git bundle can disclose reachable history. Preview the exact disclosure inventory.
Exclude private dependencies, unrelated refs, working files, credentials and developer
paths. Refuse a public export when the required closure cannot safely be disclosed.

Declare **standalone**, **requires named base** or **inspection only** (falling back from
**standalone** when Cargo dependencies or toolchains cannot be redistributed offline). Check
the claimed level by importing into an empty store with network access disabled and only
the declared local tools available. Never silently consult the author’s cache.
An incremental response names its required parent objects. Allow the recipient to
request a complete response instead. Pin original bytes through the review’s retention
period. Release only unshared references. Identify missing objects after expiry.

Opening a submission parses bounded data only **inside an ephemeral scratch Git store**
(never the operator’s ambient repository checkout, because pinned `git-warp@8bcaaf1d`
granted reads can write `refs/warp/<graph>/substrate-version` and advance
`refs/warp/<graph>/cone/head`; persistent review state across restarts in G2 lives in an
isolated per-proposal review store separate from the operator’s ambient source checkout). No
checkout hooks, build scripts,
network loads, provider plugins or submitted binaries run on open. Separate playback
of retained projections from execution under an approved local profile. Require
explicit authorization plus (1) an isolated, resource-bounded builder that contains
compile-time arbitrary code execution from Cargo `build.rs` scripts and proc-macros, and
(2) an isolated, capability-less, resource-bounded runtime sandbox (such as a Wasm worker
or OS/container sandbox with no network, credentials or ambient filesystem access) whenever
Desk executes candidate binaries during `Challenge` and `Verify`. No credentials, external
effects or ambient checkout writes. The initial G0–G3 experiment restricts local build and
execution to **trusted local fixture code** until **Gate G1b** (mandatory compile-time and
runtime sandboxing plus retiring the temporary G0 instrumentation flag via
identical-namespace post-expansion injection) lands; never present unsandboxed G0–G3 runs
as safe for arbitrary untrusted third-party Rust patches, and gate untrusted candidates and
the first release on both G1b and the upstream Echo observed-`matcher`/`compute_footprint`
gate. A digest supplied by the
author identifies bytes. Independent source and build verification across heterogeneous
machines uses either a declared deterministic portable target (e.g., reproducible Wasm) or
a `VerifierRebuildRecord` rebuilt from the exact reviewed Git trees (`B` and `I`) that
proves semantic replay equivalence against the author’s retained runs without requiring
identical native binary bytes across OS/architectures.

## Click a changed behavior and open the source

This is the highest-risk feature. Prove it before building the full review UI.

### Upstream Echo proposal

1. Give each instrumented rule implementation a build-local ID and each meaningful
   operation a stable logical key. The collision example uses `collision.hit` and
   `collision.hit.far_bound`. A logical key is a correspondence hint across builds.
   Always resolve through the implementation and build actually executed.
2. Emit a build-time source index from **verifier-injected whole-crate compiler/AST/MIR-derived
   complete spans** (never relying on author-placed item-level proc-macros alone, which cannot
   resolve cross-item `const`/callee chains or prevent evasion via unannotated helper callees).
   Map implementation, operation and occurrence to repository, tree, raw path, Git blob ID
   and half-open byte range. Include expansion, constant-definition, callee and generator
   chains where available. Validate spans against exact blob bytes. Derive display lines on
   demand. Use a detached build record to bind index and executable digests without embedding
   a self-referential digest in the binary. Distinguish compiler-derived exhaustive spans
   (eligible for **Evaluated changed expression**) from ad-hoc author-supplied explicit
   operation annotations: because rebuilding the reviewed tree faithfully reproduces
   author-written annotations inside an untrusted patch, ad-hoc author annotations cannot
   establish verified causal attribution or reject an author-annotated decoy line and are
   classified as navigation hints only.
3. For the **Desk-side Gate G0 prototype over unmodified pinned `echo@845b5319`**, recognize
   that unmodified `echo@845b5319` records graph reads only inside `RuleExecutor::Observed`
   (`exec` via `&mut ExecutionGraphView` -> `ActualFootprint`), whereas both
   `RewriteRule::matcher` (`MatchFn`) and `compute_footprint` (`FootprintFn`) take plain
   unobserved `GraphView<'a>` (`crates/warp-core/src/rule.rs`, `execution_graph_view.rs`).
   Because `ActualFootprint` records graph-access coordinates rather than local expressions
   or taken vs. untaken branches, pair `exec`’s `ExecutionGraphView` observation with
   **verifier-injected whole-crate AST/MIR runtime expression instrumentation** and
   build-time span extraction inside `exec`, executing via `Engine::commit`
   (`execute_work_queue`) at `workers = 1` with a non-reentrantly borrowed, thread-safe
   scoped collector (note: in `echo@845b5319` `crates/warp-core/src/parallel/exec.rs`,
   `execute_work_queue` spawns multi-worker threads without forwarding TLS for
   `workers >= 2` and forbids re-entrant caller `RefCell` borrows at `workers = 1`, while
   standalone `execute_parallel*` helpers still spawn a scoped thread even at
   `workers = 1`). In the **separate upstream Echo proposal and attribution gate**
   (required before untrusted candidates in G4 and before the first release), add an opt-in
   observed evaluation trace covering `RewriteRule::matcher` and `compute_footprint` as
   well as `exec`, and enforce `matcher`-divergence rejection there so eligibility changes
   in `matcher` cannot bypass trace attribution. Until those upstream Echo observed hooks
   are installed, any canonical `B`-to-`I` edit touching `RewriteRule::matcher` or
   `compute_footprint` bodies — or any transitive constant, macro or helper callee
   reachable from them, as well as any edit whose call-graph or macro reachability from
   `matcher` or `compute_footprint` cannot be proved disjoint — fails closed in the
   attribution UI (**Unobserved seam** / **Verification unavailable**). Bind
   invocation, candidate ordinal, scope, rule ID, implementation, operation, read versions,
   selected operands, branch outcome and produced effect IDs. Record evaluated false
   predicates and distinguish short-circuited operations. Bind local computations to their
   input operations. Exclude private raw values unless the disclosure profile permits them.
4. Bind trace identity to the decided candidate and run. Start with a separately
   checked sidecar recomputed during replay. If native commitment is needed, introduce
   a versioned evidence extension with compatibility vectors. Preserve historical
   receipt bytes. Bind **both** instrumented and uninstrumented executable digests in the
   `Build record` (or paired parity record) and pair the dynamic dual-build outcome-parity
   check on required scenarios with a two-stage instrumentation-injection boundary:
   - **Desk-side Gate G0–G3 prototype (trusted local fixtures only, stable toolchain):**
     run on the workspace’s pinned stable Rust toolchain (`rustc 1.100.1`, e.g., via a
     Desk-side AST rewriter/wrapper) driving verifier-injected instrumentation through a
     **verifier-controlled temporary instrumentation flag/feature** paired with static
     source rejection of `#[cfg]`, `cfg!`, `#[cfg_attr]`, `option_env!`, macro-expanded
     `#[cfg]` and `build.rs` env inspection. Because a candidate-visible flag or Cargo
     feature can still be probed or spoofed by adversarial macros or `build.rs` in
     untrusted code, this temporary flag applies strictly to trusted local fixtures and
     never establishes untrusted anti-spoofing.
   - **Mandatory exit criterion of Gate `G1b` (`Sandboxed execution`), before any untrusted
     candidate in `G4` or the first release (verifier-pinned nightly + `rustc-dev`
     toolchain):** retire the temporary G0 flag completely and enforce **verifier-owned
     post-`build.rs` / post-macro-expansion instrumentation injected under an identical
     candidate Cargo feature, `cfg` and environment namespace across both builds** via an
     **in-compiler `rustc_driver` (or `RUSTC_WRAPPER`) post-expansion AST/HIR/MIR
     injection pass** on a verifier-pinned nightly `rustc` + `rustc-dev` toolchain
     (separate from Gate G0’s and Desk/Echo/Axio’s pinned stable `rust-toolchain.toml`
     pins). Staying inside the compiler preserves original Git-blob source spans and macro
     hygiene (avoiding text-level re-parsing/recompilation pipelines that drop spans,
     corrupt macro hygiene or fail recompilation on stdlib macros) while eliminating
     candidate-side `#[cfg]`, `cfg!`, `#[cfg_attr]`, `option_env!("CARGO_FEATURE_...")`
     and `build.rs` `cargo:rustc-cfg` spoofing channels by construction.
   Missing or truncated sidecars reduce attribution coverage.
5. In Desk traverse from the first changed field to its writer or changed control
   decision, then to evaluated operations. Resolve each side independently. Intersect
   verified spans with **canonical `B`-to-`I` edit ranges** computed via a deterministic
   sub-line byte/token diff over normalized AST or exact UTF-8 blob bytes (never coarse
   whole-line Git hunks, which false-positive on unchanged sibling clauses sharing a line
   such as `let hit = candidate >= near && candidate <= 114;`). Open both source blobs
   alongside the values at that step. Reverse navigation lists scenarios exercising
   a selected hunk and outcomes that changed.

A source index can lie while its line numbers are valid, and an independent rebuild of an
untrusted patch reproduces any misleading ad-hoc author annotation inside that patch.
Verified attribution therefore requires verifier-injected whole-crate compiler/AST/MIR-derived
exhaustive spans and runtime instrumentation regenerated from the reviewed tree in an
independent build (or approved builder attestation), checked against the executed trace,
dual-build parity and — for untrusted candidates in G4 and the first release, graduated as a
mandatory Gate G1b exit criterion — identical-namespace post-expansion injection (while the
Gate G0–G3 prototype on trusted local fixtures uses the temporary verifier instrumentation
flag with explicit static-check limits and does not claim untrusted anti-spoofing). An
unchecked index or ad-hoc author annotation is a navigation hint only. Never let a renderer
assign itself verified attribution.

| Evidence available | UI claim |
| --- | --- |
| Checked compiler-derived operation trace and source span intersect a canonical sub-line edit | Evaluated changed expression |
| Call-site span unchanged, but referenced compile-time constant, macro or callee definition intersects a canonical edit | Unchanged call site / changed constant or callee. Open the edited definition via the expansion/symbol chain. |
| Operation traced to unchanged code with a changed upstream input | Unchanged consumer. Show the upstream path. |
| Rule and registration only (or ad-hoc author annotation without exhaustive compiler spans) | Rule location / navigation hint only. No verified expression claim. |
| Deleted operation | Show its original span and deletion. Do not invent a replacement line. |
| Several plausible producers or generated code without an origin | Show candidates or generated span with the unresolved boundary. |
| Canonical `B`-to-`I` edit touches `RewriteRule::matcher` or `compute_footprint` bodies, any transitive constant, macro or helper callee reachable from them, or any edit whose call-graph/macro reachability from `matcher`/`compute_footprint` cannot be proved disjoint, without upstream Echo observed hooks installed | **Unobserved seam** / **Verification unavailable** — disable verified expression jump; show rule location as a navigation hint only and keep full source review available. |
| Missing build binding, failed dual-build parity or mismatched blob | Disable verified jump. Keep full source review available. |

An executed edit need not be the cause. Distinguish **executed**, **on the dependency
path** and **isolated by intervention**. Reserve the last label for a controlled rerun
with the specified change alone. A patch touching several rules may support only a set
of candidate causes. In G0 (trusted local fixtures using the temporary verifier
instrumentation flag), test an author-annotated decoy line (downgraded to navigation hint
only), an executed-but-non-causal edited expression in the same function (excluded by
value-dependency traversal), static rejection of candidate-side `#[cfg]` / `cfg!` /
`#[cfg_attr]` / `option_env!` / macro-expanded `#[cfg]` / `build.rs` env inspection
(explicitly acknowledging the temporary flag’s spoofing limit against untrusted code) and
unannotated-callee evasion; in **Gate G1b**, test verifier-owned identical-namespace
post-expansion injection (via an in-compiler `rustc_driver` / `RUSTC_WRAPPER`
post-expansion AST/HIR/MIR injection pass on a verifier-pinned nightly `rustc` +
`rustc-dev` toolchain that preserves original Git-blob spans and macro hygiene) closing
candidate-side `#[cfg]` / `cfg!` / `#[cfg_attr]` / `option_env!` / `build.rs`-aliased
`cfg` trace spoofing by construction; test uninstrumented `matcher`
divergence in the upstream Echo attribution gate once observed `matcher` and
`compute_footprint` hooks land upstream.

## Compare two programs without borrowing the answer

Freeze exogenous inputs and the scenario contract before collecting candidate outcomes.
Run both from the declared origin in independent hosts. Record clocks, randomness and
external responses at the profile boundary. Match external requests by **canonical request
payload/argument digest (not merely an operation or endpoint label)** and occurrence. If a
refactoring eliminates or reorders external calls and produces an unmatched request, halt
with **Input required** / **Unmatched external request** rather than silently feeding an
earlier call’s recorded response to a different call. Supplying an answer creates a distinct
experiment. Never replay an external side effect.

Align by stable domain action, occurrence and entity identity. Keep unmatched actions
visible. Report the first changed input, evaluation, disposition, observed value and
invariant separately. Different binaries may have different roots and schedules.
Use exact replay checks within a build and a reviewed semantic projection between
builds. Do not quietly change the comparator after a mismatch.

The verifier reconstructs `B` and `I` from trusted inputs, recomputes comparisons and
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

A successful slider or AST-expression experiment (from RFC 0018’s expression evaluator or
RFC 0019’s genesis `FloorPolicy` slider) is a hypothesis. To submit it in G4, materialize
the source edit via a human/editor edit in a separate worktree (or structured data/config
writeback for parameter-only fixtures — automated Rust AST-to-source synthesis is explicitly
out of scope unless separately proposed), create a new commit and rebuild. Verify the actual
program against the original and every retained reviewer challenge. Report disagreement with
the preview. Never transfer the preview’s acceptance to the commit.

## The conversation travels with the patch

Implement a generated review domain on git-warp v20 (`8bcaaf1d`). Isolate one `git-warp`
graph per proposal (with one stable writer ID per participating clone/device, honoring
`git-warp@8bcaaf1d` `docs/topics/sync.md` single-clone writer ownership and fast-forward
transport) so active proposal participation stays well below `git-warp@8bcaaf1d`’s permanent
4,096 writer-ID ceiling per graph without assigning unbounded per-user writer IDs in one
repository-wide graph or rotating shared writer IDs across offline clones.
Use immutable event nodes and typed edges. Because `AuthoredWarp.stage(content: string, ...)`
stages UTF-8 text only at `8bcaaf1d`, canonically text-encode bounded binary evidence (e.g.,
base64/JSON envelopes) or reference external content-addressed bundle objects unless binary
staging is added upstream. A writer publishes validated intents through
`Warp.as(writer).execute(...)` (`AuthoredWarp`) and checks the returned
`RetainedWriteReceipt`. Read at a fixed review basis via bounded `Optic` observers (or
legacy read-only `Lane.observe()`) inside an ephemeral/isolated store, requiring completed,
unobstructed reads before evaluating it. A local write receipt proves neither global
visibility nor that the claimed actor is an authorized reviewer.

| Event | Target and effect |
| --- | --- |
| Comment | Bind submission, comparison, side, worldline, decision, cut, entity, operation and optional blob span. Store the human question separately. |
| Challenge | Attach the new tape, expected property and both observed results. Link the originating question. |
| Response | Cite the challenge and the successor run that addresses it. Preserve the failing run. |
| Disposition | Record accepted, contested, dismissed with reason or withdrawn under the reviewer policy (G2/G3 design specifies which dispositions block by default, which principal grants may record `dismissed with reason` on a specific `challenge_id`, and that `withdrawn` carries non-blocking `Neutral`/`Retracted` polarity scoped to retracting the producer’s own causally preceding `Positive` approval or challenge resolution/dismissal — never silently clearing an active `Adverse` objection, whether the same actor’s or another actor’s, and on `Challenges` removing that dismissal’s clearance edge and restoring any underlying `Adverse` objection that lacks another active valid clearance, while never acting as an `Adverse` veto). Never erase an objection. |
| Approval | Bind exact submission, reviewer identity, policy and reviewed basis. A successor submission requires a fresh decision. |

A returning reviewer opens the original comment at the original cut. Offer a proposed
correspondence on a successor only when supported by evidence. A moved, deleted or
ambiguous operation stays anchored to the old run. Never silently retarget a comment.

Two reviewers may approve and object offline. Union admitted events by identity,
retain both, and compute the decision under policy. Never select the last timestamp
as the verdict. An unresolved blocking objection or conflicting disposition prevents
a positive recommendation. A response alone cannot dismiss its own challenge.
Authenticate principals independently of writer labels.

**Upstream git-warp request.** First prove a two-replica exchange with existing
`Warp.as(writer).execute(...)` intents, `RetainedWriteReceipt`s, text-encoded/external
attachments and bounded `Optic` observers. Specify a portable review
snapshot containing the admitted writer tips, law and schema identities, observation
basis, event closure and attachment inventory, plus **cryptographic principal authentication**
(signing/verifying review events or exporting `src/domain/trust/*` / signed envelopes, since
`8bcaaf1d` exports no principal-auth surface and carries unauthenticated writer strings).
Check whether a fresh replica can verify and re-open precisely that basis without writing
ambient `refs/warp/*`. If public APIs cannot export it (or stage raw binary bytes), add
bounded export/import and binary-staging operations with typed missing-history and
unsupported-law results. Never make a mutable projection or an unchecked JSON dump
authoritative.

An offline peer cannot know about unseen objections — and **an offline portable snapshot
cannot prove non-revocation of an earlier approval by the same reviewer** (an adversarial
author or stale relay can withhold patch #2 where Reviewer R withdrew or objected after
approving at patch #1). Display **Reviewed through this basis** provisionally for offline
snapshots. Positive integration decisions require direct/out-of-band confirmation of each required
reviewer’s current writer tip, together with the maintainer’s designated review frontier,
required reviewer attestations and a fresh live target-ref tip (`target_ref_tip == B`). Bounded signed approval expiry is
a time-bounded staleness mitigation, **not** equivalent to online/out-of-band current-tip
revocation proof (a withheld withdrawal remains invisible until expiry); if an explicit
policy accepts short-lived signed expiry in offline workflows, label the basis as
time-bounded provisional trust rather than confirmed current-tip non-revocation. If that
basis is unavailable, the result stays provisional. A later objection changes the current
recommendation without rewriting the old receipt.

## Axio evaluates the proposal independently

Propose `axio.patch.input/1`, `axio.patch.receipt/1`, `axio.patch.error/1` and
`axio.patch.eval/1` (matching Axio’s `axio.<domain>.receipt/1` convention alongside the
existing `merge/1` and non-PR `release/1` profiles in `axio-core/src/release.rs`). Reuse
canonical JCS, explain and exact-byte receipt verification. Preserve merge-v1 and release-v1
fixtures unchanged. Add adapter and registry conformance tests before treating the new
semantics as supported.

Do **not** reuse Axio v1’s `evaluate_obligation` (`axio-core/src/eval.rs`) unmodified for
multi-reviewer `Review` or multi-item `Challenges` obligations: at `a612fa42`,
`evaluate_obligation` computes one global `max_attempt` across all producers (letting
Reviewer B’s `attempt: 2` approval silently erase Reviewer A’s `attempt: 1` rejection) and
returns `Met` on 1-of-N approvals, and Axio v1’s `OutcomePolarity`
(`axio-core/src/registry.rs`) provides only two variants (`Positive`, `Adverse`), which cannot
represent a non-blocking `withdrawn` approval in a k-of-n quorum without poisoning to
`Unknown` or vetoing as `Adverse`. Extend `axio.patch.eval/1` upstream with explicit **per-key causal-DAG partial-order
evaluation** (preserving the exact WARP causal partial order with zero scalar `attempt`
compression) across two distinct aggregation keys, governed by five normative invariants:

1. **Concurrent adverse objections survive unrelated positive events.**
2. **Clearance applies only to causally observed objections within the actor’s authority.**
3. **Withdrawing a dismissal restores any objection that lacks another valid clearance.**
4. **Merging diamonds cannot introduce artificial deadlocks.**
5. **Equivalent causal histories produce equivalent evaluations regardless of serialization
   order.**

For each aggregation key (`principal` for `Review`; `challenge_id` for `Challenges`),
`axio.patch.input/1` supplies the key’s frontier-admitted causal subgraph `(V, parents)`
where every event carries its content-addressed `event_id` and explicit direct causal
`parents: [event_id, ...]` within `V`. Pure `axio.patch.eval/1` first validates that
`(V, parents)` is a finite acyclic DAG with unique `event_id`s and closed `parents`
references (rejecting cycles, self-loops, duplicate `event_id`s or dangling parent IDs
deterministically via `axio.patch.error/1`), then evaluates solely over the strict causal
partial order `<` (the transitive closure of `parents`), guaranteeing permutation
invariance across serialization orderings of events and parent lists:

- **`Review` (keyed per authenticated reviewer principal, over `(V_P, parents)`):**
  evaluate each principal’s frontier-admitted causal subgraph `(V_P, parents)` directly
  with **explicit quorum / required-reviewer-set satisfaction** (k-of-n or named grants),
  **blocking-adverse preservation across distinct principals**, and a **third `Neutral` /
  `Retracted` outcome polarity** scoped so a principal’s later `withdrawn` event cancels
  only causally preceding `Positive` approvals without blocking an otherwise satisfied
  k-of-n quorum (keeping `changes_requested` / blocking `contested` as `Adverse`):
  - An `Adverse` event `a ∈ V_P` is **unresolved** (`a ∈ U_adv`) iff no valid `Positive`
    event `p ∈ V_P` lies strictly causally after it (`a < p`); `Neutral` / `Retracted`
    (`withdrawn`) never clears `a` (sticky `Adverse`).
  - A `Positive` event `p ∈ V_P` is **active (un-superseded)** (`p ∈ U_pos`) iff no
    causally descendant event `q ∈ V_P` (`p < q`) exists (any `Positive` descendant
    transitively covers every `a < p`, while any `Adverse` or `Neutral` descendant
    supersedes or retracts `p`).
  - Compute the principal’s effective state from `(U_adv, U_pos)` and the maximal events of
    `(V_P, parents)`:
    - Fail closed to **`Unknown` / `evidence.contradiction`** if both `U_adv` and `U_pos`
      are non-empty (e.g., multi-device `a1(Adv) -> a2(Pos)` concurrent with unseen
      `d1(Adv)`), or if any `Neutral` event is causally incomparable with an active
      `Positive` in `U_pos` (e.g., unmerged multi-device `Positive || Neutral`), or if
      incomparable maximal events carry conflicting polarities (`(Positive, Adverse)`,
      `(Positive, Neutral)`, or `(Adverse, Neutral)`). Once a causal successor merges both
      branches (e.g., `parents: [a2, d1]` or `parents: [p1, n1]`), the superseded
      predecessors leave the active/maximal sets and the merged diamond resolves cleanly
      without artificial deadlock.
    - Otherwise: if `U_adv ≠ ∅` → **`Adverse`** (blocks `Review`, including when multiple
      concurrent `Adverse` events exist until a merged `Positive` observes all of them);
      else if `U_pos ≠ ∅` → **`Positive`** (counts toward quorum); else → **`Neutral`**.
- **`Challenges` (keyed per `challenge_id`, over `(V_C, parents)`):** evaluate each
  distinct challenge’s frontier-admitted causal subgraph `(V_C, parents)` independently so
  resolving `ch-2` never supersedes an unresolved blocking `ch-1`. Track every `Adverse`
  objection event `a ∈ V_C` individually and verify the policy’s **`dismissed with reason`
  authorization grant** on every disposition producer inside `axio.patch.eval/1`:
  - **Eligibility:** a `Positive` event `p ∈ V_C` is **eligible to clear `a`** iff **either**
    `p.producer == a.producer` (self-acceptance of one’s own objection) **or** `p.producer`
    holds the recipient policy’s `dismissed with reason` grant (an author’s `Response` alone
    never clears a challenge).
  - **Active authorized clearance:** a `Positive` event `p ∈ V_C` is **active
    (un-superseded)** iff no causally descendant event `q ∈ V_C` (`p < q`) by the same
    `p.producer` exists (a `Neutral`/`withdrawn` or `Adverse` descendant by `p.producer`
    retracts/overrides `p`, while a `Positive` descendant by `p.producer` transitively
    covers every `a < p`). Event `p` is an **active authorized clearance** for `a` iff
    (1) `a < p` (`p` causally observed `a`), (2) `p` is eligible to clear `a`, and (3) `p`
    is active. Let `U_adv` be the set of `Adverse` events `a ∈ V_C` that lack any active
    authorized clearance.
  - **Multi-actor preservation, withdrawn dismissal, and unauthorized dismissal:**
    - When multiple ordinary reviewers (`alice` and `carol`, neither holding
      `dismissed with reason`) emit `Adverse` on `ch-1`, `alice` emitting `accepted`
      (`Positive`) is eligible to clear only `alice`’s causally preceding `Adverse`
      event(s) and leaves `carol`’s `Adverse` event(s) in `U_adv` (whether sequential or
      concurrent), whereas an authorized `dismissed with reason` holder observing both
      clears every causally preceding `Adverse` event.
    - Withdrawing (`Neutral`/`Retracted`) a dismissal or approval removes that event’s
      clearance edge and restores any underlying `Adverse` objection that lacks another
      active valid clearance (`alice: Adv -> bob[dismiss]: Pos -> bob: withdrawn (Neutral)`
      leaves `alice`’s objection in `U_adv` and returns **`Failed` / `evidence.adverse`**,
      never `Met`, whereas an objection still covered by another independent active
      authorized clearance stays cleared).
    - A `Positive` disposition from a producer without the `dismissed with reason` grant is
      ignored/ineffective for clearing another principal’s `Adverse` events: it never clears
      that objection, never flips an unresolved challenge to `Met`, and cannot manufacture a
      contradiction to DoS an authorized dismisser’s valid clearance.
  - **Multi-device concurrent retraction guard:** if any active authorized clearance `p`
    has a causally incomparable `Neutral` (`withdrawn`) or `Adverse` event `r` by the **same**
    producer (`r.producer == p.producer` and `p || r`, e.g., multi-device
    `a1(alice, Adv) -> p0(bob[dismiss], Pos) -> { p1(bob[dismiss], Pos) || n1(bob[dismiss], withdrawn/Neutral) }`),
    fail closed to **`Unknown` / `evidence.contradiction`** (never silently returning `Met`
    while ignoring a concurrent retraction; merging `{p1, n1}` into a causal successor
    resolves the diamond cleanly to `Met` or `Failed` without deadlock).
  - **`Challenges` obligation verdict:**
    1. If any active authorized clearance triggers the same-producer concurrent retraction
       guard → **`Unknown` / `evidence.contradiction`**.
    2. Otherwise, if `U_adv ≠ ∅`: fail closed to **`Unknown` / `evidence.contradiction`**
       iff there exists an active `Positive` event `p` that is **eligible to clear some
       `a ∈ U_adv`** (`p.producer == a.producer` or `p.producer` holds `dismissed with reason`)
       and is causally incomparable with `a` (`p || a`, e.g., unmerged concurrent `carol`
       `Adverse` alongside `bob`’s authorized dismissal, even if an unauthorized tail
       follows `carol`), and **`Failed` / `evidence.adverse`** otherwise (so ordinary
       reviewer `alice` self-accepting sequentially or concurrently with `carol`’s `Adverse`,
       unauthorized `eve` alone after `alice`’s `Adverse`, and linear withdrawn dismissal
       all deterministically yield **`Failed` / `evidence.adverse`**).
    3. Otherwise (`U_adv = ∅` and zero concurrent-retraction contradictions): `Challenges` is
       **`Met`** iff every required challenge has a passing rerun observation (a
       `challenge_id` with zero `Adverse` events — such as withdrawn-only discussion with
       no blocking disposition — does not block once its required rerun passes).

(If an interim prototype keeps Axio v1’s single-observation evaluator instead, Desk’s
trusted review-frontier adapter must aggregate the entire git-warp frontier into one
canonical frontier-summary observation per obligation, explicitly disclosing the reduced
per-producer independence inside Axio.)

Separate the **immutable code/scenario `Subject`** — binding `submission ID`, `source
revision`, `repository`, `target`, `B`, `H`, `I` and `required scenario inventory digest`
(excluding mutable `review frontier`) — from the **`Evaluation` context** (which carries
`review frontier` and `evaluation time`). Technical observations (`Source binding`,
`Reproduction`, `Behavioral contract`, `Attribution`) bind only the immutable `Subject`, so
advancing `review frontier` from `F1` to `F2` never invalidates prior technical observations.
For frontier-dependent obligations (`Challenges` and `Review`) in native multi-producer
`axio.patch.eval/1` (distinct from the single-observation interim aggregator fallback),
**do not** rely on raw event-time exact-string frontier matching under
`axio-core/src/eval.rs` (which deadlocks sequential/concurrent multi-reviewer quorums across
distinct prior frontiers and silently drops earlier producers’ blocking objections when the
frontier advances), **do not** collapse a principal’s or challenge’s history to a single
`"latest"` event (which drops a prior unresolved `Adverse` event before a `withdrawn`
`Neutral` event), and **do not** compress the `git-warp` causal DAG into scalar integer
`attempt` numbers (by order theory, strict causal monotonicity and concurrency equality
have zero integer solutions on any `(2+1)` subposet (`a < b`, `c || a`, `c || b`),
and forward DAG height maps an unmerged concurrent objection and a merged diamond dismissal
to identical scalar lists, forcing pure evaluation either to erase unseen concurrent
`Adverse` objections or to deadlock every merged diamond). Instead, Desk’s trusted
review-frontier adapter (which holds Git/`git-warp` DAG access) normatively performs
**frontier-admitted causal-subgraph projection**, projecting each aggregation key’s full
frontier-admitted induced causal subgraph at the evaluated `review frontier` (`F_eval`) —
`V_P` per authenticated reviewer principal for `Review`, and `V_C` per `challenge_id` for
`Challenges` — into `axio.patch.input/1` observations stamped with `evaluated_frontier = F_eval`,
where each event carries its content-addressed `event_id` and explicit causal
`parents: [event_id, ...]` within `V_K` preserving the exact induced strict causal order
`<` of the `git-warp` WARP DAG restricted to `V_K` (zero scalar compression), while
preserving each underlying `git-warp` event’s original `reviewed_basis` as provenance.
Because `axio-core` (`axio@a612fa42`) is strictly pure and effect-free and
`git-warp@8bcaaf1d` `Coordinate`s are opaque digests (while pointwise Lamport comparison
admits equivocated/forked histories), pure `axio.patch.eval/1` performs zero Git/I/O
lookups and evaluates only the finite in-memory `(event_id, parents)` DAG supplied in
`axio.patch.input/1` — it does **not** perform stateless DAG checks over `reviewed_basis`
against `F_eval` (any future direct raw-event evaluation inside pure `axio-core` would
require an explicit cryptographic writer-chain ancestry proof schema). Every observation
binds its subject, producer, content-addressed `event_id` and causal `parents` (for
frontier-projected causal-DAG obligations) or build/run identity (for non-DAG technical
observations), evidence reference, result and coverage. Trusted producer sets, reviewer
grants, evaluation time, policy and expected anchors come from the recipient. An author
cannot satisfy independent review by declaring a second writer.

| Proposed obligation | Required independent evidence |
| --- | --- |
| Source binding | Git objects and exact trees of `B` and `I` (`tree(B)` and `tree(I)`) match both build records (via declared portable target or `VerifierRebuildRecord`), independent of whether the live target ref has since advanced. |
| Reproduction | Required baseline failures and passing controls reproduce. Both builds match their own retained runs (or semantic replay equivalence on local rebuild). |
| Behavioral contract | Candidate satisfies the declared oracle on every required case. No missing or silently skipped case. |
| Attribution | Coverage meets the profile’s declared level. The demo requires one independently checked changed or deleted expression jump (Demo Step 4’s verified jump to the deleted operation on `B` satisfies this). |
| Challenges | All required counterexamples were rerun. Every distinct `challenge_id` has no unresolved blocking disposition at the selected frontier (evaluated per `challenge_id`, honoring authorized `dismissed with reason` grants). |
| Review | Required independent reviewers approved this submission under the applicable grants and quorum, with no cross-producer blocking objection erased. |

Desk’s trusted adapters verify evidence and emit observations. Axio evaluates those
observations. Reproducing a decision receipt does not authenticate its producers.
Distinguish a valid negative decision, insufficient evidence and invalid input.
None permits installation. Keep disagreements visible even when another check fails.
Test a perfectly reproducible pair built from the wrong tree, a dropped failing case,
a stale approval and a receipt generated under a more permissive policy.

### Acceptance and installation are separate actions

A reviewer can accept the design while an obligation remains open. Show the human
decision and the policy result independently. Axio evaluates the immutable `Submission`
against its verified `B`/`I` source and build observations (failing `Source binding` if the
Git objects or trees `tree(B)` / `tree(I)` mismatch the build records — matching
`axio@a612fa42` where `Subject.target` is only a ref name while `base`/`head`/`integration`
bind commits). Live moved-target freshness (`target_ref_tip == B`, where on an unmoved
target ref `tree(T) == tree(B) != tree(I)` for any non-empty patch) is enforced separately
against the target repository/branch before applying `I` at installation by re-reading the
designated review basis, policy and live target ref before conditional update (if an
optional `target_ref_tip` observation is ever supplied into a pre-install Axio check, it
must be evaluated under a distinct freshness obligation rather than `Source binding`). In
the disposable local experiment require a valid fast-forward to `I` and update the target
conditionally on the expected `B`. Abort on change. Do not claim that a Git compare-and-set
also locks a distributed review graph.

For this experiment freeze an explicitly scoped review snapshot and record what was
checked immediately before the local update. Record success, refusal or uncertain
outcome separately and reconcile by reading the resulting ref. A production adapter
needs its own authorization, concurrency and recovery design. Axio stays offline and
advisory. No merge bot or live enforcement is proposed here.

## First demonstration · The fix that almost works

Use RFC 0018’s ball, x = 100 before impact, incoming displacement 14 and contact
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

These are arithmetic expectations for a bounded stationary wall (this `0…105 × 0…32` sweep
of 3,498 cases is a strict subset of sibling RFC 0018 G0’s extended `0…106 × 0…32` Rust
matrix of 3,531 cases including reachable exact-contact state `x = 106`). They provide no
evidence about moving walls, general physics engines or unrelated source changes.
The author’s first patch must fail the full policy even if the reviewer says nothing.

## Delivery gates

This RFC authorizes **Gate G0** (Desk-side prototype harness over unmodified pinned Echo
`845b5319`) plus cross-repo design proposals (with G2/G3 permitted on frozen fixtures only).
Gates **G0–G3** are explicitly scoped to **trusted local fixtures only**. Upstream Echo
(including observed `RewriteRule::matcher` and `compute_footprint` hooks and
`matcher`-divergence enforcement), git-warp and Axio implementations require separate
upstream reviews; **G1, G1b, G4 and G5** require G0 exit evidence and explicit go/no-go
approval, and **both Gate G1b** (mandatory compile-time and runtime sandboxing plus retiring
the temporary G0 instrumentation flag via verifier-owned identical-namespace post-expansion
injection) **and the separate upstream Echo observed-`RewriteRule::matcher` /
`compute_footprint` (and `matcher`-divergence) gate** must close before G4 accepts untrusted
candidates or before the first release ships.

| Gate | Prerequisites | Owner and proof required |
| --- | --- | --- |
| G0 · Source jump *(trusted local fixtures)* | None (Desk-side prototype over unmodified pinned Echo `845b5319`; upstream Echo PR separate) | Echo (design) and Desk. Build the three collision Git revisions on the pinned stable Rust toolchain (`1.100.1`, instrumented and uninstrumented, verifying dual-build outcome parity using a verifier-controlled temporary instrumentation flag/feature paired with static rejection of `#[cfg]` / `cfg!` / `#[cfg_attr]` / `option_env!` / macro-expanded `#[cfg]` / `build.rs` env inspection — scoped strictly to trusted local fixtures and explicitly acknowledging its spoofing limit against untrusted candidates). Using `RuleExecutor::Observed` (`exec` / `ExecutionGraphView`) graph-access observation paired with verifier-injected whole-crate AST/MIR runtime expression instrumentation and build-time span extraction (`Engine::commit` at `workers = 1`, non-reentrantly borrowed thread-safe scoped collector) and canonical sub-line `B`-to-`I` edit ranges (with constant/callee handling), resolve a divergent decision to the exact edited comparison. Reject an author-annotated decoy line (downgraded to navigation hint), an executed-but-non-causal edited expression, static-check-detectable candidate instrumentation-flag probes, unannotated-callee evasion, forged index, wrong blob and stale executable; edits touching unobserved `RewriteRule::matcher` or `compute_footprint` bodies — or any transitive constant, macro or helper callee reachable from them, or any edit whose call-graph/macro reachability cannot be proved disjoint — fail closed to **Unobserved seam** / **Verification unavailable**. Verifier-owned identical-namespace post-expansion injection (on a separate verifier-pinned nightly `rustc` + `rustc-dev` toolchain) graduates as a mandatory exit criterion of **Gate G1b**, and observed `RewriteRule::matcher` / `compute_footprint` tracing plus `matcher`-divergence enforcement remain in the separate upstream Echo proposal/gate (required before untrusted G4 and the first release). |
| G1 · Portable pair *(gated on G0; trusted local fixtures)* | G0, RFC 0018 fixture contract | Desk. On a clean network-disabled second machine (using pre-vendored Cargo closure / pinned offline toolchain and trusted local fixture code until G1b sandboxing lands), open in an ephemeral scratch Git store, rebuild/replay via `VerifierRebuildRecord` (recording local `source index digest`) without minting a successor `Submission`, challenge with an unannounced speed, verify canonical request-payload matching and tape equality, preserve failures and reject a missing run. |
| G1b · Sandboxed execution *(gated on G1; required before G4 untrusted candidates / first release)* | G1 | Desk. Deliver and verify (a) isolated, resource-bounded compile-time containment for Cargo `build.rs` scripts and proc-macros, (b) isolated, capability-less, resource-bounded runtime sandboxing (OS/container or Wasm worker) for `Challenge` and `Verify`, and (c) retiring the temporary G0 instrumentation flag in favor of verifier-owned post-`build.rs` / post-macro-expansion instrumentation injected under an identical candidate Cargo feature/`cfg`/env namespace across both builds via an in-compiler `rustc_driver` (or `RUSTC_WRAPPER`) post-expansion AST/HIR/MIR injection pass on a verifier-pinned nightly `rustc` + `rustc-dev` toolchain (separate from G0’s stable toolchain) that preserves original Git-blob source spans and macro hygiene. Negative controls verify that candidate build scripts and binaries attempting network, credential or ambient filesystem access fail closed, and that candidate-side `#[cfg]` / `cfg!` / `#[cfg_attr]` / `option_env!` / `build.rs`-aliased `cfg` trace spoofing fails closed by construction. Required before accepting untrusted third-party candidates or shipping the first release. |
| G2 · Review round trip *(optional early start; frozen fixtures only)* | git-warp v20 (`8bcaaf1d`); upstream PR for snapshot/principal-auth extensions | git-warp and Desk. Isolate one `git-warp` graph per proposal with stable per-clone writer IDs (no pooled writer leases). Two replicas exchange a question, objection, concurrent approval and response in opposite orders via `Warp.as(writer).execute(...)` and `Optic` reads without writing ambient `refs/warp/*`. Reopen original coordinates after restart from an isolated persistent per-proposal review store. Check missing attachment, partial frontier and **same-writer lane truncation** (snapshot truncated before a withdrawal/objection flagged provisional/stale once the newer tip is observed). |
| G3 · Independent verdict *(optional early start; frozen fixtures only)* | Upstream Axio `axio.patch.*` PR | Axio. Evaluate the immutable code/scenario `Subject` (with `review frontier` in `Evaluation` context via normative frontier-admitted causal-subgraph projection — per-principal `Review` `(V_P, parents)` and per-`challenge_id` `Challenges` `(V_C, parents)` carrying content-addressed `event_id` and explicit causal `parents: [event_id, ...]` with zero scalar `attempt` compression — and no PR number) and `axio.patch.receipt/1`. Verify exact receipt bytes and reject malformed DAGs (cycles, self-loops, duplicate `event_id`s or dangling `parents` → `axio.patch.error/1`). Deny the first fix, stale revision, omitted challenge, wrong integration, **cross-principal `Review` non-erasure (Reviewer A’s unresolved `Adverse` event is never erased by Reviewer B’s causally later or deeper `Positive` approval)**, **earlier-frontier blocking objection after frontier advance (`F1` → `F2`)**, **partial quorum (1 of 2 required reviewers)**, and **multi-challenge non-erasure (`alice` accepting `ch-2` does not clear her unresolved blocking `ch-1`)**. Retain as **permanent Gate G3 conformance/regression fixtures** covering all five causal-evaluation invariants: (1) **asymmetric `(2+1)` unmerged concurrent `Challenges` objection (`G1`)** (`e0(alice, Adv) -> e1(alice, Adv) -> e2(bob[dismiss], Pos)` concurrent with unseen `e0 -> e3(carol, Adv)` → `Unknown / evidence.contradiction`, never `Met`), (2) **multi-device `(2+1)` concurrent `Review`** (`a1(Adv) -> a2(Pos)` concurrent with offline `d1(Adv)` → `Unknown / evidence.contradiction`, resolving cleanly to `Positive` once merged), (3) **merged-diamond liveness (`G3` positive control)** (`e0(alice, Adv) -> {e1(alice, Adv), e3(carol, Adv)} -> e2(bob[dismiss], Pos, parents=[e1, e3])` → `Met` with zero artificial deadlock), (4) **unauthorized tail (`G4`) and unauthorized dismissal controls** (unauthorized `eve` after `carol`’s unseen `Adverse` yields `Unknown / evidence.contradiction` alongside `bob`’s concurrent dismissal, unauthorized `eve` alone after `alice`’s `Adverse` yields `Failed / evidence.adverse`, and unauthorized `eve` concurrent with `bob`’s valid dismissal yields `Met` with no unprivileged DoS), (5) **withdrawn challenge dismissal (`1E`) and multi-dismisser clearance** (`alice: Adv -> bob[dismiss]: Pos -> bob: withdrawn (Neutral)` → `Failed / evidence.adverse`, never `Met`, whereas withdrawing `bob`’s dismissal when another active authorized clearance by `dave` covers `alice`’s objection remains `Met`), (6) **multi-device concurrent retraction** (`a1(alice, Adv) -> p0(bob[dismiss], Pos) -> { p1(bob[dismiss], Pos) || n1(bob[dismiss], withdrawn/Neutral) }` → `Unknown / evidence.contradiction`, resolving cleanly to `Met` or `Failed` once merged), (7) **multi-actor ordinary-reviewer preservation (sequential and concurrent)** (`alice` and `carol` both emit `Adverse` without dismiss grant; `alice` self-accepting leaves `carol` `Failed / evidence.adverse`), (8) **sticky-`Adverse` and withdrawn-only controls** (`Adverse -> withdrawn` stays blocking on `Review`, withdrawn-only `Challenges` with zero `Adverse` events and passing rerun yields `Met`, and `withdrawn` on `Review` cancels only the producer’s own causally preceding `Positive` approval without blocking a satisfied 2-of-3 quorum), and (9) **permutation invariance** (equivalent causal histories under arbitrary event-list and `parents`-list serializations produce identical evaluations and receipts). Also verify sequential/concurrent approvals from distinct bases satisfy a 2-of-2 quorum at `F_eval`, advancing `review frontier` preserves technical observations, and existing `merge/1` and `release/1` behavior is unchanged. |
| G4 · Modify and return *(gated on G0–G3; G1b and upstream Echo observed `matcher`/`compute_footprint` gate required for untrusted candidates / first release)* | G0–G3, G1b and upstream Echo observed `matcher`/`compute_footprint` gate (for untrusted candidates / first release), RFC 0018 | Desk. Materialize the successor via human/editor edit in an isolated worktree (no automated AST-to-Rust synthesis), rebuild, rerun all 3,498 cases and the returned challenge while encapsulating RFC 0018 CBOR and Axio JCS blobs verbatim. Demonstrate approval invalidation on successor submission and a target moving before installation. Untrusted third-party candidates and first-release readiness require closing both Gate G1b (sandboxing + identical-namespace post-expansion injection) and the separate upstream Echo observed-`matcher`/`compute_footprint` gate (until that upstream Echo gate lands on trusted local fixtures, edits touching `matcher` or `compute_footprint` bodies, any transitive constant, macro or helper callee reachable from them, or any edit whose call-graph/macro reachability cannot be proved disjoint fail closed to **Unobserved seam** / **Verification unavailable**). |
| G5 · Second domain *(gated on G0–G4; G1b and upstream Echo observed `matcher`/`compute_footprint` gate for release)* | G0–G4, G1b and upstream Echo observed `matcher`/`compute_footprint` gate (for release), merged #140, RFC 0019 | Desk and Echo. Review a chat policy change from RFC 0019 using the same submission, source, discussion and decision contracts. Prove an eligibility change can leave the winner unchanged (in Desk #140 at `11c8e061`, chat bid eligibility runs inside observed `execute_resolve_bids` rather than `matches_resolve_bids`, so G5’s trusted chat fixture does not depend on upstream `matcher` hooks, while general instrumented Echo applications in untrusted G4 and the first release remain gated on the upstream Echo observed-`matcher`/`compute_footprint` gate). |

G2 and G3 can start with frozen fixtures. Require G0 before investing in the complete
viewer. If operation attribution fails, ship rule navigation with an explicit limit.
If the clean receiver needs the author’s machine, withhold standalone status. If
git-warp cannot establish the requested review basis, keep comments readable and
withhold approval claims. If Axio lacks the new profile, show **Not evaluated**.

## Source baseline and editorial status

The implementation survey pins Echo `845b5319`, git-warp `8bcaaf1d`, Axio
`a612fa42` and Desk’s PR #140 (inspected at `11c8e061`, since merged into `main` at
`d93cccd3` with identical `experiments/group-chat-graph-model/` files). Links above target
those snapshots. James Ross proposed interactive patches. Codex drafted this design. The
bounded arithmetic was checked separately. No cross-repository build, portable review
exchange or live integration is claimed.
