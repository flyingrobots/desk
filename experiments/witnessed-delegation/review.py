"""Read-only, order-independent assessment of synthetic host evidence."""

from host import ACTORS, encode

Event = dict[str, object]
REQUIRES = {
    "intent": ("retain",),
    "launch": ("intent",),
    "ack": ("launch",),
    "accept": ("ack",),
    "grant": ("judgment",),
    "admit": ("grant",),
    "start": ("accept", "admit", "grant"),
    "effect": ("start",),
    "outcome": ("start",),
}


def assess(arrivals: list[Event], inv: str) -> dict[str, object]:
    versions: dict[str, dict[str, Event]] = {}
    for event in arrivals:
        if event["attempt"] == inv:
            versions.setdefault(str(event["id"]), {})[encode(event)] = event
    conflicts = sorted(key for key, choices in versions.items() if len(choices) > 1)
    events = {
        str(event["kind"]): event
        for choices in versions.values()
        if len(choices) == 1
        for event in choices.values()
        if ACTORS.get(str(event["kind"])) == event["actor"]
        and event["id"] == f"{inv}:{event['kind']}"
    }
    missing: list[str] = []
    violations: list[str] = []
    for kind, event in sorted(events.items()):
        for required in REQUIRES.get(kind, ()):
            prior = events.get(required)
            relation = f"{required}->{kind}"
            if prior is None or prior["cause"] is None or event["cause"] is None:
                missing.append(relation)
            elif (
                int(str(prior["cause"])) >= int(str(event["cause"]))
                or prior["handoff"] != event["handoff"]
            ):
                violations.append(relation)
    start = events.get("start")
    revoke = events.get("revoke")
    if start and revoke:
        if start["cause"] is None or revoke["cause"] is None:
            missing.append("current-grant->start")
        elif int(str(revoke["cause"])) < int(str(start["cause"])):
            violations.append("revoked-before-start")
    return {
        "seen": sorted(events),
        "unresolved": missing,
        "violations": violations,
        "conflicts": conflicts,
        "start": "observed" if start else "unknown",
        "ack": "independently-checked-fixture" if "ack" in events else "unknown",
    }


def validate(
    sequence: int,
    arrivals: list[Event],
    inv: str,
    effect_value: object,
    supersedes: int | None,
) -> dict[str, object]:
    finding = assess(arrivals, inv)
    if finding["violations"] or finding["conflicts"] or effect_value == "contradiction":
        verdict = "contradicted"
    elif (
        not finding["unresolved"]
        and {
            "retain",
            "intent",
            "launch",
            "ack",
            "accept",
            "judgment",
            "grant",
            "admit",
            "start",
            "effect",
            "outcome",
        }.issubset(finding["seen"])
        and effect_value == "expected fixture value"
    ):
        verdict = "supported"
    else:
        verdict = "inconclusive"
    return {
        "review": sequence,
        "supersedes": supersedes,
        "reviewer": "synthetic:independent-review",
        "policy": "fixture-1",
        "criteria": "matching lifecycle and independently read effect",
        "basis": [event for event in arrivals],
        "effect_read": effect_value,
        "finding": finding,
        "verdict": verdict,
    }
