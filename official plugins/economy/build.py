"""Build the isolated experiment with the public SDK, without changing bundled plugins."""
import os
from pathlib import Path
from subprocess import run
import sys

ROOT = Path(__file__).resolve().parent
TARGET = ROOT / "target"
OUT = TARGET / "packages"
FLAGS = "-C link-arg=--initial-memory=4194304 -C link-arg=--max-memory=4194304"


def build():
    run(["cargo", "build", "--locked", "--examples", "--release", "--target", "wasm32v1-none",
         "--target-dir", TARGET], cwd=ROOT, env={**os.environ, "RUSTFLAGS": FLAGS}, check=True)
    OUT.mkdir(parents=True, exist_ok=True)
    for name in ("basic", "economy", "labor", "clock"):
        wasm = TARGET / "wasm32v1-none" / "release" / "examples" / f"{name}.wasm"
        run([sys.executable, ROOT.parents[1] / "sdk" / "pack.py", ROOT / f"{name}.json",
             "-" if name == "basic" else wasm, OUT / f"{name}.wgss-plugin"], check=True)
    print(OUT)


if __name__ == "__main__":
    build()
