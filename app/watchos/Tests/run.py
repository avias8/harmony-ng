"""Run against two loopback Hubs on a watchOS simulator. Pass xcodebuild test filters as arguments."""

import json
import os
from pathlib import Path
import subprocess
import sys
from threading import Thread

from fixture import server


def simulator():
    devices = json.loads(subprocess.check_output(
        ["xcrun", "simctl", "list", "devices", "available", "-j"]))["devices"]
    watches = [device for runtime, items in devices.items() if ".watchOS-" in runtime
               for device in items if not os.getenv("WATCH_ID") or device["udid"] == os.environ["WATCH_ID"]]
    if not watches:
        raise SystemExit("Install a watchOS simulator in Xcode or check WATCH_ID.")
    return next((watch for watch in watches if watch["state"] == "Booted"), watches[0])


if __name__ == "__main__":
    watch = simulator()
    print(f"Testing on {watch['name']} ({watch['udid']})", flush=True)
    with server(18289, False) as public, server(18290, True) as protected:
        for hub in (public, protected):
            Thread(target=hub.serve_forever, daemon=True).start()
        result = subprocess.run([
            "xcodebuild", "-project", "HarmonyWatch.xcodeproj", "-scheme", "HarmonyWatch",
            "-destination", f"platform=watchOS Simulator,id={watch['udid']}",
            "-parallel-testing-enabled", "NO", "-derivedDataPath",
            os.getenv("WATCH_DERIVED_DATA", ".build/Simulator"), *sys.argv[1:], "test",
        ], cwd=Path(__file__).resolve().parents[1])
        sys.exit(result.returncode)
