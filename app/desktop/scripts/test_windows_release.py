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

    def test_photo_inputs_are_fixed_and_all_must_reach_the_executable(self):
        self.assertEqual(len(set(release.HANDSETS)), 8)
        with patch.object(release, "product_images", return_value={"a.png": b"aaa", "b.png": b"bbb"}):
            release.verify_photos(b"exe-aaabbb")
            with self.assertRaisesRegex(ValueError, "b.png"):
                release.verify_photos(b"exe-aaa")
        with patch.object(release.subprocess, "check_output", return_value=b"not png"):
            with self.assertRaisesRegex(ValueError, "Invalid product PNG"):
                release.product_images()

    def test_public_setup_rejects_development_features(self):
        for marker in (b"HNG_ROOT_CONFIRM", b"Convert and continue", b"Open the Hub for the install"):
            with self.assertRaisesRegex(ValueError, "developer features"):
                release.verify_public_setup(b"exe" + marker)

    def test_owner_requirements_are_at_the_top_and_require_filtered_runtime(self):
        intro = "\n".join(release.setup.owner_guide().splitlines()[:10])
        self.assertIn("owner key", intro)
        self.assertIn("untouched factory Hub cannot be converted", intro)
        self.assertIn("Unsigned preview", intro)
        with patch.object(release.setup.platform, "system", return_value="Windows"), \
                patch.object(release.setup.platform, "machine", return_value="AMD64"):
            with self.assertRaisesRegex(ValueError, "verified Windows runtime"):
                release.setup.package(None, b"", owner_setup=True)

    def test_no_test_certificate_backup_or_wrong_checksum_can_ship(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            root = f"Harmony-NG-Setup-{release.setup.VERSION}-windows-x64"
            path = folder / (root + ".zip")
            checksum = folder / (path.name + ".sha256")

            def pack(extra=None, guide=None):
                with zipfile.ZipFile(path, "w") as z:
                    z.writestr(f"{root}/Start Here.txt", guide if guide is not None else release.setup.owner_guide())
                    z.writestr(f"{root}/LICENSE", (release.setup.DESKTOP.parents[1] / "LICENSE").read_bytes())
                    for leaf in ("Harmony-NG Setup.exe", "hng-remote.exe"):
                        z.writestr(f"{root}/{leaf}", "Unsigned preview")
                    if extra:
                        z.writestr(root + "/" + extra, "private")
                checksum.write_bytes(f"{sha256(path.read_bytes()).hexdigest()}  {path.name}\n".encode())

            with (patch.object(runtime, "pins", return_value={}),
                  patch.object(release, "verify_photos"),
                  patch.object(release, "verify_exes") as signatures):
                pack(guide="Unsigned preview")
                with self.assertRaisesRegex(ValueError, "owner key"):
                    release.check(folder)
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
