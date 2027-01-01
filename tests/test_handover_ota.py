#!/usr/bin/env python3
"""scripts/handover_ota.py: an upstream release becomes a fork-signed handover only when it checks
out, and the result is what a fork Hub accepts."""

import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import handover_ota  # noqa: E402

UPSTREAM_SEED, FORK_SEED = "11" * 32, "22" * 32


def git(repo, *args):
    env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@example.com",
               GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@example.com")
    return subprocess.run(["git", "-C", str(repo), "-c", "commit.gpgsign=false", *args], env=env,
                          check=True, capture_output=True, text=True).stdout.strip()


class HandoverTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tools = tempfile.TemporaryDirectory()
        cls.ota_sign = handover_ota.build_ota_sign(Path(cls.tools.name))
        cls.upstream_key = cls.public_key(UPSTREAM_SEED)

    @classmethod
    def tearDownClass(cls):
        cls.tools.cleanup()

    @classmethod
    def public_key(cls, seed):
        return subprocess.run([str(cls.ota_sign), "pubkey"], env=dict(os.environ, OTA_SIGNING_KEY=seed),
                              check=True, capture_output=True, text=True).stdout.strip()

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.repo, self.release, self.out = base / "repo", base / "release", base / "out"
        self.repo.mkdir()
        git(self.repo, "init", "-q", "-b", "main")
        (self.repo / "VERSION").write_text("4.1.9\n")
        git(self.repo, "add", "VERSION")
        git(self.repo, "commit", "-qm", "taken by the fork")
        self.old = git(self.repo, "rev-parse", "HEAD")
        git(self.repo, "commit", "-qm", "also taken", "--allow-empty")
        git(self.repo, "branch", "upstream")
        git(self.repo, "checkout", "-q", "upstream")
        git(self.repo, "commit", "-qm", "released later", "--allow-empty")
        self.commit = git(self.repo, "rev-parse", "HEAD")
        git(self.repo, "checkout", "-q", "main")

    def tearDown(self):
        self.tmp.cleanup()

    def publish(self, commit=None, platform="v4-time64", seed=UPSTREAM_SEED):
        commit = commit or self.commit
        files = {"hub_ota.tar.gz": b"package",
                 "bin/mips/hub_daemon": b"\0v4.2.0 (" + commit[:7].encode() + b")\0"}
        entries = {}
        for name, data in files.items():
            (self.release / name).parent.mkdir(parents=True, exist_ok=True)
            (self.release / name).write_bytes(data)
            entries[name] = {"sha256": hashlib.sha256(data).hexdigest()}
        manifest = self.release / "manifest.json"
        manifest.write_text(json.dumps({"version": "4.2.0", "platform": platform, "files": entries}))
        signature = subprocess.run([str(self.ota_sign), "sign", str(manifest)], check=True,
                                   env=dict(os.environ, OTA_SIGNING_KEY=seed), capture_output=True).stdout
        (self.release / "manifest.json.sig").write_bytes(signature)

    def make(self, version="4.1.100", commit=None):
        return handover_ota.make_handover(self.release, self.out, version, commit or self.commit,
                                          self.ota_sign, repo=self.repo, upstream_ref="upstream",
                                          fork_ref="main", keys=(self.upstream_key,))

    def refused(self, words, **kwargs):
        with self.assertRaises(handover_ota.Refused) as why:
            self.make(**kwargs)
        self.assertIn(words, str(why.exception))
        self.assertFalse((self.out / "manifest.json").exists())

    def test_handover_keeps_the_files_and_takes_the_new_version(self):
        self.publish()
        manifest = self.make()
        self.assertEqual(manifest["version"], "4.1.100")
        self.assertEqual(manifest["handover"], {"upstream_version": "4.2.0", "upstream_commit": self.commit})
        written = json.loads((self.out / "manifest.json").read_text())
        self.assertEqual(written, manifest)
        self.assertEqual((self.out / "hub_ota.tar.gz").read_bytes(), b"package")
        self.assertFalse((self.out / "manifest.json.sig").exists())

    def test_refuses_another_key(self):
        self.publish(seed=FORK_SEED)
        self.refused("not signed by an upstream release key")

    def test_refuses_a_changed_file(self):
        self.publish()
        (self.release / "hub_ota.tar.gz").write_bytes(b"other")
        self.refused("does not match the manifest")

    def test_refuses_another_platform(self):
        self.publish(platform="v4")
        self.refused("not for v4-time64")

    def test_refuses_a_release_older_than_what_the_fork_took(self):
        self.publish(commit=self.old)
        self.refused("older than what the fork has taken", commit=self.old)

    def test_refuses_another_commit_than_the_build(self):
        self.publish(commit=self.old)
        self.refused("was not built from")

    def test_refuses_a_version_the_hub_would_not_install(self):
        self.publish()
        self.refused("must be above", version="4.1.9")
        self.refused("must be above", version="5.0.0")


if __name__ == "__main__":
    unittest.main()
