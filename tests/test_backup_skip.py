#!/usr/bin/env python3
"""Skipping a backup (issue #805 section 8.4): tools/backup_skip.py, the --no-backup of the root tools
(asked before anything is touched), and remote/setup_remote.py, which has no such option. No device: the
tools stop before USB or the network."""

from __future__ import annotations

import contextlib
import io
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

REPO_DIR = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO_DIR))
sys.path.insert(0, str(REPO_DIR / "tools"))
import backup_skip  # noqa: E402


class Confirmed(unittest.TestCase):
    def ask(self, *answers: str, unattended: bool = False) -> tuple[bool, list[str], str]:
        out, asked = io.StringIO(), []

        def answer(prompt: str) -> str:
            asked.append(prompt)
            if not answers:
                raise EOFError
            return answers[0]

        with mock.patch("builtins.input", answer), contextlib.redirect_stdout(out):
            return backup_skip.confirmed("Nothing replaces it.", unattended), asked, out.getvalue()

    def test_only_a_yes_goes_on(self):
        self.assertTrue(self.ask("y")[0])
        self.assertTrue(self.ask("YES")[0])
        for answers in (("",), ("n",), ("whatever",), ()):   # () is the end of the input
            self.assertFalse(self.ask(*answers)[0], answers)

    def test_what_is_lost_is_on_the_question_s_line(self):
        """The installers' window shows the question's line alone (tool_confirm)"""
        _, asked, _ = self.ask("n")
        self.assertEqual(asked, ["[!] Nothing replaces it. " + backup_skip.QUESTION])

    def test_unattended_says_it_and_does_not_ask(self):
        ok, asked, out = self.ask(unattended=True)
        self.assertTrue(ok)
        self.assertEqual(asked, [])
        self.assertIn("Nothing replaces it.", out)

    def test_refuse_or_skip(self):
        with mock.patch("builtins.input", return_value="n"), self.assertRaises(SystemExit) as cm:
            backup_skip.refuse_or_skip("Lost.", False, False)
        self.assertIn("Nothing was changed", str(cm.exception.code))
        out = io.StringIO()
        with mock.patch("builtins.input", return_value="y"), contextlib.redirect_stdout(out):
            backup_skip.refuse_or_skip("Lost.", False, False)
        self.assertIn(backup_skip.SKIPPED_NONE, out.getvalue().splitlines())
        with mock.patch("builtins.input", return_value="y"), contextlib.redirect_stdout(io.StringIO()), \
                self.assertRaises(SystemExit) as cm:
            backup_skip.refuse_or_skip("Lost.", False, True)   # a run that was only the backup ends there
        self.assertEqual(cm.exception.code, 0)


class Skippable(unittest.TestCase):
    def test_said_only_with_a_skip_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            for path, lines in ((None, []), (pathlib.Path(tmp) / "skip",
                                             [backup_skip.SKIPPABLE, backup_skip.SKIPPABLE_END])):
                out = io.StringIO()
                with contextlib.redirect_stdout(out), self.assertRaises(KeyboardInterrupt), \
                        backup_skip.skippable(backup_skip.SkipRequest(path)):
                    raise KeyboardInterrupt
                self.assertEqual(out.getvalue().splitlines(), lines)


class RootToolsAskFirst(unittest.TestCase):
    """--no-backup of the root tools: the end of the input is a no, before USB or the network"""

    def run_tool(self, *argv: str) -> subprocess.CompletedProcess[str]:
        with tempfile.TemporaryDirectory() as tmp:
            env = {**os.environ, "HARMONY_KNOWN_HOSTS": str(pathlib.Path(tmp) / "known_hosts"),
                   "HNG_BACKUP_DIR": tmp}
            return subprocess.run([sys.executable, *argv], stdin=subprocess.DEVNULL, capture_output=True, text=True,
                                  env=env, timeout=60)

    def test_usb_root(self):
        res = self.run_tool(str(REPO_DIR / "tools" / "root_hub_usb.py"), "--no-backup")
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("Logitech's firmware", res.stdout)
        self.assertIn("Nothing was changed", res.stderr)
        self.assertNotIn("Searching for Harmony Hub", res.stdout)

    def test_lan_root(self):
        res = self.run_tool(str(REPO_DIR / "tools" / "root_hub_lan.py"), "192.0.2.1", "--no-backup")
        self.assertNotEqual(res.returncode, 0)
        self.assertIn("Nothing was changed", res.stderr)

    def test_unattended_goes_on_and_says_so(self):
        res = self.run_tool(str(REPO_DIR / "tools" / "root_hub_usb.py"), "--no-backup", "--no-backup-without-rollback",
                            "--backup-only", "--hub-ip", "192.0.2.1")
        self.assertEqual(res.returncode, 0, res.stderr)
        self.assertIn(backup_skip.SKIPPED_NONE, res.stdout.splitlines())


class SetupRemoteNeverSkips(unittest.TestCase):
    """remote/setup_remote.py takes the only backup of a remote's original files: it has no way round it"""

    def test_no_option_skips_it(self):
        for option in ("--no-backup", "--no-backup-without-rollback", "--skip-file=x"):
            with self.subTest(option=option):
                res = subprocess.run([sys.executable, str(REPO_DIR / "remote" / "setup_remote.py"), option],
                                     stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)
                self.assertEqual(res.returncode, 2)
                self.assertIn("unrecognized arguments", res.stderr)


if __name__ == "__main__":
    unittest.main()
