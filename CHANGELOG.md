# Changelog

All notable changes to this project are documented here. The format follows
Keep a Changelog, and the project follows semantic versioning once it reaches
1.0.

## 0.5.0 - 2026-12-01

### Added

- LeanClient's `leansol` as a third backend through
  `adapters/leanclient/solean_leansol.py`.
- A Linux CI job that runs Noop, Vault, and HashCheck against Agave and
  LeanClient, and uploads the reports.
- `--candidate-name` for process backends, so reports say `leanclient` instead
  of `cmd`.
- Evidence under `docs/evidence/leanclient/`.

### Result

Noop, Vault, and HashCheck pass against LeanClient v0.19.0 on Ubuntu x86-64:
3 of 3, 0 divergences, 0 tolerated deltas.

### Known limitations

- LeanClient is Linux x86-64 only, so the adapter is tested in CI rather than on
  macOS.
- `leansol run` prints text, not JSON. The adapter parses its output.
- It does not print return data, owner changes, or executable changes. The
  current cases avoid them.

## 0.4.1 - 2026-12-01

### Added

- A real Anchor token vault build-diff case covering initialize, deposit, and
  PDA-signed withdraw.
- The vault source from `MidTermDev/lean-Solana-client`, MIT licensed, with a
  reproducible two-target build script.
- CI steps that run both build-diff cases on every push.

### Result

The Anchor vault passes on v0 and v3 with identical outcomes, account state,
logs, and event data. Compute units differ by 22 on initialize and 14 on each
token move, covered by a 32 CU tolerance.

## 0.4.0 - 2026-12-01

### Added

- `solean build-diff` for comparing two named builds of the same program on one
  VM.
- Named `[[programs.builds]]` entries in the case format, with a digest per build.
- Build summaries in JSON and human reports, with both program hashes.
- A Rust counter built for sBPF v0 and v3, plus `build-diff/counter-v0-v3.toml`.
- `docs/BUILD_DIFF.md`, including the CU tolerance policy and the distinction
  from `sbpf-eye`.

### Result

The v0 and v3 counter builds agree on outcome, return data, logs, and account
state across four steps. Compute units differ by 6 per step; the case records an
8 CU tolerance and the report shows four tolerated deltas.

### Known limitations

- Build diff runs both builds on the same VM. It is not a second-client
  comparison.
- The case must declare the accounts and instructions. It does not synthesize a
  test suite for an arbitrary program.
- CU deltas across builds are expected and need an explicit tolerance.

## 0.3.0 - 2026-12-01

### Added

- All eight `lean-svm` examples now have pinned cases. Counter, Noop, Vault, and
  HashCheck live under `cases/qedsvm`; Amm, BondingCurve, DutchAuction, and
  Lending live at the top level.
- `percolator-lean` `InitDex` case with a 92 KB sBPF v3 fixture.
- Per-step `clock_slot` in the case format, used by the Lending case.
- `--verbose` run output with per-step outcomes and logs.
- Agave-only corpus reports for the eight examples and the Percolator case.

### Fixed

- qedsvm-compatible cases moved to `cases/qedsvm` so a qedsvm run does not pick
  up token-heavy cases that need SPL Token or Token-2022 builtins.
- The qedsvm adapter accepts the optional `clock_slot` field.

### Known limitations

- qedsvm's Rust `Svm` does not dispatch the builtin System, SPL Token, or
  Token-2022 programs as top-level programs. Amm, BondingCurve, DutchAuction,
  Lending, and Percolator `InitDex` are Agave-only.
- The Percolator case covers `InitDex` only. The core program exposes 24 ops.

## 0.2.0 - 2026-12-01

### Added

- `Examples.Noop`, `Examples.Vault`, and `Examples.HashCheck` fixtures from
  `lean-svm` commit `1f8b057`, with pinned hashes and cases.
- Corpus path filter for running a subset such as the Lean cases.
- Four-program Lean corpus pass: Counter, Noop, Vault, and HashCheck all agree
  between Agave and qedsvm.
- Archived corpus report at `docs/evidence/lean-corpus-qedsvm.json`.

### Fixed

- Pinned the Agave baseline Clock sysvar to slot 1, matching qedsvm's
  Mollusk-derived default. `HashCheck` exposed the mismatch.
- Advanced the blockhash between steps so repeated instructions are distinct
  transactions instead of `AlreadyProcessed`. The Rust counter exposed the
  duplicate signature.

### Changed

- Scoped the grant proposal to milestone 1 only and removed the 12-week total.
- Documented the qedsvm coverage gap for top-level builtin System programs.

## 0.1.0 - 2026-12-01

### Added

- Versioned TOML case format with strict unknown-field rejection, deterministic
  signer derivation, program hash pinning, and a watch set.
- Agave baseline through LiteSVM, with normalized outcomes, logs, return data,
  compute units, and account snapshots.
- Out-of-process batch protocol for qedsvm and other VM adapters.
- Divergence classification for outcomes, logs, compute units, return data, and
  watched accounts, including first-differing-byte detail.
- Deterministic JSON and human reports with an explicit trust boundary.
- Compute-unit budget enforcement from the case expectations.
- Seeded generator for System transfer and edge cases.
- Case shrinker that removes unused steps, accounts, and programs.
- Corpus runner with per-case reports and exit codes for pass, divergence, and
  infrastructure error.
- Toolchain doctor for Lean, Solana, qedsvm, and the local build.
- Hand-written Rust sBPF v3 counter fixture.
- Lean 4 counter fixture compiled by `lean-svm` at commit `1f8b057` on Lean
  4.36.0, exercised across five transitions on Agave.
- qedsvm adapter source and pinned build script.
- First cross-implementation run: Agave and qedsvm agree on the Lean counter
  across five transitions, including two failure paths, after runtime log
  framing and cumulative payer fees are normalized.
- CI for formatting, clippy, docs, tests, release build, and prose checks.
- Specification, trust model, adapter guide, grant scope, contribution policy,
  and security policy.

### Known limitations

- The qedsvm adapter is not exercised in CI because the qedsvm build requires a
  Lean toolchain and several minutes.
- Log comparison does not normalize addresses or timestamps.
- Reports are not signed.
- The corpus is small and does not cover the full `lean-svm` example set.
