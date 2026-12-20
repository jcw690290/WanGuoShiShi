"""Four-day experiment through wgss-plugin. No simulator or local save directory required."""
import argparse
import json
from pathlib import Path
from subprocess import CalledProcessError, run
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parent
PACKAGES = ROOT / "target" / "packages"
CLOCK = "official.economy.clock"
CORE = "official.economy"
LABOR = "official.economy.labor"
ALT = "example.workers"
DATA = "official.economy.basic"


def msg(name, payload, module=CORE):
    return dict(module_id=module, name=name, schema=1, payload=payload)


def scenario(provider):
    ids = (DATA, CORE, CLOCK, provider)
    profile = dict(config={key: {} for key in ids}, update_order=[CLOCK],
                   seed=42, max_queue=64, max_payload=4096, max_work=128)
    frames = [[] for _ in range(16)]
    frames[4] = [msg("trade", {"open": False})]
    frames[8] = [msg("relief", {"amount": 10})]
    frames[12] = [msg("trade", {"open": True}),
                  msg("supply", {"workers": [50, 50, 15, 50, 50, 50]}, provider)]
    return dict(format=1, profile=profile, frames=frames, queries=[msg("ledger", {})],
                versions={key: "0.2.0" if key == CORE else "0.1.0" for key in ids})


def alternate_provider(path):
    # Same interface and executable, different plugin ID. Never change an installed package.
    with ZipFile(PACKAGES / "labor.wgss-plugin") as source:
        spec = json.loads(source.read("manifest.json"))
        spec["id"] = ALT
        with ZipFile(path, "w", ZIP_DEFLATED) as dest:
            dest.writestr("manifest.json", json.dumps(spec))
            dest.writestr("plugin.wasm", source.read("plugin.wasm"))


def verify(host, root, bench):
    plugins = root / "plugins"

    def call(*args):
        return json.loads(run([host, *args], check=True, capture_output=True).stdout)

    for name in ("basic", "economy", "labor", "clock"):
        call("install", plugins, PACKAGES / f"{name}.wgss-plugin")
    alternate = root / "alternative.wgss-plugin"
    alternate_provider(alternate)
    call("install", plugins, alternate)

    def replay(provider, *options):
        log = root / "input.json"
        log.write_text(json.dumps(scenario(provider)), encoding="utf-8")
        result = call("replay", plugins, log, *options)
        trace = result["trace"]
        assert all("Applied" in o for f in trace for o in f["outcomes"])
        return trace

    trace = replay(LABOR)
    assert trace == replay(LABOR, "1", "restore")
    other = replay(ALT)
    assert [f["views"] for f in trace] == [f["views"] for f in other]
    print("Day | Action  | Grain imports A | Food gap A | Reserve A | Steel B | Cloth A")
    rows = []
    for title, frame in zip(("trade", "close", "relief", "reopen"), trace[3::4], strict=True):
        state = frame["views"][0]["Applied"]
        last = state["last"]
        row = (last["imports"][0][0], sum(last["food_gap"][:3]),
               state["accounts"][6]["stock"][0], state["firms"][8]["output"],
               state["firms"][2]["output"])
        rows.append(row)
        print(f"{state['day']:3} | {title:7} | {row[0]:15} | {row[1]:10} | {row[2]:9} | {row[3]:7} | {row[4]:7}")
    assert rows[0] == (10, 0, 30, 1, 6)
    assert rows[1] == (0, 10, 30, 1, 6)
    assert rows[2] == (0, 0, 20, 0, 6)
    assert rows[3][1:] == (0, 20, 1, 1)
    print("Restore and labor service replacement passed.")

    if bench:
        # The generic bench command counts kernel ticks in its "days" field.
        log = root / "baseline.json"
        spec = scenario(LABOR)
        spec.update(frames=[[]], queries=[])
        log.write_text(json.dumps(spec), encoding="utf-8")
        for ticks in (480, 1440):
            result = call("bench", plugins, log, str(ticks))
            print(f"{ticks} ticks: P95 {result['p95_ms']:.2f} ms, "
                  f"{result['bytes']} snapshot bytes, peak fuel {result['usage']['peak_fuel']}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", type=Path)
    parser.add_argument("--bench", action="store_true", help="also time two no-input sessions")
    args = parser.parse_args()
    with TemporaryDirectory() as temp:
        try:
            verify(args.host.resolve(), Path(temp), args.bench)
        except CalledProcessError as exc:
            sys.exit(exc.stderr.decode("utf-8", "replace"))
