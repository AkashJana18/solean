#!/bin/sh
set -eu

# Build the Anchor vault for both sBPF targets used by the build-diff case.

cd "$(dirname "$0")"

cargo build-sbf --arch v0
cp target/deploy/anchor_vault.so anchor_vault-v0.so

cargo build-sbf --arch v3
cp target/deploy/anchor_vault.so anchor_vault-v3.so

sha256sum anchor_vault-v0.so anchor_vault-v3.so 2>/dev/null || shasum -a 256 anchor_vault-v0.so anchor_vault-v3.so
