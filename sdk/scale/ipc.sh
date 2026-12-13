#!/usr/bin/env bash
# Linux with Xvfb, after the SDK and the bench-smoke release build.
set -euo pipefail
export WGSS_SMOKE=1 GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export XDG_DATA_HOME="$work"
printf -v paths '%s:' "$PWD"/sdk/dist/load.*.wgss-plugin
export WGSS_SMOKE_PACKAGES="${paths%:}"
timeout 420s xvfb-run -a dbus-run-session -- src-tauri/target/release/wgss-host | tee "$work/ipc.log"
python3 - "$work/ipc.log" <<'PY'
import json,sys
lines = [line for line in open(sys.argv[1]) if line.startswith('IPC smoke true: ')]
assert len(lines)==1
rows=json.loads(lines[0].split(': ',1)[1])['years']
for days in (365,28):
    runs=[x for x in rows if x['days']==days]
    assert len(runs)==3 and len({x['digest'] for x in runs})==1
PY
