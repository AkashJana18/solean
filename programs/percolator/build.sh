#!/bin/sh
set -eu

LEAN_SVM_REV="${LEAN_SVM_REV:-1f8b0572a391a258e5c419b3c0f0830b5006d39e}"
PERC_REV="${PERC_REV:-9431d6216fa59b9db422c14d8bc6898253835937}"
DIR="$(cd "$(dirname "$0")" && pwd)"
WORK="${PERC_WORK:-${TMPDIR:-/tmp}/solean-percolator}"

mkdir -p "$WORK"

if [ ! -d "$WORK/lean-svm/.git" ]; then
    git clone https://github.com/aeyakovenko/lean-svm.git "$WORK/lean-svm"
fi
if [ ! -d "$WORK/percolator-lean/.git" ]; then
    git clone https://github.com/aeyakovenko/percolator-lean.git "$WORK/percolator-lean"
fi

git -C "$WORK/lean-svm" fetch --depth 1 origin "$LEAN_SVM_REV"
git -C "$WORK/lean-svm" checkout --detach "$LEAN_SVM_REV"
git -C "$WORK/percolator-lean" fetch --depth 1 origin "$PERC_REV"
git -C "$WORK/percolator-lean" checkout --detach "$PERC_REV"

(cd "$WORK/lean-svm" && lake build)
(cd "$WORK/percolator-lean" && lake build Percolator.Program)
(cd "$WORK/percolator-lean" && lake exe lean-svm build Percolator.Program Percolator.Program.entrypoint -o "$DIR/percolator.so")

shasum -a 256 "$DIR/percolator.so" 2>/dev/null || sha256sum "$DIR/percolator.so"
