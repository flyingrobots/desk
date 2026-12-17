---
title: "RFC 0003: Echo Application Execution"
summary: "Prove one Desk draft edit from observed basis through Echo commitment to a Wesley UI projection."
type: decision
status: draft
visibility: private
authors: [James Ross]
created: 2026-12-16
---

# RFC 0003 · Echo Application Execution

**Proposed for review · Depends on RFC 0002, Event Bus**

When a user replaces the draft, what makes the new text authoritative? Today Desk assigns a Rust string, increments a revision and queues an event. This proposal gives Echo responsibility for committing the edit. Desk publishes the text it reads back from that commit. A missed notification can leave a view behind. It cannot undo the edit.

**Decision requested.** Approve a bounded, opt-in experiment with one workspace, one draft, one trusted host and one writer. Keep the current build as the default until the experiment passes review. A running session uses exactly one execution path. Never switch to the old mutable draft after an Echo failure.

## Contents

- [What Desk keeps](#what-desk-keeps)
- [Reuse before building](#reuse-before-building)
- [One edit, end to end](#one-edit-end-to-end)
- [Historical inspection and effects](#historical-inspection-and-effects)
- [Verification and rollout](#verification-and-rollout)
- [Appendices](#appendices)

```mermaid
mindmap
  root((Echo draft pilot))
    Trusted host and basis
    Admission and execution
    Commit and readback
    Observation and verification
```

_Figure 1. The main parts of this proposal, shown in the order a reader encounters them._

## What Desk keeps

Desk’s Rust core[^source-1] accepts `ReplaceDraft(String)`. A new subscriber sees an empty draft at revision zero. Replacing text with itself succeeds silently. The existing UI[^source-2] binds the draft through Wesley UI’s scene and Bijou’s text-entry block. Preserve those observable behaviors, including closing and reopening the editor without losing the draft.

The terminal owns focus, cursor, layout and tentative input. Desk owns the meaning of replacement, its limits and its projection. Echo owns admission, scheduling, execution and commit evidence. RFC 0002 transports commands and observations. Its delivery order cannot establish that an edit committed.

## Reuse before building

The following findings describe the pinned sources. The integration rules below are proposals.

| Existing contract | Desk decision |
| --- | --- |
| Echo’s trusted text host and tests[^source-3] expose `EditSession::open`, `read` and `propose` around one text atom. | Use this as the executable reference for replacement. Try the Rust session behind a private adapter before writing any new host code. |
| The feature gate[^source-4] enables `trusted-edit-host` and trusted runtime support. The module identifies itself as a demo. | Isolate it in the experiment. Verify the actual Wasm exports and dependency build. Production use requires a supported host boundary. |
| The host uses `AnchoredNodeAttachmentCompareAndSet`, an executable Action, an in-memory runtime WAL and a host-owned scheduler step. | Reuse the fixed operation for this experiment. Do not add a Desk operation to Echo or claim an authored Ambyte implementation. |
| Echo’s compiled CAS tests[^source-5] show that an acknowledged submission can still have the original value and no receipt correlation. | Treat submission and commitment separately. Those native recovery tests establish no persistence guarantee for Desk’s Wasm session. |
| Application Contract Hosting[^source-6] separates executable authoring from observation. Generated raw QueryView reads can run with an installed observer. The documented generated `QueryBytes` optic returns `UnsupportedProjectionLaw`. | Use the text session’s read for the pilot. A future authored operation needs verified executable material and a separately supported read path. |
| The ABI[^source-7] defines `ObservationCoordinate`, `ObservationArtifact`, `ReadingEnvelope` and `DispatchResponse`. | Preserve those types when using those interfaces. A demo `View` has a narrower contract. Never manufacture an artifact, witness or submission ID to fill the difference. |

_Table 1. Pinned Echo contracts and decisions for reusing them in the pilot._

The demo caps a text at **256 KiB** and retains up to **64 full versions** for basis lookup. Its committed history vector grows separately. A bounded version cache does not bound session memory. The pilot ends after 256 edit proposals, including failed attempts, and reports resource use. This proposed experiment limit says nothing about production history retention or strand count.

## One edit, end to end

Follow the proposed replacement from the user’s observed basis to committed readback and publication.

```mermaid
sequenceDiagram
    participant UI as Wesley UI and Bijou
    participant Desk as Desk command port
    participant Host as Trusted Rust host
    participant Echo as Echo Engine
    participant Obs as Desk observation
    UI->>Desk: Replace text against displayed basis
    Desk->>Host: Admit one replacement
    Host->>Echo: Submit fixed CAS Action
    Echo-->>Host: Submission acknowledgement
    Host->>Echo: Drive scheduler within host
    alt Committed
        Echo-->>Host: Correlated receipt
        Host->>Obs: Receipt and complete read at resulting basis
        Obs-->>UI: One revisioned draft replacement
    else Refused or unresolved
        Host-->>Desk: Preserve disposition
        Desk-->>UI: Preserve tentative input and report status
    end
```

_Figure 2. A replacement advances the published draft after Echo commits and the host reads the result._

### 1. Open and observe

Open the empty atom once. Read from byte zero through the host limit. Require a complete view, a matching byte count and a valid basis. Publish the initial reading as revision zero without inventing a genesis edit receipt. If initialization fails, report the draft as unavailable.

Scope the host’s `Basis { digest, worldline_tick }` to the live session. Carry it opaquely through the Wasm binding alongside the display revision. Preserve 64-bit values losslessly. Reject handles from a closed or replaced session even if its initial text and tick match.

### 2. Admit the user’s intent

The existing `draft.replace` binding supplies the replacement text and the basis the user edited. The bridge must preserve that basis across queueing. Looking up the latest basis at dispatch would silently turn an obsolete edit into an overwrite.

Allow one outstanding replacement. While it is pending, keep new typing in a local input buffer. On success, advance the basis only for edits descended from that accepted input. On conflict, keep the user’s text for explicit reconciliation. A busy or closed port refuses before submission. No automatic retry follows an uncertain outcome.

Desk records the input order at its single command receiver. The host serializes proposals and reads. Scheduling remains private to the trusted host. Neither the renderer nor application command handlers can request a tick. Deterministic comparisons start with the same initial material, runtime configuration and ordered inputs. Callback arrival timing remains a host concern.

### 3. Replace against the observed basis

Check session ownership and freshness before treating equal text as a no-op. For a current, identical value, return success without submission, publication or revision advance. Reject revision exhaustion before a changing edit can commit.

For a replacement, call `propose(&basis, 0, observed_byte_len, replacement)`. The end offset belongs to the original view. Use UTF-8 bytes throughout the Rust range calculation. Never derive it from JavaScript string length. Refuse oversized input explicitly and preserve the local edit.

**Why the tick matters.** Suppose the draft goes from A to B and back to A. A proposal prepared against the first A still has the right content digest. The reference host compares ticks in this case because the underlying CAS compares content. Preserve that protection. An evicted basis is unknown and requires a fresh read.

### 4. Establish the result

The host outcome determines whether Desk can publish, wait or reconcile.

| Outcome | Required behavior |
| --- | --- |
| Queued or acknowledged | Report pending. Leave the published draft unchanged. |
| Known refusal | Preserve the reason. Refresh stale or unknown bases. Publish no successful edit. |
| Unresolved host error | Stop further writes and reconcile with host evidence. If the outcome cannot be established, surface the uncertainty and end the experiment without resubmitting. |
| Committed | Retain the returned `Committed` with its receipt and before/after bases. Advance the compatibility revision once. Read back before allowing another write. |
| Committed but read or publication failed | Keep the commit attribution. Mark affected projections stale and recover by reading. Never execute the replacement again to repair delivery. |

_Table 2. How the pilot handles each outcome from the host._

Require the read basis to equal `basis_after`, the receipt’s `worldline_tick_after` to agree with that basis, and the complete text to equal the requested result. A mismatch stops publication and further writes pending investigation. Keep the receipt’s commit ID and state roots with the host evidence. A state root and a text digest identify different things.

The session API returns a correlated result through `propose`. Do not promise its caller access to the underlying submission ID. If later integration uses raw dispatch, retain the returned identifiers and require a supported correlation to the final outcome.

### 5. Publish and recover

Publish one immutable replacement per changed commit. The observation layer binds the existing `DraftChanged { text, revision }` projection to its basis and commit attribution. Keep revision as a session-local compatibility counter. It cannot select an Echo tick or prove delivery continuity for filtered subscriptions.

Register a subscriber and capture its complete snapshot plus delivery position in the same serialized turn. Queue later changes until installation finishes. Deliver callbacks outside host borrows, in bounded, non-reentrant turns. A callback may enqueue work for a later turn.

On overflow, set a stale flag independently of queue capacity, discard obsolete deltas and restart snapshot installation. Invalidate any in-flight snapshot from the previous subscription generation. Repeat if overflow occurs during recovery. Disposal prevents queued callbacks from starting. A healthy subscriber continues independently.

## Historical inspection and effects

The first proof compares the live projection with a fresh full read at the same basis. This proves projection equivalence. A retained basis, edit metadata or a tick selector alone cannot reconstruct historical text.

Attempt a separate historical check. Commit A, then B. Ask a supported read path for A at its original coordinate while the head remains B. Verify the resolved identity, evidence posture and text. If unavailable, record the precise missing host or observer capability. A cached copy of A cannot pass this test.

For replay, start a clean isolated host with identical initial material and replay the captured ordered fixture inputs. Compare dispositions, resulting text and bases after each step. Report which receipt fields are reproducible under the pinned configuration. Label this **input replay**. Keep historical reads and WAL recovery as separate claims.

The pilot performs no file writes, agent calls or network operations as domain effects. Future effects require a separate decision covering execution authority, recording of results and duplicate prevention. Replaying a reading must never resend an agent request.

## Verification and rollout

1. **Build the boundary.** Pin the Echo revision and build with Desk’s locked Node/Wasm toolchain[^source-8]. Inspect the generated exports for privileged controls. If isolation or compilation fails, report the blocker. A native fixture alone cannot pass this gate.
2. **Exercise the real scene.** Start empty, type “Café 🌱”, close and reopen, replace with identical text, then clear. Expect revisions 0, 1 and 2 and two attributed changes. Repeat with a terminal-free subscriber.
3. **Challenge the basis.** Exercise A → B → A, an evicted basis, a prior session, the exact size limit and one byte over. Verify no false success or silent overwrite.
4. **Separate failure stages.** Inject refusal before commitment, loss of the response after commitment and readback failure. Demonstrate no duplicate execution, fabricated event or revision advance on known refusal.
5. **Break delivery.** Join during an edit, overflow during snapshot installation, dispose with queued work and submit from a callback. Compare every recovered projection with a fresh read at the same basis.
6. **Measure and reproduce.** Run the input replay and historical check independently. Record toolchain, dependency pins, fixture inputs, receipts, Wasm size, peak memory and edit-to-render latency against the current Desk path. Use synthetic drafts for retained evidence.

Review the evidence before changing the default. Historical access may remain explicitly unsupported for this experiment. A failed live readback, failed input replay or exposed scheduler control blocks adoption. Settings, multiple writers, durable restart, networking and a production host contract remain separate decisions.

## Appendices

### Sources and scope

Source review only. The checks above specify work to perform. They are not reported test results. Desk references use [c6fe4a44](https://github.com/flyingrobots/desk/commit/c6fe4a44e01d94452b9ec1e8585dbcec764f5aec) and Echo references use [139823a1](https://github.com/flyingrobots/echo/commit/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef). RFC 0002 refers to the proposed one-way channel revision supplied for review.

### Colophon

Written by James Ross on December 16, 2026. Codex (GPT-6) prepared the editorial formatting for review. The proposal and its verification plan remain drafts.

[^source-1]: [1] flyingrobots/desk, “Desk Rust draft model,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/desk/blob/c6fe4a44e01d94452b9ec1e8585dbcec764f5aec/rust/src/lib.rs). Tracks the existing draft and revision behavior.

[^source-2]: [2] flyingrobots/desk, “Desk README,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/desk/blob/c6fe4a44e01d94452b9ec1e8585dbcec764f5aec/README.md). Describes the current Wesley UI and Bijou path.

[^source-3]: [3] flyingrobots/echo, “Trusted edit host,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/crates/warp-wasm/src/trusted_edit_host.rs). Shows the text session, basis checks, and readback.

[^source-4]: [4] flyingrobots/echo, “Wasm crate manifest,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/crates/warp-wasm/Cargo.toml). Declares the trusted-edit-host feature.

[^source-5]: [5] flyingrobots/echo, “Projected compare-and-set tests,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/crates/warp-core/tests/edict_projected_cas_tests.rs). Covers submission and committed-state behavior.

[^source-6]: [6] flyingrobots/echo, “Application contract hosting,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/docs/architecture/application-contract-hosting.md). Describes the execution and observation boundaries.

[^source-7]: [7] flyingrobots/echo, “Observation and dispatch ABI,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/echo/blob/139823a1baf0e9f4604cc4c4dcc1466fc1a98bef/crates/echo-wasm-abi/src/kernel_port.rs). Defines the observation, reading, and dispatch types.

[^source-8]: [8] flyingrobots/desk, “Desk Wasm build script,” pinned source revision. [Online]. Available via the [source permalink](https://github.com/flyingrobots/desk/blob/c6fe4a44e01d94452b9ec1e8585dbcec764f5aec/scripts/build-wasm.sh). Identifies the Node-compatible Wasm build.
