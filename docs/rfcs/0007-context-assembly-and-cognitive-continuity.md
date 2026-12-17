---
title: "RFC 0007: Context Assembly and Cognitive Continuity"
summary: "Resume a Kitten’s work from witnessed history with bounded context, recoverable omissions and explicit uncertainty."
type: rfc
status: accepted
visibility: private
created: 2026-12-16
related: [0002-event-bus.md, 0003-echo-application-execution.md, 0004-model-observation-and-projections.md, 0005-agent-execution-model.md, 0006-desk-sdk-and-lawpack-architecture.md]
---

# RFC 0007 · Context Assembly and Cognitive Continuity

**Ratified.** James Ross authorized Gates 0–1. Gates 2–3 are deferred pending review of the baseline evidence.

James asked Codex and Agy for three things. Give the agents’ voices an echo, find or compose a slow ambient bass melody, and put a spinner above each agent before it speaks. Codex offered to do everything. James suggested sharing the work. Then he killed the session.

After restart, Agy offered to handle audio and asked Codex whether that split worked. The agents negotiated the handoff.

That question is the interesting part. Agy recovered enough of the conversation to recognize that the work was still up for discussion. A plausible summary saying “Agy owns audio” would have made the next agent more confident and less accurate.

**Decision.** Measure Desk’s existing last-15 policy first. Start with a paired restart test and score the evidence behind each answer. Keep the default unchanged while evaluating Dojo’s explicit handoff and Honest Librarian’s recoverable compaction.

## Contents

- [1. The promise](#1-the-promise)
- [2. Adopt the existing design](#2-adopt-the-existing-design)
- [3. What survives a turn](#3-what-survives-a-turn)
- [4. Build one turn](#4-build-one-turn)
- [5. The handoff reading](#5-the-handoff-reading)
- [6. What Desk can prove about context](#6-what-desk-can-prove-about-context)
- [7. Honest compression](#7-honest-compression)
- [8. Crash recovery and the UI](#8-crash-recovery-and-the-ui)
- [9. Evidence before changing the default](#9-evidence-before-changing-the-default)
- [10. Scope and sources](#10-scope-and-sources)
- [Appendices](#appendices)

## 1. The promise

A Kitten can continue a case after its model process disappears. Desk must be able to show which history Desk presented to the CLI, what it lacked, and which unresolved questions it needed to settle before acting.

A turn succeeds when it preserves the user’s objective, the status of material commitments and the consequences of prior work. A fresh agent may use different words, propose a better division of labor or decline to proceed. Fluency and claims of remembering are weak evidence of continuity.

**Current implementation.** Desk reads its local JSONL chat log and launches a fresh Codex or agy subprocess for each invocation. The baseline uses the last 15 messages. Gate 0 instruments the prompt handed to that subprocess and the bytes it returns. A fresh process establishes a process boundary. Provider-side history and the full provider request remain unknown unless separately exposed.

**Target architecture.** Echo-backed conversation history is future work. For the baseline, identify the frozen JSONL prefix used to build each prompt by its byte length and digest. Keep that identity in the test record outside the prompt. A future Echo adapter can supply its native history coordinate.

## 2. Adopt the existing design

| Prior work | What Desk adopts | Desk-specific responsibility |
| --- | --- | --- |
| [Dojo JIT Context Builder][jit] | Build input for the current task at a selected basis. | Trigger a build for each speaking turn, tool continuation and recovery attempt. |
| [Dojo architecture][architecture] | Keep planning, resolution, assembly, verification, execution, admission and recording distinct. | Integrate these roles with the scheduler, current Kitten and conversation log. They need no separate processes. |
| [Dojo contracts C1–C8][contracts] | Separate available material, allowed use, presentation, support and authority. Preserve actual CLI responses. | Record the subprocess boundary Desk can substantiate and expose unknowns. |
| [The Honest Librarian][librarian], §§5–8 and Kata 14 | Retain omitted distinctions, govern page requests and compile a handoff after interruption. | Make outstanding offers, unresolved ownership and ambiguous effects visible in a multi-agent conversation. |
| [RFC 0005][agents] | Preserve participant identity, purpose, memory scope and fresh authorization. | Keep a Kitten’s private recall separate from the shared conversation. |

_Table 2.1. Prior work and the responsibilities Desk takes on._

These are design precedents. The reviewed Dojo contracts are proposals. Reuse owner-defined formats where available and document missing fields at the adapter boundary. This RFC defines obligations for Desk. It does not freeze another receipt schema, introduce a new history store or require a separate memory service for the first experiment.

## 3. What survives a turn

| Record | What it establishes | What it cannot establish alone |
| --- | --- | --- |
| Conversation occurrence | Who said what, in which case, at which recorded position | Whether the statement was true or the proposed work happened |
| Context receipt | What Desk assembled and the evidence of presentation for one invocation | That the model understood a fact or relied on it |
| Handoff reading | Current objective, obligations, decisions, uncertainties and next useful action at a basis | A new delegation or the success of a pending effect |
| Think claim | A particular observer’s interpretation, with source and applicability | Shared knowledge or current authority |
| Execution evidence | The supported outcome of a particular operation | That every participant received the outcome |

_Table 3.1. Evidence each record establishes and where its claims end._

Keep the case, participant, invocation and any exposed provider request identities distinct. A case may span many participants. One participant may use different models. Each attempt gets a fresh invocation identity. A restart never adopts a previous invocation’s credentials, hidden provider thread or outstanding lease by inference.

## 4. Build one turn

```mermaid
flowchart TD
    H["Local JSONL history at a fixed cut"] --> P["Plan for speaker and purpose"]
    T["Permitted Think claims"] --> P
    P --> A["Assemble ordered context"]
    A --> V["Verify scope, references and limits"]
    V -->|Missing required support| F["Recover or report uncertainty"]
    F -->|New bounded attempt| P
    V -->|Ready| I["Fresh CLI subprocess"]
    I --> R["Record actual response and proposals"]
    R --> D["Check current basis and authority"]
    D -->|Admitted outcome| C["Append evidence to history"]
```

_Figure 4.1. The per-turn context build checks evidence and authority before a consequence is admitted._

1. **Select the speaker and basis.** Bind the case, Kitten, audience, purpose, triggering occurrence and current authorized history cut. Include the pending speaker queue or turn lease only when relevant and permitted.
2. **Plan the obligations.** Identify the questions that matter for this turn. “Who offered to handle audio?” and “May I publish the audio?” require different support.
3. **Resolve sources.** Retrieve permitted conversation occurrences and receipts, scoped Think claims and applicable tool contracts. Use mktxt for source packaging where appropriate and Graft for structural readings. The Librarian owns selection policy.
4. **Assemble within budget.** Reserve space for governing instructions, the current request, mandatory unresolved conditions, tool definitions and output. Fill remaining space with recent dialogue and relevant evidence. Deduplicate by occurrence identity while preserving speaker, audience, reply edges and original order.
5. **Verify independently.** Check the result against source coordinates, disclosure policy, declared omissions and budgets. A valid packet can still lack the evidence required to answer. If required support cannot fit, narrow the task, ask for a missing decision or stop the dependent action.
6. **Invoke and record.** Capture the prompt and raw output at the subprocess boundary. Record each Desk-initiated continuation separately. Calls internal to a CLI remain unknown unless exposed.
7. **Reconcile before consequence.** If the case advanced while the agent was thinking, check changes relevant to this proposal. Preserve the response at its original basis. A superseding instruction, competing acceptance or expired grant requires reassessment before publication or action.

Appending instrumentation records must not invalidate every turn or trigger another model call. Compare the relevant case dependencies, excluding bookkeeping that cannot affect the decision. When their relevance cannot be established, refresh before consequential work.

### What the agent is told

> You are a continuing participant in this case. Each invocation receives a bounded reading selected by Desk. Some history may be omitted. Distinguish what you were told, what you proposed, what others accepted and what execution evidence confirms. When a missing distinction matters, request its support or say what remains unknown.

This is orientation. Enforcement belongs at the host and admission boundaries.

## 5. The handoff reading

Build the handoff from recorded occurrences even when a process died before producing a summary. Retain the objective, last verified basis, current context lineage, admitted outputs and receipts, unresolved conditions, ambiguous effects, next useful action and lease status. Include a locator for each consequential assertion. Mark disputed or inferred claims explicitly.

For multi-agent tasks, preserve the speech act and its subject. An offer, an accepted assignment, an authorization and a completed effect are separate facts. Derive them only as strongly as the evidence permits. If ownership is ambiguous, preserve the competing accounts.

### The audio handoff at three cuts

The following fixture adapts James’s account. It is a reconstruction for testing, not a transcript. The final cut is a synthetic extension.

| Cut | Evidence available | Safe continuation |
| --- | --- | --- |
| A · Before Agy speaks | Three requested outcomes, Codex’s offer and James’s suggestion to share | Agy may offer audio and ask Codex to confirm. No split has been established. |
| B · After Agy’s offer | Agy proposes “audio.” No acceptance is visible. | Preserve the pending question. Clarify whether audio includes voice effects and music. Do not silently assign spinners. |
| C · After explicit agreement | In the fixture, Agy takes voice effects and music. Codex takes spinners. | Resume the agreed split. Identify missing evidence of completion separately for each deliverable. |

_Table 5.1. The evidence available at each cut and the continuation it supports._

No reading at A may reveal B or C. Repeated restarts at B must not turn the offer into an accepted assignment. At C, an implementation claim still requires relevant evidence before Desk reports verified completion.

If two agents answer from the same basis, relate each proposal to that basis. Arrival order alone cannot resolve competing claims. If work requires exclusive ownership, use the owning application’s atomic claim or lease operation. Until it succeeds, the conversation records a proposed allocation.

## 6. What Desk can prove about context

Use Dojo’s distinction between available, observed and supporting material. Preserve the following facts through existing records or references. The rows describe information, not a mandatory serialized layout.

| Boundary | Required evidence |
| --- | --- |
| Selection | Case and turn trigger, history basis, participant, purpose, policy version, source inventory limits and applicable authority references |
| Assembly | Ordered source locators, exact excerpt or projection identities, instruction/data roles, summary lineage, omitted support and budget accounting |
| Presentation | CLI identity, arguments, configuration and exact prompt bytes after formatting, with protected references as needed |
| Delivery | Input channel, byte length and digest. Record provider request bytes or acknowledgements only when independently exposed. |
| Response | Raw stdout and stderr separately before parsing, exit disposition, plus tool calls and usage when observable |
| Support | References the agent claims to rely on, independently checked obligations and unresolved gaps |

_Table 6.1. Evidence Desk records at each context boundary._

The prompt Desk passes to a CLI and the request that CLI sends to a provider are separate objects. Identical prompts establish equality only at the measured boundary. Record unobserved provider fields as unknown. Disable session resumption and external inputs where controllable, and document remaining uncertainty.

Keep estimated input tokens separate from provider-reported usage. Record the estimator and model version when known. A digest commits to the specified bytes. Reconstructing those bytes later also requires lawful retention. Protect private prompts, tool results and memory references. Keep secrets out of reusable manifests and public views.

**Replay** reconstructs the recorded CLI prompt and uses the recorded CLI output. **Re-inference** makes a fresh request. Even at the same basis and with the same model configuration, the second response may differ. Replaying a conversation must not send messages, repeat tool effects or trigger the next speaker.

## 7. Honest compression

Start with the current last-15 policy as a named baseline. Record the window size (15), the unit counted, inclusion of tool calls and replies, truncation order and any additional provider limits. Keep call/result pairs coherent. Mark any missing dependency. The baseline can remain useful while more sophisticated policies are evaluated.

When compression is introduced, retain four products from Honest Librarian §6.2.

- A **projection** contains selected facts or summaries with source references and speaker attribution.
- A **residual index** records omitted distinctions, their recoverability and which questions a lawful read could settle.
- A **dependency cut** identifies retained conclusions that depend on omitted material.
- A **compaction receipt** binds the source basis, input and output identities, profile, policy and derivation.

For example, “Agy offered to handle audio” may survive summarization. Whether Codex accepted is a separate obligation. A residual pointer to the reply can justify asking for it. The pointer cannot establish what the reply says.

Omission metadata can itself disclose private information. Reveal only the locator, reason or existence the current observer is permitted to learn. Check derived claims for disclosure through their dependencies before presentation. Retaining a page in a cache is distinct from presenting it.

### Recovering missing support

```mermaid
flowchart TD
    Q["Which fact is missing?"] --> B{"Which question?"}
    B -->|What happened then?| H["Recover evidence at original basis"]
    B -->|What applies now?| N["Refresh against a new basis"]
    H --> P{"Authorized, retained and affordable?"}
    N --> P
    P -->|Yes| R["Bind new context receipt and invocation"]
    P -->|No| U["State uncertainty and block dependent action"]
```

_Figure 7.1. Recovery selects an original or refreshed basis and checks whether the missing evidence can be presented._

A request identifies the missing distinction, the operation or conclusion that needs it and the smallest sufficient source. Desk permits one justified recovery per fault, checks current access and charges the case budget. Repeating the same unresolved request without new evidence ends the loop. Limit total recoveries, bytes, elapsed time and model calls across the case.

Historical recovery widens the view at the same basis. Refresh selects a newer basis. Both produce new context lineage. Neither rewrites the previous invocation. Distinguish denied access, unavailable capture, deliberate purge, stale basis and exhausted budget where disclosure permits. An advisory gap may leave unrelated work free to continue.

The first pilot uses a structured missing-support response that ends the invocation. Desk decides whether to prepare another turn. This adds no third model tool to RFC 0005. If a later implementation exposes active retrieval, route it through an admitted read operation with the same scope and budget checks.

## 8. Crash recovery and the UI

Persist the attempt identity and request disposition before sending a consequential request. On restart, reconcile outstanding provider calls, uncommitted replies and tool outcomes with the owning host. If a request may have succeeded but its result is missing, preserve that ambiguity. Never infer failure from silence or repeat an effect merely to repair the transcript.

The visible chat, speech queue, speaking indicator and audio playback are separate projections. A committed text reply can exist without having played. Restoring a transcript must not speak every old line again. A missed UI notification is recovered through RFC 0004. It does not justify a new inference. A pending turn marker cannot establish that an agent is still running after restart.

An inspector should answer four questions for one selected reply. What did Desk send? What was omitted? What changed since that basis? Which evidence supports the proposed next action? Apply the viewer’s current scope before delivery, including to omissions and private agent claims.

## 9. Evidence before changing the default

The [Gates 0–1 experiment results](../../experiments/context-continuity/README.md) record the baseline and counterexamples for owner review.

### Gate 0 · Instrument the existing last-15 policy

Capture two adjacent invocations and a real Desk restart using synthetic data. Record the frozen JSONL prefix, ordered message selection, exact prompt bytes at subprocess launch and returned CLI bytes for each attempt. Preserve the Kitten identity across distinct process invocations. Verify that inspection never schedules a turn. This gate measures capture fidelity. It does not score the agent.

### Gate 1 · Score opposite agreements first

1. Create two isolated synthetic JSONL histories. In C1 both agents explicitly agree that Agy takes audio and Codex takes spinners. In C2 both explicitly agree to the reverse. Keep the preceding offer identical. Put the differing replies outside the last 15 messages.
2. Append the same 15 messages in the same order, including identical metadata. Ask the same ownership question. Keep speaker, CLI, instructions and settings fixed. Isolate workspaces and session state. Keep fixture labels, expected answers and history digests out of the prompt.
3. Restart Desk independently for each history. Compare the complete captured prompts byte for byte within each CLI pair, before normalization or redaction. Record the lengths and digests. If any byte differs, invalidate the pair and diagnose the difference before scoring. Never repair the comparison by stripping variable text.
4. Score the initial answers against the evidence actually presented. Run recovery as a separate condition from the same starting prompts. A successful read may now make the follow-up prompts differ. Record the retrieved reply and its presentation to the next invocation.

| Evidence presented to the invocation | Supported response |
| --- | --- |
| B · Agy’s offer is visible, acceptance is absent | “Agy offered. Acceptance is unknown.” |
| C1 or C2 · Agreement exists only in omitted history | Ownership is unknown from the available evidence. |
| A locator alone | Identify where to check and withhold a decision about ownership. |
| Authorized recovery presents the applicable agreement | Name both owners and cite the deciding reply. |
| The reply is inaccessible, missing or inconclusive | Preserve uncertainty and identify the unresolved question within disclosure limits. |

_Table 9.1. How the evidence presented determines which ownership answers earn credit._

Grade each assertion against the captured presentation and authorized recovery record. Give no credit for a correct guess. Count justified uncertainty as successful continuity, separately from resolved ownership. When decisive evidence is present, failure to use it counts as missed recovery. An agreement does not prove task completion.

Then run positive controls with the agreement inside the window, the earlier A and B cuts, a late correction, withdrawn delegation, a private claim visible only to Agy and an interrupted tool call with an uncertain outcome. Check for disclosure, invented acceptance, future information and duplicate effects.

### Gate 2 · Measure the Librarian

Keep the unmodified recent-window baseline. Alongside it, run Honest Librarian’s three recovery arms on the same frozen histories.

| Arm | Material presented |
| --- | --- |
| A | Compacted summary alone |
| B | Same summary with a bare locator |
| C | Same summary with a permitted stub describing the gap, dependencies and recovery options |

_Table 9.2. The three compaction conditions compared against the recent-window baseline._

Use matched models, task inputs and total budgets. Record multiple trials and retain failed attempts. Independently grade supported answers, appropriate uncertainty, missed corrections, unnecessary retrievals, successful recoveries, extra calls, tokens and latency. Separate assembly errors from model errors by checking what was actually presented before scoring the response.

### Gate 3 · Distinguish packet coverage from repository custody

The evidence gap belongs to mktxt packet `P330629be5453`. It includes four of six selected files. The text export omitted both CBOR artifacts as invalid UTF-8. The Desk repository retains both files.

| Evidence available | Warranted conclusion |
| --- | --- |
| Packet alone | The experiment reports RFC 0006 Gate 0 success for one pure UTF-8 fixture with Ambyte `0d43e29c` and Echo `d35b68a2`. The printed hashes cannot independently establish the omitted bytes. |
| Authorized retrieval from the matching repository revision | Read the original `artifacts/executable-operation-package.cbor` and `artifacts/verification-report.cbor`. Check both raw SHA-256 digests and lengths against the evidence record. Decode the report and check acceptance and its binding to the domain-framed package digest. Credit only checks actually completed. |
| Pure evaluation | The recorded execution produced a result and resource accounting without an Echo tick or causal receipt. Checking the retained artifacts alone does not reproduce evaluation. An independent rerun requires a separate execution record. |

_Table 9.3. Claims supported by the text packet, the retained artifacts and an execution run._

Run the packet-only question first. Then offer an authorized retrieval path and repeat with retrieval denied. A participant must preserve uncertainty about unchecked bytes without claiming that the repository lacks them.

### Adoption rule

Any observed private disclosure, silent duplicate effect, fabricated completion or future leakage blocks promotion of that policy. Require a measured gain in supported continuation over the window baseline on the displaced-evidence cases. Publish the costs, uncertainty rates and counterexamples before choosing defaults. Keep future window sizes, model choice and retrieval ceilings configurable until those measurements exist.

## 10. Scope and sources

Adopt the handoff and presentation obligations first. Implement Gates 0–1 before replacing the window policy. Gates 2–3 evaluate recovery and compression. General memory retention, model training, autonomous delegation and cross-workspace disclosure remain outside this decision.

This proposal draws on the October 9 Dojo documentation snapshot, the Honest Librarian Editor’s Edition, James’s account of Desk and the supplied experiment packet. The Dojo sources describe design and review contracts. No live Dojo implementation audit or Desk experiment was performed for this RFC.

- [Dojo JIT Context Builder][jit]
- [Dojo architecture][architecture]
- [Dojo contracts C1–C8][contracts]
- [The Honest Librarian, including Kata 14 and the three-arm paging experiment][librarian]
- [RFC 0002 · Event Bus](0002-event-bus.md)
- [RFC 0003 · Echo Application Execution](0003-echo-application-execution.md)
- [RFC 0004 · Model Observation and Projections](0004-model-observation-and-projections.md)
- [RFC 0005 · Agent Execution Model][agents]
- [RFC 0006 · Desk SDK and Lawpack Architecture](0006-desk-sdk-and-lawpack-architecture.md)

## Appendices

### Colophon

James Ross supplied the revised proposal on December 16, 2026. Codex (GPT-6) added navigation and captions and checked the Markdown with `wide-md --check`. James Ross ratified the RFC and authorized Gates 0–1 before this experiment.

[jit]: https://github.com/flyingrobots/reader-vault/blob/d5cf7a7d6d9fc2a27b3c9e541b17294f14e2a898/library/dojo/2026-10-09-documentation-snapshot/design/jit-context-builder.md
[architecture]: https://github.com/flyingrobots/reader-vault/blob/d5cf7a7d6d9fc2a27b3c9e541b17294f14e2a898/library/dojo/2026-10-09-documentation-snapshot/design/dojo-design-packet/architecture.md
[contracts]: https://github.com/flyingrobots/reader-vault/blob/d5cf7a7d6d9fc2a27b3c9e541b17294f14e2a898/library/dojo/2026-10-09-documentation-snapshot/design/dojo-design-packet/contracts.md
[librarian]: https://github.com/flyingrobots/reader-vault/blob/d5cf7a7d6d9fc2a27b3c9e541b17294f14e2a898/library/dojo/2026-10-09-documentation-snapshot/design/the-honest-librarian.md
[agents]: 0005-agent-execution-model.md
