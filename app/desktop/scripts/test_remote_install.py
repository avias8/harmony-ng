"""Simulated remote installation. No network, external processes or hardware."""
import hashlib
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch, Mock

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "remote"), str(ROOT / "tools"), str(ROOT)]
import remote_install as r


def factory(skin):
    def record(x):
        return len(x).to_bytes(4, "big") + x
    return bytes(0x9000) + b"harmony!" + b"".join(record(x) for x in (
        b"unitid", b"12345678901234-000000", b"skin", skin))


class Remote(unittest.TestCase):
    def test_models_and_malformed_records(self):
        for skin, name in [(b"0x64", "Ultimate"), (b"102", "Ultimate One"), (b"105", "Ultimate Home"),
                           (b"111", "Elite"), (b"112", "950"), (b"116", "Pro 2400"), (b"99", "Touch")]:
            self.assertEqual(r.identity(factory(skin))[0], name)
        for blob in (factory(b"106"), factory(b"115"), factory(b"100")[:-1], b"not a remote"):
            with self.assertRaises(r.Stop):
                r.identity(blob)

    def test_stock_driver_route_and_missing_owner(self):
        for state, code in [(r.UsbMode.USB_HID, "stock"), (r.UsbMode.DRIVER_ERROR, "driver"),
                            (r.UsbMode.DISCONNECTED, "usb"), (r.UsbMode.USB_ETHERNET, "route")]:
            fake = Mock(mode=state, adapter_name="USB", ip_valid=True, ip_address="192.168.2.2")
            with patch.object(r, "detect_remote_usb_state", return_value=fake), patch.object(r.socket, "socket") as sock:
                sock.return_value.__enter__.return_value.getsockname.return_value = ("127.0.0.1", 0)
                with self.assertRaisesRegex(r.Stop, code):
                    r.usb_link()

    def test_only_verified_handset_can_install(self):
        unit = r.identity(factory(b"100"))
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "bin").mkdir()
            for name in ("remote_ui", "remote_sync"):
                (folder / "bin" / name).write_bytes(name.encode())
            hashes = b" ".join(hashlib.md5(n).hexdigest().encode() for n in (b"remote_ui", b"remote_sync"))
            with (patch.object(r, "ROOT", folder), patch.object(r, "check_files", return_value="4.0.2"),
                  patch.object(r, "usb_link"), patch.object(r.shutil, "which", return_value=True),
                  patch.object(r.deploy, "default_ssh_key", return_value="fake"),
                  patch.object(r.ssh_hostkeys, "ssh_options", return_value=[]),
                  patch.object(r, "inspect", return_value=unit) as inspect,
                  patch.object(r, "read_ssh", return_value=hashes) as read,
                  patch.object(r, "backup") as backup, patch.object(r, "run_deploy") as deploy,
                  patch.object(r.time, "sleep")):
                token = r.install("check", "")["token"]
                backup.assert_not_called()
                deploy.assert_called_once_with("fake", True)
                deploy.reset_mock()
                with self.assertRaisesRegex(r.Stop, "changed"):
                    r.install("install", "0"*64)
                deploy.assert_not_called()
                backup.side_effect = r.Stop("backup")
                with self.assertRaisesRegex(r.Stop, "backup"):
                    r.install("install", token)
                deploy.assert_called_once_with("fake", True)
                backup.side_effect = None
                inspect.side_effect = [unit, ("Elite", "0"*64)]
                with self.assertRaisesRegex(r.Stop, "changed"):
                    r.install("install", token)
                self.assertTrue(all(call.args[1] for call in deploy.call_args_list))
                inspect.side_effect = None
                self.assertEqual(r.install("install", token)["model"], "Ultimate")
                deploy.assert_called_with("fake", False)
                read.return_value = b""
                with self.assertRaisesRegex(r.Stop, "unconfirmed"):
                    r.install("install", token)


if __name__ == "__main__":
    unittest.main()
