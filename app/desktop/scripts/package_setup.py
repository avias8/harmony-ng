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
REMOTE_VERSION = (DESKTOP / "assets/remote-version.txt").read_text("ascii").strip()
HUB_URL = (f"https://github.com/avias8/harmony-ng/releases/download/hub-v{HUB_VERSION}/"
           f"harmony-hub-v{HUB_VERSION}.zip")
HUB_SHA = "27ea55d037fbc636e817e7c10e71de4714d9bd983cd389b51cf02a2d3ecd3e35"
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
    files = [MAC_EXE, app / "Contents/Info.plist", app / "Contents/Resources/AppIcon.icns",
             app / "Contents/_CodeSignature/CodeResources"]
    profile = app / "Contents/embedded.provisionprofile"
    if (RELEASE / profile).is_file():
        files.append(profile)
    for relative in files:
        (folder / relative).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(RELEASE / relative, folder / relative)
    info = plistlib.loads((folder / app / "Contents/Info.plist").read_bytes())
    if info["CFBundleShortVersionString"] != VERSION:
        raise ValueError("Update macos/Info.plist to match Cargo.toml")


def smoke_test(archive, work, name, mac, signing=None, upgrade_only=False, owner_setup=False, full=False, unified_setup=False):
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
    if unified_setup:
        check.append("--require-unified-setup")
    elif full:
        check.append("--require-stock-hub")
    elif owner_setup:
        check.append("--require-owner-setup")
    elif upgrade_only:
        check.append("--require-upgrade-only")
    subprocess.run(check, cwd=work, env=env, timeout=30, check=True)
    remote_ui = root / "Remote files/bin/remote_ui"
    original_ui = remote_ui.read_bytes()
    remote_ui.write_bytes(original_ui + b"damaged")
    if subprocess.run(check, cwd=work, env=env, timeout=30, capture_output=True).returncode != 1:
        raise RuntimeError("Setup did not reject modified remote files")
    remote_ui.write_bytes(original_ui)
    # Only damage the throwaway extraction. An incomplete package must fail closed.
    rf = root / "Hub files/bin/hub_rf"
    original = rf.read_bytes()
    rf.write_bytes(original + b"wrong build")
    if subprocess.run(check, cwd=work, env=env, timeout=30, capture_output=True).returncode != 1:
        raise RuntimeError("Setup accepted a different Hub RF binary")
    rf.write_bytes(original)
    helper = root / "Hub files/tools/bin/busybox"
    if owner_setup or unified_setup or full:
        damaged = bytearray(helper.read_bytes())
        damaged[-1] ^= 1
        helper.write_bytes(damaged)
        if subprocess.run(check, cwd=work, env=env, timeout=30, capture_output=True).returncode != 1:
            raise RuntimeError("Setup accepted a modified stock backup tool")
    helper.unlink()
    rejected = subprocess.run(check, cwd=work, env=env, timeout=30, capture_output=True)
    if rejected.returncode != 1:
        raise RuntimeError("Setup did not reject a missing recovery utility as expected")


def upgrade_guide(label="Unsigned preview"):
    return (
        f"Harmony-NG Setup {VERSION} for Windows x64 | {label}\n"
        f"Includes avias8 Hub software {HUB_VERSION} and touchscreen software {REMOTE_VERSION}.\n\n"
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
        "5. For a touchscreen already on Harmony-NG, use its owner key and a USB\n"
        "   data cable. Companion and Smart Control need no USB firmware update.\n\n"
        "Keep Hub files/backups when moving or replacing this folder. Do not share backups.\n"
        "For help or newer downloads visit https://github.com/avias8/harmony-ng/releases\n"
    )


def owner_guide(mac=False, target=None):
    """The checked public runtime never enrols a new owner or converts a handset."""
    linux = (target or "").startswith("linux-")
    if linux:
        platform_label = f"Linux {target.removeprefix('linux-')} | Preview"
    elif target == "macos-universal":
        platform_label = "Intel and Apple silicon | Experimental preview"
    elif mac:
        platform_label = ("Intel Mac (x86_64) | Experimental preview"
                          if target == "macos-x86_64"
                          else "Apple silicon | Experimental preview")
    else:
        platform_label = "Windows x64 | Unsigned preview"
    show = "Show in folder" if linux else "Show in Finder" if mac else "Show in File Explorer"
    backup_help = (
        "Setup never uploads a tool during its automatic read-only checks.\n"
        "     If the Hub lacks tools or file metadata, Allow once lets Setup copy\n"
        "     and run the bundled BusyBox in Hub RAM for this backup only.\n"
        "     Keep USB and Wi-Fi connected until removal is confirmed. If removal\n"
        "     is uncertain, keep any verified copy and stop. Installation is blocked.\n"
        "     Retry read-only checks again without uploading. Stop here declines."
    )
    platform_help = (
        f"macOS Setup build {mac_build()}. Allow Local Network access when macOS asks.\n"
        "  Recheck this build on a spare Hub. Installation, restore and the\n"
        "  Apple silicon fallback still need hardware testing.\n"
        "  Use a standard Hub (skin 97 or 106) with Logitech firmware 4.15.600.\n"
        "  Choose the existing OpenSSH private key (without .pub) and trusted\n"
        "  hosts file. You can use the original pair from Windows. Setup reads\n"
        "  these files for this installation only. Keep them available.\n"
        "  Keep Harmony-NG Setup.app, Remote files and Hub files together.\n"
        "  Open Setup from the complete extracted folder, with a USB data cable."
        if mac else
        f"Windows Setup build {mac_build()}. Pro 2400 owners with existing SSH access can use Ethernet.\n"
        "  For USB use a standard Hub (skin 97 or 106) on Logitech firmware 4.15.600.\n"
        "  Windows may warn about the publisher. This build is unsigned.\n"
        "  Keep Harmony-NG Setup.exe, Remote files and Hub files together.\n"
        "  In Parallels, use a private local C: folder and connect USB to Windows."
    )
    demo = ('"./Harmony-NG Setup.app/Contents/MacOS/harmony-ng-setup"' if mac else '"Harmony-NG Setup.exe"')
    if linux:
        platform_help = (
            f"Linux Setup build {mac_build()}. Run as your normal desktop user.\n"
            "  Use a standard Hub (skin 97 or 106) with Logitech firmware 4.15.600 for first install.\n"
            "  Keep the programs, Hub files and Remote files together.\n"
            "  For device permissions, choose Other connections, then Check USB connection.\n"
            "  Use a graphical desktop with X11 or Wayland, glibc 2.39 or later and Vulkan.\n"
            "  The Debian package includes the USB access rule. For the portable download,\n"
            "  if USB diagnostics report a permission problem, run these commands from the\n"
            "  extracted Harmony-NG folder after verifying the download.\n\n"
            "    sudo install -m 0644 70-harmony-ng.rules /etc/udev/rules.d/70-harmony-ng.rules\n"
            "    sudo udevadm control --reload-rules\n\n"
            "  Reconnect the USB cable and reopen Setup as your normal user."
        )
        demo = "./harmony-ng-setup"
    app = "Harmony-NG Setup.app" if mac else "harmony-ng-setup" if linux else "Harmony-NG Setup.exe"
    lan_help = f"""
USB or LAN
  Setup looks for USB and LAN Hubs. Choose Install Harmony-NG for a supported
  Logitech USB Hub with owner access, or Update for an existing Harmony-NG Hub.
  For a missing Hub, choose Look again or Other connections to enter an address.
  Choose Manage for settings, activities, pairing and backups.
  Choose Check for updates to review the version. A matching stable version
  needs no update. Choose Done or Manage to continue without reinstalling.
  A Harmony-NG USB Hub needs its USB network adapter and a data cable.
  Connect only one. Confirm its fingerprint only on a trusted direct cable.
  After verification, Setup remembers the USB Hub for your user account.
  To forget it, choose Update for that Hub and open Owner access options.
  Manage > Matter guides Apple Home, Google Home, Home Assistant and
  experimental Alexa pairing. Already paired? Choose Add another app.
  Get a temporary code from the current app. Keep your original pairing.
  Keep this computer online for signed downloads. The USB Hub can stay off Wi-Fi.
  Leave the cable connected through verification after restart.
  Update remote offers USB updates and checks through a paired Hub.

Pro 2400 over Ethernet
  Keep the computer online. It downloads the signed 4.1.2 system and matching
  programs. The compact image needs 2,972 KB including the safety margin.
  Keep your original Python backups. To check a previous settings TAR, copy
  golden_hub_backup.tar or stock_hub_backup_latest.tar beside {app}.
  Choose Other connections, then Pro 2400 over LAN. Enter the IPv4 address and check
  the owner files. Leave the serial blank for automatic detection or enter
  it for an extra check. Setup requires the factory identity and model to match.
  Select Check Pro 2400, Continue, then Verify owner access.
  Go to step 2 below. Keep Ethernet connected throughout. Setup checks the
  archive against the live Hub and saves a fresh copy if it cannot match it.
  The separate six-part rollback backup must also finish before installation.
"""
    return f"""Harmony-NG Setup {VERSION} for {platform_label}
Includes Hub software {HUB_VERSION} and touchscreen software {REMOTE_VERSION} from avias8.

Before you start
  A Logitech Hub must already accept your owner key over SSH.
  An untouched factory Hub cannot be converted by this preview. USB detection
  alone does not grant access. Use a spare Hub on a trusted local network.
  Keep a stock touchscreen and its Hub together on Logitech firmware.

  {platform_help}
  Compare the download’s SHA-256 with the supplied checksum before opening Setup.
  Extract everything into a new writable folder outside cloud sync.
  Keep earlier Hub files/backups folders. Never share keys, backups or codes.

{lan_help}
Save the Logitech settings first
  1. Connect one supported Hub by USB and keep it on its existing network.
     Choose Install Harmony-NG. Check its address. Select the existing OpenSSH
     private key (without .pub) and the matching trusted-hosts file.
     Keep Wi-Fi and choose Verify owner access. Stop on any mismatch.
  2. Choose whether to keep your devices and activities. Select Back up settings.
     Setup tries TAR and BusyBox TAR on the Hub, then a local TAR if needed.
     {backup_help}
  3. Wait for the verified archive screen. Select {show}.
     Keep the dated TAR and its .sha256 file together in a private second
     location. This copy covers /cache and /data. It is not a full firmware
     image or a tested restore. An empty /cache needs live confirmation.
  4. Choose Stop here to finish with the copy. If any check fails, leave
     the Hub on Logitech firmware. For help, use Copy diagnostic details.
     Share only that text. Keep both SSH files and backups private.
     Only choose Continue installation if you intend to replace firmware.
     Keep the Hub powered and this computer awake through installation.

Already running Harmony-NG
  Setup checks for signed stable Hub software. Older v4 Hubs
  install {HUB_VERSION} first. For LAN updates keep the Hub online.
  Setup checks touchscreen software separately when you check the remote.
  Offline, Setup uses compatible included files and blocks downgrades.
  This preview uses simulated backup tests. Hardware coverage is incomplete.

Matter, plugins and remotes
  Review activities before pairing Matter. Keep setup codes private.
  Confirm the device name and address before combining an Apple TV with
  an infrared device. Removing a plugin can delete its data and pairings.
  PS3 Blu-ray needs its plugin from Remote plugins. Companion and Smart Control
  pair directly. Updating a touchscreen requires Harmony-NG on that remote,
  owner access and a USB network connection. Hub updates leave the handset
  unchanged.

Explore with sample data in a terminal in the extracted folder
  {demo} --preview
  Check for Simulated Hub. Use fictional details only.

https://github.com/avias8/harmony-ng/releases

Image credits
  Harmony handset images from Logitech Harmony support. Smart Control product
  photograph from Newegg. PS3 Bluetooth remote photo by Evan-Amos. These images
  are credited separately from the project's software license.
  https://github.com/avias8/harmony-ng/blob/69616092/app/gpui-ios/README.md#product-images
"""


def unified_guide(mac=False, target=None):
    """Start Here guide for the unified desktop Setup (factory first-install + upgrades + Matter)."""
    linux = (target or "").startswith("linux-")
    if linux:
        platform_label = f"Linux {target.removeprefix('linux-')} | Preview"
    elif target == "macos-universal":
        platform_label = "Intel and Apple silicon | Preview"
    elif mac:
        platform_label = ("Intel Mac (x86_64) | Preview"
                          if target == "macos-x86_64"
                          else "Apple silicon | Preview")
    else:
        platform_label = "Windows x64 | Unsigned preview"
    app = "Harmony-NG Setup.app" if mac else "harmony-ng-setup" if linux else "Harmony-NG Setup.exe"
    show = "Show in folder" if linux else "Show in Finder" if mac else "Show in File Explorer"
    if mac:
        platform_help = (
            f"macOS Setup build {mac_build()}. Allow Local Network access when macOS asks.\n"
            "  Keep Harmony-NG Setup.app, Remote files and Hub files together.\n"
            "  Open Setup from the complete extracted folder with a USB data cable."
        )
        demo = '"./Harmony-NG Setup.app/Contents/MacOS/harmony-ng-setup"'
    elif linux:
        platform_help = (
            f"Linux Setup build {mac_build()}. Run as your normal desktop user.\n"
            "  Keep the programs, Hub files and Remote files together.\n"
            "  For device permissions, choose Other connections, then Check USB connection.\n"
            "  The Debian package includes the USB access rule. For the portable download,\n"
            "  if USB diagnostics report a permission problem, run:\n\n"
            "    sudo install -m 0644 70-harmony-ng.rules /etc/udev/rules.d/70-harmony-ng.rules\n"
            "    sudo udevadm control --reload-rules\n\n"
            "  Reconnect the USB cable and reopen Setup as your normal user."
        )
        demo = "./harmony-ng-setup"
    else:
        platform_help = (
            f"Windows Setup build {mac_build()}. Windows may warn about the publisher; this build is unsigned.\n"
            "  Keep Harmony-NG Setup.exe, Remote files and Hub files together.\n"
            "  In Parallels, use a private local C: folder and connect USB to Windows."
        )
        demo = '"Harmony-NG Setup.exe"'
    return f"""Harmony-NG Setup {VERSION} for {platform_label}
Includes Hub software {HUB_VERSION} and touchscreen software {REMOTE_VERSION} from avias8.

One Setup for every supported device
  Connect your device and open {app}. Setup automatically checks USB and LAN
  without duplicates and picks the right guided workflow:

  - Factory Logitech Hub (skins 97/106): updates older Logitech software when needed,
    saves a verified backup ({show}), and installs Harmony-NG.
  - Previously rooted Logitech Hub: verifies existing owner access and resumes setup
    without overwriting your keys or backups.
  - Existing Harmony-NG Hub: checks for signed updates over direct USB (no Hub Wi-Fi
    needed) or over your local network.
  - Up-to-date Harmony-NG Hub: opens Manage directly for settings, backups and pairing.
  - Touchscreen remote (Elite, Ultimate, 950, Touch, Pro 2400): checks, backs up,
    and updates or installs firmware over USB.

Before you start
  {platform_help}
  Compare the download’s SHA-256 with the supplied checksum before opening Setup.
  Extract everything into a new writable folder outside cloud sync.
  Keep earlier Hub files/backups folders. Never share keys, backups or codes.

Guided Matter setup
  Open Manage > Matter to connect Apple Home, Google Home, Home Assistant, and
  experimental Alexa. Keep existing pairings and use a sharing code to add another
  home app. Review activities before pairing.

Pro 2400 over Ethernet
  Choose Other connections, then Pro 2400 over LAN. To check a previous settings
  archive, place golden_hub_backup.tar or stock_hub_backup_latest.tar beside {app}.
  Keep Ethernet connected throughout verification and installation.

Explore with sample data in a terminal in the extracted folder
  {demo} --preview
  Optional preview states via HNG_DEMO: start-factory, start-older-stock,
  start-up-to-date, start-mixed.

https://github.com/avias8/harmony-ng/releases

Image credits
  Harmony handset images from Logitech Harmony support. Smart Control product
  photograph from Newegg. PS3 Bluetooth remote photo by Evan-Amos. These images
  are credited separately from the project's software license.
  https://github.com/avias8/harmony-ng/blob/69616092/app/gpui-ios/README.md#product-images
"""


def full_guide(mac=True, notarized=False):
    """Start Here for the download that also sets up factory Hubs and touchscreens."""
    if mac:
        title = f"macOS (Apple silicon and Intel, build {mac_build()})"
        signed = "Developer ID signed, not notarized. Keep macOS security settings enabled."
        opening = """Keep Harmony-NG Setup.app, Hub files and Remote files together.
  3. Control-click Harmony-NG Setup.app and choose Open. If macOS blocks it,
     use System Settings > Privacy & Security > Open Anyway.
  4. Allow Local Network access. Setup needs it to reach your Hub and remote."""
        if notarized:
            signed = "Developer ID signed and notarized by Apple. Keep macOS security settings enabled."
            opening = """Keep Harmony-NG Setup.app, Hub files and Remote files together.
  3. Open Harmony-NG Setup.app. If macOS asks you to confirm the first time,
     choose Open.
  4. Allow Local Network access. Setup needs it to reach your Hub and remote."""
        computer, untested = "Mac", "a physical Intel Mac"
        driver = ""
    else:
        title = f"Windows x64 (build {mac_build()})"
        signed = "Unsigned. Windows may warn about the publisher. Keep Windows protection on."
        opening = """Keep Harmony-NG Setup.exe, Hub files and Remote files together.
  3. Open Harmony-NG Setup.exe.
  4. If Windows asks about network access, allow private networks only."""
        computer, untested = "PC", "a second Windows PC"
        driver = """
  Windows may list a converted remote as a USB Serial Device. Setup then asks
  for its network driver, USB Ethernet/RNDIS Gadget. Steps:
  https://github.com/avias8/harmony-ng/blob/main/docs/RNDIS_AND_NETWORK_SETUP.md"""
    return f"""Harmony-NG Setup {VERSION} for {title}
{signed}

Included software, each with its own version
  Hub software          {HUB_VERSION}
  Touchscreen software  {REMOTE_VERSION}
  Updating a Hub never changes a touchscreen remote.

Open Setup
  1. Compare the ZIP's SHA-256 with the supplied checksum.
  2. Extract the whole ZIP into a private, writable folder outside cloud sync.
     {opening}

Already running Harmony-NG on a Hub
  Choose Upgrade Harmony-NG and enter the Hub's address. This works over Wi-Fi.
  Use the {computer} account that set up the Hub, because it holds the owner key.
  Setup checks memory and storage, saves a backup, installs {HUB_VERSION} and
  confirms that the Hub runs it. Settings, pairings and plugins are kept.
  Keep the Hub powered and the {computer} awake until Setup finishes.

New Logitech Hub
  Connect one Hub by USB data cable and choose Set up Hub. Setup saves a
  verified backup before it replaces the Logitech firmware.

Touchscreen remote (Elite, Ultimate, 950, Touch, Pro 2400)
  Connect one charged remote by USB data cable. The remote uses a private USB
  network, 192.168.2.x. If another network uses the same addresses, Setup
  pauses and explains what to disconnect.{driver}
  Remote stuck on the Harmony logo? Keep it plugged in. Don't factory reset it.
  Choose View connection details. This only reads, and tells you the next step.
  Copy diagnostic details leaves out keys, passwords and serial numbers.

BETA: touchscreen software {REMOTE_VERSION} needs the remote's new Linux 6.18 system
  A remote already on Harmony-NG: charge it above 40%, connect it by USB and
  choose Back up and move. Setup backs up the whole remote first. Keep it on
  USB and don't press its buttons until Setup says it's done.
  A remote still on Logitech firmware: this beta can't convert it. Use Setup
  0.61.0 build 16 first, then come back to this one.
  This system has run on one Harmony Ultimate only, installed with the Python
  tool. This Setup has not moved a remote yet, and these files have not been
  tried on an Elite or Touch.

Not yet tested on hardware
  This build passed automated and simulated tests only. It has not been run
  against a 32 MB Hub, a Harmony Elite or {untested}.

Keep every Hub files/backups folder when you move or replace this download.
Never share keys, backups or pairing codes.

Guide: https://github.com/avias8/harmony-ng/blob/main/docs/DESKTOP_SETUP_GUIDE.md
Releases: https://github.com/avias8/harmony-ng/releases

Image credits
  Harmony handset images from Logitech Harmony support. Smart Control product
  photograph from Newegg. PS3 Bluetooth remote photo by Evan-Amos. These images
  are credited separately from the project's software license.
  https://github.com/avias8/harmony-ng/blob/69616092/app/gpui-ios/README.md#product-images
"""


def mac_build():
    """One build number for desktop Setup downloads from the same source."""
    return plistlib.loads((DESKTOP / "macos/Info.plist").read_bytes())["CFBundleVersion"]


def package(output, data, *, signing=None, upgrade_input=None, owner_setup=False, unified_setup=False,
            full=False, target_arch=None, remote_data=None):
    host = platform.system()
    arch = target_arch.lower() if (host == "Darwin" and target_arch) else platform.machine().lower()
    target = {("Windows", "amd64"): "windows-x64",
              ("Darwin", "universal"): "macos-universal",
              ("Darwin", "arm64"): "macos-arm64",
              ("Darwin", "x86_64"): "macos-x86_64"}.get((host, arch))
    if not target:
        raise ValueError("Build on Windows x64 or macOS (arm64 or x86_64)")
    mac = target.startswith("macos")
    if full and (owner_setup or unified_setup or signing or not upgrade_input):
        raise ValueError("Full Setup is an unsigned or Mac download made from the verified runtime input")
    if sum(bool(x) for x in (owner_setup, unified_setup, full)) > 1:
        raise ValueError("Choose at most one of --owner-setup, --unified-setup or --full")
    if target == "macos-universal" and not (owner_setup or unified_setup or full):
        raise ValueError("Universal Setup requires --owner-setup, --unified-setup or --full")
    if unified_setup and (signing or not upgrade_input):
        raise ValueError("Unified Setup requires the verified runtime input and no local test signature")
    if owner_setup and not upgrade_input:
        raise ValueError("Owner Setup requires the verified Windows runtime input shared with Mac Setup")
    if upgrade_input and ((mac and not (owner_setup or unified_setup or full)) or signing):
        raise ValueError("Upgrade downloads require the unsigned Windows build")
    if signing and mac:
        raise ValueError("Windows signing requires a Windows x64 host")
    name = f"Harmony-NG-Setup-{VERSION}-{target}"
    if full or unified_setup:
        name = f"Harmony-NG-Setup-{VERSION}-build{mac_build()}-" + (
            f"macOS-{target.removeprefix('macos-')}-unnotarized" if mac else f"{target}-unsigned")
    warning = ""
    if signing:
        name += "-local-test"
        warning = ("LOCAL TEST ONLY. This Windows executable uses an untrusted test certificate.\n"
                   "Do not distribute this build or change Windows trust settings.\n\n")
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as scratch:
        work = Path(scratch)
        root = work / name
        if upgrade_input:
            upgrade_input(data, root / "Hub files", root / "Remote files")
        else:
            unpack_hub(data, root / "Hub files")
            if remote_data is not None:
                import upgrade_runtime
                upgrade_runtime.unpack_remote(remote_data, root / "Remote files")
        if signing:
            signing.build(root)
            signing.verify_bundle(root)
        else:
            if upgrade_input and not mac:
                target_dir = Path(os.environ.get("CARGO_TARGET_DIR", DESKTOP / "target"))
                shutil.copyfile(target_dir / "release/harmony-ng-setup.exe", root / WIN_EXE)
            else:
                copy_app(root, mac)
                if target == "macos-universal":
                    slices = subprocess.check_output(["lipo", "-archs", root / MAC_EXE], text=True)
                    if sorted(slices.split()) != ["arm64", "x86_64"]:
                        raise ValueError("Expected both Intel and Apple silicon Setup slices")
        shutil.copyfile(DESKTOP.parents[1] / "LICENSE", root / "LICENSE")
        (root / "Start Here.txt").write_text(
            unified_guide(mac=mac, target=target) if unified_setup else full_guide(mac) if full else owner_guide(mac=mac, target=target) if owner_setup else upgrade_guide() if upgrade_input else (warning + upgrade_guide("Local test build")) if signing else warning + f"Harmony-NG Setup {VERSION} for {target}\nIncludes Hub {HUB_VERSION} and touchscreen {REMOTE_VERSION} (prerelease).\n\n"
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
            "Touchscreen updates require owner-authorized USB Ethernet.\n"
            "A backup is required before installation. Keep the computer awake and the handset connected.\n"
            "After setup, open Remotes and test a button. Choose Pair remote only if needed.\n"
            "Companion and Smart Control pair directly without a USB install.\n\n"
            "Extract the entire ZIP into a private, writable folder outside cloud sync.\n"
            "Keep Harmony-NG Setup, Remote files and Hub files together. Open Harmony-NG Setup.\n"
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
        # The signed local test is an upgrade-only build. Prove it before it leaves scratch.
        if unified_setup:
            smoke_test(
                archive,
                work,
                name,
                mac,
                signing,
                bool(upgrade_input or signing),
                owner_setup,
                full,
                unified_setup=True,
            )
        else:
            smoke_test(archive, work, name, mac, signing, bool(upgrade_input or signing), owner_setup, full)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        checksum = work / (archive.name + ".sha256")
        checksum.write_text(f"{digest}  {archive.name}\n", encoding="ascii", newline="\n")
        for result in (archive, checksum):
            result.replace(output / result.name)
        print(f"{digest}  {output / archive.name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hub-zip", type=Path, help="use a local copy of the pinned Hub ZIP")
    parser.add_argument("--remote-zip", type=Path, help="use a local copy of the pinned Remote ZIP")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--arch", choices=["arm64", "x86_64"])
    args = parser.parse_args()
    if args.hub_zip:
        data = args.hub_zip.read_bytes()
    else:
        with urllib.request.urlopen(HUB_URL, timeout=90) as response:
            data = response.read()
    if args.remote_zip:
        remote_data = args.remote_zip.read_bytes()
    else:
        import upgrade_runtime
        with urllib.request.urlopen(upgrade_runtime.REMOTE_URL, timeout=90) as response:
            remote_data = response.read()
    package(args.output.resolve(), data, target_arch=args.arch, remote_data=remote_data)


if __name__ == "__main__":
    main()
