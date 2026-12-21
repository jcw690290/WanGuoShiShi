"""Exercise shipped launch presets, UI substitution and district census via wgss-plugin.

Run python3 scripts/verify-compositions.py target/release/wgss-plugin with Node 24.
Guest mutations are confined to a temporary catalog and use the public packer.
"""
import json
from pathlib import Path
from subprocess import run
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
PLUGINS = ROOT / "official plugins"
POP = "official.population"
ECON = "official.economy.regional"
WORLD = "official.world"
CLOCK = "official.calendar"
# UI and presentation packages must never enter the simulated module set.
MATRIX = [
    ("A", "strategy", None),
    ("B", "leader", None),
    ("C", "leader", {"id": "official.ui.classic", "version": "2.0.0"}),
    ("D", "islands-strategy", None),
    ("E", "islands-leader", None),
    ("F", "strategy", {"id": "test.ui.plain", "version": "1.0.0"}),
]


def cli(*args):
    task = run([HOST, *args], capture_output=True, text=True)
    if task.returncode:
        raise RuntimeError(f"wgss-plugin {args}: {task.stderr}")
    return json.loads(task.stdout)


def query(module, name="report", **payload):
    return dict(module_id=module, name=name, schema=1, payload=payload)


def simulate(collection, population=POP, steps=126, economy_id=ECON):
    versions = collection["versions"].copy()
    versions[population] = versions.pop(POP)
    profile = dict(config={m: collection["config"].get(m, {}) for m in versions},
                   providers=collection["providers"], update_order=collection["updateOrder"],
                   seed=42, max_queue=256, max_payload=4096, max_work=1024)
    island = "test.map.islands" in versions
    district = "Dawn" if island else "Beijing"
    queries = [query(CLOCK), query(WORLD), query(population), query(economy_id),
               query(economy_id, "region", region=district)]
    spec = dict(format=1, versions=versions, profile=profile, frames=[[]], queries=queries)
    path = TMP / "run.json"
    path.write_text(json.dumps(spec), encoding="utf-8")
    # bench also serializes the snapshot, restores it and checks equality before queries.
    result = cli("bench", CATALOG, path, str(steps))
    clock, world, pop, economy, region = [view["Applied"] for view in result["views"]]
    assert world["year"] == pop["year"] == (1820 if island else 1913)
    assert len(world["owners"]) == len(pop["workers"]) == (3 if island else 660)
    assert clock["ticks"] == steps
    assert pop["months"] == economy["months"] == (1 if steps == 126 else 12)
    assert pop["workforce"] == economy["workers"]
    assert result["usage"]["peak_callbacks"] <= 256 and result["usage"]["peak_fuel"] <= 300_000_000
    return result["checkpoints"], pop, economy, region


def compare_year(collection):
    old = "official.economy.1913"
    versions = {key: "3.1.0" for key, version in collection["versions"].items() if version in ("4.0.0", "4.1.0")}
    versions[old] = "0.2.0"
    legacy = {**collection, "versions": versions}
    _, old_pop, old_econ, old_region = simulate(legacy, steps=1462, economy_id=old)
    _, pop, econ, region = simulate(collection, steps=1462)
    assert pop == old_pop
    assert econ == {**old_econ, "ready": True}
    assert region == {**old_region, "ready": True}
    print("Year-end census, economy totals and Beijing accounts match the original 1913 simulation.")


def change_population(name, rates, residents=None):
    # Recompile no code. Give a new provider private input while leaving the
    # scenario and every consumer unchanged so duplicated formulas cannot pass.
    base = TMP / name
    (base / "data").mkdir(parents=True)
    with ZipFile(PLUGINS / "atlas/v4/packages/population.wgss-plugin") as package:
        manifest = json.loads(package.read("manifest.json"))
        (base / "plugin.wasm").write_bytes(package.read("plugin.wasm"))
    provider = f"test.population.{name}"
    manifest["id"] = provider
    manifest["reads"]["rates"]["package"] = provider
    (base / "data/rates.json").write_text(json.dumps(rates))
    if residents is not None:
        path = "data/residents.json"
        (base / path).write_text(json.dumps(residents, separators=(",", ":")))
        manifest["resources"][path] = {"access": "private"}
        manifest["services"]["requires"].pop("scenario.population")
        binding = manifest["reads"]["people"]
        binding.pop("service")
        binding.update(package=provider, path=path)
    source = base / "manifest.json"
    source.write_text(json.dumps(manifest))
    archive = base / "test.wgss-plugin"
    run([sys.executable, ROOT / "sdk/pack.py", source, base / "plugin.wasm", archive], check=True)
    cli("install", CATALOG, archive)
    return provider


def census_test(collection):
    with ZipFile(PLUGINS / "atlas/v4/packages/opening.wgss-plugin") as package:
        residents = json.loads(package.read("data/residents.json"))
    i, j = [residents["districts"].index(key) for key in ("Beijing", "Kola")]
    rates = dict(growth_divisor=2000, workforce_percent=40)
    _, original, _, home = simulate(collection)
    provider = change_population("rate", {**rates, "workforce_percent": 41})
    _, adjusted, _, district = simulate(collection, provider)
    assert adjusted["workforce"] > original["workforce"]
    assert district["workers"] == adjusted["workers"][i] == adjusted["residents"][i] * 41 // 100
    base = residents["base"]
    base[i], base[j] = base[j], base[i]
    provider = change_population("swapped", rates, residents)
    _, moved, _, district = simulate(collection, provider)
    assert original["total"] == moved["total"] and original["workforce"] == moved["workforce"]
    assert home["workers"] != district["workers"] == moved["workers"][i] == original["workers"][j]
    assert district["residents"] == moved["residents"][i]
    print("Changed participation and swapped districts matched the selected population provider.")


def verify():
    distribution = json.loads((PLUGINS / "distribution.json").read_bytes())["packages"]
    definitions, collections, cases, checksums = {}, {}, [], {}
    layers = {}
    for filename in distribution:
        archive = PLUGINS / filename
        cli("install", CATALOG, archive)
        with ZipFile(archive) as package:
            meta = json.loads(package.read("manifest.json"))
            layers[meta["id"], meta["version"]] = [
                json.loads(package.read(path))["map"] for path in package.namelist()
                if path.endswith(".layer.json")
            ]
            if meta.get("role") == "collection":
                collections[archive.stem] = json.loads(package.read("data/collection.json"))
            if meta.get("role") in ("presentation", "ui"):
                path = "data/presentation.json" if meta["role"] == "presentation" else "data/ui.layout.json"
                definitions[meta["id"] + "@" + meta["version"]] = json.loads(package.read(path))
    assert [key for key, c in collections.items() if c["default"]] == ["strategy"]
    for case, key, override in MATRIX:
        if case == "F":
            plain = PLUGINS / "interfaces/packages/plain.wgss-plugin"
            assert str(plain.relative_to(PLUGINS)) not in distribution
            cli("install", CATALOG, plain)
            with ZipFile(plain) as package:
                definitions["test.ui.plain@1.0.0"] = json.loads(package.read("data/ui.layout.json"))
        collection = collections[key]
        for item in collection["versions"].items():
            for target in layers[item]:
                assert target in collection["versions"], f"{item} ships a layer for inactive map {target}"
        expected_mode = "official.mode." + key.removeprefix("islands-")
        assert expected_mode in collection["versions"]
        assert all(collection["versions"][m] == collections["strategy"]["versions"][m]
                   for m in (WORLD, POP, CLOCK, ECON))
        cases.append(dict(collection=collection, override=override))
        checksums[case] = simulate(collection)[0]
        print(case, key, override or collection["ui"], "restored after first settlement")
    assert checksums["A"] == checksums["F"] and checksums["B"] == checksums["C"]
    check = dict(available=cli("list", CATALOG), definitions=definitions, cases=cases)
    run(["node", ROOT / "scripts/check-interfaces.mjs"], input=json.dumps(check), text=True, check=True)
    compare_year(collections["strategy"])
    census_test(collections["strategy"])


if __name__ == "__main__":
    HOST = Path(sys.argv[1]).resolve()
    with TemporaryDirectory(prefix="wgss-compositions-") as folder:
        TMP = Path(folder)
        CATALOG = TMP / "catalog"
        verify()
