"""Run the same built host against isolated real guest packages and bad archives."""
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
import json
import subprocess
import sys
import warnings

base = Path(__file__).resolve().parent
host = Path(sys.argv[1]).resolve()
expected = json.loads((base / "vectors.json").read_text())
observer = base / "dist/observer.wgss-plugin"
rust = base / "dist/counter-rust.wgss-plugin"
c = base / "dist/counter-c.wgss-plugin"


def run(*args, fail=False):
    p = subprocess.run([host, *args], capture_output=True, text=True, timeout=30)
    if fail:
        if p.returncode != 1 or "Error:" not in p.stderr:
            raise AssertionError((args, p.returncode, p.stdout, p.stderr))
    elif p.returncode:
        raise RuntimeError(p.stderr)
    else:
        return json.loads(p.stdout)


def verify(root):
    stock = root / "inventory"
    for name in ("stock-a", "stock-b", "consumer"):
        run("install", stock, base / f"dist/{name}.wgss-plugin")
    a, b = "stock.a", "stock.b"
    run("inventory", stock, "auto", fail=True)
    run("inventory", stock, "auto", a, b, fail=True)
    for provider, units in [(a, 3), (b, 5)]:
        result = {"provider": provider, "available": units}
        assert run("inventory", stock, "auto", provider) == result
        for first, second in [(a, b), (b, a)]:
            assert run("inventory", stock, provider, first, second) == result
    print("Inventory replacement, explicit selection and restore OK")

    for path in (rust, c):
        directory = root / path.stem
        run("install", directory, observer)
        assert run("list", directory)[-1]["missing"] == [["example.counter", "1.0.0"]]
        run("demo", directory, fail=True)
        identity = run("check", path)["identity"]
        for _ in range(2):
            assert run("install", directory, path) == identity
            assert run("demo", directory) == expected
        print(path.name, identity["wasm_sha256"], "OK")
    directory = root / rust.stem
    run("install", directory, c, fail=True)
    with ZipFile(rust) as z:
        raw, code = z.read("manifest.json"), z.read("plugin.wasm")
    pkg = root / "test.wgss-plugin"

    def pack(header=raw, name="plugin.wasm", data=code):
        with ZipFile(pkg, "w") as z:
            z.writestr("manifest.json", header)
            z.writestr(name, data, ZIP_DEFLATED)

    pack()
    run("install", directory, pkg)  # Changed compression only.
    pack(raw + b" ")
    run("install", directory, pkg, fail=True)
    pack(raw.replace(b'"1.0.0"', b'"1.0.1"'))
    run("install", directory, pkg)
    assert run("demo", directory) == expected
    empty = root / "bad"

    def reject():
        run("install", empty, pkg, fail=True)
        assert not list(empty.iterdir())

    for change in [
        {"wasm_abi": 2}, {"unknown": 1}, {"profile": "wasi"}, {"version": "1"},
        {"id": "fixture.counter"}, {"id": "bad..id"}, {"capabilities": []},
        {"capabilities": ["random", "random"]}, {"state_schema": 0},
        {"commands": [{"name": "add", "schema": n} for n in [1, 2]]},
    ]:
        pack(json.dumps(json.loads(raw) | change))
        reject()
    for header in [b'{"id":"dup",' + raw[1:], b'\xef\xbb\xbf' + raw, b' ' * 32769]:
        pack(header)
        reject()
    link = ZipInfo("plugin.wasm")
    link.external_attr = 0o120777 << 16
    for name in ["../plugin.wasm", "/plugin.wasm", "..\\plugin.wasm", link, "manifest.json"]:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", UserWarning)
            pack(name=name)
        reject()
    pack(data=b"0" * 2097153)
    reject()
    pack()
    buf = bytearray(pkg.read_bytes())
    buf[6] |= 1
    buf[buf.index(b'PK\x01\x02') + 8] |= 1
    pkg.write_bytes(buf)
    reject()
    assert run("demo", directory) == expected
    print("ZIP, manifest, idempotence, conflict, version pinning and recovery OK")


if not __debug__:
    raise RuntimeError("Run without Python -O")
with TemporaryDirectory() as temp:
    verify(Path(temp))
