"""Walk the Companion Lab APK through its main screens on an emulator and keep a capture of each.

Build it with companion.sh --lab. The app talks to the simulated Hub in hub.py over
adb reverse, never to a real one. The screen size changes for each layout and is put
back at the end, so use an emulator rather than a phone someone relies on.
"""
from argparse import ArgumentParser
from http.client import HTTPConnection
from http.server import ThreadingHTTPServer
from pathlib import Path
import os
import re
import subprocess
import threading
import time
import xml.etree.ElementTree as ET

import hub

PACKAGE = "io.github.avias8.harmonyng.companion.lab"
ACTIVITY = PACKAGE + "/io.github.avias8.harmonyng.android.HarmonyActivity"
PORT = 18189
# Name, pixels, density.
SCREENS = {
    "phone": ("1080x2400", 420),
    "phone-wide": ("2400x1080", 420),
    "fold": ("2208x1840", 420),
    "tablet": ("2560x1600", 320),
    "tablet-tall": ("1600x2560", 320),
}


class Device:
    def __init__(self, serial, dest):
        sdk = Path(os.environ.get("ANDROID_HOME", "")) / "platform-tools/adb"
        self.adb = [str(sdk) if sdk.is_file() else "adb", "-s", serial]
        self.dest = dest

    def run(self, *args, **kw):
        return subprocess.run(self.adb + list(args), check=True, capture_output=True, timeout=60, **kw).stdout

    def shell(self, command):
        return self.run("shell", command).decode(errors="replace")

    def nodes(self):
        """The controls Android can see, as (label, class, centre)."""
        text = self.shell("uiautomator dump /sdcard/tour.xml >/dev/null 2>&1; cat /sdcard/tour.xml; rm -f /sdcard/tour.xml")
        try:
            tree = ET.fromstring(text[text.index("<?xml"):])
        except (ValueError, ET.ParseError):
            return []
        found = []
        for node in tree.iter("node"):
            box = [int(n) for n in re.findall(r"-?\d+", node.get("bounds", ""))]
            label = node.get("content-desc") or node.get("text") or ""
            if len(box) == 4 and box[2] > box[0] and box[3] > box[1]:
                found.append((label, node.get("class"), ((box[0] + box[2]) // 2, (box[1] + box[3]) // 2)))
        return found

    def find(self, label, timeout=25):
        end = time.monotonic() + timeout
        seen = []
        while time.monotonic() < end:
            seen = self.nodes()
            for name, _, centre in seen:
                # A Hub's card reads its name, then its state.
                if name == label or name.startswith(label + ","):
                    return centre
            time.sleep(.4)
        self.shot("missing")
        raise AssertionError(f"No {label!r} on screen. Saw {[n for n, _, _ in seen if n]}")

    def press(self, label, pause=1.2):
        x, y = self.find(label)
        size, density = SCREENS[self.layout]
        width, height = map(int, size.split("x"))
        # Pages run on behind the navigation bar, which would take the tap.
        if y > height - 60 * density / 160:
            self.shell(f"input swipe {width // 4} {height // 2} {width // 4} {height // 5} 300")
            time.sleep(1)
            x, y = self.find(label)
        self.shell(f"input tap {x} {y}")
        time.sleep(pause)

    def settle(self):
        """Emulators draw the opening of a sheet slowly."""
        time.sleep(1.5)

    def back(self):
        self.shell("input keyevent KEYCODE_BACK")
        time.sleep(1)

    def shot(self, name):
        (self.dest / f"{self.layout}-{name}.png").write_bytes(self.run("exec-out", "screencap", "-p"))
        # What TalkBack can reach there, for a look at missing and unclear names.
        with (self.dest / "names.txt").open("a", encoding="utf-8") as names:
            names.write(f"== {self.layout}-{name}\n")
            names.writelines(f"{kind.rpartition('.')[2]}: {label}\n" for label, kind, _ in self.nodes() if label)

    def stays_lit(self):
        """Whether the app's window keeps the screen from turning off."""
        windows = self.shell("dumpsys window windows").split("Window #")
        return any("KEEP_SCREEN_ON" in w for w in windows if ACTIVITY in w.split("\n", 1)[0])

    def screen(self, layout):
        self.layout = layout
        size, density = SCREENS[layout]
        self.shell(f"am force-stop {PACKAGE}")
        # The panel's own size is portrait. Android turns a wide override by itself.
        self.shell(f"wm size {size}; wm density {density}")
        time.sleep(3)

    def launch(self):
        self.shell(f"am start -W -n {ACTIVITY}")
        time.sleep(1.5)

    def type(self, label, text, capture=None):
        self.press(label)
        self.find("Done")
        time.sleep(1.5)
        if capture:
            self.shot(capture)
        self.shell("input keycombination KEYCODE_CTRL_LEFT KEYCODE_A")
        self.shell(f"input text {text}")
        self.press("Done")


def fixture(action):
    http = HTTPConnection("127.0.0.1", PORT, timeout=4)
    http.request("GET", "/api/test/" + action)
    assert http.getresponse().status == 200, action
    http.close()


def sign_in(device):
    device.shell(f"pm clear {PACKAGE}")
    device.launch()
    device.find("Living Room")
    device.shot("hubs")
    device.press("Help")
    device.shot("help")
    device.back()
    device.press("Living Room")
    device.find("Password")
    device.shot("sign-in")
    device.type("Username", "alex", "typing")
    device.type("Password", "demo")
    device.shot("signed-details")
    device.press("Sign in and remember")
    device.find("Activities")
    (device.dest / "windows.txt").write_text(device.shell("dumpsys window windows"), encoding="utf-8")
    subprocess.run(device.adb + ["emu", "screenrecord", "screenshot", str(device.dest)], check=False, timeout=30)
    # The password's window is kept out of captures. Android 15's emulator then leaves the
    # app's later ones black, until it opens again.
    device.screen(device.layout)
    device.launch()
    device.press("Living Room", 2)


def phone(device):
    sign_in(device)
    device.shot("home")
    # The activities: a small tile brings its card to the middle, and a swipe the one before it.
    device.press("Show Movie night")
    device.find("Movie night")
    device.shot("carousel")
    device.shell("input swipe 250 1200 850 1200 400")
    device.find("Apple TV")
    device.press("Devices")
    device.shot("home-devices")
    device.press("Remotes", 2)
    device.shot("remotes")
    device.back()
    device.press("Activities")
    device.press("Hub details")
    device.shot("hub")
    device.back()
    device.press("Apple TV")
    device.find("OK")
    device.shot("remote")
    device.press("More commands")
    device.settle()
    device.shot("more")
    device.back()
    device.press("Touchpad")
    device.shot("touchpad")
    device.press("Buttons")
    device.press("Favorites")
    device.shot("favorites")
    device.press("Devices")
    device.shot("devices")
    device.press("Living Room TV")
    device.shot("device")


def library(device):
    """The screens where devices are added and handsets are mapped."""
    device.launch()
    device.press("Living Room", 2)
    device.find("Activities")
    device.press("Devices")
    device.shell("input swipe 540 1800 540 600 300")
    device.settle()
    device.press("Add or manage devices")
    device.find("Find infrared device")
    device.shot("library")
    device.press("Find infrared device", 6)
    device.shot("brands")
    device.press("Samsung", 6)
    device.shot("models")
    device.back()
    time.sleep(4)
    device.back()
    device.press("Network plugins")
    device.shot("plugins")
    device.back()
    device.press("Remotes")
    device.shot("library-remotes")
    device.shell("input swipe 540 1800 540 900 300")
    device.settle()
    device.press("Map buttons for PS3 Blu-ray remote", 2)
    device.shot("map")
    device.press("Assign")
    device.shot("assign")


def full_screen(device):
    """What plays over a whole tablet: awake, at rest, with a cover, and the clock when nothing does."""
    device.find("Turn off")
    time.sleep(2)
    device.shot("playing")
    assert device.stays_lit(), "The screen may turn off while something plays"
    device.find("Show controls", 40)
    # It fades by frames, of which an emulator draws few.
    time.sleep(16)
    device.shot("resting")
    device.press("Show controls")
    if device.layout == "tablet":
        # A look only: the catalogues may not answer.
        device.press("Show covers", 8)
        device.shot("cover")
        playing = hub.model.routes["now-playing"]
        hub.model.routes["now-playing"] = {"state": "stopped"}
        time.sleep(3)
        device.shot("clock")
        hub.model.routes["now-playing"] = playing
        time.sleep(2)
    # Awake again for Back, whatever the captures took.
    device.back()
    device.find("Activities")
    assert not device.stays_lit(), "The screen stays on after leaving the full screen"
    device.press("Show full screen")
    device.press("Remote")


def wide(device):
    device.launch()
    device.press("Living Room", 2)
    if device.layout != "phone-wide":
        full_screen(device)
    device.find("Activities")
    device.shot("home")
    if device.layout == "phone-wide":
        device.press("Apple TV")
    else:
        # The activities open over the remote, and Back returns to it.
        device.press("Home")
        device.find("Show Movie night")
        device.shot("carousel")
        device.back()
    device.find("OK")
    if device.layout == "phone-wide":
        device.shot("remote")
    device.press("More commands")
    device.settle()
    device.shot("more")
    device.back()


def comfort(device):
    """Larger text, also when it changes under a running app, and animations turned off."""
    device.shell("settings put system font_scale 1.3; settings put global animator_duration_scale 0")
    device.launch()
    device.press("Living Room", 2)
    device.find("Activities")
    device.shot("large-home")
    device.press("Apple TV")
    device.find("OK")
    device.shot("large-remote")
    device.press("More commands", .3)
    device.shot("large-more")
    device.back()
    device.shell("settings put system font_scale 1.0")
    time.sleep(3)
    device.find("OK")
    device.press("Devices")
    device.find("Living Room TV")
    device.shell("settings put global animator_duration_scale 1")


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--dest", type=Path, required=True)
    args = parser.parse_args()
    args.dest.mkdir(parents=True, exist_ok=True)
    device = Device(args.serial, args.dest)
    with ThreadingHTTPServer(("127.0.0.1", PORT), hub.AndroidHub) as service:
        threading.Thread(target=service.serve_forever, daemon=True).start()
        device.run("reverse", f"tcp:{PORT}", f"tcp:{PORT}")
        try:
            fixture("issue")
            # Android explains once how to leave a full screen, over everything else.
            device.shell("settings put secure immersive_mode_confirmations confirmed")
            failures = []
            visits = [("phone", phone), ("phone", library)]
            visits += [(layout, wide) for layout in SCREENS if layout != "phone"]
            visits.append(("phone", comfort))
            for layout, visit in visits:
                device.screen(layout)
                try:
                    visit(device)
                except (AssertionError, subprocess.SubprocessError) as e:
                    # The other layouts are still worth a look.
                    failures.append(f"{layout} {visit.__name__}: {e}")
            assert not failures, "\n".join(failures)
            crash = device.shell("logcat -d -b crash")
            assert PACKAGE not in crash, crash[-3000:]
        finally:
            for name, log in (("logcat", "-t 6000"), ("crash", "-b crash")):
                (args.dest / f"{name}.txt").write_text(device.shell("logcat -d " + log), encoding="utf-8")
            device.shell(f"am force-stop {PACKAGE}; wm size reset; wm density reset; "
                         "settings delete secure immersive_mode_confirmations; "
                         "settings put system font_scale 1.0; settings put global animator_duration_scale 1")
            device.run("reverse", "--remove", f"tcp:{PORT}")
            service.shutdown()
    print(f"{len(list(args.dest.glob('*.png')))} captures in {args.dest}")


if __name__ == "__main__":
    main()
