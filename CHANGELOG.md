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
- The corpus covers builtin System transfers and two counter fixtures, not the
  full `lean-svm` example set.
