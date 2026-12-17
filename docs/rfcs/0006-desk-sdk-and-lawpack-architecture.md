---
title: "RFC 0006: Desk SDK and Lawpack Architecture"
summary: "Let agents publish reusable Ambyte modules and compose independently verified tools through typed, bounded pipelines."
type: rfc
status: accepted
visibility: private
authors: [James Ross]
created: 2026-12-16
related: [0002-event-bus.md, 0003-echo-application-execution.md, 0004-model-observation-and-projections.md, 0005-agent-execution-model.md]
---

# RFC 0006 · Desk SDK and Lawpack Architecture

**Accepted.** The [ratification record](desk-sdk-ratification-decision.md) records the approved scope and remaining gates.

Ada builds a tool that selects unresolved tasks. Ben builds one that groups tasks by owner. A third agent, Cleo, needs a list of each owner’s outstanding work. Can Cleo write the connection between the two tools and leave both implementations alone?

Unix gives us a useful convention. Write a program that does one job well and make its output useful to the next program. Desk can carry that convention into Ambyte by making the value, its bounds and its meaning explicit at each connection.

**Decision.** Adopt a Desk SDK built from application-owned lawpacks, importable pure Ambyte modules and a scoped catalog of executable tools. Prove source composition first. Charter an Ambyte design experiment for typed composition of separately compiled operations. Limit that experiment to pure stages over finite values. Require a separate decision before introducing live reads, effects or streams into pipelines.

## Contents

- [1. Three meanings of reuse](#1-three-meanings-of-reuse)
- [2. The existing boundary](#2-the-existing-boundary)
- [3. What belongs in the SDK](#3-what-belongs-in-the-sdk)
- [4. The authoring experience](#4-the-authoring-experience)
- [5. The contract at a pipe](#5-the-contract-at-a-pipe)
- [6. Who implements the extension](#6-who-implements-the-extension)
- [7. Publication, authority and memory](#7-publication-authority-and-memory)
- [8. Beyond pure pipelines](#8-beyond-pure-pipelines)
- [9. Proof before adoption](#9-proof-before-adoption)
- [Appendices](#appendices)

```mermaid
mindmap
  root((Desk SDK))
    Pure source modules
    Verified operations
    Typed pipelines
    Coverage and budgets
    Publication and authority
```

_Figure 0.1. The proposal connects source reuse and executable composition through shared contracts._

## 1. Three meanings of reuse

The reuse mechanism depends on what Cleo can access and what must be built.

| What Cleo wants | Mechanism | What gets built |
| --- | --- | --- |
| Run Ada’s tool on new input | Execute its immutable reference under RFC 0005 | Nothing |
| Use Ada’s algorithm inside a new program | Import Ada’s separately published pure module with a digest pin | A new executable from the linked source |
| Connect Ada’s and Ben’s existing executables without source access | Compile a typed pipeline against their pinned operation contracts | A new plan that references unchanged executable artifacts |

_Table 1.1. Three reuse mechanisms and what each builds._

The third row is a proposed language and runtime extension. The second row already has a compiler contract. A successful demonstration of either row cannot stand in for the other.

The model still has exactly two tools. **ambyte compile** accepts authored source through Desk’s controlled build interface. **ambyte execute** runs an admitted library operation or, once supported, an admitted plan. Discovery uses the bounded initial catalog or an authorized query through execute. The agent receives no linker, shell or general-purpose process launcher.

## 2. The existing boundary

At Ambyte f3f7bf12[^source-1], the language specification[^source-2] explicitly rejects imported intent entries with `ImportedIntent`. It permits dependencies to expose their own types and pure functions through an explicit alias. A library author who puts a helper and an intent in the same file has therefore produced a poor source dependency.

**Publish the reusable part separately.** Put pure functions and types in an intent-free module. Put the operation’s input, profile, basis, budget and result boundary in an entry module that imports it. Two independently authored entries can consume the same helper. A tool for which only an executable is available remains eligible for direct execution under RFC 0005.

| Existing mechanism | Rule for Desk |
| --- | --- |
| Authenticated source closure[^source-2] | Supply the entry first and every reachable dependency explicitly. Use Ambyte’s framed source identity. Even a comment changes the source pin. |
| Source functions[^source-3] | Use supported first-order, nonrecursive functions. No assumption of function values, recursive calls or shell-style commands. |
| Application build[^source-4] | Supply a rooted lawpack closure, selected target and provider. Verify provider support for the source-closure input form. |
| Lawpack authoring[^source-5] | Author reviewable application definitions and generate canonical artifacts with Ambyte’s tooling. |
| Lawpack support[^source-6] | Declarative adapters describe supported mappings. An effect declaration alone cannot implement a host operation. |
| Result projections[^source-7] | Require a verified public result for the selected operation. Never wire a downstream input to internal provider state. |

_Table 2.1. Existing Ambyte mechanisms and the rules Desk follows._

The reviewed source closure permits at most 64 units including the root, 1 MiB of original source in aggregate and 32 units along any import path. Desk may narrow those limits. The compiler rejects cycles, missing or disconnected units, duplicate package coordinates and pin mismatches. There are no implicit transitive re-exports. These limits apply to source linking. A plan referencing binaries needs its own enforced budgets.

## 3. What belongs in the SDK

Use lawpacks for shared semantic contracts. Use ordinary source modules for algorithms. Reserve provider and host work for behavior that needs execution support. A useful helper can enter the library without creating a new lawpack.

| Proposed surface | First useful responsibility | Implementation boundary |
| --- | --- | --- |
| `desk.text` | Bounded text and byte transformations | Pure modules over supported types and primitives |
| `desk.tasks` | Stable task identities, bounded task pages and completeness information | Shared types and pure helpers first. Live Taskalisk reads require an admitted observer. |
| `desk.tools` | Discover compatible operations and their pins | Initial catalog from the host. Later an authorized bounded query. |
| `desk.memory` | Recall relevant claims and propose interpretations | Think integration under the current Kitten’s scope |
| `desk.workspace` | Read a selected document at a declared basis | Explicit observation implementation |
| `desk.ui` | Produce a structured report for a Wesley UI binding | Pure result projection first. Interactive requests require a separate host contract. |

_Table 3.1. Candidate SDK surfaces and their implementation boundaries._

These names describe candidate SDK surfaces. They do not imply six independently installed lawpacks. Start with one application root and one target for the pilot. Include only dependencies reachable from that root. If two helpers require incompatible roots, report the conflict. Desk must not concatenate manifests or synthesize new authority to make the build work.

A published SDK profile identifies its lawpack closure, target, provider and supported operations. Advertise precise support levels per operation. A declaration can exist before an executable binding. An operation eligible for execution can still be unavailable to a particular caller. Supply short signatures, bounds, named failures, examples and unresolved requirements within the session’s discovery budget.

## 4. The authoring experience

### A. Source composition with today’s language

Ada publishes a pure module, and Ben publishes another. Cleo’s entry imports both. The example below illustrates the intended source shape using bounded bytes from the range assembly fixture[^source-8]. Import pins are placeholders. This listing is not a compiled fixture.

```text
package desk.example.assemble@1;

use module tools.join@1 digest "<join source pin>" as join;
use module tools.finish@1 digest "<finish source pin>" as finish;

fn assemble(a: Bytes<max=8>, b: Bytes<max=8>) -> Bytes<max=17> {
  let body = join.pair(a, b);
  return finish.line(body);
}
```

_Listing 4.1. Illustrative source composition with placeholder module pins._

The entry intent supplies the approved profile and budget. Ada’s pair returns at most 16 bytes. Ben’s line accepts at most 16 and appends one newline byte. If Ben accepts only 15, the build must fail even when the demonstration input is short. Verify actual compiler diagnostics and provider support in Gate 1.

The final artifact contains linked meaning. At runtime there is one selected operation. Neither original executable is invoked. If only Ada’s binary is visible, this route is unavailable. Do not reconstruct private source or claim that recompilation reused the original executable.

### B. Proposed Ambyte pipelines

For independently compiled tools, propose a pipeline declaration with a static list of pinned operation references and a typed value at each edge. The following syntax is a design sketch. It is deliberately outside the current grammar.

```text
use tool tasks.open@1 digest "<release pin>" as open;
use tool tasks.by_owner@1 digest "<release pin>" as owners;

pipeline outstanding(input: TaskPage) returns OwnerReport {
  return input |> open.select |> owners.group;
}
```

_Listing 4.2. Proposed pipeline syntax for independently compiled operations._

Here a release pin illustrates exact selection. The Ambyte design must specify which existing identity binds the selected operation, interface, package and verification evidence. If a release digest alone cannot identify them unambiguously, require the remaining references explicitly. The Desk catalog label never participates in runtime resolution.

The first form accepts one input value and produces one result. A record carries several fields. It has no implicit conversions, environment variables, hidden reads, dynamic lookup or arbitrary code loading. An author needing a conversion supplies an explicit checked pure stage. Consider ordinary function-call pipe syntax separately. Desugaring a pipe to nested calls would improve readability but would not provide binary reuse.

```mermaid
flowchart TD
    A["Ada · verified open.select"] --> Catalog["Scoped tool catalog"]
    B["Ben · verified owners.group"] --> Catalog
    Catalog -->|Pinned interfaces| Compile["Cleo compiles outstanding"]
    Compile --> Plan["Verified plan and dependency closure"]
    Plan --> Run["Fresh admission for this invocation"]
    Run --> Select["Run open.select"]
    Select -->|Bounded TaskPage| Group["Run owners.group"]
    Group --> Result["OwnerReport with coverage"]
```

_Figure 4.1. A verified plan pins two operations that execute under fresh admission and preserve result coverage._

## 5. The contract at a pipe

A stage must accept every successful value the upstream contract can produce. One passing example cannot establish compatibility. The first checker may require exact type identity and support only proven bound widening. Refuse undecidable compatibility with an actionable diagnostic.

| Check | Required behavior |
| --- | --- |
| Identity | Resolve exact package, operation, projection, verification evidence and dependency pins. Reject unavailable or withdrawn entries. |
| Types | Respect nominal identities, field requirements, scalar bounds and all result variants. Similar names or JSON shapes are insufficient. |
| Meaning | Preserve units, source identity and coverage where relevant. Use shared SDK types or an explicit conversion. Static typing cannot establish undocumented domain meaning. |
| Effects | Permit only the verified pure subset. Unknown behavior blocks composition. A pure-looking result says nothing about how it was produced. |
| Failures | Stop on a failed stage. Preserve its position, operation and declared failure. Do not pass a diagnostic or truncated value downstream as success. |
| Resources | Bound stage count, cumulative work, retained input and output bytes, intermediate storage and evidence size. Enforce the same limits during execution. |

_Table 5.1. Checks that establish compatibility and execution bounds at a pipeline edge._

### A result can be accurate and incomplete

Suppose the source supplies the first 100 of 800 tasks. Filtering that page cannot establish that all blockers have been found. The proposed task contract carries source identity, basis and coverage with the rows. The selector preserves coverage. The grouping tool labels the report as partial or refuses it when complete coverage is required. A conversion that discards coverage cannot produce a certified complete report.

For Gate 2, test an empty complete page and an empty partial page. The resulting reports must remain distinguishable. The compiler can check that a coverage field exists. Tests or stronger validated semantics must establish that a tool preserves its meaning.

### Charge the whole pipeline

For a linear plan, add the conservative work bounds of every occurrence plus validation, transfer and projection costs. Calling one immutable operation twice consumes two invocations. Account separately for peak live bytes, including overlapping input and output buffers, decoding, retained evidence and any host copies. Use checked arithmetic. Refuse unknown ceilings, overflow or a plan outside the request budget.

Start with a straight line of leaf operations. A composed plan can be saved and executed as a tool. Using one plan inside another is a later extension requiring transitive expansion, cycle detection and aggregate accounting. No parallel branches, automatic retries or unbounded streams in the first version.

**Composition must be closed under the same contractual obligations as its constituents.** A successfully verified composition SHOULD expose the same operation contract as a primitive executable, making it eligible for further composition. Nested composition MUST preserve dependency identity, aggregate resource accounting, authority requirements and failure attribution. The companion Ambyte proposal must carry this long-term requirement so a shared library can accumulate reusable compositions.

## 6. Who implements the extension

The extension spans the compiler, target tooling, host, and Desk.

| Owner | Responsibility |
| --- | --- |
| Desk | Discover authorized candidates, provide pinned dependencies, enforce request limits and explain selection and failures. |
| Ambyte | Define source syntax, operation import rules, canonical plan identity, static compatibility, cost obligations and precise source diagnostics. |
| Target provider and verifier | Specify and independently check the binding between plan, actual stage artifacts, public results and supported execution class. |
| Echo host and runtime | Resolve the verified closure under current policy, execute supported stages with actual limits and return evidence appropriate to the operation class. |

_Table 6.1. Responsibilities across Desk, Ambyte, the target, and Echo._

**Keep the existing imported-intent refusal.** An intent is an execution boundary with its own requirements. A dedicated operation reference lets the compiler preserve that boundary. Removing the refusal and treating every intent like a source function would erase the distinction this proposal needs.

For the experiment, compare a checked sequence of existing public pure evaluations with a provider-native plan. Use the former as a reference for values and failure behavior. A host loop cannot by itself establish Ambyte plan verification or Echo admission. Do not ship a private Desk interpreter as the language implementation.

## 7. Publication, authority and memory

Extend the RFC 0005 catalog with explicit availability of source modules, executable operations and, eventually, plans. An entry may offer several forms. Publishing a program automatically retains its verified pair under the existing visibility rules. Sharing source requires separate permission.

The host checks the current caller’s authorization for the composition and each underlying use. A plan cannot widen access to a hidden operation, retain a previous author’s grant or disclose protected arguments through logs. Recheck dependencies before use. A withdrawn dependency blocks new executions of existing plans. Never silently upgrade one stage.

Desk records the plan identity, ordered stage identities, dispositions, budget use and protected evidence references. Reuse native runtime identifiers where present. Pure evaluation produces evaluation evidence. Claim a causal receipt only when the runtime actually supplies one.

The Agent Kitten may remember why it preferred a tool through Think. That preference does not establish compatibility or authority. Discovery, memory and admission remain separate decisions.

Following the accepted settings decision, each committed catalog mutation produces one filtered change set per matching subscription at most. Filter before queue admission and serialization. If a view falls behind, rebuild its scoped projection without compiling or running the tool again.

## 8. Beyond pure pipelines

An external read introduces a basis and an observation scope. Two individually valid reads may refer to incompatible histories. An effect introduces a commitment boundary. A later failure cannot roll back a previous commit by implication.

For example, “select tasks, draft a report, publish it” may safely produce a proposed report through pure stages. Publishing it needs a separately admitted action. Before allowing effectful pipelines, specify read consistency, current authority, idempotency, cancellation, partial completion, reconciliation and what evidence survives a crash. Keep this work independent of the pure composition decision.

## 9. Proof before adoption

The gates distinguish existing source composition from the proposed binary pipeline extension.

| Gate | Experiment | Pass condition |
| --- | --- | --- |
| 0 · Baseline | Reproduce RFC 0005’s public build and pure consumer with locked producer inputs. | One verified pair executes successfully under the selected target. |
| 1 · Source | Two agents independently publish intent-free modules. A third imports them into a new entry. | Real application build and verified evaluation match an independent byte reference at empty and maximum inputs. Confirm both original module pins. |
| 2 · Domain fit | Compose selection and grouping over synthetic bounded task pages. | Preserve task identities and coverage. Report unsupported compiler or SDK features explicitly. |
| 3 · Binary reuse | Give Cleo operation contracts and execution rights without source access. Compile a plan, restart and execute it. | Two unchanged stage artifacts, zero stage recompilations, zero source fetches for those stages, one verified plan and fresh use decisions. |
| 4 · Refusal | Change a pin, narrow a bound, substitute a projection, withdraw a dependency, exceed work and fail stage one. | Refuse at the responsible boundary. No downstream call after failure. No successful partial report. |

_Table 9.1. Evidence required before adopting each kind of composition._

Retain source or protected references, pins, compiler and provider versions, diagnostic spans, stage invocation counts and output comparisons. Measure composition cost separately from execution cost. Run the same inputs through direct calls and the plan. Explain every difference.

**Authorized scope.** Run Gates 0–2, beginning with the pinned Ambyte/Echo compatibility witness in Gate 0. Draft the companion Ambyte language proposal for Gates 3–4. Implementation of Gates 3–4 remains pending that proposal. The pilot succeeds only if a third agent can solve a new problem without copying either contributor’s implementation.

## Appendices

### Sources and status

This draft reviews pinned contracts. No compilation, provider compatibility or agent experiment is claimed.

- [RFC 0002 · Event Bus](0002-event-bus.md)
- [RFC 0003 · Echo Application Execution](0003-echo-application-execution.md)
- [RFC 0004 · Model Observation and Projections](0004-model-observation-and-projections.md)
- [RFC 0005 · Agent Execution Model](0005-agent-execution-model.md)
- Echo public pure evaluation reference[^source-9]

### Colophon

Written by James Ross on December 16, 2026. Codex (GPT-6) prepared the editorial formatting for review. The ratification record documents the approval and implementation gates.

[^source-1]: [1] “Ambyte README,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/README.md).

[^source-2]: [2] “Edict language specification,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/SPEC_edict-language-v1.md).

[^source-3]: [3] “Source functions,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/compiler-spine/source-functions.md).

[^source-4]: [4] “Compiler CLI,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/cli/README.md).

[^source-5]: [5] “Lawpack authoring,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/lawpack-authoring/README.md).

[^source-6]: [6] “Lawpacks,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/lawpacks/README.md).

[^source-7]: [7] “Result projections,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/result-projections/README.md).

[^source-8]: [8] “Range assembly fixture,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/fixtures/lang/functions/range-assembly.amblicit).

[^source-9]: [9] “Echo public runtime witness,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/xtask/examples/source_functions_public_runtime.rs).
