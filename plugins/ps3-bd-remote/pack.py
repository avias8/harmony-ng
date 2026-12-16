"""Check the manifest against its artwork and build the data-only archive the catalog publishes.

The Hub firmware carries no copy: avias8/harmony-ng-plugins publishes the same manifest.json
(ps3-bd-remote/manifest.json there) as ps3-bd-remote-plugin.tar.gz."""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path
import tarfile

here = Path(__file__).resolve().parent
parser = argparse.ArgumentParser()
parser.add_argument("--output", type=Path, help="directory for a reproducible .tar.gz")
parser.add_argument("--image", type=Path, default=here.parents[1] / "app/gpui-ios/assets/products/ps3-bd.png",
                    help="reviewed product PNG for the desktop artwork bundle")
args = parser.parse_args()
manifest = json.loads((here / "manifest.json").read_text(encoding="utf-8"))
art = json.loads((here / "artwork.json").read_text(encoding="utf-8"))
image = args.image.read_bytes()
definition = manifest["remote_definition"]
mapper = definition.get("mapper", {})
digest = hashlib.sha256(image).hexdigest()
if (not image.startswith(b"\x89PNG\r\n\x1a\n") or len(image) > 512 * 1024
        or mapper.get("version") != 1 or mapper.get("image") != digest or art.get("sha256") != digest):
    raise SystemExit("Supply the registered input PNG and its matching mapper.image SHA-256")
spots = art["hotspots"]
if set(spots) != set(definition["buttons"].values()) or len(spots) != len(definition["buttons"]):
    raise SystemExit("Expected exactly one hotspot per input")
seen = set()
for point in spots.values():
    x, y = point
    if (type(x) is not int or type(y) is not int or not 0 < x < art["width"]
            or not 0 < y < art["height"] or (x, y) in seen):
        raise SystemExit("Invalid or repeated hotspot")
    seen.add((x, y))
data = json.dumps(manifest, separators=(",", ":")).encode()
if args.output:
    args.output.mkdir(parents=True, exist_ok=True)
    # Keep images out of the manifest-only Hub archive.
    assets = args.output / "desktop" / manifest["id"]
    assets.mkdir(parents=True, exist_ok=True)
    (assets / "remote.png").write_bytes(image)
    (assets / "artwork.json").write_bytes((here / "artwork.json").read_bytes())
    dest = args.output / ("ps3-bd-remote-" + manifest["version"] + ".tar.gz")
    with dest.open("wb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0) as gz:
        with tarfile.open(fileobj=gz, mode="w", format=tarfile.USTAR_FORMAT) as archive:
            entry = tarfile.TarInfo("manifest.json")
            entry.size = len(data)
            archive.addfile(entry, io.BytesIO(data))
    print(hashlib.sha256(dest.read_bytes()).hexdigest(), dest)
