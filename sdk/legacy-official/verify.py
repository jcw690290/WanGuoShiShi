"""Verify installation, provider substitution and pending event replay via the public CLI."""
import json
from pathlib import Path
from subprocess import check_output
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

base = Path(__file__).resolve().parent
host = Path(sys.argv[1]).resolve()


def call(*args):
    return json.loads(check_output([host, *args], text=True))


def run(root, world):
    ids = [world, "official.calendar", "official.ai", "official.population", "official.ui"]
    profile = dict(config={key: {} for key in ids}, seed=42,
                   update_order=["official.calendar", world],
                   max_queue=256, max_payload=4096, max_work=1024)
    frames = [[], [dict(module_id=world, name="transfer", schema=1, payload={"amount": 2})], [], []]
    queries = [dict(module_id=key, name="report", schema=1, payload={}) for key in ids[1:]]
    spec = dict(format=1, profile=profile, frames=frames, queries=queries,
                versions=dict.fromkeys(ids, "1.0.1"))
    path = root / "run.json"
    path.write_text(json.dumps(spec))
    trace = call("replay", root / "plugins", path)["trace"]
    assert trace == call("replay", root / "plugins", path, "1", "restore")["trace"]
    views = trace[-1]["views"]
    assert views[-1]["Applied"]["home"] == 60000
    assert views[-2]["Applied"]["ai_quota"] == 80
    return views


with TemporaryDirectory() as tmp:
    root = Path(tmp)
    for path in sorted((base / "packages").glob("*.wgss-plugin")):
        call("check", path)
        call("install", root / "plugins", path)
    # Repackage with another module ID, retaining the world service and ABI.
    with ZipFile(base / "packages/world.wgss-plugin") as src, ZipFile(root / "alt.zip", "w") as dest:
        manifest = json.loads(src.read("manifest.json"))
        manifest["id"] = "alternative.world"
        dest.writestr("manifest.json", json.dumps(manifest))
        dest.writestr("plugin.wasm", src.read("plugin.wasm"))
    call("install", root / "plugins", root / "alt.zip")
    assert run(root, "official.world") == run(root, "alternative.world")
    print("Official packages, world provider substitution and save/restore verified.")
