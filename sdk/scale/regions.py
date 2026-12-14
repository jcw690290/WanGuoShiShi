"""Generate the storage probes separately from the synthetic workload."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

sdk = Path(__file__).resolve().parents[1]
wasm = sdk / "target/wasm32v1-none/release/examples/region_probe.wasm"
manifest = json.loads((sdk / "world/production.json").read_text())
manifest.update(capabilities=[], version="1.1.0", commands=[dict(name="touch", schema=1)], publishes=[], updates=False,
                queries=[dict(name="count", schema=1)])
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "manifest.json"
    for i in range(17):
        name = f"probe.r{i:02d}"
        manifest.update(id=name, name=name)
        path.write_text(json.dumps(manifest, sort_keys=True))
        subprocess.run([sys.executable, sdk / "pack.py", path, wasm,
                        sdk / f"dist/{name}.wgss-plugin"], check=True)

wasm = wasm.with_name("shared_probe.wasm")
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "manifest.json"
    for kind, count in [("active", 17), ("base", 9)]:
        for i in range(count):
            name = f"probe.{kind}{i:02d}"
            manifest.update(id=name, name=name, version="1.0.0", updates=kind == "active",
                            commands=[], queries=[])
            path.write_text(json.dumps(manifest, sort_keys=True))
            subprocess.run([sys.executable, sdk / "pack.py", path, wasm,
                            sdk / f"dist/{name}.wgss-plugin"], check=True)
