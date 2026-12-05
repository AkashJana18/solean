# Evidence

Archived reports that are small enough to read and specific enough to check.

## qedsvm/token-corpus.json

The 18-case qedsvm suite: all eight `lean-svm` examples, a direct SPL Token and
Token-2022 transfer case, and the nine `percolator-lean` cases. Token programs are
loaded from pinned ELFs on both sides.

| Field | Value |
| --- | --- |
| Baseline | LiteSVM 0.18.2, Agave 4.3.2 |
| Candidate | qedsvm adapter at qedsvm `8988595` |
| Summary | 18 total, 18 passed, 0 failed, 0 errors |
| Tolerated deltas | 1 to 2 CU on CPI steps, per case |

Reproduce:

```bash
cd adapters/qedsvm-adapter
ADAPTER=$(./install.sh)
cd ../..
cargo run -- corpus \
  --dir cases/qedsvm \
  --baseline litesvm \
  --candidate "cmd:$ADAPTER"
```

The report includes one nested run report per case, each with its own case hash,
program hash, backend versions, and trust boundary. The HTML dashboard is the
same data in a static page.

## qedsvm/percolator-matcher.json

`TradeWithMatcher` fills 500,000 at the mark price through a zero-signer CPI-Out
into `programs/matcher`, a minimal external fixture. The case checks the matcher
context header, the sequence echo, the filled legs, the market OI, and both
portfolios.

Verdict: PASS, 0 divergences, 2 tolerated 1 CU deltas.

## qedsvm/percolator-sweep.json

A seeded Dex with 1,000,000 surplus sweeps 500,000 to the fee vault, then a
second call sweeps the remainder, through PDA-signed token transfers.

Verdict: PASS, 0 divergences, 2 tolerated 1 CU deltas.

## qedsvm/percolator-liquidate.json

A thin short is driven to bankruptcy by seven 5 percent oracle moves, then
closed with a mode 0 liquidation, ADL reduction, and a liquidator fee transfer.
The orphaned long leg is cleared, the market winds down and resolves with a zero
payout claim, and the tombstoned market closes with the rent returned.

Verdict: PASS, 0 divergences, 2 tolerated 1 CU deltas.

## qedsvm/percolator-trade.json

Two funded portfolios trade 1,000,000 long and short at the mark price, claim
the accrued reward share, close 500,000 bilaterally, refresh both legs, set and
clear the matcher context, wind down, and force close. It covers the margin
engine, OI and raw-basis accounting, leg allocation, fees, and the premium EWMA.

Verdict: PASS, 0 divergences, 2 tolerated 1 CU deltas.

## qedsvm/percolator-lifecycle.json

An empty market moves from active to wind-down, resolved, tombstoned, and
closed. `CloseAccount` returns the rent and leaves the permanent closed magic.

Verdict: PASS, 0 divergences, 0 tolerated deltas.

## qedsvm/percolator-insurance.json

A first insurance LP deposit of 1,000,000 and a full withdrawal after market
creation. It checks the 88-byte `InsReceipt`, the share mint, the market and Dex
insurance accounting, and the PDA-signed payout.

Verdict: PASS, 0 divergences, 2 tolerated 1 CU deltas.

## qedsvm/percolator-market.json

`InitDex`, `CreateMarket`, a successful oracle update, a rejected oracle update,
and market-admin rotation, rejection, burn, and post-burn rejection. The case
checks the 416-byte market account, the 92-byte parameter encoding, the
slot-gated price update, and both authority checks.

Verdict: PASS, 0 divergences, 0 tolerated deltas.

## qedsvm/percolator-ops.json

A six-step `percolator-lean` lifecycle covering `InitDex`, `UpdateCreateFee`
(admin and rejection), `InitPortfolio`, `DepositCollateral`, and
`WithdrawCollateral`. It includes System and Token CPIs and a PDA-signed token
transfer.

Verdict: PASS, 0 divergences, 2 tolerated 1 CU deltas.

## lean-counter-qedsvm.json


| Field | Value |
| --- | --- |
| Case | `cases/qedsvm/lean-counter.toml` |
| Case hash | `77eb5b158dde79f240ab4b503a5fe94a8b9694d0334368f8a43626093fc6e2e2` |
| Program | `lean-svm` `Examples.Counter` at `1f8b057`, Lean 4.36.0 |
| Program SHA-256 | `3471f8b58586f753fe2cb86d82640a181dece639f337759095d733f160719e7b` |
| Baseline | LiteSVM 0.18.2, Agave 4.3.2 |
| Candidate | qedsvm adapter at qedsvm `8988595` |
| Verdict | PASS, 0 divergences, 0 tolerated deltas |

The report records the exact case hash, program hash, backend versions, compare
configuration, and trust boundary. The candidate path is the local build path
used for the run; rebuild it with `adapters/qedsvm-adapter/install.sh`.

Reproduce:

```bash
cd adapters/qedsvm-adapter
./install.sh
./run-example.sh
```

The full write-up is in `docs/FINDINGS.md`. A pass is evidence for these five
inputs, not a proof.

## lean-corpus-qedsvm.json

Four Lean programs compared against qedsvm: Counter, Noop, Vault, and HashCheck.
Summary: 4 total, 4 passed, 0 failed, 0 errors.

Reproduce:

```bash
./target/debug/solean corpus \
  --dir cases/qedsvm \
  --baseline litesvm \
  --candidate cmd:target/release/qedsvm-adapter
```

The report includes one nested run report per case, each with its own case hash,
program hash, backend versions, and trust boundary.

## lean-eight-agave.json

All eight `lean-svm` examples compared on Agave. Summary: 8 total, 8 passed,
0 failed, 0 errors.

```bash
./target/debug/solean corpus \
  --dir cases \
  --filter lean \
  --baseline litesvm \
  --candidate litesvm
```

All eight also pass qedsvm when the token programs are loaded from pinned ELFs.
See `qedsvm/token-corpus.json`.

## percolator-init-dex-agave.json

`percolator-lean` `InitDex` compared on Agave. It creates the `DexVault` PDA
through three System CPIs and one Token CPI and consumes 5,603 CU.

```bash
./target/debug/solean run \
  --case cases/percolator-init-dex.toml \
  --baseline litesvm \
  --candidate litesvm
```

## counter-v0-v3-build-diff.json

The Rust counter built for sBPF v0 and v3, compared on the same Agave-backed VM.
Summary: PASS, 0 divergences, 4 tolerated CU deltas of 6 each.

```bash
./target/debug/solean build-diff \
  --case build-diff/counter-v0-v3.toml \
  --baseline-build v0 \
  --candidate-build v3
```

The report includes a `builds` section with both program hashes and the CU
tolerance from the case.

## anchor-vault-v0-v3-build-diff.json

A real Anchor token vault built for sBPF v0 and v3. Summary: PASS, 0
divergences, 3 tolerated CU deltas of 22, 14, and 14.

```bash
./target/debug/solean build-diff \
  --case build-diff/anchor-vault-v0-v3.toml \
  --baseline-build v0 \
  --candidate-build v3
```

The program source is from `MidTermDev/lean-Solana-client`, MIT licensed. See
`programs/anchor-vault/README.md`.

## leanclient/

Three Lean programs compared against LeanClient's `leansol run` on Ubuntu CI:

- Noop
- Vault
- HashCheck

Summary: 3 of 3 pass, 0 divergences. See `docs/evidence/leanclient/README.md`.
