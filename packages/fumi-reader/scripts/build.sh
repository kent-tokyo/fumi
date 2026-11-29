#!/usr/bin/env bash
# Builds dist/: the WASM core (via wasm-bindgen) plus the JS sources.
# Requires: rustup target wasm32-unknown-unknown, wasm-bindgen-cli matching
# the wasm-bindgen version in Cargo.lock. wasm-opt is used when available.
set -euo pipefail
pkg="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$pkg/../.." && pwd)"

cargo build --manifest-path "$root/Cargo.toml" -p fumi-wasm --target wasm32-unknown-unknown --release
rm -rf "$pkg/dist"
mkdir -p "$pkg/dist/wasm"
wasm-bindgen --target web --out-dir "$pkg/dist/wasm" \
  "$root/target/wasm32-unknown-unknown/release/fumi_wasm.wasm"
wasm="$pkg/dist/wasm/fumi_wasm_bg.wasm"
if command -v wasm-opt >/dev/null; then
  wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals "$wasm" -o "$wasm"
fi
cp "$pkg"/src/*.js "$pkg/dist/"
raw=$(wc -c < "$wasm"); gz=$(gzip -9c "$wasm" | wc -c)
echo "fumi_wasm_bg.wasm: $raw bytes ($gz gzipped)"
