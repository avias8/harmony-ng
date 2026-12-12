"""Run offline. No tokens, publishing or hardware."""
from hashlib import sha256
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import upgrade_runtime as runtime
import windows_release as release


class ReleaseTests(unittest.TestCase):
    def test_tag_must_match_app(self):
        ref = f"refs/tags/setup-v{release.setup.VERSION}-rc.1"
        self.assertIn("firmware", release.plan(ref))
        self.assertIn("firmware", release.plan("refs/heads/integration/fork-setup-v4"))
        for invalid in ("refs/tags/v4.0.2", "refs/tags/setup-v900.0.0-rc.1",
                        ref[:-1] + "0", ref + "/bad", ref + "\n", ref.split("-rc")[0]):
            with self.subTest(ref=invalid), self.assertRaises(ValueError):
                release.plan(invalid)

    def test_checked_runtime_is_exact_and_verified_before_writing(self):
        def archive(hub=b"hub", remote=b"remote", extra=None):
            buf = io.BytesIO()
            with zipfile.ZipFile(buf, "w") as z:
                z.writestr("bin/hub_rf", hub)
                z.writestr("remote.zip", remote)
                if extra:
                    z.writestr(extra, b"bad")
            return buf.getvalue()

        with (tempfile.TemporaryDirectory() as tmp,
              patch.object(runtime, "pins", return_value={"bin/hub_rf": sha256(b"hub").hexdigest()}),
              patch.object(runtime.remote, "REMOTE_SHA", sha256(b"remote").hexdigest())):
            folder = Path(tmp) / "hub"
            for bad in [archive(hub=b""), archive(remote=b"old"), archive(extra="../x"),
                        archive(extra="tools/host.py"), archive(extra="backups/private")]:
                with self.assertRaises(ValueError):
                    runtime.verify(bad, folder)
                self.assertFalse(folder.exists())
            self.assertEqual(runtime.verify(archive(), folder), b"remote")
            self.assertEqual((folder / "bin/hub_rf").read_bytes(), b"hub")
            self.assertFalse((folder / "remote.zip").exists())

    def test_inventory_keeps_deployed_binaries_no_python_tools(self):
        pins = runtime.pins()
        self.assertIn("bin/hub_rf", pins)
        self.assertIn("bin/hub_daemon", pins)
        self.assertIn("tools/bin/busybox", pins)
        self.assertFalse(any(key.endswith(".py") for key in pins))

    def test_no_test_certificate_backup_or_wrong_checksum_can_ship(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            root = f"Harmony-NG-Setup-{release.setup.VERSION}-windows-x64"
            path = folder / (root + ".zip")
            checksum = folder / (path.name + ".sha256")

            def pack(extra=None):
                with zipfile.ZipFile(path, "w") as z:
                    for leaf in ("Harmony-NG Setup.exe", "hng-remote.exe", "LICENSE", "Start Here.txt"):
                        z.writestr(f"{root}/{leaf}", "Unsigned preview")
                    if extra:
                        z.writestr(root + "/" + extra, "private")
                checksum.write_bytes(f"{sha256(path.read_bytes()).hexdigest()}  {path.name}\n".encode())

            with patch.object(runtime, "pins", return_value={}), patch.object(release, "verify_exes") as signatures:
                pack()
                self.assertEqual(release.check(folder)["archive"], path.name)
                signatures.assert_called_once()
                signatures.side_effect = ValueError("signed")
                with self.assertRaisesRegex(ValueError, "signed"):
                    release.check(folder)
                pack("Hub files/backups/stock")
                with self.assertRaisesRegex(ValueError, "ZIP"):
                    release.check(folder)
                checksum.write_bytes(b"invalid")
                with self.assertRaisesRegex(ValueError, "Checksum"):
                    release.check(folder)


if __name__ == "__main__":
    unittest.main()
