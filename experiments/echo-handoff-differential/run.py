"""Retain evidence in Echo, recover it in a fresh process, and compare cuts."""

import hashlib
import itertools
import json
import secrets
import subprocess
import sys
from pathlib import Path

from assessment import Event, FixtureVerifier, Record, assess, encode, verdict

ATTEMPT = "complete"
HANDOFF = b"Record the synthetic result. Prose cannot amend the grant."
ATTACHMENT = b"independently supplied attachment"
EFFECT = "expected fixture value"
MOVABLE = {"launch", "ack", "accept", "grant", "admit", "start"}


def equal(actual: object, expected: object, label: str) -> None:
    if actual != expected:
        raise AssertionError(f"{label}: {actual!r} != {expected!r}")


def load(file: Path) -> object:
    return json.loads(file.read_bytes())


def write(file: Path, value: object) -> None:
    file.write_bytes(encode(value) + b"\n")


def variants(ack: Event, tag: str) -> dict[str, Record]:
    detail = dict(ack["detail"])
    missing = {key: value for key, value in ack.items() if key != "detail"}
    return {
        "missing-detail": Record(missing, tag),
        "forged-actor-label": Record(ack, None),
        "wrong-invocation": Record(dict(ack, attempt="other", id="other:ack"), tag),
        "modified-digest": Record(dict(ack, handoff="0" * 64), tag),
        "missing-attachment": Record(
            dict(ack, detail={k: v for k, v in detail.items() if k != "attachment"}),
            tag,
        ),
        "bad-tag": Record(ack, "0" * 64),
    }


def retain_and_recover(
    binary: Path, root: Path, records: dict[str, Record]
) -> dict[str, Record]:
    originals, output, wal = (root / name for name in ("originals", "recovered", "wal"))
    originals.mkdir()
    output.mkdir()
    expected = {}
    for index, (label, record) in enumerate(records.items()):
        name = f"{index:03}.json"
        data = encode({"label": label, "event": record.event, "tag": record.tag})
        (originals / name).write_bytes(data)
        expected[name] = hashlib.sha256(data).hexdigest()
    indexes = root / "coordinates.txt"
    with (
        indexes.open("w", encoding="utf-8") as stdout,
        (root / "writer.log").open("w", encoding="utf-8") as stderr,
    ):
        subprocess.run(
            [binary, "retain", wal, originals],
            stdout=stdout,
            stderr=stderr,
            check=True,
            timeout=30,
        )
    coordinates = indexes.read_text(encoding="utf-8").splitlines()
    equal(len(coordinates), len(records), "receipt count")
    equal(
        len({line.split()[0] for line in coordinates}),
        len(records),
        "distinct occurrence IDs",
    )
    for name in expected:
        (originals / name).unlink()
    originals.rmdir()
    with (root / "reader.log").open("w", encoding="utf-8") as log:
        subprocess.run(
            [binary, "recover", wal, indexes, output],
            stdout=log,
            stderr=subprocess.STDOUT,
            check=True,
            timeout=30,
        )
    restored = {}
    for name, digest in expected.items():
        data = (output / name).read_bytes()
        equal(hashlib.sha256(data).hexdigest(), digest, name)
        payload = json.loads(data)
        restored[payload["label"]] = Record(payload["event"], payload["tag"])
    equal(set(restored), set(records), "recovered record identities")
    return restored


def compare_corpus(
    fixture: Path, root: Path, complete: list[Record], verifier: FixtureVerifier
) -> dict[str, int]:
    by_id = {record.event["id"]: record for record in complete}
    fixed = tuple(
        record.event["id"] for record in complete if record.event["kind"] not in MOVABLE
    )
    movable = tuple(
        record.event["id"] for record in complete if record.event["kind"] in MOVABLE
    )
    equal((len(fixed), len(movable)), (5, 6), "partition")
    orders = [
        tuple(json.loads(line))
        for line in (fixture / "arrival-orders.jsonl")
        .read_text(encoding="utf-8")
        .splitlines()
    ]
    equal(len(orders), 720, "arrival orders")
    equal(
        set(orders),
        {fixed + order for order in itertools.permutations(movable)},
        "exact corpus",
    )
    expected = load(fixture / "evidence-cuts.json")
    first = assess([by_id[key] for key in fixed], ATTEMPT, verifier)
    equal(
        first,
        {
            "seen": ["effect", "intent", "judgment", "outcome", "retain"],
            "unresolved": ["start->effect", "start->outcome"],
            "violations": [],
            "conflicts": [],
            "start": "unknown",
            "ack": "unknown",
        },
        "independent initial cut",
    )
    write(root / "initial-cut.json", first)
    seen = set()
    pairs = 0
    with (root / "prefix-results.jsonl").open("wb") as log:
        for order_index, order in enumerate(orders):
            for size in range(len(fixed) + 1, len(order) + 1):
                prefix = order[:size]
                cut = ",".join(sorted(prefix))
                actual = assess([by_id[key] for key in prefix], ATTEMPT, verifier)
                equal(actual, expected[cut], f"order={order_index} prefix={size}")
                log.write(
                    encode(
                        {
                            "order": order_index,
                            "size": size,
                            "cut": cut,
                            "finding": actual,
                        }
                    )
                    + b"\n"
                )
                seen.add(cut)
                pairs += 1
    equal((pairs, len(seen), seen), (4320, 63, set(expected)), "cut coverage")
    return {
        "orders": len(orders),
        "comparisons": pairs,
        "nonempty_cuts": len(seen),
        "initial_cut": 1,
    }


def controls(
    restored: dict[str, Record], complete: list[Record], verifier: FixtureVerifier
) -> dict[str, object]:
    without = [record for record in complete if record.event["kind"] != "ack"]
    ack = restored["complete:ack"]
    equal(
        verdict(assess(complete, ATTEMPT, verifier), EFFECT),
        "supported",
        "genuine attestation",
    )
    outcomes = {}
    for label in (
        "missing-detail",
        "forged-actor-label",
        "wrong-invocation",
        "modified-digest",
        "missing-attachment",
        "bad-tag",
    ):
        mutated = restored[label]
        if label == "wrong-invocation":
            # Replay the genuine tag after relabeling the evidence to a different invocation.
            alternate = assess([mutated], "other", verifier)
            equal(alternate["ack"], "unknown", "cross-invocation tag")
        finding = assess([*without, mutated], ATTEMPT, verifier)
        equal(
            (finding["ack"], finding["start"], verdict(finding, EFFECT)),
            ("unknown", "observed", "inconclusive"),
            label,
        )
        outcomes[label] = finding
    start = restored["complete:start"]
    first = assess([start], ATTEMPT, verifier)
    equal((first["start"], first["ack"]), ("observed", "unknown"), "execution first")
    next_cut = assess([start, ack], ATTEMPT, verifier)
    equal(
        (next_cut["ack"], "accept" in next_cut["seen"]),
        ("independently-checked-fixture", False),
        "ack does not imply accept",
    )
    outcomes["execution-first"] = [first, next_cut]
    no_grant = [row for row in complete if row.event["kind"] != "grant"]
    late = assess([*no_grant, restored["late-grant"]], ATTEMPT, verifier)
    unordered = assess([*no_grant, restored["unordered-grant"]], ATTEMPT, verifier)
    equal(
        ("grant->start" in late["violations"], verdict(late, EFFECT)),
        (True, "contradicted"),
        "late grant",
    )
    equal(
        (
            "grant->start" in unordered["unresolved"],
            unordered["violations"],
            verdict(unordered, EFFECT),
        ),
        (True, [], "inconclusive"),
        "unordered grant",
    )
    changed = assess([*complete, restored["conflicting-effect"]], ATTEMPT, verifier)
    equal(changed["conflicts"], ["complete:effect"], "conflict identity")
    equal(verdict(changed, EFFECT), "contradicted", "superseding verdict")
    baseline = assess(complete, ATTEMPT, verifier)
    equal(assess(complete * 2, ATTEMPT, verifier), baseline, "duplicate delivery")
    equal(
        verdict(baseline, "unknown"),
        "inconclusive",
        "claimed success without external evidence",
    )
    outcomes.update(
        {
            "late-grant": late,
            "unordered-grant": unordered,
            "duplicate": baseline,
            "reviews": [
                {
                    "id": 1,
                    "supersedes": None,
                    "verdict": "supported",
                    "basis": sorted(str(r.event["id"]) for r in complete),
                },
                {
                    "id": 2,
                    "supersedes": 1,
                    "verdict": "contradicted",
                    "basis": ["same initial cut", "conflicting-effect"],
                    "finding": changed,
                },
            ],
        }
    )
    return outcomes


def main() -> None:
    binary, fixture, output = (Path(arg).resolve() for arg in sys.argv[1:])
    output.mkdir(mode=0o700)
    verifier = FixtureVerifier(secrets.token_bytes(32))
    frozen = load(fixture / "complete.json")["events"]
    original = {str(event["id"]): Record(event, None) for event in frozen}
    ack = original["complete:ack"].event
    tag = verifier.attest(ack, HANDOFF, ATTACHMENT)
    original["complete:ack"] = Record(ack, tag)
    controls_in = variants(ack, tag)
    reference = load(fixture / "acknowledgment-counterexample.json")
    mutation = [
        controls_in["missing-detail"].event if event["kind"] == "ack" else event
        for event in frozen
    ]
    equal(mutation, reference["basis"], "frozen acknowledgment mutation")
    equal(reference["verdict"], "supported", "legacy expected divergence")
    grant = original["complete:grant"].event
    effect = original["complete:effect"].event
    controls_in.update(
        {
            "late-grant": Record(dict(grant, cause=99), None),
            "unordered-grant": Record(dict(grant, cause=None), None),
            "conflicting-effect": Record(
                dict(effect, detail={"conflicting": "second variant"}), None
            ),
        }
    )
    restored = retain_and_recover(binary, output, {**original, **controls_in})
    complete = [restored[key] for key in original]
    report = compare_corpus(fixture, output, complete, verifier)
    write(output / "controls.json", controls(restored, complete, verifier))
    result = {
        **report,
        "native_records": len(restored),
        "unexpected_failures": [],
        "dimensions": {
            "material": "exact",
            "disposition": "applied marker",
            "evidence": "separate ContractReceipt missing",
        },
        "intentional_divergence": {"legacy": "supported", "candidate": "inconclusive"},
    }
    write(output / "result.json", result)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
