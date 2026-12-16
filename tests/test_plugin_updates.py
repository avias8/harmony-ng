#!/usr/bin/env python3
"""Exercise plugin updates through an authenticated, isolated host daemon."""
import base64
import hashlib
import io
import json
from pathlib import Path
import tarfile
import unittest

from hub_harness import HubHarness, PLUGIN_RUN_DIR

PLUGIN = "fixture-matrix"
USERS = {"auth_enabled": True, "users": [
    {"username": "owner", "password": "fixture-owner", "role": "admin"},
    {"username": "operator", "password": "fixture-operator", "role": "user"},
]}
REPO = "https://fixtures.invalid/catalog.json"


def package(version, schema=0, broken=False):
    fields = [{"key": "input" if schema else "inpt", "type": "string"},
              {"key": "preset", "type": "number"},
              {"key": "via_ir" if schema else "via_irr", "type": "boolean"}]
    definition = {"device_type": "matrix", "display_name": "Demo switch", "config_fields": fields}
    manifest = {"id": PLUGIN, "name": "Demo switch", "entrypoint": "run",
                "version": version, "device_definition": definition}
    if schema:
        manifest.update(needs=["config-migrations-v1"], config_schema=schema,
                        config_migrations=[{"from": 0, "changes": [
                            {"key": "inpt", "rename_to": "input"},
                            {"key": "via_irr", "rename_to": "via_ir"},
                            {"key": "preset", "remap": [{"from": 1, "to": 2}, {"from": 2, "to": 1}]},
                        ]}])
    runner = b"invalid fixture executable" if broken else b"#!/bin/sh\nexec sleep 120\n"
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tar:
        for name, data in (("manifest.json", json.dumps(manifest).encode()),
                           ("tables/fixture", b"abc" * 16384), ("run", runner)):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            info.mode = 0o755
            tar.addfile(info, io.BytesIO(data))
    blob = buf.getvalue()
    digest = hashlib.sha256(blob).hexdigest()
    listing = {"id": PLUGIN, "version": version, "repository": REPO,
               "sha256": digest, "download_url": f"https://fixtures.invalid/{version}/fixture.tar.gz"}
    return listing, {"sha256": digest, "archive_base64": base64.b64encode(blob).decode()}


class PluginUpdate(unittest.TestCase):
    def setUp(self):
        self.hub = HubHarness(port=8937, host="127.0.0.2", extra_config_files={
            "users.json": USERS, "repositories.json": [], "devices.json": {"devices": []},
        })
        self.hub.start()
        self.addCleanup(self.hub.stop)
        self.cache = Path(PLUGIN_RUN_DIR, "marketplace_cache.json")
        self.addCleanup(self.cache.unlink, missing_ok=True)
        self.owner = self.login("owner")
        self.operator = self.login("operator")
        self.path = Path(self.hub.data_dir) / "plugins" / PLUGIN

    def login(self, user):
        st, reply = self.hub.http_post("/api/auth/token",
                                       {"username": user, "password": "fixture-" + user})
        self.assertEqual(st, 200)
        return {"Authorization": "Bearer " + reply["access_token"]}

    def install(self, release, status=200, repo=REPO, headers=None):
        entry, body = release
        self.cache.write_text(json.dumps([dict(entry, repository=repo)]))
        st, result = self.hub.http_post("/api/plugins/install", body,
                                        headers=headers or self.owner, timeout=10)
        self.assertEqual(st, status, result.get("error") if isinstance(result, dict) else st)
        if status == 200:
            self.assertIs(result["ok"], True)

    def get(self, what):
        st, result = self.hub.http_get("/api/" + what, headers=self.owner)
        self.assertEqual(st, 200)
        return result

    def add_device(self, config, **references):
        st, result = self.hub.http_post("/ir/new-device", {
            "name": "Fixture switch", "type": "plugin:" + PLUGIN, "plugin": PLUGIN,
            "manufacturer": "Example", "model": "A1", "config": json.dumps(config),
            "commands": json.dumps([{"name": "Select", "keyCode": f"PLUGIN:{PLUGIN}:Select", **references}]),
        }, headers=self.owner)
        self.assertEqual(st, 200)
        self.assertIs(result["ok"], True)

    def test_shared_archive_requires_one_source_before_changing_settings(self):
        self.install(package("1.0.0"))
        self.add_device({"inpt": "Keep", "preset": 1})
        before = self.get("devices")["devices"]
        entry, body = package("1.1.0", 1)
        for repos in [("https://mirror.invalid/list.json", "https://other.invalid/list.json"),
                      ("https://other.invalid/list.json", "https://mirror.invalid/list.json")]:
            self.cache.write_text(json.dumps([dict(entry, repository=r) for r in repos]))
            status, _ = self.hub.http_post("/api/plugins/install", body, headers=self.owner, timeout=10)
            self.assertEqual(status, 400)
            self.assertEqual(self.get("devices")["devices"], before)
            active = next(p for p in self.get("plugins")["plugins"] if p["id"] == PLUGIN)
            self.assertEqual(active["version"], "1.0.0")
        # With its own repository among the mirrors, that one is the source.
        self.cache.write_text(json.dumps([dict(entry, repository=r) for r in
                                          ("https://mirror.invalid/list.json", REPO)]))
        status, result = self.hub.http_post("/api/plugins/install", body, headers=self.owner, timeout=10)
        self.assertEqual(status, 200, result)
        source = json.loads((self.path / ".source.json").read_text())
        self.assertEqual(source["repository"], REPO)
        self.assertEqual(self.get("devices")["devices"][0]["config"]["input"], "Keep")

    def test_update_as_owner(self):
        initial, release = package("1.0.0"), package("1.2.0", 2)
        self.install(initial)
        caps = self.get("plugins")
        self.assertIs(caps["storage"]["reuse_unchanged"], True)
        self.assertEqual(caps["storage"]["reserve_bytes"], 256 * 1024)
        self.assertEqual(caps["config_migrations"], 1)
        legacy = next(p for p in caps["plugins"] if p["id"] == PLUGIN)
        self.assertNotIn("config_schema", legacy["manifest"])
        self.add_device({"inpt": "A", "preset": 1})
        self.add_device({"inpt": "B", "preset": 5})
        snapshot = self.get("devices")["devices"]
        self.assertEqual(len(snapshot), 2)
        data = Path(self.hub.data_dir, "plugin-data", PLUGIN, "fixture")
        data.write_bytes(b"fixture")
        asset = self.path / "tables" / "fixture"
        original = asset.stat().st_ino
        self.install(release, 403, headers=self.operator)
        self.install(release, 400, repo="https://another.invalid/catalog.json")
        self.assertEqual(self.get("devices")["devices"], snapshot)
        self.install(release)
        expected = json.loads(json.dumps(snapshot))
        for device in expected:
            cfg = device["config"]
            cfg["input"] = cfg.pop("inpt")
            cfg["via_ir"] = cfg.pop("via_irr")
            if cfg["preset"] == 1:
                cfg["preset"] = 2
        self.assertEqual(self.get("devices")["devices"], expected)
        self.assertEqual(asset.stat().st_ino, original)
        self.assertEqual(asset.stat().st_nlink, 1)
        self.assertEqual(data.read_bytes(), b"fixture")
        self.install(release)
        self.assertEqual(self.get("devices")["devices"], expected)
        self.install(initial, 400)
        self.assertEqual(self.get("devices")["devices"], expected)
        installed = next(p for p in self.get("plugins")["plugins"] if p["id"] == PLUGIN)
        self.assertEqual(installed["manifest"]["version"], "1.2.0")
        self.assertEqual(installed["manifest"]["config_schema"], 2)
        self.assertTrue(installed["running"])

    def test_rename_preserves_infrared_fallback(self):
        self.install(package("1.0.0"))
        self.add_device({"inpt": "A", "via_irr": True}, irKeyCode="stored-code", irWhen="via_irr")
        device = self.get("devices")["devices"][0]
        self.assertEqual(device["commands"][0]["irWhen"], "via_irr")
        self.assertEqual(device["config"]["preset"], "")
        self.install(package("1.1.0", 1))
        device["config"]["via_ir"] = device["config"].pop("via_irr")
        device["config"]["input"] = device["config"].pop("inpt")
        device["commands"][0]["irWhen"] = "via_ir"
        self.assertEqual(self.get("devices")["devices"], [device])

    def test_failed_exec_restores_package_and_config(self):
        self.install(package("1.0.0"))
        self.add_device({"inpt": "A", "preset": 1})
        snapshot = self.get("devices")["devices"]
        for schema in (0, 1):
            self.install(package("1.1.0", schema, broken=True), 400)
            self.assertEqual(self.get("devices")["devices"], snapshot)
            installed = next(p for p in self.get("plugins")["plugins"] if p["id"] == PLUGIN)
            self.assertEqual(installed["manifest"]["version"], "1.0.0")
            self.assertTrue(installed["running"])
            self.assertFalse(any(self.path.parent.glob("." + PLUGIN + ".*")))
        self.install(package("1.1.0", 1))
        self.assertEqual(self.get("devices")["devices"][0]["config"]["input"], "A")

    def test_failed_launch_with_compact_saved_settings(self):
        self.install(package("1.0.0"))
        self.add_device({"inpt": "A", "preset": 1})
        path = Path(self.hub.data_dir, "config", "devices.json")
        snapshot = json.loads(path.read_bytes())
        # Imported configuration need not have the Hub's serializer layout.
        path.write_text(json.dumps(snapshot, separators=(",", ":")))
        self.install(package("1.1.0", 1, broken=True), 400)
        self.assertEqual(json.loads(path.read_bytes()), snapshot)
        self.assertEqual(self.get("devices")["devices"], snapshot["devices"])
        installed = next(p for p in self.get("plugins")["plugins"] if p["id"] == PLUGIN)
        self.assertEqual(installed["version"], "1.0.0")
        self.assertTrue(installed["running"])
        self.assertFalse(any(self.path.parent.glob("." + PLUGIN + ".*")))

    def test_empty_cache_cannot_hide_an_imported_config(self):
        self.install(package("1.0.0"))
        self.assertEqual(self.get("devices")["devices"], [])
        path = Path(self.hub.data_dir, "config", "devices.json")
        original = path.read_bytes()
        for data in (b'{"devices":[', json.dumps({"devices": [
            {"plugin": PLUGIN, "config": {"inpt": "A"}}
        ]}).encode()):
            path.write_bytes(data)
            self.install(package("1.1.0", 1), 400)
            self.assertEqual(path.read_bytes(), data)
            self.assertEqual(json.loads((self.path / "manifest.json").read_text())["version"], "1.0.0")
        path.write_bytes(original)
        self.install(package("1.1.0", 1))
        self.assertEqual(path.read_bytes(), original)

    def test_fresh_hub_without_a_devices_file(self):
        path = Path(self.hub.data_dir, "config", "devices.json")
        path.unlink(missing_ok=True)
        self.install(package("1.1.0", 1))
        self.assertFalse(path.exists())

    def test_conflict_cancels_the_whole_update(self):
        self.install(package("1.0.0"))
        self.add_device({"inpt": "A", "preset": 2})
        self.add_device({"inpt": "B", "input": "C", "preset": 1})
        snapshot = self.get("devices")["devices"]
        self.install(package("1.1.0", 1), 400)
        self.assertEqual(self.get("devices")["devices"], snapshot)
        self.assertEqual(json.loads((self.path / "manifest.json").read_text())["version"], "1.0.0")


if __name__ == "__main__":
    unittest.main()
