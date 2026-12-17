---
title: "RFC 0008: Witnessed Delegation and Handoff"
summary: "Bind delegated work to retained inputs, independently evaluated authority and evidence of each lifecycle transition."
type: rfc
status: proposed
visibility: private
created: 2026-12-17
related: [0003-echo-application-execution.md, 0005-agent-execution-model.md, 0007-context-assembly-and-cognitive-continuity.md]
---

# RFC 0008 · Witnessed Delegation and Handoff

**Draft for ratification review.** James Ross approved the architectural direction and requested the amendments reflected here. Implementation remains deferred.

James Ross authorized an Ambyte experiment and asked Codex to relay the instructions. The coordinator put the full handoff in a temporary Markdown file and started a fresh Codex task with a reference to it. The agent could proceed, but Desk had no durable answer to a basic question. Which exact instructions did that invocation accept, and under which grants?

**Decision requested.** Adopt retained, immutable handoffs, independently evaluated delegation and separate evidence for acknowledgment, acceptance, execution and validation. Review the protocol and fixture before authorizing implementation.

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

The originating principal was James. The coordinator was the current Codex invocation. A new Codex thread received the reference for the two-stage witness. The experiment allowed fixtures and a harness across Ambyte, Echo and Desk. It deferred production changes and required missing evidence to remain visible even if the experiment failed.

| Evidence level | What the coordinator could establish |
| --- | --- |
| Observed | The coordinator wrote the instruction file, submitted its path in a new task request and received a thread UUID. The thread later showed a distinct turn ID and completion status. |
| Reported | The child reported reusing the UTF-8 witness, encountering and retrying a classifier build failure, then exercising isolated controls. Its final report called the witness inconclusive. |
| Verified by the coordinator | The handoff file was readable at review and locally hashed. The coordinator read the child's final report and its verification matrix. The earlier launch request carried a path and instructions, without that digest. |
| Unknown or outside this check | Whether the child loaded the exact bytes later hashed, when it accepted the work, and which host-enforced grants it received. The coordinator did not replay the trial or independently validate its conclusions. |

_Table 1. Evidence from the original handoff. A launch receipt, child report and independent result validation establish different facts._

The thread UUID locates a conversation. The turn ID identifies a particular attempt. Neither establishes what that attempt read or which capabilities the host admitted. Hashing the source file after launch gives a useful fixture for byte comparison. It cannot retroactively establish receipt.

## 2. The handoff and its lineage

Retain exact handoff bytes before dispatch. Bind their digest with the format, version, byte length and digest algorithm. Use immutable references for evidence or attachments and describe which are required before acceptance. Keep storage locators replaceable and scoped to the observer. A locator may expire while the artifact identity remains stable.

The handoff carries the following information.

- Objective, acceptance criteria, proposed operations, authorized targets, required evidence and conditions for stopping or requesting review.
- Originating principal, delegator, intended participant, parent delegation and parent invocation. A root handoff explicitly identifies its originating decision.
- Requested grants and authoritative grant references, plus time, resource and subdelegation limits.
- Relevant case and history basis, required sources, retention policy and disclosure scope.

Desk assigns a delegation identity and a fresh invocation identity for every attempt. Each child delegation references its exact parent delegation and the parent invocation that proposed it. Reissuing work to a new participant or changing its instructions creates a new record linked to what it supersedes. Keep earlier bytes and outcomes under the retention policy.

A child acknowledges the exact artifact by recomputing its digest from the resolved bytes and returning a receipt with the digest, delegation ID, invocation ID, participant identity and required attachment dispositions. Bind that receipt to the authenticated invocation channel. An echo of an expected digest is only a claim unless the host can establish a trusted read or verification step. Even a trusted read establishes byte delivery and verification, with comprehension left unobserved.

## 3. Authority and component boundaries

The originating authorization and each delegated grant travel as protected references. An authorized issuer creates the executable grant. Remit evaluates the proposed child grant against authenticated issuer and grantee identities, the parent lineage, current basis, target, operation, expiry, revocation and the remaining budget. A child receives only a subset of the currently valid authority of its parent, within any narrower policy at the target. Subdelegation requires an explicit grant. Reserve shared budgets atomically so concurrent children cannot each spend the same remainder. Fail closed when an authority decision or required ancestor cannot be established.

| Component | Responsibility |
| --- | --- |
| Desk | Own the composition root, bind participant and invocation identities, dispatch the artifact and expose separate lifecycle states. |
| Remit | Evaluate grants and lineage independently of the handoff's prose. Return an attributable evaluation based on supplied, authenticated evidence. |
| Authorized issuer | Create executable grants within the issuer’s established authority. |
| Ambyte and receiving host | Ambyte constrains execution. The receiving host enforces executable grants and resource bounds at the point of use and mediates external effects. |
| Echo | Record lifecycle events and evidence references at committed positions. Preserve the distinction between a reported event and corroborating evidence. |
| Honest Librarian | Assemble scoped context from retained artifacts and identify material omissions under RFC 0007. |
| Taskalisk | Track assignments, blockers and work status. Derive those views from supported transitions. |

_Table 3.1. Proposed ports and ownership. The execution host enforces grants while the other components supply decisions, context and evidence._

This division is a design proposal. Start with modules and authenticated ports where practical. A digest-matched handoff with a denied grant can be acknowledged and recorded while execution stays blocked. Evaluate authority again for consequential operations after a change of basis, expiry or revocation.

## 4. Lifecycle and evidence

A lawful lifecycle is a partial order over events. The diagram shows causal prerequisites. Evidence can reach an observer in any order. For example, an execution receipt can arrive while acknowledgment evidence is still missing. Record the receipt and leave acknowledgment unknown. The receipt alone cannot establish an earlier transition or prove that all its prerequisites held.

An observer derives its current assessment from available evidence and preserves the provenance of unresolved prerequisites. Later evidence can substantiate a missing transition or supersede a validation verdict through a new review record linked to the prior verdict. Both records retain their original basis.

Every transition carries the delegation and attempt identities, the artifact digest, the causal predecessor, the actor, the authority decision where applicable and the evidence reference. Preserve repeated delivery as one transition using a stable event identity. A rejected transition can be recorded with its reason under the same disclosure policy.

```mermaid
flowchart TD
    R["Retained artifact"] --> D["Dispatch registered"]
    G["Current grant admitted by receiving host"] --> S["Execution started"]
    D --> A["Digest acknowledged"]
    A --> T["Task accepted"]
    A --> N["Task declined"]
    T --> S["Execution started"]
    S --> O["Outcome recorded"]
    O --> V["Result reviewed"]
    E["Evidence available to observer"] -.-> C["Current assessment"]
    V -.-> C
    L["Later evidence"] -.-> W["Superseding review"]
    V --> W
    W -.-> C
```

_Figure 4.1. Causal prerequisites and observer assessment. Solid arrows indicate prerequisites. Dashed arrows indicate inputs to review or assessment, independent of evidence arrival order._

| Transition | Evidence required |
| --- | --- |
| Dispatch registered | Durable artifact reference, intended recipient, attempt identity and launch disposition. |
| Digest acknowledged | Verified read or attributed child attestation, explicitly labeled by strength, bound to digest and invocation. |
| Task accepted or declined | Explicit participant disposition bound to the acknowledged artifact. Acceptance records proposed scope and any prerequisites. |
| Execution started | Host admission or an independently attributable execution-start record with an active grant. Agent progress text can be retained as a report. |
| Outcome recorded | Original execution evidence or protected references, including failures, resource use, side-effect dispositions and unresolved observations. |
| Result reviewed | Reviewer identity, acceptance criteria, evidence assessed and a verdict such as satisfied, refuted or inconclusive. |

_Table 4.1. Transition evidence. Completion of a process leaves the validation verdict open until review._

Stop requests, revocations, expiry and infrastructure failures are recorded at the boundary that observed them. Report stop requested and stop confirmed separately. Distinguish rejected authorization, declined work, failed execution and unresolved external disposition.

## 5. Recovery

Persist the dispatch intent and attempt identity before launching the child. When a response is lost, reconcile with the launch host by attempt identity before retrying. Retransmit the same immutable artifact for an interrupted read. Use a new invocation for a replacement attempt and link it to the previous one. Evaluate current grants and outstanding leases again.

If bytes are unavailable, record the gap and halt work that depends on them. If an external effect may already have happened, reconcile with the owning host using the original operation identity. Resume dependent work only when the established disposition permits it. A transcript replay, projection rebuild or lost notification issues no new launch, grant or effect. When reconciliation cannot resolve an effect, preserve uncertainty for review.

## 6. Alternatives and tradeoffs

A path-based relay is easy to start and useful for local coordination. Its contents can change or disappear, and neither delivery nor authority has durable evidence. Putting the full prompt inline improves capture but still leaves grants and execution status implicit. A retained artifact with an attributable receipt adds storage, access control and another transition. It supports later byte comparison and partial recovery.

Recommend the retained artifact and explicit transitions. Reuse existing owner-defined record formats where they carry the required facts. Defer a shared wire format, digest-domain registration, retention duration and cross-host trust policy until the boundaries have been reviewed. Access to the evidence must respect current disclosure rules, including for evidence metadata.

## 7. Acceptance cases

The first prospective experiment should reproduce the Ambyte relay with synthetic grants and record a complete lifecycle. The following controls must make their own evidence available for review.

- Compare a correctly retained handoff with a changed byte, a missing attachment and an acknowledgment replayed from another invocation. Keep acceptance blocked for each failed control.
- Grant an experimental operation through a valid lineage. Try the same request with prose purporting to expand repository, operation or budget scope. Admission must enforce the grant, including under concurrent child requests.
- Launch a child that never acknowledges, one that acknowledges and declines, and one that accepts but loses authority before starting. Each must remain distinguishable from execution.
- Lose notification after start and interrupt an effect with uncertain disposition. Reconcile without a duplicate launch or effect. Show that transcript replay schedules nothing.
- Deliver an execution receipt before acknowledgment evidence. Keep acknowledgment unknown, then recompute the assessment when its evidence arrives. Supersede a validation verdict with a linked review after contradictory evidence arrives. Preserve both assessments and their bases.
- Return an inconclusive experiment and a claimed success that lacks required evidence. Preserve both outcomes and their raw evidence. The validation record must reflect which criteria the evidence supports.

Compare actual observations and receipts with these expectations. A convincing agent claim earns the evidentiary weight of a report. Independent validation requires the corresponding evidence and review.

## Appendices

### Related Desk contracts

[RFC 0003 · Echo Application Execution](0003-echo-application-execution.md) describes execution and commitment. [RFC 0005 · Agent Execution Model](0005-agent-execution-model.md) defines the execution and authority background. [RFC 0007 · Context Assembly and Cognitive Continuity](0007-context-assembly-and-cognitive-continuity.md) defines fresh invocations, scoped assembly and evidence at the subprocess boundary.

### Colophon

James Ross requested this draft after observing the Ambyte witness handoff. Codex drafted it from the conversation, launch receipt, child thread and private witness report. This RFC records no implementation authorization.
