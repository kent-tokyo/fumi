#!/usr/bin/env bash
# Builds dist/: the WASM core (via wasm-bindgen) plus the JS sources.
# Requires: rustup target wasm32-unknown-unknown, wasm-bindgen-cli matching
# the wasm-bindgen version in Cargo.lock. wasm-opt is used when available.
set -euo pipefail
pkg="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$pkg/../.." && pwd)"

# fumi_wasm: the core. fumi_pdf_wasm: PDF, loaded only when a PDF is opened.
# fumi_djvu_wasm: DjVu, loaded only when one is opened.
# fumi_archive_wasm: CBR / CB7, loaded only when one is opened.
# fumi_convert_wasm: FB2 / MOBI / AZW3 to EPUB, loaded only when one is opened.
# fumi_text_wasm: plain text / Markdown / HTML to EPUB, loaded only when one is opened.
# fumi_gaiji_wasm: JIS X 0213 characters, loaded only for an Aozora Bunko text with notes on them.
# fumi_legacy_wasm: CHM / UMD / PalmDOC / zTXT / TCR, loaded only when one is opened.
cargo build --manifest-path "$root/Cargo.toml" -p fumi-wasm -p fumi-pdf-wasm -p fumi-djvu-wasm -p fumi-archive-wasm -p fumi-convert-wasm -p fumi-text-wasm -p fumi-legacy-wasm -p fumi-gaiji-wasm --target wasm32-unknown-unknown --release
rm -rf "$pkg/dist"
mkdir -p "$pkg/dist/wasm"
for name in fumi_wasm fumi_pdf_wasm fumi_djvu_wasm fumi_archive_wasm fumi_convert_wasm fumi_text_wasm fumi_legacy_wasm fumi_gaiji_wasm; do
  wasm-bindgen --target web --out-dir "$pkg/dist/wasm" \
    "$root/target/wasm32-unknown-unknown/release/$name.wasm"
  wasm="$pkg/dist/wasm/${name}_bg.wasm"
  if command -v wasm-opt >/dev/null; then
    wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
      --enable-mutable-globals "$wasm" -o "$wasm"
  fi
  raw=$(wc -c < "$wasm"); gz=$(gzip -9c "$wasm" | wc -c)
  echo "${name}_bg.wasm: $raw bytes ($gz gzipped)"
done
cp "$pkg"/src/*.js "$pkg"/src/*.d.ts "$pkg/dist/"
# The license files go into the npm package next to package.json.
cp "$root"/LICENSE-MIT "$root"/LICENSE-APACHE "$root"/llms.txt "$pkg/"
