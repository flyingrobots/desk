# Audit what happens outside Echo’s tick

Work as a principal engineer tracing an actual Desk session. Answer three questions for every consequential operation. What did Echo commit? What did a host do or observe separately? Which stronger claim, if any, can reach a person, an agent, or the next tick without evidence?

Audit `flyingrobots/desk`, `flyingrobots/echo`, `ambyte-lang/ambyte`, and `flyingrobots/studio`. Produce a read-only report and reproducible tests in a separate scratch directory. Leave repositories, accounts, project state, and real devices untouched. Use isolated temporary stores and instrumented fakes for processes, models, network, audio, and clocks. State what each fake can establish.

## Establish scope before grading anything

1. Record remote, full commit SHA, branch, dirty status, OS, build profile, flags, lockfiles, and the compiler, provider, lawpack, verifier and runtime identities used by each test. Compare what Desk actually loads against upstream heads. Resolve pins in manifests, installers, launchers, Wasm builds and retained artifacts. Treat a documentation pin, an installed binary and the main branch as separate evidence. Mark unknowns and inaccessible paths explicitly.
2. Read repository instructions, current accepted ADRs, RFCs, and test contracts. Cite the rule that makes a path wrong. Label new rules as recommendations. Inspect history with targeted log, blame and diff. Distinguish the introduction of a path from subsequent repairs. Avoid assigning a screenshot to a build without an identifying trace.
3. Define tick admission, commit, durability, readback, publication and recovery from code. Establish which graph, project, session, segment and tick coordinate an ID names. Check whether independent histories can share a sequence number. Distinguish evaluation, verification and a committed state transition. Explain exactly which bytes a digest covers and what remains unavailable from that digest.
4. Inventory every shipping entry point and its writers. Trace forwards from inputs and backwards from sinks, including asynchronous callbacks and error paths. Reconcile the two sets. Include tests, migration, debug, compatibility and offline paths separately. Record excluded directories, generated artifacts and uninspected dependencies with reasons. A grep result starts a trace.

## Decide what belongs where

Split each operation into steps. Record its current class and its appropriate class. Use these categories or justify refinements.

| Class | Review question |
| --- | --- |
| Committed transition | Which validated input and prior basis determine the new state? Which receipt and readback identify it? |
| Pure computation | Can verified bytes be evaluated without changing state? Does any consumer treat an evaluation as a commit? |
| Host input | Where do clock, randomness, local data, model outputs or device observations first affect a later decision? Is the relevant value captured, scoped and replayable? |
| Host action | Who authorized the effect, how is it correlated, and what is the strongest observation the adapter can report? |
| Durable projection or separate store | Can it be rebuilt from commits? If it carries additional authority, what resolves conflicts or missing writes? |
| Ephemeral presentation | Can removing, delaying or stalling the view change state, issue a command, or fabricate evidence? |
| Unresolved | What single observation would settle this case? |

Let the starfield, audio device, TTS and wall clock live outside deterministic evaluation. Investigate where their values enter authoritative state or claims. A host can acknowledge that it spawned a process. A renderer can attest to computed PCM. Neither establishes what a person heard. Distinguish an explicit user report from machine telemetry. Treat claims of success without corresponding evidence as findings even if no persistent state changed.

## Start here, then expand to every route

Use the following as historical leads. Recheck every path at the selected commits.

- **Desk** at `5f9ab796f9dee1589e70b4343fc82d1abded9dd1`. Trace terminal and paste through draft, prompt, provider, streamed chunks, complete reply, optional tool invocation, project activity, chat log, speech, UI and follow-up. Inspect `src/desk-terminal.ts`, `src/echo-draft-engine.ts`, `src/node-agents.ts`, `src/node-chat.ts`, `src/agent-reply.ts` and `src/desk-app.ts`. Account for auto-start, stop, timeouts, cancellation, project switches, shared shelf and chat state, handoffs and invocation identities.
- **Desk persistence**. In `src/node-project.ts`, `src/project-files.ts` and `src/node-pure-tools.ts`, separate package verification, pure evaluation, trusted text commits, attachment publication, local cache, staging, directory rename, shelf linking, log sync, and emitted history. Test the interval between recording a verified release and linking its file. Check whether a reply digest can survive a failed chat append or missing dispatch. Include Kitten and SDK preparation, generation switches, fallback profiles, and stale or absent binaries.
- **Desk live effects**. Follow `src/studio-bridge.ts`, `src/node-ambient.ts`, `src/ui/synth-studio-drawer.ts`, all `rust/src/bin/desk-*.rs` players, and `scripts/desk-jam-mcp.mjs`. Compare ordinary replies, tool results, keyboard shortcuts and MCP. Trace every path from declared capability to actual handler, validated units, queue order, child process, stderr, telemetry, exit, UI label and agent-visible result. Trace the drawer’s elapsed time, chord, channel names and fallback waveform to their sources. Check whether an animated view can appear without an observed start.
- **Studio**. Desk pinned `a400deeb57a8e39b369f0f6afc2163c09d8bb2cb` in `Cargo.toml`. Compare the Ambyte examples and manifest checker in `lawpacks/` and `scripts/check.mjs` with the host conversion and actual consumers in `src/{track,jam,dsp,wav}.rs`. Trace parameter units, rounding, ranges, bounds, unsupported fields, persistent voice state, pending commands, bar application, render and device consumption. Establish whether floats, unstable filter state, nonfinite samples or their quantization can affect any canonical bytes, result, branching, or later command. Separate host DSP policy from guarantees the language actually enforces.
- **Echo**. Trace Desk’s loaded Wasm draft and trusted text host, `warp-core` evaluation and admission, effect planning, grants, commit, publication, observation, replay and recovery. Inspect `docs/topics/EchoWarpLawpack.md`, `crates/warp-core/tests/echo_warp_lawpack_tests.rs`, `echo.warp@1` and `echo.warp.atom@1` at `845b53191fa487233b6e99f51af0c02551cdb06b`. Follow grants and caller projections back to their host. Verify which surfaces Desk actually consumes. Check even read-only-looking operations such as prompt-based source selection that may create a project transaction.
- **Ambyte**. At `b553eff246371a47eadfd3695072e1487a018dce`, follow a pure intent and a file-effect intent from source through lowering, provider selection, lawpack, emitted package, report, runtime checks and host use. Compare `docs/studio.md` with host JSON and line protocols. Read `docs/design/adr-typed-pipeline-composition.md` and identify exactly what its controlled witness establishes. Check whether production adapters validate matching inputs and outputs, operation identity, units and authority. Distinguish a capability absent from the target from a rejected program or unsupported host mapping.
- **Version control**. Desk’s `experiments/ambyte-echo/README.md` describes a separate Gate 0 witness at Ambyte `0d43e29c8093dd86d5a077c3e8806530b9c3551a` and Echo `d35b68a24e35fa89bec46b2b88e59d343d1e457e`. Do not silently substitute later upstream features for the runtime under test.

## Include WARP Drive and all six integration boundaries

For the RFC 0015 and 0016 work, distinguish installed paths from proposed ones. For each new or linked adapter inspect its actual dependency lock, input capture, ambient reads, logs, caches and credential use. Add a row marked proposed when there is no implementation to inspect. Never count a model test toward product coverage.

- Trace picker, preview, authority, root binding, races, staging, publication, flush, reopen and durable outcome separately. Force original A, external edit B and fork C. Check that the private bytes of B remain outside the project unless separately admitted. Instrument directory operations during cold replay with the source removed.
- Trace Remit’s evidence and any independent grant. For Graft, follow the immutable selected bytes all the way to the projected outline, logs, captions and next model input. Change recipient between stages and ensure hidden material never appears.
- For git-cas, distinguish handle, manifest, payload verification and retention. For git-warp, distinguish readings from terminal coverage and record the actual frontier. Verify that a graph observation cannot be mistaken for a project tick.
- For Taskalisk, compare the capture and offline plan with the live boundary disabled. For Axio, check the exact candidate, policy, original evidence and verifier. Disable GitHub writes. A favorable decision must produce zero edits, merges or publications.
- Repeat after dropping a grant, provider binary, last chunk, retained observation and final receipt. Check that no fallback obtains fresh input during historical evaluation. Count hidden side effects from provider telemetry separately from business effects.

## Execute a fault matrix

For every distinct persistence or effect protocol, draw the state machine actually implemented before proposing a corrected one. Give every edge an actor, precondition, durable evidence, visible wording, allowed next states, cancellation rule and recovery owner. Distinguish requested, admitted, dispatched, acknowledged, applied, finished, failed, cancelled and unknown only where those states have meaning. Check if IDs survive restart and if an old callback can decide a new attempt.

Run a happy path and at least one adverse case per protocol. Record every unrun case. Use deterministic fault injection at these boundaries.

| Scenario | Tests and observations |
| --- | --- |
| Commit and publication | Refuse stale basis. Drop publication after a valid commit. Fail a write, sync, rename, link, readback or log append at each boundary. Restart cold, compare state, pending directories and receipts. Check duplicate writers, segment rotation and project switches. Distinguish process crash from power loss. |
| Live action | Remove a binary, fail launch, close stdin, exit nonzero or by signal, mute output, return only synthetic samples, time out and deliver a late acknowledgement. Kill between commit and dispatch, then between dispatch and observation. Verify that uncertainty stays visible. |
| Ordering | Request play then stop in one batch. Put a malformed play after a valid stop. Replace track A with B and inject late A telemetry. Press Space during B. Race cancellation with reply completion, TTS and project publication. Verify actual calls, terminal state and returned flags independently. |
| Contract mismatch | Compare single fence, prose plus fence, partial, declined, failed and tool-result replies. Exercise 0/1/2/650/1000 gain, null note, 64/65/140 notes, 8/9 patches, missing terminator, extreme cutoff and release, unsupported instrument fields and unknown operations. Count accepted, rendered and reported notes. |
| Replay | Restart twice from the same evidence with different clock, scheduling and host availability. Compare canonical state and IDs within the claimed determinism scope. Count external calls. Historical replay must never reissue a live effect. Distinguish recovery of authorized pending work from replay. For ambiguous dispatch, require reconciliation or explicit new intent before a non-idempotent retry. |

Report any divergent results and the smallest fixture that triggers them. Do not promise exactly-once physical delivery from a ledger alone. Document the limitations of each adapter.

## Return an audit someone can act on

1. **Scope and coverage table** with repository, commit, target, path, entry point, reachable sinks, classified count, untraced count, reason and next check. List flags, commands, fixtures, tool versions and exit codes. Distinguish run, static, inferred and blocked.
2. **Boundary inventory** as CSV and a readable summary. Use one row per step with these columns.

   `id, repo_sha, path_lines_symbol, trigger, actor, step, current_class, expected_class, authority, inputs, outputs, prior_basis, tick_or_none, correlation_key, persistence, observer, strongest_supported_claim, actual_claim, crash_window, recovery, replay_behavior, evidence, verdict`

3. **Traces and state tables** for an edit, a retained pure operation, a project file transaction, the one-note Studio case, a Jam update and a cancelled conversation. Show successful and failing paths side by side. Name any missing edges. Keep a separate table of intentional host-only activity and its invariants.
4. **Prioritized findings** with ID, impact, likelihood, confidence, exact pinned source permalinks, applicable contract, minimal reproduction, expected vs observed result, invariant, smallest fix, owner repository, dependencies and regression assertion. Flag possible state loss, unintended repeated effects and unsupported success claims first. Give an explicit reason for every proposed blocker.
5. **Remediation order** with the first three implementable changes, a test that fails today for each confirmed defect, and a release check. Include unresolved questions and coverage limits. Link each finding to inventory rows and trace evidence. Preserve failures alongside successes. Never convert a missing observation into a diagnosis.
