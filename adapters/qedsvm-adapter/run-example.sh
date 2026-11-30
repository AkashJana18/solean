#!/bin/sh
set -eu

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ADAPTER="${1:-${QEDSVM_DIR:-${TMPDIR:-/tmp}/solean-qedsvm}/solean-adapter/target/release/solean-qedsvm-adapter}"

if [ ! -x "$ADAPTER" ]; then
    echo "adapter not found at $ADAPTER" >&2
    echo "run ./install.sh first, or pass the adapter path as the first argument" >&2
    exit 2
fi

exec cargo run --quiet --manifest-path "$ROOT/Cargo.toml" -- run \
    --case "$ROOT/cases/lean-counter.toml" \
    --baseline litesvm \
    --candidate "cmd:$ADAPTER"
