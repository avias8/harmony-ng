"""Read-only preflight for a coordinated v4 release. No GitHub login needed.

Run with --staged-apple PATH before publishing. Run with --staged-catalog
after publishing the archive. Finally run without options to check live URLs.
Staging checks never count as a live pass.
"""
import argparse
import hashlib
import io
import json
from pathlib import Path
import tarfile
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
CATALOG = "https://raw.githubusercontent.com/avias8/harmony-ng-plugins/{}/repository.json"
RELEASES = {
    "apple-tv": "https://github.com/avias8/harmony-ng-plugins/releases/download/apple-tv-v{}/apple-tv-plugin.tar.gz",
    "harmony-matter": "https://github.com/avias8/harmony-matter/releases/download/v{}/harmony-matter.tar.gz",
}


def download(url):
    with urllib.request.urlopen(url, timeout=45) as response:
        if response.status != 200 or not response.url.startswith("https://"):
            raise ValueError("expected an HTTPS 200 response")
        data = response.read(1048577)
    if len(data) > 1048576:
        raise ValueError("exceeds the Hub download limit")
    return data


def verify(pin, data):
    if len(data) != pin["download_bytes"] or hashlib.sha256(data).hexdigest() != pin["sha256"]:
        raise ValueError("archive size or SHA-256 differs from the Setup pin")
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        if sum(m.size for m in tar) != pin["unpacked_bytes"]:
            raise ValueError("unpacked size differs from the Setup pin")
        manifest = json.load(tar.extractfile("manifest.json"))
        if any(manifest[k] != pin[k] for k in ("id", "version", "min_harmony_version")):
            raise ValueError("manifest identity or firmware minimum differs from the Setup pin")
        if manifest.get("platform", "v4") != "v4" or pin["platform"] != "v4":
            raise ValueError("wrong platform")
        entry = tar.getmember(manifest["entrypoint"])
        if not entry.isfile() or not entry.mode & 0o111:
            raise ValueError("missing executable entrypoint")
        if pin["id"] == "apple-tv":
            preview = json.loads((ROOT / "app/desktop/assets/apple-tv-preview.json").read_bytes())
            if any(manifest.get(k) != v for k, v in preview.items()):
                raise ValueError("pairing or commands differ from the Setup preview")
            binary = entry.name
        else:
            if "ipv6" not in manifest.get("needs", []):
                raise ValueError("missing Matter IPv6 requirement")
            binary = "bin/harmony-matter"
        header = tar.extractfile(binary).read(20)
        if header[:6] != bytes.fromhex("7f454c460102") or header[18:] != bytes.fromhex("0008"):
            raise ValueError("expected a big-endian MIPS32 executable")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--staged-apple", type=Path, help="local tar.gz, implies --staged-catalog")
    parser.add_argument("--staged-catalog", action="store_true")
    args = parser.parse_args()
    pins = json.loads((ROOT / "app/plugins/plugins.json").read_bytes())
    if sorted(p["id"] for p in pins) != sorted(RELEASES):
        raise SystemExit("missing, duplicate or unexpected fork pin")
    staging = args.staged_catalog or args.staged_apple is not None
    print("STAGING ONLY" if staging else "LIVE CHECK")
    errors = 0
    for pin in pins:
        name = pin["id"]
        url = pin["download_url"]
        local = args.staged_apple if name == "apple-tv" else None
        try:
            if url != RELEASES[name].format(pin["version"]):
                raise ValueError("unexpected fork release URL")
            verify(pin, local.read_bytes() if local else download(url))
            print("PASS", name, pin["version"], "local archive" if local else url)
        except (OSError, ValueError, KeyError, tarfile.TarError) as exc:
            print("FAIL", name, "local archive" if local else url, exc)
            errors += 1
    feed = CATALOG.format("staging/preview-catalog" if staging else "preview")
    try:
        if json.loads(download(feed))["plugins"] != pins:
            raise ValueError("coordinated catalog and Setup pins differ")
        print("PASS", feed)
    except (OSError, ValueError, KeyError) as exc:
        print("FAIL", feed, exc)
        errors += 1
    return int(errors != 0)


if __name__ == "__main__":
    raise SystemExit(main())
