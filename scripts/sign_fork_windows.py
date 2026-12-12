"""Sign and verify local candidate manifests. The private key stays protected by Windows."""
import hashlib
import json
import os
from pathlib import Path
import sys
import win32crypt
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

root = Path(__file__).resolve().parents[1]
folder = Path(sys.argv[1])
keyfile = Path(os.environ["LOCALAPPDATA"]) / "Harmony-NG/Signing/fork-v4.dpapi"
key = Ed25519PrivateKey.from_private_bytes(win32crypt.CryptUnprotectData(keyfile.read_bytes(), None, None, None, 1)[1])
public = key.public_key()
if public.public_bytes_raw() != (root / "app/core/src/fork-ota.pub").read_bytes():
    sys.exit("Wrong release key")
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def sign(path):
    signature = key.sign(path.read_bytes())
    sidecar = path.with_name(path.name + ".sig")
    sidecar.write_text(signature.hex() + "\n", encoding="ascii", newline="\n")
    public.verify(bytes.fromhex(sidecar.read_text()), path.read_bytes())

ota = folder / "ota4/manifest.json"
manifest = json.loads(ota.read_bytes())
version = (root / "VERSION").read_text().strip()
if manifest["version"] != version or manifest["platform"] != "v4":
    sys.exit("Wrong release")
for name, entry in manifest["files"].items():
    path = ota.parent / name
    if path.stat().st_size != entry["size"] or digest(path) != entry["sha256"]:
        sys.exit("Mismatched payload " + name)
sign(ota)
artifacts = [ota, *sorted(folder.glob("*.zip"))]
release = {"version": version, "platform": "v4", "repository": "avias8/harmony-ng",
           "plugins": json.loads((root / "app/plugins/plugins.json").read_bytes()),
           "sha256": {p.relative_to(folder).as_posix(): digest(p) for p in artifacts}}
path = folder / "release-manifest.json"
path.write_text(json.dumps(release, indent=2) + "\n", encoding="utf8", newline="\n")
sign(path)
sums = folder / "sha256sums.txt"
sums.write_text("".join(f"{digest(p)}  {p.name}\n" for p in [*artifacts[1:], path]),
                encoding="ascii", newline="\n")
sign(sums)
print("Signed and verified", len(manifest["files"]), "OTA files and", len(artifacts), "release entries")
