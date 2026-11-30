# counter fixture

A minimal sBPF v3 program used by `cases/counter-increment.toml`.

Instructions:

| Byte | Behavior |
| --- | --- |
| `01` | Increment the little-endian u64 at offset 0 |
| `02` | Set return data to the first eight bytes |
| `00` | Reset the u64 to zero |
| other | Return `InvalidInstructionData` |

Build with the installed Solana platform tools:

```bash
./build.sh
```

The script writes `counter.so` and prints its SHA-256. When the binary changes,
update the digest in `cases/counter-increment.toml`. The case pins the digest so a
stale fixture fails loudly instead of silently changing the test.
