# solean specification

Status: draft, version 0.1. Date: 2026-11-30.

## 1. Problem

Solana now has a credible path to writing on-chain programs in Lean 4 and
compiling them directly to sBPF. `lean-svm` shipped on 2026-11-25 with 107
machine-checked compiler theorems, eight example programs, and a warning that
the toolchain is unaudited and for research only. `lean-svm-jit`, `percolator-lean`,
`solanalib`, `qedsvm`, Lean Client, Aristotle, and Lusterna have all appeared or
matured within the same window.

The missing piece is not another compiler or prover. It is independent evidence
that a compiled artifact behaves the way Agave behaves, on inputs nobody hand
picked, and that the evidence can be reproduced by a third party.

Today:

- Compiler proofs are proofs about a model. They do not prove that the emitted
  ELF, the linker, the syscall boundary, or the account model match Agave.
- Test claims are self-reported by the toolchain author. Independence is the
  point of production qualification, and the author cannot supply it.
- Every Lean program is currently qualified by a handful of examples plus
  hand-written benchmarks.
- sBPF v3 is now the only format accepted for new deployments and upgrades under
  SIMD-0500, so every team on Solana is rebuilding and needs equivalence evidence.
- A failure found by a fuzzer is worth more than a page of assumptions, but no
  public harness turns Lean artifacts into minimized, reproducible failure cases.

## 2. Goal

Build `solean`, an independent, reproducible differential conformance and
release-qualification harness for Lean-on-Solana artifacts.

Given a program and a scenario, `solean` executes the same steps on two or more
SVM implementations and reports every behavioral divergence with a minimized
reproduction.

The primary baseline is Agave through LiteSVM. The primary candidates are
`qedsvm` (an independent Lean model of sBPF) and a `lean-svm` execution adapter.
The harness is backend agnostic, so a new VM can be added without changing the
comparator.

## 3. Non-goals

`solean` is not:

- a theorem prover, compiler, or verifier of source-level properties;
- a replacement for an audit or for `qedsvm` path proofs;
- a general Rust or C fuzzer;
- a mainnet monitoring service;
- a claim that a passing run proves absence of bugs.

A pass means the tested implementations agreed on the tested inputs under the
recorded configuration. The trust model in section 11 is part of the product.

## 4. Users

| User | Need |
| --- | --- |
| `lean-svm` maintainers | A release gate that catches regressions before a commit lands |
| Protocol teams | Evidence that a Lean program matches Agave on adversarial inputs |
| Solana Foundation reviewers | A public, reproducible signal for grant milestones |
| Auditors | A minimized corpus of divergences and a written trust boundary |
| Tool authors | A stable case format and process protocol instead of bespoke scripts |

## 5. Definitions

- **Case**: a declarative scenario containing programs, seeded accounts, and
  ordered instructions.
- **Fixture**: a validated case with resolved addresses, keypairs, and program
  bytes.
- **Backend**: an SVM implementation that can execute a fixture.
- **Observation**: the result of one step plus the account snapshot after it.
- **Divergence**: a difference between two observations that the comparator
  classifies as behavioral.
- **Verdict**: pass or fail for one case across the selected backends.
- **Watch set**: the accounts the comparator is allowed to compare. It contains
  declared accounts and accounts referenced by steps, except declared program
  IDs. Program accounts hold loader state, not program state, and are not
  behavioral evidence. Internal sysvars and fee accounts are never included.

## 6. Architecture

```
case.toml
   |
   v
validate + prepare  ->  fixture (addresses, keypairs, program bytes, seed state)
   |                         |
   |                         +--> baseline backend  (litesvm / Agave)
   |                         +--> candidate backend (cmd:qedsvm, cmd:lean-svm, ...)
   v
observations per step + final account snapshots
   |
   v
comparator (outcome, logs, CU, return data, watched accounts)
   |
   v
report (JSON + human)  and exit code
```

Design rules:

1. The comparator never executes code. It only compares normalized observations.
2. Backends are isolated processes or in-process VMs with no shared mutable state.
3. The case format is stable and versioned. Unknown fields are rejected so a
   typo cannot silently weaken a test.
4. Reports are deterministic by default so two runs can be diffed.

## 7. Case format

Cases are TOML. Paths are relative to the case file.

```toml
schema_version = 1
name = "system/transfer/happy-path"
description = "A funded payer transfers lamports to a fresh account."

[[programs]]
name = "system"
id = "11111111111111111111111111111111"
# builtin = true means the backend must provide it and no file is loaded.
builtin = true

[[accounts]]
name = "payer"
signer_seed = "payer-1"        # deterministic keypair, see section 10
lamports = 10_000_000_000

[[accounts]]
name = "recipient"
pubkey = "9xQeWvG816bUx9EPfN7i9qE7f9x9Zk9x9Zk9x9Zk9x9Z" # optional literal
lamports = 0

[[steps]]
program = "system"
data = "hex:0200000000e1f50500000000"   # transfer, 100_000_000 lamports

[[steps.accounts]]
account = "payer"
is_signer = true
is_writable = true

[[steps.accounts]]
account = "recipient"
is_signer = false
is_writable = true

[expect]
max_compute_units = 200_000
```

Rules:

- `schema_version` must be `1`.
- `name` is a stable identifier and must be unique in a corpus.
- A program is either `builtin = true` or has a `path` to an ELF file and a
  `sha256` digest. A digest mismatch is a hard error.
- A program may instead declare named `builds`, each with a `name`, `path`, and
  `sha256`. A program cannot mix `builds` with a top-level `path` or `sha256`.
  Build names are unique within a program.
- An account is identified by a unique `name`. It must declare exactly one of
  `pubkey` or `signer_seed`. If both are present they must agree.
- A step references a program by name and accounts by name. Literal pubkeys are
  accepted for interoperability, but named references are preferred.
- A step may list the same account more than once, as a Solana instruction can.
  Order is kept. Every mention gets the union of the `is_signer` and
  `is_writable` flags given for that account, because a Solana message stores
  each account once. The watch set still contains it once.
- Data uses `hex:`, `base64:`, or `utf8:` prefixes. `""` means empty.
- A step can set `clock_slot = N` to set the Clock sysvar before execution.
  Omitting it keeps the environment clock, which starts at slot 1.
- The watch set is the union of declared accounts and step account references,
  excluding declared program IDs. A program account is loader state, not program
  state.
- Unknown fields are rejected.

## 8. Backend protocol

In-process backends implement the Rust trait in `src/backend.rs`.

Out-of-process backends use the batch protocol below. The harness writes one JSON
request to stdin and reads one JSON response from stdout. Stderr is captured as
diagnostic output.

Request:

```json
{
  "schema_version": 1,
  "case_name": "system/transfer/happy-path",
  "programs": [
    {"name": "system", "id": "111...", "builtin": true, "path": null, "sha256": null}
  ],
  "accounts": [
    {"name": "payer", "pubkey": "111...", "lamports": 10000000000,
     "owner": "111...", "executable": false, "data": "hex:"}
  ],
  "payer": "111...",
  "steps": [
    {"program_id": "111...",
     "accounts": [{"pubkey": "111...", "is_signer": true, "is_writable": true}],
     "data": "hex:0200000000e1f50500000000"}
  ]
}
```

Response:

```json
{
  "schema_version": 1,
  "steps": [
    {
      "outcome": {"kind": "success"},
      "logs": ["Program log: ok"],
      "compute_units": 150,
      "return_data": "hex:",
      "accounts": [
        {"pubkey": "111...", "lamports": 9999999999, "owner": "111...",
         "executable": false, "data": "hex:"}
      ]
    }
  ]
}
```

Outcome variants:

- `{"kind": "success"}`
- `{"kind": "custom", "code": 6001}`
- `{"kind": "vm", "name": "InvalidAccountData"}`
- `{"kind": "backend", "message": "unsupported syscall"}`

The response is rejected if `schema_version` differs, if a step is missing, or if
an account appears twice. Backends must not invent accounts outside the watch set.

## 9. Comparison semantics

For each step, compare in this order:

1. **Outcome**: success versus success, custom versus custom with equal code, or
   vm versus vm with equal normalized name. A different class is a divergence.
2. **Return data**: exact bytes.
3. **Logs**: program output after a documented normalization. Trailing whitespace
   is trimmed, runtime framing such as `Program <id> invoke [1]`,
   `Program <id> consumed ...`, `Program <id> success`, and
   `Program <id> failed: ...` is removed, and a `Program log:` prefix is
   stripped. Log comparison can be disabled per run.
4. **Compute units**: exact by default. A run can set `cu_tolerance`; any delta
   above the tolerance is a divergence, and any delta within it is recorded as an
   observation, not a failure.
5. **Payer fees**: a transaction-level backend charges a fee from the payer and an
   instruction-level backend does not. The comparator adds the cumulative fee
   reported by each backend back to the payer on that side before comparing
   lamports. A transaction fee is not a program divergence.
6. **Environment**: the Agave baseline starts with the Clock sysvar at slot 1
   with all other fields zero, matching qedsvm's Mollusk-derived default. A step
   can override the slot with `clock_slot`. The baseline advances the blockhash
   before each step, so a repeated instruction is a distinct transaction and
   signature deduplication is not compared.
   It runs with the features active on mainnet: LiteSVM's own list plus the
   later activations in `src/backends/litesvm.rs`, last checked on 2026-12-30.
7. **Build diff**: a build-diff run selects one named build per side, executes
   the same accounts and steps on the same VM, and applies rules 1 through 6.
   Program hashes for both builds are recorded in the report. A CU delta across
   builds is expected and must be covered by an explicit `cu_tolerance`; it is
   reported as tolerated, not silently ignored.

After the last step, compare every account in the watch set:

- presence (missing versus unexpected),
- lamports,
- owner,
- executable flag,
- data bytes.

Data divergences include the first differing offset, both lengths, and a short
hex window around the offset.

A case fails if any divergence is found. A backend error fails the run with a
distinct exit code so infrastructure failures are never reported as behavioral
divergences.

## 10. Determinism and reproducibility

- Keypairs are derived as `SHA-256("solean/v1/signer/" || seed)`, so a case with
  the same seed always produces the same address on every machine.
- Program ELF files are hashed with SHA-256 at load time. A case can pin the hash.
- Reports contain no wall-clock timestamp by default. `--timestamp` adds one.
- The generator is a splitmix64 PRNG keyed by an explicit `--seed`.
- A run records backend name, version string, case hash, and program hashes.

## 11. Trust model

A passing run establishes:

- the selected backends accepted the same transactions,
- the selected backends produced the same watched account state,
- the selected backends agreed on outcome class, return data, logs (unless
  disabled), and compute units within the configured tolerance,
- the run can be reproduced from the recorded case, hashes, and versions.

A passing run does not establish:

- that Agave is correct,
- that the Lean source matches the compiled binary,
- that the compiler proofs are sound,
- that the tested corpus covers the reachable state space,
- that no bug exists outside the watch set or the modeled syscalls.

Every report carries this boundary verbatim in a `trust` field.

## 12. Milestones

### M0: specification and skeleton

- This document, `AGENTS.md`, repository scaffolding, CI.
- Acceptance: a new contributor can build, test, and run a case from the README.

### M1: differential harness

- Case parser and validator.
- LiteSVM backend.
- Process backend protocol.
- Comparator, JSON and human reports, CLI.
- Acceptance: a real system-transfer corpus runs on LiteSVM versus LiteSVM and
  passes; a deliberately perturbed backend produces a classified divergence.

### M2: generator and corpus

- Deterministic generator for system transfers and mixed account scenarios.
- Shrinker that minimizes a failing case while preserving the divergence.
- Nightly corpus of at least 1,000 cases.
- Acceptance: the generator is reproducible from a seed; the shrinker reduces a
  synthetic failure to a minimal case with a regression test.

### M3: Lean and qedsvm integration

- Adapter for `qedsvm` execution through the batch protocol.
- Adapter for a `lean-svm` model runner when one is published.
- Corpus of the eight `lean-svm` examples plus `percolator-lean`.
- Acceptance: at least one real divergence or an explicit "no divergence" report
  over a pinned corpus, with hashes and versions.

### M4: release qualification pack

- TCB report, reproducible build attestation, `solana-verify` integration.
- Acceptance: an external team can reproduce a report from a commit hash.

## 13. Acceptance criteria for v0.1

- `cargo fmt --check`, `cargo clippy -- -D warnings`, and `cargo test` pass.
- `solean doctor` reports the available toolchain without failing.
- `solean validate` rejects malformed cases with actionable errors.
- `solean run` supports `litesvm` and `cmd:<program>` backends.
- A case can be run against two backends and produce a deterministic JSON report.
- A case can declare two builds of one program and `build-diff` can compare them.
- The repository contains at least one working example case and one end-to-end
  test that proves a divergence is detected.

## 14. Risks

| Risk | Mitigation |
| --- | --- |
| `lean-svm` changes daily | Pin commits in cases and reports; keep adapters thin |
| qedsvm coverage is path scoped | Treat it as one oracle, never the only one |
| CU accounting differs by version | Record versions and allow an explicit tolerance |
| Comparator becomes a second source of truth | Compare normalized observations only; never re-execute semantics |
| Grant scope grows into a compiler | Keep compiler work upstream and out of this repo |
| False confidence from a green run | Publish the trust boundary with every report |

## 15. Open questions

- Should the first Lean adapter target `qedsvm`'s Rust executor or its Lean
  interpreter?
- Do we need transaction-level comparison (fees, signatures) or is
  instruction-level enough for v1?
- Should the corpus live in this repository or in a separate `solean-corpus`?
- Which license should the corpus use if it includes third-party programs?
