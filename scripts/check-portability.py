"""Guard the launcher, then build it from a tree with no official distribution.

Run after npm ci. The full check requires the Tauri desktop dependencies.
"""
import argparse
import os
from pathlib import Path
import re
from shutil import copy2, copytree, ignore_patterns
from subprocess import run
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
# The old layout adapter and smoke fixtures must never be the default loader.
FIXTURES = {"src/kernel-lab/smoke.ts", "src/kernel-lab/legacyLayout.ts"}
PINNED = re.compile(r"""['"`]official\.|\b(?:1913|660)\b|\b47\s*个国家|countries\.length\s*[!=]+\s*47\b""")


def check_sources():
    sources = [ROOT / "src-tauri/build.rs", ROOT / "tools/kernel-lab/src/lib.rs"]
    for directory in ("src", "src-tauri/src", "crates/kernel/src", "crates/wasm/src"):
        sources.extend((ROOT / directory).rglob("*"))
    errors = []
    for path in sources:
        rel = path.relative_to(ROOT).as_posix()
        if path.suffix not in (".rs", ".ts", ".tsx") or rel in FIXTURES:
            continue
        production = path.read_text(encoding="utf-8").partition("#[cfg(test)]\nmod tests {")[0]
        for line, source in enumerate(production.splitlines(), 1):
            if PINNED.search(source):
                errors.append(f"{rel}:{line}: {source.strip()}")
    if errors:
        raise SystemExit("Specific game data belongs in plugins:\n" + "\n".join(errors))


def build(path, frontend_only, smoke_host):
    for item in ("package.json", "package-lock.json", "tsconfig.json", "rust-toolchain.toml",
                 "Cargo.toml", "Cargo.lock"):
        copy2(ROOT / item, path)
    for folder in ("crates", "tools", "scripts", "src", "src-tauri", "tests", "sdk"):
        copytree(ROOT / folder, path / folder,
                 ignore=ignore_patterns("node_modules", "target", "dist", "gen", "*.wgss-plugin"))
    (path / "node_modules").symlink_to(ROOT / "node_modules", target_is_directory=True)
    env = dict(os.environ, WGSS_PURE_CLIENT="1")
    run(["npm", "run", "lab:build"], cwd=path, env=env, check=True)
    if not frontend_only:
        env.setdefault("CARGO_TARGET_DIR", str(ROOT / "src-tauri/target"))
        action = ["build", "--features", "bench-smoke"] if smoke_host else ["check"]
        run(["cargo", *action, "--release", "--locked", "--manifest-path", "src-tauri/Cargo.toml"],
            cwd=path, env=env, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--smoke-host", action="store_true", help="Build the pure host for IPC tests")
    mode.add_argument("--frontend-only", action="store_true", help="Skip native Tauri compilation")
    args = parser.parse_args()
    check_sources()
    with TemporaryDirectory(prefix="wgss-pure-") as tmp:
        build(Path(tmp), args.frontend_only, args.smoke_host)
