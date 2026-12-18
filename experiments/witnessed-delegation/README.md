# Witnessed delegation and handoff experiment

The [RFC 0008][rfc] positive lifecycle and negative controls passed in the
synthetic fixture. Remit's unchanged evaluator reconstructs a fixed historical
authority question. SQLite stores the fixture's lifecycle records, atomic
budget reservation and local effect. Host authentication, Echo lifecycle
recording, Keep retention and remote effect recovery remain unverified.

## Reproduce

Use CPython 3.13.15 with SQLite 3.53.1 to reproduce the recorded environment.
The trial checks the accepted RFC digest and the exact Remit input hashes
before evaluating. From this directory, pass a local Remit Git checkout.

```sh
REMIT_REPO=/path/to/remit
OUTPUT_ROOT=$(mktemp -d)
mkdir "$OUTPUT_ROOT/remit"
for fixture in anchors.txt consume.py historical.mktctx registry.txt
do
    git -C "${REMIT_REPO:?}" show "f9c4e17388470bf4ed795ae57301053ab8e689e9:portable/$fixture" \
        > "$OUTPUT_ROOT/remit/$fixture" || exit 1
done
python3 -B trial.py "$OUTPUT_ROOT/remit" "$OUTPUT_ROOT/results"
```

Successful execution prints nine PASS lines and retains SQLite stores, the
Remit transcript, evidence cuts and all 720 arrival orders in the results
directory. See the [dependency inventory](inventory.md) for the checked
component boundaries.

## Evidence and limits

| Verdict | Within the synthetic fixture |
| --- | --- |
| Delivery | Verified exact handoff and required attachment for the fixture invocation. Modified bytes, missing attachments and cross-invocation acknowledgment replay blocked acceptance. |
| Authority | Remit independently evaluated its fixed lineage. The modeled issuer created a grant, and the receiving host enforced its scope and current basis. Prose could not expand scope. Exactly one of two concurrent children reserved the one-unit budget. |
| Execution | Admission remained distinct from start. Revocation between admission and start was enforced. Reopening the store and reconciling the same attempt recovered lost launch, start and effect responses. Duplicate commands and transcript replay created no additional launch, grant, start or effect. |
| Validation | All 720 permutations of six transitions agreed at equal evidence cuts across 63 nonempty subsets. Contradictory evidence superseded the prior review with both cuts retained. Late issuance caused a violation when causal order was established and an unresolved prerequisite when order was unknown. An inconclusive claim and unsupported success both stayed inconclusive. |

_Table 1. Results of the scoped trial._

The original Ambyte relay sent a path. This experiment's commission sent a
precomputed digest that the recipient recomputed before inventory. The local
acknowledgment identified the conversation thread. The runtime did not expose a
host invocation ID or authenticate the acknowledgment to an invocation.
The synthetic protocol exercised that distinction through modeled identities.

The budget control uses two workers with separate SQLite connections. The
recovery control drops synthetic responses and reopens the same store.
It does not simulate power loss or a nontransactional remote effect.
The original commission, acknowledgment and trial stores are retained
locally for owner review.

[rfc]: ../../docs/rfcs/0008-witnessed-delegation-and-handoff.md

## Independent review and acknowledgment finding

James independently reproduced the nine controls, the Remit transcript and
all 720 arrival orders across 63 recorded evidence cuts in normal and optimized
Python. RFC 0008 synthetic feasibility is accepted with a reviewer trust
limitation.

The reference reviewer assumes its inputs came from trusted fixture emitters.
It recognizes an acknowledgment by its event ID, attempt, actor and kind,
without establishing the verifier judgment or inspecting its details. The
host-path verification checks still apply to the original fixture. A caller
able to supply raw review records can omit the entire acknowledgment detail
and still obtain `supported`.

Run `python3 -B reproduce_acknowledgment_gap.py` from this directory to
reproduce the counterexample against the frozen successful run in the review
archive. This reproducer preserves the reference behavior and is a negative
case for future certification. A hardened reviewer must refuse or leave the
dependent result inconclusive unless it can verify the acknowledgment itself
or authenticate a trusted verifier judgment binding the exact invocation,
participant, handoff digest and required attachments. The Echo-only restart
probe supplies no such judgment.
