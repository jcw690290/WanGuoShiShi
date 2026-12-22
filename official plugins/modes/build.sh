#!/bin/sh
set -eu
cd "$(dirname "$0")"
export RUSTFLAGS="-C link-arg=--initial-memory=3145728 -C link-arg=--max-memory=3145728"
cargo build --locked --release --examples --target wasm32v1-none --target-dir target
mkdir -p packages
for name in strategy leader people; do
  python3 ../../sdk/pack.py "$name.json" "target/wasm32v1-none/release/examples/$name.wasm" "packages/$name.wgss-plugin"
done
