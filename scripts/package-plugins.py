"""Stage separate, reproducible author tools and installable plugin collections."""
import json
from pathlib import Path
import sys
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
PLUGINS = ROOT / "official plugins"


def archive(path, base, files):
    with ZipFile(path, "w") as dest:
        for name in sorted(set(files)):
            if name.is_absolute() or ".." in name.parts:
                raise ValueError(name)
            data = (base / name).read_bytes()
            dest.writestr(ZipInfo(name.as_posix()), data, ZIP_DEFLATED)


def package(out):
    out.mkdir(parents=True, exist_ok=True)
    kit = ["rust-toolchain.toml", "sdk/pack.py", "sdk/rust/Cargo.toml", "sdk/rust/src/*.rs",
           "sdk/council/Cargo.*", "sdk/council/*.json", "sdk/council/examples/*.rs",
           "sdk/council/data/*.json", "sdk/council/build.py", "sdk/council/README.md",
           "docs/composition.md", "docs/plugin-resources.md"]
    archive(out / "WGSS-Mode-SDK.zip", ROOT,
            [p.relative_to(ROOT) for pattern in kit for p in ROOT.glob(pattern)])
    manifest = Path("distribution.json")
    packages = json.loads((PLUGINS / manifest).read_bytes())["packages"]
    archive(out / "WGSS-Collections.zip", PLUGINS, [manifest, *map(Path, packages)])


if __name__ == "__main__":
    package(Path(sys.argv[1]))
