"""Check a signed suite APK against the same release pins used by desktop Setup.

Run with Python 3.11+ after suite.ps1 verifies the signature and ZIP alignment.
This independent readback never opens a network connection or writes to a Hub.
"""
import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import struct
import sys
import zipfile

APP = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(APP.parent / "desktop/scripts"))
import upgrade_runtime as runtime  # noqa: E402


def check(valid, reason):
    if not valid:
        raise ValueError(reason)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def native(data, abi):
    check(data[:6] == b"\x7fELF\x02\x01", "Expected a 64-bit little-endian ELF")
    check(struct.unpack_from("<H", data, 18)[0] == {"arm64-v8a": 183, "x86_64": 62}[abi], "Wrong ABI")
    offset = struct.unpack_from("<Q", data, 32)[0]
    entry, count = struct.unpack_from("<HH", data, 54)
    segments = 0
    for n in range(count):
        kind, flags, start, va, _, size, _, alignment = struct.unpack_from("<II6Q", data, offset + n * entry)
        if kind == 1:
            check(alignment >= 16384 and start % 16384 == va % 16384, "Misaligned LOAD segment")
            check(start + size <= len(data) and flags & 3 != 3, "Invalid or writable executable LOAD segment")
            segments += 1
    check(segments >= 2, "Missing program headers")
    check(b"ANativeActivity_onCreate\0" in data, "Missing NativeActivity entrypoint")
    check(not re.search(rb"(?i)[a-z]:[\\/]Users[\\/][^\\/\0]{1,100}[\\/]", data), "Local user path in native code")
    check(b"Harmony Workspace" not in data, "Local build path in native code")
    return segments


def verify(path):
    blob = path.read_bytes()
    expected = path.with_suffix(".apk.sha256").read_text().split()
    check(expected == [sha(blob), path.name], "APK digest or filename mismatch")
    with zipfile.ZipFile(io.BytesIO(blob)) as z:
        names = z.namelist()
        check(len(names) == len(set(names)) and z.testzip() is None, "Invalid APK members")
        libs = [name for name in names if name.startswith("lib/")]
        check(len(libs) == 1 and re.fullmatch(r"lib/(arm64-v8a|x86_64)/libhng_quest\.so", libs[0]), "Unexpected libraries")
        abi = libs[0].split("/")[1]
        allowed = {"AndroidManifest.xml", "classes.dex", "resources.arsc", "assets/hub.zip",
                   "assets/hub-pins.json", "res/drawable-nodpi-v4/launcher.png", libs[0]}
        check({n for n in names if not n.startswith("META-INF/")} == allowed, "Unexpected application contents")
        check(not any("probe" in n.lower() for n in names) and b"Lproof/Probe;" not in z.read("classes.dex"),
              "Instrumented APK")
        check(json.loads(z.read("assets/hub-pins.json")) == runtime.pins(), "Incorrect Hub inventory")
        archive = z.read("assets/hub.zip")
        runtime.verify(archive)
        with zipfile.ZipFile(io.BytesIO(archive)) as payload:
            runtime.unpack_remote(payload.read("remote.zip"), None)
            check(payload.read("VERSION").decode().strip() == runtime.setup.HUB_VERSION, "Wrong firmware version")
        library = z.read(libs[0])
        segments = native(library, abi)
    return dict(file=path.name, size=len(blob), sha256=sha(blob), abi=abi, native_sha256=sha(library),
                aligned_segments=segments, version=runtime.setup.VERSION, firmware=runtime.setup.HUB_VERSION,
                runtime_sha256=sha(archive), hub_files=len(runtime.pins()), touchscreen_files=len(runtime.remote_pins()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk", nargs="+", type=Path)
    for apk in parser.parse_args().apk:
        print(json.dumps(verify(apk), indent=2))
