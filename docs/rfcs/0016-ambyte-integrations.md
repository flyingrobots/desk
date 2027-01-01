---
title: "RFC 0016 · Six projects from Ambyte"
summary: "Let an authored Ambyte program ask six bounded questions and retain what each answer covers."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-18
related: [0014-agent-capability-discovery.md, 0015-warp-drive.md, adr-ambyte-integrations.md]
---

# RFC 0016 · Six projects from Ambyte

**Editor’s Edition · Proposed for review**

Ada brings a score into Desk and asks Ben to write a variation. Ben’s agent may see the names of the instruments. Ada wants to keep the lyrics private. She would like to know which version the agent saw, what it was allowed to see, what it changed, and whether the new arrangement meets her release rules.

Start with a slightly different file. Give Graft a small source file in a language it can actually outline. Hide a sentinel inside a function body. Give Ben the right to see the outline. Let him write an Ambyte program to find a symbol. Verify that the body never enters his prompt, program input, history projection or diagnostics. Repeat after the authority changes.

That is the first integration. A good demo lets Ben succeed once and explains why he can no longer do it. An unsupported score format must refuse the outline or use a separately approved projection. It must never fall back to showing the lyrics.

## Decision

Offer **six independently testable Ambyte lawpacks under a shared Desk contract**. Each provider starts with its own verified application profile and two small example intents. Desk selects the correct profile for the project program. Compose a larger root only when the locked dependency closure and target support it. The application owns the integration vocabulary. Each upstream project keeps its semantics, evidence format and release cadence.

There are two useful calls. A program can construct a typed request for a bounded answer. Given an admitted answer it can compute a recommendation. The host handles the interval between them. It resolves the opaque selection, acquires or verifies the evidence, applies disclosure policy, and admits the result as input to a new deterministic evaluation. For a frozen question, both evaluations can run offline. A function cannot perform an undisclosed lookup, fetch missing data, grant its own request or mutate the underlying service.

A read-only pilot still has host activity. A provider may read files, log telemetry or update a local cache. Isolate its state, record the observation and count those calls in the [outside-tick audit](../../audit/outside-echo-audit.md). A playback, merge, publication, task edit, grant issuance or disk export always needs a separate decision and its own evidence.

## What the six operations mean

All names below are **proposals for Desk’s Ambyte SDK**. Each row requires an actual upstream implementation against frozen inputs, a compiled Ambyte consumer, and an independently checked output before it can appear as available. The host must label examples and fixtures separately from working routes.

| SDK operation | Typed question | Minimum usable answer | What remains undecided |
| --- | --- | --- | --- |
| `remit.decide` | May this actor perform this action for this principal at this historical position, on this evidence? | One of `Authorized`, `Denied`, `Underdetermined`, `Inconsistent`, plus a scoped basis and permitted explanation | Whether the host issues a fresh, one-use grant |
| `graft.outline` | Which symbols in this immutable source selection may this audience inspect within the read budget? | A bounded outline, source and policy binding, coverage and receipt | Whether the body may leave the host or the file may change |
| `cas.inspect` | Did the adapter verify the selected asset all the way through its manifest and payload? | Asset identity, exact byte count, digest algorithm and value, coverage of the verification | Retention tomorrow, publication and permission to open the asset |
| `warp.observe` | What did this observer read on this lane at the chosen frontier? | Scoped basis, bounded readings, terminal observation receipt, completeness | Global absence, or which concurrent edit should win |
| `tasks.frontier` | Which issues are actionable under this captured graph, selection and policy? | Ranked issue references, visible blockers, source coverage and capture identity | Work assignment, closing an issue or permission to edit GitHub |
| `axio.evaluateMerge` | What does the offline merge profile conclude about this exact candidate and evidence set? | Original verdict, policy and candidate binding, missing evidence and verification outcome | Enforcement, a merge, or publication |

*Table 1. Ambyte can use the answer without gaining the underlying host authority.*

### A working program has to earn the name

The following sketch describes a pair of ordinary source-level intents. It is contract notation. Syntax, identifiers and provider lowering must pass the pinned compiler before a generated example becomes model advice.

```text
requestOutline(selection, wantedSymbol) -> OutlineQuestion
  return graft.outline(selection, wantedSymbol, maxSymbols = 16)

checkOutline(admittedView, wantedSymbol) -> Finding
  if admittedView.status != Available  return CannotInspect
  if matching symbol is visible         return Seen(symbolRef, viewRef)
  if coverage != Complete               return Unresolved(viewRef)
  return AbsentInView(viewRef)
```

*Listing 1. The last answer concerns the disclosed view. Hidden symbols stay hidden even when the authorized view is complete.*

The host selects the principal, project, audience, grant, envelope and target bytes. A source program may request less, never more. Its output is data. A program returning a record shaped like a Remit decision cannot establish a Remit decision. Keep a host-maintained association between the verified envelope, exact invocation, admitted input bytes and output digest. Show “model recommendation” beside authored output and “checked provider answer” only beside the independently validated observation.

### Common protocol

1. **Discover.** Use [RFC 0014](0014-agent-capability-discovery.md). Freeze a visible catalog generation with operation, effective bounds, route, provider build and input/output contract digests. Discovery reads no project contents. A compiler import alone means declared. Enable only the exact operation and profile whose build, invocation and verification tests passed.
2. **Ask.** An authored question selects a visible, opaque reference, an operation-specific projection and a smaller budget. Desk binds it to the project, caller, intended recipient, immutable subject, applicable policies, source basis and a host-issued invocation. Reject incompatible subject types. References do not imply grants.
3. **Acquire.** A dedicated adapter answers from a pinned local capture. Verify native results using each provider’s native framing. Record the evidence identity, acquisition method, requested scope, actual coverage and version. For a live source, future work must freeze an observation before it can be used. No runtime call to a live service belongs inside Echo evaluation.
4. **Disclose.** Recheck authority just before releasing a view to a program, human, remote model or handoff. These are separate recipients. Strip hidden handles, counts, paths and digests. Return one indistinguishable public refusal for a hidden or nonexistent resource outside scope. Apply the same rule to logs and denial explanations. Retain restricted originals only when permitted.
5. **Admit.** Verify the provider, schema, bytes, budget and request association independently. Record the immutable disclosed view and provenance when it will influence future project state. Evaluation can remain pure. A later state change references that admitted input in its own tick. Reuse requires a current disclosure grant. A changed audience invalidates the prior projection.
6. **Replay.** Supply retained bytes to the pinned consumer with adapters disabled. A missing view yields `MissingRetention`. A changed policy can prevent new disclosure while private historical verification still succeeds. Retrying a question with an updated basis creates a new answer. Record both.

The operation envelope binds version, request ID, subject kind, subject reference, source basis, profile digest, provider build, policy digest, projected payload digest, coverage, native evidence reference, verifier result and expiry context. Carry the audience binding privately. Hash the canonical versioned wrapper with domain separation. Preserve native bytes separately. Re-encoding Axio’s JCS bytes, a git-cas locator or a Git object ID into a shared string does not independently verify them.

**Starting limits.** One operation and one immutable subject per question. Cap the canonical question at 4 KiB, the entire disclosed envelope at 32 KiB, repeated items at 64 and diagnostics at 512 bytes. Restrict v1 host evidence reads to 8 MiB per invocation, with a separately declared finite evaluation budget. Limit the sum across an eight-question turn to 256 KiB of disclosed envelopes and 16 MiB of acquired data. Include errors and metadata. Apply the smallest SDK, provider, installation or caller limit. Stop acquisition at the limit. Reject or explicitly mark partial output. A partial view cannot support a negative finding. Do not page in hidden data to answer a smaller question.

### Failure is part of the API

| Condition | Public answer inside the authorized scope | Host behavior |
| --- | --- | --- |
| Build or compatible provider missing | `Unavailable` | Remove the executable example and show the missing prerequisite locally |
| Subject, grant or question changed | `StaleBinding` | Require a new request against the displayed basis |
| Unsupported format or incomplete evidence | `Unsupported` or `Incomplete` | Preserve source meaning and actual coverage. Offer a narrower request only if one can work |
| Tampered or unverifiable answer | `Unverified` | Quarantine the answer. Never promote it to a trusted observation |
| Missing retained input | `MissingRetention` | Explain which replay step is blocked without silently reading the present |
| Provider-specific valid uncertainty | Native judgment | Preserve it even when transport and verification succeed |

*Table 2. A verified Remit answer can be Underdetermined. A missing Remit adapter cannot supply that answer.*

## Provider contracts and first tests

### 1. Remit decides a question of authority

Use the [portable cases and Rust evaluator](https://github.com/flyingrobots/remit/tree/d45bbce4ed2c92ffefb01f47d496d87a1a8c19e0). Host-authenticate evidence, scope, register completeness, policy, basis and expected verifier inputs. Run the withdrawal case twice. With a complete register the result is Denied. Remove the evidence that rules out another route and require Underdetermined. Preserve conflicting testimony under Inconsistent. Verify an old authorized decision after withdrawal. Show that a later grant check still prevents release.

### 2. Graft limits disclosure

Use [`callGraftTool` with `file_outline`](https://github.com/flyingrobots/graft/blob/4b186787fa073a4393bc3d01e4c9921ee3e9400e/README.md) against a host-owned, read-only fixture containing the admitted revision. Bind the result to source digest, policy, tool schema, language support and requested range. Require a receipt for this route. Ordinary governed repository reads lack that receipt. Test one visible declaration, one secret sentinel inside a body and a language the provider cannot outline. If a tool would return a complete small file, reject that result before disclosure. Never give the agent the staging path.

### 3. git-cas verifies content

Use [application assets](https://github.com/git-stunts/git-cas/blob/2c9ea4d8b021b7cff4a9baf9ecd4e7ae9a4122a8/docs/API.md) and a caller-approved handle. Stream from `cas.assets.open` into a bounded verifier, confirm ordered chunks and expected identity, then check the final byte count and digest. Return metadata. A valid manifest with a missing final chunk is incomplete. An interrupted verification cannot assert full payload coverage. Pin any retention obligation separately. Leave publication to [WARP Drive](0015-warp-drive.md), which has stricter collision and durability semantics.

### 4. git-warp observes one lane

Use the [Runtime and Lane observer](https://github.com/git-stunts/git-warp/blob/8bcaaf1dc35741533e8842b553e7026a43103061/README.md) against a frozen local history. Bind the observation to the actual observed frontier. Consume readings and inspect the terminal receipt. Cancel after the first reading in a two-reading case. A visible first value can support “seen,” while a missing second value cannot support “absent.” Reject a claim about a frontier the backend cannot reproduce. Keep this coordinate distinct from Echo’s tick and project file revision.

### 5. Taskalisk computes the next available work

Use [captured plans and offline replay](https://github.com/taskalisk/taskalisk/blob/1b79921cbface19a81bad31c3d99b7a328f611c4/README.md) with the captured scope, issue states, trusted repositories and policy. Compare projected order and blockers with the native offline result. Reopen a blocker in a new fixture. The old page must remain reproducible. Treat a missing external prerequisite as unresolved. Never convert a truncated page into a global answer about the entire project. Model workstreams as views over existing issues. They cannot unblock a task.

### 6. Axio evaluates a merge offline

Use [Axio’s offline merge evaluator and verifier](https://github.com/flyingrobots/axio/blob/4a25629fdd0156458fc057b17f17b48935da8e77/README.md) in shadow mode. Bind repository, policy, candidate head, capture identity and native receipt bytes. Compare the Ambyte-visible result to the independently verified native record. Change one evidence byte, remove a required check and supply yesterday’s good receipt for a different head. None can yield a verified favorable result for today’s candidate. Preserve the difference between a valid adverse verdict and a failed verification. Release evaluation, GitHub writes and live enforcement remain out of scope.

## Build, verify and retire

Follow the [Ambyte authoring workflow](https://github.com/ambyte-lang/ambyte/blob/b553eff246371a47eadfd3695072e1487a018dce/docs/topics/lawpack-authoring/README.md) and [Desk’s SDK design](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/rfcs/0006-desk-sdk-and-lawpack-architecture.md). Suggested repository layout is `sdk/evidence/` for the authoring document, ordinary source modules, example intents, negative vectors and a provider matrix. Give the pilot its own version and digest. Avoid changing existing `desk.sdk@1` semantics. Use ordinary source helpers wherever the profile already expresses them. Require new intrinsics only with an explicit provider and a conformance case.

Each release record identifies the application root, closure, compiler, target ABI, provider, verifier, schema, source digest, native fixture, projected fixture and effective limits. Install generations atomically after verification. Build with missing, stale and conflicting dependencies. Refuse unsupported combinations. A successful declaration build still needs execution evidence. Disable one failed provider without changing historical meanings. An optional component cannot disable ordinary offline editing.

[Echo’s graph operations](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/docs/topics/EchoWarpLawpack.md) use `echo.dpo@2` and rely on the host to narrow caller scope. That interface alone cannot open a disk path or authorize a git-warp observation. [Ambyte’s typed pipeline decision](https://github.com/ambyte-lang/ambyte/blob/b553eff246371a47eadfd3695072e1487a018dce/docs/design/adr-typed-pipeline-composition.md) permits a bounded experiment. The first implementation coordinates independent questions in Desk. It makes no claim about a production cross-binary pipe.

### Red to green

| Stage | Required evidence | Block expansion when |
| --- | --- | --- |
| I00, I07, I08 | A fresh agent can discover, author, compile, run and verify a bounded question and consume a view through the real SDK | Generated examples drift, fabricated output gains authority or acquisition occurs during replay |
| I01–I06 | Six sets of frozen native answers, adversarial controls and audience-specific expectations | A fixture is self-certified or omits its uncertainty case |
| A01, A03 and A08 | Remit and Graft in one private project. One authorized outline, one withdrawn request, zero body disclosures | Success depends on a prompt convention, a live path or unchecked testimony |
| A04, A05, A06, A02 | A real Ambyte consumer of each remaining operation, independently compared to the native output | Cancellation, incompleteness or a shifted basis becomes success |
| A07 | Six separately selectable operations in a fresh installation. Rebuild, verify, revoke and replay the same evidence set with all provider adapters disconnected | A single failure turns other routes into authority or replay performs any provider call |

*Table 3. Task identifiers are local plan keys. A provider can ship behind its own switch once its acceptance evidence exists. The six-provider claim requires all six.*

### One complete review

Have Desk import one tiny TypeScript file. Ask Remit about the right to show a declaration. Obtain independent host permission. Let Graft expose that declaration, git-cas verify a separately staged artifact, and git-warp show a bounded observation of the same subject at a named historical basis. Require explicit evidence linking bytes and coordinates. Let Taskalisk identify the next unblocked review task and Axio judge the frozen candidate. Present six answers with their own evidence links. A new commit invalidates the current merge claim while leaving the earlier observation inspectable. No merge button belongs in this demonstration.

## Alternatives and consequences

A universal `run(tool, json)` import would make the compiler blind to units, scope, budget and effect class. Rewriting each evaluator in Ambyte would create six additional implementations to maintain. Begin with native providers, verified read-only projections and narrow authored requests. If a native provider lacks a suitable bounded API, keep the operation unavailable, attach a failing reproducer and open a narrowly scoped proposal with that project’s owner.

## Colophon

Codex drafted this Editor’s Edition on December 18, 2026. Operation names, capacities and rollout order are recommendations. The linked upstream revisions establish the starting capabilities. Their maintainers have made no commitment to this integration.
