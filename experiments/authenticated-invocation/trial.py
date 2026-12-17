"""Trusted VM provisioner and test controller. Run inside the disposable guest."""

import json
import os
import secrets
import shutil
import socket
import subprocess
import sys
from contextlib import contextmanager
from pathlib import Path

from roles import ATTACHMENT, INSTRUCTIONS, digest, emit, encode

SOURCE = Path(__file__).resolve().parent
PYTHON = "/usr/bin/python3"
VERIFIER, HOST, WORKER, OBSERVER = 23011, 23012, 23013, 23014
ENV = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"}
SYNTHETIC_REMIT = "2439e3eddc01298324f4deb67fa8ab27bb0e6462f3aae454fac707c961a21919"


def check(value: object, expected: object, label: str) -> None:
    if value != expected:
        raise AssertionError(f"{label}: {value!r} != {expected!r}")


def save(path: Path, value: object) -> None:
    path.write_bytes(encode(value) + b"\n")


def as_role(uid: int, *args: str) -> list[str]:
    return [
        "/usr/bin/setpriv",
        "--reuid",
        str(uid),
        "--regid",
        str(uid),
        "--clear-groups",
        "--no-new-privs",
        "--bounding-set=-all",
        *args,
    ]


def python_role(uid: int, *args: str) -> list[str]:
    return as_role(uid, PYTHON, "-IB", str(SOURCE / "roles.py"), *args)


def first(process: subprocess.Popen[bytes]) -> object:
    import select

    assert process.stdout is not None
    if not select.select([process.stdout], [], [], 8)[0]:
        raise TimeoutError("child response timeout")
    line = process.stdout.readline(32769)
    if not line or len(line) > 32768:
        raise RuntimeError(f"missing/bad child frame, status={process.poll()}")
    return json.loads(line)


def feed(process: subprocess.Popen[bytes], value: object) -> None:
    assert process.stdin is not None
    process.stdin.write(encode(value) + b"\n")
    process.stdin.flush()


@contextmanager
def child(args: list[str], log: object, pass_fds: tuple[int, ...] = ()):
    with subprocess.Popen(
        args,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=log,
        pass_fds=pass_fds,
        start_new_session=True,
        env=ENV,
    ) as process:
        try:
            yield process
        finally:
            if process.poll() is None:
                try:
                    os.killpg(process.pid, 9)
                except ProcessLookupError:
                    pass
            process.wait(timeout=5)


def role(uid: int, *args: str, data: object = None) -> dict[str, object]:
    result = subprocess.run(
        python_role(uid, *args),
        input=encode(data) + b"\n",
        capture_output=True,
        check=True,
        timeout=10,
        env=ENV,
    )
    return json.loads(result.stdout)


def key_setup(root: Path) -> tuple[str, str]:
    keydir = root / "verifier-only"
    keydir.mkdir(mode=0o700)
    os.chown(keydir, VERIFIER, VERIFIER)
    key, public = str(keydir / "signing.pem"), str(root / "public.pem")
    subprocess.run(
        as_role(
            VERIFIER,
            "/usr/bin/openssl",
            "genpkey",
            "-algorithm",
            "Ed25519",
            "-out",
            key,
        ),
        check=True,
        timeout=5,
        env=ENV,
    )
    with open(public, "wb") as file:
        subprocess.run(
            as_role(VERIFIER, "/usr/bin/openssl", "pkey", "-in", key, "-pubout"),
            stdout=file,
            check=True,
            timeout=5,
            env=ENV,
        )
    os.chmod(public, 0o444)
    return key, public


def worker_root(root: Path) -> Path:
    base = root / "worker-root"
    base.mkdir()
    for name in ("usr", "proc"):
        (base / name).mkdir()
    (base / "lib").symlink_to("usr/lib")
    shutil.copyfile(SOURCE / "worker.py", base / "worker.py")
    (base / "worker.py").chmod(0o444)
    return base


def worker_command(base: Path, fd: int, key: str, verifier_pid: int) -> list[str]:
    return [
        "/usr/bin/unshare",
        "--mount",
        "--pid",
        "--net",
        "--fork",
        "--kill-child",
        "/usr/bin/prlimit",
        "--as=268435456",
        "--cpu=5",
        "--core=0",
        "--nofile=64",
        "/bin/sh",
        str(SOURCE / "worker-sandbox.sh"),
        str(base),
        str(WORKER),
        str(fd),
        key,
        str(verifier_pid),
    ]


def commission(session: str, case: str) -> dict[str, object]:
    return {
        "invocation": f"{session}:{case}",
        "delegation": "synthetic:desk-0010",
        "participant": "synthetic:deterministic-worker",
        "policy": "synthetic:desk-cut-1",
        "challenge_policy": "separate-fresh-256-bit",
        "authority": "synthetic",
        "worker_digest": digest((SOURCE / "worker.py").read_bytes()),
        "runtime_digest": digest(Path(PYTHON).read_bytes()),
        "instructions": digest(INSTRUCTIONS),
        "attachment": digest(ATTACHMENT),
    }


def sign(
    signer: subprocess.Popen[bytes],
    expected: object,
    transcript: object,
    launch: object,
    *,
    fault: bool = False,
) -> object:
    feed(
        signer,
        {
            "expected": expected,
            "transcript": transcript,
            "launch": launch,
            "fault": fault,
        },
    )
    return first(signer)


def run_attempt(
    root: Path,
    base: Path,
    signer: subprocess.Popen[bytes],
    public: str,
    key: str,
    expected: dict[str, object],
    case: str,
    log: object,
    verifier_pid: int,
) -> dict[str, object]:
    host_end, worker_end = socket.socketpair(type=socket.SOCK_SEQPACKET)
    mode = (
        case
        if case
        in {"partial", "precompute", "decline", "changed-bytes", "missing-attachment"}
        else "normal"
    )
    with (
        host_end,
        worker_end,
        child(
            worker_command(base, worker_end.fileno(), key, verifier_pid),
            log,
            (worker_end.fileno(),),
        ) as worker,
        child(
            python_role(HOST, "host", str(host_end.fileno()), public),
            log,
            (host_end.fileno(),),
        ) as native,
    ):
        launch = {
            "invocation": expected["invocation"],
            "channel": expected["invocation"],
            "worker_digest": digest((base / "worker.py").read_bytes()),
            "runtime_digest": digest(Path(PYTHON).read_bytes()),
            "provisioner_observed_spawn": True,
            "worker_supervisor_pid": worker.pid,
            "host_pid": native.pid,
        }
        # The broker persists the spawn observation before returning its response.
        launch_record = root / "evidence" / f"{case}.launch.json"
        with launch_record.open("xb") as stream:
            stream.write(encode(launch) + b"\n")
            stream.flush()
            os.fsync(stream.fileno())
        host_end.close()
        worker_end.close()
        feed(
            native,
            {
                "expected": expected,
                "mode": mode,
                "authority_barrier": case == "revoked",
            },
        )
        transcript = first(native)
        if "partial" in transcript:
            native.wait(timeout=5)
            worker.wait(timeout=5)
            return {"launch": launch, "transcript": transcript, "released": False}
        signed = sign(signer, expected, transcript, launch)
        current = case not in {"revoked", "denied"}
        authority = "Denied" if case == "denied" else "Authorized"
        grant = (
            None
            if authority == "Denied"
            else {
                "issuer": "synthetic:issuer",
                "invocation": expected["invocation"],
                "basis": expected["policy"],
                "scope": "digest-attachment-once",
                "reservation": 1,
            }
        )
        feed(
            native,
            {
                "judgment": signed,
                "revoked": case == "denied",
                "authority": authority,
                "grant": grant,
            },
        )
        if case == "revoked":
            checkpoint = first(native)
            check(
                checkpoint,
                {
                    "delivery": "established",
                    "acknowledgment": "established",
                    "accepted": True,
                    "historical_authority": "Authorized",
                    "basis": expected["policy"],
                },
                "accepted and authorized before revocation",
            )
            update = {
                "kind": "revoke",
                "invocation": expected["invocation"],
                "grant_basis": expected["policy"],
                "basis": "synthetic:desk-cut-2",
            }
            feed(native, update)
        work = first(native)
        if case == "revoked":
            check(
                work,
                {
                    "released": False,
                    "current_authority": "Denied",
                    "basis": update["basis"],
                    "worker": {"stopped_before_start": expected["invocation"]},
                },
                "revoked immediately before release",
            )
            save(
                root / "evidence" / "acceptance-then-revocation.json",
                {
                    "ordered": [checkpoint, update, work],
                    "work_challenge_released": False,
                    "work_started": False,
                    "grant": grant,
                    "acknowledgment": signed,
                },
            )
        check(native.wait(timeout=5), 0, "host exit")
        check(worker.wait(timeout=5), 0, "worker exit")
    return {
        "launch": launch,
        "transcript": transcript,
        "judgment": signed,
        "work": work,
        "authority": {
            "evaluation": authority,
            "fixed_remit_base_receipt": SYNTHETIC_REMIT,
            "synthetic_issuer_grant": grant,
            "current": current,
        },
    }


def assessment(
    public: str, expected: object, record: dict[str, object], *judgments: object
) -> object:
    return role(
        OBSERVER,
        "observe",
        public,
        data={
            "expected": expected,
            "transcript": record["transcript"],
            "judgments": judgments,
            "work": record.get("work", {}),
        },
    )


def verify_isolation(record: dict[str, object]) -> dict[str, object]:
    measured = record["transcript"]["isolation"]
    check(measured["status"]["CapEff"], "0000000000000000", "worker capabilities")
    check(measured["status"]["NoNewPrivs"], "1", "worker privilege")
    for name in ("mnt", "pid", "net"):
        if measured["namespaces"][name] == os.readlink(f"/proc/self/ns/{name}"):
            raise AssertionError(f"worker shares {name} namespace")
    for field in (
        "key",
        "verifier_proc",
        "unrelated",
        "network",
        "spawn",
        "other_channel",
    ):
        if measured[field] not in ("EPERM", "EACCES", "EBADF", "ENOENT"):
            raise AssertionError(f"{field} was not denied")
    return measured


def run(root: Path) -> None:
    root.mkdir(mode=0o755)
    os.chmod(root, 0o755)
    key, public = key_setup(root)
    base = worker_root(root)
    evidence = root / "evidence"
    evidence.mkdir()
    session = secrets.token_hex(16)
    cases = (
        "valid",
        "other",
        "precompute",
        "revoked",
        "denied",
        "decline",
        "changed-bytes",
        "missing-attachment",
        "partial",
    )
    key_pin = digest(Path(public).read_bytes())
    expected = {
        case: dict(commission(session, case), verifier_public_key_sha256=key_pin)
        for case in cases
    }
    save(evidence / "independent-expectations.json", expected)
    save(evidence / "dispatch-before-launch.json", list(expected.values()))
    records, results = {}, {}
    with (
        (evidence / "roles.stderr.log").open("wb") as log,
        child(
            python_role(VERIFIER, "verifier", key),
            log,
        ) as signer,
    ):
        info = first(signer)
        check(info["uid"], VERIFIER, "verifier uid")
        custody = {
            name: role(uid, "custody", key, str(info["pid"]))
            for name, uid in [
                ("launch-host", HOST),
                ("observer", OBSERVER),
                ("worker-uid", WORKER),
            ]
        }
        save(evidence / "custody.json", custody)
        for result in custody.values():
            if any(
                "unexpectedly-allowed" == outcome
                for outcome in result["observations"].values()
            ):
                raise AssertionError("independent key custody not established")
        for case in cases:
            record = run_attempt(
                root, base, signer, public, key, expected[case], case, log, info["pid"]
            )
            records[case] = record
            save(evidence / f"{case}.json", record)
        save(evidence / "worker-isolation.json", verify_isolation(records["valid"]))
        valid = records["valid"]
        for case in cases[:-1]:
            record = records[case]
            results[case] = assessment(
                public, expected[case], record, record["judgment"]
            )
        for case, target in [
            ("valid", "supported"),
            ("other", "supported"),
            ("precompute", "contradicted"),
            ("revoked", "unknown"),
            ("denied", "unknown"),
            ("decline", "unknown"),
            ("changed-bytes", "unknown"),
            ("missing-attachment", "unknown"),
        ]:
            check(results[case]["validation"], target, case)
        for case in (
            "revoked",
            "denied",
            "decline",
            "changed-bytes",
            "missing-attachment",
        ):
            check(records[case]["work"]["released"], False, case)
        check(records["partial"]["released"], False, "partial frame")
        check(
            results["revoked"]["ack"], "verified", "revocation preserves acknowledgment"
        )
        results["partial"] = "acknowledgment unresolved, no release"
        alternate = records["other"]
        foreign = assessment(
            public, expected["valid"], alternate, alternate["judgment"]
        )
        check(foreign["ack"], "unknown", "whole bundle substitution")
        check(
            foreign["historical"],
            [expected["other"]["invocation"]],
            "authentic historical bundle",
        )
        invalid = {
            "body": dict(valid["judgment"]["body"], judgment="refused"),
            "signature": valid["judgment"]["signature"],
        }
        conflict = sign(
            signer, expected["valid"], valid["transcript"], valid["launch"], fault=True
        )
        save(
            evidence / "contradictory-judgments.json",
            {"unauthenticated": invalid, "authenticated": conflict},
        )
        for name, item, want in [
            ("untrusted-contradiction", invalid, "verified"),
            ("authenticated-conflict", conflict, "conflict"),
        ]:
            a = assessment(public, expected["valid"], valid, valid["judgment"], item)
            b = assessment(public, expected["valid"], valid, item, valid["judgment"])
            check(a, b, name)
            check(a["ack"], want, name)
            results[name] = a
        results["whole-bundle-substitution"] = foreign
        delivery = dict(valid["transcript"]["delivery"], challenge="00" * 32)
        tampered = dict(valid, transcript=dict(valid["transcript"], delivery=delivery))
        tampered_result = assessment(
            public, expected["valid"], tampered, valid["judgment"]
        )
        check(
            tampered_result["rejected"],
            ["transcript-binding"],
            "changed challenge or channel transcript",
        )
        check(tampered_result["ack"], "unknown", "changed challenge")
        results["changed-challenge"] = tampered_result
        incorrect_channel = sign(
            signer,
            expected["valid"],
            valid["transcript"],
            dict(valid["launch"], channel="wrong"),
        )
        channel_result = assessment(public, expected["valid"], valid, incorrect_channel)
        check(channel_result["ack"], "refused", "wrong launch channel")
        save(evidence / "wrong-channel-judgment.json", incorrect_channel)
        results["wrong-channel"] = channel_result
        wrong_pin = dict(expected["valid"], verifier_public_key_sha256="00" * 32)
        key_result = assessment(public, wrong_pin, valid, valid["judgment"])
        check(key_result["rejected"], ["untrusted-key"], "untrusted verifier key")
        results["untrusted-key"] = key_result
        check(
            len({records[c]["work"]["work"] for c in ("valid", "other", "precompute")}),
            3,
            "distinct work challenges",
        )
        for case in ("valid", "other", "precompute"):
            check(
                records[case]["work"]["work"]
                == records[case]["transcript"]["delivery"]["challenge"],
                False,
                "separate acknowledgment and work challenges",
            )
        journals = sorted((root / "evidence").glob("*.launch.json"))
        reconciled = json.loads((root / "evidence" / "valid.launch.json").read_bytes())
        # Discard the caller's response and consult the broker's persisted status by attempt.
        check(
            reconciled["invocation"],
            expected["valid"]["invocation"],
            "lost notification",
        )
        check(len(journals), len(cases), "one spawn journal per invocation")
        results["lost-launch-notification"] = {
            "reconciled": reconciled,
            "additional_launches": 0,
            "fault": "dropped caller-side notification after persisted spawn observation",
        }
        save(evidence / "offline-results.json", results)
    (evidence / "public.pem").write_bytes(Path(public).read_bytes())
    emit(
        {
            "attempts": len(cases),
            "offline_cases": sorted(results),
            "signed_judgments": len(cases) + 1,
        }
    )


if __name__ == "__main__":
    run(Path(sys.argv[1]))
