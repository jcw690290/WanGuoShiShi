#!/bin/sh
set -eu
cd "$(dirname "$0")"
export RUSTFLAGS="-C link-arg=--initial-memory=6291456 -C link-arg=--max-memory=6291456"
cargo build --release --locked --target wasm32v1-none --workspace --exclude world
cargo build --release --locked --target wasm32v1-none -p world --examples
