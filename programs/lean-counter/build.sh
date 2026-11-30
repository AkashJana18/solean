#!/bin/sh
set -eu

# Rebuild the Lean counter fixture from a pinned lean-svm commit.
# Requires elan, lake, and network access for the first build.

REV="${LEAN_SVM_REV:-1f8b0572a391a258e5c419b3c0f0830b5006d39e}"
DIR="$(cd "$(dirname "$0")" && pwd)"
WORK="${TMPDIR:-/tmp}/solean-lean-svm"

if [ ! -d "$WORK/.git" ]; then
    git clone https://github.com/aeyakovenko/lean-svm.git "$WORK"
fi

git -C "$WORK" fetch --depth 1 origin "$REV"
git -C "$WORK" checkout --detach "$REV"
(cd "$WORK" && lake build)
(cd "$WORK" && lake exe lean-svm build Examples.Counter Examples.Counter.entrypoint -o "$DIR/counter.so")

shasum -a 256 "$DIR/counter.so" 2>/dev/null || sha256sum "$DIR/counter.so"
