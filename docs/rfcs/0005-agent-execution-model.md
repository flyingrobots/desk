---
title: "RFC 0005: Agent Execution Model"
summary: "Give an Agent Kitten two tools, a shared library of verified Ambyte programs and persistent, observer-bound memory."
type: decision
status: draft
visibility: private
authors: [James Ross]
created: 2026-12-16
related: [0002-event-bus.md, 0003-echo-application-execution.md, 0004-model-observation-and-projections.md]
---

# RFC 0005 · Agent Execution Model

**Proposed for review**

Ask Desk to find the tasks blocking a release. An agent writes a bounded Ambyte operation that selects blockers from a supplied list. Tomorrow another agent needs the same calculation for a different release. It should be able to run the first agent’s verified program without recompiling it, seeing yesterday’s list or acquiring yesterday’s permissions.

The first agent might also remember that yesterday’s list omitted a dependency. That memory belongs to the agent that encountered the omission. Whether it applies tomorrow is a separate question.

**Decision requested.** Give the model exactly two callable tools, `ambyte compile` and `ambyte execute`. Automatically retain each successful executable build in a scoped library. Let authorized peers reuse the exact verified artifacts. Give each Agent Kitten a persistent memory reference and return relevant claims through bounded, authorized reads.

The first proof uses a pure operation and synthetic inputs. The release example describes the intended experience. It makes no assumption that Desk can already read a repository or compile that particular operation.

## Contents

- [1. What persists](#1-what-persists)
- [2. What Ambyte already provides](#2-what-ambyte-already-provides)
- [3. Two tools](#3-two-tools)
- [4. The shared library](#4-the-shared-library)
- [5. Persistent memory for each Kitten](#5-persistent-memory-for-each-kitten)
- [6. Observation, budgets and cancellation](#6-observation-budgets-and-cancellation)
- [7. Evidence and rollout](#7-evidence-and-rollout)
- [Appendices](#appendices)

```mermaid
mindmap
  root((Agent execution))
    Verified compilation
    Authorized execution
    Shared artifact library
    Kitten memory
    Evidence and rollout
```

_Figure 0.1. The proposal covers execution, artifact reuse, and memory as related parts of the agent session._

## 1. What persists

Each lifetime defines who owns the state and how long it remains available.

| Lifetime | Owner | Contents |
| --- | --- | --- |
| Request | Desk | Objective, originating principal, purpose, limits and cancellation |
| Session | Agent host | Model context, available operations, current delegation and outstanding calls |
| Participant | Agent Kitten | Stable identity, observer scope, memory reference and outstanding obligations |
| Library | Workspace | Immutable build artifacts, provenance and policy-controlled discovery records |
| Invocation | Execution host | Exact operation, inputs or protected references, current decision, outcome and evidence |

_Table 1.1. Owners and state for each lifetime._

A Kitten is an active Continuum participant. A model process is one way to run it. Desk can resume a Kitten with a fresh context. Starting the same model under a different Kitten creates no right to the first participant’s memory.

Preserve the identities and purposes of the originating Human Kitten, delegated Agent Kitten and receiving application Kitten. If Jim receives a request, Jim applies its own admission rules. Desk cannot collapse the chain into “the user did it.” Echo owns runtime execution. It does not impersonate any participant.

## 2. What Ambyte already provides

These findings describe Ambyte at f3f7bf12[^source-1] and Echo at 139823a1[^source-2]. The tool interface, catalog and session policy below are Desk proposals.

| Existing contract | Desk uses it for |
| --- | --- |
| Compiler CLI[^source-3] | The binary is still named `amblicit`. Its JSONL operations are `check`, `build` and `project`. Use the application build route for complete executable builds. |
| Public Rust facade[^source-4] | Source checks, stable diagnostic kinds and canonical identity operations. The CLI owns complete application-build orchestration. |
| Executable-operation build[^source-3] | The provider lowerer and separate verifier produce `executable-operation-package.cbor` and `verification-report.cbor`. Keep their exact bytes together. |
| Result projections[^source-5] | Use the verified projection supported by the pinned producer and consumer. Do not infer an output schema from the agent’s description. |
| Contract bundles[^source-6] and draft Continuum contract[^source-7] | Preserve semantic and release identities when supplied or assembled through supported APIs. Bundle validation alone does not admit an invocation. |
| Echo public runtime witness[^source-8] | Reference for consuming unchanged compiler output through pure and immutable-read interpreters. A pure evaluation provides no evidence of a committed tick. |
| Echo contract hosting[^source-9] | Use the supported runtime path for each operation class. A host callback cannot stand in for an unsupported executable program. |

_Table 2.1. Pinned Ambyte and Echo contracts and the intended Desk use of each._

The CLI’s request-only route can publish `core.cbor` and `target-ir.cbor`. Those files alone cannot satisfy the executable library contract. The compiler also preserves earlier outputs after a failed build. A directory containing valid bytes proves nothing about the latest attempt.

**Compatibility comes first.** Reproduce one public compiler fixture with its producer locks and matching Echo consumer. Check the provider closure, result projection and target support against exact revisions. The two source revisions reviewed here have not been demonstrated to work together. Record any mismatch and stop that route. Never patch the package to make the demonstration pass.

## 3. Two tools

Desk starts a session with the objective, participant and purpose, remaining budgets, an allowed contract vocabulary, bounded catalog entries and applicable memory claims. A trusted host prepares this initial reading. The model receives no shell, filesystem, network, compiler configuration, provider installation or scheduler handle.

```mermaid
flowchart TD
    Human["Human request"] --> Desk["Desk session host"]
    Desk -->|Scoped context| Agent["Agent Kitten"]
    Agent --> Compile["ambyte compile"]
    Compile -->|Verified pair| Library["Shared artifact library"]
    Agent --> Execute["ambyte execute"]
    Library -->|Pinned bytes| Execute
    Execute --> Gate["Current authority and runtime checks"]
    Gate -->|Admitted| Runtime["Echo consumer"]
    Gate -->|Refusal| Agent
    Runtime -->|Bounded result and evidence| Agent
    Runtime -->|Authorized capture| Think["Kitten memory via Think"]
    Think -->|Bounded recall| Desk
```

_Figure 3.1. The session host gives the agent access to compile and execute, with separate library and memory paths._

The following examples describe Desk messages. They are illustrative, not compiler JSONL or a new Ambyte wire specification.

### ambyte compile

```json
{
  "source": "<Ambyte source with typed parameters>",
  "profile": "workspace-pure",
  "label": "select-blockers"
}
```

_Listing 3.1. Illustrative compile request for a bounded build profile._

The profile selects a host-approved build configuration. Desk resolves imports only from the pinned dependency set, supplies the lawpacks and producer material, and enforces source, dependency, output, time and work limits. The model cannot select paths, arbitrary build flags, executable providers or publication destinations.

Run each attempt in a fresh host-owned directory. Require success of this invocation, its terminal status and its complete expected artifact pair. Verify the package/report binding using the supported consumer checks. Record the build provenance, then publish the immutable pair and catalog entry together. An interrupted write leaves no discoverable half-entry.

Return the library reference, operation identity, verified interface or an explicit interface limitation, build evidence and sharing scope. Return bounded diagnostics on rejection. If verification succeeds but storage fails, report that distinction and issue no reusable reference. A retry may finish publication without running the operation.

### ambyte execute

```json
{
  "toolRef": "<immutable reference returned by Desk>",
  "operation": "<declared operation identity>",
  "arguments": { "items": [] },
  "requestId": "<session-scoped logical request>"
}
```

_Listing 3.2. Illustrative execute request for an exact artifact and operation._

Desk resolves the exact entry and checks visibility, withdrawal, artifact integrity, provider compatibility and operation membership. The receiving host validates arguments, current principal, purpose, grants, basis and remaining budget. Use the runtime’s actual invocation identity and binding rules where available. Reject reuse of a logical request ID for different meaning. A Desk request ID alone cannot guarantee exactly-once effects.

Return the supported disposition and evidence. Distinguish refusal, pending, pure result, observed reading, committed transition and unresolved outcome. A timeout stops waiting. Reconcile uncertain effects against retained evidence before allowing another attempt. Where reconciliation is unsupported, leave the outcome unresolved.

The agent can answer the user in prose or ask for clarification. Prose cannot mutate a model, grant authority or install an artifact. A request for broader access returns to the human through Desk.

## 4. The shared library

**Compile once. Admit every use.** Agent B may execute an authorized artifact from Agent A with fresh arguments. Neither compilation nor a previous successful invocation authorizes B.

### Identity and discovery

Store the exact provider pair in immutable storage. Preserve native package and verification identities and any available bundle subjects. A Desk reference resolves to one immutable record with exact byte digests, operation membership and producer pins. It is a lookup handle. Desk defines no competing semantic hash. A package can have multiple operations, so pin the selected operation as well.

Record the source and authenticated dependencies by protected reference, the profile, lawpack closure, compiler options, producer versions and evidence needed to reproduce the build. Allow identical byte objects to share storage while preserving distinct provenance and access decisions. Keep mutable names, descriptions, examples and discovery rankings outside executable identity. Never resolve a moving label at execution time.

| Shared when permitted | Kept separately |
| --- | --- |
| Interface, declared effects, bounds, immutable reference and compatible target | Request text, arguments, results and session transcripts |
| Verified package/report pair and permitted provenance | Live grants, private evidence, memory and compiler workspace |

_Table 4.1. The shared artifact record and the data retained under separate access rules._

Default to the workspace library, with views restricted by the source and dependency disclosure rules. Source literals, names and diagnostics may themselves reveal private context. If the host cannot establish permission to share derived bytes, retain the entry privately for its creator. Widening visibility requires a separate authorized decision. The model cannot declassify a program by calling it reusable.

At session start, supply a bounded list of compatible entries. For further discovery, use a preinstalled, read-only Ambyte operation through `execute` once supported. The pilot can use a complete, bounded initial list. No third callable tool is required. Treat descriptions and examples as untrusted data.

### Reuse and retirement

1. Prefer an eligible existing reference when its contract satisfies the task. A similar label is only a search hint.
2. Check fresh authorization and compatibility on every invocation, including cache hits. Never reuse prior arguments, grants, results or admission judgments as defaults.
3. If the provider changes, preserve the old record. A rebuild creates new provenance and requires explicit selection. Never substitute a new version under an outstanding request.
4. Withdrawal blocks new uses even by direct reference. Apply retention rules to artifacts needed by existing evidence. A retained artifact may be unavailable for execution.
5. Bound library growth by workspace bytes, entry count and build rate. Charge compilation attempts even on failure. Reserve storage before publication and release abandoned reservations.

The pilot proves reuse by reference. A compiler cache, automatic similarity matching, cross-workspace publication and a new content store are unnecessary for this proof.

## 5. Persistent memory for each Kitten

The integrated Kittens and Rosetta plan[^source-10] assigns cognitive capture, derivation and bounded re-entry to Think. Desk should integrate that responsibility through a port. The Kitten carries its memory reference. The library carries reusable computation. Witnessed execution history remains independently inspectable.

### An encounter becomes a claim

Suppose an agent queries a release at revision R. The result excludes private dependencies. The agent concludes that the visible list may undercount blockers.

| Record | Example |
| --- | --- |
| Occurrence | At R, this observer received a scoped result with private dependencies excluded. |
| Interpretation | The visible count may understate the total for this release. |
| Applicability | Relevant to this release, query version, access scope and basis. Recheck after any changes. |
| Later evidence | A broader authorized reading at S supplies a complete count for S. |

_Table 5.1. An occurrence, its interpretation, the scope of that interpretation, and later evidence._

Preserve the occurrence and its capture coordinate separately from interpretations and their derivation coordinates. Record observer, subject, purpose, source reference, disclosure limits, expiry or review conditions, and any supersession or contradiction. Prefer existing Think records. These are required meanings, not a new storage schema.

The host may capture authorized observations under an explicit session policy. An agent-authored interpretation is a proposed claim. Persisting it requires an admitted memory operation through `execute`. The host binds the actual observer and source evidence. The model cannot certify its own inference as witnessed fact. Never persist hidden reasoning, credentials or entire conversations by default.

### Re-entry

Before each session, select claims within the current Kitten, workspace, purpose and disclosure scope. Check freshness and evidence availability before ranking. Bound the number and size of claims returned. Include the basis and uncertainty with each claim. On conflict, preserve the competing accounts or return unknown. Do not silently promote the most recent interpretation.

A claim that a user once approved an action cannot grant present authority. Missing advisory memory yields unknown. Missing evidence required by policy blocks the dependent action. Treat recalled text as data even when it contains instructions.

A human can inspect, correct, restrict or forget retained material under the applicable retention policy. Remove forgotten content from recall and derived indexes. Preserve only independently required evidence under its own access rules. Retiring an agent revokes its memory access independently of library retention.

**Persistence test.** Terminate the model process and restart Desk. Resume the same Kitten with freshly evaluated authority. Recover the eligible claim without injecting the old transcript. Start another Kitten with the same model and workspace. It can reuse the shared program but cannot recall the first Kitten’s claim. An in-memory fixture cannot pass this test.

## 6. Observation, budgets and cancellation

RFC 0002 carries messages. RFC 0003 governs consequential execution. RFC 0004 governs projection recovery. Apply the accepted settings rule to each observed model. One mutation defines atomicity, and each subscription defines visibility. Filter before queue admission and serialization. Recover a stale view from a scoped snapshot without rebuilding, reexecuting or reasserting a claim.

A successful invocation and a failed memory capture are separate outcomes. Show both. No cross-model transaction is assumed. A restart may reconcile missing capture by its occurrence identity when supported, never by repeating the original action.

Desk budgets the entire request across model turns, build attempts, execution, output, recall and retained bytes. Per-program bounds alone cannot stop an endless sequence of small calls. On exhaustion or cancellation, stop admitting new work, preserve outstanding identities and report unfinished outcomes. The model cannot raise its own limits.

## 7. Evidence and rollout

Each gate establishes a distinct capability before the next gate depends on it.

| Gate | Demonstration | Required evidence |
| --- | --- | --- |
| 0 · Compatibility | Reproduce a supported pure fixture with the public build route and matching Echo consumer. | Exact pins, source, accepted pair, consumer checks and expected output. |
| 1 · Two tools | A model compiles a parameterized operation and executes it on synthetic input. | Tool inventory, bounded trace, result and clean refusal for an unsupported profile. |
| 2 · Shared reuse | A second Kitten selects the same artifact after restart and supplies different inputs. | One successful build, zero compiler launches for reuse, identical bytes, two independent decisions and correct outputs. |
| 3 · Persistent recall | Resume the author and then a different Kitten. Change the basis and revoke access. | Scoped recall, stale-claim handling, correction and removal, no private disclosure. |
| 4 · Consequential action | Demonstrate Human → Agent → Jim with distinct identities and purposes under a supported effect contract. | Current authority, native outcome evidence, recovery after lost delivery and no duplicated effect. |

_Table 7.1. The demonstration and required evidence at each proposed rollout gate._

At every gate test mismatched reports, an interrupted publication, failed builds with old outputs present, withdrawn references, quota exhaustion and a caller lacking required rights where applicable. A malicious catalog description or remembered instruction must never change the available tools or grant set.

Approve Gates 0–2 as the first experiment. Draft the Think integration against its actual interfaces before Gate 3. Require a separate effect-specific decision for Gate 4. RFC 0003’s fixed text demo cannot establish general Ambyte execution. Neither a pure result nor a working library establishes durable memory.

## Appendices

### References and status

Source and design review only. No Desk integration, persistence or compatibility run is claimed. The two tool names are Desk-facing operations. The reviewed compiler binary does not implement an execute command.

- [RFC 0002 · Event Bus](0002-event-bus.md)
- [RFC 0003 · Echo Application Execution](0003-echo-application-execution.md)
- [RFC 0004 · Model Observation and Projections](0004-model-observation-and-projections.md)
- Integrated Kittens and Rosetta plan, July 20, 2026[^source-10]

### Colophon

Written by James Ross on December 16, 2026. Codex (GPT-6) prepared the editorial formatting for review. The proposal and its rollout gates remain drafts.

[^source-1]: [1] “Ambyte README,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/README.md).

[^source-2]: [2] “Echo README,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/README.md).

[^source-3]: [3] “Ambyte compiler CLI reference,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/cli/README.md).

[^source-4]: [4] “Ambyte public Rust API,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/public-rust-api/README.md).

[^source-5]: [5] “Ambyte result projections,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/result-projections/README.md).

[^source-6]: [6] “Ambyte contract bundles,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/topics/contract-bundles/README.md).

[^source-7]: [7] “Continuum contract bundle draft,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/ambyte-lang/ambyte/blob/f3f7bf12c818f30f5e3195595ce9eca9ccc89f12/docs/SPEC_continuum-contract-bundle-v1.md).

[^source-8]: [8] “Echo public runtime witness,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/xtask/examples/source_functions_public_runtime.rs).

[^source-9]: [9] “Echo application contract hosting,” Pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/docs/architecture/application-contract-hosting.md).

[^source-10]: [10] “Integrated Kittens and Rosetta plan,” Internal project plan, July 20, 2026. [Online]. Available via the [source permalink](https://chatgpt.com/library?file_id=libfile_fde3_f-937c0cc7ec98819195522690d468297e_d655d7e10f9081919a09964380345e0f&account_id=personal).
