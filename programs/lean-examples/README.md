# lean-svm examples

Pinned sBPF v3 binaries for `Examples.Noop`, `Examples.Vault`, and
`Examples.HashCheck` from `lean-svm`.

| File | Example | SHA-256 |
| --- | --- | --- |
| `noop.so` | `Examples.Noop` | `f513564e52df555cfdace9173451cb44471d54972c413fc4f4845d92ea2b9230` |
| `vault.so` | `Examples.Vault` | `5d882ab960f2a664937023f091ecb1171553157b9c5d06d79afd320ee1501bba` |
| `hashcheck.so` | `Examples.HashCheck` | `aabbcc9f9466092f071cd6140099397e01d43f2ab59ab23e2be4e9cba25d9bf3` |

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

`Examples.Counter` lives in `programs/lean-counter` because it was the first
fixture. The contract for each program is in its example source and in the
corresponding case under `cases/`.
