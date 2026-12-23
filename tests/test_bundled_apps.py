#!/usr/bin/env python3
"""The apps the firmware carries: the permissions the Hub grants each (remote_bundled_apps.h) are
those of its manifest, the build packs every one, and gen_bundled_apps.py writes its files."""
import json
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "build"))
import gen_bundled_apps  # noqa: E402

header = (ROOT / "payload/source/remote_bundled_apps.h").read_text()
table = {m[1]: re.findall(r'"([^"]+)"', m[2]) for m in re.finditer(r'\{ "([a-z0-9-]+)", \{ (.*?)NULL \} \}', header)}
built = re.search(r"for id in ([a-z0-9 -]+); do", (ROOT / "build/compile_all.sh").read_text())[1].split()
assert sorted(table) == sorted(built), f"table {sorted(table)} != build {sorted(built)}"
for app_id, permissions in table.items():
    app = ROOT / "tools/remote_plugin_sdk/examples" / app_id
    manifest = json.loads((app / "manifest.json").read_text())
    assert manifest["id"] == app_id
    assert sorted(manifest["permissions"]) == sorted(permissions), app_id
    with tempfile.TemporaryDirectory() as tmp:
        program = Path(tmp) / "program"
        program.write_bytes(b"\x7fELF")
        out = gen_bundled_apps.generate([(app_id, app, program)])
        for name in ("manifest.json", manifest["entrypoint"], "locale/en.json"):
            assert f'"{name}"' in out, name
print("[+] test_bundled_apps: all checks passed")
