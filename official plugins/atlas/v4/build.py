"""Build both data sets and five independent Wasm packages. No legacy writes."""
from hashlib import sha256
import json
import os
from pathlib import Path
from shutil import copyfile
from subprocess import run
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent
PACK = ROOT.parents[2] / "sdk" / "pack.py"
OUT = ROOT / "packages"
DATA = ROOT.parent / "data"


def package(stage, name, binary="-"):
    manifest = stage / (name + ".json")
    copyfile(ROOT / manifest.name, manifest)
    run([sys.executable, PACK, manifest, binary, OUT / f"{name}.wgss-plugin"], check=True)


def data_set(stage, geometry, opening, map_package, scenario_package):
    data = stage / "data"

    def emit(filename, obj):
        raw = json.dumps(obj, ensure_ascii=False, separators=(",", ":"))
        (data / filename).write_bytes((raw + "\n").encode())

    metadata = json.loads(geometry.with_suffix(".json").read_bytes())
    shapes = geometry.with_suffix(".polygons").read_bytes()
    digest = sha256(shapes).hexdigest()
    assert metadata.get("sha256", digest) == digest
    metadata["sha256"] = digest
    regions = metadata["regions"]
    ids = list(regions)
    groups = metadata["districts"]
    districts = list(groups)
    assert set(ids) == set(json.loads(shapes))
    assert all(groups.values()) and sorted(r for g in groups.values() for r in g) == sorted(ids)
    assert all(d in regions for d in districts)
    neighbors = []
    for key, region in regions.items():
        links = region["neighbors"]
        assert len(set(links)) == len(links) and key not in links
        assert all(key in regions[n]["neighbors"] for n in links)
        neighbors.append([ids.index(n) for n in links])

    scenario = json.loads(opening.read_bytes())
    countries = list(scenario["countries"])
    assert scenario["map"] == metadata["id"]
    assert set(scenario["owners"]) <= set(districts) == set(scenario["population"])
    owners = [countries.index(scenario["owners"][k]) + 1 if k in scenario["owners"] else 0
              for k in districts]
    population = [scenario["population"][k] for k in districts]
    layout = dict(map=metadata["id"], layout=metadata["version"])
    (data / "earth.polygons").write_bytes(shapes)
    emit("earth.json", metadata)
    emit("geography.json", dict(**layout, ids=ids, districts=districts))
    emit("links.json", dict(**layout, ids=ids, neighbors=neighbors))
    package(stage, map_package)

    layout["year"] = scenario["year"]
    emit("year.json", scenario["year"])
    emit("ownership.json", dict(**layout, districts=districts, owners=owners, countries=countries))
    emit("residents.json", dict(**layout, districts=districts, base=population))
    emit("countries.json", dict(**layout, countries=scenario["countries"]))
    package(stage, scenario_package)


def build():
    OUT.mkdir(exist_ok=True)
    flags = "-C link-arg=--initial-memory=4194304 -C link-arg=--max-memory=4194304"
    run(["cargo", "build", "--locked", "--release", "--examples", "--target", "wasm32v1-none",
         "--target-dir", ROOT / "target"], cwd=ROOT, env={**os.environ, "RUSTFLAGS": flags}, check=True)
    with TemporaryDirectory() as tmp:
        stage = Path(tmp)
        (stage / "data").mkdir()
        for source in ["LICENSE.md", "rates.json", "coast.layer.json"]:
            copyfile(DATA / source, stage / "data" / source)
        data_set(stage, DATA / "earth", DATA / "1913.json", "earth", "opening")
        data_set(stage, ROOT / "data/islands", ROOT / "data/start.json", "islands", "islands-opening")
        for name in ("world", "calendar", "population", "ui", "ai"):
            package(stage, name, ROOT / "target/wasm32v1-none/release/examples" / (name + ".wasm"))


if __name__ == "__main__":
    build()
