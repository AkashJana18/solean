# Evidence

Archived reports that are small enough to read and specific enough to check.

## lean-counter-qedsvm.json

| Field | Value |
| --- | --- |
| Case | `cases/lean-counter.toml` |
| Case hash | `78cecc94bc5ae183be7fe1aa5b2b2f3313d7d733dfa927d11b0284df77ad7f4f` |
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
  --dir cases \
  --filter lean \
  --baseline litesvm \
  --candidate cmd:target/release/qedsvm-adapter
```

The report includes one nested run report per case, each with its own case hash,
program hash, backend versions, and trust boundary.
