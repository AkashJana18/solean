#!/bin/sh
set -eu

# Build the external matcher fixture with the installed Solana platform tools.
# The resulting .so is checked in so CI does not need the Solana toolchain.

cd "$(dirname "$0")"
cargo build-sbf --arch v3
cp target/deploy/solean_matcher.so matcher.so
sha256sum matcher.so 2>/dev/null || shasum -a 256 matcher.so
