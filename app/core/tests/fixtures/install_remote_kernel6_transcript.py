#!/usr/bin/env python3
"""Records what tools/install_remote_kernel6.py sends to a screen remote and what the remote
answers, for the Rust port (app/core/src/remote/system.rs) to send the same, command for command.

    python app/core/tests/fixtures/install_remote_kernel6_transcript.py > app/core/tests/fixtures/install_remote_kernel6_transcript.json

The tool's main() runs (with --yes) against the fake remote of tests/test_install_remote_kernel6.py,
from a folder in the release bundle's layout (kernel6/, bin/, factory_reset.sh: Setup's
"Remote files"). Each case is the files of that folder and a log of what goes over SSH, with the
answers, so the Rust test replays the answers and compares the commands:

    ["run", command, stdout, exit status]
    ["send", command, md5 of the input, its length]   (cat > file; a run of md5sum follows)
    ["read", command, output as hex]                   (cat file; a run of md5sum follows)
    ["reconnect", reachable]                           (after the restart, a new SSH session)
    ["restart"]                                        (the fake remote boots the new system here)
    ["error", first line of the message]               (the tool stopped)
    ["done", backup made]

The backup folder's date is written as <date>. Run it again, and commit the JSON, whenever
tools/install_remote_kernel6.py changes what it sends.
"""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import pathlib
import re
import sys
import tempfile
from unittest import mock

REPO = pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0, str(REPO / "tools"))
sys.path.insert(0, str(REPO / "tests"))
import install_remote_kernel6 as irk  # noqa: E402
from test_install_remote_kernel6 import FakeRemote, uimage  # noqa: E402

STOCK_REL = "2.6.37-ge384483"
HARMONY_REL = "6.18.65-harmony"
STOCK_KERNEL = uimage("Linux-" + STOCK_REL, b"s" * 300)
NEW_KERNEL = uimage("Linux-6.18.65-harmony", b"n" * 500)
ROOTFS = b"hsqs" + b"r" * 700
ED25519 = b"ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI" + b"A" * 43 + b" owner\n"
LOOP = "/sys/class/block/loop*/loop/backing_file"
# name, node, size: the Juniper board's UBI volumes (sizes made small)
VOLUMES = [("kernel", "ubi0_0", 1024), ("kernel2", "ubi0_1", 1024), ("rootfs", "ubi0_2", 512),
           ("mfg", "ubi0_3", 256), ("data", "ubi0_4", 512), ("log", "ubi0_5", 256)]
MOUNTS = "ubi0:rootfs / ubifs ro 0 0\nubi0:data /mnt/data ubifs rw 0 0\nubi0:log /var/log ubifs rw 0 0\n"
# the bundle's files (the same names Setup's "Remote files" has)
BUNDLE = {
    "kernel6/harmony-remote.uImage": NEW_KERNEL,
    "kernel6/harmony-remote-rootfs.sqfs": ROOTFS,
    "kernel6/init": b"#!/bin/sh\r\n# init\r\nexec /sbin/init\r\n",
    "kernel6/usb_gadget.sh": b"#!/bin/sh\r\n# usb_gadget\r\n",
    "bin/busybox": b"\x7fELF busybox",
    "bin/dropbearmulti_musl": b"\x7fELF dropbearmulti",
    "bin/remote_ui": b"\x7fELF static remote_ui",
    "factory_reset.sh": b"#!/bin/sh\r\n# reset\r\n",
}


def volume(name: str, size: int) -> bytes:
    if name == "kernel":
        return STOCK_KERNEL + b"\xff" * (size - len(STOCK_KERNEL))
    return (name.encode() * size)[:size]


class Recorder(FakeRemote):
    """The fake remote, logged at the SSH level as install_kernel6.Hub talks to it."""

    def __init__(self, files, release, kept_stock=False):
        super().__init__(files, release=release, mounts=MOUNTS)
        self.ssh_log: list[list] = []
        self.k6_on_stock = release.startswith("2.6.37")

    def answer(self, cmd: str) -> str:
        if cmd == irk.VOLUMES_CMD:
            return "".join(f"{node} {name} {size} 253:{i + 1}\n" for i, (name, node, size) in enumerate(VOLUMES))
        return super().run(cmd)

    def run(self, cmd: str, check: bool = True, timeout: int = 600) -> str:
        out = self.answer(cmd)
        self.ssh_log.append(["run", cmd, out, 0])
        if "reboot'" in cmd:
            self.boot()
        return out

    def push(self, local, remote: str) -> None:
        data = local if isinstance(local, bytes) else local.read_bytes()
        self.ssh_log.append(["send", f"cat > '{remote}'", hashlib.md5(data).hexdigest(), len(data)])
        self.files[remote] = data
        self.executable.discard(remote)
        self.pushed.append(remote)
        if self.run(f"md5sum '{remote}'").split()[0] != hashlib.md5(data).hexdigest():
            raise SystemExit(f"Error: {remote} on the remote does not match the local file")

    def pull(self, remote: str, local: pathlib.Path) -> None:
        data = self.files[remote]
        self.ssh_log.append(["read", f"cat '{remote}'", data.hex()])
        local.write_bytes(data)
        if self.run(f"md5sum '{remote}'").split()[0] != irk.md5_file(local):
            raise SystemExit(f"Error: the copy of {remote} does not match the remote")

    def reachable(self) -> bool:
        self.ssh_log.append(["reconnect", True])
        return True

    def boot(self) -> None:
        """What /kernel6/init does at the restart: the data volume's kernel6/ at /mnt/data/kernel6,
        a staged image promoted (the previous one kept as .old) and marked unconfirmed."""
        self.ssh_log.append(["restart"])
        if self.k6_on_stock:
            for path in [p for p in self.files if p.startswith("/kernel6/")]:
                self.files["/mnt/data" + path] = self.files.pop(path)
        k6 = "/mnt/data/kernel6"
        if f"{k6}/rootfs.sqfs.new" in self.files:
            if f"{k6}/rootfs.sqfs" in self.files:
                self.files[f"{k6}/rootfs.sqfs.old"] = self.files.pop(f"{k6}/rootfs.sqfs")
            self.files[f"{k6}/rootfs.sqfs"] = self.files.pop(f"{k6}/rootfs.sqfs.new")
            self.files[f"{k6}/rootfs.unconfirmed"] = b""
        self.files[LOOP] = b"/kernel6/rootfs.sqfs\n"
        self.release = HARMONY_REL


def remote(case: str) -> Recorder:
    files = {f"/dev/{node}": volume(name, size) for name, node, size in VOLUMES}
    files.update({irk.AUTHORIZED_KEYS: ED25519, "/data/init.sh": b"[ -f /data/factory_reset_pending ]"})
    if case.startswith("stock"):
        r = Recorder(files, STOCK_REL)
        if case == "stock-rerun":
            # a run cut at the kernel write: the stock kernel kept, the "kernel" volume cut
            r.files.update({"/kernel6/stock.uImage": STOCK_KERNEL,
                            "/kernel6/stock.uImage.md5": hashlib.md5(STOCK_KERNEL).hexdigest().encode(),
                            "/kernel6/stock.release": STOCK_REL.encode(),
                            "/dev/ubi0_0": b"cut" * 10, "/dev/ubi0_1": STOCK_KERNEL})
        if case == "stock-rsa":
            r.files[irk.AUTHORIZED_KEYS] = b"ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABAQ owner\n"
        if case == "stock-old-init":
            r.files["/data/init.sh"] = b"#!/bin/sh\n"
        return r
    k6 = "/mnt/data/kernel6"
    r = Recorder(files, HARMONY_REL)
    r.files.update({LOOP: b"/kernel6/rootfs.sqfs\n", f"{k6}/rootfs.sqfs": b"hsqs older image",
                    f"{k6}/stock.uImage": STOCK_KERNEL,
                    f"{k6}/stock.uImage.md5": hashlib.md5(STOCK_KERNEL).hexdigest().encode(),
                    f"{k6}/stock.release": STOCK_REL.encode(), "/dev/ubi0_1": STOCK_KERNEL})
    if case == "update-current":
        # the image is this one already, and kernel6/ has the support files
        r.files[f"{k6}/rootfs.sqfs"] = ROOTFS
        r.files["/dev/ubi0_1"] = b"kernel2 differs"
    if case == "update-shared-ui":
        r.files["/data/remote_ui"] = b"\x7fELF..../lib/ld-uClibc.so.0\0"
    if case == "update-fell-back":
        r.files[LOOP] = b"/kernel6/rootfs.sqfs.old\n"
        r.files[f"{k6}/rootfs.sqfs"] = ROOTFS
    return r


CASES = ["stock", "stock-rerun", "stock-rsa", "stock-old-init", "update", "update-current",
         "update-shared-ui", "update-fell-back"]


def transcript(case: str) -> dict:
    with tempfile.TemporaryDirectory() as tmp:
        d = pathlib.Path(tmp)
        for name, data in BUNDLE.items():
            (d / name).parent.mkdir(parents=True, exist_ok=True)
            (d / name).write_bytes(data)
        (d / "tools").mkdir()
        r = remote(case)
        backups = d / "backups"
        with mock.patch.object(irk, "HERE", d / "tools"), mock.patch.object(irk, "Remote", lambda *a: r), \
                mock.patch.object(irk, "find_key", lambda k: None), \
                mock.patch.object(irk, "backup_folder", lambda: backups), \
                mock.patch.object(irk.ssh_hostkeys, "require_known_hosts", lambda: None), \
                mock.patch.object(irk.time, "sleep", lambda s: None), \
                mock.patch.object(sys, "argv", ["install_remote_kernel6.py", "--yes"]), \
                contextlib.redirect_stdout(io.StringIO()):
            try:
                irk.main()
                r.ssh_log.append(["done", backups.is_dir() and any(backups.iterdir())])
            except SystemExit as e:
                r.ssh_log.append(["error", str(e.code).splitlines()[0]])
    log = [[re.sub(r"remote-\d{8}-\d{6}", "remote-<date>", x) if isinstance(x, str) else x for x in entry]
           for entry in r.ssh_log]
    return {"log": log}


if __name__ == "__main__":
    result = {"bundle": {name: data.hex() for name, data in BUNDLE.items()}}
    for case in CASES:
        result[case] = transcript(case)
    json.dump(result, sys.stdout, indent=1)
    sys.stdout.write("\n")
