"""Run directly with Python. No downloads or real devices."""
import hashlib
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
import unittest.mock
from unittest.mock import patch
import zipfile

import package_setup as setup
import sign_windows_test as local
import upgrade_runtime as runtime


class PackagingTests(unittest.TestCase):
    def test_remote_inventory_has_no_python_tools(self):
        pins = runtime.remote_pins()
        self.assertIn("VERSION", pins)
        self.assertIn("bin/remote_ui", pins)
        self.assertIn("bin/busybox", pins)
        self.assertFalse(any(key.endswith(".py") for key in pins))

    def test_digest_checked_before_extracting(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                setup.unpack_hub(b"tampered", Path(tmp))
            self.assertEqual(list(Path(tmp).iterdir()), [])

    def test_reject_unsafe_or_unexpected_entries(self):
        for path in ("../escape", "tools/../../escape", "backups/private", "app/mcp", "C:/other"):
            with self.subTest(path=path), tempfile.TemporaryDirectory() as tmp:
                data = io.BytesIO()
                with zipfile.ZipFile(data, "w") as z:
                    z.writestr(path, b"test")
                digest = hashlib.sha256(data.getvalue()).hexdigest()
                with patch.object(setup, "HUB_SHA", digest), self.assertRaisesRegex(ValueError, "entry"):
                    setup.unpack_hub(data.getvalue(), Path(tmp) / "Hub files")

    def test_windows_build_only_copies_setup(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "stage"
            folder.mkdir()
            for name in ("harmony-ng-setup.exe", "pair-example.txt", "atv_creds.txt", "hng-mcp.exe"):
                (Path(tmp) / name).write_bytes(b"test")
            with patch.object(setup, "RELEASE", Path(tmp)):
                setup.copy_app(folder, False)
            self.assertEqual(list(folder.iterdir()), [folder / setup.WIN_EXE])

    def test_mac_copy_app_includes_embedded_profile_only_when_present(self):
        with tempfile.TemporaryDirectory() as tmp:
            release = Path(tmp) / "release"
            app = release / (setup.APP + ".app")
            (app / "Contents/MacOS").mkdir(parents=True)
            (app / "Contents/Resources").mkdir(parents=True)
            (app / "Contents/_CodeSignature").mkdir(parents=True)
            (app / "Contents/MacOS/harmony-ng-setup").write_bytes(b"bin")
            (app / "Contents/Resources/AppIcon.icns").write_bytes(b"icns")
            (app / "Contents/_CodeSignature/CodeResources").write_bytes(b"sig")
            (app / "Contents/Info.plist").write_bytes(
                setup.plistlib.dumps({"CFBundleShortVersionString": setup.VERSION})
            )
            dest1 = Path(tmp) / "out1"
            dest1.mkdir()
            with patch.object(setup, "RELEASE", release):
                setup.copy_app(dest1, True)
            self.assertFalse((dest1 / setup.APP / "Contents/embedded.provisionprofile").exists())
            (app / "Contents/embedded.provisionprofile").write_bytes(b"profile")
            dest2 = Path(tmp) / "out2"
            dest2.mkdir()
            with patch.object(setup, "RELEASE", release):
                setup.copy_app(dest2, True)
            self.assertTrue((dest2 / (setup.APP + ".app/Contents/embedded.provisionprofile")).is_file())


class PairedReleaseTests(unittest.TestCase):
    """The Hub and the touchscreen have their own versions, digests and inventories."""

    def test_versions_come_from_their_own_inventory(self):
        hub, remote = runtime.pins(), runtime.remote_pins()
        for version, pins in ((setup.HUB_VERSION, hub), (setup.REMOTE_VERSION, remote)):
            self.assertEqual(hashlib.sha256(f"{version}\n".encode()).hexdigest(), pins["VERSION"])
        self.assertIn(setup.HUB_VERSION, runtime.RUNTIME)
        self.assertIn(f"harmony-remote-v{setup.REMOTE_VERSION}.zip", runtime.REMOTE_URL)

    def test_full_mac_download_names_both_versions_and_stays_unnotarized(self):
        guide = setup.full_guide()
        self.assertIn(f"Hub software          {setup.HUB_VERSION}", guide)
        self.assertIn(f"Touchscreen software  {setup.REMOTE_VERSION}", guide)
        self.assertIn("not notarized", guide)
        self.assertIn("Don't factory reset", guide)

    def test_notarized_mac_guide_drops_the_gatekeeper_workaround(self):
        guide = setup.full_guide(notarized=True)
        self.assertIn("signed and notarized", guide)
        for text in ("not notarized", "Control-click", "Open Anyway"):
            self.assertNotIn(text, guide)

    def test_full_windows_download_is_unsigned_and_needs_the_checked_runtime(self):
        guide = setup.full_guide(mac=False)
        self.assertIn(f"Hub software          {setup.HUB_VERSION}", guide)
        self.assertIn(f"Touchscreen software  {setup.REMOTE_VERSION}", guide)
        self.assertIn("Unsigned", guide)
        self.assertIn("USB Serial Device", guide)
        for word in ("macOS", "Mac ", ".app", "notarized"):
            self.assertNotIn(word, guide)
        with patch.object(setup.platform, "system", return_value="Windows"), \
                patch.object(setup.platform, "machine", return_value="AMD64"):
            for options in ({}, {"upgrade_input": runtime.verify, "owner_setup": True},
                            {"upgrade_input": runtime.verify, "signing": local}):
                with self.assertRaisesRegex(ValueError, "verified runtime input"):
                    setup.package(None, b"", full=True, **options)

    def update(self, folder, *, version=setup.HUB_VERSION, names=("VERSION", "bin/hub_util"), sign=True):
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        key = Ed25519PrivateKey.generate()
        data = io.BytesIO()
        with tarfile.open(fileobj=data, mode="w:gz") as archive:
            for name in names:
                entry = tarfile.TarInfo(name)
                entry.size = 4
                archive.addfile(entry, io.BytesIO(b"test"))
        manifest = json.dumps({"version": version, "platform": "v4", "files": {
            runtime.UPDATE: {"sha256": hashlib.sha256(data.getvalue()).hexdigest()}}}).encode()
        (folder / runtime.UPDATE).write_bytes(data.getvalue())
        (folder / "manifest.json").write_bytes(manifest)
        (folder / "manifest.json.sig").write_text(key.sign(manifest).hex())
        return [key.public_key().public_bytes_raw()] if sign else runtime.release_keys()

    def test_only_the_signed_update_for_this_version_is_used(self):
        try:
            import cryptography  # noqa: F401
        except ImportError:
            self.skipTest("cryptography is needed to prepare a release, not to build one")
        self.assertEqual([len(key) for key in runtime.release_keys()], [32])
        cases = (({}, None), ({"sign": False}, "not signed"), ({"version": "4.0.4"}, "Expected the Hub"),
                 ({"names": ("../escape",)}, "Unexpected update entry"))
        for options, error in cases:
            with self.subTest(options), tempfile.TemporaryDirectory() as tmp:
                folder = Path(tmp)
                with patch.object(runtime, "release_keys", return_value=self.update(folder, **options)):
                    if error:
                        with self.assertRaisesRegex(ValueError, error):
                            runtime.signed_update(folder)
                        continue
                    self.assertEqual(runtime.signed_update(folder)["bin/hub_sntp"], b"test")
                    (folder / runtime.UPDATE).write_bytes(b"replaced")
                    with self.assertRaisesRegex(ValueError, "signed manifest"):
                        runtime.signed_update(folder)


class WindowsTestSigningTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "bundle"
        self.root.mkdir()
        self.signer = local.TestSigner("signtool", "a" * 40)

    def test_sign_and_detect_replacement(self):
        commands = []

        def run(args, **kwargs):
            if args[0] == "signtool":
                path = args[-1]
                commands.append(path.name)
                path.write_bytes(path.read_bytes() + b" signed")
            else:
                commands.append("cargo")
                env = kwargs["env"]
                self.assertEqual(env["HNG_EXISTING_REMOTES_ONLY"], "1")
                self.assertEqual(args[args.index("--features") + 1], "upgrade-only")
                self.assertNotIn("HNG_REMOTE_SHA256", env)
                release = Path(env["CARGO_TARGET_DIR"]) / "release"
                release.mkdir(parents=True)
                (release / "harmony-ng-setup.exe").write_bytes(b"app")

        with patch.object(local, "check_certificate") as cert, patch.object(local.subprocess, "run", run):
            self.signer.build(self.root)
            self.assertEqual(commands, ["cargo", setup.WIN_EXE.name])
            self.signer.verify_bundle(self.root)
            self.assertEqual(cert.call_count, 2)
            path = self.root / setup.WIN_EXE
            original = path.read_bytes()
            path.write_bytes(b"other")
            with self.assertRaisesRegex(ValueError, "changed"):
                self.signer.verify_bundle(self.root)
            path.write_bytes(original)

    def test_signed_package_is_checked_as_upgrade_only_and_labelled(self):
        signer = unittest.mock.Mock()
        signer.build.side_effect = lambda root: (root / setup.WIN_EXE).write_bytes(b"app")
        seen = {}

        def smoke(archive, work, name, mac, signing, upgrade_only, owner_setup, full):
            seen.update(name=name, signing=signing, upgrade_only=upgrade_only, owner=owner_setup,
                        guide=(work / name / "Start Here.txt").read_text("utf8"))

        with tempfile.TemporaryDirectory() as tmp, \
                patch.object(setup.platform, "system", return_value="Windows"), \
                patch.object(setup.platform, "machine", return_value="AMD64"), \
                patch.object(setup, "unpack_hub", lambda data, folder: folder.mkdir(parents=True)), \
                patch.object(setup, "smoke_test", smoke), patch("builtins.print"):
            setup.package(Path(tmp), b"hub", signing=signer)
            self.assertTrue(any(p.name.endswith("-local-test.zip") for p in Path(tmp).iterdir()))
        self.assertIs(seen["signing"], signer)
        self.assertTrue(seen["upgrade_only"])
        self.assertFalse(seen["owner"])
        self.assertTrue(seen["guide"].startswith("LOCAL TEST ONLY."))
        self.assertIn("| Local test build", seen["guide"])
        self.assertIn("Only for existing Harmony-NG devices", seen["guide"])
        self.assertNotIn("Unsigned preview", seen["guide"])


if __name__ == "__main__":
    unittest.main()
