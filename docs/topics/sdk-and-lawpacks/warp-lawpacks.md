# Ambyte lawpacks for Desk’s WARP systems

**Local design proposal · 2026-12-31.** Start with a pure room decision over a frozen round. Prove the compiler, provider, verifier and Echo can execute it together before introducing graph writes. The proposed coordinates below are planning names. They are neither installed capabilities nor new permissions.

## Decide what needs a lawpack

A lawpack gives Ambyte authors a pinned vocabulary of bounded types, operations, effects and failure cases. Use a pure module for reusable calculations over supplied values. Use a graph operation for a scoped read or a state transition. Let an Echo rule enforce the authoritative rewrite and issue any external intent. Only a live adapter with a verified release can perform physical work.

Start each flow with the smallest supported profile. Reuse the [room kernel](../../../audit/warp-chat.md) for arbitration. Do not maintain a second winner algorithm in Ambyte. A callable decision must use the same rule implementation or be checked against it before adoption. If no Ambyte caller needs an operation, keep it private to Echo.

| Existing contract | Reuse and limit |
| --- | --- |
| [Desk SDK](../../../sdk/desk.lawpack.json) and [application](../../../sdk/desk.application.json) | `desk.sdk@1.compute` supplies bounded tool values. Keep its pure surface. The application selects `echo.dpo@1`. A target selection alone proves no operation works. |
| [WARP read bindings](../../../rust/project-warp/src/lawpack.rs) | `echo.warp@1` and `echo.warp.atom@1` expose scoped snapshot and atom reads. Preserve denial before lookup. They grant no mutation rights. Verify bindings for room and session schemas separately. |
| [Standard file pack](../../../sdk/files/lawpack.json) | Retain `std.files@1` for project graph effects. Its manifest exports read, create and link. Keep the [revision and overlay rules](../../rfcs/adr-ambyte-project-files.md). A disk import or export is a separate grant and effect. |
| [Kitten](../../../sdk/kitten/lawpack.json) and [Studio](../../../sdk/studio/lawpack.json) | Keep `desk.kitten@1` identity and attestation types and `desk.studio@1` panel and event types. Both manifests expose compute profiles with no effects. Neither authenticates an actor or operates a player. |
| [Studio bundles](README.md#studio-integration) | Use Studio’s `studio.synth@1`, `studio.instrument@1` and `studio.ambient@1` for their supported authoring formats. Validate numerical and renderer capabilities again before release. |

## Proposed packages and graph ownership

Use seven candidate boundaries for the [workspace systems](../workspace/warp-runtime.md). Each row specifies the smallest operations to prove. Names describe **requests**. A program cannot assert that an external observation happened. Keep privileged observation ingestion, grant issuance and release claims out of the public authoring surface.

| Candidate | Typed values and requested operations | Bounded footprint and rejection test |
| --- | --- | --- |
| `desk.session@1` | Session and cut references, grant references, integer time samples, deadlines, attempt references and dispositions. Read effective authority, request lifecycle transition, schedule or cancel owned work | One session, named resource and deadline generation. Reject foreign epochs and spent grants. Only trusted admission may advance time or accept device evidence |
| `desk.workspace@1` | Input basis, surface, edit range, layout, selection, notice and reaction. Request focus, draft edit, review, submit or an authorized presentation change | One workspace and affected surfaces, draft or target. Reject stale layout and non-owner edits. Reuse the draft engine. Derive visual poses from admitted values |
| `desk.room@1` | Participant, turn, message, [strand and scoped recall handle](../workspace/kitten-turns.md), context page, mention, bid, hand and lease references. Request a post, bounded search or lookback, submit a bid, pass, hand off or request interruption | One room epoch, eligible seats, named turn and bounded visible pages. Reject bid impersonation, expired hands and private message traversal. Only the kernel awards the floor |
| `desk.invocation@1` | Catalog entry, context reference, operation request, typed result, stream sequence and tool continuation. Request eligible work or cancellation and inspect scoped progress | One slot, lease or continuation, scoped to the conversation, audience, invocation, attempt and bounded frames. Reject unbound tools, a sequence conflict or an invented completion. A frame is data, never a host callback |
| `desk.voice@1` | Utterance, segment, endpoint, reviewed transcript, sealed sentence, voice and audio position. Request review, narration, pause or stop within an existing grant | One capture or playback generation and bounded segment or sentence queue. Reject unsolicited mic starts, stale finals and resume without verified position. Keep audio buffers private to the adapter |
| `desk.performance@1` | Transport, arrangement, beat anchor, mix, instrument mapping and note group. Request validated play, stop, adjustment, ambient transition or scheduled note | One transport generation and bounded actions or voices. Reject invalid units, unsupported render profiles and superseded slots. Share this route across Studio, Jam, MCP and typing |
| `desk.settings@1` | Scoped settings patch, profile revision, capability snapshot and effective value. Request a bounded view, validated change or setup proposal | One scope, base revision and named fields. Reject stale changes and privilege escalation. A setup proposal cannot install anything by itself |

**Keep shared types small.** Session identity and causal references belong in a minimal common declaration layer. If importing the full session package would expose unnecessary operations, extract those types before composition. Avoid cyclic dependencies. Pass stable, verified references between independently admitted operations. Start with separate roots until a combined closure passes the real toolchain.

## How the packages cooperate

| Flow | Decision path | Live boundary |
| --- | --- | --- |
| Enter, edit, timeout and send | Session admits time and input. Workspace consumes a draft once. Room accepts the turn | Terminal and wake adapters supply observations. Posting inside WARP has no provider call |
| History, search, bidding and reply | The room opens slots. Each Kitten’s strand admits scoped eject, fetch and pin requests for future observations. Invocation binds exact requests. Room resolves the floor and admits publication | Provider and tool adapters return typed, ordered evidence. Search of retained data stays local. A [private reply](../workspace/kitten-turns.md#kitten-inspector-and-private-messages) cannot trigger public speech or a room post |
| Voice and interruption | Session checks the mic grant. Voice joins endpoint and transcript. Workspace reviews or Room posts. Room arbitrates takeover. Voice follows observed presentation | Capture, recognition, synthesis and playback have separate attempts. No authored program can manufacture consent or progress |
| Studio, typing and reactions | Settings supplies effective policy. Performance computes schedules from admitted inputs. Workspace derives badges, poses and meters | Player and synth return observations. Terminal renders the approved projection |
| Project edits and setup | Workspace or Invocation requests the appropriate file operation. Settings tracks catalog and installation state | Disk, installer and discovery probes require distinct authority. Discovery from an existing snapshot stays read-only |
| Rewind and live continuation | Echo selects a verified cut and restores grants and law pins. Session supplies branch-local authorization decisions | The external release registry remains on its live head. Only fresh claims can leave a resumed branch |

### First proof with the room

*Illustrative fixture.* Give a pure program round R with two eligible seats, both scored 70 tenths, stable seat order A then B, and a closed bid window. Request a typed candidate decision with its basis. Compare with the same pinned kernel policy under reversed arrival order. Expect A under the proposed tie rule. The program cannot set a lease or launch a provider.

Next, submit the candidate through Echo against the original basis. Revoke A’s eligibility before admission in a second run. The stale result must fail without an award. Fork before revocation, restore the old policy and reproduce the original decision with zero provider calls. If a graph effect cannot be lowered or verified, retain the pure fixture and leave that operation disabled.

## Build and verification plan

1. **Pin a working leaf.** Follow the [SDK ratification](../../rfcs/desk-sdk-ratification-decision.md). Record source and dependency digests, compiler and ABI, manifest, exports, adapter, target configuration, provider package, verifier and runtime. Preserve an actual execution witness. An authored JSON document and a successful build establish different facts.
2. **Constrain each operation.** Declare schemas, field sizes, units and rounding, error variants, operation profile, parametric read and write footprints and budgets for bytes, traversal, time and results. Resolve against authenticated inputs. Deny over-budget requests before partial disclosure or mutation.
3. **Check the binding.** Exercise a real caller and independent expected result, wrong digest, unsupported profile, stale revision, missing capability, out-of-scope subject and duplicate intent. Require unchanged graph and zero adapter calls for an unauthorized request. Preserve the first failed phase.
4. **Connect through receipts.** Admit one bounded operation at a time. Revalidate authority before dispatch. Feed verified public results into the next operation. Keep `ImportedIntent` refusal intact. Effectful and streaming Ambyte pipelines remain deferred. Desk’s streaming protocol uses discrete Echo admissions.
5. **Version and replay.** Keep old executable closures retrievable for authorized reproduction. A changed semantic contract gets a new coordinate or version and digest. Record migration as a rewrite. A missing old package permits labeled inspection when evidence suffices, never silent substitution during reproduction.

Only advertise operations whose installed route, parser, grant, witness and budgets agree under the [capability decision](../../rfcs/adr-agent-capability-discovery.md). Reuse the [witnessed effects](../../rfcs/adr-witnessed-studio-effects.md) and [numerical contract](../../rfcs/adr-studio-numerical-contract.md) across UI and agent paths. The [local task plan](../../../audit/warp-plan.md#proposed-missing-tasks) separates authoring evidence from live activation.
