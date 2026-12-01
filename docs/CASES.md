# Case library

Every case is a TOML file under `cases/`. Each one is designed to be small enough
to debug by hand and specific enough to catch a regression.

## qedsvm-compatible suite

These cases use only programs that qedsvm models directly.

| Case | Program | Steps | What it covers |
| --- | --- | --- | --- |
| `system-transfer.toml` | Builtin System | 1 | Lamport transfer, account creation, fee payer |
| `system-transfer-insufficient.toml` | Builtin System | 1 | A failed transfer with the same account set |
| `counter-increment.toml` | Rust sBPF v3 | 4 | Account data mutation, return data, invalid instruction |
| `qedsvm/lean-counter.toml` | Lean sBPF v3 | 5 | Increment, add, signer rejection, init, invalid instruction |
| `qedsvm/lean-noop.toml` | Lean sBPF v3 | 1 | A program that touches no account |
| `qedsvm/lean-vault.toml` | Lean sBPF v3 | 1 | Signer authorization, vault ownership, lamport transfer |
| `qedsvm/lean-hashcheck.toml` | Lean sBPF v3 | 1 | SHA-256 syscall, Clock sysvar, 40-byte state |

## Agave-only token suite

These cases use the builtin SPL Token or Token-2022 programs. qedsvm does not
dispatch those programs as top-level programs yet, so the cases are compared
against Agave only.

| Case | Program | Steps | What it covers |
| --- | --- | --- | --- |
| `lean-amm.toml` | Lean sBPF v3 | 4 | SPL Token and Token-2022 pool, add, swap, remove |
| `lean-bonding-curve.toml` | Lean sBPF v3 | 3 | Token-2022 mint and burn, virtual reserves |
| `lean-dutch-auction.toml` | Lean sBPF v3 | 2 | Token-2022 NFT, PDA escrow, fixed Clock |
| `lean-lending.toml` | Lean sBPF v3 | 6 | Collateral, LTV borrow, interest, liquidation, repay |
| `percolator-init-dex.toml` | `percolator-lean` core | 1 | PDA vault creation through System and Token CPIs |

## Build-diff cases

These live under `build-diff/` and are run with `solean build-diff`, not the
normal `run` or `corpus` commands.

| Case | Program | Builds | What it covers |
| --- | --- | --- | --- |
| `counter-v0-v3.toml` | Rust counter | v0, v3 | Four transitions compared across sBPF versions |
| `anchor-vault-v0-v3.toml` | Anchor token vault | v0, v3 | Initialize, deposit, PDA-signed withdraw |

## Program provenance

- `programs/counter/counter.so` is the hand-written Rust fixture. Build it with
  `programs/counter/build.sh`. The v0 and v3 pair is built with
  `programs/counter/build-v0-v3.sh`.
- `programs/lean-counter/counter.so` is `Examples.Counter` from `lean-svm` at
  commit `1f8b057`. Build it with `programs/lean-counter/build.sh`.
- `programs/lean-examples/` holds the other seven `lean-svm` examples from the
  same commit. Build them with `programs/lean-examples/build.sh`.
- `programs/percolator/percolator.so` is `Percolator.Program` from
  `percolator-lean` at commit `9431d62`. Build it with
  `programs/percolator/build.sh`.
- `programs/anchor-vault/` is a real Anchor token vault from
  `MidTermDev/lean-Solana-client`, MIT licensed. Build both targets with
  `programs/anchor-vault/build.sh`.

All binaries are checked in with pinned SHA-256 digests so CI does not need a
Solana or Lean toolchain. Rebuilding a fixture requires updating the digest in
the corresponding case, which is deliberate: a stale binary cannot silently
change a test.

## Generated cases

`solean generate` writes `system-transfer` and `system-edge` profiles. Generated
cases are not checked in. They are reproducible from a seed and are intended for
volume, not for reviewing a specific behavior.

## Adding a case

1. Start from the closest existing case.
2. Use named accounts and `signer_seed` only where a signature is required.
3. Pin the program digest.
4. Keep the step count small.
5. Use `clock_slot` only when the program depends on the Clock.
6. Run `cargo run -- validate --case <path>` and then `cargo run -- run`.
