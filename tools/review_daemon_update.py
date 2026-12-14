#!/usr/bin/env python3
"""Windows engineering preflight for one pinned v4 daemon pair. No OTA or migrations."""
import argparse
import hashlib
import hmac
import ipaddress
import re
import shlex
import subprocess
import sys
import tarfile
import time
import zipfile
from pathlib import Path

import backup_hub as backup

OLD = "cd854e2a4b7078ea24a8256035ecc9eec25ef577afa27a2ed363d1e423fd20f1"
NEW = "8e24318a4aa1f6a45ff7e2e9d1596a8772be3e031294548e0e826e6fbe098a22"
PACKAGE = "2c23718f4aed2c3871f8437cc839305d0986f53b8d67ce710f015bf6c4a70f3a"
INIT = "f14505096de4accb1b82120b2d80503122d36a2e5aeb6a3a32900f0951e124d9"
LIBS = {
    "/lib/ld-uClibc-1.0.24.so": "0079d6aac3f37f4eff2f54e86f2f731d95796657e480c26871f935ebf61598a0",
    "/lib/libuClibc-1.0.24.so": "e9bb047564a9647e953e7ada21fbb9e90f34a49b39d244751b40ce314f06f744",
}
DAEMON = "data/harmony/bin/hub_daemon"
CONFIG = ["data/harmony/config/" + n + ".json"
          for n in ("users", "tokens", "devices", "activities", "settings")]
VERSION = {OLD: "4.0.2", NEW: "4.0.3"}
READ_ID = """part=$(grep '"mfg"' /proc/mtd | cut -d: -f1)
case "$part" in mtd[0-9]|mtd[0-9][0-9]) ;; *) exit 1 ;; esac
dd if="/dev/$part" bs=4096 skip=9 count=1 2>/dev/null | dd bs=1 count=43 2>/dev/null"""


class Stop(Exception):
    pass


def require(ok, message):
    if not ok:
        raise Stop(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def payload(package):
    import io
    data = package.read_bytes()
    require(digest(data) == PACKAGE, "Unrecognized RC archive")
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        image = z.read("bin/hub_daemon")
    require(len(image) == 810380 and digest(image) == NEW, "RC digest mismatch")
    return image


class Owner:
    def __init__(self, opts):
        address = ipaddress.IPv4Address(opts.address)
        require(any(address in ipaddress.IPv4Network(net) for net in
                    ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")), "LAN only")
        self.address = str(address)
        self.guard = opts.guard.resolve(strict=True)
        self.directory = opts.recovery.resolve(strict=True)
        require("onedrive" not in str(self.directory).lower(), "Use private local storage")
        with (self.directory / "mfg.bin").open("rb") as f:
            f.seek(0x9000)
            self.record = f.read(43)
        require(self.record.startswith(b"harmony!\0\0\0\x06unitid\0\0\0\x15")
                and re.fullmatch(rb"\d{14}-\d{6}", self.record[22:]), "Invalid unit record")
        self.ssh = ["ssh.exe", "-T", "-F", "none", "-o", "BatchMode=yes",
                    "-o", "IdentitiesOnly=yes", "-o", "IdentityAgent=none",
                    "-o", "StrictHostKeyChecking=yes", "-o", "UpdateHostKeys=no",
                    "-o", "UserKnownHostsFile=" + str(opts.hosts.resolve(strict=True)),
                    "-o", "GlobalKnownHostsFile=none", "-o", "ConnectTimeout=6",
                    "-o", "ServerAliveInterval=5", "-o", "ServerAliveCountMax=3",
                    "-o", "ClearAllForwardings=yes", "-o", "ForwardAgent=no",
                    "-i", str(opts.key.resolve(strict=True)), "root@" + self.address]

    def query(self, script):
        p = subprocess.run(self.ssh + [script], stdin=subprocess.DEVNULL,
                           capture_output=True, timeout=12)
        require(p.returncode == 0, "Owner connection or runtime check failed")
        return p.stdout

    def verify_unit(self):
        require(hmac.compare_digest(self.query(READ_ID), self.record), "Hub mismatch")

    def login(self, expected):
        p = subprocess.run([self.guard, self.address, self.directory, VERSION[expected]],
                           capture_output=True, timeout=16)
        require(p.returncode == 0 and p.stdout.strip() == b"verified",
                "Remembered admin, identity, version, policy or idle check failed")

    def state(self, expected):
        script = """set -e
[ "$(uname -m)" = mips ]
[ "$(uname -r)" = 6.18.65-harmony ]
[ "$(cat /etc/harmony/platform)" = v4 ]
set -- $(pidof hub_daemon)
[ "$#" = 1 ]
p=$1
[ "$(readlink /proc/$p/exe)" = /data/harmony/bin/hub_daemon ]
[ "$(awk '/^PPid:/ {print $2}' /proc/$p/status)" = "$(cat /tmp/harmony_supervisors.pid)" ]
[ ! -e /tmp/harmony_stop ] && [ ! -e /tmp/hub_updating.flag ] || exit 1
"""
        for lib in LIBS:
            script += f'grep -qF "{lib}" "/proc/$p/maps"\n'
        files = ["data/harmony/init.sh", "proc/$p/exe", DAEMON] + CONFIG
        result = self.query(script + "sha256sum " + " ".join(LIBS) + " " +
                            " ".join("/" + name for name in files))
        hashes = [line.split()[0].decode("ascii") for line in result.splitlines()]
        require(len(hashes) == len(files) + len(LIBS)
                and all(re.fullmatch("[a-f0-9]{64}", h) for h in hashes)
                and hashes[:-len(CONFIG)] == [*LIBS.values(), INIT, expected, expected],
                "Wrong runtime, supervisor or daemon")
        return dict(zip(CONFIG, hashes[-len(CONFIG):]))

    def archive(self, config, expected):
        tag = backup.hub_mac(backup.ssh_run(self.ssh))
        require(tag and re.fullmatch("[a-fA-F0-9]{12}", tag), "Missing backup tag")
        archives = self.directory.parent.glob("hub_backup_" + tag + "_*.tar")
        path = max(archives, key=lambda x: x.stat().st_mtime, default=None)
        require(path and not path.is_symlink() and 0 <= time.time()-path.stat().st_mtime < 1800
                and backup.tar_is_complete(path), "Need a fresh local backup")
        with tarfile.open(path, "r:") as tf:
            by_name = {i.name.lstrip("/"): i for i in tf.getmembers()}
            for name, wanted in {DAEMON: expected, **config}.items():
                member = by_name.get(name)
                require(member and member.isfile(), "Incomplete recovery archive")
                with tf.extractfile(member) as stream:
                    require(hashlib.file_digest(stream, "sha256").hexdigest() == wanted,
                            "Backup differs from live state")
            return tf.extractfile(by_name[DAEMON]).read()

    def confirm(self, expected, config):
        self.verify_unit()
        self.login(expected)
        require(self.state(expected) == config, "Account or configuration drift")

    def stable(self, expected, config):
        # Two independent samples, within the worker's 90 second decision window.
        start = time.monotonic()
        time.sleep(3)
        for i in range(3):
            try:
                self.confirm(expected, config)
                break
            except (Stop, subprocess.TimeoutExpired):
                if i == 2 or time.monotonic() - start > 22:
                    raise
                time.sleep(3)
        time.sleep(6)
        require(time.monotonic() - start < 48, "Confirmation deadline")
        self.confirm(expected, config)
        require(time.monotonic() - start < 82, "Confirmation deadline")


def transaction(command, image, before, after):
    # Remote timeouts and EOF both abort. Never retry an ambiguous switch.
    p = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.DEVNULL)

    def send(data):
        p.stdin.write(data)
        p.stdin.flush()

    def expect(message):
        require(p.stdout.readline(64).strip() == message, "Worker state not confirmed")

    try:
        send(image)
        expect(b"STAGED")
        print("Staged and verified. Rechecking original service.", flush=True)
        before()
        send(b"SWITCH\n")
        expect(b"VERIFY")
        print("Supervisor started replacement. Verifying saved access and state.", flush=True)
        after()
        send(b"COMMIT\n")
        expect(b"COMMITTED")
        require(p.wait(timeout=20) == 0, "Unconfirmed cleanup")
    finally:
        try:
            p.stdin.close()
        except OSError:
            pass
        p.wait(timeout=190)
        p.stdout.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("address")
    for option in ("recovery", "key", "hosts", "guard", "package"):
        parser.add_argument("--" + option, type=Path, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--apply", action="store_true")
    mode.add_argument("--revert", type=Path, help="Original verified daemon from this unit")
    opts = parser.parse_args()
    image = payload(opts.package)
    current, target = OLD, NEW
    if opts.revert:
        current, target = NEW, OLD
        image = opts.revert.read_bytes()
        require(digest(image) == OLD, "Wrong rollback file")
    owner = Owner(opts)
    owner.verify_unit()
    owner.login(current)
    config = owner.state(current)
    previous = owner.archive(config, current)
    require(digest(previous) == current, "Rollback mismatch")
    owner.query("test ! -e /tmp/ota_update.lock && test ! -e /data/harmony/bin/.daemon-update")
    print("Verified owner access, unit, idle admin, v4 runtime, daemon and current backup.", flush=True)
    if not opts.apply and not opts.revert:
        print("Read-only preflight passed.")
        return
    worker = Path(__file__).with_name("daemon_transaction.sh").read_text(encoding="ascii")
    require(digest(worker.encode()) == "326c7aabe3b01e838a6f55b52daea55c01e97a05c18a352abfdea775c2e99a15",
            "Unexpected worker")
    remote = shlex.join(["sh", "-c", worker, "hng-daemon", current, target, str(len(image)), INIT])
    try:
        transaction(owner.ssh + [remote], image,
                    lambda: owner.confirm(current, config), lambda: owner.stable(target, config))
    except (Stop, OSError, subprocess.SubprocessError, KeyboardInterrupt):
        try:
            owner.confirm(current, config)
        except (Stop, OSError, subprocess.SubprocessError):
            raise Stop("Unconfirmed outcome. Check manually before any retry.") from None
        raise Stop("Transaction stopped. Confirmed original version and account.") from None
    owner.confirm(target, config)
    owner.query("test ! -e /tmp/ota_update.lock && test ! -e /data/harmony/bin/.daemon-update")
    print("Confirmed", VERSION[target], "running, authenticated, unchanged configuration, clean staging.")


if __name__ == "__main__":
    try:
        main()
    except Stop as exc:
        sys.exit(str(exc))
    except Exception as exc:
        sys.exit("Verification stopped: " + type(exc).__name__)
