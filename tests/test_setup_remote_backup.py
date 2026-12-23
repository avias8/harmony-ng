"""Stock remote backup, with local tar fixtures and no physical device or network."""
import contextlib
import io
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch, Mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from remote import setup_remote as tool


def fixture(roots=tool.BACKUP_PATHS, content=b"original"):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w") as tar:
        for root in roots:
            info = tarfile.TarInfo(f"{root}/sample")
            info.size = len(content)
            tar.addfile(info, io.BytesIO(content))
    return buf.getvalue()


class RemoteBackup(unittest.TestCase):
    def setUp(self):
        ctx = contextlib.ExitStack()
        self.addCleanup(ctx.close)
        self.folder = Path(ctx.enter_context(tempfile.TemporaryDirectory()))
        ctx.enter_context(patch.dict(os.environ, {"HNG_BACKUP_DIR": str(self.folder)}))
        self.folder = self.folder / "remote"
        self.folder.mkdir()
        ctx.enter_context(patch.object(tool, "remote_ssh_cmd", return_value=["fake"]))
        ctx.enter_context(patch.object(tool.link_speed, "check"))
        ctx.enter_context(patch.object(tool, "find_remote_tar_busybox", return_value="/bin/busybox"))
        ctx.enter_context(patch.object(tool.shutil, "disk_usage", return_value=Mock(free=1 << 30)))
        ctx.enter_context(patch.object(tool.subprocess, "run", side_effect=self.transfer))
        self.output = ctx.enter_context(contextlib.redirect_stdout(io.StringIO()))
        self.key = self.folder / "test"
        self.data = fixture()
        self.rc = 0

    def transfer(self, command, **kwargs):
        if command[-1] == "true":
            return subprocess.CompletedProcess(command, 0, "", "")
        self.assertIn("tar -cf - data opt/luadraws etc", command[-1])
        kwargs["stdout"].write(self.data)
        if self.rc is None:
            raise subprocess.TimeoutExpired(command, 900)
        return subprocess.CompletedProcess(command, self.rc, None, b"")

    def test_two_runs_keep_both_saves_and_an_independent_first_copy(self):
        golden = self.folder / "golden_remote_backup.tar"
        one = tool.backup_remote(self.key)
        self.assertEqual(golden.read_bytes(), self.data)
        self.assertFalse(golden.samefile(one))
        self.data = fixture(content=b"next")
        two = tool.backup_remote(self.key)
        self.assertNotEqual(one, two)
        self.assertEqual(golden.read_bytes(), fixture())
        self.assertEqual(one.read_bytes(), fixture())
        self.assertEqual(two.read_bytes(), self.data)
        self.assertFalse(list(self.folder.glob("*.partial")))

    def test_failed_transfers_and_incomplete_trees_never_become_backups(self):
        valid = fixture()
        for case, self.rc, self.data in [
            ("exit error", 1, valid), ("timeout", None, valid),
            ("empty", 0, b""), ("broken", 0, b"bad" * 512),
            ("missing root", 0, fixture(["data", "etc"])),
            ("empty files", 0, fixture(content=b"")),
            ("cut on boundary", 0, valid[:3072]),
            ("one trailer block", 0, valid[:3584]),
            ("trailing corruption", 0, valid + b"!" * 512),
            ("unsafe entry", 0, fixture([*tool.BACKUP_PATHS, "../outside"])),
        ]:
            with self.subTest(case=case):
                self.assertIsNone(tool.backup_remote(self.key))
                self.assertEqual(list(self.folder.iterdir()), [])

    def test_existing_destination_survives_name_collision(self):
        create = tempfile.NamedTemporaryFile

        def collide(**kwargs):
            f = create(**kwargs)
            if kwargs.get("suffix") == ".partial":
                Path(f.name).with_suffix(".tar").write_bytes(b"prior")
            return f

        with patch.object(tempfile, "NamedTemporaryFile", side_effect=collide):
            self.assertIsNone(tool.backup_remote(self.key))
        saved, = self.folder.iterdir()
        self.assertEqual(saved.read_bytes(), b"prior")

    def test_bad_repeat_leaves_prior_backup_unchanged(self):
        tool.backup_remote(self.key)
        self.rc = 1
        self.data = fixture(content=b"bad")
        self.assertIsNone(tool.backup_remote(self.key))
        self.assertEqual(len(list(self.folder.iterdir())), 2)
        for saved in self.folder.iterdir():
            self.assertEqual(saved.read_bytes(), fixture())

    def test_failed_first_copy_preserves_the_verified_archive_only(self):
        with patch.object(tool.shutil, "copyfileobj", side_effect=OSError("full")):
            self.assertIsNone(tool.backup_remote(self.key))
        saved, = self.folder.iterdir()
        self.assertTrue(saved.name.startswith("remote_backup_"))
        self.assertEqual(saved.read_bytes(), self.data)

    def test_preflight_refuses_low_space_missing_utility_and_synced_destination(self):
        with patch.object(tool.shutil, "disk_usage", return_value=Mock(free=42)):
            self.assertFalse(tool.backup_preflight(False))
        with patch.object(tool, "find_local_arm_busybox", return_value=None):
            self.assertFalse(tool.backup_preflight(True))
        with patch.dict(os.environ, {"OneDrive": str(self.folder)}):
            self.assertFalse(tool.backup_preflight(False))
        self.assertEqual(list(self.folder.iterdir()), [])

    def test_failed_preflight_halts_setup_before_any_changes(self):
        state = tool.UsbState(mode=tool.UsbMode.USB_HID)
        with patch.object(sys, "argv", ["setup_remote.py"]), \
             patch.object(tool, "detect_remote_usb_state", return_value=state), \
             patch.object(tool, "print_usb_state_banner"), \
             patch.object(tool.ssh_hostkeys, "require_known_hosts"), \
             patch.object(tool, "backup_preflight", return_value=False) as check, \
             patch.object(tool, "ensure_ssh_key") as change, \
             self.assertRaises(SystemExit) as stop:
            tool.main()
        self.assertNotEqual(stop.exception.code, 0)
        check.assert_called_once_with(True)
        change.assert_not_called()

    def test_no_bypass_before_device_detection(self):
        with patch.object(sys, "argv", ["setup_remote.py", "--no-backup"]), \
             patch.object(tool, "detect_remote_usb_state") as detect, \
             contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as stop:
            tool.main()
        self.assertNotEqual(stop.exception.code, 0)
        detect.assert_not_called()

    def test_unsuccessful_backup_stops_before_settings_or_success(self):
        self.rc = 1
        with patch.object(sys, "argv", ["setup_remote.py", "--no-screen"]), \
             patch.object(tool, "detect_remote_usb_state", return_value=tool.UsbState(
                 mode=tool.UsbMode.USB_ETHERNET, ip_valid=True, ssh_reachable=True)), \
             patch.object(tool, "print_usb_state_banner"), patch.object(tool, "probe_tcp", return_value=True), \
             patch.object(tool.ssh_hostkeys, "require_known_hosts"), patch.object(tool, "update_ssh_config"), \
             patch.object(tool, "ensure_ssh_key", return_value=Path(__file__)), \
             patch.object(tool, "write_no_screen") as change, patch.object(tool, "print_success") as done, \
             self.assertRaises(SystemExit) as stop:
            tool.main()
        self.assertNotEqual(stop.exception.code, 0)
        self.assertIn("Backup failed", self.output.getvalue())
        change.assert_not_called()
        done.assert_not_called()


if __name__ == "__main__":
    unittest.main()
