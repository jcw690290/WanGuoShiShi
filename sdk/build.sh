#!/bin/sh
set -eu
cd "$(dirname "$0")"
sh build-rust.sh
mkdir -p dist
clang-19 --target=wasm32-unknown-unknown -mcpu=mvp -ffreestanding -nostdlib -Oz -Ic \
  -Wl,--no-entry,--export-memory,--max-memory=2097152,--strip-all \
  counter-c/counter.c -o dist/counter-c.wasm
python3 pack.py counter.json dist/counter-c.wasm dist/counter-c.wgss-plugin
python3 pack.py counter.json target/wasm32v1-none/release/counter_rust.wasm dist/counter-rust.wgss-plugin
python3 pack.py observer.json target/wasm32v1-none/release/observer.wasm dist/observer.wgss-plugin
