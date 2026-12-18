"""Independent experimental observer for Echo-carried fixture evidence."""

import hashlib
import hmac
import json
from dataclasses import dataclass, field

Event = dict[str, object]
FIXTURE = {
    "participant": "synthetic:agent-3",
    "handoff": "f21a45f414409c54289381b0ad4131477f2a25a35168bb3a98903a570aef45e7",
    "attachment": "45925b6270eb29b40823c56b010fceb6e0fdcb0a898e6b6aff14705bac50e7de",
}
PREDECESSORS = {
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
ACTORS = {
    "retain": "custodian",
    "intent": "dispatcher",
    "launch": "launch-host",
    "ack": "read-verifier",
    "accept": "participant",
    "decline": "participant",
    "judgment": "remit-fixture",
    "grant": "issuer",
    "admit": "receiving-host",
    "start": "receiving-host",
    "outcome": "receiving-host",
    "revoke": "issuer",
    "effect": "effect-host",
}
REQUIRED = frozenset(ACTORS) - {"decline", "revoke"}


def encode(value: object) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


@dataclass(frozen=True)
class FixtureVerifier:
    key: bytes = field(repr=False)

    def tag(self, event: Event) -> str:
        return hmac.digest(
            self.key, b"echo-gate3-fixture-ack\0" + encode(event), "sha256"
        ).hex()

    def verify(self, event: Event, auth: str | None) -> bool:
        expected = {
            **FIXTURE,
            "attachment_disposition": "verified",
            "strength": "synthetic-verifier-read",
        }
        return (
            event.get("detail") == expected
            and event.get("handoff") == FIXTURE["handoff"]
            and auth is not None
            and hmac.compare_digest(auth, self.tag(event))
        )

    def attest(self, event: Event, instructions: bytes, attachment: bytes) -> str:
        tag = self.tag(event)
        if (
            hashlib.sha256(instructions).hexdigest() != FIXTURE["handoff"]
            or hashlib.sha256(attachment).hexdigest() != FIXTURE["attachment"]
            or event.get("attempt") != "complete"
            or event.get("id") != "complete:ack"
            or not self.verify(event, tag)
        ):
            raise ValueError("fixture read cannot be attested")
        return tag


@dataclass(frozen=True)
class Record:
    event: Event
    tag: str | None


def select(
    arrivals: list[Record], attempt: str, verifier: FixtureVerifier
) -> tuple[dict[str, Event], list[str]]:
    versions: dict[str, dict[bytes, list[Record]]] = {}
    for record in arrivals:
        if record.event["attempt"] == attempt:
            identity = str(record.event["id"])
            versions.setdefault(identity, {}).setdefault(
                encode(record.event), []
            ).append(record)
    chosen = {}
    conflicts = []
    for identity, variants in sorted(versions.items()):
        if len(variants) != 1:
            conflicts.append(identity)
            continue
        group = next(iter(variants.values()))
        event = group[0].event
        kind = str(event["kind"])
        if identity != f"{attempt}:{kind}" or ACTORS.get(kind) != event["actor"]:
            continue
        if kind == "ack" and not any(
            verifier.verify(event, record.tag) for record in group
        ):
            continue
        chosen[kind] = event
    return chosen, conflicts


def assess(arrivals: list[Record], attempt: str, verifier: FixtureVerifier) -> Event:
    chosen, conflicts = select(arrivals, attempt, verifier)
    missing, breaches = [], []
    for kind in sorted(chosen):
        event = chosen[kind]
        for need in PREDECESSORS.get(kind, ()):
            prior = chosen.get(need)
            relation = f"{need}->{kind}"
            if prior is None or prior["cause"] is None or event["cause"] is None:
                missing.append(relation)
            elif (
                int(str(prior["cause"])) >= int(str(event["cause"]))
                or prior["handoff"] != event["handoff"]
            ):
                breaches.append(relation)
    if {"start", "revoke"} <= chosen.keys():
        start, revoke = chosen["start"]["cause"], chosen["revoke"]["cause"]
        if start is None or revoke is None:
            missing.append("current-grant->start")
        elif int(str(revoke)) < int(str(start)):
            breaches.append("revoked-before-start")
    return {
        "seen": sorted(chosen),
        "unresolved": missing,
        "violations": breaches,
        "conflicts": conflicts,
        "start": "observed" if "start" in chosen else "unknown",
        "ack": "independently-checked-fixture" if "ack" in chosen else "unknown",
    }


def verdict(finding: Event, effect: str) -> str:
    if finding["violations"] or finding["conflicts"] or effect == "contradiction":
        return "contradicted"
    if (
        not finding["unresolved"]
        and REQUIRED.issubset(finding["seen"])
        and effect == "expected fixture value"
    ):
        return "supported"
    return "inconclusive"
