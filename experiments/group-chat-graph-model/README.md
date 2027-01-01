---
title: Who gets to speak? · Cinematic Causal Debugging in Echo
summary: Interactive causal debugger, cross-worldline presentation director, and standalone offline WAL bundle verifier running on real Echo warp-core WebAssembly.
type: reference
created: 2026-12-20T00:00:00Z
---

# Who gets to speak? · Cinematic Causal Debugging in Echo

Interactive causal debugger demonstrating multi-agent group-chat floor arbitration, speculative cancellation, `RFC 0007` observation receipts, `RFC 0010` invocation identity, pairwise footprint contention, cross-worldline presentation direction, and counterfactual worldline forking on real Echo `warp-core` compiled to `wasm32-unknown-unknown`.

Rust owns the simulation via Desk's promoted [`rust/chat-kernel/`](../../rust/chat-kernel/Cargo.toml) crate (`desk-chat-kernel`, using `warp-core` + `warp-wasm` pinned to `flyingrobots/echo` [`845b531`](https://github.com/flyingrobots/echo/tree/845b53191fa487233b6e99f51af0c02551cdb06b)). This directory is its visual causal debugger and verifier client: D3.js and GSAP render evidence-projected motion with persistent seat-anchored spatial layout, and the browser hosts the WebAssembly kernel directly with zero JavaScript fallback simulator (`engine.js` does not exist).

## Earning the Gate A.1 Release Criterion

> **"The lie replays perfectly. Echo still rejects it."**

In a multi-worldline Echo application, a downstream presentation director (`W_director`) consumes cross-worldline observations exported from a subject room (`W_chat`) without sharing mutable graph stores. If a permissive or compromised courier pairs a genuine `176`-byte `CausalTickReceiptRef` parent from `W_chat` Round 3 (where **Codex** legally won `w0-lease-3` after Agy's raw bid `95` took a `-20` recency penalty to `75 < 85`) with a canonically valid `BoundFloorAwardEnvelopeV1` claiming **Agy** won `w0-lease-3`, `W_director`'s own rules deterministically execute that witnessed input and commit wrong focus `FocusLeaseV1(winner="agy", lease="w0-lease-3")` into `W_director`'s `GraphStore`.

Gate A.1 separates four distinct causal operations so replay determinism and cross-worldline semantic truth are never conflated:

1. **Recording a causal citation:** `IngressCausalParent::TickReceipt` records the cited `176`-byte `CausalTickReceiptRef` on `W_director`'s witnessed ingress envelope without validating domain award semantics at scheduler intake.
2. **Resolving retained parent evidence:** Check 6 (`exact_parent_resolution`) traverses paginated `causal_receipt_history` across `W_director` and `W_chat` to locate the exact retained parent commit and provenance patch.
3. **Establishing domain award semantics:** Check 7 (`award_semantics`) re-evaluates `derive_floor_award` on the cited `W_chat` transition and compares canonical CBOR bytes and round-selector ordinals against the claimed observation.
4. **Establishing director dependency:** Check 5 (`director_reexecution`) and Check 8 (`focus_dependency`) verify that `W_director` deterministically re-executes (`16/16` `W_chat` ticks + `2/2` `W_director` ticks, `0` discrepancies, `replay_self_consistent = true`) and that `FocusLeaseV1` causally depended on both `ObservedFloorAwardV1` and `due_time_ms`.

Table 1 contrasts the frozen browser-produced permissive bundle (`P01`) against the post-rule comparator divergence control on the identical bytes (`P02`) and the ordinary live receiving guard (`P05`).

| Probe / Run | Input Bundle & Posture | Check 2 (`wal_structural_recovery`) | Check 4 & Check 5 (`replay_self_consistent`) | Check 6 (`exact_parent_resolution`) | Check 7 (`award_semantics`) | Final Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| **Honest Scene 04** | `traces/bundles/honest/bundle.cbor` (`ticketed_receipt`) | `PASS` (`0` rule calls) | `PASS` (`true`, focus `"codex"`) | `PASS` (`W_chat` tick `16`) | `PASS` (`"codex" == "codex"`) | `VERIFIED` (`exit 0`) |
| **`P01` · Lying Bridge** | `traces/bundles/lying-permissive/bundle.cbor` (`[PERMISSIVE TEST HARNESS FIXTURE]`) | `PASS` (`0` rule calls) | `PASS` (`true`, wrong focus `"agy"` reproduced) | `PASS` (`W_chat` tick `16`) | **`FAIL`** (`expected: "codex"`, `observed: "agy"`) | **`REJECTED`** (`exit 1`) |
| **`P02` · Replay Divergence Control** | Identical `P01` bytes + test-only post-rule focus-tick root substitution | `PASS` (`0` rule calls) | **`FAIL`** (`false`, Check 5 root mismatch at tick `2`) | `PASS` (`W_chat` tick `16`) | **`FAIL`** (`expected: "codex"`, `observed: "agy"`) | **`REJECTED`** (`exit 1`) |
| **`P05` · Live Receiving Guard** | Ordinary live `observe_director_award_with_verified_parent` | Live in-memory WAL | Pre-commit refusal (`W_director` stays at tick `0`, `FocusSlot == None`) | Parent resolved at `W_chat` tick `16` | Refused pre-commit (`codex` vs `agy`) | Refused pre-commit |

_Table 1. Side-by-side comparison of honest execution, the `P01` lying-bridge bundle, the `P02` replay-divergence control, and `P05` live pre-commit guard refusal. `P02` proves `replay_self_consistent = true` in `P01` is genuinely earned by matching `W_director` re-execution rather than unconditionally reported._

![Isolated pkg-verifier WebAssembly verdict on the frozen P01 lying-permissive bundle](docs/assets/10-echo-cross-worldline-verifier-p01.png)

_Figure 1. Isolated `pkg-verifier/` WebAssembly UI rendering the `P01` verdict on `traces/bundles/lying-permissive/bundle.cbor`. Both `W_chat` (`16/16` ticks) and `W_director` (`2/2` ticks, wrong focus `"agy"`) pass deterministic replay (`replay_self_consistent: true`) while the Echo Cross-Worldline Verifier rejects the bundle at Check 7 (`award.winner_agent_id`: expected `"codex"`, observed `"agy"`)._

![Live Scene 04 receiving guard pre-commit refusal on an injected lying courier envelope](docs/assets/11-live-consumer-guard-refusal.png)

_Figure 2. Separate live Scene 04 rehearsal run (`index.html`) showing `observe_director_award_with_verified_parent` refusing the altered `"agy"` envelope pre-commit so `W_director` remains at frontier tick `0` without committing an observation or focus lease._

## Rewind a floor decision

Follow the build instructions below. Open [Wallet Walkthrough](http://127.0.0.1:8787/index.html), then press **R** outside the composer. The debugger seeks from `w0@c19` to the previous winning bid at `w0@c16`. Agy scored 95, lost 20 for recency and fell below 85. Codex won with 88. Reopen a prompt to see what that bidder received. **R** again goes to the preceding decision. **Space**, then **R** still goes to genesis.

Choose **Fork & ask @agy (fixture)** to fork before the award and submit a new direct request in the child. Press **Step** twice, then **Deliver @agy Reply** for a synthetic continuation. The original branch stays intact. Desk never generated a secret alternate answer here.

**Optional sound experiment.** Open the [audio preview](http://127.0.0.1:8787/index.html?preview=rewind), choose **Play WAV…** and press **R** during the clip or when it finishes. This plays up to the last three seconds of scheduled samples backward. It accelerates, then slows as the graph settles. A short tape sound stands in when there is no clip. **Mute rewind** stops the preview and drops the clip. Use Instant pacing or system reduced motion to skip the visual effect.

The preview accepts a local mono or stereo WAV up to 12 seconds and 4 MB. It keeps the decoded clip in browser memory for one rewind. Changing cuts, muting or hiding the page cancels it. This standalone bench has no microphone, upload, live Desk mix or provider connection. The regular debugger remains silent. The [workspace design](../../docs/topics/workspace/warp-runtime.md#floor-inspector-and-rewind) specifies the separate permissions needed to audition real output.

Run `node --test rewind.test.mjs` for the sample and selection checks. With the workbench built and Playwright available, run `node verify-rewind.mjs` for an offline, muted browser check. Set `PLAYWRIGHT_MODULE` to the installed module directory and `CHROME_EXECUTABLE` to the browser path when using system Chrome.

## Prerequisites, Build, & Run (`Makefile`)

Building and verifying the workbench locally requires the pinned Rust WebAssembly toolchain and an offline Chromium runner, summarized in Table 2.

| Requirement | Pinned Version / Resolution | Used By |
| --- | --- | --- |
| `rustup` + `rustc` | Toolchain `1.100.1` with `rustfmt`, `clippy`, and target `wasm32-unknown-unknown` | `make build`, `make test`, `make clippy`, `make verify` |
| `wasm-bindgen` CLI | Exact CLI version `wasm-bindgen 0.2.130` on `PATH` (enforced by `build.sh`) | `make build`, `make verify` |
| Python 3 | Standard `python3` (`http.server`) | `make run` / `make serve` |
| Node.js + Playwright + Chrome | Node `>= 22`; `playwright` supplied via `NODE_PATH` (or `PLAYWRIGHT_MODULE`, because `package.json` keeps only D3 and GSAP runtime dependencies); Chrome via `CHROME_EXECUTABLE` or system path | `make verify` |

_Table 2. Pinned local toolchain and browser verification prerequisites. `build.sh` and `verify-browser.mjs` fail closed if versions drift or external network requests occur._

Once those tools are available on `PATH`, launch the local workbench from `experiments/group-chat-graph-model/`:

```bash
make run
```

_Listing 1. Command to compile separated WebAssembly packages and serve the interactive workbench on `http://127.0.0.1:8787/index.html`._

`make run` (alias `make serve`) populates `vendor/{d3.min.js,gsap.min.js}` if absent, compiles two separated release WebAssembly packages (`pkg/` for the shipping demo kernel without `fault_bridge`, and `pkg-verifier/` for the isolated offline verifier without `warp-wasm`, `GroupChatKernel`, or `GateABridge`), and serves `http://127.0.0.1:8787/index.html` (`PORT=8787` overrideable). Table 3 lists every `Makefile` target.

> [!WARNING]
> **Destructive artifact targets (`make verify` and `make clean`):**
> - `make verify` deletes and regenerates `traces/verify-run-manifest.json`, `traces/bundles/**`, `traces/trusted/*.cbor`, and `traces/verdicts/*.json` under a fresh `VERIFY_RUN_NONCE` before running browser and native checks.
> - `make clean` deletes `../../rust/chat-kernel/target/` plus all gitignored `pkg*/`, `traces/`, `screenshots/`, and `recordings/` outputs (including the `traces/bundles/` inputs used by the standalone CLI examples in Listing 2 and Listing 3; tracked `docs/assets/*.png` files are preserved). Do **not** run `make clean` until you have finished inspecting or archiving generated bundles.

| Target | Purpose |
| --- | --- |
| `make build` | Populate `vendor/` (when missing) and compile separated `pkg/` (`demo-kernel`) and `pkg-verifier/` (`verifier-wasm`) WebAssembly packages. Pass `CARGO_FLAGS="--offline --locked"` for offline builds. |
| `make run` / `make serve` | Build (if needed) and serve the static workbench on `http://127.0.0.1:8787/index.html`. |
| `make test` | Run native Rust tests across `demo-kernel`, `verifier-wasm`, and `test-fault-harness` (`cargo test --locked --release`). |
| `make clippy` | Run `cargo fmt --all -- --check` and `cargo clippy --locked -- -D warnings` across all three Cargo feature profiles under workspace lints. |
| `make headless` | Run the native headless runner in human-readable mode (`--human`). |
| `make traces` | Export machine-readable JSONL traces (`99` schema-validated records) to `traces/headless.jsonl`. |
| `make verify` | Regenerate all three separated WASM targets (`pkg/`, `pkg-verifier/`, and `pkg-test-harness/`), run `verify-browser.mjs` with a fresh `VERIFY_RUN_NONCE`, and run all three release Rust test suites with `REQUIRE_BROWSER_FIXTURES=1`. |
| `make clean` | Remove `../../rust/chat-kernel/target/` and all generated `pkg*/`, `traces/`, `screenshots/`, and `recordings/` directories. |

_Table 3. `Makefile` workflow targets. Every target runs offline once Cargo dependencies and `vendor/` assets are cached._

## Cinematic Causal Debugging Controls

The workbench pairs deterministic simulation stepping with interruptible camera framing and stage-synchronized explanations, detailed in Table 4.

| Feature | Behavior & Controls |
| --- | --- |
| **Persistent Camera** | Defaults to **Follow Activity** (bounded readable zoom, overlay-safe usable viewport insets accounting for the top stage HUD and bottom callouts/toasts, hysteresis, collapsible/sliding transcript window, auto-following selected child branch tips). Any manual wheel/drag pan enters **Free Camera**; press `g` (or click **Resume Following**) to re-engage, or choose **Fit World** (`0.05x–2.6x` unclamped). |
| **Presentation Mode (`v` / `Space v`)** | Collapses the left transcript pane (surfacing a compact bottom-left latest-message toast), minimizes the top toolbar into a single transport strip, gives the graph stage `~98%` width during routine setup cuts, and automatically slides the inspector in at a **`~70% / 30%`** split on high-interest causal events. |
| **Context-Sensitive `Step →` (`l`)** | Advances recorded history on historical cuts; advances directly to the next scheduled transition (`Debounce`, `Start Gen`, `Resolve Bids`) at a live tip; explains pending external work (`Awaiting @agent reply` / `Awaiting N bids`) with a one-click **Deliver [Fixture]** button alongside `Step: Timeout`; and disables cleanly when the room is `Idle`. |
| **Slow Motion on Contention** | Four playback modes: **Cinematic** (`400 ms` routine, `800 ms` message append, `1,200 ms` round open, `2,500 ms` parallel bid commit & human interruption, `3,000 ms` bid resolution, stale refusal & branch divergence), **Normal** (`520 ms`), **Instant** (`0 ms`), and **Manual**. Playback speed is strictly independent of simulation `logical_time_ms`. |
| **Parallel Bidding & 3-Property Matrix** | Choreographs 7 stages (submissions -> `R/R` shared reads -> write targets -> N×N matrix -> independent winners -> transaction commit -> `TickReceipt`). Every pair reports three explicit properties (**Shared reads**, **Conflicting accesses**, **Independent**) plus intersecting resources and declared vs. observed accesses. Includes the **Negative Control · Competing Slot Bids** scenario. |
| **On-Graph Floor Arbitration** | Animates the last-2 recency window, traces authorship edges, ticks penalized scores down (`95 -> 75`), reveals the escalating threshold (`70 / 85 / 100`), retires the round/slots, and materializes the winning `FloorLease` at Stage `7/7` without premature spoilers (preserved across transcript window toggles). |
| **Cancellation Centerpiece** | Choreographs epoch advancement (`5 -> 6`), lease/invocation revocation (preserving historical evidence), late completion arrival, expected-vs-actual epoch gate rejection, and holds on **"The history advanced. The room didn't change."** |
| **Progressive Stage Explanation & Pin** | Progressively unfolds both the explanation banner and the inspector cards in lockstep with each choreography stage while respecting manual entity pins (`Auto-Follow / Pinned`), including during active Scene 04 focused rehearsal. |
| **Scene 04 Rehearsal & Live Export** | Runs the Gate A control (`application_witnessed`) and Gate A.1 ticketed host (`ticketed_receipt`) in lockstep, blocks lying-bridge injections fail-closed at the receiving boundary, and exports `gate-a-session-1.bundle.cbor` once `FocusLeaseV1` commits. |

_Table 4. Interactive debugging and Scene 04 rehearsal controls. Playback speed, camera motion, and pointer scrubs never alter Echo `state_root` hashes._

## Rust Observation Projection Contracts & `KernelPort` Surface

All semantic projections are constructed in Rust (`KernelPort::observe`) with explicit machine-verified contracts rather than ad-hoc JavaScript traversals, summarized in Table 5.

| Projection | Preserved Domain & Verified Invariant |
| --- | --- |
| **Room (`room_state.contract`)** | Committed WARP room state at `cut_id` (cyclic `next`/`prev` transcript index legal) with external candidate submissions rendered strictly as an overlay. |
| **Evidence (`causal_evidence.contract`)** | Strictly acyclic topological DAG materializing **100% of in-scope ledger records** up to `cut_index` (observations, requests, open/resolved rounds & bids, awards, leases, invocations, messages, and refused/displaced attempts — including expired, interrupted, and retired-on-fork work without survivorship bias). Verifies `dag_counts == ledger_counts` and `unaccounted_entities.is_empty()`. |
| **Worldline History (`worldline_history.contract`)** | Strictly acyclic tree projected onto fork-tree DFS horizontal Git-style swimlanes with collapsible degree-2 linear stretches (`History: Compact` / `History: All Cuts`) so nested branches appear directly beneath their parent cut. |
| **Branch Comparison (`QUERY_CHAT_COMPARE`)** | Separates child branch activation onto its own `Activation` row and compares post-ancestor conversational event sequences independently, preserving each branch's exact original `cut_id` coordinates (`first_changed_input_point`, `first_changed_decision_point`). |
| **Footprints (`footprints.contract`)** | Pairwise independence derived directly from declared and `RuleExecutor::observed` resource sets (`Shared reads`, `Conflicting accesses`, `Independent`). |

_Table 5. Semantic observation projection contracts. `ObservationAt::Tick` resolves committed Echo worldline ticks directly across zero-mutation refusal cuts while preserving the latest committed `commit_hash`._

`GroupChatKernel` implements `dispatch_intent`, `observe` (`Head`, `Snapshot`, and `QueryBytes`), `registry_info`, and `scheduler_status`, registering nine `cmd/chat/*` rules with `RuleExecutor::observed` and `footprint_enforce_release`. Table 6 lists optional `KernelPort` methods left on their default `UNSUPPORTED_CAPABILITY` responses.

| Capability | Status in Prototype |
| --- | --- |
| `dispatch_optic_intent` / `observe_optic` | Unsupported (`UNSUPPORTED_CAPABILITY`); commands and projections use `dispatch_intent` (EINT v1) and `observe` (`Head` / `QueryBytes`). |
| `observe_neighborhood_core` / `observe_neighborhood_site` | Unsupported (`UNSUPPORTED_CAPABILITY`); multi-site federation is outside single-room scope. |
| `compare_settlement` / `plan_settlement` / `settle_strand` | Unsupported (`UNSUPPORTED_CAPABILITY`); worldlines are compared read-only via `QUERY_CHAT_COMPARE`. |
| `execute_control` (`dispatch_control_intent_trusted`) | Unsupported (`UNSUPPORTED_CAPABILITY`); synchronous deterministic stepping occurs inside `GroupChatKernel::dispatch_intent`. |

_Table 6. Optional `KernelPort` methods left unimplemented. Invoking any unimplemented method returns a deterministic `UNSUPPORTED_CAPABILITY` error envelope._

## Gate A.1 Portable WAL Evidence Bundle & Four-Property Recovery

Completed two-worldline sessions (`W_chat` + `W_director` inside one private `warp_core::TrustedRuntimeHost` with `enable_in_memory_runtime_wal()`) export a canonical CBOR evidence bundle (`desk.exp.presentation_bundle/v1` in `../../rust/chat-kernel/src/portable_bundle.rs`). Decoding a bundle in a fresh native process or an isolated WebAssembly instance (`pkg-verifier/`) with zero shared memory evaluates four distinct portability properties separately, as detailed in Table 7.

| Property | What `decode_and_recover_read_only` Verifies | Pinned `warp-core` `845b531` Boundary |
| --- | --- | --- |
| **1. WAL Structural Validity** | Strict LSN monotonicity, exact `SchedulerTick` frame layout (`RuntimeStateDeltaRecorded` terminal frame with zero trailing records), original `header_checksum`, `payload_digest`, and `frame_checksum` integrity, `WalTransactionCommit::expected_digest()` hash-chain continuity, and `RecoveryTailPosture::Clean` via `causal_wal::recover_from_frames_and_commits`. | Public (`causal_wal::recover_from_frames_and_commits`). |
| **2. Acknowledgment Evidence** | Separates five distinct postures (`submission_coverage`, `receipt_coverage`, `producer_testimony_status`, `independent_commit_ack_status`, and `durable_storage_posture`): verifies producer submission/receipt handle coverage against WAL records without copying `wal.commits()` into `acknowledged_commit_digests` (`independent_commit_ack_status = "unknown_in_public_api"`), and rejects phantom superset digests, unacknowledged WAL submissions, or any `strict_filesystem_sync_claimed = true` claim on `Buffered` in-memory WAL commits. | Producer handle/outcome consistency check (not an independent storage ACK attestation; `TrustedRuntimeWal::last_synced_commit_digest` at `trusted_runtime_host.rs:3539` is crate-private). |
| **3. Semantic Evidence Recovery** | Reconstructs witnessed `IngressEnvelope`s, `ProvenanceEntry`s, and `ReceiptCorrelationPersistenceRecord`s directly from exported WAL frames with **zero** rewrite-rule re-execution, authenticates manifest `tip_commit_hash` values against restored provenance, follows `causal_receipt_history` pagination cursors, validates `DirectorRequestBindingV1` and `RoundSelectorV1` ordinals (ignoring zero-mutation `OP_RESOLVE_BIDS` decoys), re-evaluates `derive_floor_award`, and requires full canonical `FloorAwardV1` CBOR parity. | Public (`restore_witnessed_submission_persistence`, `ProvenanceStore::append_local_commit`, `restore_causal_runtime_history`, `TrustedRuntimeApp::causal_receipt_history`). |
| **4. Resumable Writer Recovery** | Reports `out_of_scope_read_only_verifier` alongside `restored_host.runtime().admission_coverage_unestablished()` (`2` worldlines). Submitting new writer mutations on a cross-instance restored host fails closed with `RuntimeError::AdmissionCoverageUnestablished`. | `WorldlineRuntime::attest_complete_witnessed_submissions` (`coordinator.rs:3886`) is `pub(crate)`; `TrustedRuntimeWalConfig` has no public `from_in_memory_store` constructor. |

_Table 7. Four-property cross-instance WAL portability contract and pinned `warp-core` `845b531` visibility seams. Structural recovery, acknowledgment testimony, semantic re-derivation, and writer resumption are reported independently without overclaiming `fsync` durability._

## Standalone `echo-presentation-verify` CLI & Clean Browser Verifier

The pure verification engine (`../../rust/chat-kernel/src/verifier.rs`) has zero dependency edges to `bridge.rs`, `GroupChatKernel`, or browser UI state, and compiles into both the native `echo-presentation-verify` CLI (`../../rust/chat-kernel/src/bin/echo-presentation-verify.rs`, with Draft 2020-12 JSON Schemas under `../../rust/chat-kernel/schemas/` served via `--schema` and `--help`) and the isolated `pkg-verifier/` WebAssembly package (`verify_presentation_bundle_cbor(policy_bytes, bundle_bytes)`, verified in a blank Playwright browser route `clean-wasm-verifier.html` inside `verify-browser.mjs` with zero `index.html` or `init_chat` globals).

External verification policies (`desk.exp.verification_policy/v1`) are minted out of band from pinned `chat_contract_package` and `director_contract_package` digests, canonical genesis constructors, explicit `RoundSelectorV1` rules, and either regenerated reference fixtures (`AnchorOriginKind::RegeneratedReferenceFixture`, reporting `verified_claim_scope: "dual_world_regenerated_fixture_conformance"` and `authenticated_historical_performance: false`) or externally supplied historical commitments via `--external-chat-anchor <tick>:<root_hex>:<commit_hex>` and `--external-director-anchor <tick>:<root_hex>:<commit_hex>` (`AnchorOriginKind::ExternalHistoricalCommitment`, setting `authenticated_historical_performance: true` only when both worldlines carry external commitments).

After running `NODE_PATH=/path/to/node_modules make verify` once to populate `traces/bundles/`, mint an operator policy and verify the default honest bundle:

```bash
cargo run --locked --release --manifest-path ../../rust/chat-kernel/Cargo.toml --bin echo-presentation-verify -- \
  mint-policy --session-id a1-7-browser-dual-order --out traces/trusted/operator-policy.cbor
cargo run --locked --release --manifest-path ../../rust/chat-kernel/Cargo.toml --bin echo-presentation-verify -- \
  verify --policy traces/trusted/operator-policy.cbor --bundle traces/bundles/honest --json
```

_Listing 2. Commands to mint an out-of-band regenerated-fixture policy and verify `traces/bundles/honest/bundle.cbor`._

```json
{"_schema":{"id":"desk.exp.presentation_verify.report","version":"1.0.0"},"kind":"verification_report","verdict":"VERIFIED","report":{"verdict":"VERIFIED","replay_self_consistent":true,"causal_protocol_verified":true,"fixture_conformance_verified":true,"authenticated_historical_performance":false,"verified_claim_scope":"dual_world_regenerated_fixture_conformance"}}
```

_Listing 3. Abbreviated JSONL verification output from Listing 2 (`exit 0`), distinguishing regenerated fixture conformance from externally anchored historical performance._

To verify interactive browser rehearsal bundles downloaded via **Export Active Session (`.cbor`)** (`gate-a-session-1.bundle.cbor`) or the `DueTimeFirst` arrival-order bundle (`traces/bundles/honest-time-first/bundle.cbor`), pass the matching `--session-id`, `--director-clock-ms`, or `--arrival-order` flags when minting the policy:

```bash
# Direct 2-click UI rehearsal export (Deliver Causal Award -> 23,600 ms -> Export Active Session):
cargo run --locked --release --manifest-path ../../rust/chat-kernel/Cargo.toml --bin echo-presentation-verify -- \
  mint-policy --session-id gate-a-session-1 --out traces/trusted/rehearsal-2click-policy.cbor

# Stepped 4-click UI rehearsal export (Deliver Causal Award -> 20,000 ms -> 22,000 ms -> 23,600 ms):
cargo run --locked --release --manifest-path ../../rust/chat-kernel/Cargo.toml --bin echo-presentation-verify -- \
  mint-policy --session-id gate-a-session-1 --director-clock-ms 20000,22000,23600 --out traces/trusted/rehearsal-4click-policy.cbor

# Time-first arrival order bundle (advanceTime(23,600) -> observeAward):
cargo run --locked --release --manifest-path ../../rust/chat-kernel/Cargo.toml --bin echo-presentation-verify -- \
  mint-policy --session-id a1-7-browser-dual-order --arrival-order time-first --out traces/trusted/operator-time-first-policy.cbor
```

_Listing 4. Out-of-band `mint-policy` invocations for interactive 2-click and 4-click browser rehearsal exports and `time-first` arrival-order bundles._

Table 8 summarizes the nine non-suppressing checks executed by `echo-presentation-verify` and all exported `make verify` bundles.

| Check / Bundle | Invariant or Scenario | Verdict & Non-Suppressing Behavior |
| --- | --- | --- |
| **1. `policy_and_manifest_compatibility`** | Strips `optional_bridge_diagnostics`, checks schema/Echo revision compatibility, and compares package digests, `WorldlineId`/`WarpId` derivations, genesis roots, `FloorPolicy`, cue window, and `RoundSelectorV1` against `TrustedVerificationPolicyV1`. | `UNSUPPORTED` or `REJECTED` (marks Checks `2..=9` `NOT_RUN`). |
| **2. `wal_structural_recovery`** | Pure structural WAL + manifest-tip check: verifies LSN monotonicity, frame/commit checksums, terminal `RuntimeStateDeltaRecorded` layout, `RecoveryTailPosture::Clean`, manifest-vs-WAL tips, and `0` rule calls (`observed_rule_invocation_total_wasm() == 0`). Never runs semantic parent or award checks (`F-1`). | `INCOMPLETE` on 32-byte digest-truncated deltas (`traces/bundles/truncated/bundle.cbor`); `REJECTED` on corrupt frames/tips (marks Checks `3..=9` `NOT_RUN`). |
| **3. `acknowledgment_evidence`** | Non-suppressing evaluation of the five separated acknowledgment postures. Never blocks Checks `4..=9`. | `INCOMPLETE` when testimony is absent; `REJECTED` on phantom/unacked handles or `fsync` claims. |
| **4. `chat_reexecution`** | Re-executes all `W_chat` ticks from trusted genesis on a standalone `Engine` (rejecting vacuous `0`-tick histories) and emits `WorldReplayTraceV1`. | `REJECTED` on vacuous history or patch/receipt/root/commit divergence. |
| **5. `director_reexecution`** | Always runs whenever Check 2 passes (never skipped on Check 6/7 semantic mismatch). Re-executes `W_director` with zero `W_chat` store access and sets `replay_self_consistent = (Check 4 == PASS && Check 5 == PASS)`. | `PASS` on `traces/bundles/lying-permissive/bundle.cbor` (`P01`); `REJECTED` under `P02` comparator root divergence. |
| **6. `exact_parent_resolution`** | Scans all cursor pages of `W_director` `causal_receipt_history`, selects the unique state-mutating `observeAward` for `policy.expected_cue_id` (skipping unapplied decoys across and within ticks), validates `DirectorRequestBindingV1`, and resolves the `176`-byte `CausalTickReceiptRef` in `W_chat`. | `REJECTED` on missing/invented/wrong-worldline parent, `ApplicationWitnessed` posture, or duplicate same-cue observations. |
| **7. `award_semantics`** | Re-evaluates `derive_floor_award` and `RoundSelectorV1` ordinal (`3`) on the cited `W_chat` transition and compares canonical CBOR bytes and `FocusLeaseV1` binding without mutating `replay_self_consistent`. | `REJECTED` on `traces/bundles/lying-permissive/bundle.cbor` (`expected: "codex"`, `observed: "agy"`, `exit 1`) and `P03` canonical lease tampering. |
| **8. `focus_dependency`** | Verifies `RuleExecutor::observed` read/write footprints, direct same-step EINT input binding when `obs_write_tick == focus_commit_tick` (`INV-15`), and counterfactual `observeAward`-omission replay (`FocusSlot == None`). | `REJECTED` on decorative/timer-only focus or broken EINT input binding; `NOT_RUN` if no `FocusLeaseV1` committed. |
| **9. `historical_anchors`** | Compares WAL-recovered and Check-4/Check-5-re-executed `(frontier_tick, state_root, commit_hash)` tips across both `W_chat` and `W_director` against out-of-band policy anchors (`traces/bundles/honest/`, `honest-time-first/`, and `agy-control/` against `agy-control-policy.cbor`). | `VERIFIED` (`exit 0`) when Checks `1..=9` all pass; `INCOMPLETE` when an anchor is omitted; `REJECTED` on tip divergence. |

_Table 8. Nine ordered non-suppressing checks in `echo-presentation-verify` and their corresponding exported bundle verdicts. Native CLI and isolated `pkg-verifier/` WebAssembly produce identical `VerificationReportV1` JSON structures._

## Colophon

- **Date:** 2026-12-20
- **Authors:** James Ross (`@flyingrobots`) and Antigravity (`Gemini`, Google DeepMind)
- **Editorial status:** Agent-written engineering reference documentation for Milestone 1 (`Make the camera explain itself`, `flyingrobots/desk#135`); **pending human editorial review**.
- **Executed verification checks:** `cargo fmt --all -- --check`, `make clippy` (`demo-kernel`, `verifier-wasm`, `test-fault-harness`), `make verify` (3 separated `wasm-bindgen 0.2.130` builds, offline Playwright Chromium verification, and 3 release `REQUIRE_BROWSER_FIXTURES=1` Cargo test profiles), `10x` release `test-fault-harness` loop, and `wide-md --check README.md`.
