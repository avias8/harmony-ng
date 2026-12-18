"""Negative cases for offline v4 review. No network, devices or genuine firmware required."""
import gzip
from hashlib import sha256
import io
import json
from pathlib import Path
import struct
import sys
import tarfile
import tempfile
import unittest
import zipfile
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import review_fork_runtime as review  # noqa: E402


def image(data=b"test", name=b"Linux-6.test", arch=5):
    header = struct.pack(">7I4B32s", 0x27051956, 0, 0, len(data), 0, 0, zlib.crc32(data), 5, arch, 2, 3, name)
    return header[:4] + struct.pack(">I", zlib.crc32(header)) + header[8:] + data


def web(palettes=()):
    hub = {"www/index.html.gz": gzip.compress(b'<link href="./a.css"><script src="./a.js"></script>'),
           "www/a.css.gz": gzip.compress(b"body{}"), "www/a.js.gz": gzip.compress(b"foo()"),
           "www/assets/remote_render.wasm.gz": gzip.compress(b"\0asm\x01\0\0\0"),
           "www/assets/remote_render.js.gz": gzip.compress(b"start"),
           "www/assets/remote_preview.js.gz": gzip.compress(b"preview"),
           "www/assets/themes/index.json.gz": gzip.compress(json.dumps(
               [{"id": name} for name in ("classic", *review.THEMES, *palettes)]).encode())}
    remote = {}
    for name in review.THEMES + palettes:
        manifest = {"name": name}
        if name in palettes:
            manifest.update(assets="colourful", palette={"bg": "#000000"})
        data = json.dumps(manifest).encode()
        stream = io.BytesIO()
        with tarfile.open(fileobj=stream, mode="w") as archive:
            entry = tarfile.TarInfo("theme.json")
            entry.size = len(data)
            archive.addfile(entry, io.BytesIO(data))
        hub["www/assets/themes/" + name + ".tar"] = stream.getvalue()
        remote["bin/themes/" + name + "/theme.json"] = data
    return hub, remote


class ReviewTest(unittest.TestCase):
    def test_kernel_bounds_and_both_checksums(self):
        a = image()
        self.assertEqual(review.check_image(a, False), b"Linux-6.test")
        for bad in (a[:50], a[:-1], a + b"X", a[:-1] + b"!", a[:4] + bytes(4) + a[8:],
                    image(bytes(1966080)), image(arch=2), image(name=b"not Linux")):
            with self.assertRaises(ValueError):
                review.check_image(bad, False)

    def test_recovery_cannot_be_flash(self):
        rescue = image(bytes(2000000), b"Linux-6.test-recovery")
        self.assertEqual(review.check_image(rescue, True), b"Linux-6.test")
        with self.assertRaises(ValueError):
            review.check_image(image(name=b"Linux-6.test-recovery"), False)
        with self.assertRaises(ValueError):
            review.check_image(image(), True)

    def test_exact_input_before_reading_zip(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "test.zip"
            path.write_bytes(b"not a ZIP")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                review.read_input(path, "0" * 64)

    def test_paths_collisions_and_links(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "test.zip"
            for name in ("/absolute", "parent/../x", "C:/usb", "a//b", "a\\b", "version", "link"):
                with zipfile.ZipFile(path, "w") as archive:
                    archive.writestr("VERSION", b"4.0.3")
                    entry = zipfile.ZipInfo(name)
                    if name == "link":
                        entry.external_attr = 0o120777 << 16
                    archive.writestr(entry, b"VERSION")
                # ZipInfo normalizes backslashes on Windows. Force the raw
                # filename as received from a ZIP produced on another system.
                if name == "a\\b":
                    path.write_bytes(path.read_bytes().replace(b"a/b", b"a\\b"))
                with self.subTest(name=name), self.assertRaises(ValueError):
                    review.read_input(path, sha256(path.read_bytes()).hexdigest())

    def test_every_theme_member_must_match(self):
        hub, remote = web()
        self.assertEqual(review.web_and_themes(hub, remote), len(review.THEMES))
        for bad in ({"bin/themes/light/theme.json": b"different"}, {"bin/themes/light/other": b"extra"}):
            with self.assertRaises(ValueError):
                review.web_and_themes(hub, {**remote, **bad})

    def test_local_review_includes_palettes_and_tuned_assets(self):
        palettes = ("aurora", "dusk", "tide")
        hub, remote = web(palettes)
        self.assertEqual(review.web_and_themes(hub, remote), len(review.THEMES) + len(palettes))
        self.assertEqual(review.theme_additions("hub", palettes),
                         {f"www/assets/themes/{name}.tar" for name in palettes})
        extra = review.theme_additions("remote", palettes)
        for name in review.THEMES:
            self.assertIn(f"bin/themes/{name}/fonts/display.faa", extra)
            self.assertIn(f"bin/themes/{name}/controls/play.png", extra)
            self.assertIn(f"bin/themes/{name}/settings/language.png", extra)
        self.assertIn("bin/themes/light/categories/controls.png", extra)
        self.assertNotIn("bin/themes/colourful/categories/controls.png", extra)
        self.assertFalse(review.theme_additions("remote", ()))
        for name in palettes:
            self.assertIn(f"bin/themes/{name}/theme.json", extra)
            with self.assertRaisesRegex(ValueError, "Missing palette"):
                review.web_and_themes(hub, {k: v for k, v in remote.items() if f"/{name}/" not in k})
        with self.assertRaisesRegex(ValueError, "Wrong remote theme index"):
            review.web_and_themes(web()[0], remote)

    def test_reject_missing_preload_and_invalid_renderer(self):
        hub, remote = web()
        for bad in ({"www/index.html.gz": gzip.compress(b'<link href="./a.css"><script src="./missing.js">')},
                    {"www/assets/remote_render.wasm.gz": gzip.compress(b"old renderer")},
                    {"www/assets/themes/index.json.gz": gzip.compress(b"[]")}):
            with self.assertRaises(ValueError):
                review.web_and_themes({**hub, **bad}, remote)


if __name__ == "__main__":
    unittest.main()
