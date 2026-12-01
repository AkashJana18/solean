# lean-svm examples

Pinned sBPF v3 binaries for seven `lean-svm` examples. `Examples.Counter` lives in
`programs/lean-counter` because it was the first fixture.

| File | Example | SHA-256 |
| --- | --- | --- |
| `noop.so` | `Examples.Noop` | `f513564e52df555cfdace9173451cb44471d54972c413fc4f4845d92ea2b9230` |
| `vault.so` | `Examples.Vault` | `5d882ab960f2a664937023f091ecb1171553157b9c5d06d79afd320ee1501bba` |
| `hashcheck.so` | `Examples.HashCheck` | `aabbcc9f9466092f071cd6140099397e01d43f2ab59ab23e2be4e9cba25d9bf3` |
| `amm.so` | `Examples.Amm` | `a08501e1eaa6fab789a55cf00c978da475acb12662fb3010207bc9a157175c92` |
| `bondingcurve.so` | `Examples.BondingCurve` | `fc58862b6ca431e6217cc70ffe70532780c640d7578b8463821d89bd770bf1e9` |
| `dutchauction.so` | `Examples.DutchAuction` | `d4f2334efb64ef1e874f76af18c17558680215ecc03b5c1bfe87e4c0bb389903` |
| `lending.so` | `Examples.Lending` | `527689dfea833edb5d37ee4b780f52ed941a72aad3fb2ce23ab59dd197b2337d` |

| Field | Value |
| --- | --- |
| Source | `aeyakovenko/lean-svm` |
| Commit | `1f8b0572a391a258e5c419b3c0f0830b5006d39e` |
| Lean | `leanprover/lean4:v4.36.0` |
| License | Apache-2.0, from `lean-svm` |

The binaries are checked in so CI does not need a Lean toolchain. Rebuild them
with:

```bash
./build.sh
```

## Coverage

| Example | Case | Agave | qedsvm |
| --- | --- | --- | --- |
| Counter | `cases/qedsvm/lean-counter.toml` | pass | pass |
| Noop | `cases/qedsvm/lean-noop.toml` | pass | pass |
| Vault | `cases/qedsvm/lean-vault.toml` | pass | pass |
| HashCheck | `cases/qedsvm/lean-hashcheck.toml` | pass | pass |
| Amm | `cases/lean-amm.toml` | pass | not run |
| BondingCurve | `cases/lean-bonding-curve.toml` | pass | not run |
| DutchAuction | `cases/lean-dutch-auction.toml` | pass | not run |
| Lending | `cases/lean-lending.toml` | pass | not run |

The token-heavy programs use the builtin SPL Token and Token-2022 programs. qedsvm
does not dispatch those builtins, so those cases are Agave-only until the adapter
registers token program ELFs.
