"""Rebuild the two shipped Wasm sets from a clean, relocated source tree."""
from pathlib import Path
from shutil import copy2, copytree, ignore_patterns
from subprocess import run
from tempfile import TemporaryDirectory
import tomllib
from zipfile import ZipFile

root = Path(__file__).resolve().parents[1]
sdk = root / "sdk/rust"
ignore = ignore_patterns("target", "packages", ".git", "__pycache__")


def check_guest(project):
    # The local manifest keeps Cargo's package ID relative to the workspace.
    guest = project / "guest"
    manifest = tomllib.loads((guest / "Cargo.toml").read_text())
    source = guest / manifest.pop("lib")["path"]
    if source.resolve() != sdk / "src/lib.rs" or manifest != tomllib.loads((sdk / "Cargo.toml").read_text()):
        raise ValueError(f"{guest} does not match sdk/rust")


def compare(original, rebuilt):
    if original.read_bytes() == rebuilt.read_bytes():
        return
    with ZipFile(original) as a, ZipFile(rebuilt) as b:
        changed = set(a.namelist()) ^ set(b.namelist())
        changed.update(k for k in set(a.namelist()) & set(b.namelist()) if a.read(k) != b.read(k))
    raise ValueError(f"{original.name} differs in {sorted(changed) or 'ZIP encoding'}")


with TemporaryDirectory(prefix="wgss-relocated-") as tmp:
    other = Path(tmp)
    copy2(root / "rust-toolchain.toml", other)
    copytree(sdk, other / "sdk/rust", ignore=ignore)
    copy2(root / "sdk/pack.py", other / "sdk")
    for name in ("official plugins/atlas", "sdk/legacy-official"):
        check_guest(root / name)
        copytree(root / name, other / name, ignore=ignore)
        run(["sh", "build.sh"], cwd=other / name, check=True)
        packages = Path(name) / "packages"
        expected = {p.name for p in (root / packages).glob("*.wgss-plugin")}
        if expected != {p.name for p in (other / packages).glob("*.wgss-plugin")}:
            raise ValueError(f"{name} package list changed")
        for filename in sorted(expected):
            compare(root / packages / filename, other / packages / filename)
        print(f"{name}: {len(expected)} byte-identical packages after relocation")
