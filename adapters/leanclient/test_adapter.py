#!/usr/bin/env python3
"""Unit tests for the LeanClient process adapter."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ADAPTER = HERE / "solean_leansol.py"
FAKE = HERE / "fake_leansol.py"


class ParserTests(unittest.TestCase):
    def test_parses_success_output(self) -> None:
        sys.path.insert(0, str(HERE))
        import solean_leansol

        text = """\
program   tests/programs/counter.so · 1,256 bytes · 115 instructions
result    success
units     50 of 200,000
log       lean-svm: counter ok
account   counter lamports 1,000,000   data e803000000000000   (changed)
"""
        result, units, logs, accounts = solean_leansol.parse_run_output(text)
        self.assertEqual(result, "success")
        self.assertEqual(units, 50)
        self.assertEqual(logs, ["lean-svm: counter ok"])
        self.assertEqual(accounts, [("counter", 1_000_000, bytes.fromhex("e803000000000000"))])

    def test_maps_standard_errors(self) -> None:
        sys.path.insert(0, str(HERE))
        import solean_leansol

        self.assertEqual(solean_leansol.outcome("success"), {"kind": "success"})
        self.assertEqual(
            solean_leansol.outcome("InvalidInstructionData"),
            {"kind": "vm", "name": "InvalidInstructionData"},
        )
        self.assertEqual(
            solean_leansol.outcome("custom error 601"),
            {"kind": "custom", "code": 601},
        )


class ProtocolTests(unittest.TestCase):
    def test_adapter_round_trip(self) -> None:
        request = {
            "schema_version": 1,
            "case_name": "fake/case",
            "programs": [
                {
                    "name": "fixture",
                    "id": "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz",
                    "builtin": False,
                    "path": "/tmp/fixture.so",
                    "sha256": None,
                }
            ],
            "accounts": [
                {
                    "name": "state",
                    "pubkey": "9xQeWvG816bUx9EPfN7i9qE7f9x9Zk9x9Zk9x9Zk9x9Z",
                    "lamports": 1000,
                    "owner": "11111111111111111111111111111111",
                    "executable": False,
                    "data": "hex:",
                }
            ],
            "payer": "9xQeWvG816bUx9EPfN7i9qE7f9x9Zk9x9Zk9x9Zk9x9Z",
            "steps": [
                {
                    "program_id": "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz",
                    "accounts": [
                        {
                            "pubkey": "9xQeWvG816bUx9EPfN7i9qE7f9x9Zk9x9Zk9x9Zk9x9Z",
                            "is_signer": False,
                            "is_writable": True,
                        }
                    ],
                    "data": "hex:01",
                    "clock_slot": 1,
                }
            ],
        }
        env = dict(os.environ)
        env["LEANSOL_BIN"] = str(FAKE)
        completed = subprocess.run(
            [sys.executable, str(ADAPTER)],
            input=json.dumps(request),
            capture_output=True,
            text=True,
            check=False,
            env=env,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        response = json.loads(completed.stdout)
        self.assertEqual(response["schema_version"], 1)
        step = response["steps"][0]
        self.assertEqual(step["outcome"], {"kind": "success"})
        self.assertEqual(step["compute_units"], 50)
        self.assertIn("hello", step["logs"])
        self.assertIn("data 01", step["logs"])
        self.assertEqual(step["accounts"][0]["lamports"], 999)
        self.assertEqual(step["accounts"][0]["data"], "hex:01")


if __name__ == "__main__":
    unittest.main()
