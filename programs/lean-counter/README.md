# lean-counter fixture

`counter.so` is `Examples.Counter` compiled by `lean-svm` to sBPF v3.

| Field | Value |
| --- | --- |
| Source | `aeyakovenko/lean-svm` |
| Commit | `1f8b0572a391a258e5c419b3c0f0830b5006d39e` |
| Lean | `leanprover/lean4:v4.36.0` |
| Compiler output | 1,256 bytes |
| SHA-256 | `3471f8b58586f753fe2cb86d82640a181dece639f337759095d733f160719e7b` |
| License | Apache-2.0, from `lean-svm` |

The compiled binary is checked in so CI does not need a Lean toolchain. Rebuild
it with:

```bash
./build.sh
```

The script needs `elan`, `lake`, network access, and a few minutes for the first
build. It clones `lean-svm`, checks out the pinned commit, builds the compiler,
and writes `counter.so`.

## Program contract

- Account 0 must be writable, owned by the executing program, and exactly 8
  bytes long.
- Instruction `0` sets the counter to zero.
- Instruction `1` increments the counter and rejects overflow.
- Instruction `2` reads a little-endian `u64` delta from bytes 1 to 8 and adds it.
- Instruction `3` resets the counter and requires account 0 to be a signer.
- Any other instruction returns `InvalidInstructionData`.

The case at `cases/lean-counter.toml` exercises increment, add, a rejected reset
without a signer, init, and an unknown instruction.
