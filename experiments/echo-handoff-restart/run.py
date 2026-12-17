"""Exercise public Echo host recovery across a killed writer and a fresh reader."""

import hashlib
import json
import re
import select
import subprocess
import sys
from pathlib import Path


def digest(content: bytes) -> str:
    return hashlib.sha256(content).hexdigest()


def run(binary: Path, root: Path) -> None:
    root.mkdir(mode=0o700)
    wal = root / "wal"
    originals = root / "originals"
    recovered = root / "recovered"
    originals.mkdir()
    recovered.mkdir()
    inputs = {
        "instructions": "Record the handoff. λ🙂\r\n".encode(),
        "attachment": b"\x00\xff\x80\x0a\x00\xfe",
    }
    expected = {name: (len(value), digest(value)) for name, value in inputs.items()}
    for name, value in inputs.items():
        (originals / name).write_bytes(value)
    del inputs
    with (
        (root / "writer.log").open("w", encoding="utf-8") as writer_log,
        subprocess.Popen(
            [binary, "write", wal, originals],
            stdout=subprocess.PIPE,
            stderr=writer_log,
            text=True,
        ) as writer,
    ):
        try:
            pipe = writer.stdout
            if pipe is None or not select.select([pipe], [], [], 10)[0]:
                raise RuntimeError("writer did not settle within ten seconds")
            coordinates = pipe.readline().split()
            if len(coordinates) != 3 or not all(
                re.fullmatch(r"[0-9a-f]{64}", item) for item in coordinates
            ):
                raise RuntimeError(f"wrong writer evidence {coordinates}")
            for name in expected:
                (originals / name).unlink()
            originals.rmdir()
        finally:
            writer.kill()
        if writer.wait(timeout=10) != -9:
            raise RuntimeError("writer did not terminate with SIGKILL")
    with (root / "reader.log").open("w", encoding="utf-8") as reader_log:
        subprocess.run(
            [binary, "read", wal, recovered, *coordinates],
            check=True,
            stdout=reader_log,
            stderr=subprocess.STDOUT,
            timeout=10,
        )
    for state in ("applied", "pending"):
        for name, want in expected.items():
            got = (recovered / f"{state}.{name}").read_bytes()
            if (len(got), digest(got)) != want:
                raise RuntimeError(f"recovered {state} {name} did not match")
    if originals.exists():
        raise RuntimeError("originals remained accessible")
    control = root / "over-budget"
    control.mkdir()
    (control / "instructions").write_bytes(b"a" * 4097)
    (control / "attachment").write_bytes(b"x")
    refused = subprocess.run(
        [binary, "write", root / "refused-wal", control],
        check=True,
        capture_output=True,
        text=True,
        timeout=10,
    )
    if (
        refused.stdout.strip()
        != "refused=fixture-member-limit before_echo_ingress=true"
    ):
        raise RuntimeError(refused.stdout)
    if (root / "refused-wal").exists():
        raise RuntimeError("refusal allocated an Echo WAL")
    result = {
        "synthetic": True,
        "writer_exit": -9,
        "originals_absent": True,
        "expected_length_and_sha256": expected,
        "submission_coordinates": dict(
            zip(("applied", "pending", "receipt"), coordinates, strict=True)
        ),
        "recovered_dispositions": ["applied", "pending", "unknown"],
        "size_control": refused.stdout.strip(),
    }
    (root / "result.json").write_text(
        json.dumps(result, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
