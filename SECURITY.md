# Security policy

`solean` is a testing and evidence tool. It is not a wallet, validator, or
custody product, and it makes no mainnet safety claim.

## Reporting a vulnerability

Use GitHub private vulnerability reporting on this repository. Do not open a
public issue for a vulnerability in the harness, the case parser, or the backend
protocol.

Include:

- the affected version or commit,
- a minimal reproduction,
- the impact on a user who trusts a report,
- whether a crafted case or adapter can cause code execution, path traversal, or
  a false pass.

## Scope

In scope:

- case parsing and path resolution,
- program hash verification,
- the process backend protocol,
- report integrity and false-pass conditions,
- denial of service through a crafted case or adapter.

Out of scope:

- bugs in Agave, LiteSVM, qedsvm, or `lean-svm`,
- the correctness of a program under test,
- mainnet deployment decisions.

Report upstream VM issues to the relevant project.

## Design rule

A false pass is the most serious class of bug in this project. If a change can
make an unverified run look verified, it needs a test and a reviewer.
