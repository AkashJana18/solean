# counter fixture

A minimal sBPF program built for both v0 and v3.

Instructions:

| Byte | Behavior |
| --- | --- |
| `01` | Increment the little-endian u64 at offset 0 |
| `02` | Set return data to the first eight bytes |
| `00` | Reset the u64 to zero |
| other | Return `InvalidInstructionData` |

## Binaries

| File | Target | SHA-256 |
| --- | --- | --- |
| `counter.so` | sBPF v3 | `f276f2d335a57d426fc81d699c6ce6472720eb9dd3eb390fe48370025d184b63` |
| `counter-v3.so` | sBPF v3 | `f276f2d335a57d426fc81d699c6ce6472720eb9dd3eb390fe48370025d184b63` |
| `counter-v0.so` | sBPF v0 | `1b07148f1a60ab00eecda4ed74e493ade518d147088116603f950ce116e65796` |

`counter.so` is the default used by `cases/counter-increment.toml`. The `v0` and
`v3` files are the pair used by `build-diff/counter-v0-v3.toml`.

Build both targets with:

```bash
./build-v0-v3.sh
```

The script writes `counter-v0.so` and `counter-v3.so` and prints their digests.
When a binary changes, update the digest in the corresponding case. The cases pin
the digest so a stale fixture fails loudly instead of silently changing the test.
