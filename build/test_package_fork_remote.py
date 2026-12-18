"""Offline tests for the fork's legacy v4 USB packager. All inputs are synthetic."""
import importlib.util
import io
from pathlib import Path
from struct import pack
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import zipfile

spec = importlib.util.spec_from_file_location("packager", Path(__file__).with_name("package_fork_remote.py"))
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)


def font():
    points = pack("<8sIII", b"HNGFNT1\0", 6, 1, 0xfffd)
    return points + b"".join(pack("<BBHIBB3xHB", h, 2, 1, 1, 1, 1, 0, 127) for h in (10, 15, 19, 22, 25, 29))


class PackageTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.ota = self.root / "radio.gz"
        self.base = self.root / "base.zip"
        self.arm = self.root / "bin"
        self.arm.mkdir()
        self.image = b"\x7fELF\x01\x01" + bytes(12) + b"\x28\x00" + bytes(32)
        with zipfile.ZipFile(self.base, "w") as z:
            for tool in p.TOOLS:
                z.writestr("bin/" + tool, self.image)
        self.pin = patch.object(p, "BASE_SHA", p.sha256(self.base.read_bytes()).hexdigest())
        self.pin.start()
        self.addCleanup(self.pin.stop)
        for name in ("busybox_stock", "remote_bidi_v1", "remote_sync"):
            (self.arm / name).write_bytes(self.image)
        (self.arm / "busybox").write_bytes(self.image + b"wrong-kernel")
        (self.arm / "platform").write_bytes(b"v4\n")
        (self.arm / "remote_fonts_v1.bin").write_bytes(font())
        self.entries = {name: b"#!" for name in p.SCRIPTS}
        self.entries.update({f"themes/{name}/icon.png": b"icon" for name in p.THEMES})
        self.entries.update(remote_ui=self.image + b"4.0.3\0", remote_sync=self.image)
        (self.arm / "remote_ui").write_bytes(self.entries["remote_ui"])

    def assemble(self, extra=None):
        with tarfile.open(self.ota, "w:gz") as t:
            for name, data in list(self.entries.items()) + (extra or []):
                info = tarfile.TarInfo("./" + name)
                info.size = len(data)
                t.addfile(info, io.BytesIO(data))
        return p.assemble(self.arm, self.base, self.ota, "4.0.3")

    def test_usb_payload(self):
        bundle = self.assemble()
        self.assertEqual(bundle["bin/busybox"], self.image)
        self.assertEqual(bundle["bin/remote_bidi_v1"], self.image)
        self.assertEqual(bundle[p.FONT], font())
        a, b = self.root / "a.zip", self.root / "b.zip"
        p.write_bundle(bundle, a)
        p.write_bundle(dict(reversed(bundle.items())), b)
        self.assertEqual(a.read_bytes(), b.read_bytes())
        with zipfile.ZipFile(a) as z:
            self.assertEqual((z.getinfo(p.FONT).external_attr >> 16) & 0o777, 0o644)

    def test_shared_palettes_are_complete_and_have_no_extra_files(self):
        self.assertFalse(p.palette_names(self.assemble()))
        self.entries["themes/colourful/theme.json"] = b'{"name":"Colourful"}'
        manifest = b'{"assets":"colourful","palette":{"accent":"#66DEFF"}}'
        rows = [(f"themes/{name}/theme.json", manifest) for name in ("aurora", "dusk", "tide")]
        bundle = self.assemble(rows)
        self.assertEqual(p.palette_names(bundle), ("aurora", "dusk", "tide"))
        for path, data in rows:
            self.assertEqual(bundle["bin/" + path], data)
        with self.assertRaisesRegex(ValueError, "Missing palette"):
            self.assemble(rows[:-1])
        with self.assertRaisesRegex(ValueError, "Invalid shared palette"):
            self.assemble(rows[:-1] + [(rows[-1][0], b'{"assets":"../other","palette":{}}')])
        with self.assertRaisesRegex(ValueError, "Unexpected entry"):
            self.assemble(rows + [("themes/tide/extra.png", b"extra")])

    def test_no_kernel_fallback(self):
        (self.arm / "busybox_stock").unlink()
        with self.assertRaises(FileNotFoundError):
            self.assemble()

    def test_incomplete_or_mutated_text_support(self):
        (self.arm / "remote_bidi_v1").write_bytes(b"invalid")
        with self.assertRaisesRegex(ValueError, "non-ARM"):
            self.assemble()
        (self.arm / "remote_bidi_v1").unlink()
        with self.assertRaises(FileNotFoundError):
            self.assemble()

    def test_invalid_fonts(self):
        f = font()
        for bad in (f[:-1], f + b"x", b"\0" + f[1:], f[:16] + bytes(4) + f[20:],
                    f[:20] + bytes(1) + f[21:], f[:33] + b"\xff\xff" + f[35:]):
            with self.assertRaises(ValueError):
                p.check_fonts(bad)

    def test_reject_mixed_release(self):
        self.entries["remote_ui"] = self.image + b"4.0.4\0"
        with self.assertRaisesRegex(ValueError, "Stale RF"):
            self.assemble()
        (self.arm / "remote_ui").write_bytes(self.entries["remote_ui"])
        with self.assertRaisesRegex(ValueError, "version"):
            self.assemble()

    def test_radio_scope(self):
        for name in ("remote_fonts_v1.bin", "remote_bidi_v1", "remote_ui", "themes/light/../x",
                     "themes/dark//x", "/etc/passwd", "themes/other/x", "themes/dark/a\nb"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                self.assemble([(name, self.image)])

    def test_missing_script_or_theme(self):
        for name in ("init.sh", "themes/dark/icon.png"):
            data = self.entries.pop(name)
            with self.assertRaises(ValueError):
                self.assemble()
            self.entries[name] = data

    def test_wrong_inputs(self):
        (self.arm / "platform").write_bytes(b"v4-time64\n")
        with self.assertRaisesRegex(ValueError, "v4"):
            self.assemble()
        (self.arm / "platform").write_bytes(b"v4\n")
        self.base.write_bytes(b"unknown base")
        with self.assertRaisesRegex(ValueError, "Wrong base"):
            self.assemble()


if __name__ == "__main__":
    unittest.main()
