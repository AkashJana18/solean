# Case library

Every case is a TOML file under `cases/`. Each one is designed to be small enough
to debug by hand and specific enough to catch a regression.

## qedsvm-compatible suite

These cases run on Agave and qedsvm. Token programs are declared as non-builtin
programs with pinned ELFs, so both sides execute the same bytes. The suite lives
under `cases/qedsvm/`.

| Case | Program | Steps | What it covers |
| --- | --- | --- | --- |
| `lean-counter.toml` | Lean sBPF v3 | 5 | Increment, add, signer rejection, init, invalid instruction |
| `lean-noop.toml` | Lean sBPF v3 | 1 | A program that touches no account |
| `lean-vault.toml` | Lean sBPF v3 | 1 | Signer authorization, vault ownership, lamport transfer |
| `lean-hashcheck.toml` | Lean sBPF v3 | 1 | SHA-256 syscall, Clock sysvar, 40-byte state |
| `lean-amm.toml` | Lean sBPF v3 | 4 | SPL Token and Token-2022 pool, add, swap, remove |
| `lean-bonding-curve.toml` | Lean sBPF v3 | 3 | Token-2022 mint and burn, virtual reserves |
| `lean-dutch-auction.toml` | Lean sBPF v3 | 2 | Token-2022 NFT, PDA escrow, fixed Clock |
| `lean-lending.toml` | Lean sBPF v3 | 6 | Collateral, LTV borrow, interest, liquidation, repay |
| `percolator-init-dex.toml` | `percolator-lean` core | 1 | PDA vault creation through System and Token CPIs |
| `percolator-ops.toml` | `percolator-lean` core | 6 | InitDex, fee update, portfolio creation, deposit, and withdraw |
| `percolator-market.toml` | `percolator-lean` core | 8 | InitDex, market creation, oracle updates, and market-admin rotation and burn |
| `percolator-insurance.toml` | `percolator-lean` core | 4 | InitDex, market creation, insurance deposit, and insurance withdrawal |
| `percolator-lifecycle.toml` | `percolator-lean` core | 6 | InitDex, market creation, wind-down, resolution, tombstone, and rent reclaim |
| `percolator-trade.toml` | `percolator-lean` core | 15 | InitDex, market creation, funded portfolios, open 1,000,000, a reward claim, close 500,000, leg refresh, matcher context, wind-down, and force close |
| `percolator-liquidate.toml` | `percolator-lean` core | 21 | InitDex, market creation, trade, a seven-step oracle ramp, mode 0 liquidation, dead-leg clearing, resolution, claim, tombstone, and rent reclaim |
| `percolator-sweep.toml` | `percolator-lean` core | 2 | Seeded Dex surplus swept from the vault to the fee vault |
| `percolator-matcher.toml` | `percolator-lean` core | 8 | `TradeWithMatcher` against an external matcher fixture that fills at the mark price |
| `token-transfers.toml` | SPL Token and Token-2022 | 6 | Successful, insufficient-funds, and owner-mismatch transfers on both token programs |

Run the suite:

```bash
cargo run -- corpus \
  --dir cases/qedsvm \
  --baseline litesvm \
  --candidate cmd:/path/to/qedsvm-adapter
```

The lending case sets `clock_slot` to 1000 and 1100 so interest accrual is
deterministic. The adapter must apply that slot; see `docs/ADAPTERS.md`.

## Reference suite

These cases live at the top level of `cases/` and run on Agave. The token cases
use the native builtin programs, which is the reference behavior for the
qedsvm-compatible variants.

| Case | Program | Steps | What it covers |
| --- | --- | --- | --- |
| `system-transfer.toml` | Builtin System | 1 | Lamport transfer, account creation, fee payer |
| `system-transfer-insufficient.toml` | Builtin System | 1 | A failed transfer with the same account set |
| `counter-increment.toml` | Rust sBPF v3 | 4 | Account data mutation, return data, invalid instruction |
| `lean-amm.toml` | Lean sBPF v3 | 4 | SPL Token and Token-2022 pool, add, swap, remove |
| `lean-bonding-curve.toml` | Lean sBPF v3 | 3 | Token-2022 mint and burn, virtual reserves |
| `lean-dutch-auction.toml` | Lean sBPF v3 | 2 | Token-2022 NFT, PDA escrow, fixed Clock |
| `lean-lending.toml` | Lean sBPF v3 | 6 | Collateral, LTV borrow, interest, liquidation, repay |
| `percolator-init-dex.toml` | `percolator-lean` core | 1 | PDA vault creation through System and Token CPIs |
| `percolator-ops.toml` | `percolator-lean` core | 6 | InitDex, fee update, portfolio creation, deposit, and withdraw |
| `percolator-market.toml` | `percolator-lean` core | 8 | InitDex, market creation, oracle updates, and market-admin rotation and burn |
| `percolator-insurance.toml` | `percolator-lean` core | 4 | InitDex, market creation, insurance deposit, and insurance withdrawal |
| `percolator-lifecycle.toml` | `percolator-lean` core | 6 | InitDex, market creation, wind-down, resolution, tombstone, and rent reclaim |
| `percolator-trade.toml` | `percolator-lean` core | 15 | InitDex, market creation, funded portfolios, open 1,000,000, a reward claim, close 500,000, leg refresh, matcher context, wind-down, and force close |
| `percolator-liquidate.toml` | `percolator-lean` core | 21 | InitDex, market creation, trade, a seven-step oracle ramp, mode 0 liquidation, dead-leg clearing, resolution, claim, tombstone, and rent reclaim |
| `percolator-sweep.toml` | `percolator-lean` core | 2 | Seeded Dex surplus swept from the vault to the fee vault |
| `percolator-matcher.toml` | `percolator-lean` core | 8 | `TradeWithMatcher` against an external matcher fixture that fills at the mark price |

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
- `programs/token/` holds SPL Token 3.5.0 and Token-2022 11.0.0, copied from the
  `litesvm` 0.18.2 test fixtures. See `programs/token/README.md`.
- `programs/anchor-vault/` is a real Anchor token vault from
  `MidTermDev/lean-Solana-client`, MIT licensed. Build both targets with
  `programs/anchor-vault/build.sh`.

All binaries are checked in with pinned SHA-256 digests so CI does not need a
Solana or Lean toolchain. Rebuilding a fixture requires updating the digest in
the corresponding case, which is deliberate: a stale binary cannot silently
change a test.

## Generated cases

`solean generate` writes four profiles:

| Profile | Program | Instruction mix |
| --- | --- | --- |
| `system-transfer` | Builtin System | Valid transfers with varied amounts |
| `system-edge` | Builtin System | Zero, one, and over-balance amounts |
| `counter` | Rust counter | Increment, add, reset, invalid |
| `lean-counter` | Lean counter | Increment, add, reset, invalid, rejected signer |

Generated cases are not checked in. They are reproducible from a seed and are
intended for volume, not for reviewing a specific behavior. The nightly workflow
generates 1,000 Lean counter cases on Agave and 250 against LeanClient.

## Adding a case

1. Start from the closest existing case.
2. Use named accounts and `signer_seed` only where a signature is required.
3. Pin the program digest.
4. Declare every program a step references, including builtins. Declared program
   IDs are excluded from the watch set.
5. Keep the step count small.
6. Use `clock_slot` only when the program depends on the Clock.
7. Run `cargo run -- validate --case <path>` and then `cargo run -- run`.
