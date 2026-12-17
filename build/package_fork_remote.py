"""Package the v4 stock-kernel touchscreen build. USB includes two assets intentionally absent from RF."""
from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import sys
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BASE_SHA = "7732c155efce19fc14114eba1985fb3ff0548bf010084a1b8f5420beb43e5f73"
TOOLS = ("dropbear", "dropbearkey", "scp")
SCRIPTS = ("rcS.local", "init.sh", "remote_watchdog.sh", "safe_reboot.sh", "factory_reset.sh")
THEMES = ("colourful", "dark", "light")
PALETTES = ("aurora", "dusk", "tide")
PALETTE_FILES = {f"themes/{name}/theme.json" for name in PALETTES}
THEME_DIRS = tuple(f"themes/{name}/" for name in THEMES)
RADIO = ("remote_ui", "remote_sync")
FONT = "bin/remote_fonts_v1.bin"


def require(valid, why):
    if not valid:
        raise ValueError(why)


def palette_names(files):
    """Previous releases have only the three full themes. A palette set is atomic."""
    if not any("bin/" + path in files for path in PALETTE_FILES):
        return ()
    for name in PALETTES:
        path = f"bin/themes/{name}/theme.json"
        require(path in files, "Missing palette " + name)
        manifest = json.loads(files[path])
        require(isinstance(manifest, dict) and manifest.get("assets") == "colourful"
                and isinstance(manifest.get("palette"), dict), "Invalid shared palette " + name)
    require("bin/themes/colourful/theme.json" in files, "Missing Colourful manifest")
    return PALETTES


def check_fonts(data):
    """Mirror payload/source/remote/remote_font_loader.inc, including glyph bounds."""
    pos = 0

    def take(fmt):
        nonlocal pos
        size = struct.calcsize(fmt)
        require(pos + size <= len(data), "Truncated font")
        pos += size
        return struct.unpack_from(fmt, data, pos - size)

    magic, sizes, count = take("<8sII")
    require(magic == b"HNGFNT1\0" and sizes == 6 and 0 < count <= 512, "Invalid font header")
    codes = take(f"<{count}I")
    require(codes[-1] == 0xfffd and all(n <= 0x10ffff and not 0xd800 <= n <= 0xdfff for n in codes),
            "Invalid codepoints")
    for height in (10, 15, 19, 22, 25, 29):
        h, baseline, glyphs, length = take("<BBHI")
        require(h == height and baseline <= h and glyphs == count and 0 < length <= 65535,
                "Invalid font metrics")
        for _ in codes:
            w, h, offset = take("<BB3xH")
            require(offset + w * h <= length, "Invalid glyph bounds")
        pos += length
    require(pos == len(data), "Unexpected font length")


def assemble(arm, base, ota, version):
    require(re.fullmatch(r"4\.[0-9]+\.[0-9]+", version), "Expected v4 release")
    require((arm / "platform").read_text().strip() == "v4", "Expected v4 remote build")
    require(sha256(base.read_bytes()).hexdigest() == BASE_SHA, "Wrong base remote ZIP")
    files = {"VERSION": (version + "\n").encode(), "bin/platform": b"v4\n"}
    with zipfile.ZipFile(base) as z:
        for name in TOOLS:
            files["bin/" + name] = z.read("bin/" + name)
    # build_busybox.sh names the legacy ARM kernel variant busybox_stock.
    files["bin/busybox"] = (arm / "busybox_stock").read_bytes()
    binaries = [*TOOLS, *RADIO, "busybox"]
    if version != "4.0.2":
        files[FONT] = (arm / "remote_fonts_v1.bin").read_bytes()
        check_fonts(files[FONT])
        files["bin/remote_bidi_v1"] = (arm / "remote_bidi_v1").read_bytes()
        binaries.append("remote_bidi_v1")
    with tarfile.open(ota, "r:gz") as t:
        for entry in t:
            if entry.isdir():
                continue
            name = entry.name.removeprefix("./")
            require(entry.isfile() and 0 < entry.size <= 2_000_000 and len(name) <= 98
                    and re.fullmatch(r"[-a-zA-Z0-9_./]+", name)
                    and not {"", ".", ".."}.intersection(name.split("/")), "Unsafe entry")
            if name in RADIO or name in PALETTE_FILES or name.startswith(THEME_DIRS):
                name = "bin/" + name
            else:
                require(name in SCRIPTS, "Unexpected entry " + name)
            require(name not in files, "Duplicate file")
            files[name] = t.extractfile(entry).read()
    require(all(n in files for n in SCRIPTS), "Incomplete startup scripts")
    for theme in THEMES:
        require(any(n.startswith(f"bin/themes/{theme}/") for n in files), "Missing theme " + theme)
    palette_names(files)
    for name in binaries:
        data = files.get("bin/" + name, b"")
        require(52 <= len(data) <= 2_000_000 and data[:6] == b"\x7fELF\x01\x01"
                and data[18:20] == b"\x28\x00", "Missing or non-ARM " + name)
    for name in RADIO:
        require(files["bin/" + name] == (arm / name).read_bytes(), "Stale RF input " + name)
    versions = {s for s in files["bin/remote_ui"].split(b"\0")
                if re.fullmatch(rb"[4-9]\.[0-9]+\.[0-9]+(?:[-+].*)?", s)}
    require(versions == {version.encode()}, "Wrong or ambiguous remote_ui version")
    return files


def write_bundle(files, path):
    # Normalize permissions and timestamps so repackaging the same bytes
    # on a different day won't produce a new release pin.
    with zipfile.ZipFile(path, "w") as z:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(name)
            info.create_system = 3
            mode = 0o644 if name in ("VERSION", "bin/platform", FONT) or name.startswith("bin/themes/") else 0o755
            info.external_attr = (0o100000 | mode) << 16
            z.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED)
    digest = sha256(path.read_bytes()).hexdigest()
    path.with_suffix(".zip.sha256").write_bytes(f"{digest}  {path.name}\n".encode())
    print(digest, len(files), "USB files")


if __name__ == "__main__":
    try:
        version = (ROOT / "VERSION").read_text().strip()
        base, out = map(Path, sys.argv[1:])
        files = assemble(ROOT / "remote/bin", base, out / "ota4/bin/arm/remote_ui.ota.gz", version)
        write_bundle(files, out / f"harmony-remote-v{version}.zip")
    except (ValueError, OSError, tarfile.TarError, zipfile.BadZipFile, KeyError) as error:
        sys.exit(str(error))
