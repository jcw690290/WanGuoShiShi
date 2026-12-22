"""Build the regional economy independently of any game or data package."""
import os
from pathlib import Path
from subprocess import run
import sys

ROOT = Path(__file__).resolve().parent
PACK = ROOT.parents[2] / "sdk" / "pack.py"
OUT = ROOT / "packages"


def build():
    OUT.mkdir(exist_ok=True)
    flags = "-C link-arg=--initial-memory=4194304 -C link-arg=--max-memory=4194304"
    run(["cargo", "build", "--locked", "--release", "--target", "wasm32v1-none",
         "--target-dir", ROOT / "target"], cwd=ROOT, env={**os.environ, "RUSTFLAGS": flags}, check=True)
    binary = ROOT / "target/wasm32v1-none/release/regional_economy.wasm"
    run([sys.executable, PACK, ROOT / "atlas-economy.json", binary,
         OUT / "atlas-economy.wgss-plugin"], check=True)


if __name__ == "__main__":
    build()
