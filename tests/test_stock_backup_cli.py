"""Local-only regression tests for the stock backup entry points. No live SSH or USB."""
import contextlib
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / "tools"
sys.path.insert(0, str(TOOLS))
import backup_stock as stock  # noqa: E402

IDENTITY = b"mips\n2.6.31.8\n02:aa:bb:cc:dd:ee\n"
CONTENTS = (("cache/one", b"abc"), ("data/two", b"x" * 513))


def archive(entries=CONTENTS):
    out = io.BytesIO()
    with tarfile.open(mode="w", fileobj=out) as stream:
        for name, data in entries:
            entry = tarfile.TarInfo(name)
            if data is None:
                entry.type = tarfile.DIRTYPE
            elif isinstance(data, str):
                entry.type = tarfile.SYMTYPE
                entry.linkname = data
            else:
                entry.size = len(data)
            stream.addfile(entry, io.BytesIO(data) if isinstance(data, bytes) else None)
    return out.getvalue()


class FakeHub:
    def __init__(self):
        self.payload = archive()
        self.identity = IDENTITY
        self.replaced = self.tar_missing = False
        self.fail = self.tar_status = self.cleanup = 0
        self.copies = 0
        self.commands = []

    def __call__(self, argv, *, input, stdout, stderr, timeout):
        assert argv[0] == "ssh" and timeout and stderr == subprocess.DEVNULL
        command = argv[-1]
        self.commands.append(command)
        if command == stock.CHECK:
            assert not input
            return subprocess.CompletedProcess(argv, self.fail, self.identity)
        assert command.startswith(stock.SAME_HUB)
        assert self.identity.strip() not in command.encode()
        assert input == self.identity.strip() + b"\n"
        if command.endswith("-cf - /cache /data"):
            if self.replaced:
                return subprocess.CompletedProcess(argv, 1)
            self.copies += 1
            stdout.write(self.payload)
            return subprocess.CompletedProcess(argv, self.tar_status)
        if command.endswith(">/dev/null"):
            return subprocess.CompletedProcess(argv, int(self.tar_missing))
        if "mkdir /tmp/hng-backup-" in command:
            return subprocess.CompletedProcess(argv, 0)
        if "rmdir /tmp/hng-backup-" in command:
            if isinstance(self.cleanup, Exception):
                raise self.cleanup
            return subprocess.CompletedProcess(argv, self.cleanup)
        raise AssertionError("Unexpected remote operation")


class StockBackupTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.path = self.base / "test.tar"
        self.hub = FakeHub()
        self.folder = self.base / "private"
        self.ssh = ["ssh", "fixture"]
        self.key = self.base / "harmony_owner_example"
        self.known = self.base / "known hosts"
        self.key.write_text("fixture")
        self.known.write_text("fixture")

    def capture(self, allow=False):
        with patch.object(subprocess, "run", self.hub):
            return stock.capture(self.ssh, self.folder, allow)

    def assert_no_backup(self):
        self.assertFalse(list(self.folder.rglob("*.tar")))
        self.assertFalse(list(self.folder.rglob("*.part")))

    def test_offline_copied_script_and_configuration_entry_point(self):
        self.path.write_bytes(archive())
        standalone = self.base / "backup_stock.py"
        standalone.write_bytes((TOOLS / "backup_stock.py").read_bytes())
        for tool in (standalone, TOOLS / "backup_hub.py"):
            process = subprocess.run([sys.executable, "-B", str(tool), "--verify", str(self.path)],
                                     cwd=self.base, capture_output=True, text=True, timeout=15)
            self.assertEqual(process.returncode, 0, process.stderr)
            self.assertIn(hashlib.sha256(self.path.read_bytes()).hexdigest(), process.stdout)
            self.assertIn("/cache and /data", process.stdout)
        self.assertFalse((self.base / "cache").exists())
        self.assertFalse((self.base / "data").exists())

    def test_no_default_address_or_configuration_fallback(self):
        for args in (["--backup-only"], ["--backup-only", "--hub-ip", "external.example"],
                     ["--verify", str(self.path), "--hub-ip", "192.168.1.2"]):
            result = subprocess.run([sys.executable, "-B", str(TOOLS / "backup_hub.py"), *args],
                                    cwd=self.base, capture_output=True, text=True, timeout=15)
            self.assertEqual(result.returncode, 2)
            self.assertIn("--verify", result.stderr)

    def test_safely_rejects_malformed_archives_and_partial_trees(self):
        valid = archive()
        end = 5 * 512
        samples = [
            b"", archive([]), archive(CONTENTS[:1]), archive(CONTENTS[1:]),
            archive((("cache/", None), *CONTENTS[1:])),
            archive((("cache/link", "data/f"), *CONTENTS[1:])),
            archive((("cache/empty", b""), *CONTENTS[1:])),
            archive((("cachebad/x", b"XX"), *CONTENTS[1:])),
            archive((("data/../bad", b"X"), *CONTENTS)),
            archive((*CONTENTS, ("outside/file", b"z"))),
            archive((*CONTENTS, ("cache/file\\..\\file", b"z"))),
            valid[:2048], valid[:end], valid[:end + 512], valid[:-1],
            valid[:1024] + b"x" + valid[1025:], valid + b"!" * 512,
        ]
        for i, sample in enumerate(samples):
            with self.subTest(index=i):
                self.path.write_bytes(sample)
                with self.assertRaises(stock.BackupError):
                    stock.verify(self.path)

    def test_exact_end_markers_and_long_paths(self):
        self.path.write_bytes(archive()[:7 * 512])
        self.assertEqual(stock.verify(self.path).entries, 2)
        self.path.write_bytes(archive((("./cache/" + "a" * 120, b"1"), ("/data/2", b"2"))))
        self.assertEqual(stock.verify(self.path).entries, 2)

    def test_live_entry_requires_explicit_private_ip_key_and_host_trust(self):
        with contextlib.redirect_stderr(io.StringIO()), patch.object(subprocess, "run") as run:
            for target in ("127.0.0.1", "8.8.8.8", "-oBad", "192.168.1.2;noop"):
                with self.assertRaises(SystemExit):
                    stock.main(["--backup-only", "--hub-ip", target])
            with self.assertRaises(stock.BackupError):
                stock.ssh_command("192.168.1.25", self.key, self.base / "absent")
            with patch.object(Path, "home", return_value=self.base):
                folder = self.base / ".ssh"
                folder.mkdir()
                for name in ("harmony_owner_one", "harmony_owner_two"):
                    (folder / name).touch()
                with self.assertRaises(stock.BackupError):
                    stock.ssh_command("192.168.1.25", None, self.known)
            run.assert_not_called()
        argv = stock.ssh_command("192.168.1.25", self.key, self.known)
        for required in ("StrictHostKeyChecking=yes", "IdentitiesOnly=yes", "BatchMode=yes",
                         "UpdateHostKeys=no", "root@192.168.1.25"):
            self.assertIn(required, argv)

    def test_same_second_does_not_replace_any_archive(self):
        with patch.object(stock.datetime, "datetime", wraps=stock.datetime.datetime) as dt:
            dt.now.return_value = dt(2026, 12, 14)
            first, checked = self.capture()
            self.assertEqual(checked.entries, 2)
            self.assertEqual(checked.size, len(self.hub.payload))
            self.hub.payload = archive((*CONTENTS, ("data/another", b"more")))
            second, _ = self.capture()
            self.assertNotEqual(first, second)
            self.assertEqual(second.read_bytes(), self.hub.payload)
            self.assertTrue(second.name.endswith("_01.tar"))
            for path in (first, first.with_name(stock.LATEST), first.with_name(stock.GOLDEN)):
                self.assertEqual(path.read_bytes(), archive())
            self.assertFalse(list(self.folder.rglob("*.part")))

    def test_changed_hub_does_not_get_a_copy_or_retry(self):
        self.hub.replaced = True
        with self.assertRaises(stock.BackupError):
            self.capture()
        self.assertEqual(self.hub.copies, 0)
        self.assert_no_backup()

    def test_separate_hubs_are_isolated(self):
        first, _ = self.capture()
        self.hub.identity = IDENTITY.replace(b":aa:", b":ff:")
        second, _ = self.capture()
        self.assertNotEqual(first.parent, second.parent)
        self.assertNotIn("02aabbccddee", first.parent.name)

    def test_failed_ssh_status_and_bad_copies_are_never_published(self):
        self.hub.fail = 255
        with self.assertRaisesRegex(stock.BackupError, "SSH unavailable"):
            self.capture()
        self.hub.fail = 0
        for self.hub.tar_status in (1, 2, 255):
            with self.assertRaises(stock.BackupError):
                self.capture()
        self.hub.tar_status = 0
        self.hub.payload = archive(CONTENTS[1:])
        with self.assertRaises(stock.BackupError):
            self.capture()
        self.assert_no_backup()

    def test_rejects_installed_and_unknown_firmware(self):
        for identity in (b"", IDENTITY.replace(b"2.6.", b"6.18."), IDENTITY.replace(b"2.6.", b"2.5."),
                         IDENTITY + b"unexpected", IDENTITY.replace(b"mips", b"arm")):
            self.hub.identity = identity
            with self.assertRaises(stock.BackupError):
                self.capture()
        self.assertEqual(self.hub.copies, 0)
        self.assert_no_backup()

    def test_tool_never_sent_by_default_or_when_unpinned(self):
        self.hub.tar_missing = True
        with self.assertRaisesRegex(stock.BackupError, "allow-temp-tool"):
            self.capture()
        (self.base / "bin").mkdir()
        (self.base / "bin/busybox").write_bytes(b"fixture")
        (self.base / "ssh_hostkeys.py").touch()
        with patch.object(stock, "HERE", self.base), patch("ssh_hostkeys.stage_busybox") as transfer:
            with self.assertRaisesRegex(stock.BackupError, "does not match"):
                self.capture(True)
            transfer.assert_not_called()
        self.assert_no_backup()

    def test_temp_tool_cleanup_checked_even_if_copy_fails(self):
        self.hub.tar_missing = True
        (self.base / "bin").mkdir()
        (self.base / "bin/busybox").write_bytes(b"fixture")
        (self.base / "ssh_hostkeys.py").touch()
        with patch.object(stock, "HERE", self.base), \
                patch.object(stock, "BUSYBOX_SHA256", hashlib.sha256(b"fixture").hexdigest()), \
                patch("ssh_hostkeys.stage_busybox", return_value=subprocess.CompletedProcess([], 0)):
            self.hub.tar_status = 1
            with self.assertRaises(stock.BackupError):
                self.capture(True)
            self.assertIn("rmdir /tmp/hng-backup-", self.hub.commands[-1])
            self.hub.tar_status = 0
            self.hub.cleanup = 1
            with self.assertRaisesRegex(stock.BackupError, "removal"):
                self.capture(True)
            self.assert_no_backup()
            self.hub.cleanup = 0
            self.assertEqual(self.capture(True)[1].entries, 2)

    def test_cleanup_does_not_hide_an_earlier_error(self):
        self.hub.tar_missing = True
        (self.base / "bin").mkdir()
        (self.base / "bin/busybox").write_bytes(b"fixture")
        (self.base / "ssh_hostkeys.py").touch()
        with patch.object(stock, "HERE", self.base), \
                patch.object(stock, "BUSYBOX_SHA256", hashlib.sha256(b"fixture").hexdigest()), \
                patch("ssh_hostkeys.stage_busybox", return_value=subprocess.CompletedProcess([], 0)) as staged:
            for copy, content, cleanup, pattern in (
                (1, archive(), 127, "copy did not finish.*removal.*status 127"),
                (255, archive(), 255, "SSH disconnected.*removal.*SSH connection"),
                (0, archive(CONTENTS[:1]), 1, "both /cache and /data.*removal"),
                (0, archive()[:400], subprocess.TimeoutExpired("private", 30),
                 "Incomplete TAR.*removal.*timed out"),
                (0, archive(), OSError("private"), "removal.*local SSH client"),
            ):
                with self.subTest(copy=copy, cleanup=cleanup):
                    self.hub.tar_status, self.hub.payload, self.hub.cleanup = copy, content, cleanup
                    with self.assertRaisesRegex(stock.BackupError, pattern) as error:
                        self.capture(True)
                    self.assertNotIn("private", str(error.exception))
                    self.assert_no_backup()
            staged.return_value = subprocess.CompletedProcess([], 1)
            self.hub.cleanup = 1
            with self.assertRaisesRegex(stock.BackupError, "Could not send.*removal"):
                self.capture(True)
            self.assert_no_backup()

    def test_setup_and_cli_pin_same_tool_and_release_includes_entry(self):
        pins = json.loads((ROOT / "app/desktop/assets/hub-files.json").read_text())
        self.assertEqual(stock.BUSYBOX_SHA256, pins["tools/bin/busybox"])
        workflow = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf8")
        copy = next(line.split() for line in workflow.splitlines()
                    if "cp -f" in line and line.rstrip().endswith("staging_hub/tools/"))
        for filename in ("backup_hub.py", "backup_stock.py", "ssh_hostkeys.py"):
            self.assertIn("tools/" + filename, copy)


if __name__ == "__main__":
    unittest.main()
