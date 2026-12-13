"""Pack raw bytes reproducibly. Use the host checker before distributing."""
import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

manifest, wasm, destination = sys.argv[1:]
with ZipFile(destination, "w") as archive:
    for name, path in [("manifest.json", manifest), ("plugin.wasm", wasm)]:
        archive.writestr(ZipInfo(name), Path(path).read_bytes(), ZIP_DEFLATED)
