#!/usr/bin/env python3
"""Fail if any tracked text file contains a banned dash code point."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

BANNED = {
    0x2014: "em dash",
    0x2013: "en dash",
    0x2012: "figure dash",
    0x2015: "horizontal bar",
    0x2212: "minus sign",
    0x2010: "hyphen",
    0x2011: "non-breaking hyphen",
}


def tracked_files() -> list[Path]:
    result = subprocess.run(
        ["git", "ls-files", "-z"],
        check=True,
        capture_output=True,
    )
    return [Path(p) for p in result.stdout.decode().split("\0") if p]


def main() -> int:
    failures = 0
    for path in tracked_files():
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        hits = [(char, line) for line, line in enumerate(text.splitlines(), 1) for char in line if ord(char) in BANNED]
        if hits:
            failures += 1
            print(f"{path}:")
            for char, line in hits[:10]:
                print(f"  line {line}: {BANNED[ord(char)]} U+{ord(char):04X}")
    if failures:
        print(f"\n{failures} file(s) contain banned dash characters.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
