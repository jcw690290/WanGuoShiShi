"""Build an isolated format 3 game with the public Rust guest and packer."""
import os
from pathlib import Path
import subprocess
import sys

here = Path(__file__).resolve().parent
out = here.parent / "dist"
target = "wasm32v1-none"
env = dict(os.environ, CARGO_TARGET_DIR=str(here / "target"),
           RUSTFLAGS="-C link-arg=--initial-memory=3145728 -C link-arg=--max-memory=3145728")
subprocess.run(["cargo", "build", "--locked", "--release", "--examples", "--target", target],
               cwd=here, env=env, check=True)
out.mkdir(exist_ok=True)
for role in ("mode", "ui", "collection"):
    code = here / "target" / target / "release/examples/council.wasm" if role == "mode" else "-"
    subprocess.run([sys.executable, here.parent / "pack.py", here / f"{role}.json",
                    code, out / f"council-{role}.wgss-plugin"], check=True)
