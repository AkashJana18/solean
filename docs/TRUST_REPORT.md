# Trust report

This report records what `solean` trusts, what each component verifies, and the
assumptions behind every claim in `docs/CONFORMANCE.md`. It is the first
milestone 3 deliverable. Status: published for the pinned versions below.

## Components

| Component | Version | Role | Trust status |
| --- | --- | --- | --- |
| Lean kernel | Lean 4, `leanprover/lean4:v4.36.0` | Checks every Lean proof | Trusted |
| `lean-svm` compiler | `1f8b057` | Lean source to sBPF v3 ELF | 107 public kernel-checked soundness theorems, 0 `sorry`, 0 custom axioms |
| `percolator-lean` | `9431d62` | The 24-operation program under test | Kernel-checked program proofs, not audited |
| Agave runtime | 4.3.2, through LiteSVM 0.18.2 | The behavioral baseline | Trusted reference implementation |
| qedsvm | `8988595` | Independent Lean SVM model | Differential evidence, not a proof of Agave equivalence |
| LeanClient `leansol` | v0.19.0 | Third independent Lean VM | Differential evidence on three cases |
| `solean` harness | 0.16.0 | Normalizes and compares observations | Trusted comparator, documented rules |
| Matcher fixture | in-repo Rust | External program for `TradeWithMatcher` | Conforming fixture, not adversarial |

## Compiler: `lean-svm`

`lean-svm` compiles Lean 4 programs directly from Lean's monomorphic LCNF IR into
sBPF v3 ELF64, with no C runtime, no LLVM, and no heap. Its production passes
(`Lower`, `CodeGen`, `RegAlloc`, `Validate`, `Optimize`, `Peephole`, `Driver`,
`ELF`, and `ISA`) are machine-checked against a formal small-step sBPF v3
(SIMD-0174) semantics: 107 public theorems, 171 including private lemmas, with
zero `sorry` and zero custom axioms. The translation validator removes `RegAlloc`
from the trusted computing base, and `compileEntrypoint_deterministic` proves the
pipeline emits byte-for-byte identical images for identical inputs.

What `solean` adds: the compiler proofs are proofs about a machine model. They do
not prove that the model matches the deployed Agave loader and syscall boundary.
The corpus compares the emitted ELF against Agave on inputs nobody hand picked.

## Linker and ELF

The ELF is emitted by `lean-svm`'s own serializer: ELF64 little-endian, `ET_DYN`,
`EM_BPF`, `e_flags = 3`, zero relocations. The header emission is proven
(`pushEhdr_sbpf_v3_header_exact`). Every fixture in the corpus is pinned by
SHA-256, and the harness refuses to run a program whose bytes do not match the
pinned digest, so a stale binary cannot silently change a result.

## Loader and syscalls

The baseline runs under Agave's loader and syscall implementation through
LiteSVM. The candidate runs under qedsvm's Lean model, which mirrors Firedancer's
builtin registry, implements native System, ComputeBudget, BPF Loader v3
Upgradeable, and the signature precompiles, and serves the seven sysvar buffers
pinned to Mollusk's defaults. The qedsvm crate is differentially tested against
Mollusk in its own test suite; `solean` adds independent program-level
comparisons on top of that.

## The three-way comparison

| Claim | Evidence |
| --- | --- |
| The emitted ELF behaves like Agave on the tested inputs | 34 Agave corpus cases, 0 divergences |
| A second, independent VM agrees | 18 qedsvm cases, 0 divergences |
| A third, independent VM agrees | 3 LeanClient cases plus 250 generated cases, 0 divergences |
| The compiler is deterministic across targets | build-diff v0 vs v3 cases, state identical, CU deltas tolerated |
| The full Percolator instruction set behaves the same on both VMs | 24 of 24 operations covered |

## Normalization rules the comparator applies

The harness only normalizes transport differences, never program behavior:

- runtime log framing and `Program log:` prefixes;
- transaction fees added back to the payer;
- low-half exit codes as custom program errors;
- zero-lamport accounts omitted after the transaction boundary;
- the Clock sysvar for `clock_slot`;
- program accounts excluded from the watch set and presented as executable.

Each rule is documented in `docs/ADAPTERS.md`, `docs/FINDINGS.md`, or `SPEC.md`.

## Assumptions

- The Lean kernel is sound.
- Agave 4.3.2 is the correct reference semantics.
- LiteSVM faithfully embeds Agave's loader, syscalls, and builtins.
- qedsvm's unmodeled surfaces (for example, Stake, Vote, ZK ElGamal Proof) are
  not reachable by the corpus programs.
- The watch set contains every account whose state the cases care about.

## What is not established

- No proof that either VM is correct in general.
- No proof that the Lean source matches the compiled binary beyond the compiler
  theorems and the tested behavior.
- No coverage of the full input space of any program.
- No audit. A pass is evidence for the tested inputs.

## Reproduce

```bash
git clone https://github.com/AkashJana18/solean
cd solean
./scripts/qualify.sh
```

The full qedsvm suite needs the adapter build documented in
`adapters/qedsvm-adapter/README.md`. The nightly workflow reproduces everything
on Ubuntu and publishes the summaries as artifacts.
