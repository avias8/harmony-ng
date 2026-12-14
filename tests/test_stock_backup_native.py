"""Exercise the standalone backup tool with synthetic TAR files and mocked SSH only."""
import contextlib
import datetime
import hashlib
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
import backup_stock_native as stock  # noqa: E402

IDENTITY = b"mips\n2.6.31.8\n02:11:22:33:44:55\n"
FILES = (("cache/app", b"demo"), ("data/item", b"x" * 513))


def archive(files=FILES):
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w") as stream:
        for name, data in files:
            entry = tarfile.TarInfo(name)
            entry.size = len(data)
            stream.addfile(entry, io.BytesIO(data))
    return out.getvalue()


class FakeSSH:
    """Allow only the exact read operations. No system SSH client is launched."""

    def __init__(self, key, known):
        self.key, self.known = key, known
        self.identity = IDENTITY
        self.check = self.probe = self.copy = 0
        self.payload = archive()
        self.available = "tar"
        self.probes = []
        self.copies = 0

    def __call__(self, argv, *, input, stdout, stderr, timeout):
        assert argv[0:4] == ["ssh", "-F", "none", "-T"]
        assert argv[-4:-1] == ["-i", str(self.key), "root@192.168.1.25"]
        assert f'UserKnownHostsFile="{self.known.as_posix()}"' in argv
        for flag in ("StrictHostKeyChecking=yes", "UpdateHostKeys=no", "PreferredAuthentications=publickey",
                     "BatchMode=yes", "GlobalKnownHostsFile=none", "IdentitiesOnly=yes"):
            assert flag in argv
        assert stderr == subprocess.DEVNULL and timeout
        cmd = argv[-1]
        if cmd == stock.CHECK:
            assert not input and stdout == subprocess.PIPE
            status, content = self.check, self.identity
        else:
            assert input == self.identity.strip() + b"\n" and cmd.startswith(stock.SAME_HUB)
            assert self.identity.strip() not in cmd.encode()
            cmd = cmd[len(stock.SAME_HUB):]
            if cmd.endswith(" cache data"):
                assert self.available in stock.NATIVE_TAR
                assert cmd == f"cd / && {self.available} -cf - cache data"
                self.copies += 1
                stdout.write(self.payload)
                status, content = self.copy, None
            else:
                assert stdout == subprocess.DEVNULL
                program = stock.NATIVE_TAR[len(self.probes) % len(stock.NATIVE_TAR)]
                assert cmd == ("cd / || exit 74; sample=etc/hosts; test -f etc/hosts && test -r etc/hosts "
                               f'|| sample=bin/sh; {program} -cf - "$sample" >/dev/null || exit 1')
                self.probes.append(program)
                status, content = self.probe or int(program != self.available), None
        if isinstance(status, Exception):
            raise status
        return subprocess.CompletedProcess(argv, status, content, b"private fixture detail")


class NativeBackupTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.folder = self.base / "backups"
        self.key = self.base / "fixture key"
        self.known = self.base / "trusted hosts"
        self.key.write_text("test")
        self.known.write_text("test")
        self.mock = FakeSSH(self.key, self.known)
        self.options = ["--key", str(self.key), "--known-hosts", str(self.known), "--hub-ip",
                        "192.168.1.25", "--backup-dir", str(self.folder)]
        guard = patch.object(subprocess, "run", side_effect=self.mock)
        self.calls = guard.start()
        self.addCleanup(guard.stop)

    def cli(self, *extra, verify=None, expect=1):
        args = self.options + list(extra) if verify is None else ["--verify", str(verify)]
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            self.assertEqual(stock.main(args), expect)
        message = out.getvalue() + err.getvalue()
        for value in ("private fixture detail", "02:11:22:33:44:55", "fixture key", "trusted hosts"):
            self.assertNotIn(value, message)
        if expect:
            self.assertNotIn("Saved ", message)
            self.assertNotIn("SHA-256", message)
            self.assertNotIn("Checked /cache", message)
        return message

    def no_archive(self):
        self.assertFalse(list(self.folder.rglob("*.tar")))
        self.assertFalse(list(self.folder.rglob("*.part")))

    def test_read_only_preflight_writes_nothing(self):
        self.assertIn("No backup was made", self.cli("--check-native", expect=0))
        self.assertEqual(self.mock.probes, ["tar"])
        self.assertEqual(self.mock.copies, 0)
        self.assertFalse(self.folder.exists())

    def test_missing_native_archive_tool_never_stages_or_copies(self):
        self.mock.available = None
        for args in [("--check-native",), ()]:
            self.mock.probes.clear()
            self.assertIn("No working built-in", self.cli(*args))
            self.assertEqual(self.mock.probes, list(stock.NATIVE_TAR))
            self.assertFalse(self.folder.exists())
        self.assertEqual(self.mock.copies, 0)

    def test_all_supported_existing_tools_and_offline_digest(self):
        for i, program in enumerate(stock.NATIVE_TAR):
            self.mock.probes.clear()
            self.mock.available = program
            result = self.cli(expect=0)
            self.assertEqual(self.mock.probes, list(stock.NATIVE_TAR[:i+1]))
            self.assertIn("Checked /cache and /data", result)
        files = list(self.folder.rglob("*.tar"))
        self.assertEqual(len(files), len(stock.NATIVE_TAR))
        self.assertFalse(list(self.folder.rglob("*.part")))
        digest = hashlib.sha256(self.mock.payload).hexdigest()
        self.calls.reset_mock()
        for file in files:
            self.assertEqual(file.read_bytes(), self.mock.payload)
            self.assertIn(digest, self.cli(verify=file, expect=0))
        self.calls.assert_not_called()

    def test_ssh_error_is_distinct_at_each_stage(self):
        for phase, message in (("check", "SSH unavailable"), ("probe", "SSH disconnected during the archive"),
                               ("copy", "SSH disconnected during the copy")):
            setattr(self.mock, phase, 255)
            self.mock.probes.clear()
            self.assertIn(message, self.cli())
            self.assertLessEqual(len(self.mock.probes), 1)
            self.no_archive()
            setattr(self.mock, phase, 0)

    def test_late_identity_change_cannot_publish_even_complete_bytes(self):
        self.mock.probe = 73
        self.assertIn("same stock Hub", self.cli())
        self.assertEqual(len(self.mock.probes), 1)
        self.assertEqual(self.mock.copies, 0)
        self.mock.probes.clear()
        self.mock.probe, self.mock.copy = 0, 73
        self.assertIn("identity changed", self.cli())
        self.no_archive()

    def test_timeouts_are_not_retried_or_mistaken_for_missing_tools(self):
        for phase in ("check", "probe", "copy"):
            self.mock.probes.clear()
            setattr(self.mock, phase, subprocess.TimeoutExpired("private fixture detail", 30))
            self.assertIn("timed out", self.cli())
            self.assertLessEqual(len(self.mock.probes), 1)
            setattr(self.mock, phase, 0)
            self.no_archive()

    def test_unknown_or_installed_hub_stops_before_probe(self):
        for identity in (b"", IDENTITY.replace(b"2.6.", b"6.1."),
                         IDENTITY.replace(b"02:11:22:33:44:55", b"00:00:00:00:00:00")):
            self.mock.identity = identity
            self.assertIn("confirm", self.cli())
        self.assertEqual(self.mock.probes, [])
        self.assertFalse(self.folder.exists())

    def test_requires_full_archive_and_clean_exit(self):
        for payload in (archive(FILES[:1]), archive(FILES[1:]), archive((FILES[0], ("data/empty", b""))),
                        archive()[:500], archive()[:2560], archive()[:3072], archive() + b"x" * 512,
                        archive(FILES + (("cache/../outside", b"x"),))):
            self.mock.probes.clear()
            self.mock.payload = payload
            self.assertIn("Archive verification failed", self.cli())
            self.no_archive()
        self.mock.probes.clear()
        self.mock.payload = archive()
        self.mock.copy = 1
        self.assertIn("Archive command failed", self.cli())
        self.no_archive()

    def test_no_published_file_during_check_or_failed_local_commit(self):
        def fail(part, dest):
            self.assertTrue(part.name.endswith(".part"))
            self.assertEqual(stock.verify(part).entries, 2)
            self.assertFalse(dest.exists())
            raise OSError("private fixture detail")
        with patch.object(os, "link", side_effect=fail):
            self.assertIn("hard link", self.cli())
        self.no_archive()
        self.mock.probes.clear()
        with patch.object(os, "fsync", side_effect=OSError("private fixture detail")):
            self.assertIn("free space", self.cli())
        self.no_archive()

    def test_same_second_never_overwrites_and_accounts_for_different_hubs(self):
        with patch.object(stock.datetime, "datetime", wraps=datetime.datetime) as dt:
            dt.now.return_value = datetime.date(2026, 12, 14)
            self.cli(expect=0)
            first, = self.folder.rglob("*.tar")
            self.mock.probes.clear()
            self.mock.payload = archive(FILES + (("cache/more", b"another"),))
            self.cli(expect=0)
            self.assertEqual(first.read_bytes(), archive())
            self.assertEqual(first.with_name(first.stem + "_01.tar").read_bytes(), self.mock.payload)
            self.mock.probes.clear()
            self.mock.identity = IDENTITY.replace(b"02:11", b"02:33")
            self.cli(expect=0)
            self.assertEqual(len(list(self.folder.glob("stock-*"))), 2)

    def test_untrusted_paths_and_unknown_options_fail_before_ssh(self):
        for extra in (["--allow-temp-tool"], ["--verify", "missing.tar"],
                      ["--hub-ip", "outside.example"], ["--hub-ip", "127.0.0.1"]):
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                stock.main(self.options + extra)
        self.known.write_text("")
        self.assertIn("trusted SSH host record", self.cli())
        self.calls.assert_not_called()

    def test_offline_mode_does_not_contact_hub_or_extract_anything(self):
        path = self.base / "example.tar"
        path.write_bytes(archive(FILES[:1]))
        self.assertIn("both /cache and /data", self.cli(verify=path))
        self.assertFalse((self.base / "cache").exists())
        self.calls.assert_not_called()


if __name__ == "__main__":
    unittest.main()
