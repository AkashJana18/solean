# Findings

This file records conformance runs that produced a result worth keeping. A
finding is evidence for the tested inputs, not a proof.

## 2026-12-01: Lean counter, Agave versus qedsvm

**Verdict: PASS, 0 divergences across 5 steps.**

| Field | Value |
| --- | --- |
| Case | `cases/lean-counter.toml` |
| Case hash | `78cecc94bc5ae183be7fe1aa5b2b2f3313d7d733dfa927d11b0284df77ad7f4f` |
| Program | `Examples.Counter` from `lean-svm` |
| Compiler commit | `1f8b0572a391a258e5c419b3c0f0830b5006d39e` |
| Lean toolchain | `leanprover/lean4:v4.36.0` |
| Program SHA-256 | `3471f8b58586f753fe2cb86d82640a181dece639f337759095d733f160719e7b` |
| Baseline | LiteSVM 0.18.2, Agave 4.3.2 |
| Candidate | qedsvm commit `898859599c83c436365c10ae1b0802ede014ca5b` |
| Steps | increment, add, rejected reset without a signer, init, unknown instruction |

The first run reported 10 divergences. All of them were normalization artifacts,
not program behavior:

1. Agave transaction logs include runtime framing (`Program <id> invoke [1]`,
   `consumed`, `success`, `failed`). qedsvm returns instruction-level logs, which
   contain only program output.
2. Agave charges a transaction fee from the payer on every step. qedsvm executes
   an instruction and does not charge a fee. The payer's lamports therefore
   differed by the cumulative fee after each step.

The harness now:

- drops runtime framing from logs and strips a `Program log:` prefix, so program
  output is compared without transport decoration;
- adds the cumulative fee back to the payer's lamports before comparing, so a
  transaction fee is not reported as a program divergence.

After those changes, the two implementations agree on:

- the outcome class for all five steps, including the missing-signature and
  invalid-instruction failures;
- return data;
- compute units at zero tolerance;
- the counter account's data after every step;
- the payer's fee-adjusted lamports;
- program logs.

### Reproduce

```bash
cd adapters/qedsvm-adapter
./install.sh
./run-example.sh
```

The qedsvm build requires `elan`, `cargo`, network access, and several minutes.
The exact command used was:

```bash
./run-example.sh /tmp/qedsvm-build/solean-adapter/target/release/solean-qedsvm-adapter
```

### What this does not establish

- It does not prove that either implementation is correct.
- It does not cover inputs outside the five steps.
- It does not cover a different `lean-svm` commit or a different Lean toolchain.
- It does not replace an audit of the program, the compiler, or qedsvm.
