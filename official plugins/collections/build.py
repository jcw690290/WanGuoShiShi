"""Publish reproducible launch presets independently of the host or game modules."""
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent
PACK = ROOT.parents[1] / "sdk/pack.py"


def build(stage, islands, leader):
    mode = "leader" if leader else "strategy"
    key = ("islands-" if islands else "") + mode
    name = ("双星群岛 1820" if islands else "地球 1913") + (" · 领导人" if leader else " · 国家战略")
    content = (["test.map.islands", "test.scenario.islands"] if islands
               else ["official.map.earth", "official.scenario.1913"])
    common = ["official.calendar", "official.world", "official.population", "official.ai", "official.ui"]
    versions = dict.fromkeys(content + common, "4.0.0")
    versions[content[0]] = versions["official.world"] = "4.1.0"
    versions["official.economy.regional"] = "1.0.0"
    versions["official.mode." + mode] = "1.0.0"
    if leader:
        versions["official.people"] = "1.0.0"
    ui = (dict(id="official.ui.leader", version="1.0.0") if leader
          else dict(id="official.ui.classic", version="2.0.0"))
    description = ("选择人物，出任公职，卸任后争取再次执政。" if leader
                   else "治理本国，调整税率，尝试接管一个新州。")
    document = dict(schema=1, versions=versions, config={}, providers={},
                    updateOrder=["official.calendar"], ui=ui, default=not islands and not leader,
                    presentations=[dict(id="official.view.map", version="1.1.0")],
                    description=("2 国 · 3 州　" if islands else "47 国 · 660 州　") + description)
    definition = "data/collection.json"
    manifest = dict(package_format=3, role="collection", id="official.collection." + key,
                    name=name, tag="组合", version="1.1.0", kernel_api=1, wasm_abi=1,
                    profile="wgss-core32-v1", state_schema=1, entry=None, requires=[],
                    commands=[], queries=[], publishes=[], subscribes=[], updates=False,
                    capabilities=[], resources={definition: dict(access="display")})
    for path, value in [(definition, document), ("manifest.json", manifest)]:
        (stage / path).write_bytes(json.dumps(value, ensure_ascii=False, indent=2).encode())
    subprocess.run([sys.executable, PACK, stage / "manifest.json", "-",
                    ROOT / "packages" / f"{key}.wgss-plugin"], check=True)


if __name__ == "__main__":
    (ROOT / "packages").mkdir(exist_ok=True)
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        (path / "data").mkdir()
        for small in [False, True]:
            for role in [False, True]:
                build(path, small, role)
