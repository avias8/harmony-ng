"""Package the native release build and verify it from a fresh extraction. Python 3.11+."""
import argparse
import hashlib
import io
import os
from pathlib import Path, PurePosixPath
import platform
import plistlib
import shutil
import stat
import subprocess
import tempfile
import tomllib
import urllib.request
import zipfile

DESKTOP = Path(__file__).resolve().parents[1]
RELEASE = DESKTOP / "target/release"
VERSION = tomllib.loads((DESKTOP / "Cargo.toml").read_text("utf8"))["package"]["version"]
HUB_VERSION = (DESKTOP / "assets/hub-version.txt").read_text("ascii").strip()
HUB_URL = (f"https://github.com/avias8/harmony-ng/releases/download/hub-v{HUB_VERSION}/"
           f"harmony-hub-v{HUB_VERSION}.zip")
HUB_SHA = "b5f837ded4f04d8d2ac54fc436016550e70a5eaef80efd51a1a952fad08e9b57"
APP = "Harmony-NG Setup"
MAC_EXE = Path(APP + ".app/Contents/MacOS/harmony-ng-setup")
WIN_EXE = Path(APP + ".exe")


def unpack_hub(data, folder):
    # Verify the same bytes we unpack. Never copy a working release or its backups.
    if hashlib.sha256(data).hexdigest() != HUB_SHA:
        raise ValueError("Incorrect Hub release SHA-256")
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for entry in archive.infolist():
            path = PurePosixPath(entry.filename)
            if (path.is_absolute() or ".." in path.parts or "\\" in entry.filename
                    or ":" in entry.filename or stat.S_ISLNK(entry.external_attr >> 16)
                    or path.parts[0] not in {"bin", "config", "kernel6", "scripts", "tools",
                                             "www", "VERSION", "deploy_hub.py"}):
                raise ValueError(f"Unexpected Hub archive entry {entry.filename}")
            archive.extract(entry, folder)
    if (folder / "VERSION").read_text().strip() != HUB_VERSION:
        raise ValueError("Incorrect Hub version")


def copy_app(folder, mac):
    if not mac:
        shutil.copyfile(RELEASE / "harmony-ng-setup.exe", folder / WIN_EXE)
        return
    app = Path(APP + ".app")
    # Only the files created by scripts/build-mac.sh belong in the bundle.
    for relative in [MAC_EXE, app / "Contents/Info.plist", app / "Contents/Resources/AppIcon.icns",
                     app / "Contents/_CodeSignature/CodeResources"]:
        (folder / relative).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(RELEASE / relative, folder / relative)
    info = plistlib.loads((folder / app / "Contents/Info.plist").read_bytes())
    if info["CFBundleShortVersionString"] != VERSION:
        raise ValueError("Update macos/Info.plist to match Cargo.toml")


def smoke_test(archive, work, name, mac, signing=None, upgrade_only=False, owner_setup=False):
    dest = work / "extracted"
    dest.mkdir()
    root = dest / name
    if mac:
        subprocess.run(["ditto", "-x", "-k", archive, dest], check=True)
        subprocess.run(["codesign", "--verify", "--strict", root / (APP + ".app")], check=True)
    else:
        with zipfile.ZipFile(archive) as package:
            package.extractall(dest)
        if signing:
            signing.verify_bundle(root)
    # Never fall back to developer overrides or to another release on this machine.
    env = os.environ.copy()
    for var in ("HARMONY_NG_FOLDER", "HNG_STOCK_BUSYBOX"):
        env.pop(var, None)
    check = [root / (MAC_EXE if mac else WIN_EXE), "--check-bundle"]
    if owner_setup:
        check.append("--require-owner-setup")
    elif upgrade_only:
        check.append("--require-upgrade-only")
    subprocess.run(check, cwd=work, env=env, timeout=30, check=True)
    helper = root / ("hng-remote" if mac else "hng-remote.exe")
    with helper.open("ab") as f:
        f.write(b"damaged")
    if subprocess.run(check, cwd=work, env=env, timeout=30, capture_output=True).returncode != 1:
        raise RuntimeError("Setup did not reject a modified remote installer")
    shutil.copy2(work / name / helper.name, helper)
    # Only damage the throwaway extraction. An incomplete package must fail closed.
    rf = root / "Hub files/bin/hub_rf"
    original = rf.read_bytes()
    rf.write_bytes(original + b"wrong build")
    if subprocess.run(check, cwd=work, env=env, timeout=30, capture_output=True).returncode != 1:
        raise RuntimeError("Setup accepted a different Hub RF binary")
    rf.write_bytes(original)
    (root / "Hub files/tools/bin/busybox").unlink()
    rejected = subprocess.run(check, cwd=work, env=env, timeout=30, capture_output=True)
    if rejected.returncode != 1:
        raise RuntimeError("Setup did not reject a missing stock backup utility as expected")


def upgrade_guide():
    return (
        f"Harmony-NG Setup {VERSION} for Windows x64 | Unsigned preview\n"
        f"Includes the avias8 Hub and touchscreen updates for {HUB_VERSION}.\n\n"
        "Only for existing Harmony-NG devices. This cannot convert Logitech firmware.\n"
        "Use a spare v4 Hub on Harmony-NG 4.x no newer than the included update.\n"
        "This build has not been validated on hardware. Windows may warn about the\n"
        "unknown publisher. Check the ZIP checksum on GitHub before opening Setup.\n\n"
        "1. Extract the whole ZIP into a private, writable folder outside cloud sync.\n"
        "2. Use the PC with your Hub owner key on the same network as your Hub.\n"
        "3. Open Harmony-NG Setup.exe and choose Upgrade Harmony-NG. Review the Hub\n"
        "   before continuing. Keep it powered and the PC awake during the update.\n"
        "4. Review activities before adding Matter to your home. Sign in to the Hub\n"
        "   when prompted. Keep pairing codes private. You can skip this step.\n"
        "5. For a touchscreen already on Harmony-NG, use its owner key, OpenSSH and\n"
        "   a USB data cable. Companion and Smart Control need no USB firmware update.\n\n"
        "Keep Hub files/backups when moving or replacing this folder. Do not share backups.\n"
        "For help or newer downloads visit https://github.com/avias8/harmony-ng/releases\n"
    )


def owner_guide():
    """Text in the public ZIP. Keep the stock-firmware prerequisite above the fold."""
    return f"""Harmony-NG Setup {VERSION} for Windows x64 | Unsigned preview
Includes Hub and supported touchscreen software {HUB_VERSION} from avias8.

Before you start
  Installing on Logitech firmware requires a Hub that already accepts this PC's
  Harmony owner key over SSH. An untouched factory Hub cannot be converted by
  this preview. USB detection alone does not mean a Hub is ready to install.
  If your only remote is a stock touchscreen, keep it and the Hub on Logitech.

  Use a spare Hub on a trusted network. This build has been checked in simulation.
  Windows may warn about the publisher. Compare the ZIP's SHA-256 with the
  release notes before opening Setup. A checksum does not verify the publisher.
  Extract the entire ZIP to a new, private, writable folder outside cloud sync.
  Keep Harmony-NG Setup.exe, hng-remote.exe and Hub files together.
  Keep existing Hub files/backups folders. Never share keys, backups or codes.

Choose a path in Harmony-NG Setup.exe
  Back up only (Logitech firmware with existing owner access)
    Keep the Hub on your network and connect one Hub by USB. Choose Back up only,
    check the Hub address, then Save backup. Setup checks the dated TAR for
    both /cache and /data. Use Show file to keep a private second copy.
    This does not install firmware or make a full flash image. If verification
    fails, stop here. A simulated preview never saves a real backup.

  Logitech firmware with owner access
    Connect one supported Hub to this PC with a USB data cable. Choose Set up Hub.
    Check the Hub and Wi-Fi, then choose whether to keep devices and activities.
    Setup verifies owner access and identity and backs up the Hub before replacing
    firmware. Keep USB power connected and the computer awake until verification.

  Already running Harmony-NG
    Use the PC with the Hub owner key on the same network. Choose Upgrade
    Harmony-NG for compatible v4 Hubs running 4.x through {HUB_VERSION}. If you
    already have this build, choose Manage a Hub to skip the firmware update.

  Matter, plugins and remotes
    Review activities in Matter before pairing. Keep setup codes private.
    In Plugins, choose equipment for network control. To combine Apple TV with an
    infrared device, check the name and address first. Refresh after an error.
    Removing a plugin can delete its data and pairings.
    In Remotes, pair or test a handset. PS3 Blu-ray needs compatible Hub firmware.
    Companion and Smart Control can pair directly. Updating touchscreen remotes
    requires an existing Harmony-NG installation, owner access, a USB network
    connection and OpenSSH Client. A Hub install never updates a remote.

To explore without hardware, run "Harmony-NG Setup.exe" --preview from Command
Prompt in the extracted folder. Look for Simulated Hub and use made-up details.

https://github.com/avias8/harmony-ng/releases

Image credits
  Harmony handset images from Logitech Harmony support. Smart Control product
  photograph from Newegg. PS3 Bluetooth remote photo by Evan-Amos. These images
  are credited separately from the project's software license. Sources:
  https://github.com/avias8/harmony-ng/blob/69616092/app/gpui-ios/README.md#product-images
"""


def package(output, data, *, signing=None, upgrade_input=None, owner_setup=False):
    target = {("Windows", "amd64"): "windows-x64",
              ("Darwin", "arm64"): "macos-arm64"}.get((platform.system(), platform.machine().lower()))
    if not target:
        raise ValueError("Build on Windows x64 or Apple Silicon")
    mac = target.startswith("macos")
    if owner_setup and not upgrade_input:
        raise ValueError("Owner Setup requires the verified Windows runtime")
    if upgrade_input and (mac or signing):
        raise ValueError("Upgrade downloads require the unsigned Windows build")
    if signing and mac:
        raise ValueError("Windows signing requires a Windows x64 host")
    name = f"Harmony-NG-Setup-{VERSION}-{target}"
    warning = ""
    if signing:
        name += "-local-test"
        warning = ("LOCAL TEST ONLY. Both Windows executables use an untrusted test certificate.\n"
                   "Do not distribute this build or change Windows trust settings.\n\n")
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as scratch:
        work = Path(scratch)
        root = work / name
        if upgrade_input:
            upgrade_input(data, root / "Hub files")
        else:
            unpack_hub(data, root / "Hub files")
        if signing:
            signing.build(root)
            signing.verify_bundle(root)
        else:
            if upgrade_input:
                target_dir = Path(os.environ.get("CARGO_TARGET_DIR", DESKTOP / "target"))
                shutil.copyfile(target_dir / "release/harmony-ng-setup.exe", root / WIN_EXE)
            else:
                copy_app(root, mac)
            helper = "hng-remote" if mac else "hng-remote.exe"
            helper_dir = "upgrade-helper" if upgrade_input else "remote"
            shutil.copy2(DESKTOP / "target" / helper_dir / helper, root / helper)
        shutil.copyfile(DESKTOP.parents[1] / "LICENSE", root / "LICENSE")
        (root / "Start Here.txt").write_text(
            owner_guide() if owner_setup else upgrade_guide() if upgrade_input else warning + f"Harmony-NG Setup {VERSION} for {target}\nIncludes Hub {HUB_VERSION} (prerelease).\n\n"
            "Experimental firmware. Use a spare Hub. This build has not been tested on hardware.\n"
            "Download future Setup versions from https://github.com/avias8/harmony-ng/releases\n"
            "Hub and touchscreen updates use avias8 signing and download sources.\n"
            "This local preview has no live update feed yet.\n\n"
            "Ultimate and other touchscreen remotes will not work until each remote runs Harmony-NG.\n"
            "Check each touchscreen remote before changing the Hub. The Hub install will not update it.\n"
            "Check remote reads the model and firmware without installing anything.\n"
            "Already running Harmony-NG? Choose Upgrade Harmony-NG over Wi-Fi on the PC with the\n"
            "Hub owner key. Review the avias8 release, back up and upgrade, then set up Matter and\n"
            "your remotes. Touchscreen updates require Harmony-NG and a USB data cable.\n"
            "Keep stock touchscreens and their Hubs on Logitech software. Stock conversion is\n"
            "unverified and changes a remote before backup. Older Logitech firmware is not\n"
            "automatically updated. This upgrade guide is for existing Harmony-NG remotes only.\n"
            "Touchscreen updates require owner-authorized USB Ethernet and OpenSSH.\n"
            "A backup is required before installation. Keep the computer awake and the handset connected.\n"
            "After setup, open Remotes and test a button. Choose Pair remote only if needed.\n"
            "Companion and Smart Control pair directly without a USB install.\n\n"
            "Extract the entire ZIP into a private, writable folder outside cloud sync.\n"
            "Keep Harmony-NG Setup, hng-remote and Hub files together. Open Harmony-NG Setup.\n"
            "For an existing Harmony-NG Hub, choose Upgrade Harmony-NG. No Hub USB cable needed.\n\n"
            "For a new Hub only, connect one Hub by USB data cable. Check the Hub and network.\n"
            "Start install enables SSH, then saves backups before replacing the firmware.\n"
            "Keep the USB cable connected and the computer awake until Setup finishes.\n\n"
            "Preserve Hub files/backups when moving or upgrading. Never share that folder.\n",
            encoding="utf8")
        archive = work / (name + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as package_zip:
            for file in sorted(root.rglob("*")):
                if file.is_file():
                    package_zip.write(file, file.relative_to(work))
        smoke_test(archive, work, name, mac, signing, bool(upgrade_input), owner_setup)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        checksum = work / (archive.name + ".sha256")
        checksum.write_text(f"{digest}  {archive.name}\n", encoding="ascii", newline="\n")
        for result in (archive, checksum):
            result.replace(output / result.name)
        print(f"{digest}  {output / archive.name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hub-zip", type=Path, help="use a local copy of the pinned Hub ZIP")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.hub_zip:
        data = args.hub_zip.read_bytes()
    else:
        with urllib.request.urlopen(HUB_URL, timeout=90) as response:
            data = response.read()
    package(args.output.resolve(), data)


if __name__ == "__main__":
    main()
