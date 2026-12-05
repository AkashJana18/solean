# Conformance report

Consolidated evidence from `solean` 0.16.0. A pass is evidence for the tested
inputs, not a proof. The trust boundary at the end of this file applies to every
number in it.

## Versions

| Component | Version |
| --- | --- |
| `solean` | 0.16.0 |
| Baseline VM | LiteSVM 0.18.2, embedding Agave 4.3.2 |
| qedsvm | `898859599c83c436365c10ae1b0802ede014ca5b` |
| `lean-svm` | `1f8b0572a391a258e5c419b3c0f0830b5006d39e` |
| Lean toolchain | `leanprover/lean4:v4.36.0` |
| `percolator-lean` | `9431d6216fa59b9db422c14d8bc6898253835937` |
| LeanClient `leansol` | v0.19.0 |
| Anchor vault reference | Anchor 0.32.1 |
| SPL Token fixtures | Token 3.5.0, Token-2022 11.0.0 |

## Program hashes

| Program | SHA-256 |
| --- | --- |
| `lean-svm` Counter | `3471f8b58586f753fe2cb86d82640a181dece639f337759095d733f160719e7b` |
| `lean-svm` Noop, Vault, HashCheck, Amm, BondingCurve, DutchAuction, Lending | pinned per case under `cases/` |
| `percolator-lean` core | `8b7c53baf8bd2ef3fa0a0a6b6a8b2367d9677fc9b50d0532815840263c55d783` |
| Matcher fixture | `b643c6f61cb3efa5d3e4c50e6949e36ca824b02a5f53b8719d682bc4c9278511` |
| Rust counter v0 / v3 | pinned in `build-diff/counter-v0-v3.toml` |
| Anchor vault v0 / v3 | pinned in `build-diff/anchor-vault-v0-v3.toml` |
| SPL Token ELF | `7b44674b9704fa7640fbebfac68389f338b500b8c2bc29175c27ed66838b5a3c` |
| Token-2022 ELF | `495e9d7680dd555cb126a6a8e5464af5be9b01f02f2cd70634352722d22e3cad` |

## Suite results

| Suite | Candidate | Cases | Passed | Divergences |
| --- | --- | --- | --- | --- |
| Pinned corpus | Agave 4.3.2 | 34 | 34 | 0 |
| qedsvm suite | qedsvm `8988595` | 18 | 18 | 0 |
| LeanClient suite | `leansol` 0.19.0 | 3 | 3 | 0 |
| Generated Lean counter | Agave 4.3.2 | 1,000 | 1,000 | 0 |
| Generated Lean counter | `leansol` 0.19.0 | 250 | 250 | 0 |

The nightly workflow reruns all of these on Ubuntu. The qualification gate
covers the pinned corpus and both build-diff cases.

## qedsvm coverage

All eight `lean-svm` examples pass cross-implementation. The token programs are
loaded from pinned ELFs on both sides, so the comparison is between VMs, not
between loader paths.

The `percolator-lean` instruction set is fully covered: all 24 operations,
including the trade and liquidation engine, insurance, reward and surplus
accounting, the terminal market lifecycle, and the zero-signer CPI-Out
`TradeWithMatcher` against an external matcher fixture.

## Tolerated differences

The only tolerated differences are 1 to 2 compute units per CPI step, declared
per case. They appear on token transfers executed through qedsvm's CPI
accounting. They are evidence of a small accounting difference, not a proof that
either side is wrong.

## Build diff

| Case | Divergences | Tolerated CU deltas |
| --- | --- | --- |
| Rust counter v0 vs v3 | 0 | 6 per step, 4 steps |
| Anchor vault v0 vs v3 | 0 | 22, 14, 14 |

## Divergences found

No behavioral divergence between Agave and qedsvm has been found. Every
difference observed during development was a normalization artifact in the
harness or the adapter, not program behavior:

- log framing and fee adjustments across instruction-level backends;
- low-half exit codes reported as raw exits instead of custom errors;
- zero-lamport accounts reported after the transaction boundary purge;
- the Clock sysvar not applied for `clock_slot`;
- program accounts compared as loader state;
- program accounts not presented as executable to instructions.

Each is fixed, documented in `docs/FINDINGS.md`, and covered by a test or a case.

## Known limits

- The matcher fixture is a trivial conforming matcher. Malicious or complex
  matchers are not exercised.
- Trades fill at the mark price with no spread; execution price clamps and
  spread payments are not covered.
- The LeanClient adapter parses `leansol run` text and cannot compare return
  data, owner changes, or executable changes.
- The corpus covers a small input set per program, not the reachable state
  space.

## Trust boundary

A passing run establishes agreement on the tested inputs, the watched accounts,
the outcome class, return data, program logs after runtime framing is removed
unless ignored, compute units within tolerance, and payer lamports after
cumulative fees are added back. In a build-diff run, agreement is between two
builds on the same VM, not between two independent implementations.

It does not establish that Agave is correct, that Lean source matches the
compiled binary, that compiler proofs are sound, or that the corpus covers the
reachable state space.

## Evidence

- `docs/evidence/qedsvm/token-corpus.json` and `.html`: the 18-case qedsvm suite.
- `docs/evidence/qedsvm/agave-corpus.json` and `.html`: the 34-case Agave corpus.
- `docs/evidence/qedsvm/percolator-*.json`: the individual Percolator cases.
- `docs/evidence/`: build-diff and LeanClient reports.
- `docs/FINDINGS.md`: the write-ups behind each result.
