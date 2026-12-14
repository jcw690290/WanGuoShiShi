#!/bin/sh
set -eu
cd "$(dirname "$0")"
export RUSTFLAGS="-C link-arg=--initial-memory=3145728 -C link-arg=--max-memory=3145728"
cargo build --locked --examples --target wasm32v1-none --release
mkdir -p ../dist
for name in education scholarship; do
  python3 ../pack.py "$name.json" "target/wasm32v1-none/release/examples/$name.wasm" "../dist/$name.wgss-plugin"
done
