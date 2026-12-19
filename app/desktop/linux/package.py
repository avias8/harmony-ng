"""Package the two native Linux apps and verified Hub/remote runtime files."""
import argparse
import gzip
import hashlib
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile

from package_common import ARCHES, copy_file, native

HERE = Path(__file__).resolve().parent
DESKTOP = HERE.parent
ROOT = DESKTOP.parents[1]
sys.path.insert(0, str(DESKTOP / "scripts"))
import upgrade_runtime as runtime

RUNTIME_SHA256 = "634695a711dd3b6631ff89949b11971f04b725103313887b3fe289a7ff73843b"
NAMES = ("harmony-ng-setup", "harmony-ng-companion")
VERSION = runtime.setup.VERSION + "~preview1-1"
RULE = "70-harmony-ng.rules"


def payload(path):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != RUNTIME_SHA256:
        raise ValueError("The approved setup runtime checksum does not match")
    return data


def validate(path, owner_setup=False, unified_setup=False):
    for name in NAMES:
        native(path / name)
    if unified_setup:
        profile = "--require-unified-setup"
    elif owner_setup:
        profile = "--require-owner-setup"
    else:
        profile = "--require-stock-hub"
    subprocess.run([path / NAMES[0], "--check-bundle", profile],
                   check=True, timeout=60)
    companion = (DESKTOP / "assets/companion-version.txt").read_text("ascii").strip()
    for name, expected in zip(NAMES, (f"Harmony-NG Setup {runtime.setup.VERSION}",
                                      f"Harmony-NG Companion {companion}"), strict=True):
        version = subprocess.check_output([path / name, "--version"], text=True, timeout=15)
        if version.strip() != expected:
            raise ValueError(f"Expected {expected}, got {version.strip()!r}")


def portable(folder, filename):
    # Normalized metadata, no local usernames or build paths.
    epoch = int(os.getenv("SOURCE_DATE_EPOCH", "0"))
    def clean(item):
        if not item.isfile() and not item.isdir():
            raise ValueError("Unexpected member type")
        item.uid = item.gid = 0
        item.uname = item.gname = ""
        item.mtime = epoch
        return item

    with filename.open("wb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=epoch, compresslevel=6) as dest:
        with tarfile.open(fileobj=dest, mode="w|") as archive:
            archive.add(folder, arcname="Harmony-NG", filter=clean)


def debian(folder, tree, filename, owner_setup=False, unified_setup=False):
    version = (f"{runtime.setup.VERSION}~preview{runtime.setup.mac_build()}-1"
               if (owner_setup or unified_setup) else VERSION)
    description = (" Upgrade Harmony-NG and set up supported Hubs with existing owner access."
                   if owner_setup else
                   " Install or upgrade Harmony-NG on supported Logitech Harmony Hubs and remotes.")
    arch = ARCHES[platform.machine()][0]
    private = tree / "usr/lib/harmony-ng"
    shutil.copytree(folder, private)
    share = tree / "usr/share"
    for name in NAMES:
        alias = tree / "usr/bin" / name
        alias.parent.mkdir(parents=True, exist_ok=True)
        alias.symlink_to("../lib/harmony-ng/" + name)
        copy_file(HERE / (name + ".desktop"), share / "applications" / (name + ".desktop"))
        copy_file(HERE / (name + ".svg"), share / "icons/hicolor/scalable/apps" / (name + ".svg"))
    doc = share / "doc/harmony-ng-desktop"
    doc.mkdir(parents=True)
    (private / "LINUX.md").rename(doc / "LINUX.md")
    (private / "LICENSE").rename(doc / "copyright")
    rules = tree / "usr/lib/udev/rules.d"
    rules.mkdir(parents=True)
    (private / RULE).rename(rules / RULE)
    control = tree / "DEBIAN"
    control.mkdir()
    size = sum((p.stat().st_size + 1023) // 1024 for p in tree.rglob("*") if p.is_file() and not p.is_symlink())
    (control / "control").write_text(f"""Package: harmony-ng-desktop
Version: {version}
Architecture: {arch}
Section: utils
Priority: optional
Maintainer: Harmony-NG <avias8@users.noreply.github.com>
Homepage: https://github.com/avias8/harmony-ng
Installed-Size: {size}
Depends: libc6 (>= 2.39), libgcc-s1, zlib1g, libfontconfig1, libfreetype6, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libxcb-xkb1, libx11-6, libx11-xcb1, libwayland-client0, libwayland-cursor0, libvulkan1, udev
Recommends: mesa-vulkan-drivers, fonts-noto-core, xdg-utils
Suggests: network-manager
Description: Harmony-NG Setup and Companion for Linux
{description}
 Manage Hub settings and control local activities and devices.
""", encoding="utf-8")
    subprocess.run(["dpkg-deb", "--root-owner-group", "-Zxz", "-z4", "--build", tree, filename], check=True)


def package(data, build, output, owner_setup=False, unified_setup=False):
    if owner_setup and unified_setup:
        raise SystemExit("Choose either --owner-setup or --unified-setup")
    if platform.machine() not in ARCHES or sys.platform != "linux":
        raise SystemExit("Build on the target Linux architecture")
    arch = ARCHES[platform.machine()][0]
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        stage = Path(temp)
        folder = stage / "Harmony-NG"
        runtime.verify(data, folder / "Hub files", folder / "Remote files")
        for name in NAMES:
            copy_file(build / name, folder / name, True)
        copy_file(ROOT / "LICENSE", folder / "LICENSE")
        copy_file(HERE / RULE, folder / RULE)
        if unified_setup:
            guide = runtime.setup.unified_guide(target=f"linux-{platform.machine()}")
            (folder / "LINUX.md").write_text(guide, encoding="utf-8")
            suffix = f"-build{runtime.setup.mac_build()}"
        elif owner_setup:
            guide = runtime.setup.owner_guide(target=f"linux-{platform.machine()}")
            (folder / "LINUX.md").write_text(guide, encoding="utf-8")
            suffix = f"-owner-build{runtime.setup.mac_build()}"
        else:
            copy_file(HERE / "LINUX.md", folder / "LINUX.md")
            suffix = ""
        validate(folder, owner_setup=owner_setup, unified_setup=unified_setup)
        portable(folder, output / f"Harmony-NG-Linux{suffix}-{platform.machine()}.tar.gz")
        debian(folder, stage / "deb", output / f"harmony-ng-desktop{suffix}-{arch}.deb",
               owner_setup=owner_setup, unified_setup=unified_setup)


if __name__ == "__main__":
    os.umask(0o022)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("package",))
    parser.add_argument("archive", type=Path)
    parser.add_argument("--build", type=Path, default=Path(os.getenv("CARGO_TARGET_DIR", DESKTOP / "target")) / "release")
    parser.add_argument("--output", type=Path, default=DESKTOP / "target/downloads")
    parser.add_argument("--owner-setup", action="store_true",
                        help="Require the shared desktop owner build and package its matching guide")
    parser.add_argument("--unified-setup", action="store_true",
                        help="Require the unified desktop Setup build (factory first-install + shared foundation)")
    args = parser.parse_args()
    data = payload(args.archive)
    package(data, args.build.resolve(), args.output.resolve(),
            owner_setup=args.owner_setup, unified_setup=args.unified_setup)
