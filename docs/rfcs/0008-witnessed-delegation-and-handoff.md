---
title: "RFC 0008: Witnessed Delegation and Handoff"
summary: "Bind delegated work to retained inputs, independently evaluated authority and evidence of each lifecycle transition."
type: rfc
status: accepted
edition: "Editor’s Edition"
accepted: 2026-12-17
visibility: private
created: 2026-12-17
related: [adr-witnessed-delegation-and-handoff.md, 0003-echo-application-execution.md, 0005-agent-execution-model.md, 0007-context-assembly-and-cognitive-continuity.md]
---

# RFC 0008 · Witnessed Delegation and Handoff

**Editor’s Edition · Accepted December 17, 2026 · Design only**

A coordinator can prove it launched a child thread. The child can return a useful report. Even then, the coordinator may be unable to answer two basic questions. Which instructions did the child accept? What was it allowed to do?

Desk will retain the handoff before dispatch, identify the invocation that acknowledges it and require the receiving host to enforce the grant for each consequential operation. Each observer must be able to tell which parts of that history are established and which remain unknown.

The [acceptance ADR](adr-witnessed-delegation-and-handoff.md) records this decision. Implementation and execution of the proposed experiment remain deferred.

## Contents

- [1. The Ambyte handoff](#1-the-ambyte-handoff)
- [2. The handoff and its lineage](#2-the-handoff-and-its-lineage)
- [3. Authority and component boundaries](#3-authority-and-component-boundaries)
- [4. Lifecycle and evidence](#4-lifecycle-and-evidence)
- [5. Recovery](#5-recovery)
- [6. Alternatives and tradeoffs](#6-alternatives-and-tradeoffs)
- [7. Acceptance cases](#7-acceptance-cases)
- [Appendices](#appendices)

## 1. The Ambyte handoff

The originating principal was James. A Codex invocation coordinated the work. A new Codex thread received the reference for the two-stage witness. The experiment allowed fixtures and a harness across Ambyte, Echo and Desk. It deferred production changes and required missing evidence to remain visible even if the experiment failed.

| Evidence level | What the coordinator could establish |
| --- | --- |
| Observed | The coordinator wrote the instruction file, submitted its path in a new task request and received a thread UUID. The thread later showed a distinct turn ID and completion status. |
| Reported | The child reported reusing the UTF-8 witness, encountering and retrying a classifier build failure, then exercising isolated controls. Its final report called the witness inconclusive. |
| Verified by the coordinator | The handoff file was readable at review and locally hashed. The coordinator read the child’s report, moved the private bundle into retained storage and checked all four package and report file checksums. The earlier launch request carried a path and instructions, without that digest. |
| Unknown or outside this check | Whether the child loaded the exact bytes later hashed, when it accepted the work, and which host-enforced grants it received. The coordinator did not replay the trial or independently validate its conclusions. |

_Table 1. Evidence from the original handoff. A launch receipt, child report and independent result validation establish different facts._

The thread UUID locates a conversation. The turn ID identifies a particular attempt. Neither establishes what that attempt read or which capabilities the host admitted. Hashing the source file after launch gives a useful fixture for byte comparison. It cannot retroactively establish receipt.

## 2. The handoff and its lineage

Retain exact handoff bytes before dispatch. Bind their digest with the format, version, byte length and digest algorithm. Use immutable references for evidence or attachments and describe which are required before acceptance. Keep storage locators replaceable and scoped to the observer. A locator may expire while the artifact identity remains stable.

The handoff records the following facts. An instruction can request authority. Only the corresponding grant can convey it.

- Objective, acceptance criteria, proposed operations, requested targets, required evidence and conditions for stopping or requesting review.
- Originating principal, delegator, intended participant, parent delegation and parent invocation. A root handoff explicitly identifies its originating decision.
- Requested grants and authoritative grant references, plus time, resource and subdelegation limits.
- Relevant case and history basis, required sources, retention policy and disclosure scope.

Desk assigns a delegation identity and a fresh invocation identity for every attempt. Each child delegation references its exact parent delegation and the parent invocation that proposed it. Reissuing work to a new participant or changing its instructions creates a new record linked to what it supersedes. Keep earlier bytes and outcomes under the retention policy.

A child resolves the retained bytes, recomputes their digest and acknowledges the handoff over a channel authenticated to its invocation. The receipt binds the delegation, invocation, participant, handoff digest and disposition of each required attachment. A change to any required input invalidates that acknowledgment for the changed handoff.

Distinguish a participant’s attestation from a host-verified read. A child can repeat a supplied digest without loading the artifact. Record the attestation as a claim. For the first experiment, require a trusted verifier to check the resolved bytes and required attachments for that invocation before acceptance. Even a verified read leaves comprehension unobserved.

Under RFC 0007, Desk can capture the prompt passed to the CLI subprocess and the bytes returned. If the prompt contains only a path, capture establishes delivery of that path. A separate read record must establish delivery of its contents. The provider’s full request remains unknown unless the adapter exposes it.

## 3. Authority and component boundaries

The host authenticates identities and supplies the evidence for the decision. Remit evaluates the proposed delegation against that evidence, including the parent lineage, operation, target, basis, expiry, revocation and available budget. Only an authorized issuer can create an executable grant. The receiving host checks the grant at use.

A child’s authority is bounded by its parent’s current delegable rights and the receiving host’s policy. Subdelegation requires explicit permission. Missing authority evidence blocks the dependent operation. The budget owner must reserve shared capacity atomically so two children cannot consume the same remainder. A Remit judgment alone makes no reservation.

| Component | Responsibility |
| --- | --- |
| Desk | Own the composition root, bind participant and invocation identities, dispatch the artifact and expose separate lifecycle states. |
| Remit | Evaluate grants and lineage independently of the handoff's prose. Return an attributable evaluation based on supplied, authenticated evidence. |
| Authorized issuer | Create executable grants within the issuer’s established authority. |
| Ambyte and receiving host | Ambyte constrains execution. The receiving host enforces executable grants and resource bounds at the point of use and mediates external effects. |
| Echo | As the target history backend, record lifecycle events and evidence references at committed positions. Preserve the distinction between a reported event and corroborating evidence. |
| Honest Librarian | Assemble scoped context from retained artifacts and identify material omissions under RFC 0007. |
| Taskalisk | Track assignments, blockers and work status. Derive those views from supported transitions. |

_Table 3.1. Responsibilities under the accepted design. The execution host enforces grants while the other components supply decisions, context and evidence._

A digest-matched handoff with a denied grant can be acknowledged and recorded while execution stays blocked. Evaluate authority again for consequential operations after a change of basis, expiry or revocation.

## 4. Lifecycle and evidence

A delegation has three distinct orders. **Causal order** constrains what may lawfully happen. **Arrival order** describes when records reach an observer. **Review history** records what that observer could conclude at each evidence cut.

```mermaid
flowchart TD
    R["Retain immutable handoff"] --> D["Register dispatch intent"]
    D --> L["Launch attempt"]
    L --> A["Verify acknowledgment"]
    A --> T["Accept task"]
    A --> N["Decline task"]
    T --> S["Start execution"]
    G["Host admits current grant"] --> S
    S --> O["Record execution outcome"]
    O --> V["Review result"]
```

_Figure 4.1. The solid arrows show prerequisites for a conforming run. Execution requires both acceptance and current admission. The diagram does not prescribe delivery order._

Each transition identifies the delegation, attempt, artifact digest, actor, relevant predecessors, evidence references and applicable authority decision. Use a stable event identity to deduplicate delivery. If the same identity arrives with conflicting content, retain the discrepancy for review. A later record cannot silently replace an earlier one.

| Transition | Evidence required |
| --- | --- |
| Dispatch intent registered | Durable handoff reference, intended participant and reserved attempt identity, persisted before launch. |
| Launch observed | Attributable launch-host disposition linked to the attempt. A lost response leaves launch uncertain. |
| Digest acknowledged | Invocation-bound acknowledgment with evidence strength and required attachment dispositions. Apply the verification threshold in §2. |
| Task accepted or declined | Explicit participant decision bound to the acknowledged artifact, with scope and prerequisites. |
| Operation admitted | Receiving host’s decision for the grant, operation, target and current basis, including any required reservation. |
| Execution started | Attributable start evidence for that operation and attempt. Admission alone leaves start unknown. |
| Outcome recorded | Original result or failure evidence, resource use, external dispositions and outstanding uncertainty. |
| Result reviewed | Reviewer identity, criteria, evidence basis and a supported verdict for each criterion. |

_Table 4.1. A single authenticated record may substantiate several facts when it explicitly witnesses each one. No transition follows solely from a later status label._

### When evidence arrives out of order

An observer may receive a valid execution receipt before it receives acknowledgment evidence. Preserve both the observed execution and the gap. Do not discard the receipt or backfill missing transitions.

| Evidence received | What the observer may conclude |
| --- | --- |
| Execution receipt only | Execution is evidenced. Acknowledgment, acceptance and lawful prerequisites remain unresolved unless independently established. |
| Matching verified acknowledgment arrives | The acknowledgment is now supported. Acceptance still requires a disposition. Check causal precedence independently of arrival time. |
| Acceptance and grant evidence arrive | Evaluate whether both held when execution began. A grant issued afterward cannot legitimize an earlier start. |
| A later review finds contradictory evidence | Link a superseding verdict to the earlier review. Preserve both evidence cuts, reviewers and reasons. |

_Table 4.2. Recompute the assessment from available evidence. Preserve what the earlier observer could know._

Missing evidence and evidence of a violation require different findings. If trusted records establish that execution preceded acceptance, record the breach. If order cannot be established, record the unresolved prerequisite.

Stop requests, revocations, expiry and infrastructure failures are recorded at the boundary that observed them. Report stop requested and stop confirmed separately. Distinguish rejected authorization, declined work, failed execution and unresolved external disposition.

## 5. Recovery

Persist the dispatch intent and attempt identity before launching the child. When a response is lost, reconcile with the launch host by attempt identity before retrying. Retransmit the same immutable artifact for an interrupted read. Use a new invocation for a replacement attempt and link it to the previous one. Evaluate current grants and outstanding leases again.

If bytes are unavailable, record the gap and halt work that depends on them. If an external effect may already have happened, reconcile with the owning host using the original operation identity. Resume dependent work only when the established disposition permits it. A transcript replay, projection rebuild or lost notification issues no new launch, grant or effect. When reconciliation cannot resolve an effect, preserve uncertainty for review.

## 6. Alternatives and tradeoffs

A path-based relay is easy to start and useful for local coordination. Its contents can change or disappear, and neither delivery nor authority has durable evidence. Putting the full prompt inline improves capture but still leaves grants and execution status implicit. A retained artifact with an attributable receipt adds storage, access control and another transition. It supports later byte comparison and partial recovery.

Desk accepts the storage and coordination costs of retained artifacts and explicit transitions. Reuse existing owner-defined record formats where they carry the required facts. Defer a shared wire format, digest-domain registration, retention duration and cross-host trust policy until the boundaries have been reviewed. Access to the evidence must respect current disclosure rules, including for evidence metadata.

## 7. Acceptance cases

If separately authorized, the first experiment should reproduce the Ambyte relay with synthetic grants and record a complete lifecycle. The following controls must make their own evidence available for review.

- Compare a correctly retained handoff with a changed byte, a missing attachment and an acknowledgment replayed from another invocation. Keep acceptance blocked for each failed control.
- Grant an experimental operation through a valid lineage. Try the same request with prose purporting to expand repository, operation or budget scope. Admission must enforce the grant, including under concurrent child requests.
- Launch a child that never acknowledges, one that acknowledges and declines, one that accepts but loses authority before starting, and one admitted by the host that never starts. Each must remain distinguishable from execution.
- Lose notification after start and interrupt an effect with uncertain disposition. Reconcile without a duplicate launch or effect. Show that transcript replay schedules nothing.
- Deliver an execution receipt before acknowledgment evidence. Keep acknowledgment unknown, then recompute the assessment when its evidence arrives. Supersede a validation verdict with a linked review after contradictory evidence arrives. Preserve both assessments and their bases.
- Return an inconclusive experiment and a claimed success that lacks required evidence. Preserve both outcomes and their raw evidence. The validation record must reflect which criteria the evidence supports.
- Replay the same evidence in different arrival orders. At equal evidence cuts, require equivalent assessments under the same review policy. Preserve the different arrival histories.
- Present a grant issued after the recorded start. Require a violation finding when ordering is proven and an unresolved finding when it is unknown.

Compare actual observations and receipts with these expectations. A convincing agent claim earns the evidentiary weight of a report. Independent validation requires the corresponding evidence and review.

## Appendices

### Related Desk contracts

[RFC 0003 · Echo Application Execution](0003-echo-application-execution.md) describes execution and commitment. [RFC 0005 · Agent Execution Model](0005-agent-execution-model.md) defines the execution and authority background. [RFC 0007 · Context Assembly and Cognitive Continuity](0007-context-assembly-and-cognitive-continuity.md) defines fresh invocations, scoped assembly and evidence at the subprocess boundary.

### Colophon

James Ross requested this RFC after the Ambyte two-stage interface experiment. The fixture draws on the coordinator’s account and the child’s report. The prospective controls have not been run for this edition.
