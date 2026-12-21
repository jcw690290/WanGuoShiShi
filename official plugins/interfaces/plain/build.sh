#!/bin/sh
set -eu
cd "$(dirname "$0")"
export RUSTFLAGS="-C link-arg=--initial-memory=2097152 -C link-arg=--max-memory=2097152"
cargo build --locked --target wasm32v1-none --release --target-dir ../../target/plain
mkdir -p assets
cp ../../target/plain/wasm32v1-none/release/plain_controller.wasm assets/ui.wasm
