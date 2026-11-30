#!/bin/sh
set -eu

# Build the conformance fixture with the installed Solana platform tools.
# The resulting .so is checked in so CI does not need the Solana toolchain.

cd "$(dirname "$0")"
cargo build-sbf --arch v3
cp target/deploy/solean_counter.so counter.so
sha256sum counter.so 2>/dev/null || shasum -a 256 counter.so
