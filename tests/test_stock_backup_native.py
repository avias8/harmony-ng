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
        for dirname in ("cache", "data"):
            item = tarfile.TarInfo(dirname)
            item.type = tarfile.DIRTYPE
            stream.addfile(item)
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
        self.available = stock.NATIVE_TAR[0]
        self.access = None
        self.error = ""
        self.reason = b""
        self.empty = False
        self.lists = self.cache_checks = 0
        self.probes = []
        self.copies = 0

    def __call__(self, argv, *, input, stdout, stderr, timeout):
        assert argv[0:4] == ["ssh", "-F", "none", "-T"]
        assert argv[-4:-1] == ["-i", str(self.key), "root@192.168.1.25"]
        assert f'UserKnownHostsFile="{self.known.as_posix()}"' in argv
        for flag in ("StrictHostKeyChecking=yes", "UpdateHostKeys=no", "PreferredAuthentications=publickey",
                     "BatchMode=yes", "GlobalKnownHostsFile=none", "IdentitiesOnly=yes"):
            assert flag in argv
        assert stderr == subprocess.PIPE and timeout
        cmd = argv[-1]
        err = b""
        if cmd == stock.CHECK:
            assert not input and stdout == subprocess.PIPE
            status, content, err = self.check, self.identity, self.reason
        else:
            assert input == self.identity.strip() + b"\n" and cmd.startswith(stock.SAME_HUB)
            assert self.identity.strip() not in cmd.encode()
            cmd = cmd[len(stock.SAME_HUB):]
            status, content = 0, b""
            if cmd == stock.CACHE:
                self.cache_checks += 1
                content = b"" if self.empty else b"app\n"
                if self.error == "unproven":
                    status = 1
                if self.error == "replaced" and self.cache_checks > 1:
                    status = 73
            elif cmd.endswith(" cache data"):
                assert self.available in stock.NATIVE_TAR
                assert cmd == f"cd / && {self.available} -cf - cache data"
                self.copies += 1
                stdout.write(self.payload)
                status, content = self.copy, None
                if self.error == "diagnostic":
                    err = b"private fixture detail"
            elif cmd == stock.LIST:
                self.lists += 1
                if self.access == "find":
                    content = b"cache\0" + (b"" if self.empty else b"cache/app\0") + b"data\0data/item\0"
                    if self.error == "traversal":
                        content += b"data/../private\0"
                    if self.error == "quote":
                        content += b"data/not'allowed\0"
                    if self.error == "duplicate":
                        content += b"data/item\0"
                    if self.error == "partial":
                        status = 1
                else:
                    status = 127
            elif " && stat -c " in cmd:
                name = cmd.split("'")[-2]
                assert name in ("cache", "cache/app", "data", "data/item")
                assert cmd == stock.guarded(name) + f" && stat -c '%f %u %g %s %Y %i %d %h %Z' '{name}'"
                if self.access is None:
                    status = 127
                elif name == "cache":
                    content = b"41ed 0 0 0 1 1 1 2 1"
                elif name == "data":
                    content = b"41ed 0 0 0 1 1 2 2 1"
                elif name == "cache/app":
                    content = b"81a4 0 0 4 1 2 1 1 1"
                elif self.error == "link":
                    content = b"a1ff 0 0 513 1 3 2 1 1"
                elif self.error == "changed" and self.lists > 1:
                    content = b"81a4 0 0 513 2 3 2 1 1"
                else:
                    content = b"81a4 0 0 513 1 3 2 1 1"
            elif cmd.endswith(stock.CHILDREN):
                assert self.access == "shell"
                folder = "cache" if "cd 'cache'" in cmd else "data"
                assert cmd == stock.guarded(folder) + f" && cd '{folder}'" + stock.CHILDREN
                content = b"item\0\0" if folder == "data" else (b"\0" if self.empty else b"app\0\0")
            elif " && cat " in cmd:
                name = cmd.split("'")[-2]
                assert name in dict(FILES)
                assert cmd == stock.guarded(name) + f" && test -f '{name}' && cat '{name}'"
                self.copies += 1
                body = dict(FILES)[name]
                stdout.write(body[:-1] if self.error == "short" else body)
                if self.error == "offline":
                    status = 255
            else:
                program = stock.NATIVE_TAR[len(self.probes) % len(stock.NATIVE_TAR)]
                assert cmd == stock.tar_probe(program)
                assert "dev/null" not in cmd and 'test -f "$sample"' in cmd
                self.probes.append(program)
                status = self.probe or (127 if program != self.available else 0)
                content = b"" if status else bytes(1536)
                if self.error == "probe_warning":
                    err = b"skipped member"
                if self.error == "empty_probe":
                    content = bytes(1024)
        if isinstance(status, Exception):
            raise status
        return subprocess.CompletedProcess(argv, status, content, err)


class NativeBackupTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        # macOS aliases /var to /private/var. Use a real directory for the fixture.
        self.base = Path(temp.name).resolve()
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
        self.assertFalse(list(self.folder.rglob("*.sha256")))

    def test_no_tar_builds_ustar_locally_with_both_inventory_methods(self):
        self.mock.available = None
        for access in ("find", "shell"):
            self.mock.access = access
            previous = self.mock.copies
            self.assertIn("build a TAR on this computer", self.cli("--check-native", expect=0))
            self.assertEqual(self.mock.copies, previous)
            self.assertIn("Checked /cache and /data", self.cli(expect=0))
            self.assertEqual(self.mock.copies, previous + 2)
        files = list(self.folder.rglob("*.tar"))
        self.assertEqual(len(files), 2)
        self.assertEqual(files[0].read_bytes(), files[1].read_bytes())
        for path in files:
            self.assertIn("matches the companion checksum", self.cli(verify=path, expect=0))
            with tarfile.open(path, "r:") as tar:
                self.assertEqual(sorted(tar.getnames()), ["cache", "cache/app", "data", "data/item"])
                for name, content in FILES:
                    self.assertEqual(tar.extractfile(name).read(), content)
                    self.assertEqual(tar.getmember(name).mode, 0o644)

    def test_fallback_fails_closed_and_retry_is_safe(self):
        self.mock.available = None
        self.mock.access = "find"
        for why in ("traversal", "quote", "partial", "link", "short", "changed",
                    "replaced", "duplicate", "offline"):
            with self.subTest(why=why):
                self.mock.error = why
                self.mock.lists = self.mock.cache_checks = 0
                self.cli()
                self.no_archive()
        self.mock.error = ""
        self.cli(expect=0)
        self.assertEqual(len(list(self.folder.rglob("*.tar"))), 1)

    def test_empty_cache_needs_proof_twice_and_checksum_cannot_certify_a_mount(self):
        self.mock.empty = True
        self.mock.payload = archive(FILES[1:])
        self.mock.error = "unproven"
        self.cli()
        self.no_archive()
        self.mock.error = ""
        for mode in ("native", "find", "shell"):
            self.mock.probes.clear()
            if mode != "native":
                self.mock.available = None
                self.mock.access = mode
            self.assertIn("mounted, empty /cache", self.cli(expect=0))
        files = list(self.folder.rglob("*.tar"))
        self.assertEqual(len(files), 3)
        for path in files:
            self.assertIn("cannot prove a live mount", self.cli(verify=path, expect=0))
            path.with_suffix(".tar.sha256").unlink()
            self.cli(verify=path)

    def test_damaged_or_missing_sidecar_and_changed_bytes(self):
        self.cli(expect=0)
        path, = self.folder.rglob("*.tar")
        check = path.with_suffix(".tar.sha256")
        good = check.read_bytes()
        check.write_bytes(b"changed")
        self.assertIn("Checksum format", self.cli(verify=path))
        check.write_bytes(good)
        content = bytearray(path.read_bytes())
        content[1536] ^= 1
        path.write_bytes(content)
        self.assertIn("does not match", self.cli(verify=path))
        check.unlink()
        self.assertIn("No companion checksum", self.cli(verify=path, expect=0))

    def test_trust_access_and_diagnostics_are_distinct_and_sanitized(self):
        self.mock.check = 255
        self.mock.reason = b"Host key verification failed. private fixture detail"
        self.assertIn("host trust failed", self.cli())
        self.mock.reason = b"Permission denied. private fixture detail"
        self.assertIn("not accepted", self.cli())
        self.mock.check, self.mock.reason = 0, b""
        self.mock.error = "diagnostic"
        self.assertIn("Archive command failed", self.cli())
        self.no_archive()

    def test_probe_rejects_warnings_and_end_blocks_only(self):
        for self.mock.error in ("probe_warning", "empty_probe"):
            self.mock.probes.clear()
            self.assertIn("No working built-in", self.cli("--check-native"))
            self.assertEqual(self.mock.probes, list(stock.NATIVE_TAR))
            self.assertEqual(self.mock.copies, 0)

    def test_read_only_preflight_writes_nothing(self):
        self.assertIn("No backup was made", self.cli("--check-native", expect=0))
        self.assertEqual(self.mock.probes, [stock.NATIVE_TAR[0]])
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
            self.assertEqual(stock.verify(part).entries, 4)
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
            self.assertEqual(first.with_name(first.stem + "_001.tar").read_bytes(), self.mock.payload)
            self.mock.probes.clear()
            self.mock.identity = IDENTITY.replace(b"02:11", b"02:33")
            self.cli(expect=0)
            self.assertEqual(len(list(self.folder.glob("stock-*"))), 2)

    @unittest.skipUnless(os.name == "posix", "directory symlinks require privileges on Windows")
    def test_backup_rejects_symlink_parent(self):
        alias = self.base / "alias"
        alias.symlink_to(self.base, target_is_directory=True)
        with self.assertRaises(stock.BackupError):
            stock.private_folder(alias / "backups")
        self.calls.assert_not_called()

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
