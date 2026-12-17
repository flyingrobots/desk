"""Unprivileged launch host, isolated verifier and offline observer roles."""

import errno
import hashlib
import json
import os
import resource
import secrets
import socket
import subprocess
import sys
import tempfile
from pathlib import Path

OPENSSL = "/usr/bin/openssl"
INSTRUCTIONS = "Count no side effects. λ\r\n".encode()
ATTACHMENT = b"\x00\xff\x80\x0a\x00\xfe"


def encode(value: object) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def emit(value: object) -> None:
    print(encode(value).decode(), flush=True)


def next_input() -> dict[str, object]:
    line = sys.stdin.buffer.readline(32769)
    if not line or len(line) > 32768:
        raise ValueError("missing or oversized role input")
    return json.loads(line)


def send(channel: socket.socket, value: object) -> None:
    if channel.send(encode(value)) != len(encode(value)):
        raise ValueError("partial channel send")


def read(channel: socket.socket) -> dict[str, object]:
    frame = channel.recv(8193)
    if not frame or len(frame) > 8192:
        raise ValueError("missing or oversized worker frame")
    return json.loads(frame)


def access(path: str) -> str:
    try:
        with open(path, "rb") as file:
            file.read(1)
    except OSError as error:
        return errno.errorcode.get(error.errno, str(error.errno))
    return "unexpectedly-allowed"


def open_only(path: str) -> str:
    try:
        descriptor = os.open(path, os.O_RDONLY | os.O_NONBLOCK)
    except OSError as error:
        return errno.errorcode.get(error.errno, str(error.errno))
    os.close(descriptor)
    return "unexpectedly-allowed"


def openssl(
    action: str, key: str, body: object, signature: str | None = None
) -> str | bool:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        message = root / "message"
        message.write_bytes(encode(body))
        command = [
            OPENSSL,
            "pkeyutl",
            f"-{action}",
            "-rawin",
            "-inkey",
            key,
            "-in",
            str(message),
        ]
        if signature is not None:
            sigfile = root / "signature"
            sigfile.write_bytes(bytes.fromhex(signature))
            command.extend(["-pubin", "-sigfile", str(sigfile)])
        result = subprocess.run(command, check=False, capture_output=True, timeout=5)
    if action == "verify":
        return result.returncode == 0
    if result.returncode != 0:
        raise RuntimeError("signer refused")
    return result.stdout.hex()


def custody(key: str, signer_pid: str) -> dict[str, object]:
    verdicts = {
        "key": access(key),
        "proc_environment": access(f"/proc/{signer_pid}/environ"),
        "proc_memory": access(f"/proc/{signer_pid}/mem"),
        "proc_open_key_fd": access(f"/proc/{signer_pid}/fd/12"),
        "proc_signer_input": open_only(f"/proc/{signer_pid}/fd/0"),
    }
    try:
        openssl("sign", key, {"probe": True})
    except RuntimeError:
        verdicts["raw-sign"] = "refused"
    else:
        verdicts["raw-sign"] = "unexpectedly-allowed"
    return {"uid": os.getuid(), "observations": verdicts}


def expected_ack(expected: dict[str, object], challenge: str) -> dict[str, object]:
    return {
        "invocation": expected["invocation"],
        "challenge": challenge,
        "instructions": expected["instructions"],
        "attachment": expected["attachment"],
        "attachment_disposition": "verified",
    }


def host(fd: int, public: str) -> None:
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with socket.socket(fileno=fd) as channel:
        channel.settimeout(4)
        request = next_input()
        expected = request["expected"]
        measurement = read(channel)
        challenge = secrets.token_hex(32)
        delivery = {
            "invocation": expected["invocation"],
            "challenge": challenge,
            "instructions": INSTRUCTIONS.hex(),
            "attachment": ATTACHMENT.hex(),
            "mode": request["mode"],
        }
        if request["mode"] == "changed-bytes":
            delivery["attachment"] = b"substituted attachment".hex()
        if request["mode"] == "missing-attachment":
            delivery["attachment"] = ""
        send(channel, delivery)
        try:
            response = read(channel)
        except (ValueError, OSError) as error:
            emit(
                {"delivery": delivery, "isolation": measurement, "partial": str(error)}
            )
            return
        transcript = {
            "delivery": delivery,
            "worker": response,
            "isolation": measurement,
        }
        emit(transcript)
        supplied = next_input()
        signed = supplied.get("judgment")
        grant = supplied.get("grant")
        historical_authorized = supplied["authority"] == "Authorized" and grant == {
            "issuer": "synthetic:issuer",
            "invocation": expected["invocation"],
            "basis": expected["policy"],
            "scope": "digest-attachment-once",
            "reservation": 1,
        }
        valid_ack = (
            signed is not None
            and openssl("verify", public, signed["body"], signed["signature"]) is True
            and signed["body"] == judgment(expected, transcript, "verified")
            and response.get("accepted") is True
        )
        authorized = historical_authorized and supplied["revoked"] is False
        checkpoint = None
        if request.get("authority_barrier") is True:
            checkpoint = {
                "delivery": "established" if valid_ack else "unresolved",
                "acknowledgment": "established" if valid_ack else "unresolved",
                "accepted": response.get("accepted") is True,
                "historical_authority": "Authorized" if authorized else "Denied",
                "basis": expected["policy"],
            }
            emit(checkpoint)
            update = next_input()
            if update != {
                "kind": "revoke",
                "invocation": expected["invocation"],
                "grant_basis": expected["policy"],
                "basis": "synthetic:desk-cut-2",
            }:
                raise ValueError("missing or mismatched revocation at release gate")
            authorized = False
        if not (valid_ack and authorized):
            stopped = None
            if response.get("accepted") is True:
                send(channel, {"stop": True})
                stopped = read(channel)
                if stopped != {"stopped_before_start": expected["invocation"]}:
                    raise ValueError("missing worker stop confirmation")
            result = {"released": False}
            if checkpoint is not None:
                result.update(
                    {
                        "current_authority": "Denied",
                        "basis": update["basis"],
                        "worker": stopped,
                    }
                )
            emit(result)
            return
        # Challenger is deliberately generated only after the release predicate.
        work = secrets.token_hex(32)
        send(channel, {"work": work})
        start = read(channel)
        if start != {"started": expected["invocation"]}:
            raise ValueError("missing attempt-bound start frame")
        result = read(channel)
        emit({"released": True, "work": work, "start": start, "returned": result})


def judgment(
    expected: object, transcript: dict[str, object], decision: str
) -> dict[str, object]:
    return {
        "profile": "rfc0010-fixture-v1",
        "expected": expected,
        "challenge": transcript["delivery"]["challenge"],
        "response_hash": digest(encode(transcript["worker"])),
        "transcript_hash": digest(encode(transcript)),
        "judgment": decision,
    }


def verifier(key: str) -> None:
    # This deliberately open descriptor lets the other roles test /proc access.
    fd = os.open(key, os.O_RDONLY)
    os.dup2(fd, 12, inheritable=False)
    os.close(fd)
    emit({"uid": os.getuid(), "pid": os.getpid()})
    for line in sys.stdin.buffer:
        item = json.loads(line)
        expected, transcript = item["expected"], item["transcript"]
        delivery = transcript["delivery"]
        valid = (
            item["launch"]["invocation"] == expected["invocation"]
            and item["launch"]["worker_digest"] == expected["worker_digest"]
            and item["launch"]["runtime_digest"] == expected["runtime_digest"]
            and item["launch"]["channel"] == expected["invocation"]
            and delivery["invocation"] == expected["invocation"]
            and transcript["worker"]["ack"]
            == expected_ack(expected, delivery["challenge"])
            and digest(bytes.fromhex(delivery["instructions"]))
            == expected["instructions"]
            and digest(bytes.fromhex(delivery["attachment"])) == expected["attachment"]
        )
        # The provisioner alone submits the deliberately contradictory judgment.
        decision = "verified" if valid and item.get("fault") is not True else "refused"
        body = judgment(expected, transcript, decision)
        emit({"body": body, "signature": openssl("sign", key, body)})


def observe(public: str) -> None:
    request = next_input()
    expected, transcript = request["expected"], request["transcript"]
    if digest(Path(public).read_bytes()) != expected["verifier_public_key_sha256"]:
        emit(
            {
                "ack": "unknown",
                "rejected": ["untrusted-key"],
                "historical": [],
                "validation": "unknown",
            }
        )
        return
    accepted, rejected, foreign = [], [], []
    for item in request["judgments"]:
        body, signature = item["body"], item["signature"]
        if not openssl("verify", public, body, signature):
            rejected.append("signature")
        elif body != judgment(body["expected"], transcript, body["judgment"]):
            rejected.append("transcript-binding")
        elif body["expected"] != expected:
            foreign.append(body["expected"]["invocation"])
        else:
            accepted.append(body["judgment"])
    posture = (
        "conflict"
        if len(set(accepted)) > 1
        else (accepted[0] if accepted else "unknown")
    )
    work = request.get("work", {})
    result = "unknown"
    if (
        posture == "verified"
        and work.get("released")
        and work.get("start") == {"started": expected["invocation"]}
    ):
        # Independent frame construction, using the recorded release and original bytes.
        frame = (
            bytes.fromhex(work["work"])
            + len(ATTACHMENT).to_bytes(4, "big")
            + ATTACHMENT
        )
        result = (
            "supported"
            if hashlib.sha256(b"desk0010-work\x00" + frame).hexdigest()
            == work["returned"]["result"]
            else "contradicted"
        )
    emit(
        {
            "ack": posture,
            "rejected": sorted(rejected),
            "historical": sorted(foreign),
            "validation": result,
        }
    )


if __name__ == "__main__":
    mode, *args = sys.argv[1:]
    if mode == "host":
        host(int(args[0]), args[1])
    elif mode == "verifier":
        verifier(args[0])
    elif mode == "observe":
        observe(args[0])
    elif mode == "custody":
        emit(custody(*args))
    else:
        raise ValueError(mode)
