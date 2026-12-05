# matcher fixture

`matcher.so` is a minimal external PropAMM matcher used by the Percolator
`TradeWithMatcher` case. It is hand-written Rust compiled to sBPF v3.

| Field | Value |
| --- | --- |
| Source | `programs/matcher/src/lib.rs` in this repository |
| Toolchain | Solana platform tools, `cargo build-sbf --arch v3` |
| SHA-256 | `b643c6f61cb3efa5d3e4c50e6949e36ca824b02a5f53b8719d682bc4c9278511` |
| License | Apache-2.0 |

The binary is checked in so CI does not need the Solana toolchain. Rebuild it
with:

```bash
./build.sh
```

## What it does

Percolator's `TradeWithMatcher` makes a zero-signer CPI-Out call into an
untrusted external program, passing one or more market offers as instruction
data. The matcher writes its quotes into the matcher context account.

The request layout is documented in `src/lib.rs`. This fixture answers every
offer with a quote at the mark price for the full quantity, the simplest
conforming quote: no spread and no partial fill. The response header carries
the `MRET` magic, a zero status, and the echoed request sequence.

## Coverage

`cases/qedsvm/percolator-matcher.toml` binds the context to the LP portfolio,
then runs a single-market `TradeWithMatcher` that opens 500,000 long for the
taker against the LP's short, filled entirely by this fixture. The case checks
the matcher context header, the sequence echo, the filled legs, the market OI,
and both portfolios.
