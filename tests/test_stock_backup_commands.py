"""Execute only the built-in read commands against synthetic local POSIX files.

This is not an SSH server. No network, owner key, Hub or attached drive is used.
"""
import io
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import backup_stock_native as backup  # noqa: E402


@unittest.skipUnless(sys.platform == "linux", "needs Linux stat and /bin/sh")
class LocalCommandTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.folders = self.base / "fixture"
        (self.folders / "cache").mkdir(parents=True)
        (self.folders / "data" / "sub folder").mkdir(parents=True)
        self.members = {"cache/.hidden": b"42", "data/sub folder/a": b"\x00" * 511 + b"abc",
                        "data/empty": b"", "data/..valid": b"1", "data/test (1)": b"abc"}
        for name, content in self.members.items():
            (self.folders / name).write_bytes(content)
        self.tar = self.find = False
        self.identity = b"mips\n2.6.31\n02:00:00:00:00:01\n"

    def fixture(self, ssh, cmd, identity=b"", **kw):
        self.assertEqual(ssh, [])
        if cmd == backup.CHECK:
            return subprocess.CompletedProcess([], 0, self.identity, b"")
        self.assertEqual(identity, self.identity)
        if cmd == backup.CACHE:
            return subprocess.CompletedProcess([], 0, b"occupied\n", b"")
        if cmd == backup.LIST and not self.find:
            return subprocess.CompletedProcess([], 127, b"", b"")
        if cmd in [backup.tar_probe(tool) for tool in backup.NATIVE_TAR]:
            if not self.tar:
                return subprocess.CompletedProcess([], 127, b"", b"")
            return self.probe(cmd, **kw)
        self.assertTrue(cmd.startswith("cd / && "))
        # Only allow terminal read operations emitted for this fixed fixture.
        self.assertTrue(cmd == backup.LIST or cmd == "cd / && /bin/tar -cf - cache data"
                        or cmd.endswith(backup.CHILDREN) or " && stat -c " in cmd or " && cat " in cmd)
        return subprocess.run(["/bin/sh", "-c", cmd[len("cd / && "):]], cwd=self.folders,
                              env={"PATH": "/bin:/usr/bin", "LC_ALL": "C"},
                              stdin=subprocess.DEVNULL, stderr=subprocess.PIPE, **kw)

    def probe(self, cmd, **kw):
        self.assertTrue(cmd.startswith("cd / && "))
        return subprocess.run(["/bin/sh", "-c", cmd[len("cd / && "):]], cwd=self.folders,
                              stdin=subprocess.DEVNULL, stderr=subprocess.PIPE, **kw)

    def test_regular_probe_skips_links_and_preserves_tool_failure(self):
        (self.folders / "etc").mkdir()
        (self.folders / "etc/hosts").symlink_to("../data/test (1)")
        cmd = backup.tar_probe("/bin/tar")
        self.assertNotEqual(self.probe(cmd, stdout=subprocess.PIPE).returncode, 0)
        (self.folders / "etc/issue").write_bytes(b"fixture")
        result = self.probe(cmd, stdout=subprocess.PIPE)
        self.assertEqual((result.returncode, result.stderr), (0, b""))
        with tarfile.open(fileobj=io.BytesIO(result.stdout)) as a:
            self.assertEqual(a.getnames(), ["etc/issue"])
        failed = self.probe(backup.tar_probe("/bin/false"), stdout=subprocess.PIPE)
        self.assertNotEqual(failed.returncode, 0)

    def test_real_tar_find_and_shell_enumeration(self):
        (self.folders / "etc").mkdir()
        (self.folders / "etc/hosts").write_bytes(b"fixture")
        with patch.object(backup, "run", self.fixture):
            for self.tar, self.find in [(True, True), (False, True), (False, False)]:
                with self.subTest(tar=self.tar, find=self.find):
                    path, receipt = backup.capture([], self.base / "out")
                    self.assertEqual(backup.offline(path), receipt)
                    with tarfile.open(path, mode="r:") as a:
                        files = {m.name: a.extractfile(m).read() for m in a if m.isfile()}
                    self.assertEqual(files, self.members)

    def test_unreadable_link_is_never_followed(self):
        (self.folders / "cache/link").symlink_to("missing")
        with patch.object(backup, "run", self.fixture):
            for self.find in [True, False]:
                with self.assertRaises(backup.BackupError):
                    backup.capture([], self.base / "out")
        self.assertFalse(list(self.base.rglob("*.tar")))


if __name__ == "__main__":
    unittest.main()
