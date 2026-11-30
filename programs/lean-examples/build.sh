#!/bin/sh
set -eu

REV="${LEAN_SVM_REV:-1f8b0572a391a258e5c419b3c0f0830b5006d39e}"
DIR="$(cd "$(dirname "$0")" && pwd)"
WORK="${LEAN_SVM_DIR:-${TMPDIR:-/tmp}/solean-lean-svm}"

if [ ! -d "$WORK/.git" ]; then
    git clone https://github.com/aeyakovenko/lean-svm.git "$WORK"
fi

git -C "$WORK" fetch --depth 1 origin "$REV"
git -C "$WORK" checkout --detach "$REV"
(cd "$WORK" && lake build)

for example in Noop Vault HashCheck; do
    lower=$(printf '%s' "$example" | tr '[:upper:]' '[:lower:]')
    (cd "$WORK" && lake exe lean-svm build "Examples.$example" "Examples.$example.entrypoint" -o "$DIR/$lower.so")
done

shasum -a 256 "$DIR"/*.so 2>/dev/null || sha256sum "$DIR"/*.so
