#!/usr/bin/env python3
"""Records what tools/install_kernel6.py sends to a stock Hub during the switch, for the Rust port
(app/core/src/hub/system.rs) to send the same, command for command.

    python app/core/tests/fixtures/install_kernel6_transcript.py > app/core/tests/fixtures/install_kernel6_transcript.json

The fake Hub answers as the one in system.rs's tests does (same rules, same numbers): run it
again, and commit the JSON, whenever tools/install_kernel6.py changes what it sends. Each entry
is what goes over SSH: ["run", command], ["send", command, bytes] (input on stdin) or
["read", command] (output saved here). The backup folder's date is written as <date>.
"""

from __future__ import annotations

import hashlib
import json
import pathlib
import re
import sys
import tempfile

REPO = pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0, str(REPO / "tools"))
import install_kernel6 as k  # noqa: E402

KB = 1024
# the files, the same in the Rust test (system.rs, tests::files)
FLASH = b"\x27\x05\x19\x56" + bytes(1996)
ROOTFS = b"hsqs" + bytes(3_760_124)
HUB_UTIL = b"\x7fELF\x01\x02\x01" + bytes(11) + b"\x00\x08" + bytes(44)
BUSYBOX = b"\x7fELF\x01\x02\x01" + bytes(11) + b"\x00\x08" + bytes(1_138_120)
SCRIPTS = {s: f"#!/bin/sh\r\n# {s}\r\nexit 0\r\n".encode() for s in k.RESCUE_SCRIPTS}
MTD = {"kernel": "mtd1", "kernel2": "mtd2", "root": "mtd3", "mfg": "mtd4", "data": "mtd5", "cache": "mtd6"}


def partition(name: str) -> bytes:
    return name.encode() * 1000


class FakeHub(k.Hub):
    """A stock Hub just rooted. tight: the data partition is short of room (3000 KB free; each
    file a deploy puts back frees 1500 KB), else roomy (20000 KB free)."""

    def __init__(self, tight: bool):
        super().__init__("10.0.0.9", None)
        self.tight = tight
        self.sent: dict[str, bytes] = {}
        self.removed = 0
        self.log: list[list] = []

    def free(self) -> int:
        free = (3000 + 1500 * self.removed) if self.tight else 20000
        for path, data in self.sent.items():
            if path.startswith("/cache-import/"):
                free -= len(data) // KB
        return free

    def run(self, remote: str, check: bool = True, timeout: int = 600) -> str:
        self.log.append(["run", remote])
        return answer(self, remote)

    def push(self, local, remote: str) -> None:
        data = local if isinstance(local, bytes) else local.read_bytes()
        self.log.append(["send", f"cat > '{remote}'", len(data)])
        self.sent[remote] = data
        if self.run(f"md5sum '{remote}'").split()[0] != hashlib.md5(data).hexdigest():
            raise SystemExit(f"Error: {remote} does not match")

    def pull(self, remote: str, local: pathlib.Path) -> None:
        self.log.append(["read", f"cat '{remote}'"])
        local.write_bytes(partition(next(n for n, m in MTD.items() if remote == f"/dev/{m}")))
        if self.run(f"md5sum '{remote}'").split()[0] != k.md5_file(local):
            raise SystemExit("Error: the copy does not match")


def answer(hub: FakeHub, cmd: str) -> str:
    """The fake Hub's answers; system.rs's FakeHub::answer has the same rules."""
    if cmd == "uname -r":
        return "2.6.31\n"
    if cmd == "cat /proc/mtd":
        return "dev:    size   erasesize  name\n" + "".join(
            f'{m}: 00100000 00010000 "{n}"\n' for n, m in MTD.items())
    if cmd.startswith("ps | grep -c"):
        return "0\n"
    if cmd.startswith("ls /lib/firmware/csr8811"):
        return "ok\n"
    m = re.fullmatch(r"grep '\"(\w+)\"' /proc/mtd \| cut -d: -f1", cmd)
    if m:
        return MTD[m.group(1)] + "\n"
    m = re.match(r"md5sum '([^']+)'", cmd)
    if m:
        path = m.group(1)
        if path in hub.sent:
            return f"{hashlib.md5(hub.sent[path]).hexdigest()}  {path}\n"
        dev = next((n for n, mm in MTD.items() if path == f"/dev/{mm}"), None)
        if dev:
            return f"{hashlib.md5(partition(dev)).hexdigest()}  {path}\n"
        return ""
    if cmd.startswith("for f in '/cache-import/kernel6/rootfs.sqfs.new'"):
        return "0\n"
    if cmd.startswith("(/cache/bin/busybox df -k"):
        return f"{hub.free()}\n"
    if cmd.startswith("walk() {"):
        return "3000\n" if hub.tight else "500\n"
    if cmd.startswith("rm -rf '/data/harmony/www'") or cmd.startswith("rm -rf '/data/harmony/icons.tar.gz'") \
            or cmd.startswith("rm -rf '/data/harmony/remote_ui.ota.gz'"):
        hub.removed += 1
        return ""
    if cmd.startswith("chmod 755 /tmp/k6_hub_util; killall"):
        return "flash-image: wrote 2000 bytes\nrc=0\n"
    return ""


def transcript(tight: bool) -> list[list]:
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        files = tmp / "kernel6"
        (files / "static").mkdir(parents=True)
        (files / "harmony-hub-flash.uImage").write_bytes(FLASH)
        (files / "harmony-hub-rootfs.sqfs").write_bytes(ROOTFS)
        (files / "static" / "hub_util").write_bytes(HUB_UTIL)
        for name, data in SCRIPTS.items():
            (files / name).write_bytes(data)
        hub = FakeHub(tight)
        inst = k.Installer(hub, files, files, None, tmp / "backups")
        inst.rescue_bb = tmp / "busybox"
        inst.rescue_bb.write_bytes(BUSYBOX)
        # main(): what the Hub runs, an update running, then the switch
        assert k.detect_mode(hub.run("uname -r"), hub.run("cat /proc/mtd")) == k.STOCK
        inst.refuse_during_update()
        inst.from_stock()
    log = hub.log + [["busybox_later", inst.busybox_later]]
    out = []
    for entry in log:
        entry = [re.sub(r"10\.0\.0\.9-\d{8}-\d{6}", "10.0.0.9-<date>", str(x)) if isinstance(x, str) else x
                 for x in entry]
        out.append(entry)
    return out


if __name__ == "__main__":
    import contextlib
    import io
    with contextlib.redirect_stdout(io.StringIO()):
        result = {"roomy": transcript(False), "tight": transcript(True)}
    json.dump(result, sys.stdout, indent=1)
    sys.stdout.write("\n")
