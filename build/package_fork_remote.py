"""Assemble the v4 touchscreen USB runtime from the same bytes sent over RF."""
from pathlib import Path
from hashlib import sha256
import sys
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BASE_SHA = "7732c155efce19fc14114eba1985fb3ff0548bf010084a1b8f5420beb43e5f73"
version = (ROOT / "VERSION").read_text().strip()
base, out = map(Path, sys.argv[1:])
if sha256(base.read_bytes()).hexdigest() != BASE_SHA:
    sys.exit("Wrong base remote ZIP")
arm = ROOT / "remote/bin"
if (arm / "platform").read_text().strip() != "v4":
    sys.exit("Expected v4 remote build")
files = {"VERSION": (version + "\n").encode(), "bin/platform": b"v4\n"}
with zipfile.ZipFile(base) as z:
    for name in ("dropbear", "dropbearkey", "scp"):
        files["bin/" + name] = z.read("bin/" + name)
files["bin/busybox"] = (arm / "busybox").read_bytes()
with tarfile.open(out / "ota4/bin/arm/remote_ui.ota.gz") as t:
    for entry in t:
        if entry.isdir():
            continue
        name = entry.name.removeprefix("./")
        if not entry.isfile() or ".." in name.split("/") or "\\" in name or ":" in name:
            sys.exit("Unsafe entry")
        if name.startswith("themes/") or name in ("remote_ui", "remote_sync"):
            name = "bin/" + name
        elif name not in ("rcS.local", "init.sh", "remote_watchdog.sh", "safe_reboot.sh", "factory_reset.sh"):
            sys.exit("Unexpected entry " + name)
        if name in files:
            sys.exit("Duplicate file")
        files[name] = t.extractfile(entry).read()
for name in ("remote_ui", "remote_sync", "dropbear", "dropbearkey", "scp", "busybox"):
    data = files["bin/" + name]
    if data[:6] != b"\x7fELF\x01\x01" or data[18:20] != b"\x28\x00":
        sys.exit("Not ARM " + name)
zip_path = out / f"harmony-remote-v{version}.zip"
with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
    for name, data in sorted(files.items()):
        z.writestr(name, data)
digest = sha256(zip_path.read_bytes()).hexdigest()
zip_path.with_suffix(".zip.sha256").write_text(f"{digest}  {zip_path.name}\n")
print(digest, len(files), "USB files")
