# LeanClient evidence

These reports were produced by the `leanclient` CI job on Ubuntu x86-64.

| Field | Value |
| --- | --- |
| Backend | LeanClient `leansol` v0.19.0 |
| solean | 0.5.0 |
| Adapter | `adapters/leanclient/solean_leansol.py` |
| Baseline | LiteSVM 0.18.2, Agave 4.3.2 |
| Cases | Noop, Vault, HashCheck |
| Result | 3 of 3 pass, 0 divergences, 0 tolerated deltas |
| CI run | https://github.com/AkashJana18/solean/actions/runs/46609501917 |

LeanClient's `leansol run` accepts a program, instruction data, and accounts, and
prints the result, compute units, logs, and account changes. The adapter parses
that output and keeps account state between steps.

## Limits

- LeanClient is Linux x86-64 only. The adapter is tested in Ubuntu CI, not on
  macOS.
- `leansol run` does not print return data, owner changes, or executable changes.
  These cases do not use them.
- Custom error formatting is limited, so these reports cover success paths.
