"""Freeze simulation inputs into the Wasm binaries, never into mutable snapshots."""
from pathlib import Path
from hashlib import sha256
import json

base = Path(__file__).resolve().parent
data = base / "data"
earth = json.loads((data / "earth.json").read_bytes())
assert sha256((data / "earth.polygons").read_bytes()).hexdigest() == earth["sha256"]
regions = earth["regions"]
ids = list(regions)
districts = list(earth["districts"])
members = [r for group in earth["districts"].values() for r in group]
assert sorted(members) == sorted(ids) and all(earth["districts"].values())
assert all(k in regions for k in districts)

shapes = json.loads((data / "earth.polygons").read_bytes())
assert len(ids) == len(shapes) == 660 and set(ids) == set(shapes)
neighbors = []
for key, region in regions.items():
    links = region["neighbors"]
    assert len(links) == len(set(links)) and key not in links
    assert all(key in regions[n]["neighbors"] for n in links)
    neighbors.append("&" + str([ids.index(n) for n in links]))

out = [f'pub const MAP:&str={json.dumps(earth["id"])};',
       f'pub const LAYOUT:u32={earth["version"]};',
       f'pub const DISTRICTS:[&str;{len(districts)}]={json.dumps(districts)};',
       f'pub const IDS:[&str;{len(ids)}]={json.dumps(ids)};',
       f'pub const LINKS:[&[usize];{len(ids)}]=[' + ",".join(neighbors) + "];"]
for year, count, assigned in [(1820, 29, 544), (1913, 47, 650)]:
    pack = json.loads((data / f"{year}.json").read_bytes())
    countries = list(pack["countries"])
    assert pack["year"] == year and pack["map"] == earth["id"]
    assert len(countries) == count and len(pack["owners"]) == assigned
    assert set(pack["owners"]) <= set(districts) == set(pack["population"])
    owners = [countries.index(pack["owners"][k])+1 if k in pack["owners"] else 0 for k in districts]
    population = [pack["population"][k] for k in districts]
    assert all(type(n) is int and 0 < n <= 100000000 for n in population)
    out.extend([f'pub const OWNERS_{year}:[u8;{len(districts)}]={owners};',
                f'pub const COUNTRIES_{year}:[&str;{count}]={json.dumps(countries)};',
                f'pub const POP_{year}:[u32;{len(districts)}]={population};'])
(base / "target").mkdir(exist_ok=True)
(base / "target/data.rs").write_text("\n".join(out))
