#!/usr/bin/env python3
"""A fake `leansol run` used by the adapter unit tests."""

import sys


def main() -> int:
    args = sys.argv[1:]
    if not args or args[0] != "run":
        print("fake leansol: expected run", file=sys.stderr)
        return 2

    path = args[1] if len(args) > 1 else "program.so"
    budget = "200000"
    data = ""
    accounts = []
    index = 2
    while index < len(args):
        if args[index] == "--budget" and index + 1 < len(args):
            budget = args[index + 1]
            index += 2
        elif args[index] == "--data" and index + 1 < len(args):
            data = args[index + 1]
            index += 2
        elif args[index] in ("--account", "--program") and index + 1 < len(args):
            if args[index] == "--account":
                accounts.append(args[index + 1])
            index += 2
        elif args[index] == "--full":
            index += 1
        else:
            index += 2

    print(f"program   {path} · 1 bytes · 1 instructions")
    print("result    success")
    print(f"units     50 of {budget}")
    print("log       hello")
    print(f"log       data {data}")
    for spec in accounts:
        key = spec.split(":", 1)[0]
        print(f"account   {key} lamports 999   data 01   (changed)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
