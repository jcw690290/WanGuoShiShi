"""Run against real, separately installed Wasm packages built by sdk/build.sh."""
from copy import deepcopy
import json
from pathlib import Path
from subprocess import run
import sys
from tempfile import TemporaryDirectory

from compare import difference

base = Path(__file__).parent
host = Path(sys.argv[1]).resolve()
log = json.loads((base / "log.json").read_text())


def call(*args):
    result = run([host, *args], check=True, text=True, stdout=-1, timeout=60)
    return json.loads(result.stdout)


def verify(root):
    packages = sorted((base.parent / "dist").glob("world-*.wgss-plugin"))
    assert len(packages) == 5
    normal, reverse = root / "normal", root / "reverse"
    for directory, order in [(normal, packages), (reverse, reversed(packages))]:
        for path in order:
            call("install", directory, path)

    def replay(spec, directory=normal, *options):
        path = root / "input.json"
        path.write_text(json.dumps(spec))
        return call("replay", directory, path, *options)

    expected = replay(log)
    for other in [replay(log, reverse), replay(log, normal, "2"), replay(log, reverse, "1", "restore")]:
        assert expected == other, difference(expected, other)
    t = expected["trace"]
    assert [f["pending"] for f in t] == [1, 0, 1, 0]
    assert all(x == {"Applied": None} for f in t for x in f["outcomes"])
    assert t[0]["views"][1]["Applied"]["visible"] == [0, 0]
    assert t[1]["views"][1]["Applied"]["visible"] == [10, 4]
    assert t[2]["views"][1]["Applied"]["outstanding"] == [7, 0]
    stock, a, b, c = [v["Applied"] for v in t[3]["views"]]
    assert [row[0] for row in stock["last_harvest"]] == [4, 3, 3]
    assert stock["stock"] == [3, 3]
    assert a["consumed"] == [7, 0] and c["consumed"] == [0, 1]
    assert b["consumed"] == [0, 0] and b["last"] == "insufficient"
    for good in range(2):
        assert sum(row[good] for row in stock["last_harvest"]) == (
            stock["stock"][good] + sum(v["consumed"][good] for v in [a, b, c]))

    shuffled = deepcopy(log)
    shuffled["frames"][2].reverse()
    assert replay(shuffled)["trace"][-1]["digest"] == t[-1]["digest"]

    duplicate = deepcopy(log)
    duplicate["frames"][2].append(log["frames"][2][0])
    rejected = replay(duplicate)["trace"]
    assert rejected[2]["outcomes"][-1]["Rejected"]["reason"] == "order pending"
    assert [x["digest"] for x in rejected] == [x["digest"] for x in t]

    # The second item runs out. The losing basket must not debit grain.
    basket = deepcopy(log)
    basket["frames"][2] = [
        dict(log["frames"][2][0], payload=[2, 3]),
        dict(log["frames"][2][1], payload=[1, 3]),
    ]
    final = replay(basket)["trace"][-1]["views"]
    assert final[0]["Applied"]["stock"] == [9, 1]
    assert final[2]["Applied"]["last"] == "insufficient"
    assert final[2]["Applied"]["consumed"] == [0, 0]

    changed = deepcopy(log)
    changed["frames"][2][1]["payload"] = [6, 0]
    mismatch = difference(expected, replay(changed))
    assert mismatch == "step 3: modules world.a, world.warehouse", mismatch
    print("World replay, conservation, contention, no rejection effects and divergence OK")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without Python -O")
    with TemporaryDirectory() as directory:
        verify(Path(directory))
