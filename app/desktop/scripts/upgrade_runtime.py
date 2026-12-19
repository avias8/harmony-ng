"""Prepare and validate the single read-only firmware input for desktop Setup builds."""
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path, PurePosixPath
import re
import stat
import tarfile
import zipfile

import package_setup as setup


RUNTIME = f"setup-runtime-v{setup.HUB_VERSION}.zip"
REMOTE = "remote.zip"
# The touchscreen package has its own version and digest. A newer Hub release never changes it.
REMOTE_VERSION = setup.REMOTE_VERSION
REMOTE_SHA = "637e7b8bc8f23dbbf69ef1a272ec6538af66eebc087c5e259099d98a07550bc7"
REMOTE_TAG = f"remote-v{REMOTE_VERSION}-kernel6-beta.1"
REMOTE_URL = (
    f"https://github.com/avias8/harmony-ng/releases/download/{REMOTE_TAG}/"
    f"harmony-remote-v{REMOTE_VERSION}.zip"
)

# What `compose` reads: a reviewed Hub archive with the kernel, root file system and recovery
# tools, and the signed Hub update whose programs replace the ones in it.
BASE = "harmony-hub-v4.0.2.zip"
BASE_SHA = "b5f837ded4f04d8d2ac54fc436016550e70a5eaef80efd51a1a952fad08e9b57"
UPDATE = "hub_ota.tar.gz"
KEPT = ("kernel6/", "tools/", "deploy_hub.py")
# The update keeps these in other folders than the Hub archive does.
MOVED = {"lib/libbearssl.so.0": "bin/libbearssl.so.0", "scripts/platform": "bin/platform"}
# Names hub_util is also started by.
UTIL_COPIES = ("bin/hub_sntp", "bin/hub_usbwifi")


def pins():
    files = json.loads((setup.DESKTOP / "assets/hub-files.json").read_text("utf8"))
    return {key: val for key, val in files.items() if not key.endswith(".py")}


def remote_pins():
    files = json.loads((setup.DESKTOP / "assets/remote-files.json").read_text("utf8"))
    return {key: val for key, val in files.items() if not key.endswith(".py")}


def unpack_remote(data, destination):
    """Validate remote.zip against REMOTE_SHA and assets/remote-files.json before extracting."""
    if sha256(data).hexdigest() != REMOTE_SHA:
        raise ValueError("Remote ZIP checksum mismatch")
    inventory = remote_pins()
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        entries = []
        for info in archive.infolist():
            if info.is_dir():
                continue
            path = PurePosixPath(info.filename)
            if (path.is_absolute() or ".." in path.parts or "\\" in info.filename
                    or ":" in info.filename or stat.S_ISLNK(info.external_attr >> 16)):
                raise ValueError(f"Unexpected remote archive entry {info.filename}")
            # The release bundle's Python tools are not part of Setup (remote_pins)
            if not info.filename.endswith(".py"):
                entries.append(info.filename)
        if sorted(entries) != sorted(inventory):
            raise ValueError("Unexpected, duplicate or missing remote entries")
        contents = {}
        for name, digest in inventory.items():
            if archive.getinfo(name).file_size > 32 * 1024 * 1024:
                raise ValueError("Oversized remote entry")
            value = archive.read(name)
            if sha256(value).hexdigest() != digest:
                raise ValueError(f"Remote SHA-256 mismatch for {name}")
            contents[name] = value
    if destination is not None:
        for name, value in contents.items():
            path = destination / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(value)


def release_keys():
    """The Ed25519 keys a Hub accepts for a release, from the firmware source."""
    source = (setup.DESKTOP.parents[1] / "payload/source/ota_keys.h").read_text("utf8")
    line = re.search(r"#define OTA_RELEASE_PUBKEYS (.*)", source).group(1)
    return [bytes(int(byte, 16) for byte in re.findall(r"0x([0-9a-fA-F]{2})", key))
            for key in re.findall(r"\{([^}]*)\}", line)]


def signed_update(source):
    """The files of the Hub update, once the release key, version and digest are confirmed."""
    from cryptography.exceptions import InvalidSignature
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

    manifest = (source / "manifest.json").read_bytes()
    signature = bytes.fromhex((source / "manifest.json.sig").read_text("ascii").strip())
    for key in release_keys():
        try:
            Ed25519PublicKey.from_public_bytes(key).verify(signature, manifest)
            break
        except InvalidSignature:
            continue
    else:
        raise ValueError("The Hub update is not signed by the release key")
    review = json.loads(manifest)
    data = (source / UPDATE).read_bytes()
    if review["version"] != setup.HUB_VERSION or review["platform"] != "v4":
        raise ValueError(f"Expected the Hub {setup.HUB_VERSION} update for v4")
    if sha256(data).hexdigest() != review["files"][UPDATE]["sha256"]:
        raise ValueError("The Hub update does not match its signed manifest")
    files = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for entry in archive:
            if entry.isdir():
                continue
            name = entry.name.removeprefix("./")
            if name in UTIL_COPIES and not entry.isfile() and entry.linkname.endswith("hub_util"):
                continue
            if not entry.isfile() or PurePosixPath(name).is_absolute() or ".." in PurePosixPath(name).parts:
                raise ValueError(f"Unexpected update entry {entry.name}")
            files[MOVED.get(name, name)] = archive.extractfile(entry).read()
    for name in UTIL_COPIES:
        files[name] = files["bin/hub_util"]
    return files


def compose(source, output):
    """The Hub archive of a release published as an update only. Prints the digest to review."""
    base = (source / BASE).read_bytes()
    if sha256(base).hexdigest() != BASE_SHA:
        raise ValueError("The base Hub archive does not match the reviewed one")
    files = signed_update(source)
    with zipfile.ZipFile(io.BytesIO(base)) as archive:
        for name in archive.namelist():
            if name.startswith(KEPT) and not name.endswith("/"):
                if name in files:
                    raise ValueError(f"The update replaces {name}. Review it first")
                files[name] = archive.read(name)
    if files["VERSION"].decode("ascii").strip() != setup.HUB_VERSION:
        raise ValueError("Incorrect Hub version")
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as result:
        for name in sorted(files):
            result.writestr(zipfile.ZipInfo(name), files[name], zipfile.ZIP_DEFLATED)
    output.mkdir(exist_ok=True, parents=True)
    name = f"harmony-hub-v{setup.HUB_VERSION}.zip"
    (output / name).write_bytes(data.getvalue())
    (output / "hub-files.json").write_text(
        json.dumps({name: sha256(value).hexdigest() for name, value in sorted(files.items())}, indent=2)
        + "\n", encoding="utf8", newline="\n")
    print(sha256(data.getvalue()).hexdigest(), name)


def prepare(source, output):
    """One-time offline step for each new firmware release. No developer files."""
    hub = (source / f"harmony-hub-v{setup.HUB_VERSION}.zip").read_bytes()
    handset = (source / f"harmony-remote-v{REMOTE_VERSION}.zip").read_bytes()
    if sha256(hub).hexdigest() != setup.HUB_SHA or sha256(handset).hexdigest() != REMOTE_SHA:
        raise ValueError("Firmware input does not match the reviewed archives")
    data = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(hub)) as source_zip, zipfile.ZipFile(data, "w") as result:
        for name in sorted(pins()):
            result.writestr(zipfile.ZipInfo(name), source_zip.read(name), zipfile.ZIP_DEFLATED)
        result.writestr(zipfile.ZipInfo(REMOTE), handset)
    verify(data.getvalue())
    output.mkdir(exist_ok=True, parents=True)
    (output / RUNTIME).write_bytes(data.getvalue())
    print(sha256(data.getvalue()).hexdigest(), RUNTIME)


def verify(data, destination=None, remote_destination=None):
    """Validate all names and bytes before writing. Paths come from the source inventory."""
    inventory = {**pins(), REMOTE: REMOTE_SHA}
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        if sorted(archive.namelist()) != sorted(inventory):
            raise ValueError("Unexpected, duplicate or missing runtime entries")
        contents = {}
        for name, digest in inventory.items():
            if archive.getinfo(name).file_size > 32 * 1024 * 1024:
                raise ValueError("Oversized runtime entry")
            value = archive.read(name)
            if sha256(value).hexdigest() != digest:
                raise ValueError(f"Runtime SHA-256 mismatch for {name}")
            contents[name] = value
    handset = contents.pop(REMOTE)
    if remote_destination is not None:
        unpack_remote(handset, remote_destination)
    if destination is not None:
        for name, value in contents.items():
            path = destination / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(value)
    return handset


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["compose", "prepare", "package"])
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    profile = parser.add_mutually_exclusive_group()
    profile.add_argument("--owner-setup", action="store_true", help="Windows or Mac owner-key installation and upgrades")
    profile.add_argument("--unified-setup", action="store_true", help="Unified Windows or Mac Setup (factory first-install + shared foundation)")
    profile.add_argument("--full", action="store_true", help="Windows or Mac Setup with factory Hub and touchscreen installation")
    parser.add_argument("--arch", choices=["arm64", "x86_64", "universal"], help="macOS target architecture")
    args = parser.parse_args()
    if (args.owner_setup or args.unified_setup or args.full) and args.command != "package":
        parser.error("A Setup profile applies to packaging only")
    if args.command == "prepare":
        prepare(args.source, args.output)
    elif args.command == "compose":
        compose(args.source, args.output)
    else:
        runtime = (args.source / RUNTIME).read_bytes()
        setup.package(args.output.resolve(), runtime, upgrade_input=verify, owner_setup=args.owner_setup,
                      unified_setup=args.unified_setup, full=args.full, target_arch=args.arch)
