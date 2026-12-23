"""Open each page against the fictional Hub on a visionOS simulator and save a picture of it."""

import json
from pathlib import Path
import re
import subprocess
import sys
from threading import Thread
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "watchos/Tests"))
from fixture import server  # noqa: E402

APP_ID = "com.avias8.harmonyng"
PAGES = {
    "activities": [],
    "devices": ["-devices"],
    "remotes": ["-remotes"],
    "picker": ["-picker"],
    "compact": ["-compact"],
}


def simctl(*args, timeout=240):
    return subprocess.run(["xcrun", "simctl", *args], check=True, timeout=timeout,
                          capture_output=True, text=True).stdout


def headset():
    devices = json.loads(simctl("list", "devices", "available", "-j"))["devices"]
    runtimes = sorted((key for key in devices if ".xrOS-" in key and devices[key]),
                      key=lambda key: tuple(map(int, re.findall(r"\d+", key))))
    if not runtimes:
        raise SystemExit("No visionOS simulator is installed.")
    return devices[runtimes[-1]][0]["udid"]


def main():
    app, folder = sys.argv[1], Path(sys.argv[2])
    folder.mkdir(parents=True, exist_ok=True)
    udid = headset()
    simctl("bootstatus", udid, "-b", timeout=480)
    simctl("install", udid, app)
    blank = []
    with server(18289, False) as hub:
        visits, answer = [], hub.process_request

        def counted(request, address):
            visits.append(address)
            answer(request, address)

        hub.process_request = counted
        Thread(target=hub.serve_forever, daemon=True).start()
        for name, args in PAGES.items():
            # End the last page first, so its polling is not counted for this one.
            subprocess.run(["xcrun", "simctl", "terminate", udid, APP_ID], capture_output=True, timeout=60)
            visits.clear()
            simctl("launch", udid, APP_ID, "-fixture", *args)
            time.sleep(12)
            simctl("io", udid, "screenshot", str(folder / f"{name}.png"))
            # Every page but the picker loads from the Hub, so silence means it shows an error.
            if name != "picker" and not visits:
                blank.append(name)
            print("Saved", name, flush=True)
        hub.shutdown()
    if blank:
        raise SystemExit("These pages never reached the Hub: " + ", ".join(blank))


if __name__ == "__main__":
    main()
