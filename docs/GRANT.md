# Grant scope: independent release qualification for Lean on Solana

Status: draft. This document describes a scoped grant proposal for the `solean`
repository. It is not a claim that the work is complete.

## Summary

`solean` is an independent differential conformance harness for Solana
artifacts. It executes the same scenario on Agave and a second SVM, or on two
builds of the same program, then reports every behavioral divergence with a
minimized reproduction. The qedsvm adapter, all eight `lean-svm` examples, a
direct token transfer case, and all 24 `percolator-lean` operations already
work cross-implementation. This grant extends that to a nightly
qualification run and a release pack, so a Lean compiler change can be qualified
with evidence instead of a self-reported test run.

## Why now

- `lean-svm` shipped on 2026-11-25 with 107 compiler theorems and an explicit
  "not audited, research only" warning.
- `lean-svm-jit` reported all 436 official sBPF tests passing on 2026-11-29.
- `qedsvm` provides an independent Lean model of the VM, and `solanalib` provides
  shared runtime models.
- SIMD-0500 makes sBPF v3 the only format accepted for new deployments and
  upgrades, so every team is rebuilding and needs equivalence evidence.

The ecosystem has compilers, models, and proofs. It does not have a public,
reproducible way to compare a compiled artifact with Agave on inputs nobody hand
picked.

## What already works

- Versioned TOML case format with strict validation and program hash pinning.
- LiteSVM baseline, which embeds Agave 4.3.2.
- Out-of-process backend protocol for qedsvm or a Lean runner.
- Divergence classification for outcomes, logs, compute units, return data, and
  watched accounts.
- Deterministic JSON and human reports with an explicit trust boundary.
- Seeded generator and a shrinker that minimizes a failing case.
- Corpus runs with per-case reports and CI-friendly exit codes.
- A custom sBPF v3 fixture that mutates account data, returns data, and rejects an
  unknown instruction, executed through the harness.
- All eight `lean-svm` examples compiled at commit `1f8b057` to sBPF v3:
  Counter, Noop, Vault, HashCheck, Amm, BondingCurve, DutchAuction, and Lending.
- A working qedsvm adapter and an 18-case cross-implementation pass: Agave and
  qedsvm agree on all eight examples, a direct SPL Token and Token-2022 transfer
  case, and the `percolator-lean` lifecycle. Token programs are loaded from
  pinned ELFs so both sides run the same bytes.
- `percolator-lean` `InitDex` plus all 24 operations in the corpus:
  fee update, portfolio creation, collateral deposit and withdraw, market
  creation, an oracle update, market-admin rotation and burn, insurance deposit
  and withdraw, market wind-down, resolution, tombstone, and rent reclaim, a
  bilateral trade open and close, and leg refresh, including System and Token
  CPIs.
- A build-diff mode for sBPF v0 versus v3, proven on the Rust counter and a real
  Anchor token vault. The counter has identical behavior with a 6 CU delta per
  step; the Anchor vault has identical state and event data with 14 to 22 CU
  deltas.
- LeanClient's `leansol` as a third backend. Noop, Vault, and HashCheck agree
  with Agave in Ubuntu CI.
- Milestone 1 is complete: all eight examples and the Percolator cases are
  pinned, with Agave reports and an 18-case qedsvm-compatible subset.
- A test suite covering the parser, comparator, reports, generator, shrinker,
  corpus runner, LiteSVM backend, protocol adapter, and CLI.

## What is missing

1. A public pass-rate trend page and a divergence triage queue. The nightly
   workflow, dashboard, run history, and conformance report exist; a trend page
   and a triage queue do not.
2. A trust report that records the Lean kernel, compiler passes, linker, loader,
   and syscall model assumptions and their proof boundary. The pinned versions
   and hashes are already in `docs/CONFORMANCE.md`.
3. A reproducible build attestation tied to `solana-verify`.

## Milestones

### Milestone 1: corpus and first report (4 weeks)

Milestone 1 is complete. The eight `lean-svm` examples and the Percolator cases
are pinned, the Agave reports are published, the qedsvm-compatible subset is
green, the full conformance report with hashes and versions is published at
`docs/CONFORMANCE.md`, and the nightly workflow reproduces the run on CI.

Deliverable: pinned corpus, public report, and an independent reproduction.

### Milestone 2: continuous corpus (4 weeks)

Milestone 2 is complete in the repository:

- The nightly workflow runs 1,000 generated Lean counter cases on Agave, 250 on
  LeanClient, the 34-case pinned corpus, the 18-case qedsvm suite, and both
  build diffs, and uploads JSON summaries and HTML dashboards.
- The generator has `system-transfer`, `system-edge`, `counter`, and
  `lean-counter` profiles and is seeded, so every nightly run reproduces.
- The qedsvm adapter covers all 24 `percolator-lean` operations, including token
  programs loaded from pinned ELFs.
- The release qualification gate exists as `scripts/qualify.sh` and the reusable
  `qualify.yml` workflow, which a `lean-svm` release job can call.

Deliverable: nightly corpus, dashboard, and CI integration.

### Milestone 3: release qualification pack (4 weeks)

- Write the trust report: Lean kernel, compiler passes, linker, loader, syscall
  models, and the assumptions behind each.
- Add reproducible build attestations and `solana-verify` integration.
- Onboard one external protocol team and one auditor.
- Publish an audit-ready pack that a third party can reproduce from a commit.

Deliverable: trust report, attestation, and two external reproductions.

Milestones 2 and 3 are contingent on milestone 1 and are scoped and priced after
the first report.

## Budget

This proposal asks for milestone 1 only: four weeks, one engineer, test
infrastructure, and a public report. The amount is shared with the reviewer and
is scoped to the deliverables above. Later milestones are priced after the first
report, when the corpus size and the remaining gaps are known.

The work is Apache-2.0 and public from the first commit. A smaller first check is
preferred over a large upfront commitment.

## Success metrics

- Number of Lean programs covered by the corpus.
- Number of divergences found and confirmed by upstream maintainers.
- Number of divergences closed.
- Pass rate on the pinned corpus over time.
- Number of external teams running the harness in CI.
- Number of reports reproduced by a third party from the recorded hashes.

## Why this team

The repository already contains the harness, tests, protocol, generator, shrinker,
corpus runner, and a real sBPF v3 fixture. The proposal is a scoped extension of
working code, not a plan to start from zero.

## Risks

| Risk | Mitigation |
| --- | --- |
| `lean-svm` changes daily | Pin commits and adapters; do not fork the compiler |
| qedsvm coverage is path scoped | Use it as one oracle; Agave remains the baseline |
| CU accounting differs by release | Record versions and require an explicit tolerance |
| A green run creates false confidence | Publish the trust boundary with every report |
| Scope grows into compiler work | Keep compiler changes upstream and out of this repo |

## Ask

Fund milestone 1 only. A 30-minute technical call is enough to agree on the
adapter surface and the first corpus. The result is a public report that shows
whether a Lean artifact agrees with Agave, with every assumption written down.
