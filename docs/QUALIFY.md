# Release qualification

`scripts/qualify.sh` is a repeatable gate for the pinned corpus and the
build-diff cases. It exits non-zero on a divergence, a case error, or a failed
build diff.

## Local

```bash
./scripts/qualify.sh
```

Reports are written to `target/qualify/`:

- `all.json` and `all.html`: the full Agave corpus;
- `qedsvm-compatible.json` and `.html`: the qedsvm-compatible subset on Agave;
- `counter-build-diff.json`: the Rust counter v0 versus v3;
- `anchor-vault-build-diff.json`: the Anchor vault v0 versus v3.

## CI

`.github/workflows/qualify.yml` runs the same script. It supports
`workflow_dispatch` and `workflow_call`, so another repository can invoke it as a
reusable workflow.

```yaml
jobs:
  qualify:
    uses: AkashJana18/solean/.github/workflows/qualify.yml@main
```

The workflow uploads `target/qualify/` as an artifact.

## Nightly corpus

`.github/workflows/nightly.yml` runs at 04:00 UTC and on `workflow_dispatch`. It
has three jobs:

| Job | Input | Candidate | Cases |
| --- | --- | --- | --- |
| `agave` | generated Lean counter, seed 99 | Agave | 1,000 |
| `agave` | `cases/` | Agave | 34 |
| `agave` | build-diff pairs | Agave | 2 |
| `qedsvm` | `cases/qedsvm/` | qedsvm `8988595` | 18 |
| `leanclient` | generated Lean counter, seed 99 | LeanClient 0.19.0 | 250 |

The generated corpus is seeded, so a failing run reproduces with:

```bash
cargo run -- generate --seed 99 --count 1000 --profile lean-counter \
  --out target/nightly/agave-cases
cargo run -- corpus --dir target/nightly/agave-cases \
  --baseline litesvm --candidate litesvm
```

Each job uploads its JSON summaries and HTML dashboards. The pass rate is the
`passed / total` ratio in the summary. A divergence or a case error fails the
job, so a red nightly run is the published signal.

The `publish` job aggregates the summaries into `docs/status/history.json` and
commits one entry per day. `docs/status/index.html` renders the history, so
enabling GitHub Pages on `docs/` turns it into the public trend page.

Local timing on an M-series laptop: 1,000 generated cases on Agave take about 50
seconds. The qedsvm job builds the Lean VM on the first run and caches the checkout and
its `.lake` build afterwards. The LeanClient job is slower because each case starts a process.

## What the gate covers

- 34 pinned cases on Agave.
- The 18 qedsvm-compatible cases on Agave.
- The Rust counter build diff.
- The Anchor vault build diff.

## What it does not cover

- It does not rebuild `lean-svm` or the fixtures. To qualify a new compiler
  commit, rebuild the fixtures, update their pinned hashes, and rerun the gate.
- The qualification gate runs the qedsvm-compatible subset on Agave. The nightly
  workflow builds the adapter and runs the same subset on qedsvm.
- It is not an audit or a proof. A pass is evidence for the tested inputs.
