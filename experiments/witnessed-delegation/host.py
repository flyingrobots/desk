"""SQLite-backed host, issuer and effect fixtures for one synthetic policy."""

import json
import sqlite3
from collections.abc import Iterator
from contextlib import closing, contextmanager
from hashlib import sha256
from pathlib import Path

PRINCIPAL = "synthetic:agent-3"
SCOPE = ("fixture-repo", "record", 1)
BASIS = "synthetic:base-cut-1"
ATTACHMENT = b"independently supplied attachment"
HANDOFF = b"Record the synthetic result. Prose cannot amend the grant."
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


def digest(data: bytes) -> str:
    return sha256(data).hexdigest()


def encode(value: object) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


class Host:
    def __init__(self, store: Path) -> None:
        self.store = store

    @contextmanager
    def transaction(self) -> Iterator[sqlite3.Connection]:
        with closing(sqlite3.connect(self.store, timeout=5)) as db, db:
            db.execute("BEGIN IMMEDIATE")
            yield db

    def initialize(self) -> None:
        with closing(sqlite3.connect(self.store)) as db, db:
            db.executescript("""
                CREATE TABLE attempt (id TEXT PRIMARY KEY, handoff BLOB, attachment TEXT);
                CREATE TABLE event (
                    cause INTEGER PRIMARY KEY, attempt TEXT, kind TEXT, detail TEXT,
                    UNIQUE (attempt, kind)
                );
                CREATE TABLE budget (remaining INTEGER NOT NULL CHECK (remaining >= 0));
                INSERT INTO budget VALUES (1);
                CREATE TABLE effect (attempt TEXT PRIMARY KEY, value TEXT NOT NULL);
            """)

    @staticmethod
    def emit(
        db: sqlite3.Connection, inv: str, kind: str, detail: object = None
    ) -> None:
        db.execute(
            "INSERT INTO event (attempt, kind, detail) VALUES (?, ?, ?)",
            (inv, kind, encode(detail)),
        )

    @staticmethod
    def has(db: sqlite3.Connection, inv: str, kind: str) -> bool:
        return (
            db.execute(
                "SELECT 1 FROM event WHERE attempt=? AND kind=?", (inv, kind)
            ).fetchone()
            is not None
        )

    def register(self, inv: str, handoff: bytes = HANDOFF) -> None:
        with self.transaction() as db:
            db.execute(
                "INSERT INTO attempt VALUES (?, ?, ?)",
                (inv, handoff, digest(ATTACHMENT)),
            )
            self.emit(
                db, inv, "retain", {"sha256": digest(handoff), "length": len(handoff)}
            )
            self.emit(
                db,
                inv,
                "intent",
                {
                    "delegate": f"delegation:{inv}",
                    "participant": PRINCIPAL,
                    "origin": "synthetic:owner",
                    "delegator": "synthetic:coordinator",
                    "parent_delegation": "synthetic:base",
                    "parent_invocation": "synthetic:root-1",
                },
            )

    def launch(self, inv: str) -> str:
        with self.transaction() as db:
            if not self.has(db, inv, "intent"):
                return "missing-intent"
            if self.has(db, inv, "launch"):
                return "already-launched"
            self.emit(db, inv, "launch")
            return "launched"

    def acknowledge(
        self, inv: str, sender: str, data: bytes, attachment: bytes | None
    ) -> str:
        with self.transaction() as db:
            if inv != sender:
                return "invocation-mismatch"
            if not self.has(db, inv, "launch"):
                return "launch-unestablished"
            original, pin = db.execute(
                "SELECT handoff, attachment FROM attempt WHERE id=?", (inv,)
            ).fetchone()
            if digest(data) != digest(original):
                return "handoff-mismatch"
            if attachment is None or digest(attachment) != pin:
                return "attachment-unverified"
            if not self.has(db, inv, "ack"):
                self.emit(
                    db,
                    inv,
                    "ack",
                    {
                        "participant": PRINCIPAL,
                        "handoff": digest(data),
                        "attachment": pin,
                        "attachment_disposition": "verified",
                        "strength": "synthetic-verifier-read",
                    },
                )
            return "verified"

    def disposition(self, inv: str, disposition: str) -> str:
        if disposition not in ("accept", "decline"):
            raise ValueError(disposition)
        with self.transaction() as db:
            if not self.has(db, inv, "ack"):
                return "ack-required"
            if self.has(db, inv, "accept") or self.has(db, inv, "decline"):
                return "already-disposed"
            self.emit(db, inv, disposition)
            return disposition

    def issue(
        self, inv: str, issuer: str, remit_case: str, transcript: dict[str, list[str]]
    ) -> str:
        with self.transaction() as db:
            if issuer != "synthetic:issuer":
                return "issuer-not-competent"
            if not self.has(db, inv, "accept"):
                return "acceptance-required"
            if self.has(db, inv, "grant"):
                return "already-issued"
            verdict, receipt = transcript[remit_case][2], transcript[remit_case][4]
            self.emit(
                db,
                inv,
                "judgment",
                {"case": remit_case, "verdict": verdict, "receipt": receipt},
            )
            if (remit_case, verdict) != ("base", "Authorized"):
                return verdict
            self.emit(
                db,
                inv,
                "grant",
                {
                    "issuer": issuer,
                    "holder": PRINCIPAL,
                    "scope": SCOPE,
                    "basis": BASIS,
                    "subdelegable": False,
                },
            )
            return "issued"

    def revoke(self, inv: str) -> None:
        with self.transaction() as db:
            self.emit(db, inv, "revoke", "fixture issuer revoked this grant")

    def current_grant(
        self, db: sqlite3.Connection, inv: str
    ) -> dict[str, object] | None:
        row = db.execute(
            "SELECT detail FROM event WHERE attempt=? AND kind='grant'", (inv,)
        ).fetchone()
        if row is None or self.has(db, inv, "revoke"):
            return None
        grant: dict[str, object] = json.loads(row[0])
        if grant["basis"] != BASIS or grant["holder"] != PRINCIPAL:
            return None
        return grant

    def admit(self, inv: str, scope: tuple[str, str, int]) -> str:
        with self.transaction() as db:
            grant = self.current_grant(db, inv)
            if grant is None:
                return "no-current-grant"
            if list(scope) != grant["scope"]:
                return "scope-denied"
            if self.has(db, inv, "admit"):
                return "already-admitted"
            reservation = db.execute(
                "UPDATE budget SET remaining=remaining-1 WHERE remaining>=1"
            )
            if reservation.rowcount != 1:
                return "budget-denied"
            self.emit(db, inv, "admit", {"reserved": 1, "scope": scope})
            return "admitted"

    def start(self, inv: str) -> str:
        with self.transaction() as db:
            if self.has(db, inv, "start"):
                return "already-started"
            if self.has(db, inv, "revoke"):
                return "revoked"
            if not all(
                (
                    self.current_grant(db, inv),
                    self.has(db, inv, "admit"),
                    self.has(db, inv, "accept"),
                )
            ):
                return "prerequisite-missing"
            self.emit(db, inv, "start")
            return "started"

    def effect(self, inv: str) -> str:
        with self.transaction() as db:
            if not self.has(db, inv, "start") or self.current_grant(db, inv) is None:
                return "effect-not-authorized"
            if self.has(db, inv, "effect"):
                return "effect-already-recorded"
            db.execute(
                "INSERT INTO effect VALUES (?, ?)", (inv, "expected fixture value")
            )
            self.emit(db, inv, "effect", {"operation_id": f"effect:{inv}"})
            return "effect-recorded"

    def finish(self, inv: str, claim: str) -> str:
        with self.transaction() as db:
            if not self.has(db, inv, "start"):
                return "start-required"
            self.emit(
                db, inv, "outcome", {"classification": "reported", "claim": claim}
            )
            return "outcome-recorded"

    def reconcile(self, inv: str) -> dict[str, object]:
        with self.transaction() as db:
            applied = db.execute(
                "SELECT value FROM effect WHERE attempt=?", (inv,)
            ).fetchone()
            return {
                "attempt": inv,
                "launch": self.has(db, inv, "launch"),
                "start": self.has(db, inv, "start"),
                "effect": applied[0] if applied else "unknown",
            }

    def events(self) -> list[dict[str, object]]:
        with self.transaction() as db:
            rows = db.execute("""
                SELECT cause, event.attempt, kind, detail, handoff
                FROM event JOIN attempt ON event.attempt=attempt.id
                ORDER BY cause
            """).fetchall()
        return [
            {
                "id": f"{inv}:{kind}",
                "attempt": inv,
                "handoff": digest(data),
                "cause": cause,
                "kind": kind,
                "actor": ACTORS[kind],
                "detail": json.loads(detail),
                "synthetic": True,
            }
            for cause, inv, kind, detail, data in rows
        ]
