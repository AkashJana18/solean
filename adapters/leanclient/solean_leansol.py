#!/usr/bin/env python3
"""solean process-protocol adapter for LeanClient's `leansol run`.

The adapter reads one batch request from stdin, runs one `leansol run` per step,
parses its text output, and writes one batch response. LeanClient is Linux
x86-64 only; run this on Linux, WSL, or a Linux container.

Set LEANSOL_BIN to the path of the leansol binary. The default is `leansol` on
PATH.

Limits:
- `leansol run` does not print return data, owner changes, or executable changes.
  Cases using this adapter must not depend on those.
- Custom program errors are reported as `custom error N`, which LeanClient's own
  formatter may collapse. Use success and standard VM error cases first.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from typing import Any

SCHEMA_VERSION = 1
SYSTEM_PROGRAM = "11111111111111111111111111111111"


def parse_data(value: str) -> bytes:
    if not value:
        return b""
    if value.startswith("hex:"):
        return bytes.fromhex(value[4:])
    if value.startswith("base64:"):
        import base64

        return base64.b64decode(value[7:])
    if value.startswith("utf8:"):
        return value[5:].encode()
    raise ValueError(f"unsupported data prefix: {value[:12]!r}")


def parse_int(value: str) -> int:
    return int(value.replace(",", ""))


def parse_run_output(text: str) -> tuple[str, int | None, list[str], list[tuple[str, int, bytes]]]:
    result: str | None = None
    units: int | None = None
    logs: list[str] = []
    accounts: list[tuple[str, int, bytes]] = []

    for line in text.splitlines():
        line = line.rstrip()
        if not line:
            continue
        if line.startswith("result "):
            result = line[len("result ") :].strip()
        elif line.startswith("units "):
            match = re.match(r"units\s+([\d,]+)\s+of\s+([\d,]+)", line)
            if match:
                units = parse_int(match.group(1))
        elif line.startswith("log "):
            logs.append(line[4:].lstrip())
        elif line.startswith("account "):
            match = re.match(
                r"account\s+(\S+)\s+lamports\s+([\d,]+)\s+data\s+(.*)$", line
            )
            if not match:
                continue
            name, lamports, rest = match.groups()
            if rest.startswith("("):
                data = b""
            else:
                token = rest.split()[0] if rest.split() else ""
                if (
                    token
                    and len(token) % 2 == 0
                    and all(c in "0123456789abcdefABCDEF" for c in token)
                ):
                    data = bytes.fromhex(token)
                else:
                    raise ValueError(
                        f"non-hex account data {token!r} in line {line!r}"
                    )
            accounts.append((name, parse_int(lamports), data))

    if result is None:
        raise ValueError("leansol output has no result line")
    return result, units, logs, accounts


def outcome(result: str) -> dict[str, Any]:
    if result == "success":
        return {"kind": "success"}
    if result.startswith("custom error "):
        try:
            code = int(result.split()[-1]) & 0xFFFFFFFF
            return {"kind": "custom", "code": code}
        except ValueError:
            pass
    return {"kind": "vm", "name": result}


def account_spec(
    pubkey: str,
    account: dict[str, Any],
    is_signer: bool,
    is_writable: bool,
) -> str:
    if account.get("executable"):
        return pubkey
    flags = ("s" if is_signer else "") + ("w" if is_writable else "")
    data = account["data"]
    return (
        f"{pubkey}:{account['owner']}:{account['lamports']}:"
        f"{data.hex()}:{flags}"
    )


def main() -> int:
    leansol = os.environ.get("LEANSOL_BIN", "leansol")
    try:
        request = json.load(sys.stdin)
    except json.JSONDecodeError as exc:
        print(f"solean-leanclient: invalid request JSON: {exc}", file=sys.stderr)
        return 2

    if request.get("schema_version") != SCHEMA_VERSION:
        print(
            f"solean-leanclient: request schema_version "
            f"{request.get('schema_version')} != {SCHEMA_VERSION}",
            file=sys.stderr,
        )
        return 2

    programs = {program["id"]: program for program in request["programs"]}
    state: dict[str, dict[str, Any]] = {}
    for account in request["accounts"]:
        state[account["pubkey"]] = {
            "pubkey": account["pubkey"],
            "owner": account["owner"],
            "lamports": account["lamports"],
            "executable": account["executable"],
            "data": parse_data(account["data"]),
        }

    steps_out: list[dict[str, Any]] = []
    for index, step in enumerate(request["steps"]):
        program_id = step["program_id"]
        program = programs.get(program_id)
        if program is None or program.get("builtin"):
            print(
                f"solean-leanclient: step {index} uses unsupported program "
                f"{program_id}",
                file=sys.stderr,
            )
            return 2

        specs: list[str] = []
        for meta in step["accounts"]:
            account = state.get(meta["pubkey"])
            if account is None:
                account = {
                    "pubkey": meta["pubkey"],
                    "owner": SYSTEM_PROGRAM,
                    "lamports": 0,
                    "executable": False,
                    "data": b"",
                }
            specs.append(
                account_spec(
                    meta["pubkey"],
                    account,
                    meta["is_signer"],
                    meta["is_writable"],
                )
            )

        budget = 200_000
        args = [
            leansol,
            "run",
            program["path"],
            "--data",
            parse_data(step["data"]).hex(),
            "--program-id",
            program_id,
            "--slot",
            str(step.get("clock_slot", 1)),
            "--budget",
            str(budget),
            "--full",
        ]
        for other in request["programs"]:
            if other["builtin"] or other["id"] == program_id:
                continue
            args += ["--program", f"{other['id']}={other['path']}"]
        for spec in specs:
            args += ["--account", spec]

        try:
            completed = subprocess.run(
                args,
                capture_output=True,
                text=True,
                check=False,
            )
        except OSError as exc:
            print(f"solean-leanclient: cannot run {leansol}: {exc}", file=sys.stderr)
            return 2

        if "result " not in completed.stdout:
            print(
                f"solean-leanclient: leansol failed at step {index} "
                f"(exit {completed.returncode}): {completed.stderr.strip()}",
                file=sys.stderr,
            )
            return 2

        try:
            result, units, logs, observed = parse_run_output(completed.stdout)
        except ValueError as exc:
            print(
                f"solean-leanclient: cannot parse step {index}: {exc}",
                file=sys.stderr,
            )
            print(completed.stdout, file=sys.stderr)
            return 2

        for pubkey, lamports, data in observed:
            if pubkey in state:
                state[pubkey]["lamports"] = lamports
                state[pubkey]["data"] = data

        snapshot = []
        for pubkey in sorted(state):
            account = state[pubkey]
            snapshot.append(
                {
                    "pubkey": account["pubkey"],
                    "lamports": account["lamports"],
                    "owner": account["owner"],
                    "executable": account["executable"],
                    "data": "hex:" + account["data"].hex(),
                }
            )

        steps_out.append(
            {
                "outcome": outcome(result),
                "logs": logs,
                "compute_units": units,
                "return_data": "hex:",
                "accounts": snapshot,
            }
        )

    json.dump({"schema_version": SCHEMA_VERSION, "steps": steps_out}, sys.stdout)
    print()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
