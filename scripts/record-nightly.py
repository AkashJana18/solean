#!/usr/bin/env python3
"""Aggregate nightly workflow artifacts into docs/status/history.json.

Reads the JSON summaries uploaded by the nightly jobs and appends one dated
entry. Missing files are recorded as absent instead of failing, so a partial
night still lands in the history.
"""

import argparse
import json
import sys
from datetime import datetime, timezone
from pathlib import Path


def summary(path: Path) -> dict | None:
    if not path.is_file():
        return None
    data = json.loads(path.read_text())
    summary = data.get("summary")
    if summary is None:
        verdict = data.get("verdict")
        if verdict is None:
            return None
        return {"passed": bool(verdict.get("passed"))}
    return {
        "passed": summary.get("passed"),
        "total": summary.get("total"),
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("artifacts", type=Path)
    parser.add_argument("history", type=Path)
    args = parser.parse_args()

    entry = {
        "date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "agave_generated": summary(args.artifacts / "nightly-agave" / "agave-generated.json"),
        "pinned": summary(args.artifacts / "nightly-agave" / "pinned.json"),
        "qedsvm": summary(args.artifacts / "nightly-qedsvm" / "qedsvm.json"),
        "leanclient": summary(args.artifacts / "nightly-leanclient" / "leanclient.json"),
        "counter_build_diff": summary(
            args.artifacts / "nightly-agave" / "counter-build-diff.json"
        ),
        "anchor_vault_build_diff": summary(
            args.artifacts / "nightly-agave" / "anchor-vault-build-diff.json"
        ),
    }

    args.history.parent.mkdir(parents=True, exist_ok=True)
    if args.history.is_file():
        history = json.loads(args.history.read_text())
    else:
        history = {"schema_version": 1, "runs": []}
    history["schema_version"] = 1
    runs = history.setdefault("runs", [])
    if runs and runs[-1].get("date", "")[:10] == entry["date"][:10]:
        runs[-1] = entry
    else:
        runs.append(entry)
        runs = runs[-90:]
    history["runs"] = runs
    args.history.write_text(json.dumps(history, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
