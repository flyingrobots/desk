# External inputs, effects and rewind in Desk

**Design proposal · 2026-12-31.** Use this contract for every [session](session-lifecycle.md), [workspace interaction](ui-state-machine.md), [submission](prompt-submission.md), [conversation](conversation-history.md) and [runtime system](warp-runtime.md). The [Ambyte plan](../sdk-and-lawpacks/warp-lawpacks.md) identifies which parts authored programs may request.

## Which permission applies after rewind?

**Rewind restores the permissions at the selected tick.** Grant, deny, delegation, scope, policy revision, consumption, expiry and revocation are graph facts. Resolve them at the selected cut using that branch’s logical time and law versions. Store the actor, operation, resource, grant chain, decision and reason on the receipt. A live permission cache cannot answer a historical question.

*Illustrative trace.* At tick 10 a Kitten receives permission to read a project attachment. At 11 it reads the attachment. At 12 the permission is revoked.

| Operation | Expected decision |
| --- | --- |
| Seek to 11 | Show the effective grant and its use. Reproduce the read under the original law. |
| Advance through 12 | Apply the recorded revocation. A later read is denied. |
| Fork at 11 and make a different local edit | Inherit the grant at 11. Evaluate the next read under that grant. The parent’s later revocation has no effect on the child unless admitted there. Editing still requires its own permission. |
| Fork at 12 | Start with the revocation in force. Rewinding a consumed one-use grant to **after** its use likewise leaves it spent. |
| Ask for a new physical action | Evaluate the branch rule first. Separately require present authority for the live resource. A historical mic grant can explain an old capture even if the OS now denies opening the device. |

Keep three questions distinct. **What could that actor do then?** Use the restored graph, including the original decision about any external grant. **Who can inspect the evidence today?** The enclosing workspace checks present access before disclosing protected bytes. **Can Desk act on the outside world now?** The live session checks current host and recipient authority at release. Model these checks as separate graph decisions. Never silently replace a historical answer with today’s answer. If required evidence is unavailable to the verifier, report a gap.

A branch-local grant remains effective on a live child according to its own rules. A real service token, open device, outstanding launch ticket or spent external quota cannot be recreated by copying that grant. Record newly observed external permissions on the live branch. A permission chosen to apply across branches must have an explicit enclosing authority and scope.

## What crosses the boundary?

Use a versioned, canonical encoding with bounded values. Each domain page adds its own fields to these records. A missing field is different from an observed zero, silence or refusal.

| Record | Required evidence |
| --- | --- |
| External command or sample | Kind, event ID, authenticated actor or identified sensor, trust level, source epoch and sequence, subject, observed revision, exact normalized value or immutable reference, units, schema, normalization version and error if any |
| Admission | Session, project, worldline, owner epoch, relevant graph roots, batch and order, logical time, rule and policy pins, grant basis, rejection or decision, causal parents and resulting receipt |
| Derived intent | Originating receipt, ordered occurrence, kind, destination, exact request reference and digest, limits, capability requirements, expected result type, cancellation scope and deadline |
| Release | Live branch and generation, intent ID, stable attempt ID, dispatch key, current authority evidence, serialized claim, actual outbound parameters after conversion, send outcome and uncertainty |
| Returning observation | Attempt, producer and epoch, sequence, source time and units, receipt order, phase, exact result or error, provenance, coverage and terminal disposition. Distinguish a host report from independently verified evidence. |

**Keep the values needed for the claim.** Retain bounded immutable payloads under the project’s access and expiry policy. Bind references to schema, byte length, digest and revision. A digest can check supplied bytes but cannot reconstruct them. Never capture credentials. Keep raw microphone samples transient. Redact before persistence where required. If a secret affects authentication, retain the credential reference and authorization outcome. Mark omitted, expired, corrupt and inaccessible inputs separately. Limit replay claims to the retained boundary.

External reads include environment, installed versions, local storage, microphone permission and service discovery. An unsolicited event can initiate admission. A deliberate probe needs a prior intent. Pure reads of an already admitted snapshot have no external call. An internal graph-to-graph request carries a source receipt, target binding and idempotency key. If it crosses a real transport, also account for that delivery as an effect.

Record any nondeterministic choice that affects a decision. Use ordered integer samples for clocks, a pinned generator and seed plus draw index for deterministic randomness, or retain the actual external draw. Record ordering choices at admission. Recompute derived deadlines, winners and note schedules from these values. Never query the current environment to fill a historical gap.

## How release works

1. Validate the command and commit the rewrite with its intent. A refusal or failed commit cannot trigger ordinary I/O. Return the prior disposition for a matching retry. Reject reused identities with different payloads.
2. In live mode, serialize the durable claim against revocation and recheck the resource at dispatch. Stop winning first prevents release. If dispatch wins, a later stop requests cancellation. An attempt can have real consequences before Desk sees an acknowledgment.
3. Commit each outcome separately. Quarantine contradictory duplicates. A late result can resolve evidence for an old attempt without reviving its rights or updating a different branch. Keep accepted, started, partially delivered, completed, failed and unknown distinct.
4. After a crash, check the current release history, including effects **after** the selected historical cut. Keep that history in an append-only WARP registry outside the branch being rewound. Bind records to the source worldline, attempt and resource. If release is uncertain, query the target under fresh authorization or hold the affected operation. Use an idempotent retry only with a verified target guarantee. Otherwise require explicit resolution of duplicate risk.
5. Preserve emergency stop even during storage failure under the [witnessed Studio decision](../../rfcs/adr-witnessed-studio-effects.md). A safety interlock may only halt or relinquish resources. Disable new starts, mark the evidence gap on recovery and obtain a fresh observation before claiming success.

A sent prompt, an exported file, a billed call and already audible audio survive rewind in the physical world. A compensating action needs a new authorized intent and its own outcome. It cannot erase prior disclosure.

## Seek, reproduce, fork or go live

```mermaid
flowchart TD
    L["Live head"] -->|request rewind| Q["Fence dispatch and settle old work"]
    Q -->|record disposition| I["Inspect verified cut with effects disabled"]
    I -->|seek| I
    I -->|original inputs and laws| R["Reproduce and compare roots"]
    I -->|explicit intervention| F["Fork at parent cut"]
    F -->|matched input| F
    F -->|missing or changed request| B["Input required"]
    B -->|supplied evidence| F
    I -->|return to latest head| G["Check live authority and unresolved attempts"]
    F -->|explicit live activation| G
    G -->|blocked| H["Hold affected resources"]
    H -->|reconcile| G
    G -->|fresh epoch and leases| L
```

*Proposed interactive rewind.* Quiesce the live producer before taking over its resources. Record outstanding attempts even when settlement is unknown. A separate read-only inspector can seek a pinned snapshot without suspending an unrelated live session. Its controls belong to the inspecting session. They cannot change the inspected timeline.

- **Inspect.** Select a verified cut by project, worldline, genesis, cursor, root and receipt, with exact linked room and project cuts. Cursor C includes entries before C. Where a fork API takes the last included entry, use C − 1 for C greater than zero and genesis for zero. Refuse inconsistent references. Reconstruct from checkpoints and patches. Historical “playing” describes that cut alone.
- **Reproduce.** Execute the original rules from a verified starting point with the original ordered inputs, including authority observations. Compare resulting roots, receipt contents and ordered intents at each cut. Simulate historical claims from evidence. Keep live adapters and the real release registry disconnected. Stop at the first divergence. Applying saved patches alone proves inspection.
- **Fork.** Link the child to the immutable parent cut and record a specific intervention. Carry forward graph state, permissions, logical deadlines and pending work as of that cut. Recompute subsequent decisions. Never copy the parent’s later effects or decisions as commands. Admit any selected future input stream explicitly.
- **Match a response.** Require the same causal request, occurrence, subject, recipient, payload, provider configuration, authority basis and sequence. Map common-prefix identities explicitly across branches. Label borrowed responses as recorded evidence. A different prompt, device or policy requires fresh input. Stop with **Input required** or admit a labeled simulation. Never silently invoke the real adapter.
- **Activate.** Returning to the original live head differs from continuing a historical branch. For either, verify current ownership, fence previous dispatch, reconcile affected releases, commit a fresh epoch and rebind clocks. Retire inherited execution handles and queued physical starts. Require fresh intent for live capture, provider calls, audio, writes and disclosure. A preview of recorded audio is a new playback operation in the inspector.

These distinctions follow the [portable replay proposal](../../rfcs/0018-portable-verifiable-forkable-replays.md#four-operations-with-different-evidence). They specify required Desk behavior. They do not assert that the current runtime implements branching.

## Other workspace boundaries

| Route | External inputs and retained values | Effect request and evidence returned | Rewind |
| --- | --- | --- | --- |
| Project and Jim | Selection, edit delta, base revision, format and scoped bytes | Load or publish immutable data with project, parent, length and digest. Retain verified new revision, refusal or conflict | Restore draft and revision. No disk overwrite |
| WARP Drive | Chosen subject, grant, observed bytes, encoding and metadata | Read or export exact bytes under a named target and creation policy. Record actual byte count, resulting identity, denial or partial write | Reuse captured bytes. A new export requires fresh authority |
| Records and tools | Scoped query, subject, catalog revision, capability and invocation arguments | Request bounded evidence or a verified worker. Record coverage, source identity, receipts, outputs, errors and omissions | Resolve only retained evidence. Never launch a worker or scan mutable logs |
| Installation and publication | Explicit confirmation, artifact digest, destination and expected prior revision | Request exact package change. Record separate build, verification, publish and discovery outcomes | Historical installation status grants no live capability. Reconcile actual versions before use |

## Release tests

For every route, run the same trace with the real entry point and counting adapters, then with live ports disconnected. Compare decision receipts, state roots and ordered intents. Require zero external dispatches during reproduction, seek and offline fork. Include grant and revoke on opposite sides of the cut, a missing blob, identical and conflicting retries, a changed request, a crash on either side of release, a late acknowledgment from the parent and an attempted live restart while the old owner is active. A blocked route must explain which evidence or authority is missing.
