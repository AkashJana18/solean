#!/bin/sh
set -eu

# Release qualification for the pinned corpus and the build-diff cases.
# Run from anywhere; the script uses the repository root.

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/target/qualify"
mkdir -p "$OUT"

cd "$ROOT"
cargo build --quiet

cargo run --quiet -- corpus \
    --dir cases \
    --baseline litesvm \
    --candidate litesvm \
    --summary "$OUT/all.json" \
    --html "$OUT/all.html"

cargo run --quiet -- corpus \
    --dir cases/qedsvm \
    --baseline litesvm \
    --candidate litesvm \
    --summary "$OUT/qedsvm-compatible.json" \
    --html "$OUT/qedsvm-compatible.html"

cargo run --quiet -- build-diff \
    --case build-diff/counter-v0-v3.toml \
    --baseline-build v0 \
    --candidate-build v3 \
    --report "$OUT/counter-build-diff.json"

cargo run --quiet -- build-diff \
    --case build-diff/anchor-vault-v0-v3.toml \
    --baseline-build v0 \
    --candidate-build v3 \
    --report "$OUT/anchor-vault-build-diff.json"

echo "qualification passed; reports in $OUT"
