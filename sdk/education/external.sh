#!/bin/sh
# Exercise only the author-facing sources outside of the repository.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/rust" "$work/education"
cp ../rust-toolchain.toml pack.py "$work/"
cp -R rust/src rust/Cargo.toml "$work/rust/"
cp -R education/Cargo.* education/*.json education/examples education/build.sh "$work/education/"
sh "$work/education/build.sh"
mkdir -p dist
cp "$work"/dist/*.wgss-plugin dist/
