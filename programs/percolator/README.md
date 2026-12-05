# percolator fixture

`percolator.so` is the `Percolator.Program` core from `percolator-lean`, compiled
to sBPF v3 by `lean-svm`.

| Field | Value |
| --- | --- |
| Source | `aeyakovenko/percolator-lean` |
| Commit | `9431d6216fa59b9db422c14d8bc6898253835937` |
| Compiler | `aeyakovenko/lean-svm` at `1f8b0572a391a258e5c419b3c0f0830b5006d39e` |
| Lean | `leanprover/lean4:v4.36.0` |
| Compiler output | 92,016 bytes |
| SHA-256 | `8b7c53baf8bd2ef3fa0a0a6b6a8b2367d9677fc9b50d0532815840263c55d783` |
| License | Apache-2.0, from `percolator-lean` |

The binary is checked in so CI does not need a Lean toolchain. Rebuild it with:

```bash
./build.sh
```

The script clones `lean-svm` and `percolator-lean` as siblings, builds only
`Percolator.Program` and its layout dependency, and emits `percolator.so`.

## Coverage

`cases/percolator-init-dex.toml` covers `InitDex`:

- validates the SPL Token quote mint and fee vault;
- creates the `DexVault` PDA with System transfer, allocate, and assign;
- initializes the vault as a Token account;
- writes the Dex header and returns success.

`InitDex` consumes 5,603 CU on Agave and creates the vault with three System CPIs
and one Token CPI.

`cases/percolator-ops.toml` adds five more operations in one lifecycle:

| Step | Operation | What it covers |
| --- | --- | --- |
| 0 | `InitDex` | Vault creation and Dex header |
| 1 | `UpdateCreateFee` | Admin updates the create fee |
| 2 | `UpdateCreateFee` | A non-admin signer is rejected |
| 3 | `InitPortfolio` | Fresh portfolio account and monotonic id |
| 4 | `DepositCollateral` | Token CPI into the Dex vault |
| 5 | `WithdrawCollateral` | PDA-signed token CPI out of the Dex vault |

The deposit and withdraw steps emit `sol_log_64_` events. The case checks the
portfolio capital, the Dex vault balance, and the owner token balance after each
step.

`cases/percolator-market.toml` adds market creation and oracle updates:

| Step | Operation | What it covers |
| --- | --- | --- |
| 0 | `InitDex` | Vault creation and Dex header |
| 1 | `CreateMarket` | Fresh 416-byte market, risk parameters, and initial price |
| 2 | `UpdateOracle` | Oracle authority moves the mark price at a later slot |
| 3 | `UpdateOracle` | A non-oracle signer is rejected |
| 4 | `UpdateMarketAuth` | The market admin rotates to a new signer |
| 5 | `UpdateMarketAuth` | The old admin is rejected |
| 6 | `UpdateMarketAuth` | The new admin burns the role |
| 7 | `UpdateMarketAuth` | A burned admin cannot act |

`cases/percolator-insurance.toml` adds the insurance LP path:

| Step | Operation | What it covers |
| --- | --- | --- |
| 0 | `InitDex` | Vault creation and Dex header |
| 1 | `CreateMarket` | Fresh 416-byte market |
| 2 | `DepositInsurance` | LP transfer into the Dex vault and share mint |
| 3 | `WithdrawInsurance` | PDA-signed payout and share burn |

`cases/percolator-lifecycle.toml` closes an empty market:

| Step | Operation | What it covers |
| --- | --- | --- |
| 0 | `InitDex` | Vault creation and Dex header |
| 1 | `CreateMarket` | Fresh 416-byte market |
| 2 | `StartWindDown` | The market admin pauses new risk |
| 3 | `ResolveMarket` | Resolution with zero open interest |
| 4 | `TombstoneMarket` | The resolved market reaches its terminal state |
| 5 | `CloseAccount` | Rent is returned and the market is closed |

`cases/percolator-trade.toml` runs the first bilateral trade:

| Step | Operation | What it covers |
| --- | --- | --- |
| 0 | `InitDex` | Vault creation and Dex header |
| 1 | `CreateMarket` | Fresh 416-byte market |
| 2-3 | `InitPortfolio` | Two funded portfolio owners |
| 4-5 | `DepositCollateral` | 2,000,000 each into the Dex vault |
| 6 | `Trade` mode 0 | Open 1,000,000 long and short |
| 7 | `ClaimReward` | The reward recipient claims the accrued fee share |
| 8 | `Trade` mode 1 | Close 500,000 on both sides |
| 9-10 | `RefreshLeg` | Settle and refresh both legs |
| 11-12 | `SetPortfolioMatcher` | Set and clear the optional matcher context |
| 13 | `StartWindDown` | The market pauses new risk |
| 14 | `ForceClosePair` | Both legs close after the exit window |

The open and close exercise the margin engine, OI and raw-basis accounting, leg
allocation, trade fees, and the premium EWMA.

`cases/percolator-liquidate.toml` pushes the same setup to bankruptcy:

| Step | Operation | What it covers |
| --- | --- | --- |
| 0-6 | Init, market, portfolios, deposits, trade | Same setup with a thin short |
| 7-13 | `UpdateOracle` x7 | A 5 percent ramp bankrupts the short |
| 14 | `Liquidate` mode 0 | Full close, ADL, and the liquidator fee |
| 15 | `ClearDeadLeg` | The orphaned long leg is cleared |
| 16 | `StartWindDown` | The market pauses new risk |
| 17 | `ResolveMarket` | Resolution with zero open interest |
| 18 | `ClaimResolved` | The flat winner leg claims a zero payout |
| 19 | `TombstoneMarket` | The resolved market reaches its terminal state |
| 20 | `CloseAccount` | Rent is returned and the market is closed |

`cases/percolator-sweep.toml` sweeps seeded protocol surplus from the Dex vault
to the fee vault, in two steps, through the PDA-signed token transfer.

`cases/percolator-matcher.toml` covers the last operation. The LP portfolio
binds the matcher context, and `TradeWithMatcher` makes a zero-signer CPI-Out
call into `programs/matcher`, a minimal external fixture that fills 500,000 at
the mark price. The core program exposes 24 operations. The corpus covers all
24 of them.

The top-level cases use the builtin System and SPL Token programs. The
`cases/qedsvm/` variants load pinned ELFs and run on qedsvm.
