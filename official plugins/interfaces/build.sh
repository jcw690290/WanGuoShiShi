#!/bin/sh
set -eu
here=$(dirname "$0")
sh "$here/plain/build.sh"
mkdir -p "$here/packages"
for module in classic leader plain map; do
    python3 "$here/../../sdk/pack.py" "$here/$module/manifest.json" - "$here/packages/$module.wgss-plugin"
done
