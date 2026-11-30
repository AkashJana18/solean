# Contributing

Read `SPEC.md` for the contract and `AGENTS.md` for repository conventions.

## Setup

```bash
cargo build
cargo test
git config core.hooksPath .githooks
```

## Before opening a pull request

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 scripts/check-dashes.py
```

A behavior change needs a test that fails without it. A schema change needs a
`schema_version` bump and a note in `SPEC.md`.

## Good first contributions

- Add an adapter for a VM that speaks the batch protocol.
- Add a case that exercises a failure mode not covered today.
- Improve the differential detail for a divergence class.
- Add a corpus fixture with a pinned program hash.

## Reporting a divergence

Include:

- the case file,
- the program hashes,
- both backend versions,
- the JSON report,
- the exact command used.

Do not include secrets, private keys, or mainnet transactions with personal data.
