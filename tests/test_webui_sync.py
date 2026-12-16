#!/usr/bin/env python3
"""build/build_webui.py and deploy_hub.py share one web UI packaging step.

- payload/www is replaced as a whole: old hashed bundles, a theme removed from the project
  and the other UI's files do not stay next to the new build;
- a failed gzip, WebAssembly or theme step is a failure, not "built successfully";
- Svelte replaces both previous pages and shares the renderer directory.
No npm, no emcc: the tools' subprocess calls are replaced where needed.
"""

from __future__ import annotations

import contextlib
import io
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

REPO_DIR = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO_DIR / "build"))

import build_webui  # noqa: E402


class WebuiSync(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.tmp.name)
        (self.root / "build").mkdir()
        shutil.copy(REPO_DIR / "build" / "gzip_assets.py", self.root / "build")
        self.dist = self.root / "app" / "ui" / "dist"
        (self.dist / "assets").mkdir(parents=True)
        (self.dist / "index.html").write_text("<html>new</html>")
        (self.dist / "assets" / "index-new.js").write_text("console.log('new')")
        self.www = self.root / "payload" / "www"
        (self.www / "assets" / "themes").mkdir(parents=True)
        (self.www / "assets" / "index-old.js.gz").write_bytes(b"old")
        (self.www / "assets" / "themes" / "removed.tar").write_bytes(b"old theme")
        (self.www / "other-ui.html.gz").write_bytes(b"other")

    def tearDown(self):
        self.tmp.cleanup()

    def files(self) -> list[str]:
        return sorted(p.relative_to(self.www).as_posix() for p in self.www.rglob("*") if p.is_file())

    def test_www_replaced_as_a_whole(self):
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertTrue(build_webui.sync_dist_to_www(self.dist, self.www, self.root))
        self.assertEqual(self.files(), ["assets/index-new.js.gz", "index.html.gz"])

    def test_gzip_failure_is_a_failure(self):
        (self.root / "build" / "gzip_assets.py").write_text("import sys\nsys.exit(3)\n")
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertFalse(build_webui.sync_dist_to_www(self.dist, self.www, self.root))

    def test_theme_failure_is_a_failure(self):
        (self.root / "tools" / "remote_render").mkdir(parents=True)
        for f in ("build.sh", "build_theme.py"):
            (self.root / "tools" / "remote_render" / f).write_text("")

        def fake_run(cmd, *a, **k):
            rc = 1 if "build_theme.py" in " ".join(map(str, cmd)) else 0
            return subprocess.CompletedProcess(cmd, rc, "", "theme download failed")

        with mock.patch.object(build_webui.shutil, "which", return_value="/usr/bin/emcc"), \
             mock.patch.object(build_webui.subprocess, "run", side_effect=fake_run), \
             contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertFalse(build_webui.build_extras(self.root / "app", self.root))

    def test_svelte_at_root_with_renderer(self):
        (self.www / "app").mkdir()
        (self.www / "app/index.html.gz").write_bytes(b"preview")
        assets = self.root / "build/tmp/renderer/public/assets"
        assets.mkdir(parents=True)
        (assets / "remote_render.wasm").write_bytes(b"renderer")
        with mock.patch.object(build_webui, "ensure_node_modules", return_value=True), \
             mock.patch.object(build_webui, "run_vite_build", return_value=True) as vite:
            self.assertTrue(build_webui.build_webui(self.root))
        vite.assert_called_once_with(self.dist.parent)
        self.assertEqual(self.files(), ["assets/index-new.js.gz", "assets/remote_render.wasm.gz", "index.html.gz"])

    def test_release_and_development_share_packaging(self):
        for script in (".github/workflows/release.yml", "build/ci_build_all.sh"):
            text = (REPO_DIR / script).read_text()
            self.assertIn("build/build_webui.py", text)
            self.assertNotIn("--app-only", text)


if __name__ == "__main__":
    unittest.main()
