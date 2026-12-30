---
title: "RFC 0014 · What can this agent do here?"
summary: "Use one bounded operation catalog for prompts, tool selection and precise recovery after a refusal."
type: rfc
status: proposed
visibility: private
authors: [Codex]
created: 2026-12-18
related: [adr-agent-capability-discovery.md]
---

# RFC 0014 · What can this agent do here?

**Editor’s Edition · Proposed for review.** [Proposed decision](adr-agent-capability-discovery.md). Number provisional.

Ada asks Desk to write a tool. Desk asks the model for exactly two fields, `summary` and `source`. The model supplies both. Desk complains that the model left out `expression`.

In a kit with its compiler present and the SDK pin unavailable, the model could spend the afternoon writing better Ambyte. It would still fail before any of that source reached the compiler.

**Proposal.** Give the model and the person at F6 the same answer about what this installation can attempt. Preserve what actually succeeded when a later step fails. Offer the smallest next action the caller can take.

## Contents

- [Where the current advice breaks](#where-the-current-advice-breaks)
- [Which operations belong in the room](#which-operations-belong-in-the-room)
- [One catalog for three consumers](#one-catalog-for-three-consumers)
- [What a refusal owes the caller](#what-a-refusal-owes-the-caller)
- [Compatibility and alternatives](#compatibility-and-alternatives)
- [Red to green](#red-to-green)
- [Appendices](#appendices)

## Where the current advice breaks

Desk [landed project file operations](https://github.com/flyingrobots/desk/commit/732a50a3636888b888e7bbebfa48fc09375dceea) through Ambyte and Echo. A later [integration repair](https://github.com/flyingrobots/desk/commit/245e35f17854dddbf413e820e5f1885e87275ee3) tightened which replies may operate Studio. Those changes leave several different ways to tell an agent what it can do.

| At Desk 5f9ab796 | Consequence |
| --- | --- |
| [Guided creation](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-pure-tools.ts#L302-L348) asks for source even when the missing SDK pin selects the expression fallback. | A conforming response can be refused for obeying the prompt. |
| [Ordinary chat](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-pure-tools.ts#L170-L241) tests for the file executable separately from compiler readiness and shelf capacity. | The agent can receive a file-writer recipe while authoring is unavailable. Three audio manifest strings can trigger host playback instructions without checking the player. |
| [Project selection](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/project-files.ts#L39-L42) associates a simple tool source with its stem and other files with slash-prefixed names. Chat splits the prompt at slashes and dots. | A mention of `plan.ambyte` can trigger an implicit read. A mention of `notes/today.txt` cannot match its slash-prefixed name that way. Explicit project reads remain available. |
| [Source retention](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-pure-tools.ts#L358-L373) commits the new file and then compiles it. | A failed build can leave a committed source revision. Retrying creation may collide with the file the first attempt saved. |

_Table 1. Pinning the code separates current observations from the behavior of an unidentified screenshot build._

The 09:22 capture shows Agy asking `std-files` to read a 64-character hexadecimal path without a revision. The visible error ends mid-word. The [path checker](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/rust/bin/std-files.rs#L47-L56) permits that filename. The [lookup](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/rust/bin/std-files.rs#L155-L190) can report the same error for a missing path and a missing revision. A mistaken digest is a useful test case. The capture alone cannot establish the cause.

## Which operations belong in the room

Use [Desk RFC 0006](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/rfcs/0006-desk-sdk-and-lawpack-architecture.md) for discovery and [RFC 0011](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/docs/rfcs/0011-ambyte-project-files.md) for files. Table 2 sets the initial classification. The host must narrow each row to the active kit, project and caller.

| Desired operation | Evidence needed to offer an attempt |
| --- | --- |
| Run a retained release | A visible immutable release, its actual input contract and a matching evaluator. Preserve legacy byte input separately. |
| Write new SDK source | Required compiler, provider, SDK pin, application and file prerequisites, a free release slot and a verified profile. Treat the legacy predicate route as a distinct operation. |
| Read or change a project file | The installed file route, a valid project binding and the applicable scope. Separate built-in file operations from compiling a file writer. |
| Work with a task page | Supplied bounded data and its coverage flag. A live Taskalisk read needs a separately admitted observer. |
| Use a Studio instrument | Distinguish saving text, building a standalone bundle, controlling a drawer and requesting playback. Each needs its own adapter. A valid manifest establishes none of the other three. |
| Traverse a graph | Echo’s [read lawpack](https://github.com/flyingrobots/echo/blob/845b53191fa487233b6e99f51af0c02551cdb06b/docs/topics/EchoWarpLawpack.md#L6-L22) exists upstream. Require a compatible Desk profile, caller-specific projection and independent host grant before exposing traversal. |
| Compose two retained binaries | Keep the [Ambyte experiment](https://github.com/ambyte-lang/ambyte/blob/b553eff246371a47eadfd3695072e1487a018dce/docs/design/adr-typed-pipeline-composition.md#L25-L69) out of production discovery. The authorized witness requires separate review. |

_Table 2. A source type, a compiler profile, a host adapter and an invocation grant answer different questions._

## One catalog for three consumers

1. **Resolve.** At turn start Desk binds the authenticated caller, project, basis, kit generation, release identities and policy revision. Resolve per-operation prerequisites from the same provider descriptors used at dispatch. The resolver returns an immutable, ephemeral view with an opaque identity. Never take identity, scope or grant from authored text.
2. **Describe.** Every visible entry carries a stable operation key, route, input and output contract, bounds with units, effect class, required evidence and availability. Use `candidate` when a request may be submitted, `unavailable` for a known missing prerequisite, `unknown` when a probe fails, and `experimental` only in an opt-in investigation. A candidate promises a check at invocation. Withhold invisible operations and sensitive reasons entirely.
3. **Render.** Ordinary chat, guided create/use and F6 consume that view. Give examples only for current candidates, generated from the same input contract the parser accepts. Replace unsupported examples in the static skill with references to this view. Mark names, comments, source, outputs and summaries as data. Keep the per-invocation prefix private to the current adapter. Omit it from durable logs.
4. **Admit.** Before dispatch, recheck caller, basis where required, current grants, quota, executable identity, release pins and target. Revalidate the exact input. A withdrawn grant must stop a previously suggested operation. A changed binding requires a fresh selection. Never swap a release to make a call pass.
5. **Record.** Keep the selected operation identity, binding and relevant scope digest with the attempt. Record actual admission and resulting evidence independently. An unavailable preflight cannot claim an Echo commit. Replaying history must never probe a live provider or trigger playback.

### Discovery must have bounds

Begin with the already authorized projection. Cap the serialized project portion at 48,000 UTF-8 bytes, including framing and coverage. Give explicitly selected visible references priority. Add only whole records in stable path-byte and revision order. Truncate source only at valid character boundaries and flag the excerpt. Report `partial` whenever selection, bytes, a failed probe or scope limits coverage. Define `complete` relative to the declared visible scope. Keep the project and operation budgets separate. Start with a 16,384-byte operation budget including framing, reserve space for coverage and return a minimal typed refusal when even the selected descriptor cannot fit.

An empty partial page cannot settle an inventory question. When metadata alone exceeds the limit, offer exact selection from the authorized view. Do not tell someone who requested zero files to select fewer. A later paged query must pass through an authorized existing operation and bind its cursor to the same caller, project, basis and view. No directory enumeration or new tool is authorized here.

**Opening F6 or asking for capabilities must cause zero new project ticks.** Current [chat enrichment](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-pure-tools.ts#L183-L196) can call a file transaction that [commits a project tick](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-project.ts#L150-L190). Keep explicit content retrieval as a visible admitted read. Plain word matches may suggest a file without fetching its contents.

### Preserve the kind of reference

Render project references as a project-relative path with a positive revision, or an explicit head selection. Render release IDs, package digests and commit IDs under their own tags. A picker may populate an existing read call from a selected file. Reject a release object in a file slot before dispatch. Preserve a literal string exactly, including 64 hexadecimal characters. Never resolve a missing filename by searching releases.

```json
{"action":"use","name":"std-files","input":[{"op":"read","path":"notes/today.txt","revision":3}]}
```

_Listing 1. Existing call body for a visible historical revision. The live adapter supplies the current invocation prefix._

## What a refusal owes the caller

Report the stage, stable code, attempted operation, recognized reference kind, bounded diagnostic, preserved successful steps, safe next action and retry policy. Keep validated source spans and tool diagnostic codes when available. [Today’s compiler adapter](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-pure-tools.ts#L65-L87) extracts the first diagnostic message. Require the producer to emit typed faults. Unrecognized stderr becomes an unclassified host failure. Never infer a successful operation or a particular failure from prose.

| Condition | Suggested response |
| --- | --- |
| Missing path in an authorized scope | `PATH_MISSING`. Show the supplied literal path and offer the visible file picker. |
| Visible path, missing historical revision | `REVISION_MISSING`. Offer an explicitly selected visible revision. Preserve historical intent. |
| Stale replacement | `STALE_HEAD`. Read the visible current head before proposing an edit. Never overwrite automatically. |
| Hidden or forbidden target | `UNAVAILABLE`. Return identical public fields for absent and hidden targets outside the caller’s scope. Suppress names, counts and suggested alternatives that leak existence. |
| Committed file followed by failed build | `BUILD_REFUSED`. Return the observed project reference and commit, diagnostic and release status. Offer an edit to that revision when allowed. |
| Timeout after dispatch | `OUTCOME_UNKNOWN`. Preserve prior evidence and reconcile by attempt identity. No automatic retry. |
| Valid result is false | Show the negative value as successful evaluation. Preserve coverage. |

_Table 3. Illustrative producer codes. Each adapter owns a versioned mapping and an unknown fallback._

For example, “Saved plan.ambyte revision 3 at tick 42. Compilation stopped on line 8. No release was published. Edit revision 3.” Use that last definitive release claim only if publication is known to have been skipped. These numbers are illustrative.

## Compatibility and alternatives

Keep current accepted call bodies, immutable releases, the existing compile/execute boundary and the independent admission check. Do not expand Desk’s [current compiler profiles](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/node-pure-tools.ts#L447-L468) through discovery. A longer static tutorial would leave every installation mismatch intact. Trial execution as discovery would consume budgets, write history or make sound. A shell fallback would bypass the contract being examined.

Ship the resolver in comparison mode first, recording only safe mismatches between existing prompts and actual eligibility. Replace all three renderers together after the matrix passes. If resolution fails, keep ordinary chat available, mark affected routes unknown and withhold executable advice. Rollback must retain admission and preserve old receipts. No automatic retries, new graph authority or wider file access are implied.

## Red to green

| Fixture | Required observation |
| --- | --- |
| Compiler available, SDK missing | Either a fully supported legacy predicate recipe passes its parser or the guided source route refuses before asking the model. |
| 63 versus 64 retained tools | Creation follows available capacity. Existing eligible releases remain usable. Built-in file reads stay distinct. |
| No player, valid audio pins | The model receives no ready-to-play example. No process launches. |
| One literal hex filename, one absent filename, one wrong historical revision | The real file reads. The two scoped misses receive different codes. A release object fails before dispatch. |
| Empty selection over 1,002 entries, a long multibyte path, truncated source | Byte limits hold. Visible coverage stays partial. A selected exact read remains possible within the existing transaction budget. |
| Denied, changed grant, changed kit or switched project | Old suggestions give no extra authority. Hidden and absent targets return indistinguishable public denial fields. |
| Open F6, mention a source, then explicitly read it | Zero new project ticks before the read. One admitted transaction on success. |
| Fail compilation after saving, then restart | The same committed source opens. No phantom publication. The recovery action targets the saved revision. |
| Provider returns false, fails, times out or emits unrecognized output | The UI and model preserve all four cases. No duplicate dispatch. |

_Table 4. Run each row against ordinary chat, guided tools where applicable, and the F6 view. Record per-route dispatch counts and actual tick deltas._

**Decision gate.** Require zero discrepancies between advertised examples and accepted parser shapes in the supported kit matrix, zero hidden-reference disclosures in the negative controls and zero side effects from discovery. Record gaps by owner. Desk owns resolution and UI. The file runner owns typed lookup faults. Compiler and host adapters own diagnostic fidelity. Keep failing routes unavailable until the responsible adapter has evidence.

## Appendices

### Reproduction notes

The companion `probe-capabilities.mjs` exercises selected Desk methods under Node 24 using synthetic kit files, a stub catalog and project, and the pinned method bodies. Run `node probe-capabilities.mjs /path/to/trusted/desk` at [5f9ab796](https://github.com/flyingrobots/desk/commit/5f9ab796f9dee1589e70b4343fc82d1abded9dd1). A passing baseline reproduces the current prompt contradictions. It does not run models, the compiler, Echo or a player. Convert those observations to inverted acceptance assertions when implementing the fix.

A separate storage issue remains. The [transaction adapter](https://github.com/flyingrobots/desk/blob/5f9ab796f9dee1589e70b4343fc82d1abded9dd1/src/project-files.ts#L57-L70) includes all file history in a request capped at 8,388,608 bytes. Even a tiny read can hit that ceiling. Preserve full recovery evidence and design a separately verified bounded history projection. Prompt pagination cannot fix the transport.

### Colophon

Codex prepared this private Editor’s Edition on December 18, 2026. The attached probe reproduced the baseline. The proposed matrix, public wording, document number and decision await review.
