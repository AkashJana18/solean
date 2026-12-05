# solean

[![CI](https://github.com/AkashJana18/solean/actions/workflows/ci.yml/badge.svg)](https://github.com/AkashJana18/solean/actions/workflows/ci.yml)
[![Nightly corpus](https://github.com/AkashJana18/solean/actions/workflows/nightly.yml/badge.svg)](https://github.com/AkashJana18/solean/actions/workflows/nightly.yml)

Independent differential conformance for Lean-on-Solana artifacts.

`solean` runs the same scenario on two Solana VM implementations and reports every
behavioral difference with a minimized reproduction. The baseline is Agave through
LiteSVM. The candidate can be `qedsvm`, a `lean-svm` runner, or any process that
speaks the versioned backend protocol.

This is the missing release gate for the current wave of Lean tooling on Solana.
Compiler proofs are proofs about a model. They do not prove that the emitted ELF,
the linker, the syscall boundary, or the account model match Agave. `solean` is
how that gap gets measured instead of assumed.

## Status

Version 0.16.0. The differential harness, LiteSVM baseline, process protocol,
generator, shrinker, corpus runner, and reports are working and tested. The
repository includes a Lean 4 counter compiled by `lean-svm` at commit `1f8b057`
and a qedsvm adapter.

All eight `lean-svm` examples are now in the corpus. All eight, plus a direct
SPL Token and Token-2022 transfer case and a twenty-three-operation
`percolator-lean` lifecycle across seven cases, agree between Agave and qedsvm.
The token programs are loaded from pinned ELFs, so both sides run the same
bytes. The remaining differences are 1 to 2 CU per CPI step, covered by explicit
per-case tolerances. See `docs/FINDINGS.md`.

The harness also has a build-diff mode for the sBPF v3 migration: the same case
runs against two named builds of one program on the same VM. The Rust counter
built for v0 and v3 agrees on all four steps, with a 6 CU delta recorded as
tolerated. A real Anchor token vault agrees on initialize, deposit, and
PDA-signed withdraw, with 14 to 22 CU deltas. See `docs/BUILD_DIFF.md`.

LeanClient's `leansol` is now a third backend. Noop, Vault, and HashCheck pass
against Agave in Ubuntu CI through `adapters/leanclient`, and the generated Lean
counter corpus passes there too. Read `SPEC.md` for the contract and the trust
boundary.

## Conformance snapshot

Latest local runs, 2026-12-04:

| Suite | Candidate | Cases | Result |
| --- | --- | --- | --- |
| Pinned corpus | Agave 4.3.2 | 34 | 34 pass |
| qedsvm suite | qedsvm `8988595` | 18 | 18 pass |
| LeanClient suite | `leansol` 0.19.0 | 3 | 3 pass |
| Generated Lean counter | Agave 4.3.2 | 1,000 | 1,000 pass |
| Generated Lean counter | `leansol` 0.19.0 | 250 | 250 pass |

A pass is evidence for the tested inputs, not a proof. The nightly workflow
reruns the generated corpora, the pinned corpus, the qedsvm suite, and both
build diffs.

## Quick start

```bash
cargo build
cargo run -- doctor
cargo run -- validate --case cases/system-transfer.toml
cargo run -- run --case cases/system-transfer.toml \
  --baseline litesvm --candidate litesvm
```

A passing run:

```
solean 0.2.0
case: system/transfer/happy-path (hash 49661ed6...)
baseline: litesvm 0.18.2 (Agave 4.3.2)
candidate: litesvm 0.18.2 (Agave 4.3.2)
steps: 1 executed, 1 compared; accounts watched: 2
verdict: PASS (0 divergences, 0 tolerated delta(s))
```

Detect a divergence with the test-only perturbation backend:

```bash
cargo run -- run --case cases/system-transfer.toml \
  --baseline litesvm --candidate perturb:lamports
```

Exit codes: `0` pass, `1` divergence, `2` configuration, backend, or I/O error.
JSON reports are deterministic and include the trust boundary.

## Commands

| Command | Purpose |
| --- | --- |
| `solean run` | Execute a case on a baseline and a candidate |
| `solean build-diff` | Compare two named builds of one program on one VM |
| `solean corpus` | Execute every case under a directory and summarize |
| `solean validate` | Parse, resolve, hash, and check a case |
| `solean inspect` | Print the exact request a process backend receives |
| `solean generate` | Write seeded cases for a corpus |
| `solean shrink` | Minimize a failing case |
| `solean doctor` | Show available toolchain pieces |

Useful flags:

```bash
--report reports/run.json        # write the JSON report
--format json                    # print the JSON report
--cu-tolerance 5                 # accept a small compute-unit delta
--ignore-logs                    # do not compare program logs
--ignore-cu                      # do not compare compute units
```

## Case format

Cases are TOML and reject unknown fields. Paths are relative to the case file.

```toml
schema_version = 1
name = "system/transfer/happy-path"
payer = "payer"

[[programs]]
name = "system"
id = "11111111111111111111111111111111"
builtin = true

[[accounts]]
name = "payer"
signer_seed = "payer-1"
lamports = 10_000_000_000

[[accounts]]
name = "recipient"
signer_seed = "recipient-1"
lamports = 1_000_000

[[steps]]
program = "system"
data = "hex:0200000000e1f50500000000"

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "recipient"
is_writable = true

[expect]
max_compute_units = 200_000
```

Keypairs are derived as `SHA-256("solean/v1/signer/" || seed)`, so the same case
produces the same addresses on every machine. Program files can be pinned with a
`sha256` digest. Data accepts `hex:`, `base64:`, and `utf8:` prefixes.

See `SPEC.md` section 7 for the full rules.

## Backends

| Spec | Backend |
| --- | --- |
| `litesvm` | Agave through LiteSVM, the behavioral baseline |
| `perturb:<mode>` | Test-only mutation of a LiteSVM run |
| `cmd:<path>` | Out-of-process adapter using the batch protocol |
| `cmd:<path> --candidate-name leanclient` | LeanClient `leansol run`, Linux x86-64 |

The process protocol is one JSON request on stdin and one JSON response on
stdout. It is defined in `SPEC.md` section 8. A wrapper around `qedsvm` or a
`lean-svm` execution runner is a small program, not a fork of this repository.

A working qedsvm adapter lives in `adapters/qedsvm-adapter`. It is built from a
pinned qedsvm checkout because qedsvm is not published as a crate.

Example:

```bash
cargo run -- run --case cases/system-transfer.toml \
  --baseline litesvm \
  --candidate cmd:/path/to/qedsvm-adapter
```

## Build diff for sBPF v3

Rebuilding for v3 is step one. Proving the rebuild behaves the same is step two.
A case can declare two named builds of one program, and `build-diff` runs the
same steps against both on the same VM:

```bash
cargo run -- build-diff \
  --case build-diff/counter-v0-v3.toml \
  --baseline-build v0 \
  --candidate-build v3
```

The report shows both program hashes, every divergence, and tolerated CU deltas.
See `docs/BUILD_DIFF.md`.

## Release gate

Run a whole corpus, keep per-case evidence, and fail CI on the first summary with
a divergence or an error:

```bash
cargo run -- corpus \
  --dir cases/qedsvm \
  --baseline litesvm \
  --candidate cmd:/path/to/qedsvm-adapter \
  --out reports/cases \
  --summary reports/summary.json \
  --html reports/dashboard.html
```

Use `--dir cases` for the full corpus, including the Agave-only token cases.

The aggregate exit code is `0` when every case passes, `1` when at least one case
diverges, and `2` when at least one case cannot be parsed or executed. A broken
case is never silently reported as a behavioral difference.

For a one-command gate over the pinned corpus and both build-diff cases:

```bash
./scripts/qualify.sh
```

Reports land in `target/qualify/`. `.github/workflows/qualify.yml` exposes the
same gate through `workflow_dispatch` and `workflow_call`. The nightly workflow
generates 1,000 Lean counter cases on Agave and 250 against LeanClient, then runs
the pinned corpus and both build diffs. See `docs/QUALIFY.md`.

## What a pass means

A passing run establishes agreement on the tested inputs, the watched accounts,
the outcome class, return data, logs unless ignored, and compute units within
tolerance. It does not establish that Agave is correct, that Lean source matches
the compiled binary, that compiler proofs are sound, or that the corpus covers
the reachable state space. Every JSON report carries this boundary.

## Repository layout

```
src/case.rs              case schema, validation, fixture preparation
src/backend.rs           backend traits and normalized observations
src/backends/litesvm.rs  Agave baseline
src/backends/cmd.rs      out-of-process protocol adapter
src/backends/perturb.rs  test-only divergence injector
src/compare.rs           divergence classification
src/corpus.rs            corpus discovery and aggregate runs
src/report.rs            deterministic JSON and human reports
src/generate.rs          seeded case generator
src/shrink.rs            case minimizer
src/runner.rs            orchestration
src/main.rs              CLI
cases/                   checked-in example cases
programs/counter/        hand-written Rust sBPF v3 fixture
programs/lean-counter/   Lean 4 counter compiled by lean-svm
programs/lean-examples/  Lean 4 Noop, Vault, HashCheck, and token examples
programs/percolator/     percolator-lean fixtures, all 24 operations
programs/matcher/        external PropAMM matcher fixture
programs/token/          pinned SPL Token and Token-2022 ELFs
programs/anchor-vault/   real Anchor token vault fixture
build-diff/              v0 and v3 build pairs
tests/                   end-to-end tests
```

## Documentation

- `SPEC.md`: schema, protocol, comparison semantics, milestones
- `adapters/leanclient/README.md`: the LeanClient third-backend adapter
- `docs/TRUST.md`: what a pass means and what stays trusted
- `docs/CASES.md`: the checked-in corpus and how to add a case
- `docs/BUILD_DIFF.md`: the v0 to v3 build-diff workflow
- `docs/QUALIFY.md`: the release qualification gate and the nightly corpus
- `docs/CONFORMANCE.md`: the consolidated conformance report
- `docs/TRUST_REPORT.md`: the component-by-component trust report
- `docs/FINDINGS.md`: conformance results and the first Agave versus qedsvm run
- `docs/ADAPTERS.md`: how to wrap a VM in the batch protocol
- `docs/GRANT.md`: scoped grant proposal and milestones
- `CONTRIBUTING.md`: setup, checks, and how to report a divergence
- `SECURITY.md`: scope and private reporting

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 scripts/check-dashes.py
```

Install the local git hook with `git config core.hooksPath .githooks`. Read
`AGENTS.md` before changing behavior.

## Why this exists

`lean-svm` shipped on 2026-11-25 with 107 machine-checked compiler theorems and a
warning that it is unaudited and for research only. On 2026-11-29, `lean-svm-jit`
reported all 436 official sBPF tests passing. `qedsvm` provides an independent
Lean model of the VM. `solanalib` provides shared runtime models. sBPF v3 is now
the format required for new deployments and upgrades under SIMD-0500.

The ecosystem has compilers, models, and proofs. It does not have an independent,
reproducible way to compare a compiled artifact's behavior with Agave on inputs
nobody hand picked. That is the gap this project fills.

The `cases/lean-counter.toml` fixture is a small but real example: a Lean 4
counter compiled to sBPF v3 by `lean-svm` at commit `1f8b057`, then executed on
Agave through LiteSVM across increment, add, a rejected signer check, init, and an
unknown instruction.

## Acknowledgements

Built on Agave and LiteSVM, with adapters for qedsvm and Lean tooling from
`lean-svm` and `solanalib`. The Lean counter fixture is compiled from
`lean-svm`, Apache-2.0.

## License

Apache-2.0.
