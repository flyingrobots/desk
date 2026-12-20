# Who gets to speak? · Cinematic Causal Debugging in Echo

Interactive causal debugger demonstrating multi-agent group-chat floor arbitration, speculative cancellation, `RFC 0007` observation receipts, `RFC 0010` invocation identity, pairwise footprint contention, and counterfactual worldline forking on real Echo `warp-core` compiled to `wasm32-unknown-unknown`.

Rust owns the simulation (`warp-core` + `warp-wasm` pinned to `flyingrobots/echo` [`845b531`](https://github.com/flyingrobots/echo/tree/845b53191fa487233b6e99f51af0c02551cdb06b)). D3.js and GSAP render evidence-projected motion with persistent seat-anchored spatial layout. The browser hosts the WebAssembly kernel directly with zero JavaScript fallback simulator (`engine.js` does not exist).

## Build & Run (`Makefile`)

From `experiments/group-chat-graph-model/`:

```bash
make run
```

`make run` (alias `make serve`) populates `vendor/{d3.min.js,gsap.min.js}` if absent, compiles `pkg/group_chat_kernel_bg.wasm` + `pkg/group_chat_kernel.js`, and serves `http://127.0.0.1:8787/index.html` (`PORT=8787` overrideable).

| Target | Purpose |
| --- | --- |
| `make build` | Populate `vendor/` (when missing) and compile `wasm32-unknown-unknown` + `wasm-bindgen` into `pkg/`. Pass `CARGO_FLAGS="--offline --locked"` for offline builds. |
| `make run` / `make serve` | Build (if needed) and serve the static workbench on `http://127.0.0.1:8787/index.html`. |
| `make test` | Run all native Rust kernel acceptance tests (`cargo test --locked --release`). |
| `make clippy` | Run `cargo clippy --all-targets -- -D warnings`. |
| `make headless` | Run the native headless runner in human-readable mode (`--human`). |
| `make traces` | Export machine-readable JSONL traces to `traces/headless.jsonl`. |
| `make verify` | Run `make build`, `make test`, `make traces`, and the offline Playwright browser verifier (`verify-browser.mjs`, requires `playwright` resolvable via `NODE_PATH` or `PLAYWRIGHT_MODULE`). |
| `make clean` | Clean Cargo build outputs and generated `pkg/`, `traces/`, and `screenshots/` artifacts. |

_Table 1. `Makefile` targets._

## Cinematic Causal Debugging Controls

| Feature | Behavior & Controls |
| --- | --- |
| **Persistent Camera** | Defaults to **Follow Activity** (bounded readable zoom, overlay-safe usable viewport insets accounting for the top stage HUD and bottom callouts/toasts, hysteresis, collapsible/sliding transcript window, auto-following selected child branch tips). Any manual wheel/drag pan enters **Free Camera**; press `g` (or click **Resume Following**) to re-engage, or choose **Fit World** (`0.05x–2.6x` unclamped). |
| **Presentation Mode (`v` / `Space v`)** | Collapses the left transcript pane (surfacing a compact bottom-left latest-message toast), minimizes the top toolbar into a single transport strip, gives the graph stage `~98%` width during routine setup cuts, and automatically slides the inspector in at a **`~70% / 30%`** split on high-interest causal events (contention, arbitration, generation, interruption, refusal, divergence). |
| **Context-Sensitive `Step →` (`l`)** | Advances recorded history on historical cuts; advances directly to the next scheduled transition (`Debounce`, `Start Gen`, `Resolve Bids`) at a live tip; explains pending external work (`Awaiting @agent reply` / `Awaiting N bids`) with a one-click **Deliver [Fixture]** button alongside `Step: Timeout`; and disables cleanly when the room is `Idle`. |
| **Slow Motion on Contention** | Four playback modes: **Cinematic** (`400 ms` routine, `800 ms` message append, `1,200 ms` round open, `2,500 ms` parallel bid commit & human interruption, `3,000 ms` bid resolution, stale refusal & branch divergence), **Normal** (`520 ms`), **Instant** (`0 ms`), and **Manual**. Playback speed is strictly independent of simulation `logical_time_ms`. |
| **Parallel Bidding & 3-Property Matrix** | Choreographs 7 stages (submissions -> `R/R` shared reads -> write targets -> N×N matrix -> independent winners -> transaction commit -> `TickReceipt`). Every pair reports three explicit properties (**Shared reads**, **Conflicting accesses**, **Independent**) plus intersecting resources and declared vs. observed accesses. Includes the **Negative Control · Competing Slot Bids** scenario. |
| **On-Graph Floor Arbitration** | Animates the last-2 recency window, traces authorship edges, ticks penalized scores down (`95 -> 75`), reveals the escalating threshold (`70 / 85 / 100`), retires the round/slots, and materializes the winning `FloorLease` at Stage `7/7` without premature spoilers. |
| **Cancellation Centerpiece** | Choreographs epoch advancement (`5 -> 6`), lease/invocation revocation (preserving historical evidence), late completion arrival, expected-vs-actual epoch gate rejection, and holds on **"The history advanced. The room didn't change."** |
| **Progressive Stage Explanation & Pin** | Progressively unfolds both the explanation banner and the inspector cards in lockstep with each choreography stage (never spoiling the winner or receipt at Stage `1/7`, while keeping full committed Echo evidence 1-click accessible via an inline disclosure). Automatically follows the active stage unless manually pinned (`Auto-Follow / Pinned`). |

_Table 2. Interactive debugging controls._

## Rust Observation Projection Contracts

All semantic projections are constructed in Rust (`KernelPort::observe`) with explicit machine-verified contracts rather than ad-hoc JavaScript traversals:

| Projection | Preserved Domain & Verified Invariant |
| --- | --- |
| **Room (`room_state.contract`)** | Committed WARP room state at `cut_id` (cyclic `next`/`prev` transcript index legal) with external candidate submissions rendered strictly as an overlay. |
| **Evidence (`causal_evidence.contract`)** | Strictly acyclic topological DAG materializing **100% of in-scope ledger records** up to `cut_index` (observations, requests, open/resolved rounds & bids, awards, leases, invocations, messages, and refused/displaced attempts — including expired, interrupted, and retired-on-fork work without survivorship bias). Verifies `dag_counts == ledger_counts` and `unaccounted_entities.is_empty()`. |
| **Worldline History (`worldline_history.contract`)** | Strictly acyclic tree projected onto fork-tree DFS horizontal Git-style swimlanes with collapsible degree-2 linear stretches (`History: Compact` / `History: All Cuts`) so nested branches appear directly beneath their parent cut. |
| **Branch Comparison (`QUERY_CHAT_COMPARE`)** | Separates child branch activation onto its own `Activation` row and compares post-ancestor conversational event sequences independently, preserving each branch's exact original `cut_id` coordinates (`first_changed_input_point`, `first_changed_decision_point`). |
| **Footprints (`footprints.contract`)** | Pairwise independence derived directly from declared and `RuleExecutor::observed` resource sets (`Shared reads`, `Conflicting accesses`, `Independent`). |

_Table 3. Semantic observation projection contracts._

## Architecture & Intentionally Unsupported `KernelPort` Methods

`GroupChatKernel` implements `dispatch_intent`, `observe` (`Head`, `Snapshot`, and `QueryBytes`), `registry_info`, and `scheduler_status`, registering nine `cmd/chat/*` rules with `RuleExecutor::observed` and `footprint_enforce_release`. Optional `KernelPort` methods left on their default `UNSUPPORTED_CAPABILITY` implementations:

| Capability | Status in Prototype |
| --- | --- |
| `dispatch_optic_intent` / `observe_optic` | Unsupported (`UNSUPPORTED_CAPABILITY`); commands and projections use `dispatch_intent` (EINT v1) and `observe` (`Head` / `QueryBytes`). |
| `observe_neighborhood_core` / `observe_neighborhood_site` | Unsupported (`UNSUPPORTED_CAPABILITY`); multi-site federation is outside single-room scope. |
| `compare_settlement` / `plan_settlement` / `settle_strand` | Unsupported (`UNSUPPORTED_CAPABILITY`); worldlines are compared read-only via `QUERY_CHAT_COMPARE`. |
| `execute_control` (`dispatch_control_intent_trusted`) | Unsupported (`UNSUPPORTED_CAPABILITY`); synchronous deterministic stepping occurs inside `GroupChatKernel::dispatch_intent`. |

_Table 4. Optional `KernelPort` methods left unimplemented._

## Gate A.1 Portable WAL Evidence Bundle & Four-Property Recovery

Completed two-worldline sessions (`W_chat` + `W_director` inside one private `warp_core::TrustedRuntimeHost` with `enable_in_memory_runtime_wal()`) export a canonical CBOR evidence bundle (`desk.exp.presentation_bundle/v1` in `rust-kernel/src/portable_bundle.rs`). Decoding a bundle in a fresh native process or an isolated WebAssembly instance with zero shared memory evaluates four distinct portability properties separately instead of conflating tail cleanliness with durability or writer resumption.

| Property | What `decode_and_recover_read_only` Verifies | Pinned `warp-core` `845b531` Boundary |
| --- | --- | --- |
| **1. WAL Structural Validity** | Strict LSN monotonicity, original `header_checksum`, `payload_digest`, and `frame_checksum` integrity (`WalFrame { header, payload, trailer }`), `WalTransactionCommit::expected_digest()` hash-chain continuity, and `RecoveryTailPosture::Clean` via `causal_wal::recover_from_frames_and_commits`. | Public (`causal_wal::recover_from_frames_and_commits`). |
| **2. Acknowledgment Coverage** | Cross-checks every recovered `WalTransactionCommit`, accepted `submission_id`, and decided `CausalTickReceiptRef` against the host-witnessed ACK boundary (`submit_intent_with_runtime_wal_ack` and completed `tick_once` passes) and reports observed `WalDurabilityMode` (`Buffered` for `InMemoryWalStore`, `strict_filesystem_sync_claimed = false`). Fails closed on any unacknowledged commit marker even when `RecoveryTailPosture::Clean` holds. | `TrustedRuntimeWal::commits()` includes unsynced/deferred markers; `TrustedRuntimeWal::last_synced_commit_digest` (`trusted_runtime_host.rs:3539`) is crate-private. |
| **3. Semantic Evidence Recovery** | Reconstructs witnessed `IngressEnvelope`s (`SubmissionEnvelopeRetained`), `ProvenanceEntry`s (`RuntimeStateDeltaRecorded`), and `ReceiptCorrelationPersistenceRecord`s (`TickReceiptRecorded` + `ReceiptCorrelationRecorded`) directly from the exported WAL frames with **zero** rewrite-rule re-execution, restores a fresh `TrustedRuntimeHost` from genesis bases, verifies `CausalReceiptHistoryCompleteness::Established` across both worldlines, resolves `W_director`'s `CausalTickReceiptRef` parent into `W_chat`, and re-evaluates `derive_floor_award`. | Public (`restore_witnessed_submission_persistence`, `ProvenanceStore::append_local_commit`, `restore_causal_runtime_history`, `TrustedRuntimeApp::causal_receipt_history`). |
| **4. Resumable Writer Recovery** | Reports `out_of_scope_read_only_verifier` alongside `restored_host.runtime().admission_coverage_unestablished()` (`2` worldlines). Submitting new writer mutations on a cross-instance restored host fails closed with `RuntimeError::AdmissionCoverageUnestablished` (`tests/portable_bundle_tests.rs`). | `WorldlineRuntime::attest_complete_witnessed_submissions` (`coordinator.rs:3886`) is `pub(crate)`; `TrustedRuntimeWalConfig` has no public `from_in_memory_store` constructor. |

_Table 5. Four-property cross-instance WAL portability contract and pinned `warp-core` `845b531` visibility seams._

Separating these four properties ensures that read-only offline verification recovers original witnessed envelopes, provenance patches, and cross-worldline `CausalTickReceiptRef` parents directly from exported WAL records without overclaiming `fsync` durability or writer-resumption authority.

## Standalone `echo-presentation-verify` CLI & Clean Browser Verifier

The pure verification engine (`rust-kernel/src/verifier.rs`) has zero dependency edges to `bridge.rs`, `GroupChatKernel`, or any browser UI state, and compiles into both the native `echo-presentation-verify` CLI (`rust-kernel/src/bin/echo-presentation-verify.rs`) and the isolated WebAssembly entry point `verify_presentation_bundle_cbor(policy_bytes, bundle_bytes)`. External verification policies (`desk.exp.verification_policy/v1`) are minted out of band from pinned `chat_contract_package` and `director_contract_package` digests, canonical genesis constructors, explicit `RoundSelectorV1` rules, and an independent chat-only reference host (`TrustedGateA1Host::boot_chat_only_control()`), never from an untrusted bundle manifest or bridge output.

```bash
cargo run --locked --release --manifest-path rust-kernel/Cargo.toml --bin echo-presentation-verify -- \
  mint-policy --session-id a1-7-verify --out traces/trusted/run-policy.cbor
cargo run --locked --release --manifest-path rust-kernel/Cargo.toml --bin echo-presentation-verify -- \
  verify --policy traces/trusted/run-policy.cbor --bundle traces/bundles/honest --json
```

_Listing 1.Runnable out-of-band policy minting and offline bundle verification commands._

| Check | Invariant Verified | Failure Verdict |
| --- | --- | --- |
| **1. `policy_and_manifest_compatibility`** | Strips `optional_bridge_diagnostics`, checks schema/Echo revision compatibility, and compares contract package digests, genesis roots, cue window, and `RoundSelectorV1` against `TrustedVerificationPolicyV1`. | `UNSUPPORTED` on unknown schema/revision; `REJECTED` on field mismatch. |
| **2. `original_wal_recovery_and_ack_coverage`** | Evaluates WAL structural validity, host ACK coverage, and original-WAL semantic restoration (`decode_and_recover_read_only`). | `INCOMPLETE` on truncated/missing retained envelopes or state deltas; `REJECTED` on checksum/LSN/ACK corruption. |
| **3. `independent_chat_cold_reexecution`** | Re-executes every `W_chat` tick's witnessed `IngressEnvelope`s on a fresh standalone `Engine` from trusted genesis, verifying patch and `state_root` parity separately from WAL patch replay. | `REJECTED` on patch or `state_root` divergence. |
| **4. `cross_worldline_parent_and_award_law`** | Verifies `W_director`'s `observeAward` entry carries `IngressCausalParent::TickReceipt`, resolves that `176`-byte `CausalTickReceiptRef` in `W_chat`'s `causal_receipt_history`, re-evaluates `derive_floor_award` and round selector ordinal (`3`), and checks canonical CBOR byte equality against the claimed award. | `REJECTED` on missing parent, wrong round/room, or lying payload (`expected: "codex"`, `observed: "agy"`). |
| **5. `independent_director_reexecution_and_dependency`** | Re-executes `W_director` disconnected from `W_chat`, inspects `RuleExecutor::observed` footprints across both prerequisite arrival orders (`evidence_before_due_time` and `due_time_before_evidence`), and runs a counterfactual omission replay proving `FocusSlot` remains `None` without `observeAward`. | `REJECTED` on replay divergence or missing read/write dependency. |
| **6. `historical_anchor_authenticity`** | Compares `W_chat`'s tip `(frontier_tick, state_root, commit_hash)` against the policy's out-of-band historical anchor. | `INCOMPLETE` when policy omits historical anchors; `REJECTED` on an altered second run. |

_Table 6. Six ordered offline verification checks in `echo-presentation-verify` (`exit 0` iff `VERIFIED`)._

Running the exact same canonical policy and stripped bundle bytes through `echo-presentation-verify` and an isolated browser WebAssembly page (without `init_chat()`) produces field-for-field identical `VerificationReportV1` JSON verdicts.

## Gate A.1 Lying-Bridge Matrix & Final Gate Ledger

Running `make verify` executes all thirteen Gate A.1 lying-bridge interventions (`rust-kernel/src/fault_bridge.rs`) across both the live fail-closed receiving guard and standalone `echo-presentation-verify`, writes the reference bundles and JSON verdicts under `traces/bundles/` and `traces/verdicts/`, records `recordings/gate-a1-lying-bridge.webm`, and emits the consolidated `R1–R5`, `Gate A`, and `A.1.0–A.1.8` ledger to `traces/gate-a1-ledger.json`.

| Bundle / Control | Scenario | `echo-presentation-verify` Verdict |
| --- | --- | --- |
| `traces/bundles/honest/bundle.cbor` | Honest Scene 04 (`observeAward -> advanceTime(23_600)`), bridge diagnostics stripped. | `VERIFIED` (`exit 0`) |
| `traces/bundles/honest-time-first/bundle.cbor` | Honest Scene 04 (`advanceTime(23_600) -> observeAward`), bridge diagnostics stripped. | `VERIFIED` (`exit 0`) |
| `traces/bundles/lying-permissive/bundle.cbor` | Isolated non-demo permissive harness admitting genuine Codex `CausalTickReceiptRef` parent + canonical `"agy"` payload (`replay_self_consistent = true`). | `REJECTED` at `award.winner_agent_id` (`expected: "codex"`, `observed: "agy"`, `exit 1`) |
| `traces/bundles/truncated/bundle.cbor` | Parent `WalRuntimeStateDeltaRecord` truncated to 32-byte digest-only record (structurally valid WAL & ACKs). | `INCOMPLETE` at `original_wal_recovery_and_ack_coverage` (`exit 1`, zero false claim of absence) |
| `traces/bundles/agy-control/bundle.cbor` | Separately anchored control where Local won Round 2 so Agy legally wins Round 3 (`95 - 0 = 95 >= 85`) under the identical `W_director` rules and cue selector. | `VERIFIED` against `agy-control-policy.cbor` (`exit 0`); `REJECTED` against `run-policy.cbor` at `historical_anchor_authenticity` (`exit 1`) |

_Table 7. Exported Gate A.1 verification bundles and offline verdicts._

These controls demonstrate why native `CausalTickReceiptRef` ancestry and domain re-derivation (`derive_floor_award`) are both required: ancestry pins which committed subject transition is cited, while domain re-derivation prevents a compromised courier from misrepresenting what that transition awarded.
