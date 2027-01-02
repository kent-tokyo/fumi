#!/usr/bin/env bash
# fumi is pure Rust: fails when a crate that compiles or links C, C++ or
# assembly files is in the dependency tree, dev and build dependencies
# included, on the web or a desktop platform.
set -euo pipefail
cd "$(dirname "$0")/.."

# What build scripts use to compile or find native code. (-sys crates that
# only declare the operating system's own API, such as windows-sys, are fine.)
native='cc|cmake|bindgen|pkg-config|vcpkg|nasm-rs|autotools|cxx|cxx-build|alloca'
found=0
for target in wasm32-unknown-unknown x86_64-unknown-linux-gnu aarch64-apple-darwin x86_64-pc-windows-msvc; do
  tree=$(cargo tree --locked --workspace --edges all --target "$target" --prefix none --format '{p}')
  for crate in $(awk '{print $1}' <<<"$tree" | grep -xE "$native" | sort -u); do
    echo "error: $crate is in the dependency tree for $target:"
    cargo tree --locked --workspace --edges all --target "$target" --invert "$crate" --depth 4
    found=1
  done
done
if [ "$found" = 0 ]; then echo "No native code in the dependency tree."; fi
exit "$found"
