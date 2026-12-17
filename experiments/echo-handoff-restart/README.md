# Echo-only handoff cold-restart probe

December 17, 2026 · RFC 0009 Gates 0 and 1 · Isolated native fixture

Echo recovered exact instruction and attachment bytes and the original causal
receipt identity after a killed writer. The probe used public native host APIs.
Desk's current draft bridge still has no corresponding handoff read surface.
The result supports the Echo-first path for the tested bounded fixture.

## Gate 0 · Contract and boundary

The pinned host exposes this complete native route:

1. Construct an `IngressEnvelope` with a distinct `ContinuumOccurrence` and
   an EINT variables payload. Request durable acceptance through
   `TrustedRuntimeApp::submit_intent_with_runtime_wal_ack`.
2. Stage an installed synthetic contract operation through
   `TrustedRuntimeHost::stage_installed_contract_submission` and run the
   scheduler to obtain a committed outcome.
3. Start a new host from the same initial worldline and installed contract
   configuration, with `TrustedRuntimeWalConfig::filesystem`. WAL recovery
   restores witnessed submission material and causal runtime history.
4. Resolve by submission ID via `WorldlineRuntime::witnessed_submission_envelope`
   and `TrustedRuntimeApp::observe_intent_outcome`. Decode the recovered
   application-blind EINT payload through Echo's public ABI. The test's small
   fixture framing splits the two members without transcoding.

The read and disposition routes used the owning Echo APIs and never scanned or
decoded raw WAL segments in Desk. The probe bounds each member to 4,096 bytes
before ingress and again on reading. EINT framing uses a 32-bit length field.
The test does not establish Echo's maximum operable payload, support for larger
attachments, or a retention horizon across compaction. The reader initializes
the filesystem host normally and performs no submit, stage or tick during
readback. That route is a native host integration seam, with no production
read-only, disclosure or credential claim.

Pinned source locations at Echo `d35b68a24e35fa89bec46b2b88e59d343d1e457e`:

- `crates/warp-core/src/trusted_runtime_host.rs:1461,3055,6855,7126`
- `crates/warp-core/src/coordinator.rs:1896,3010,3109`
- `crates/warp-core/src/causal_wal.rs:2343`
- `crates/echo-wasm-abi/src/lib.rs:133`
- `crates/warp-core/tests/trusted_runtime_host_loop_tests.rs:4004`

The probe adapts Echo's native reference contract fixture. Its operation
commits a synthetic graph marker. The host uses an isolated fixture worldline,
fixture admission ticket and local filesystem WAL. An applied marker
substantiates the Echo operation and receipt, while external delegation and
authority remain outside the evidence.

## Gate 1 · Observations

The driver computed the original hashes before submission. The writer
committed one occurrence and parked after exporting only stable identifiers
and the expected causal receipt digest over a test synchronization channel.
The driver removed the original files and sent SIGKILL. A separate reader
opened the WAL, recovered by those identities, verified the original receipt
digest and returned the recovered member bytes. The driver rehashed each
member independently.

| Case | Observation |
| --- | --- |
| Applied occurrence | Exact 28-byte UTF-8 instructions and six-byte binary attachment recovered. The causal receipt digest matched before and after restart. |
| Pending occurrence with identical content | A distinct submission ID recovered the same bytes and retained `Pending`. Durable admission did not imply a tick. |
| Unknown submission ID | No envelope and an `Unknown` outcome. |
| Readback | Three committed WAL transactions before and after observation. |
| Oversized member | A 4,097-byte instruction member hit the fixture aperture before Echo ingress and created no WAL. |
| Retained evidence coordinate | The applied outcome included a `MissingRetention` obstruction for a separate contract-receipt coordinate. The recovered ingress and canonical causal receipt identity do not establish retention of that separate evidence. |

_Table 1. Native cold-restart results. The writer reached the durable cut before termination._

The test does not inject failure during commit, prove independent recovery
after a lost submission identity, or certify effect reconciliation. Gate 1
is positive for the bounded native route under these conditions. The next
decision is whether Desk should expose that route and how to address the
separate receipt-retention deficiency before differential certification.
git-cas, Keep, production integration and live delegation remain deferred.

## Reproduce

The original run used Homebrew Rust 1.100.1 on Darwin arm64, CPython 3.13.15,
and the pinned Echo build with `trusted_runtime`. Echo Cargo.lock SHA-256 is
`a9091b2b313189bbe2c5e4f3cf59232db3f59ce2c144cd0e55fd99b490f43d18`.
The original linked libraries are individually pinned. From this directory,
use the retained Gate 0 build outputs where available:

```bash
set -e
deps=/tmp/desk-echo-witness.ViORNR/target/debug/deps
out=$(mktemp -d)
(cd "$deps" && shasum -a 256 -c "$OLDPWD/linked-libraries.sha256")
link_args=()
while read -r checksum archive; do
    name=${archive#lib}
    link_args+=(--extern "${name%%-*}=$deps/$archive")
done < linked-libraries.sha256
/opt/homebrew/opt/rust/bin/rustc --edition 2024 -L "dependency=$deps" \
    "${link_args[@]}" probe.rs -o "$out/probe"
python3 -B run.py "$out/probe" "$out/results"
```

If rebuilding dependencies, use the pinned Echo checkout and its locked
offline build for `warp-core` with `trusted_runtime` in an isolated Cargo
target directory. Then link the six named libraries from that build with the
same compiler. Library hashes record the original run and can vary between
build environments.

- [Original result](evidence/result.json)
- [Original recovery observations](evidence/reader.log)
- [RFC 0008 reviewer counterexample](../witnessed-delegation/evidence/acknowledgment-counterexample.json)

Both normal and optimized driver runs passed. The original WAL and recovered
bytes are also retained in local experimental scratch.

## Colophon

Codex prepared and ran the isolated probe for independent review.
