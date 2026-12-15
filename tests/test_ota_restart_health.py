"""Run the shipped OTA restart check in a private directory with a scripted /health."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

INIT = (Path(__file__).resolve().parents[1] / "payload/scripts/init.sh").read_text()
CHECK = INIT[INIT.index("OTA_HEALTH="):INIT.index('echo "$(date) harmony init start:')]


class RestartHealth(unittest.TestCase):
    def run_check(self, reply, target="4.0.5", state="restarting"):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "hub_update.state").write_text(f"state={state}\nrun=abc-12\nversion={target}\n")
            (root / "reply").write_text(reply)
            script = CHECK.replace("/data/harmony/", "./").replace("/tmp/", "./")
            script += """
LOG=log
sleep() { :; }
busybox() {
  [ "$1" = wget ] || exit 3
  [ -s reply ] || return 1
  cat reply
}
ota_health_begin
rm hub_update.state
[ ! -f "$OTA_HEALTH" ] || cp "$OTA_HEALTH" pending
ota_health_finish
"""
            subprocess.run(["sh", "-c", script], cwd=root, check=True, timeout=8)
            result = root / "last_update_health.json"
            if not result.exists():
                return None
            self.assertEqual(json.loads((root / "pending").read_text())["state"], "pending")
            return json.loads(result.read_text())

    def test_health_after_daemon_clears_state(self):
        result = self.run_check('{"status":"ok","service":"hub_daemon","version":"4.0.5"}')
        self.assertEqual((result["state"], result["attempts"], result["run"]), ("healthy", 1, "abc-12"))

    def test_old_daemon_or_timeout(self):
        for reply, reason in [("", "unreachable"), ("{}", "invalid_response"),
                              ('{"status":"ok","service":"hub_daemon","version":"4.0.4"}', "version_mismatch")]:
            result = self.run_check(reply)
            self.assertEqual((result["state"], result["reason"], result["attempts"]), ("failed", reason, 30))

    def test_manual_restart_and_invalid_target(self):
        self.assertIsNone(self.run_check("", state="idle"))
        self.assertIsNone(self.run_check("", target='4.0.5"'))


if __name__ == "__main__":
    unittest.main()
