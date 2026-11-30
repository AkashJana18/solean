# Changelog

All notable changes to this project are documented here. The format follows
Keep a Changelog, and the project follows semantic versioning once it reaches
1.0.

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
- `Examples.Noop`, `Examples.Vault`, and `Examples.HashCheck` fixtures from the
  same commit, with pinned hashes and cases.
- Corpus path filter for running a subset such as the Lean cases.
- Fixed Clock sysvar at slot 1 for the Agave baseline, matching qedsvm's Mollusk
  default.
- Blockhash expiry between steps so repeated instructions are distinct
  transactions instead of `AlreadyProcessed`.
- qedsvm adapter source and pinned build script.
- First cross-implementation run: Agave and qedsvm agree on the Lean counter
  across five transitions, including two failure paths, after runtime log
  framing and cumulative payer fees are normalized.
- Four-program Lean corpus pass: Counter, Noop, Vault, and HashCheck all agree
  between Agave and qedsvm.
- CI for formatting, clippy, docs, tests, release build, and prose checks.
- Specification, trust model, adapter guide, grant scope, contribution policy,
  and security policy.

### Known limitations

- The qedsvm adapter is not exercised in CI because the qedsvm build requires a
  Lean toolchain and several minutes.
- Log comparison does not normalize addresses or timestamps.
- Reports are not signed.
- The corpus covers builtin System transfers, four Lean examples, and one Rust
  counter. The token-heavy Lean examples and `percolator-lean` are not covered.
- qedsvm's Rust `Svm` does not dispatch the builtin System program as a top-level
  program, so builtin cases return a backend error with that adapter.
