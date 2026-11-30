#!/bin/sh
set -eu

REV="${QEDSVM_REV:-898859599c83c436365c10ae1b0802ede014ca5b}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
WORK="${QEDSVM_DIR:-${TMPDIR:-/tmp}/solean-qedsvm}"

if [ ! -d "$WORK/.git" ]; then
    git clone https://github.com/QEDGen/qedsvm.git "$WORK"
fi

git -C "$WORK" fetch --depth 1 origin "$REV"
git -C "$WORK" checkout --detach "$REV"

(cd "$WORK" && lake build)

rm -rf "$WORK/solean-adapter"
cp -R "$ROOT/adapters/qedsvm-adapter" "$WORK/solean-adapter"
cargo build --release --manifest-path "$WORK/solean-adapter/Cargo.toml"

echo "$WORK/solean-adapter/target/release/solean-qedsvm-adapter"
