#!/bin/sh
set -eu
cd "$(dirname "$0")"
python3 prepare.py
export RUSTFLAGS="-C link-arg=--initial-memory=3145728 -C link-arg=--max-memory=3145728"
cargo build --locked --examples --target wasm32v1-none --release
mkdir -p packages
for name in earth opening; do
  python3 ../../sdk/pack.py "$name.json" - "packages/$name.wgss-plugin"
done
for name in calendar world population ai ui; do
  python3 ../../sdk/pack.py "$name.json" "target/wasm32v1-none/release/examples/$name.wasm" "packages/$name.wgss-plugin"
done
