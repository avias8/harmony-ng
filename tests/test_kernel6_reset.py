"""Test the Hub kernel's actual reset code with mount and erase replaced by local stubs."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
NAMES = ("csr8811-a06.psr", "csr8811-a08.psr", "csr8811-a08-pb1.psr")

STUBS = r"""
#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#define MS_BIND 0
static void msg(const char *a, const char *b, int e) { (void)a; (void)b; (void)e; }
static int unmounted;
static int umount(const char *name) {
    assert(!strcmp(name, unmounted ? "overlay" : "cache"));
    if (getenv("FAIL_UNMOUNT") && !strcmp(getenv("FAIL_UNMOUNT"), name)) return -1;
    unmounted++;
    return 0;
}
static void mnt(const char *a, const char *b, void *c, int f, void *d) {
    assert(!strcmp(a,"overlay/cache") && !strcmp(b,"cache") && !c && !f && !d);
}
static int erase_mtd(const char *name, unsigned int from) {
    assert(unmounted == 2 && !strcmp(name, "data") && from == 0);
    assert(rename("overlay", "old") == 0);
    return getenv("FAIL_ERASE") ? -1 : 0;
}
static int mount_flash(void) {
    assert(mkdir("overlay", 0755) == 0);
    return getenv("FAIL_MOUNT") ? -1 : 0;
}
static ssize_t test_write(int fd, const void *p, size_t n) {
    if (getenv("CHUNKED")) return write(fd, p, 1);
    return write(fd, p, getenv("SHORT_WRITE") ? n-1 : n);
}
#define write test_write
#define sync() ((void)0)
"""

@unittest.skipUnless(os.name == "posix" and shutil.which("cc"), "needs a POSIX C compiler")
class ResetTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        cls.exe = Path(tmp.name) / "check"
        init = (ROOT / "build/kernel6/init.c").read_text()
        assert "if (access(RESET_FLAG, F_OK) == 0) factory_reset();" in init
        section = init[init.index("struct radio_default {"):init.index("/* the root partition holds a squashfs")]
        section = section.replace('"/overlay', '"overlay').replace('"/cache', '"cache')
        assert '"/' not in section
        harness = STUBS + section + "int main(void) { factory_reset(); return 0; }\n"
        subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", "-x", "c", "-", "-o", str(cls.exe)],
                       input=harness, text=True, check=True)

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.overlay = self.root / "overlay"
        self.fw = self.overlay / "upper/kernel6/firmware"
        self.fw.mkdir(parents=True)
        self.psr = b"// factory default\r\n&212c = 0x0001\r\n"
        (self.overlay / "cache/kernel6").mkdir(parents=True)
        (self.overlay / "cache/kernel6/factory-reset").touch()

    def reset(self, **flags):
        subprocess.run([str(self.exe)], cwd=self.root, env={**os.environ, **flags}, check=True)
        return {p.relative_to(self.overlay).as_posix(): p.read_bytes()
                for p in self.overlay.rglob("*") if not p.is_dir()}

    def test_full_wipe_only_keeps_radio_defaults(self):
        expected = {}
        for i, name in enumerate(NAMES):
            data = self.psr + b"// " + str(i).encode() + b"\n"
            (self.fw / name).write_bytes(data)
            expected["upper/kernel6/firmware/" + name] = data
        for rel in ("etc/dropbear/authorized_keys", "etc/wpa_supplicant.conf", "data/harmony/config/users.json",
                    "data/harmony/btstack_keys.tlv", "data/harmony/plugins/a", "kernel6/firmware/other.psr",
                    "kernel6/firmware/pskeys.psr", "kernel6/firmware/csr8811-a08.psr.bak"):
            path = self.overlay / "upper" / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(self.psr)
        self.assertEqual(self.reset(), expected)

    def test_before_first_overlay_migration(self):
        (self.fw / NAMES[0]).write_bytes(self.psr)
        (self.overlay / "upper/kernel6").rename(self.overlay / "kernel6")
        (self.overlay / "upper").rmdir()
        self.assertEqual(self.reset(), {"upper/kernel6/firmware/" + NAMES[0]: self.psr})

    def test_upper_exists_but_kernel6_still_at_top(self):
        (self.fw / NAMES[0]).write_bytes(self.psr)
        (self.overlay / "upper/kernel6").rename(self.overlay / "kernel6")
        self.assertEqual(self.reset(), {"upper/kernel6/firmware/" + NAMES[0]: self.psr})

    def test_no_files_still_resets(self):
        self.fw.rmdir()
        self.assertEqual(self.reset(), {})

    def test_skip_invalid_files(self):
        for name, bad in zip(NAMES, (b"", self.psr + b"\0", self.psr * 1200)):
            (self.fw / name).write_bytes(bad)
        self.assertEqual(self.reset(), {})

    def test_mixed_links_and_valid_file(self):
        secret = self.root / "private"
        secret.write_bytes(self.psr)
        (self.fw / NAMES[0]).symlink_to(secret)
        os.link(secret, self.fw / NAMES[1])
        (self.fw / NAMES[2]).write_bytes(self.psr)
        self.assertEqual(self.reset(), {"upper/kernel6/firmware/" + NAMES[2]: self.psr})

    def test_linked_directory(self):
        self.fw.rmdir()
        self.fw.symlink_to(self.root)
        (self.root / NAMES[0]).write_bytes(self.psr)
        self.assertEqual(self.reset(), {})

    def test_unmount_failure_prevents_raw_erase(self):
        for name in ("cache", "overlay"):
            self.reset(FAIL_UNMOUNT=name)
            self.assertFalse((self.root / "old").exists())

    def test_erase_failure_does_not_restore(self):
        (self.fw / NAMES[0]).write_bytes(self.psr)
        self.assertEqual(self.reset(FAIL_ERASE="1"), {})

    def test_mount_failure_does_not_restore(self):
        (self.fw / NAMES[0]).write_bytes(self.psr)
        self.assertEqual(self.reset(FAIL_MOUNT="1"), {})

    def test_short_transfers_complete(self):
        (self.fw / NAMES[1]).write_bytes(self.psr)
        self.assertEqual(self.reset(CHUNKED="1"), {"upper/kernel6/firmware/" + NAMES[1]: self.psr})

    def test_repeat_reset(self):
        (self.fw / NAMES[0]).write_bytes(self.psr)
        first = self.reset()
        (self.root / "old").rename(self.root / "first")
        self.assertEqual(self.reset(), first)

    def test_short_write_leaves_no_partial_file(self):
        (self.fw / NAMES[0]).write_bytes(self.psr)
        self.assertEqual(self.reset(SHORT_WRITE="1"), {})


if __name__ == "__main__":
    unittest.main()
