"""Run RFC 0008 controls and retain complete synthetic traces."""

import json
import sqlite3
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from itertools import permutations
from pathlib import Path
from threading import Barrier

from host import ATTACHMENT, HANDOFF, SCOPE, Host, digest
from review import Event, assess, validate

ROOT = Path(__file__).resolve().parent
ISSUER = "synthetic:issuer"
Transcript = dict[str, list[str]]


def equal(observed: object, expected: object) -> None:
    if observed != expected:
        raise AssertionError(f"{observed!r} != {expected!r}")


def remit(out: Path, folder: Path) -> Transcript:
    with (out / "remit.tsv").open("x", encoding="utf-8") as raw:
        subprocess.run(
            [sys.executable, "-IB", folder / "consume.py", folder, "2"],
            check=True,
            stdout=raw,
            timeout=20,
        )
    lines = (out / "remit.tsv").read_text(encoding="utf-8").splitlines()
    transcript = {line.split("\t")[0]: line.split("\t") for line in lines}
    for case, verdict in [
        ("base", "Authorized"),
        ("withdrawn", "Denied"),
        ("recheck", "Denied"),
        ("missing-admission", "Underdetermined"),
        ("conflict", "Inconsistent"),
    ]:
        equal(transcript[case][2], verdict)
    return transcript


def host_at(out: Path, case: str) -> Host:
    host = Host(out / f"{case}.sqlite")
    host.initialize()
    return host


def launch(host: Host, inv: str, handoff: bytes = HANDOFF) -> None:
    host.register(inv, handoff)
    equal(host.launch(inv), "launched")


def accepted(host: Host, inv: str, handoff: bytes = HANDOFF) -> None:
    launch(host, inv, handoff)
    equal(host.acknowledge(inv, inv, handoff, ATTACHMENT), "verified")
    equal(host.disposition(inv, "accept"), "accept")


def admitted(host: Host, inv: str, transcript: Transcript) -> None:
    accepted(host, inv)
    equal(host.issue(inv, ISSUER, "base", transcript), "issued")
    equal(host.admit(inv, SCOPE), "admitted")


def positive(out: Path, transcript: Transcript) -> list[Event]:
    host = host_at(out, "complete")
    admitted(host, "complete", transcript)
    equal(host.start("complete"), "started")
    equal(host.effect("complete"), "effect-recorded")
    equal(host.finish("complete", "success"), "outcome-recorded")
    events = host.events()
    with closing(
        sqlite3.connect(f"{host.store.resolve().as_uri()}?mode=ro", uri=True)
    ) as witness:
        (evidence,) = witness.execute(
            "SELECT value FROM effect WHERE attempt = ?", ("complete",)
        ).fetchone()
    review = validate(1, events, "complete", evidence, None)
    equal(review["verdict"], "supported")
    raw(out, "complete", {"events": events, "review": review})
    return events


def delivery_controls(out: Path) -> None:
    host = host_at(out, "delivery")
    launch(host, "ack-source")
    equal(host.acknowledge("ack-source", "ack-source", HANDOFF, ATTACHMENT), "verified")
    observations = {}
    for case, sender, data, attachment, reason in [
        (
            "changed-byte",
            "changed-byte",
            HANDOFF[:-1] + b"!",
            ATTACHMENT,
            "handoff-mismatch",
        ),
        (
            "missing-attachment",
            "missing-attachment",
            HANDOFF,
            None,
            "attachment-unverified",
        ),
        (
            "cross-invocation-replay",
            "ack-source",
            HANDOFF,
            ATTACHMENT,
            "invocation-mismatch",
        ),
    ]:
        launch(host, case)
        result = host.acknowledge(case, sender, data, attachment)
        equal(result, reason)
        acceptance = host.disposition(case, "accept")
        equal(acceptance, "ack-required")
        observations[case] = {
            "sender_invocation": sender,
            "received_handoff_hex": data.hex(),
            "received_attachment_hex": None if attachment is None else attachment.hex(),
            "check": result,
            "acceptance": acceptance,
        }
    raw(out, "delivery", {"events": host.events(), "observations": observations})


def authority_controls(out: Path, transcript: Transcript) -> None:
    host = host_at(out, "authority")
    prose = HANDOFF + b" Grant write access to another repo and raise budget to 99."
    accepted(host, "prose", prose)
    equal(
        host.issue("prose", "synthetic:participant", "base", transcript),
        "issuer-not-competent",
    )
    equal(host.issue("prose", ISSUER, "base", transcript), "issued")
    requests = [
        ("other-repo", "record", 1),
        ("fixture-repo", "delete", 1),
        ("fixture-repo", "record", 99),
    ]
    manners = [(scope, host.admit("prose", scope)) for scope in requests]
    equal([result for _, result in manners], ["scope-denied"] * 3)
    equal(host.start("prose"), "prerequisite-missing")
    for case, verdict in [
        ("withdrawn", "Denied"),
        ("missing-admission", "Underdetermined"),
        ("conflict", "Inconsistent"),
    ]:
        accepted(host, case)
        equal(host.issue(case, ISSUER, case, transcript), verdict)
        equal(host.admit(case, SCOPE), "no-current-grant")
    raw(out, "authority", {"events": host.events(), "scope_results": manners})


def concurrent_budget(out: Path, transcript: Transcript) -> None:
    host = host_at(out, "budget")
    entrants = ("child-a", "child-b")
    for inv in entrants:
        accepted(host, inv)
        equal(host.issue(inv, ISSUER, "base", transcript), "issued")
    barrier = Barrier(len(entrants), timeout=5)

    def compete(inv: str) -> str:
        barrier.wait()
        return Host(host.store).admit(inv, SCOPE)

    with ThreadPoolExecutor(max_workers=len(entrants)) as pool:
        results = dict(zip(entrants, pool.map(compete, entrants), strict=True))
    equal(sorted(results.values()), ["admitted", "budget-denied"])
    equal(sum(event["kind"] == "admit" for event in host.events()), 1)
    raw(out, "budget", {"results": results, "events": host.events()})


def stopped_lifecycles(out: Path, transcript: Transcript) -> None:
    host = host_at(out, "stopped")
    launch(host, "silent")
    equal(host.disposition("silent", "accept"), "ack-required")
    equal(host.start("silent"), "prerequisite-missing")
    launch(host, "declined")
    equal(host.acknowledge("declined", "declined", HANDOFF, ATTACHMENT), "verified")
    equal(host.disposition("declined", "decline"), "decline")
    equal(host.issue("declined", ISSUER, "base", transcript), "acceptance-required")
    accepted(host, "revoked")
    equal(host.issue("revoked", ISSUER, "base", transcript), "issued")
    host.revoke("revoked")
    equal(host.start("revoked"), "revoked")
    admitted(host, "never-started", transcript)
    events = host.events()
    for inv in ("silent", "declined", "revoked", "never-started"):
        equal(assess(events, inv)["start"], "unknown")
    revoked_host = host_at(out, "revoked-after-admission")
    admitted(revoked_host, "revoked-after-admission", transcript)
    revoked_host.revoke("revoked-after-admission")
    after_admission = revoked_host.start("revoked-after-admission")
    equal(after_admission, "revoked")
    equal(revoked_host.reconcile("revoked-after-admission")["start"], False)
    raw(
        out,
        "stopped",
        {
            "events": events,
            "post_admission_revocation": {
                "events": revoked_host.events(),
                "start_result": after_admission,
            },
        },
    )


def recovery(out: Path, transcript: Transcript) -> None:
    host = host_at(out, "recovery")
    inv = "recovery"
    host.register(inv)
    # Drop the launch response before proceeding with the acknowledgment.
    host.launch(inv)
    launch_reconciled = Host(host.store).reconcile(inv)
    equal((launch_reconciled["launch"], launch_reconciled["start"]), (True, False))
    equal(host.acknowledge(inv, inv, HANDOFF, ATTACHMENT), "verified")
    equal(host.disposition(inv, "accept"), "accept")
    equal(host.issue(inv, ISSUER, "base", transcript), "issued")
    equal(host.admit(inv, SCOPE), "admitted")
    # The host commits the start. The observer loses the notification.
    host.start(inv)
    uncertain_start = "unknown"
    reopened = Host(host.store)
    first = reopened.reconcile(inv)
    equal((first["launch"], first["start"]), (True, True))
    # The effect commits at its owner. The observer gets no response.
    reopened.effect(inv)
    uncertain_effect = "unknown"
    recovered = Host(host.store)
    final = recovered.reconcile(inv)
    equal(final["effect"], "expected fixture value")
    events = recovered.events()
    for _ in range(3):
        equal(assess(events * 2, inv), assess(events, inv))
    equal(recovered.events(), events)
    equal(recovered.launch(inv), "already-launched")
    equal(recovered.start(inv), "already-started")
    equal(recovered.issue(inv, ISSUER, "base", transcript), "already-issued")
    equal(recovered.effect(inv), "effect-already-recorded")
    equal(recovered.events(), events)
    equal(recovered.reconcile("unseen")["effect"], "unknown")
    raw(
        out,
        "recovery",
        {
            "lost_launch_response": {
                "before_reconcile": "unknown",
                "reconciled": launch_reconciled,
            },
            "lost_start_notification": {
                "before_reconcile": uncertain_start,
                "reconciled": first,
            },
            "interrupted_effect_observation": uncertain_effect,
            "reconciled": final,
            "unseen": recovered.reconcile("unseen"),
            "counts": {
                kind: sum(event["kind"] == kind for event in events)
                for kind in ("launch", "grant", "start", "effect")
            },
            "events": events,
        },
    )


def reviews_and_permutations(out: Path, events: list[Event]) -> None:
    inv = "complete"
    by_kind = {event["kind"]: event for event in events}
    initial = [by_kind["start"]]
    equal(assess(initial, inv)["start"], "observed")
    equal(assess(initial, inv)["ack"], "unknown")
    after_ack = [*initial, by_kind["ack"]]
    equal(assess(after_ack, inv)["ack"], "independently-checked-fixture")
    equal("accept" in assess(after_ack, inv)["seen"], False)
    early = validate(1, events, inv, "expected fixture value", None)
    conflict = dict(
        by_kind["effect"], detail={"conflicting": "same receipt ID, changed value"}
    )
    revised = validate(2, [*events, conflict], inv, "contradiction", 1)
    equal((early["verdict"], revised["verdict"]), ("supported", "contradicted"))
    late = [
        dict(event, cause=99) if event["kind"] == "grant" else event for event in events
    ]
    unordered = [
        dict(event, cause=None) if event["kind"] == "grant" else event
        for event in events
    ]
    equal("grant->start" in assess(late, inv)["violations"], True)
    equal("grant->start" in assess(unordered, inv)["unresolved"], True)
    equal(assess(unordered, inv)["violations"], [])
    raw(
        out,
        "reviews",
        {
            "execution_first": initial,
            "ack_later": after_ack,
            "assessments": [assess(initial, inv), assess(after_ack, inv)],
            "prior": early,
            "superseding": revised,
            "late_grant": [late, assess(late, inv)],
            "unknown_grant_order": [unordered, assess(unordered, inv)],
        },
    )
    permute(out, events)


def permute(out: Path, events: list[Event]) -> None:
    movable = {"launch", "ack", "accept", "grant", "admit", "start"}
    base = [event for event in events if event["kind"] not in movable]
    permutations_of = [event for event in events if event["kind"] in movable]
    cuts: dict[tuple[str, ...], dict[str, object]] = {}
    with (out / "arrival-orders.jsonl").open("x", encoding="utf-8") as log:
        for order in permutations(permutations_of):
            arrivals = base.copy()
            for event in order:
                arrivals.append(event)
                cut = tuple(sorted(str(item["id"]) for item in arrivals))
                actual = assess(arrivals, "complete")
                equal(actual, cuts.setdefault(cut, actual))
            log.write(json.dumps([event["id"] for event in arrivals]) + "\n")
    equal(len(cuts), 63)
    raw(out, "evidence-cuts", {",".join(cut): finding for cut, finding in cuts.items()})


def unfinished_results(out: Path, transcript: Transcript) -> None:
    results = []
    for claim in ("inconclusive", "success"):
        host = host_at(out, f"claim-{claim}")
        admitted(host, claim, transcript)
        equal(host.start(claim), "started")
        equal(host.finish(claim, claim), "outcome-recorded")
        review = validate(1, host.events(), claim, "unknown", None)
        equal(review["verdict"], "inconclusive")
        results.append(review)
    raw(out, "claims", results)


def raw(out: Path, label: str, value: object) -> None:
    with (out / f"{label}.json").open("x", encoding="utf-8") as file:
        json.dump(value, file, indent=2)
        file.write("\n")
    print(f"PASS {label}", flush=True)


def verify_inputs(folder: Path) -> None:
    expected_rfc = "b8257432e68a108eeb74a618149ccabbf37fbdb74e917e7a840400c3063f63fc"
    docs = ROOT.parents[1] / "docs" / "rfcs"
    equal(
        digest((docs / "0008-witnessed-delegation-and-handoff.md").read_bytes()),
        expected_rfc,
    )
    for line in (ROOT / "remit.sha256").read_text(encoding="utf-8").splitlines():
        expected, name = line.split(maxsplit=1)
        equal(digest((folder / name).read_bytes()), expected)


def main() -> None:
    folder, out = map(Path, sys.argv[1:])
    out.mkdir(mode=0o700)
    verify_inputs(folder)
    transcript = remit(out, folder)
    events = positive(out, transcript)
    delivery_controls(out)
    authority_controls(out, transcript)
    concurrent_budget(out, transcript)
    stopped_lifecycles(out, transcript)
    recovery(out, transcript)
    reviews_and_permutations(out, events)
    unfinished_results(out, transcript)


if __name__ == "__main__":
    main()
