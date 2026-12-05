# Findings

This file records conformance runs that produced a result worth keeping. A
finding is evidence for the tested inputs, not a proof.

## 2026-12-01: Lean counter, Agave versus qedsvm

**Verdict: PASS, 0 divergences across 5 steps.**

| Field | Value |
| --- | --- |
| Case | `cases/lean-counter.toml` |
| Case hash | `78cecc94bc5ae183be7fe1aa5b2b2f3313d7d733dfa927d11b0284df77ad7f4f` |
| Program | `Examples.Counter` from `lean-svm` |
| Compiler commit | `1f8b0572a391a258e5c419b3c0f0830b5006d39e` |
| Lean toolchain | `leanprover/lean4:v4.36.0` |
| Program SHA-256 | `3471f8b58586f753fe2cb86d82640a181dece639f337759095d733f160719e7b` |
| Baseline | LiteSVM 0.18.2, Agave 4.3.2 |
| Candidate | qedsvm commit `898859599c83c436365c10ae1b0802ede014ca5b` |
| Steps | increment, add, rejected reset without a signer, init, unknown instruction |

The first run reported 10 divergences. All of them were normalization artifacts,
not program behavior:

1. Agave transaction logs include runtime framing (`Program <id> invoke [1]`,
   `consumed`, `success`, `failed`). qedsvm returns instruction-level logs, which
   contain only program output.
2. Agave charges a transaction fee from the payer on every step. qedsvm executes
   an instruction and does not charge a fee. The payer's lamports therefore
   differed by the cumulative fee after each step.

The harness now:

- drops runtime framing from logs and strips a `Program log:` prefix, so program
  output is compared without transport decoration;
- adds the cumulative fee back to the payer's lamports before comparing, so a
  transaction fee is not reported as a program divergence.

After those changes, the two implementations agree on:

- the outcome class for all five steps, including the missing-signature and
  invalid-instruction failures;
- return data;
- compute units at zero tolerance;
- the counter account's data after every step;
- the payer's fee-adjusted lamports;
- program logs.

### Reproduce

```bash
cd adapters/qedsvm-adapter
./install.sh
./run-example.sh
```

The qedsvm build requires `elan`, `cargo`, network access, and several minutes.
The exact command used was:

```bash
./run-example.sh /tmp/qedsvm-build/solean-adapter/target/release/solean-qedsvm-adapter
```

### What this does not establish

- It does not prove that either implementation is correct.
- It does not cover inputs outside the five steps.
- It does not cover a different `lean-svm` commit or a different Lean toolchain.
- It does not replace an audit of the program, the compiler, or qedsvm.

## 2026-12-01: Four Lean examples, Agave versus qedsvm

**Verdict: PASS, 4 of 4 programs, 0 divergences.**

| Program | Case | Result |
| --- | --- | --- |
| `Examples.Counter` | `cases/lean-counter.toml` | pass |
| `Examples.Noop` | `cases/lean-noop.toml` | pass |
| `Examples.Vault` | `cases/lean-vault.toml` | pass |
| `Examples.HashCheck` | `cases/lean-hashcheck.toml` | pass |

Evidence: `docs/evidence/lean-corpus-qedsvm.json`.

All four binaries come from `lean-svm` commit `1f8b057`, Lean 4.36.0. The
baseline is LiteSVM 0.18.2 with Agave 4.3.2. The candidate is the qedsvm adapter
at qedsvm commit `8988595`.

The run exposed two environment issues that looked like program divergences:

1. **Clock slot.** `HashCheck` writes the Clock slot into account data.
   LiteSVM's default slot was not 1, while qedsvm's Mollusk-derived default is
   slot 1. The baseline now pins the Clock sysvar to slot 1 with all other fields
   zero, so both sides execute under the same environment.
2. **Transaction deduplication.** The Rust counter case repeats the first
   instruction as its third step. Agave rejected the repeated transaction as
   `AlreadyProcessed`; qedsvm executed it. The baseline now expires the blockhash
   before each step, so every step is a distinct transaction.

Both fixes are environment normalization, not suppression. The program's own
outcome, return data, CU, logs, and account data are still compared.

### Coverage gap

qedsvm's Rust `Svm` does not dispatch the builtin System program as a top-level
program. The two System transfer cases return a backend error, not a divergence.
The harness keeps that distinction: an error is not evidence of a behavioral
difference.

### What this establishes

Agave and qedsvm agreed on four Lean programs, including a no-op, a lamport
vault, a hash and clock read, and a state-machine counter. The runs cover success,
failure, account data, return data, logs, and compute units.

### What this does not establish

- The token-heavy examples (`Amm`, `Lending`, `DutchAuction`, `BondingCurve`) and
  `percolator-lean` are not covered yet.
- The clock is fixed. Programs that depend on wall-clock time need a scenario
  with an explicit clock, not the default.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-01: Eight examples and Percolator InitDex

**Verdict: 8 of 8 `lean-svm` examples pass on Agave. 4 of 8 also pass on qedsvm.
Percolator `InitDex` passes on Agave.**

| Program | Case | Agave | qedsvm |
| --- | --- | --- | --- |
| Counter | `cases/qedsvm/lean-counter.toml` | pass | pass |
| Noop | `cases/qedsvm/lean-noop.toml` | pass | pass |
| Vault | `cases/qedsvm/lean-vault.toml` | pass | pass |
| HashCheck | `cases/qedsvm/lean-hashcheck.toml` | pass | pass |
| Amm | `cases/lean-amm.toml` | pass | not run |
| BondingCurve | `cases/lean-bonding-curve.toml` | pass | not run |
| DutchAuction | `cases/lean-dutch-auction.toml` | pass | not run |
| Lending | `cases/lean-lending.toml` | pass | not run |
| Percolator `InitDex` | `cases/percolator-init-dex.toml` | pass | not run |

Evidence:

- `docs/evidence/lean-eight-agave.json`
- `docs/evidence/lean-corpus-qedsvm.json`
- `docs/evidence/percolator-init-dex-agave.json`

### What the token cases exercise

- **Amm** runs `InitPool`, `AddLiquidity`, `SwapExactIn`, and
  `RemoveLiquidity` against a classic SPL Token mint and a Token-2022 mint.
- **BondingCurve** runs `InitCurve`, `Buy`, and `Sell` with Token-2022 mint and
  burn against virtual reserves.
- **DutchAuction** creates a Token-2022 NFT auction and executes `BuyNow` with a
  PDA-signed escrow transfer.
- **Lending** runs `InitMarket`, `Deposit`, a rejected over-borrow, a valid
  borrow, `Liquidate` after 100 slots of interest, and `Repay`.
- **Percolator `InitDex`** validates the quote mint and fee vault, creates the
  `DexVault` PDA with System transfer, allocate, and assign, and initializes it
  with SPL Token.

### Findings

1. Token account state can be seeded directly. The cases write the canonical
   82-byte mint and 165-byte token account layouts instead of replaying token
   initialization instructions. The program's CPIs then operate on the same
   state Agave would produce.
2. Lending needs two clock values. The case schema now supports a per-step
   `clock_slot`; Lending starts at slot 1000 and liquidates at slot 1100 after
   100 slots of interest.
3. Percolator `InitDex` is a real CPI test. It executes three System CPIs and one
   Token CPI and consumes 5,603 CU on Agave.
4. qedsvm's Rust `Svm` does not dispatch builtin System, SPL Token, or Token-2022
   as top-level programs. The token and Percolator cases return backend errors
   with that adapter, not behavioral divergences.

### What this does not establish

- It does not prove that any of the programs are correct.
- The qedsvm results cover only the four programs it can execute.
- Percolator coverage is `InitDex` only. The core exposes 24 operations.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-01: Rust counter, sBPF v0 versus v3

**Verdict: PASS, 0 divergences, 4 tolerated CU deltas.**

Evidence: `docs/evidence/counter-v0-v3-build-diff.json`.

The same Rust counter was built for sBPF v0 and v3 and run through four steps:
increment, return data, increment, invalid instruction.

| Field | v0 | v3 |
| --- | --- | --- |
| Program SHA-256 | `1b07148f...` | `f276f2d3...` |
| Step 0 | success, 494 CU | success, 488 CU |
| Step 1 | success, 594 CU | success, 588 CU |
| Step 2 | success, 494 CU | success, 488 CU |
| Step 3 | invalid instruction, 389 CU | invalid instruction, 383 CU |

Outcome, return data, logs, and account state are identical. The 6 CU delta is
consistent across all four steps and comes from the v0/v3 encoding changes. The
case declares an 8 CU tolerance, so the report shows four tolerated deltas and a
pass.

This is the build-diff use case: a rebuild is step one, behavioral evidence is
step two. The report records both program hashes and the tolerance. It does not
explain why the bytecode changed; `sbpf-eye` covers that side.

### What this does not establish

- Both builds run on the same Agave-backed VM. This is not a second-client
  comparison.
- The case covers four inputs. It is not a full test suite for the program.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-01: Anchor token vault, sBPF v0 versus v3

**Verdict: PASS, 0 divergences, 3 tolerated CU deltas.**

A real Anchor 0.32.1 token vault was built for sBPF v0 and v3 and run through
initialize, deposit, and PDA-signed withdraw.

| Step | v0 | v3 | Delta |
| --- | --- | --- | --- |
| Initialize | success, 26,436 CU | success, 26,414 CU | 22 |
| Deposit 100 | success, 7,633 CU | success, 7,619 CU | 14 |
| Withdraw 50 | success, 7,676 CU | success, 7,662 CU | 14 |

The vault state, associated token account, owner token account, token mint,
logs, and emitted event data are identical. The only differences are the CU
counts. The case declares a 32 CU tolerance.

This is the first build-diff case with real Anchor account constraints, two
levels of CPI (the vault calls the token program, and initialize calls the
associated token account program, which calls the token program), and a
PDA-signed transfer.

Evidence: `docs/evidence/anchor-vault-v0-v3-build-diff.json`.

Program source: `MidTermDev/lean-Solana-client`, MIT licensed, unchanged.

### What this does not establish

- Both builds run on the same Agave-backed VM.
- The case covers three transitions, not the full program.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-01: LeanClient as a third backend

**Verdict: PASS, 3 of 3 cases, 0 divergences.**

LeanClient's `leansol` v0.19.0 ran the Noop, Vault, and HashCheck cases on
Ubuntu x86-64 through `adapters/leanclient/solean_leansol.py`.

| Case | Agave | LeanClient |
| --- | --- | --- |
| Noop | pass | pass |
| Vault | pass | pass |
| HashCheck | pass | pass |

Evidence: `docs/evidence/leanclient/`.

This is the first three-way setup: Agave plus qedsvm plus LeanClient. It also
means a divergence can be triangulated instead of blamed on one second VM.

### What this establishes

LeanClient's independent Lean VM agrees with Agave on these three Lean programs,
including a lamport vault and a Clock and SHA-256 read.

### What this does not establish

- The adapter parses human-readable `leansol run` output. It does not read JSON.
- `leansol run` does not print return data, owner changes, or executable changes,
  so these cases avoid them.
- LeanClient is Linux x86-64 only. The adapter is tested in Ubuntu CI, not on
  macOS.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-01: Generated Lean counter corpus

**Verdict: PASS, 1,125 generated cases across three backends.**

The generator now has `counter` and `lean-counter` profiles. Each case pins the
program hash and draws its payer, counter account, initial value, step count, and
instruction mix from a seed.

| Backend | Seed | Cases | Passed | Divergences | Errors |
| --- | --- | --- | --- | --- | --- |
| Agave | 99 | 1,000 | 1,000 | 0 | 0 |
| qedsvm `8988595` | 11 | 100 | 100 | 0 | 0 |
| LeanClient 0.19.0 | 21 | 25 | 25 | 0 | 0 |

The Agave run took about 50 seconds locally. LeanClient ran in Ubuntu CI because
its binary is Linux x86-64 only.

Reproduce the Agave run:

```bash
cargo run -- generate --seed 99 --count 1000 --profile lean-counter \
  --out /tmp/solean-generated
cargo run -- corpus --dir /tmp/solean-generated \
  --baseline litesvm --candidate litesvm
```

### What this establishes

The generated instruction mixes, including rejected resets without a signer and
unknown instructions, agree across Agave, qedsvm, and LeanClient.

### What this does not establish

- The profile is one program, not the full instruction set.
- The seed space is not exhaustive.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-01: Token programs and CPI on qedsvm

**Verdict: PASS, 10 token and Lean cases, 0 divergences.**

qedsvm does not dispatch SPL Token or Token-2022 as top-level builtins. Loading
the programs from ELFs removes that limit. Both sides then execute the same
bytes, so the comparison is about the VM, not about which loader path each side
took.

| Case | Steps | Divergences | Tolerated CU deltas |
| --- | --- | --- | --- |
| Lean counter | 5 | 0 | 0 |
| Lean Noop | 1 | 0 | 0 |
| Lean Vault | 1 | 0 | 0 |
| Lean HashCheck | 1 | 0 | 0 |
| Lean AMM | 4 | 0 | 2, 2, 2 |
| Lean BondingCurve | 3 | 0 | 1 |
| Lean DutchAuction | 2 | 0 | 1, 1 |
| Lean Lending | 6 | 0 | 1, 1, 2, 1 |
| Percolator InitDex | 1 | 0 | 0 |
| SPL Token and Token-2022 transfers | 6 | 0 | 1, 1 |

The token fixtures are SPL Token 3.5.0 and Token-2022 11.0.0, copied from the
`litesvm` 0.18.2 crate. Their hashes are pinned in the cases and in
`programs/token/README.md`. The remaining Percolator cases are in the next sections.

Evidence: `docs/evidence/qedsvm/token-corpus.json` and `.html`. The nightly
qedsvm job reproduced the suite on Ubuntu x86-64 on 2026-12-01.

### Normalization fixes

The first run found four adapter and harness issues. None was a program
divergence:

1. qedsvm reports a nonzero low-half `r0` as a raw exit code. Agave decodes the
   same value as `ProgramError::Custom`. SPL Token's `InsufficientFunds` is
   `custom(1)` on Agave and was `vm(exit_code:1)` before the adapter normalized
   it.
2. Agave purges a zero-lamport account at the transaction boundary. qedsvm keeps
   the map entry. The adapter now omits zero-lamport accounts, which also stops
   an injected watch account from looking present.
3. The qedsvm adapter ignored `clock_slot`. The lending case sets slot 1000 and
   1100, so its `lastSlot` was 1 on qedsvm and 1000 on Agave. That changed
   interest accrual and produced a 50,000-unit token balance difference. The
   adapter now rebuilds the VM with the requested Clock.
4. The watch set included declared program IDs when a step passed them as
   accounts. Agave reports the loader account and qedsvm does not. Program
   accounts are loader state, so the watch set now excludes declared program
   IDs.

The lending balance difference is a good example of why the harness compares
account data and not just outcomes. The instruction succeeded on both sides, but
the resulting token balances disagreed.

### What this establishes

Agave and qedsvm agree on all eight `lean-svm` examples, a direct token transfer
case on both token programs, and the `percolator-lean` `InitDex` case. The
comparison includes CPI, PDA signing, token account state, Clock-dependent
interest, and failure paths.

### What this does not establish

- The token ELFs are fixed versions. A different deployment could behave
  differently.
- The cases cover a small instruction set per program, not the full token
  program surface.
- The 1 to 2 CU deltas are tolerated, not explained. They are evidence of a
  small accounting difference in CPI, not a proof that either side is wrong.
- No compiler miscompile has been found.

## 2026-12-01: Percolator operations beyond InitDex

**Verdict: PASS on Agave and qedsvm, 5 of 24 operations.**

`cases/qedsvm/percolator-ops.toml` runs one Dex lifecycle. The top-level
`cases/percolator-ops.toml` runs the same steps against the native token
builtin.

| Step | Operation | Agave CU | qedsvm CU | Result |
| --- | --- | --- | --- | --- |
| 0 | `InitDex` | 9,582 | 9,582 | success |
| 1 | `UpdateCreateFee` | 212 | 212 | success |
| 2 | `UpdateCreateFee` by a non-admin | 205 | 205 | `custom(102)` |
| 3 | `InitPortfolio` | 1,129 | 1,129 | success |
| 4 | `DepositCollateral` 500,000 | 7,925 | 7,924 | success |
| 5 | `WithdrawCollateral` 200,000 | 8,158 | 8,157 | success |

The deposit and withdraw steps emit the same `sol_log_64_` events on both sides.
The portfolio capital, Dex vault balance, and owner token balance agree after
every step. The only differences are 1 CU on each token CPI, covered by a 1 CU
tolerance.

Evidence: `docs/evidence/qedsvm/percolator-ops.json`.

### What this establishes

The qedsvm adapter can run a multi-instruction Percolator lifecycle with System
CPIs, a Token CPI, a PDA-signed token transfer, admin authorization, and a
rejected unauthorized call.

### What this does not establish

- 19 of the 24 operations are still uncovered.
- The case uses a flat portfolio, so the per-leg margin and freshness checks are
  not exercised.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-04: Percolator market creation and oracle updates

**Verdict: PASS on Agave and qedsvm, 8 of 24 operations.**

`cases/qedsvm/percolator-market.toml` runs `InitDex`, creates a market, moves the
mark price at a later slot, and rejects a non-oracle signer. The top-level
`cases/percolator-market.toml` runs the same steps against the native token
builtin.

| Step | Operation | Agave CU | qedsvm CU | Result |
| --- | --- | --- | --- | --- |
| 0 | `InitDex` | 9,582 | 9,582 | success |
| 1 | `CreateMarket` | 1,216 | 1,216 | success |
| 2 | `UpdateOracle` to 1.05 | 566 | 566 | success |
| 3 | `UpdateOracle` by a non-oracle | 186 | 186 | `custom(102)` |
| 4 | `UpdateMarketAuth` rotate to payer | 283 | 283 | success |
| 5 | `UpdateMarketAuth` by the old admin | 222 | 222 | `custom(102)` |
| 6 | `UpdateMarketAuth` burn by the new admin | 233 | 233 | success |
| 7 | `UpdateMarketAuth` after the burn | 196 | 196 | `custom(102)` |

The market account after creation matches byte for byte: magic, status, market
id, dex key, oracle authority, market admin, mark price, last oracle slot, risk
parameters, ADL and K indexes, and the premium EWMA. The oracle update changes
`markPrice` and `lastOracleSlot` to the expected values. The admin rotation
moves the role to a new signer, the old signer is rejected, the new signer burns
the role, and the burned role rejects every signer.

### What this establishes

The qedsvm adapter agrees on market account creation, the 92-byte parameter
encoding, the risk-parameter validation, the oracle authority check, a
slot-gated price update, admin rotation, the burn path, and every unauthorized
rejection.

### What this does not establish

- The market is empty during the oracle update, so the fast-snap path is used
  and the loaded-market clamp and funding paths are not covered.
- No position has been opened, so trading, margin, ADL, and liquidation remain
  untested.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-04: Percolator insurance LP path

**Verdict: PASS on Agave and qedsvm, 10 of 24 operations.**

`cases/qedsvm/percolator-insurance.toml` adds the per-market insurance LP path.
The top-level `cases/percolator-insurance.toml` runs the same steps against the
native token builtin.

| Step | Operation | Agave CU | qedsvm CU | Result |
| --- | --- | --- | --- | --- |
| 0 | `InitDex` | 9,582 | 9,582 | success |
| 1 | `CreateMarket` | 1,216 | 1,216 | success |
| 2 | `DepositInsurance` 1,000,000 | 8,259 | 8,258 | success |
| 3 | `WithdrawInsurance` 1,000,000 | 7,944 | 7,943 | success |

The deposit moves quote tokens into the Dex vault and mints 1,000,000 shares on a
fresh 88-byte `InsReceipt`. The withdrawal burns the shares and pays the same
amount back through a PDA-signed token transfer. The LP token balance, market
insurance, Dex vault balance, and receipt shares agree after every step. The only
differences are 1 CU on each token CPI, covered by a 1 CU tolerance.

### What this establishes

The qedsvm adapter agrees on the first LP deposit, the share mint, the insurance
accounting, the empty-market withdrawal path, and the PDA-signed payout.

### What this does not establish

- The case covers the first deposit and a full withdrawal, not multiple LPs or
  proportional payouts.
- The market is empty, so the `OI > 0` cooldown and fronting checks are not
  covered.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-04: Percolator market wind-down and rent reclaim

**Verdict: PASS on Agave and qedsvm, 14 of 24 operations.**

`cases/qedsvm/percolator-lifecycle.toml` closes an empty market end to end. The
top-level `cases/percolator-lifecycle.toml` runs the same steps against the
native token builtin.

| Step | Operation | Agave CU | qedsvm CU | Result |
| --- | --- | --- | --- | --- |
| 0 | `InitDex` | 9,582 | 9,582 | success |
| 1 | `CreateMarket` | 1,216 | 1,216 | success |
| 2 | `StartWindDown` | 363 | 363 | success |
| 3 | `ResolveMarket` | 382 | 382 | success |
| 4 | `TombstoneMarket` | 156 | 156 | success |
| 5 | `CloseAccount` | 658 | 658 | success |

The market status moves from active to wind-down to resolved to tombstoned, then
the account is closed. `CloseAccount` zeroes the 416-byte market, writes the
permanent closed magic, and returns the rent to the destination. Both sides agree
on the status transitions, the resolved price fields, the closed account, and the
rent transfer. Every compute-unit count is identical.

### What this establishes

The qedsvm adapter agrees on the terminal market lifecycle, including the
admin-gated wind-down, the zero-open-interest resolution check, the tombstone
preconditions, the closed-account magic, and the rent reclaim.

### What this does not establish

- The market has no positions, so wind-down with open interest, force-close
  pairs, and resolved-claim payouts are not covered.
- `CloseAccount` is exercised only on a tombstoned market, not on an empty
  portfolio or insurance receipt.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-04: Percolator bilateral trade and leg refresh

**Verdict: PASS on Agave and qedsvm, 17 of 24 operations.**

`cases/qedsvm/percolator-trade.toml` runs the first bilateral trade. The
top-level `cases/percolator-trade.toml` runs the same steps against the native
token builtin.

| Step | Operation | Agave CU | qedsvm CU | Result |
| --- | --- | --- | --- | --- |
| 0 | `InitDex` | 9,582 | 9,582 | success |
| 1 | `CreateMarket` | 1,216 | 1,216 | success |
| 2-3 | `InitPortfolio` x2 | 1,129 | 1,129 | success |
| 4-5 | `DepositCollateral` 2,000,000 x2 | 7,925 | 7,924 | success |
| 6 | `Trade` open 1,000,000 | 3,748 | 3,748 | success |
| 7 | `ClaimReward` | 7,939 | 7,938 | success |
| 8 | `Trade` close 500,000 | 2,943 | 2,943 | success |
| 9 | `RefreshLeg` long | 1,064 | 1,064 | success |
| 10 | `RefreshLeg` short | 1,066 | 1,066 | success |
| 11 | `SetPortfolioMatcher` to a key | 281 | 281 | success |
| 12 | `SetPortfolioMatcher` clear | 226 | 226 | success |
| 13 | `StartWindDown` | 363 | 363 | success |
| 14 | `ForceClosePair` | 2,492 | 2,492 | success |

After the trade, the market carries 500,000 open interest on each side. The
portfolio capitals, per-leg raw basis, cached margins, market OI and raw basis,
ADL indexes, the premium EWMA, and the optional matcher context agree after
every step. The only differences are 1 CU on each collateral deposit token CPI,
covered by a 1 CU tolerance.

### What this establishes

The qedsvm adapter agrees on the margin engine, OI and raw-basis accounting, leg
allocation, trade fees, the reward claim, the premium EWMA, the open and the
bilateral close, the permissionless leg refresh, the matcher context, and the
wind-down force close.

### What this does not establish

- The trade is executed at the mark price with no spread, so the execution
  price clamp and spread payment paths are not covered.
- The reward claim and force close happen on an empty or flat book.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-04: Percolator liquidation and dead-leg clearing

**Verdict: PASS on Agave and qedsvm, 20 of 24 operations.**

`cases/qedsvm/percolator-liquidate.toml` drives a thin short to bankruptcy and
liquidates it. The top-level `cases/percolator-liquidate.toml` runs the same
steps against the native token builtin.

| Step | Operation | Agave CU | qedsvm CU | Result |
| --- | --- | --- | --- | --- |
| 0 | `InitDex` | 9,582 | 9,582 | success |
| 1 | `CreateMarket` | 1,216 | 1,216 | success |
| 2-3 | `InitPortfolio` x2 | 1,129 | 1,129 | success |
| 4-5 | `DepositCollateral` | 7,925 | 7,924 | success |
| 6 | `Trade` open 1,000,000 | 3,700 | 3,700 | success |
| 7-13 | `UpdateOracle` +5 percent x7 | 713 | 713 | success |
| 14 | `Liquidate` mode 0 | 2,656 | 2,656 | success |
| 15 | `ClearDeadLeg` | 1,040 | 1,040 | success |
| 16 | `StartWindDown` | 363 | 363 | success |
| 17 | `ResolveMarket` | 372 | 372 | success |
| 18 | `ClaimResolved` | 657 | 657 | success |
| 19 | `TombstoneMarket` | 156 | 156 | success |
| 20 | `CloseAccount` | 658 | 658 | success |

The seven-step ramp moves the mark price from 1,000,000 to 1,407,099. The short
loses 407,100 against an equity of 354,000, so the liquidation closes the whole
leg, applies the ADL reduction to both sides, pays the liquidator fee out of the
Dex vault, and the orphaned long leg clears. The market then winds down, resolves
with a zero payout claim for the flat winner leg, tombstones, and closes with the
rent returned. The market OI, raw basis, ADL indexes, insurance, vault balance,
and both portfolios agree after every step. The only differences are 1 CU on
each collateral deposit token CPI.

### What this establishes

The qedsvm adapter agrees on the bankruptcy settlement, the full-leg mode 0
liquidation, the proportional ADL reduction, the liquidator fee transfer, and
the dead-leg clear.

### What this does not establish

- The liquidation uses mode 0. The counterparty takeover path in mode 1 is not
  covered.
- The resolved claim pays zero because the shortfall left no realized pool.
- The insurance is consumed by the settlement, but no insurance fronting
  happens.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-04: Percolator surplus sweep

**Verdict: PASS on Agave and qedsvm, 23 of 24 operations.**

`cases/qedsvm/percolator-sweep.toml` sweeps protocol surplus. The Dex account is
seeded in its post-init state with 1,000,000 surplus and a matching vault
balance, then `SweepSurplus` moves 500,000 to the fee vault and a second call
sweeps the remainder.

| Step | Operation | Agave CU | qedsvm CU | Result |
| --- | --- | --- | --- | --- |
| 0 | `SweepSurplus` 500,000 | 7,827 | 7,826 | success |
| 1 | `SweepSurplus` remainder | 7,826 | 7,825 | success |

The vault balance, surplus accounting, and fee vault token balance agree after
each step. The only differences are 1 CU on each PDA-signed token transfer,
covered by a 1 CU tolerance.

### What this establishes

The qedsvm adapter agrees on the admin-gated surplus sweep, the partial and the
full sweep, the PDA-signed token transfer, and the exact conservation of the
vault balance.

### What this does not establish

- The Dex state is seeded, not built by the corpus, so the invariant between
  surplus and the vault balance is asserted by the case, not the program.
- A pass is evidence for the tested inputs, not a proof.

## 2026-12-05: Percolator TradeWithMatcher, all 24 operations

**Verdict: PASS on Agave and qedsvm, 24 of 24 operations.**

`cases/qedsvm/percolator-matcher.toml` covers the last operation. The LP
portfolio binds a matcher context, then `TradeWithMatcher` makes a zero-signer
CPI-Out call into `programs/matcher`, a minimal external fixture compiled to
sBPF v3 that fills every offer at the mark price.

| Step | Operation | Agave CU | qedsvm CU | Result |
| --- | --- | --- | --- | --- |
| 0 | `InitDex` | 9,582 | 9,582 | success |
| 1 | `CreateMarket` | 1,216 | 1,216 | success |
| 2-3 | `InitPortfolio` x2 | 1,129 | 1,129 | success |
| 4-5 | `DepositCollateral` 2,000,000 x2 | 7,925 | 7,924 | success |
| 6 | `SetPortfolioMatcher` bind | 281 | 281 | success |
| 7 | `TradeWithMatcher` fill 500,000 | 5,749 | 5,749 | success |

The matcher request carries the offer basket (mode, side, max quantity, limit
price, mark price, and move cap), and the response carries the `MRET` header,
the echoed sequence, and the quote. The taker opens 500,000 long against the
LP's short at the mark price. The matcher context header, the sequence echo, the
filled legs, the market OI, and both portfolios agree after the fill. The only
differences are 1 CU on each collateral deposit token CPI.

This completes the Percolator instruction set: all 24 operations now run on
Agave and qedsvm and agree, including the untrusted external program call.

### What this establishes

The qedsvm adapter agrees on an invoke into an external executable program, the
response validation, and the fill that follows. The adapter now presents
registered program accounts as executable when a step passes one to an
instruction.

### What this does not establish

- The matcher fixture is a trivial conforming matcher. Malicious or complex
  matchers are not exercised.
- The trade fills at the mark price with no spread.
- A pass is evidence for the tested inputs, not a proof.
