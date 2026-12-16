"""Derive ordered simulation resources and a separate display projection."""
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
    neighbors.append([ids.index(n) for n in links])

def emit(name, obj):
    (data / (name + ".json")).write_text(json.dumps(obj, separators=(",", ":"),ensure_ascii=False)+"\n", encoding="utf-8")

pack = json.loads((data / "1913.json").read_bytes())
countries = list(pack["countries"])
assert pack["year"] == 1913 and pack["map"] == earth["id"]
assert len(countries) == 47 and len(pack["owners"]) == 650
assert set(pack["owners"]) <= set(districts) == set(pack["population"])
owners = [countries.index(pack["owners"][k])+1 if k in pack["owners"] else 0 for k in districts]
population = [pack["population"][k] for k in districts]
assert all(type(n) is int and 0 < n <= 100000000 for n in population)
layout = dict(map=earth["id"],layout=earth["version"])
emit("geography",dict(**layout,ids=ids,districts=districts))
emit("links",neighbors)
emit("year",pack["year"])
emit("ownership",dict(**layout,year=pack["year"],owners=owners,countries=countries))
emit("residents",dict(**layout,year=pack["year"],base=population))
emit("countries",dict(**layout,year=pack["year"],countries=pack["countries"]))
