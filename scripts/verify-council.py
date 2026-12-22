"""Build the downloaded kit outside the source tree, then play through the public CLI."""
import json
from pathlib import Path
from shutil import copyfile
from subprocess import PIPE, run
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
HOST = Path(sys.argv[1]).resolve()
MODE = "sample.mode.council"


def cli(*args):
    return json.loads(run([HOST, *args], check=True, stdout=PIPE).stdout)


def definition(path, name):
    with ZipFile(path) as package:
        return json.loads(package.read(name))


def play(stage, packages):
    # Only released archives are available to the author.
    run([sys.executable, ROOT / "scripts/package-plugins.py", stage], check=True)
    for name in ("Mode-SDK", "Collections"):
        with ZipFile(stage / f"WGSS-{name}.zip") as archive:
            archive.extractall(stage / name)
    kit = stage / "Mode-SDK"
    run([sys.executable, "sdk/council/build.py"], cwd=kit, check=True)
    build = kit / "sdk/dist"
    collection = definition(build / "council-collection.wgss-plugin", "data/collection.json")
    layout = definition(build / "council-ui.wgss-plugin", "data/ui.layout.json")
    versions = collection["versions"]
    catalog = stage / "catalog"
    packages.mkdir(parents=True, exist_ok=True)
    for path in [*build.glob("*.wgss-plugin"), *(stage / "Collections").rglob("*.wgss-plugin")]:
        spec = definition(path, "manifest.json")
        if path.parent != build and versions.get(spec["id"]) != spec["version"]:
            continue
        cli("install", catalog, path)
        copyfile(path, packages / (spec["id"] + ".wgss-plugin"))
    # The CLI also advertises built-in Rust fixtures. Only file packages
    # have an identity and would be present in the empty desktop launcher.
    available = [m for m in cli("list", catalog) if m.get("identity")]
    assert {m["id"]: m["version"] for m in available} == {
        **versions, collection["ui"]["id"]: collection["ui"]["version"],
        "sample.collection.council": "1.0.0",
    }
    assert len(available) == len(versions) + 2
    profile = dict(config={m: collection["config"].get(m, {}) for m in versions},
                   providers=collection["providers"], update_order=collection["updateOrder"],
                   seed=42, max_queue=256, max_payload=4096, max_work=1024)
    report = dict(module_id=MODE, name="report", schema=1, payload={})

    def replay(frames, restore=False):
        path = stage / "game.json"
        spec = dict(format=1, versions=versions, profile=profile, frames=frames, queries=[report])
        path.write_text(json.dumps(spec), encoding="utf-8")
        return cli("replay", catalog, path, *(["1", "restore"] if restore else []))["trace"]

    def actions(frame):
        data = dict(available=available, collection=collection, layout=layout, view=frame["views"][0])
        return json.loads(run(["node", ROOT / "scripts/check-council.mjs"], check=True,
                              input=json.dumps(data).encode(), stdout=PIPE).stdout)

    first, = actions(replay([[]])[0])
    second, = actions(replay([[], [first]])[-1])
    assert first["payload"] == {"country": "aurora"} and second["payload"] == {"country": "dusk"}
    tax = dict(module_id="official.economy.regional", name="tax", schema=1,
               payload={"country": "aurora", "rate": 20})
    frames = [[], [second], [first], [tax], [second], [first]]
    trace = replay(frames)
    assert trace == replay(frames, restore=True)
    assert trace[1]["outcomes"][0]["Rejected"]["reason"] == "wrong_signatory"
    assert trace[2]["outcomes"] == [{"Applied": 1}]
    assert trace[3]["outcomes"][0]["Rejected"]["reason"] == "signature_only"
    assert trace[4]["outcomes"] == [{"Applied": 2}]
    assert trace[5]["outcomes"][0]["Rejected"]["reason"] == "signature_only"
    assert trace[-1]["views"][0]["Applied"]["won"] is True and not actions(trace[-1])
    print("External SDK: 9 packages, two signatures, three denials, restored trace and ending match.")


if __name__ == "__main__":
    with TemporaryDirectory(prefix="wgss-council-") as tmp:
        root = Path(tmp)
        play(root, Path(sys.argv[2]) if len(sys.argv) > 2 else root / "packages")
