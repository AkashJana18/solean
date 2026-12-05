# qedsvm adapter

Builds the out-of-process qedsvm adapter used by `solean`.

`qedsvm` is a Lean 4 reference SVM from QEDGen. It is not published on crates.io
and its Rust crate lives inside a Lake workspace, so the adapter is built from a
pinned checkout rather than as a dependency of the main crate.

## Requirements

- `elan` and a Lean toolchain
- `cargo`
- network access for the first build
- several minutes and a few gigabytes for the qedsvm build

## Build

```bash
./install.sh
```

The script pins qedsvm to `898859599c83c436365c10ae1b0802ede014ca5b`, checks it
out under `${TMPDIR:-/tmp}/solean-qedsvm`, runs `lake build`, copies this adapter
next to it, and builds the adapter. It prints the resulting binary path.

Override the checkout location with `QEDSVM_DIR` and the revision with
`QEDSVM_REV`.

## Run

```bash
./run-example.sh
```

Or point `solean` at the adapter directly:

```bash
cargo run -- run \
  --case cases/lean-counter.toml \
  --baseline litesvm \
  --candidate cmd:/path/to/solean-qedsvm-adapter
```

The adapter implements `docs/ADAPTERS.md`. It registers non-builtin programs,
seeds the declared accounts, executes each step through `qedsvm::Svm`, updates
the account map from `resulting_accounts`, and snapshots every request account
that exists. It applies a step's `clock_slot` by rebuilding the VM with the
pinned default sysvars and the requested Clock slot, and it presents registered
program accounts as executable when a step passes one to an instruction.

## Limits

- qedsvm execution is not a proof. It runs one input on a Lean model.
- qedsvm's coverage is path and feature scoped. An `SvmError` becomes a backend
  error, not a behavioral divergence.
- Builtin programs are passed through to qedsvm's native models. If a builtin is
  not modeled, the adapter fails closed. SPL Token and Token-2022 are loaded from
  ELFs as non-builtin programs instead.
- The adapter reports qedsvm's own compute-unit accounting. A CU difference
  against Agave is evidence, not automatically a bug in either implementation.
- The sysvar defaults are pinned to the qedsvm revision in `install.sh`. A
  different revision needs a matching sysvar buffer check.
