"""Reproducible WGSS ZIP. Use "-" instead of a Wasm filename for data packages."""
import hashlib
import json
import re
import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo


def unique(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate JSON key")
    return obj


def pack(manifest, wasm, destination):
    raw = manifest.read_bytes()
    spec = json.loads(raw, object_pairs_hook=unique)
    files = {}
    if spec["package_format"] in (2, 3):
        root = manifest.resolve().parent
        for name, resource in sorted(spec.get("resources", {}).items()):
            if not re.fullmatch(r"(assets|data|locales)(/[a-zA-Z0-9_-][a-zA-Z0-9_.-]*)+", name):
                raise ValueError(f"invalid path: {name}")
            path = (root / name).resolve(strict=True)
            if not path.is_relative_to(root) or not path.is_file():
                raise ValueError(f"outside package: {name}")
            data = path.read_bytes()
            files[name] = data
            resource["sha256"] = hashlib.sha256(data).hexdigest()
        raw = json.dumps(spec, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()
    if (wasm != "-") != (spec.get("entry") == "plugin.wasm"):
        raise ValueError("entry does not match binary")
    if wasm != "-":
        files["plugin.wasm"] = Path(wasm).read_bytes()
    with ZipFile(destination, "w") as archive:
        for name, data in [("manifest.json", raw), *files.items()]:
            archive.writestr(ZipInfo(name), data, ZIP_DEFLATED)


if __name__ == "__main__":
    pack(Path(sys.argv[1]), *sys.argv[2:])
