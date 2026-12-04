#!/usr/bin/env bash
# Build into dist/curve-generator/ (plugin.wasm + plugin.json). Needs rust + wasm32-unknown-unknown + wasm-tools.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --lib --target wasm32-unknown-unknown
out=dist/curve-generator
rm -rf "$out"; mkdir -p "$out"
wasm-tools component new target/wasm32-unknown-unknown/release/curve_generator.wasm -o "$out/plugin.wasm"
cp plugin.json "$out/"; cp -r icons "$out/"
echo "built $out"
