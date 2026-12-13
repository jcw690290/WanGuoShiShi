"""Build the 20-package workload using the public packager."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

sdk = Path(__file__).resolve().parents[1]
out = sdk / "dist"
wasm = sdk / "target/wasm32v1-none/release/examples/economy.wasm"
regions = [f"load.r{i:02d}" for i in range(17)]
ids = regions + ["load.market", "load.treasury", "load.ai"]
published = dict.fromkeys(regions, "supply") | dict(zip(ids[-3:], ["tax", "balance", "spend"]))
inputs = {"load.market": regions, "load.treasury": ["load.market", "load.ai"], "load.ai": ["load.treasury"]}

with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "manifest.json"
    for name in ids:
        m = json.loads((sdk / "world/production.json").read_text())
        m.update(id=name, name=name, capabilities=[], commands=[],
                 queries=[] if name in regions else [dict(name="total", schema=1)],
                 publishes=[dict(name=published[name], schema=1)],
                 subscribes=[dict(module_id=i, name=published[i], schema=1) for i in inputs.get(name, [])])
        path.write_text(json.dumps(m, sort_keys=True))
        subprocess.run([sys.executable, sdk/"pack.py", path, wasm, out/f"{name}.wgss-plugin"],check=True)

for burst in (False, True):
    log = dict(format=1, versions=dict.fromkeys(ids,"1.0.0"),
               profile=dict(seed=42, update_order=ids, max_queue=256, max_work=1024, max_payload=4096,
                            config={k:({"burst":True} if burst and k in regions else {}) for k in ids}),
               frames=[[]], queries=[dict(module_id=k,name="total",schema=1,payload={}) for k in ids[-2:]])
    (out/("burst.json" if burst else "year.json")).write_text(json.dumps(log))
log = json.loads((sdk/"world/log.json").read_text())
log["frames"].extend([[]]*26)
(out/"century.json").write_text(json.dumps(log))
