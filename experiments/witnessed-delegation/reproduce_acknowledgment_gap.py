"""Preserve the label-only acknowledgment counterexample in the frozen reference."""

import json
from pathlib import Path
from zipfile import ZipFile

from review import validate


def main() -> None:
    archive = Path(__file__).with_name("evidence") / "rfc0008-review.zip"
    with ZipFile(archive) as bundle:
        frozen = json.loads(bundle.read("evidence/run-3/complete.json"))
    original = frozen["events"]
    mutated = [
        {key: value for key, value in event.items() if key != "detail"}
        if event["kind"] == "ack"
        else event
        for event in original
    ]
    if (
        sum(before != after for before, after in zip(original, mutated, strict=True))
        != 1
    ):
        raise RuntimeError("expected exactly one modified acknowledgment")
    result = validate(2, mutated, "complete", "expected fixture value", 1)
    if result["verdict"] != "supported":
        raise RuntimeError(
            f"historical counterexample changed: {result['verdict']!r}; supersede this "
            "fixture with a refusal assertion if introducing a hardened reviewer"
        )
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
