#!/bin/sh
set -eu

# Build the same counter for both sBPF versions used by the build-diff case.

cd "$(dirname "$0")"

cargo build-sbf --arch v0
cp target/deploy/solean_counter.so counter-v0.so

cargo build-sbf --arch v3
cp target/deploy/solean_counter.so counter-v3.so

sha256sum counter-v0.so counter-v3.so 2>/dev/null || shasum -a 256 counter-v0.so counter-v3.so
