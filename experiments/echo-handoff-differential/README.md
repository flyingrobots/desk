# RFC 0009 Gate 3 · Echo-backed differential evidence cuts

The isolated candidate recovered 20 exact evidence records from an Echo
filesystem WAL in a fresh process. All 720 arrival orders and 4,320 prefix
comparisons matched the unchanged SQLite reference across 63 nonempty cuts.
The initial cut matched a separately written expectation. No unexpected
comparison failures occurred in normal or optimized Python.

The native carrier uses the frozen Gate 1 host configuration. It commits
one synthetic marker per input record through supported Echo ingress, then
recovers its original envelope and causal receipt through the public APIs.
The driver removes the writer's original record files before recovery. The
identity index contains only submission and receipt IDs. The driver
independently checks SHA-256 for each recovered record. The observer derives
the permutation results from those recovered records and fixture causal
coordinates. A marker witnesses Echo's application of the evidence storage
operation. It does not witness the external event carried by those bytes.

| Material | Disposition | Evidence |
| --- | --- | --- |
| All 20 original record byte sequences recovered and rehashed | All 20 storage markers applied with their original causal receipt identities | Each separate legacy ContractReceipt coordinate still reports MissingCoordinate |

_Table 1. Independent recovery dimensions. Observation held the WAL at 40 committed records._

The candidate requires a verified HMAC-SHA-256 tag on the exact acknowledgment
record and matching participant, handoff and attachment expectations. The
fixture verifier reads the synthetic original bytes before issuing a tag.
Each run supplies a fresh ephemeral verification key out of band from Echo
and the event records. The key is neither retained nor archived. The run
models verifier and observer roles in one process. It establishes a
cryptographic fixture check and leaves live issuer authentication and
separate-process key custody open. Archived tags reproduce byte recovery,
while the harness generates fresh tags for a fresh authentication run.

The known SQLite counterexample is an intentional policy divergence.
Removing all details leaves legacy validation supported. The candidate
reports acknowledgment unknown and validation inconclusive. Separate
expected outcomes cover a forged actor label with no tag, a replay into a
different invocation, a modified digest, missing attachment and a bad tag.
A valid tag restores support. Additional independent checks cover
execution-first, acknowledgment without acceptance, known late and
unordered grant issuance, duplicate delivery, effect conflict with a
linked superseding verdict, and unsupported success.

The original SQLite program and corpus remain unchanged. This proves
differential agreement for the observer over the tested corpus under the
synthetic trust boundary. The Echo candidate does not run a second authority
engine, reservation service, launch host or external effects host. The
full enforcement and command-path cases remain fixture evidence from
RFC 0008. Replay of observer evidence has no command path. Gate 2 remains
unnecessary for this bounded profile and Gate 4 remains deferred.

## Reproduce

Use the frozen Echo libraries or a locked build at
d35b68a24e35fa89bec46b2b88e59d343d1e457e. The
[Gate 1 build instructions](../echo-handoff-restart/README.md) identify the
compiler and exact original library hashes. Link the same six libraries
while compiling this directory's native.rs instead of probe.rs. Set the
fixture path to the extracted Gates 0–1 review archive's evidence/reference
directory. Supply a new results directory.

```sh
python3 -B run.py /path/to/native /path/to/evidence/reference /path/to/new-results
```

Expected summary is 720 orders, 4,320 comparisons, 63 nonempty cuts,
one initial cut, 20 recovered records, one intentional divergence and
zero unexpected failures. Optimized Python must return the same normalized
initial cut, prefix results, controls and summary. Authentication tags are
fresh for each execution and their bytes vary. No production code or live
delegation is part of this experiment.
