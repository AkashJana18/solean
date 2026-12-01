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

The core program exposes 24 operations. The corpus currently covers `InitDex`
only. Market creation, portfolio, trade, oracle, and liquidation cases are the
next expansion. The program uses the builtin System and SPL Token programs, so
this case is Agave-only until the qedsvm adapter registers those programs.
