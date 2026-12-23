"""Drive owner Setup, recovery and backup cases from the packaged, simulated Linux UI.

Use a dedicated Xvfb display. Require the preview banner on every screen
before advancing, and check that no owner keys or backups were created.
"""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time


def x(*args):
    return subprocess.check_output(["xdotool", *map(str, args)], timeout=25, text=True).strip()


def words(text):
    return re.sub("[^a-z0-9]", "", text.lower())


def walkthrough(binary, output, case=None):
    with tempfile.TemporaryDirectory() as home:
        env = {**os.environ, "HOME": home, "XDG_STATE_HOME": home, "XDG_CONFIG_HOME": home,
               "HNG_SIMULATE": "1", "TMPDIR": home}
        env.pop("HNG_DEMO", None)
        # The text is read off the screen, so it must not depend on the desktop's theme.
        env["HNG_LOOK"] = "dark"
        if case:
            env["HNG_DEMO"] = "install-backup-" + case
        app = subprocess.Popen([binary, "--preview"], env=env)
        try:
            win = x("search", "--sync", "--onlyvisible", "--pid", app.pid, "--name", "Harmony-NG").splitlines()[0]
            x("windowsize", win, 904, 760)
            x("windowfocus", win)

            def click(a, b):
                x("mousemove", "--window", win, a, b, "click", "1")

            def expect(name, *needles, timeout=15):
                path = output / (name + ".png")
                until = time.monotonic() + timeout
                while True:
                    time.sleep(.4)
                    assert app.poll() is None, "Setup exited"
                    x("mousemove", "--window", win, 12, 24)
                    subprocess.run(["import", "-window", win, path], check=True, timeout=10)
                    page = subprocess.check_output(
                        ["tesseract", path, "stdout", "--psm", "11"], text=True, timeout=12,
                        stderr=subprocess.DEVNULL, env={**os.environ, "OMP_THREAD_LIMIT": "1"})
                    found = words(page)
                    # A whole-page pass can miss the 12px amber preview pill in the top bar, and cut a
                    # word on the bright button of the bottom bar: read those strips again, enlarged.
                    strips = []
                    if "simulatedhub" not in found:
                        strips.append(("904x80+0+0", []))
                    if not all(words(text) in found for text in needles):
                        strips += [("904x84+0+676", []),
                                   ("904x84+0+676", ["-colorspace", "gray", "-threshold", "64%", "-negate"])]
                    for area, look in strips:
                        strip = subprocess.check_output(
                            ["convert", path, "-crop", area, "+repage", "-resize", "200%", *look, "png:-"],
                            timeout=10)
                        found += words(subprocess.check_output(
                            ["tesseract", "-", "stdout", "--psm", "11"], input=strip, timeout=12,
                            stderr=subprocess.DEVNULL, env={**os.environ, "OMP_THREAD_LIMIT": "1"}).decode())
                    if "simulatedhub" in found and all(words(text) in found for text in needles):
                        return found
                    assert time.monotonic() < until, f"Missing preview or text on {name}: {needles}\n{page}"

            def click_text(name, word):
                path = output / (name + ".png")
                # Isolate the white label from the tinted diagnostic button.
                scale = 2 if word == "diagnostic" else 1
                data = (subprocess.check_output(
                    ["convert", path, "-resize", "200%", "-colorspace", "gray", "-threshold", "64%",
                     "-negate", "png:-"], timeout=10) if scale == 2 else path.read_bytes())
                tsv = subprocess.check_output(
                    ["tesseract", "-", "stdout", "--psm", "11", "tsv"], input=data, timeout=12,
                    stderr=subprocess.DEVNULL, env={**os.environ, "OMP_THREAD_LIMIT": "1"}).decode()
                target = words(word)
                for row in tsv.splitlines()[1:]:
                    cols = row.split("\t")
                    if len(cols) >= 12 and words(cols[11]) == target:
                        left, top, width, height = (int(cols[i]) for i in range(6, 10))
                        click((left + width // 2) // scale, (top + height // 2) // scale)
                        return
                raise AssertionError(f"Word {word!r} not found in {name}.png\n{tsv}")

            def primary_label(screen, label, x_pos, y_pos):
                # Mixed light and dark controls can be invisible to a whole-page
                # OCR pass. Read the bright button separately before clicking it.
                data = subprocess.check_output(
                    ["convert", output / (screen + ".png"), "-crop",
                     f"104x28+{x_pos - 52}+{y_pos - 14}", "+repage", "-resize", "250%", "png:-"], timeout=10)
                text = subprocess.check_output(["tesseract", "-", "stdout", "--psm", "7"], input=data,
                                               stderr=subprocess.DEVNULL, timeout=12)
                assert words(label) == words(text.decode()), (screen, label, text)

            def diagnostic(screen, code):
                click_text(screen, "diagnostic")
                time.sleep(.25)
                report = subprocess.check_output(
                    ["xclip", "-selection", "clipboard", "-o"], timeout=6, text=True)
                # Never print the clipboard or copy it out of this private display.
                assert re.fullmatch(r"Harmony-NG Setup [0-9.]+ / linux (x86_64|aarch64) / stock backup / "
                                    + re.escape(code), report), "Unexpected diagnostic category or data"

            if case:
                expect("selected-" + case, "Save settings from", "Start fresh")
                click(800, 718)
                if case in ("no-metadata", "no-tools", "no-cleanup"):
                    offer = "support-" + case
                    content = expect(offer, "Additional backup support", "Retry read", "Copy diagnostic")
                    primary_label(offer, "Allow once", 408, 483)
                    primary_label(offer, "Stop here", 810, 717)
                    assert "continueinstallation" not in content
                    x("key", "Return")
                    expect(offer, "Additional backup support", "Retry read")
                    diagnostic(offer, "Export(Metadata)" if case == "no-metadata" else "Export(Tools)")
                    if case == "no-tools":
                        click(810, 717)
                        expect("declined", "Hub or remote")
                        assert not list(Path(home).rglob("*.tar"))
                    else:
                        click_text(offer, "Retry")
                        expect(offer, "Additional backup support", "Copy diagnostic")
                        primary_label(offer, "Allow once", 408, 483)
                        click(408, 483)
                        if case == "no-cleanup":
                            content = expect("unconfirmed", "Installation blocked", "removal unconfirmed",
                                             "Show in folder")
                            assert "continueinstallation" not in content
                            diagnostic("unconfirmed", "VerifiedCleanupUnconfirmed")
                        else:
                            expect("helper-saved", "Preview backup verified", "removal verified",
                                   "entries", "Continue installation")
                            x("key", "Return")
                            expect("helper-saved", "Preview backup verified", "Continue installation")
                            click(805, 718)
                            expect("back-after-save", "Hub or remote")
                        archives = list(Path(home).rglob("*.tar"))
                        assert len(archives) == 1
                        archive = archives[0]
                        assert hashlib.sha256(archive.read_bytes()).hexdigest() in archive.with_suffix(".tar.sha256").read_text()
                elif case in ("truncated", "interrupted"):
                    content = expect(case, "Installation paused", "Copy diagnostic", "Stop here")
                    assert "allowonce" not in content and "continueinstallation" not in content
                    click(795, 716)
                    content = expect(case, "Installation paused")
                    assert "allowonce" not in content and "continueinstallation" not in content
                elif case == "cancel":
                    click(85, 716)
                    expect("cancelled", "Hub or remote", timeout=18)
                else:
                    method = {"builtin": "BusyBox on the Hub", "no-tar": "TAR built on this device"}[case]
                    expect(case, "Preview backup verified", method, "entries", "Show in folder")
                assert not (Path(home) / ".ssh").exists()
                assert not (Path(home) / "harmony-ng/backups").exists()
                print(f"Passed offline package case {case}", flush=True)
                return

            expect("start", "Hub or remote", "Check USB connection")
            click(609, 359)
            expect("touchscreen", "Set up a touchscreen remote", "charging dock")
            click(797, 718)
            expect("convert", "Convert your Harmony Ultimate", "Logitech USB mode")
            click(797, 718)
            expect("update", "Install Harmony-NG on your Ultimate", "save and verify a backup")
            click(797, 718)
            expect("complete", "Harmony Ultimate is ready")
            click(94, 719)
            expect("back", "Hub or remote")
            click(430, 359)
            expect("connected", "right Hub", "Logitech firmware")
            click(800, 718)
            expect("wifi", "Your Hub is on")
            click(800, 718)
            expect("review", "Keep my devices", "Start fresh", "Back up settings", "Check a remote")
            # With no import decision the installer must remain on review.
            click(805, 718)
            expect("blocked", "What would you like to bring over", "Back up settings")
            click_text("blocked", "fresh")
            click(805, 718)
            expect("backup", "Preview backup verified", "Continue installation", "Stop here", timeout=20)
            click_text("backup", "Continue")
            expect("installing", "Installing Harmony-NG")
            expect("account", "Secure your Hub", "Skip for now", timeout=75)
            click_text("account", "Skip")
            expect("matter", "Connect your home")
            click(90, 718)
            expect("plugins", "Add plugins")
            click(90, 718)
            expect("done", "Your Hub runs Harmony-NG", "You can add devices in Plugins", "Check your remotes")
            assert not (Path(home) / ".ssh").exists()
            assert not (Path(home) / "harmony-ng/backups").exists()
            print("Simulated touchscreen and stock Hub UI checks passed")
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=12)


if __name__ == "__main__":
    assert os.environ.get("HNG_ISOLATED_DISPLAY") == "1", "Use a dedicated test display"
    target = Path(sys.argv[2])
    target.mkdir(parents=True, exist_ok=True)
    binary = Path(sys.argv[1]).resolve()
    if not sys.argv[3:]:
        walkthrough(binary, target)
    for case in sys.argv[3:] or ("builtin", "no-tar", "truncated", "interrupted"):
        walkthrough(binary, target, case)
