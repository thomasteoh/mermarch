#!/bin/sh
# Builds js/mermarch.wasm. It needs the wasm32-unknown-unknown target.
set -e
cd "$(dirname "$0")/../.."
cargo build --locked --profile web -p mermarch-wasm --target wasm32-unknown-unknown "$@"
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/web/mermarch_wasm.wasm" crates/wasm/js/mermarch.wasm
