"""Retain signed evidence in native Echo and verify the cold read offline."""

import json
import subprocess
import sys
from pathlib import Path

from roles import digest, encode

CASES = (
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


def load(file: Path) -> object:
    return json.loads(file.read_bytes())


def retain_and_read(binary: Path, evidence: Path, out: Path) -> None:
    out.mkdir(mode=0o700)
    originals, recovered, wal = (
        out / name for name in ("originals", "recovered", "wal")
    )
    originals.mkdir()
    recovered.mkdir()
    manifest = {}
    for index, case in enumerate(CASES):
        source = evidence / f"{case}.json"
        name = f"{index:03}.json"
        raw = source.read_bytes()
        (originals / name).write_bytes(raw)
        manifest[name] = {"case": case, "sha256": digest(raw), "length": len(raw)}
    coords = out / "coordinates.txt"
    with coords.open("wb") as stream:
        subprocess.run(
            [binary, "retain", wal, originals], stdout=stream, check=True, timeout=30
        )
    for member in originals.iterdir():
        member.unlink()
    originals.rmdir()
    with (out / "reader.log").open("wb") as stream:
        subprocess.run(
            [binary, "recover", wal, coords, recovered],
            stdout=stream,
            stderr=subprocess.STDOUT,
            check=True,
            timeout=30,
        )
    for name, known in manifest.items():
        raw = (recovered / name).read_bytes()
        if (len(raw), digest(raw)) != (known["length"], known["sha256"]):
            raise AssertionError(f"wrong material for {name}")
    (out / "manifest.json").write_bytes(encode(manifest) + b"\n")
    print(f"{len(manifest)} exact records and original causal receipts recovered")


def offline(public: Path, expectations: Path, recovered: Path) -> None:
    expectations_by_case = load(expectations)
    results = {}
    roles = Path(__file__).with_name("roles.py")
    for index, case in enumerate(CASES):
        record = load(recovered / f"{index:03}.json")
        if case == "partial":
            if record["released"] is not False or "partial" not in record["transcript"]:
                raise AssertionError("partial frame was promoted")
            results[case] = "acknowledgment unresolved, no release"
            continue
        payload = {
            "expected": expectations_by_case[case],
            "transcript": record["transcript"],
            "judgments": [record["judgment"]],
            "work": record["work"],
        }
        result = subprocess.run(
            [sys.executable, "-IB", roles, "observe", public],
            input=encode(payload) + b"\n",
            capture_output=True,
            check=True,
            timeout=10,
        )
        results[case] = json.loads(result.stdout)
    print(json.dumps(results, sort_keys=True))


if __name__ == "__main__":
    mode, first, second, third = sys.argv[1:]
    if mode == "echo":
        retain_and_read(Path(first), Path(second), Path(third))
    elif mode == "offline":
        offline(Path(first), Path(second), Path(third))
    else:
        raise ValueError(mode)
