# Trust model

`solean` produces evidence, not proof. This document states exactly what a report
rests on so a reader can decide whether the evidence is strong enough for their
purpose.

## What is compared

For each step:

- the outcome class: success, a custom program error code, a VM error, or a
  backend error;
- return data;
- program logs after runtime framing is removed, unless disabled;
- compute units, with an optional tolerance;
- every account in the watch set: presence, lamports, owner, executable flag, and
  data bytes;
- payer lamports after the cumulative transaction fee is added back on each side.

In a build-diff run, the two sides are two builds of the same program on the same
VM, not two independent implementations. A pass means the two builds agreed on
the tested inputs. It does not mean the program is correct or that the compiler
is sound.

The watch set is the union of declared accounts and accounts referenced by a
step. Internal sysvars, fee accounts, and loader accounts are not compared.

## Trusted layers

| Layer | Trusted for a run? | Recorded evidence |
| --- | --- | --- |
| Lean kernel | Yes | Lean toolchain version from `lean-toolchain` |
| `lean-svm` compiler passes | Yes, subject to its proofs | Pinned compiler commit |
| ELF linker and writer | Yes | Program SHA-256 |
| Agave runtime | Yes, as the behavioral baseline | LiteSVM and Agave versions |
| qedsvm model | Yes, as a second oracle | Adapter version and pinned commit |
| Case input | Not trusted | Case SHA-256 |
| Comparator | Yes | `solean` version and compare config |

A report should record every value in the last column. The current report records
the tool version, backend versions, case hash, program hashes, and compare
configuration. It does not yet record the Lean toolchain or the compiler commit;
that lands with the Lean adapter milestone.

## What a pass establishes

A passing run establishes that the selected backends agreed on:

- the tested inputs,
- the watched accounts,
- the outcome class,
- return data,
- logs, unless disabled,
- compute units, within the configured tolerance.

## What a pass does not establish

A passing run does not establish:

- that Agave is correct;
- that Lean source matches the compiled binary;
- that the compiler proofs are sound;
- that an adapter implements the same semantics as the VM it wraps;
- that the corpus covers the reachable state space;
- that no bug exists outside the watch set or the modeled syscalls;
- that a program is safe to deploy with real funds.

A proof is about a model. A conformance run is about tested inputs. Neither
replaces an audit.

## Failure taxonomy

- **Divergence**: the backends disagree. This is the product.
- **Backend error**: an adapter crashed, timed out, or returned a malformed
  response. This is infrastructure, not evidence.
- **Case error**: the case could not be parsed, validated, or prepared. This is
  input, not evidence.
- **Expectation**: a declared budget or bound was violated. This is a property of
  one run, not a comparison.

The CLI keeps these separate with exit codes `1` and `2` so CI never reports an
infrastructure failure as a behavioral finding.

## Reproducing a report

A report can be reproduced when the reader has:

1. the same `solean` version,
2. the same case file and program bytes, checked by hash,
3. the same backend versions and adapter commits,
4. the same compare configuration from the report.

The JSON report is the artifact to archive. The human report is a convenience.

## Known gaps

- CU accounting can differ between Agave releases. Use an explicit tolerance and
  record it.
- Log normalization removes known runtime framing and the `Program log:` prefix.
  It does not normalize addresses, timestamps, or program-specific text.
- The fee adjustment assumes the fixture payer is the transaction fee payer. A
  case with a different fee payer needs a dedicated field before it can rely on
  this normalization.
- The baseline starts the Clock at slot 1. Programs that depend on slot
  progression need explicit `clock_slot` values, which are now part of the case
  schema. The Unix timestamp and other Clock fields stay zero.
- Transaction signatures and signature-level deduplication are not compared. The
  baseline advances the blockhash between steps so repeated instructions execute.
- qedsvm does not dispatch builtin System, SPL Token, or Token-2022 as top-level
  programs. System CPIs use its native model; the token cases load pinned ELFs
  instead. A top-level System call would need an ELF or a native entry point.
- Percolator coverage is 16 of 24 operations: `InitDex`, `UpdateCreateFee`,
  `CreateMarket`, `UpdateMarketAuth`, `InitPortfolio`, `DepositCollateral`,
  `WithdrawCollateral`, `DepositInsurance`, `WithdrawInsurance`,
  `StartWindDown`, `ResolveMarket`, `TombstoneMarket`, `CloseAccount`,
  `UpdateOracle`, `Trade`, `RefreshLeg`, `SetPortfolioMatcher`, `Liquidate`,
  `ClearDeadLeg`, `ClaimResolved`, `ForceClosePair`, `SweepSurplus`,
  `ClaimReward`, and `TradeWithMatcher`.
- Build diff compares two builds on one VM. It does not compare two clients, and
  it does not explain why the bytecode changed. Use `sbpf-eye` for the bytecode
  diff and `solean` for the behavioral check.
- CU deltas across builds are expected. A tolerance must be declared in the case
  or on the command line; a tolerance that is too wide can hide a regression.
- The LeanClient adapter parses `leansol run` text. It does not recover return
  data, owner changes, or executable changes, so the current LeanClient evidence
  is limited to cases that avoid them. LeanClient runs only on Linux x86-64.
- The watch set excludes accounts not named by the case. A program that mutates an
  undeclared account will not be caught.
- The process protocol trusts the adapter to report its own compute units and
  logs.
- There is no signature or attestation on reports yet.

These gaps are tracked in `SPEC.md` section 14 and the milestones.
