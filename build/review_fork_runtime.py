"""Prepare a *local review* runtime without editing release pins, downloading or deploying.

Inputs are the complete Hub preview and USB remote ZIPs, not the smaller OTA
artifacts. Pass both independently recorded SHA-256 values and the source commit.
Checks here cannot certify flash, boot, radio, USB or touchscreen behaviour.
"""
import argparse
import gzip
from hashlib import sha256
import io
import json
from pathlib import Path
import re
import shutil
import stat
import struct
import subprocess
import sys
import tarfile
import tempfile
import zipfile
import zlib

from package_fork_remote import check_fonts, FONT, palette_names, require, THEMES

ROOT = Path(__file__).resolve().parents[1]
DESKTOP = ROOT / "app/desktop"
# Same static stock BusyBox as hng_core::hub::stock_export::temporary.
BUSYBOX = "09035af1b52c48b817a9cee4ccdf85ae701ba142f05b6f3cf9952c369e7f6d83"
HASHED = re.compile(r"www/assets/[\w.-]+-[A-Za-z0-9_-]{8}\.(?:css|js|svg)\.gz")
MIPS = ("bin/hub_btstack", "bin/hub_daemon", "bin/hub_fetch", "bin/hub_rf",
        "bin/hub_sntp", "bin/hub_usbwifi", "bin/hub_util", "bin/libbearssl.so.0",
        "kernel6/static/hub_util", "tools/bin/busybox", "tools/bin/dropbearmulti_mips")
ARM = ("bin/busybox", "bin/dropbear", "bin/dropbearkey", "bin/remote_bidi_v1",
       "bin/remote_sync", "bin/remote_ui", "bin/scp")


def digest(data):
    return sha256(data).hexdigest()


def read_input(path, expected):
    require(path.stat().st_size <= 64 << 20, "Oversized input")
    raw = path.read_bytes()
    require(digest(raw) == expected, f"Incorrect SHA-256 for {path.name}")
    files = {}
    seen = set()
    with zipfile.ZipFile(io.BytesIO(raw)) as archive:
        entries = archive.infolist()
        require(len(entries) <= 1024 and sum(i.file_size for i in entries) <= 96 << 20, "Large ZIP")
        for entry in entries:
            name = entry.filename
            require(re.fullmatch(r"[a-zA-Z0-9._/-]+", name)
                    and not any(not part or part in (".", "..") for part in name.split("/"))
                    and name == entry.orig_filename
                    and name.lower() not in seen and entry.file_size <= 32 << 20
                    and stat.S_IFMT(entry.external_attr >> 16) in (0, stat.S_IFREG),
                    f"Invalid or duplicate ZIP member {name!r}")
            seen.add(name.lower())
            files[name] = archive.read(entry)
    return raw, files


def check_image(data, recovery):
    require(len(data) >= 64, "Truncated uImage")
    magic, hcrc, _, size, _, _, dcrc, os_id, arch, kind, codec, label = struct.unpack_from(
        ">7I4B32s", data)
    require((magic, os_id, arch, kind, codec) == (0x27051956, 5, 5, 2, 3), "Wrong uImage type")
    require(size > 0 and len(data) == size + 64, "uImage length mismatch")
    require(zlib.crc32(data[:4] + bytes(4) + data[8:64]) == hcrc
            and zlib.crc32(data[64:]) == dcrc, "uImage checksum mismatch")
    name = label.rstrip(b"\0")
    require(name.startswith(b"Linux-") and name.endswith(b"-recovery") == recovery,
            "Expected separate flash and recovery images")
    if not recovery:
        require(len(data) <= 1966080, "Kernel exceeds flash partition")
    return name.removesuffix(b"-recovery")


def web_and_themes(hub, remote):
    web = {}
    for name, data in hub.items():
        if not name.startswith("www/"):
            continue
        if name.endswith(".gz"):
            with gzip.GzipFile(fileobj=io.BytesIO(data)) as stream:
                data = stream.read((8 << 20) + 1)
            require(0 < len(data) <= 8 << 20, "Invalid web asset")
        key = name.removesuffix(".gz")
        require(key not in web, "Duplicate deployed web asset")
        web[key] = data
    urls = re.findall(r'(?:src|href)="\./([^"]+)"', web["www/index.html"].decode())
    require(any(n.endswith(".css") for n in urls) and any(n.endswith(".js") for n in urls)
            and all("www/" + n in web for n in urls), "Unresolved browser assets")
    require(web["www/assets/remote_render.wasm"].startswith(b"\0asm\x01\0\0\0")
            and web["www/assets/remote_render.js"] and web["www/assets/remote_preview.js"],
            "Missing remote renderer")
    names = [theme["id"] for theme in json.loads(web["www/assets/themes/index.json"])]
    themes = THEMES + palette_names(remote)
    require(sorted(names) == sorted(["classic", *themes]), "Wrong remote theme index")
    keys = set()
    for name in themes:
        with tarfile.open(fileobj=io.BytesIO(web[f"www/assets/themes/{name}.tar"]), mode="r:") as tar:
            for item in tar:
                if item.isdir():
                    continue
                key = f"bin/themes/{name}/{item.name}"
                require(item.isreg() and key in remote and key not in keys
                        and item.size == len(remote[key]) and tar.extractfile(item).read() == remote[key],
                        "Unmatched remote theme file " + key)
                keys.add(key)
    require(keys == {key for key in remote if key.startswith("bin/themes/")}, "Incomplete themes")
    return len(keys)


def theme_additions(kind, palettes):
    """Exact extra paths over the pinned legacy inventory, for local reviews only."""
    if not palettes:
        return set()
    if kind == "hub":
        return {f"www/assets/themes/{name}.tar" for name in palettes}
    paths = {f"bin/themes/{name}/theme.json" for name in palettes}
    icons = ROOT / "remote/themes/icons"
    for name in THEMES:
        paths.add(f"bin/themes/{name}/fonts/display.faa")
        for group in ("controls", "settings", "categories"):
            if group == "categories" and name != "light":
                continue
            paths.update(f"bin/themes/{name}/{group}/{svg.stem}.png" for svg in (icons / group).glob("*.svg"))
    return paths


def check_files(hub, remote, version, commit):
    palettes = palette_names(remote)
    for kind, files, required, order, machine in (
            ("hub", hub, MIPS, 2, 8), ("remote", remote, ARM, 1, 40)):
        pins = json.loads((DESKTOP / f"assets/{kind}-files.json").read_bytes())
        expected = {name for name in pins if not HASHED.fullmatch(name)}
        expected |= theme_additions(kind, palettes)
        if kind == "remote":
            expected |= {"bin/remote_bidi_v1", FONT}
        require({name for name in files if not HASHED.fullmatch(name)} == expected,
                f"Check removed or unrecognized {kind} entries")
        require(files["VERSION"] == f"{version}\n".encode() and files["bin/platform"] == b"v4\n",
                f"Wrong {kind} version or platform")
        for name in required:
            data = files[name]
            require(len(data) >= 52 and data[:7] == b"\x7fELF\x01" + bytes([order, 1])
                    and int.from_bytes(data[18:20], "little" if order == 1 else "big") == machine,
                    f"Invalid {kind} ELF {name}")
    require(digest(hub["tools/bin/busybox"]) == BUSYBOX, "Changed stock backup tool")
    require(f"v{version} ({commit[:7]})".encode() in hub["bin/hub_daemon"].split(b"\0"),
            "Hub daemon source revision mismatch")
    versions = {text for text in remote["bin/remote_ui"].split(b"\0")
                if re.fullmatch(rb"[4-9]\.[0-9]+\.[0-9]+(?:[-+].*)?", text)}
    require(versions == {version.encode()}, "Wrong or ambiguous touchscreen version")
    check_fonts(remote[FONT])
    prefix = "kernel6/harmony-hub-"
    flash, recovery = (hub[prefix + name + ".uImage"] for name in ("flash", "recovery"))
    require(check_image(flash, False) == check_image(recovery, True), "Kernel versions differ")
    fs = hub[prefix + "rootfs.sqfs"]
    require(96 < len(fs) <= 4194304 and fs[:4] == b"hsqs"
            and 96 < int.from_bytes(fs[40:48], "little") <= len(fs), "Invalid root filesystem")
    return dict(kernel_bytes=len(flash), recovery_bytes=len(recovery), rootfs_bytes=len(fs),
                matched_theme_files=web_and_themes(hub, remote))


def stage_desktop(temp, version, hub, remote):
    """Use a private copy of the real desktop verifier with only its inputs changed."""
    (temp / "scripts").mkdir()
    (temp / "assets").mkdir()
    shutil.copyfile(DESKTOP / "Cargo.toml", temp / "Cargo.toml")
    for kind in ("hub", "remote"):
        (temp / f"assets/{kind}-version.txt").write_bytes(f"{version}\n".encode())
    for kind, pair, module, field in (("hub", hub, "package_setup.py", "HUB_SHA"),
                                      ("remote", remote, "upgrade_runtime.py", "REMOTE_SHA")):
        raw, files = pair
        pins = {name: digest(data) for name, data in files.items()}
        (temp / f"assets/{kind}-files.json").write_bytes(
            (json.dumps(pins, sort_keys=True, indent=2) + "\n").encode())
        (temp / f"harmony-{kind}-v{version}.zip").write_bytes(raw)
        source = (DESKTOP / "scripts" / module).read_text("utf-8")
        source, count = re.subn(rf'(?m)^{field} = "[a-f0-9]{{64}}"$',
                                f'{field} = "{digest(raw)}"', source)
        require(count == 1, f"Review pin format in {module}")
        (temp / "scripts" / module).write_text(source, encoding="utf-8", newline="\n")
    subprocess.run([sys.executable, "-I", "-B", "-c", """
import sys, pathlib
root = pathlib.Path.cwd()
sys.path.insert(0, str(root / "scripts"))
import upgrade_runtime as runtime
for dest in (root / "first", root / "second"):
    runtime.prepare(root, dest)
a = (root / "first" / runtime.RUNTIME).read_bytes()
b = (root / "second" / runtime.RUNTIME).read_bytes()
if a != b:
    raise ValueError("Non-deterministic runtime assembly")
runtime.verify(a, root / "hub-readback", root / "remote-readback")
"""], cwd=temp, check=True)
    for kind, pair in (("hub", hub), ("remote", remote)):
        root = temp / f"{kind}-readback"
        readback = {p.relative_to(root).as_posix(): digest(p.read_bytes())
                    for p in root.rglob("*") if p.is_file()}
        require(readback == {k: digest(v) for k, v in pair[1].items() if not k.endswith(".py")},
                f"Incorrect installer readback for {kind}")


def prepare(args):
    version = (ROOT / "VERSION").read_text("ascii").strip()
    require(re.fullmatch(r"4\.\d+\.\d+", version), "Expected v4 source")
    require(re.fullmatch(r"[0-9a-f]{40}", args.commit), "Provide the full firmware revision")
    hub = read_input(args.hub, args.hub_sha256)
    remote = read_input(args.remote, args.remote_sha256)
    checks = check_files(hub[1], remote[1], version, args.commit)
    require(not args.output.exists(), "Use a new output directory for each review")
    with tempfile.TemporaryDirectory(prefix="hng-review-") as folder:
        temp = Path(folder)
        stage_desktop(temp, version, hub, remote)
        runtime = f"setup-runtime-v{version}.zip"
        result = temp / "first" / runtime
        report = dict(stage="offline review only", version=version, firmware_commit=args.commit,
                      runtime_sha256=digest(result.read_bytes()), hub_sha256=args.hub_sha256,
                      remote_sha256=args.remote_sha256, hub_files=sum(not s.endswith(".py") for s in hub[1]),
                      touchscreen_files=len(remote[1]), **checks)
        args.output.mkdir(parents=True)
        shutil.copytree(temp / "assets", args.output / "assets")
        shutil.copyfile(result, args.output / runtime)
        (args.output / (runtime + ".sha256")).write_bytes(
            f"{report['runtime_sha256']}  {runtime}\n".encode())
        text = json.dumps(report, indent=2)
        (args.output / "review.json").write_bytes((text + "\n").encode())
        print(text)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    for key in ("hub", "remote", "output"):
        cli.add_argument("--" + key, type=Path, required=True)
    for key in ("hub-sha256", "remote-sha256", "commit"):
        cli.add_argument("--" + key, required=True)
    prepare(cli.parse_args())
