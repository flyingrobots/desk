#!/usr/bin/env python3
"""RFC 0015 acceptance examples. Linux fixture only. All authority and history are local mocks."""

import ctypes
import hashlib
import os
import re
import stat
import sys
import tempfile
import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from typing import NamedTuple

A = b"\xef\xbb\xbfpatch = 'upright'\r\n"
B = A.replace(b"upright", b"electric")
C = A.replace(b"upright", b"fretless")
SOURCE, TARGET = "riff.ambyte", "riff-ben.ambyte"
BASE, FORK, EDIT = "songs/riff.ambyte@1", "songs/ben.ambyte@1", "songs/ben.ambyte@2"
LIMIT = 64_000


def digest(data):
    return hashlib.sha256(data).hexdigest()


def checked(data):
    if len(data) > LIMIT:
        raise ValueError("TooLarge")
    data.decode("utf-8")
    return data


def leaf(name):
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,119}", name) or name.endswith("."):
        raise ValueError("InvalidName")
    if re.fullmatch(r"CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9]", name.split(".")[0], re.I):
        raise ValueError("ReservedName")
    return name


# No fallback to replacement when the host or filesystem lacks this operation.
renameat2 = ctypes.CDLL(None, use_errno=True).renameat2
renameat2.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
renameat2.restype = ctypes.c_int
RENAME_NOREPLACE = 1


class Disk:
    """The fixture owns an open handle to a private, disposable directory."""

    def __init__(self, directory):
        self.fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        self.publications = 0

    def read(self, name):
        flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
        with os.fdopen(os.open(leaf(name), flags, dir_fd=self.fd), "rb") as stream:
            before = os.fstat(stream.fileno())
            if not stat.S_ISREG(before.st_mode) or before.st_nlink != 1:
                raise ValueError("UnsupportedSource")
            data = checked(stream.read(LIMIT + 1))
            after = os.fstat(stream.fileno())
            if (before.st_size, before.st_mtime_ns, before.st_ctime_ns) != (
                len(data), after.st_mtime_ns, after.st_ctime_ns
            ):
                raise ValueError("SourceChanged")
            return (before.st_dev, before.st_ino), data

    def stage(self, name, data):
        flags = os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_NOFOLLOW
        with os.fdopen(os.open(name, flags, 0o600, dir_fd=self.fd), "wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        identity, actual = self.read(name)
        if actual != data:
            raise ValueError("StageMismatch")
        return identity

    def publish(self, stage, target):
        self.publications += 1
        if renameat2(self.fd, stage.encode(), self.fd, leaf(target).encode(), RENAME_NOREPLACE):
            error = ctypes.get_errno()
            raise OSError(error, os.strerror(error))


class Request(NamedTuple):
    number: int
    revision: str
    target: str
    sha256: str


def replay(events):
    """Pure fold over the mock event log. No adapter is available here."""
    files, receipts, comparisons = {}, {}, []
    for kind, key, value in events:
        if kind == "revision":
            files[key] = value
        elif kind == "observation":
            comparisons.append((key, value))
        elif kind == "transfer":
            receipts[key] = "OutcomeUnknown" if value == "Released" else value
        else:
            raise ValueError(kind)
    return files, receipts, comparisons


class Host:
    def __init__(self, disk):
        self.disk = disk
        self.events = []
        self.approved = {}
        self.revoked = set()
        self.lock = threading.Lock()

    def capture(self, preview):
        identity, data = self.disk.read(SOURCE)
        if (identity, data) != preview or self.disk.read(SOURCE) != preview:
            raise ValueError("SourceChanged")
        if BASE in replay(self.events)[0]:
            raise ValueError("ProjectAdvanced")
        self.events.append(("revision", BASE, (None, data)))

    def approve(self, revision=EDIT, target=TARGET):
        data = replay(self.events)[0][revision][1]
        req = Request(len(self.approved) + 1, revision, leaf(target), digest(data))
        self.approved[req.number] = req
        return req

    def revoke(self, req):
        with self.lock:
            self.revoked.add(req)

    def record(self, req, state):
        self.events.append(("transfer", req, state))
        return state

    def send(self, req, staged=lambda: None, interrupt=False):
        with self.lock:
            if self.approved.get(req.number) != req:
                raise ValueError("RequestMismatch")
            files, receipts, _ = replay(self.events)
            if req in receipts:
                return receipts[req]
            data = files[req.revision][1]
            if req in self.revoked or digest(data) != req.sha256:
                return self.record(req, "Denied")
            self.record(req, "Intent")
        stage = f"stage-{req.number}.tmp"
        identity = self.disk.stage(stage, data)
        staged()  # Deterministic barrier for revocation and concurrent writers.
        with self.lock:
            if req in self.revoked:
                os.unlink(stage, dir_fd=self.disk.fd)
                return self.record(req, "Revoked")
            self.record(req, "Released")
        if interrupt:
            # Only the adapter dies. The parent retains the released request.
            pid = os.fork()
            if pid == 0:
                try:
                    self.disk.publish(stage, req.target)
                except BaseException:
                    os._exit(1)
                os._exit(77)  # No sync of the directory, readback or receipt.
            if os.waitpid(pid, 0)[1] != 77 << 8:
                raise RuntimeError("Fault injection failed")
            return replay(self.events)[1][req]
        try:
            self.disk.publish(stage, req.target)
        except FileExistsError:
            os.unlink(stage, dir_fd=self.disk.fd)
            return self.record(req, "DestinationOccupied")
        try:
            os.fsync(self.disk.fd)
        except OSError:
            return self.record(req, "PublishedDurabilityUnknown")
        if self.disk.read(req.target) != (identity, data):
            return self.record(req, "ChangedAfterPublish")
        return self.record(req, "Verified")


class Examples(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.disk = Disk(folder.name)
        self.addCleanup(os.close, self.disk.fd)
        self.host = Host(self.disk)

    def external_edit(self, name, data):
        # The simulated editor is the only writer allowed to replace fixture bytes.
        flags = os.O_WRONLY | os.O_CREAT | os.O_TRUNC | os.O_NOFOLLOW
        with os.fdopen(os.open(name, flags, 0o600, dir_fd=self.disk.fd), "wb") as stream:
            stream.write(data)

    def versions(self):
        self.external_edit(SOURCE, A)
        self.host.capture(self.disk.read(SOURCE))
        self.external_edit(SOURCE, B)
        self.host.events.append(("observation", SOURCE, digest(self.disk.read(SOURCE)[1])))
        original = replay(self.host.events)[0][BASE][1]
        self.host.events.extend([("revision", FORK, (BASE, original)), ("revision", EDIT, (FORK, C))])

    def test_approved_revision_and_offline_replay(self):
        self.versions()
        req = self.host.approve()
        self.host.events.append(("revision", "songs/ben.ambyte@3", (EDIT, b"later")))
        self.assertEqual(self.host.send(req), "Verified")
        self.host.revoke(req)
        self.assertEqual(self.host.send(req), "Verified")
        with self.assertRaisesRegex(ValueError, "RequestMismatch"):
            self.host.send(req._replace(target="other.ambyte"))
        self.assertEqual(self.disk.publications, 1)
        self.assertEqual(self.disk.read(SOURCE)[1], B)
        self.assertEqual(self.disk.read(TARGET)[1], C)
        saved = tuple(self.host.events)
        self.doCleanups()  # Close the adapter and remove every fixture file.
        calls = []

        def audit(event, args):
            if offline and (event == "open" or event.startswith("os.")):
                calls.append(event)
                raise AssertionError(event)

        offline = True
        sys.addaudithook(audit)
        try:
            files, receipts, observations = replay(saved)
        finally:
            offline = False
        self.assertEqual(calls, [])
        self.assertEqual(files[BASE], (None, A))
        self.assertEqual(files[FORK], (BASE, A))
        self.assertEqual(files[EDIT], (FORK, C))
        self.assertEqual(receipts, {req: "Verified"})
        self.assertEqual(observations, [(SOURCE, digest(B))])
        print(f"Replay after fixture removal | audited disk calls {len(calls)}")

    def test_crash_after_publication(self):
        self.versions()
        req = self.host.approve()
        self.assertEqual(self.host.send(req, interrupt=True), "OutcomeUnknown")
        self.assertEqual(self.disk.read(TARGET)[1], C)  # Independent fixture observation.
        saved = tuple(self.host.events)
        self.assertEqual(saved[-1], ("transfer", req, "Released"))
        self.assertEqual(self.host.send(req), "OutcomeUnknown")
        os.unlink(TARGET, dir_fd=self.disk.fd)
        self.assertEqual(self.host.send(req), "OutcomeUnknown")
        self.assertEqual(tuple(self.host.events), saved)
        self.assertEqual(os.listdir(self.disk.fd), [SOURCE])

    def test_exact_bytes_and_refusals(self):
        for data in (b"", A, "音楽".encode(), b"x" * LIMIT):
            self.host = Host(self.disk)
            self.external_edit(SOURCE, data)
            self.host.capture(self.disk.read(SOURCE))
            req = self.host.approve(BASE)
            self.assertEqual(self.host.send(req), "Verified")
            self.assertEqual(self.disk.read(TARGET)[1], data)
            os.unlink(TARGET, dir_fd=self.disk.fd)
        self.host = Host(self.disk)
        for data in (b"\xff", b"x" * (LIMIT + 1)):
            self.external_edit(SOURCE, data)
            with self.assertRaises(ValueError):
                self.host.capture(None)
        self.external_edit(SOURCE, A)
        preview = self.disk.read(SOURCE)
        self.external_edit(SOURCE, B)
        with self.assertRaisesRegex(ValueError, "SourceChanged"):
            self.host.capture(preview)
        self.assertEqual(self.host.events, [])

    def test_occupied_even_when_identical(self):
        self.versions()
        for data in (B, C):
            self.external_edit(TARGET, data)
            before = self.disk.read(TARGET)
            self.assertEqual(self.host.send(self.host.approve()), "DestinationOccupied")
            self.assertEqual(self.disk.read(TARGET), before)

    def test_race_two_staged_exports(self):
        self.versions()
        requests = [self.host.approve(BASE), self.host.approve(EDIT)]
        gate = threading.Barrier(2, timeout=5)
        with ThreadPoolExecutor(2) as pool:
            results = list(pool.map(lambda req: self.host.send(req, gate.wait), requests))
        self.assertCountEqual(results, ["Verified", "DestinationOccupied"])
        winner = requests[results.index("Verified")]
        self.assertEqual(digest(self.disk.read(TARGET)[1]), winner.sha256)
        self.assertEqual(self.disk.read(SOURCE)[1], B)
        self.assertCountEqual(os.listdir(self.disk.fd), [SOURCE, TARGET])

    def test_revoke_before_release(self):
        self.versions()
        req = self.host.approve()
        self.assertEqual(self.host.send(req, lambda: self.host.revoke(req)), "Revoked")
        self.assertEqual(self.disk.publications, 0)
        self.assertEqual(os.listdir(self.disk.fd), [SOURCE])
        self.assertEqual(replay(self.host.events)[0][EDIT][1], C)


if __name__ == "__main__":
    for label, data in [("A imported", A), ("B external", B), ("C exported", C)]:
        print(f"{label} | {len(data)} bytes | SHA-256 {digest(data)}")
    result = unittest.TestResult()
    for test in unittest.defaultTestLoader.loadTestsFromTestCase(Examples):
        test.run(result)
        if not result.wasSuccessful():
            for _, detail in result.errors + result.failures:
                print(detail, file=sys.stderr)
            sys.exit(1)
        print("PASS", test.id().split(".")[-1])
    print(f"{result.testsRun} model checks passed")
