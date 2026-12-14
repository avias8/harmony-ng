#!/usr/bin/env python3
"""tools/migrate_hub_configs.py brings a stock PS3 in as a Bluetooth device with "PS3:<hex>" keys.

Stock drives a PS3 over its own transport (8) with PlayStation Bluetooth codes: the BD Remote's
input report, G:PlayStationBT 26 Bit:(0xa101 <gamepad bytes> <key code> ...)()(<release>):3.
harmony-ng sends the same keys to a host paired with the PS3 profile from "PS3:<key code>"
(payload/source/hub_btstack/bt_ps3.c), so each one-key command keeps its name with that code.
A held key or a key sequence (a report list that starts with a delay) and a key code the Hub
does not send are left out, with a warning naming them.
"""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO_ROOT / "tools"))

import migrate_hub_configs as mig  # noqa: E402

RELEASE = "(0xa101000000ffffffffffff0005):3"


def key(mask: str, code: str) -> str:
    return f"G:PlayStationBT 26 Bit:(0xa101{mask}{code}ffffffffff0105)(){RELEASE}"


class MigratePlayStation(unittest.TestCase):
    def test_ps3_keys(self):
        with tempfile.TemporaryDirectory() as tmp:
            res = Path(tmp) / "resources"
            res.mkdir()
            (res / "DeviceList.json").write_text(json.dumps({"DevicesWithFeatures": [
                {"Device": {"Id-": 75563977, "Name": "Console", "Transport": 8,
                            "DeviceTypeDisplayName": "GameConsoleWithDvd", "BTAddress": "00:11:22:33:44:55"},
                 "Commands": [
                     {"Name": "Triangle", "KeyCode": key("001000", "5c"), "TransportType": 8},
                     {"Name": "PowerOn", "KeyCode": key("000001", "43"), "TransportType": 8},
                     {"Name": "Enter", "KeyCode": key("000008", "0b"), "TransportType": 8},
                     {"Name": "1", "KeyCode": key("000000", "00"), "TransportType": 8},
                     {"Name": "ChannelUp", "KeyCode": key("000000", "10"), "TransportType": 8},
                     {"Name": "Unknown", "KeyCode": key("000000", "0a"), "TransportType": 8},
                     {"Name": "PSHold", "TransportType": 8, "KeyCode":
                      "G:PlayStationBT 26 Bit:(0x000000000da10100000143ffffffffff010507d0000d"
                      "a101000000ffffffffffff0005)()():3"},
                 ],
                 "PowerFeature": {"PowerOnActions": [{"__type": "IRPressAction", "IRCommandName": "PowerOn"}]}},
                {"Device": {"Id-": 75563978, "Name": "Box", "Transport": 8},
                 "Commands": [{"Name": "Play", "KeyCode": key("000000", "32"), "TransportType": 1}]},
            ]}), encoding="utf-8")
            out = Path(tmp) / "out"
            mig.migrate(str(res), str(out))
            devs = json.loads((out / "config" / "devices.json").read_text())["devices"]
        console = next(d for d in devs if d["name"] == "Console")
        self.assertEqual(console["type"], "BT")
        self.assertEqual(console["bdaddr"], "00:11:22:33:44:55")
        keys = {c["name"]: c["keyCode"] for c in console["commands"]}
        self.assertEqual(keys, {"Triangle": "PS3:5C", "PowerOn": "PS3:43", "Enter": "PS3:0B",
                                "1": "PS3:00", "ChannelUp": "PS3:10", "Connect": "CONNECT", "Disconnect": "DISCONNECT"})
        for c in console["commands"]:
            self.assertEqual(c["raw"], c["keyCode"])
            self.assertNotIn("port", c)
        self.assertNotIn("pressMinRepeats", console)
        # a command of another transport on a PS3 is still dropped
        box = next(d for d in devs if d["name"] == "Box")
        self.assertEqual([c["name"] for c in box["commands"]], ["Connect", "Disconnect"])

    def test_playstation_key(self):
        self.assertEqual(mig.playstation_key(key("400000", "56")), "PS3:56")
        self.assertEqual(mig.playstation_key(key("000000", "75")), "PS3:75")
        self.assertIsNone(mig.playstation_key(key("000000", "0a")), "a key the Hub does not send")
        self.assertIsNone(mig.playstation_key("G:NEC:()(0x20DF10EF)():3"))
        self.assertIsNone(mig.playstation_key(""))


if __name__ == "__main__":
    unittest.main()
