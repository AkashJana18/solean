# AGENTS.md

Instructions for agents and contributors working in `solean`.

## What this repository is

`solean` is an independent differential conformance harness for Lean-on-Solana
artifacts. It executes the same scenario on two SVM backends and reports
behavioral divergences. The baseline is Agave through LiteSVM. Candidates are
`qedsvm`, `lean-svm` adapters, or any process that speaks the backend protocol.

Read `SPEC.md` before changing behavior. The spec is the source of truth.

## Commands

```bash
cargo build
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo run -- doctor
cargo run -- validate --case cases/system-transfer.toml
cargo run -- run --case cases/system-transfer.toml \
  --baseline litesvm --candidate litesvm
cargo run -- corpus --dir cases --baseline litesvm --candidate litesvm
cargo run -- generate --seed 42 --count 25 --out /tmp/solean-cases
```

Install the local git hook once:

```bash
git config core.hooksPath .githooks
```

## Layout

| Path | Responsibility |
| --- | --- |
| `src/case.rs` | Case schema, parsing, validation, fixture preparation |
| `src/backend.rs` | Backend and session traits, normalized observation types |
| `src/backends/litesvm.rs` | Agave/LiteSVM baseline |
| `src/backends/cmd.rs` | Out-of-process batch protocol adapter |
| `src/backends/perturb.rs` | Test-only backend that injects known differences |
| `src/compare.rs` | Divergence classification and verdicts |
| `src/corpus.rs` | Corpus discovery, aggregate runs, exit codes |
| `src/report.rs` | Deterministic JSON and human reports |
| `src/generate.rs` | Seeded case generator |
| `src/shrink.rs` | Case shrinker |
| `src/main.rs` | CLI wiring only, no domain logic |
| `cases/` | Checked-in example cases |
| `tests/` | End-to-end and protocol tests |

## Invariants

1. Every commit must build and pass `cargo test`.
2. Domain logic lives in the library, not in `main.rs`.
3. Library code returns `Result` with context. No `unwrap` or `expect` outside
   tests, except for infallible conversions that are documented.
4. Unknown fields in case files are rejected. Silent typos weaken tests.
5. Reports are deterministic by default. Do not add timestamps, random IDs, or
   hash map iteration order to output.
6. Never compare accounts outside the watch set. Internal sysvars and fee
   accounts are not behavioral evidence.
7. A backend error is not a divergence. Use the distinct error path and exit code.
8. Every report includes the trust boundary from `SPEC.md` section 11.
9. The harness never re-implements SVM semantics to decide a comparison. It only
   normalizes and compares observations.
10. Public schema changes require a `schema_version` bump and a migration note.

## Adding a backend

1. Read the backend and session traits in `src/backend.rs`.
2. Prefer the out-of-process `cmd` protocol. Add an in-process backend only when
   the VM is a Rust library with a stable API.
3. Normalize outcomes into `Outcome`. Do not leak backend-specific error strings
   into the `custom` variant.
4. Add a unit test with a fixture that succeeds and one that fails.
5. Add the backend to `doctor` with the version command used to detect it.
6. Document the backend in `README.md`.

## Adding a case

1. Start from an example in `cases/`.
2. Use named accounts. Add `signer_seed` only for accounts that must sign.
3. Pin program hashes for any non-builtin program.
4. Keep cases small enough to debug by hand. Generators exist for volume.
5. Run `solean validate` before committing.

## Code style

- Rust 2021, `rustfmt` defaults.
- Prefer explicit types at module boundaries.
- Use `thiserror` for library errors and `anyhow` in the CLI.
- Name divergence kinds after the observed fact, not the suspected cause.
- Comments explain why, not what.
- No em dashes or en dashes in any file. This is a hard rule. Use commas,
  colons, parentheses, or a new sentence.

Run the dash check before publishing prose:

```bash
python3 - <<'PY'
from pathlib import Path
bad = {0x2014, 0x2013, 0x2012, 0x2015, 0x2212, 0x2010, 0x2011}
for p in Path(".").rglob("*"):
    if p.is_file() and ".git" not in p.parts and "target" not in p.parts:
        try:
            text = p.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        hits = [hex(ord(c)) for c in text if ord(c) in bad]
        if hits:
            print(f"{p}: {hits}")
PY
```

## Commits

Conventional Commits, one concern per commit:

```
feat(core): add case validation
fix(compare): normalize custom program errors
test(litesvm): cover insufficient funds transfer
docs(spec): define watch set semantics
chore(ci): cache cargo registry
```

Rules:

- The subject is imperative, lower case after the type, at most 72 characters.
- The body explains the why and lists the verification command.
- A commit that changes behavior includes a test.
- Do not mix formatting-only changes with behavior changes.
- Do not commit generated reports, `target/`, or secrets.

## Definition of done

A change is done when:

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and
  `cargo test` pass;
- new behavior has a test that fails without the change;
- `SPEC.md` is updated if semantics changed;
- `README.md` is updated if the user interface changed;
- the dash check is clean.
