"""Run directly with Python. No downloads or real devices."""
import hashlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import package_setup as setup


class PackagingTests(unittest.TestCase):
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


if __name__ == "__main__":
    unittest.main()
