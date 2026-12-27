#!/bin/sh
# Prints the version, and fails if the files that hold it disagree.
set -eu
cd "$(dirname "$0")/.."
main=$(sed -n 's/^version = "\(.*\)"/\1/p' rust/Cargo.toml | head -1)
js=$(sed -n 's/.*"version": "\(.*\)".*/\1/p' rust/crates/wasm/js/package.json)
lock=$(grep -A1 '^name = "mermarch"$' rust/Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
if [ "$main" != "$js" ] || [ "$main" != "$lock" ]; then
    echo "versions disagree: Cargo.toml $main, package.json $js, Cargo.lock $lock" >&2
    exit 1
fi
echo "$main"
