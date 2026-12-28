# Build diff

`solean build-diff` runs the same case against two named builds of the same
program. It is for the sBPF v3 migration: the rebuild is step one, proving the
rebuild behaves the same is step two.

## What it compares

Both builds run on the same Agave-backed LiteSVM instance with the same accounts,
instruction data, and clock. The comparator checks:

- outcome class;
- return data;
- program logs, after runtime framing is removed;
- every watched account's lamports, owner, executable flag, and data;
- compute units, with an explicit tolerance.

## Example

`build-diff/counter-v0-v3.toml` builds the Rust counter twice, once for v0 and
once for v3, and runs four steps:

1. increment;
2. set return data;
3. increment again;
4. send an invalid instruction.

```bash
cargo run -- build-diff \
  --case build-diff/counter-v0-v3.toml \
  --baseline-build v0 \
  --candidate-build v3
```

Result:

```text
baseline build: v0
  counter 4D8Keeg... sha256 1b07148f...
candidate build: v3
  counter 4D8Keeg... sha256 f276f2d3...
steps: 4 executed, 4 compared; accounts watched: 2
verdict: PASS (0 divergences, 4 tolerated delta(s))
```

The two builds agree on outcome, return data, logs, and account state. Compute
units differ by 6 per step, which is expected from the encoding changes. The case
declares `cu_tolerance = 8` so the delta is recorded instead of treated as a
failure.

## Real Anchor vault

`build-diff/anchor-vault-v0-v3.toml` uses a small Anchor token vault with a PDA
state account, an associated token account, an SPL Token deposit signed by the
owner, and a withdraw signed by the vault PDA.

```bash
cargo run -- build-diff \
  --case build-diff/anchor-vault-v0-v3.toml \
  --baseline-build v0 \
  --candidate-build v3
```

Result:

```text
steps: 3 executed, 3 compared; accounts watched: 3
verdict: PASS (0 divergences, 3 tolerated delta(s))
```

Initialize, deposit, and withdraw all succeed on both builds. The CU deltas are
22 for initialize and 14 for each token move. The case declares a 32 CU
tolerance. The program source is from `MidTermDev/lean-Solana-client`, MIT
licensed, and is unchanged. See `programs/anchor-vault/README.md`.

## Case format

A program can declare named builds instead of a single path:

```toml
[[programs]]
name = "counter"
id = "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz"

[[programs.builds]]
name = "v0"
path = "../programs/counter/counter-v0.so"
sha256 = "1b07148f..."

[[programs.builds]]
name = "v3"
path = "../programs/counter/counter-v3.so"
sha256 = "f276f2d3..."
```

Every build has a name, path, and digest. A program cannot mix `builds` with a
top-level `path` or `sha256`.

### Empty optional accounts

Anchor expects the program's own ID in place of every empty optional account. List
it once for each empty slot, in order:

```toml
[[steps.accounts]]
pubkey = "<program id>"

[[steps.accounts]]
pubkey = "<program id>"
```

## Building your program two ways

For a Rust or Anchor program:

```bash
cargo build-sbf --arch v0
cp target/deploy/my_program.so my_program-v0.so

cargo build-sbf --arch v3
cp target/deploy/my_program.so my_program-v3.so
```

Then pin both digests in a build-diff case.

## CU differences are expected

The v0 and v3 encodings are not identical. A small CU delta is normal. Set
`[expect] cu_tolerance` in the case, or pass `--cu-tolerance`. Do not hide a large
delta: a jump in CU can be a real regression or a compute-budget risk.

## How this differs from bytecode diff tools

`sbpf-eye` shows what changed in the compiled bytecode. `solean` shows whether
behavior changed when that bytecode runs. The two are complementary: one explains
the build, the other checks the result.

## Limits

- Both sides run on the same VM. This is a build comparison, not a second-client
  comparison.
- The case must declare the accounts and instructions. It does not generate a
  full test suite for an arbitrary program.
- The suite currently covers a raw counter and one Anchor token vault. More
  programs, especially token and CPI heavy ones, are needed.
- A pass is evidence for the tested inputs, not a proof. See `docs/TRUST.md`.
