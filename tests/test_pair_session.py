#!/usr/bin/env python3
"""
The network device pairing session (POST/GET /api/pair-session, pair_session.c): a PIN pairing
from start to finish against a plugin socket the test answers, the device it creates, the
activity it moves off an infrared device ("replace": device list, steps, both remotes' keys,
the screen button it adds), backups, and the refusals (a second session, a PIN with nothing
waiting, a finish before pairing). A plugin without pairing goes straight to "paired".

The harness cannot run a plugin, so the test writes the status file the plugin would write.
Discovery (multicast) is covered by tests/test_net_discover.c.
"""

import json
import os
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from hub_harness import HubHarness, PLUGIN_RUN_DIR
from test_plugin_pair_listen import PluginSocket, install

PORT = 8949
failed = 0


def check(cond, name, detail=""):
    global failed
    if cond:
        print("  PASS %s" % name)
    else:
        failed += 1
        print("  FAIL %s %s" % (name, detail))


def write_status(pid, obj):
    os.makedirs(PLUGIN_RUN_DIR, exist_ok=True)
    path = os.path.join(PLUGIN_RUN_DIR, pid + ".status")
    with open(path + ".tmp", "w") as f:
        json.dump(obj, f)
    os.rename(path + ".tmp", path)


def wait_stage(hub, stages, timeout=10):
    end = time.time() + timeout
    res = {}
    while time.time() < end:
        st, res = hub.http_get("/api/pair-session")
        if res.get("stage") in stages:
            return res
        time.sleep(0.1)
    return res


def cmds(names, pid):
    return [{"name": n, "keyCode": "PLUGIN:%s:%s" % (pid, n)} for n in names]


MANIFEST = {
    "id": "streamer", "version": "1.0.0", "entrypoint": "bin/drv",
    "pairing": {"supported": True, "type": "pin_display", "pin_length": 4},
    "connect": "activity",
    "replaces": {"Menu": "Home", "Stop": "Pause"},
    "replaces_match": [{"manufacturer": "Apple", "model": "*TV*"}],
    "remote_keys": {"all": {"DirectionUp": "DirectionUp", "Select": "Select", "Menu": "Home"},
                    "touchpad": {"Tap": "PlayPause"},
                    "screen": [{"label": "App Switcher", "command": "AppSwitcher"}]},
    "device_definition": {
        "device_type": "streamer", "display_name": "Streamer (network)", "manufacturer": "Apple",
        "config_fields": [{"key": "host", "type": "string"}, {"key": "port", "type": "number"},
                          {"key": "model", "type": "string"}],
        "default_commands": cmds(["DirectionUp", "Select", "Home", "Back", "Pause", "PlayPause"], "streamer"),
        "optional_commands": cmds(["AppSwitcher"], "streamer"),
    },
}

DEVICES = {"devices": [
    {"id": "3", "name": "Apple TV", "type": "IR", "manufacturer": "Apple", "model": "Apple TV 4K",
     "controlPort": 7, "commands": [{"name": n, "keyCode": "x"} for n in ("DirectionUp", "Select", "Menu", "Stop", "Rewind")]},
    {"id": "4", "name": "Receiver", "type": "IR", "manufacturer": "Sony", "model": "STR",
     "controlPort": 7, "commands": [{"name": "InputMediaBox", "keyCode": "x"}, {"name": "VolumeUp", "keyCode": "x"}]},
    {"id": "6", "name": "Consoles", "type": "plugin:finder", "plugin": "finder", "config": {"hosts": "10.0.0.1"},
     "commands": [{"name": "Select", "keyCode": "PLUGIN:finder:Select"}]},
]}
ACTIVITIES = {"activities": [
    {"id": "2", "name": "Watch Apple TV", "type": "Custom", "icon": "appletv.png", "order": 0,
     "deviceIds": ["3", "4"],
     "startSequence": [{"type": "Command", "command": "InputMediaBox", "deviceId": "4", "delay": 0},
                       {"type": "Command", "command": "Menu", "deviceId": "3", "delay": 0}],
     "stopSequence": []},
    {"id": "5", "name": "Listen", "type": "Custom", "icon": "generic.png", "order": 1,
     "deviceIds": ["4"], "startSequence": [], "stopSequence": []},
]}


# A device whose setting is filled from a pick list of what its plugin finds
FINDER = {
    "id": "finder", "version": "1.0.0", "entrypoint": "bin/drv",
    "pairing": {"supported": True, "type": "listen", "requires_host": False, "timeout_s": 10},
    "device_definition": {"display_name": "Finder", "config_fields": [
        {"key": "hosts", "type": "string", "picker": {"source": "pairing", "button": "Find"}}]},
}


def bind(dev, cmd):
    return {"action": "device_cmd", "command": cmd, "deviceId": dev, "type": "command"}


MAP1 = {"remote": "Harmony Remote", "activities": {"2": {
    "DirectionUp": bind("3", "DirectionUp"), "Menu": bind("3", "Menu"), "Stop": bind("3", "Stop"),
    "Rewind": bind("3", "Rewind"), "VolumeUp": bind("4", "VolumeUp"),
    "screen_buttons": [dict(bind("3", "Menu"), label="Home")]}}, "devices": {}}
MAP2 = {"remote": "Harmony Companion", "activities": {"2": {
    "Menu": bind("3", "Menu"), "Select": bind("3", "Select")}}, "devices": {}}


def main():
    print("[-] Pairing session...")
    with tempfile.TemporaryDirectory() as tmp, HubHarness(
            port=PORT, log_path=os.path.join(tmp, "hub.log"), extra_config_files={"devices.json": DEVICES, "activities.json": ACTIVITIES},
            extra_data_files={"remote_slot1_map.json": MAP1, "remote_slot2_map.json": MAP2}) as hub:
        install(hub, "streamer", MANIFEST)
        install(hub, "plain", {"id": "plain", "version": "1.0.0", "entrypoint": "bin/drv",
                               "device_definition": {"display_name": "Plain box", "config_fields": [{"key": "host", "type": "string"},
                                                                                               {"key": "port", "type": "number"}],
                                                     "default_commands": cmds(["Select"], "plain")}})
        sock = PluginSocket("streamer")

        st, res = hub.http_get("/api/pair-session")
        check(st == 200 and res.get("stage") == "idle", "idle at first", str((st, res)))
        st, res = hub.http_post("/api/pair-session", {"action": "pin", "pin": "1234"})
        check(st == 409, "a PIN with nothing waiting is refused", str((st, res)))
        st, res = hub.http_post("/api/pair-session", {"action": "start", "plugin": "streamer"})
        check(st == 400, "a start without a host or candidate is refused", str((st, res)))

        st, res = hub.http_post("/api/pair-session", {"action": "start", "plugin": "streamer", "host": "10.9.8.7",
                                                      "port": 49153, "client": "web"})
        check(st == 200 and res.get("stage") in ("pairing", "pin_required"), "start answers at once", str((st, res)))
        dg = sock.recv()
        check(dg.get("action") == "start_pair" and dg.get("host") == "10.9.8.7" and dg.get("port") == 49153,
              "the plugin gets start_pair with the host and port", str(dg))
        st, res = hub.http_post("/api/pair-session", {"action": "start", "plugin": "streamer", "host": "10.9.8.6"})
        check(st == 409, "a second session is refused while one runs", str((st, res)))
        # The Apple TV and PS5 plugins use the short form.
        write_status("streamer", {"ok": True, "action": "start_pair", "stage": "pin",
                                  "message": "Enter the 4-digit code shown on the TV"})
        res = wait_stage(hub, ("pin_required", "error"))
        check(res.get("stage") == "pin_required" and res.get("pin_length") == 4 and res.get("started_by") == "web",
              "pin_required with the PIN length and who started it", str(res))

        st, res = hub.http_post("/api/pair-session", {"action": "finish"})
        check(st == 409, "a finish before pairing is refused", str((st, res)))
        st, res = hub.http_post("/api/pair-session", {"action": "pin", "pin": "12 4"})
        check(st == 400, "a PIN with other characters is refused", str((st, res)))
        st, res = hub.http_post("/api/pair-session", {"action": "pin", "pin": "4652", "client": "remote:2"})
        check(st == 200, "the PIN is taken", str((st, res)))
        dg = sock.recv()
        check(dg.get("action") == "finish_pair" and dg.get("pin") == "4652", "the plugin gets finish_pair with the PIN", str(dg))
        write_status("streamer", {"ok": True, "action": "finish_pair", "stage": "done", "message": "paired",
                                  "config": {"host": "10.9.8.7", "port": 49153, "model": "AppleTV14,1", "secret": "x"}})
        res = wait_stage(hub, ("paired", "error"))
        check(res.get("stage") == "paired", "paired after the PIN", str(res))
        acts = {a["id"]: a for a in res.get("activities", [])}
        check(acts.get("2", {}).get("suggest") == "replace" and acts.get("2", {}).get("replaces") == "3",
              "the activity with the IR Apple TV is suggested for replacing device 3", str(acts.get("2")))
        check(acts.get("5", {}).get("suggest") == "skip", "an unrelated activity is suggested to skip", str(acts.get("5")))

        st, res = hub.http_post("/api/pair-session", {"action": "finish", "name": "Theatre Apple TV",
                                                      "activities": [{"id": "2", "mode": "replace", "replaces": "3"}]})
        check(st == 200, "finish is taken", str((st, res)))
        res = wait_stage(hub, ("done", "error"), timeout=15)
        check(res.get("stage") == "done", "done", str(res))
        result = res.get("result") or {}
        new_id = result.get("device_id")
        check(bool(new_id) and result.get("created") is True, "a device was created", str(result))

        st, devs = hub.http_get("/api/devices")
        dlist = devs.get("devices", devs if isinstance(devs, list) else [])
        nd = next((d for d in dlist if str(d.get("id")) == str(new_id)), {})
        check(nd.get("plugin") == "streamer" and nd.get("name") == "Theatre Apple TV", "the device has the plugin and name", str(nd)[:300])
        cfg = nd.get("config") or {}
        check(cfg.get("host") == "10.9.8.7" and cfg.get("model") == "AppleTV14,1" and "secret" not in cfg,
              "its config: host and learned fields of config_fields only", str(cfg))
        names = sorted(c.get("name") for c in nd.get("commands", []))
        check("AppSwitcher" in names and "Home" in names, "default and optional commands", str(names))

        with open(os.path.join(hub.data_dir, "config", "activities.json")) as f:
            a2 = next(a for a in json.load(f)["activities"] if a["id"] == "2")
        check(a2["deviceIds"] == [str(new_id), "4"], "device 3 replaced in the activity's device list", str(a2["deviceIds"]))
        steps = [(s.get("deviceId"), s.get("command")) for s in a2.get("startSequence", [])]
        check(("4", "InputMediaBox") in steps and (str(new_id), "Home") in steps and not any(d == "3" for d, _ in steps),
              "steps: Menu on device 3 became Home on the new device", str(steps))

        with open(os.path.join(hub.data_dir, "remote_slot1_map.json")) as f:
            m1 = json.load(f)["activities"]["2"]
        with open(os.path.join(hub.data_dir, "remote_slot2_map.json")) as f:
            m2 = json.load(f)["activities"]["2"]
        check(m1["Menu"]["deviceId"] == str(new_id) and m1["Menu"]["command"] == "Home", "Menu key -> Home", str(m1["Menu"]))
        check(m1["Stop"]["command"] == "Pause" and m1["DirectionUp"]["deviceId"] == str(new_id), "Stop -> Pause, D-pad moved", str(m1))
        check(m1["Rewind"]["deviceId"] == "3", "a key the new device has no command for stays on device 3", str(m1["Rewind"]))
        check(m1["VolumeUp"]["deviceId"] == "4", "another device's key is untouched", str(m1["VolumeUp"]))
        sb = m1.get("screen_buttons", [])
        check(any(b.get("command") == "AppSwitcher" and b.get("deviceId") == str(new_id) for b in sb) and
              any(b.get("command") == "Home" and b.get("deviceId") == str(new_id) for b in sb),
              "screen remote: Home button moved, App Switcher added", str(sb))
        check(m2["Menu"]["deviceId"] == str(new_id) and "screen_buttons" not in m2,
              "screenless remote: keys moved, no screen buttons", str(m2))
        with open(os.path.join(hub.data_dir, "remote_slot1_map.json")) as f:
            d1 = json.load(f)["devices"].get(str(new_id), {})
        check(d1.get("Menu", {}).get("command") == "Home" and d1["Menu"].get("deviceId") == str(new_id) and
              d1.get("Select", {}).get("command") == "Select",
              "the device's own page: Menu -> Home too, as in its activity", str(d1))
        rep = next((a for a in result.get("activities", []) if a.get("id") == "2"), {})
        check("Rewind" in rep.get("kept", []) and rep.get("keys", 0) >= 6, "the result lists the kept key and the count", str(rep))
        check(os.path.exists(os.path.join(hub.data_dir, "config", "activities.json.before-pair")) and
              os.path.exists(os.path.join(hub.data_dir, "remote_slot1_map.json.before-pair")),
              "backups of the files it changed")

        # The target must be connected before the first start command, even
        # while the public activity state still names the previous activity.
        def activity_commands(until):
            end = time.monotonic() + 5
            while True:
                with open(os.path.join(tmp, "hub.log"), errors="replace") as f:
                    commands = [line.split(" cmd=")[1].split()[0] for line in f
                                if "Plugin command simulated: plugin=streamer " in line and " cmd=" in line]
                if until in commands or time.monotonic() > end:
                    return commands
                time.sleep(0.05)

        hub.http_post("/api/activity", {"activity": "2"})
        commands = activity_commands("Home")
        check(commands[:2] == ["connect", "Home"], "connect before start sequence", str(commands))
        hub.http_post("/api/activity", {"activity": "-1"})
        commands = activity_commands("disconnect")
        check(commands.count("connect") == 1 and commands[-1] == "disconnect",
              "one connection and a disconnect after power off", str(commands))

        # Android TV uses need_pin. Other plugins use the documented pin_required.
        for prompt in ("need_pin", "pin_required"):
            hub.http_post("/api/pair-session", {"action": "start", "plugin": "streamer", "host": "10.9.8.7"})
            check(sock.recv().get("action") == "start_pair", "start reached the plugin for " + prompt)
            write_status("streamer", {"ok": True, "action": "start_pair", "stage": prompt})
            res = wait_stage(hub, ("pin_required", "error", "confirm_on_device"))
            check(res.get("stage") == "pin_required" and res.get("pin_length") == 4,
                  prompt + " produces the session PIN prompt", str(res))
            hub.http_post("/api/pair-session", {"action": "cancel"})

        # The Pair action in saved device controls is scoped to one remote and one ID.
        st, ids = hub.http_get("/api/pair-session/devices")
        check(st == 200 and ids == [str(new_id)], "only saved pairable IDs reach the remote", str(ids))
        target = {"client": "device:1:123", "device_id": str(new_id)}
        for bad in ("3", "", "9999", "12345"):
            st, _ = hub.http_post("/api/pair-session", {"action": "pair_device", "device_id": bad})
            check(st == 400, "reject missing, IR or out-of-range device " + bad)
        paths = [os.path.join(hub.data_dir, p) for p in ("config/activities.json", "remote_slot1_map.json")]
        def snapshots():
            out = []
            for path in paths:
                with open(path, "rb") as f:
                    out.append(f.read())
            return out
        before = snapshots()
        for did in (str(new_id), "9999"):
            st, _ = hub.http_post("/api/device-save", {"deviceId": did, "plugin": "streamer",
                                                         "expectedPairHost": "10.9.8.6", "name": "wrong"})
            check(st == 400, "refuse a missing or reassigned pairing target")
        st, res = hub.http_post("/api/pair-session", dict(target, action="pair_device", host="10.9.8.6"))
        dg = sock.recv()
        check(st == 200 and dg.get("action") == "start_pair" and dg.get("host") == "10.9.8.7"
              and dg.get("port") == 49153, "saved host and port override input", str(dg))
        write_status("streamer", {"ok": True, "action": "start_pair", "stage": "pin"})
        wait_stage(hub, ("pin_required", "error"))
        for bad in (dict(target, action="cancel", client="device:2:123"),
                    dict(target, action="pin", pin="1234", device_id="4"), dict(target, action="pair_device")):
            st, _ = hub.http_post("/api/pair-session", bad)
            check(st == 409, "other sessions cannot take over the device")
        st, _ = hub.http_post("/api/pair-session", dict(target, action="pin", pin="1234"))
        dg = sock.recv()
        check(st == 200 and dg.get("action") == "finish_pair", "device PIN forwarded")
        write_status("streamer", {"ok": True, "action": "finish_pair", "stage": "done", "config": {"model": "updated"}})
        res = wait_stage(hub, ("done", "error", "paired"))
        check(res.get("stage") == "done" and res["result"]["created"] is False
              and res["result"]["device_id"] == str(new_id), "saved directly in place", str(res))
        _, after = hub.http_get("/api/devices")
        updated = next(d for d in after["devices"] if str(d["id"]) == str(new_id))
        check(len(after["devices"]) == len(dlist) and updated["name"] == nd["name"]
              and updated["commands"] == nd["commands"] and updated["config"]["model"] == "updated"
              and before == snapshots(), "no duplicate device or command, activity or mapping edits")

        # re-pair: the same plugin and host updates that device
        st, res = hub.http_post("/api/pair-session", {"action": "start", "plugin": "streamer", "host": "10.9.8.7"})
        check(st == 200 and res.get("device_id") == str(new_id), "a pairing for the same host names its device", str(res))
        dg = sock.recv()
        check(dg.get("action") == "start_pair", "re-pair request reached plugin", str(dg))
        st, res = hub.http_post("/api/pair-session", {"action": "cancel"})
        check(st == 200 and res.get("stage") == "idle", "cancel ends it", str(res))

        # Start a no-PIN plugin before the old worker returns. The replacement
        # session goes straight to paired and must stay there.
        st, res = hub.http_post("/api/pair-session", {"action": "start", "plugin": "plain", "host": "10.9.8.9", "port": 7621})
        res = wait_stage(hub, ("paired", "error"))
        check(res.get("stage") == "paired", "no pairing block: paired at once", str(res))
        write_status("streamer", {"ok": True, "action": "start_pair", "stage": "confirm_on_device"})
        time.sleep(0.5)  # the waiting status reader polls every 100 ms
        _, res = hub.http_get("/api/pair-session")
        check(res.get("stage") == "paired" and res.get("plugin") == "plain",
              "cancelled worker cannot overwrite replacement session", str(res))
        st, res = hub.http_post("/api/pair-session", {"action": "finish", "activities": [{"id": "5", "mode": "add"}]})
        res = wait_stage(hub, ("done", "error"), timeout=15)
        pid = (res.get("result") or {}).get("device_id")
        with open(os.path.join(hub.data_dir, "config", "activities.json")) as f:
            a5 = next(a for a in json.load(f)["activities"] if a["id"] == "5")
        check(res.get("stage") == "done" and str(pid) in a5["deviceIds"] and "4" in a5["deviceIds"],
              "add: the device joins the activity", str((res.get("stage"), a5["deviceIds"])))
        # A manual re-pair omitting the port must preserve the saved value.
        hub.http_post("/api/pair-session", {"action": "start", "plugin": "plain", "host": "10.9.8.9"})
        res = wait_stage(hub, ("paired", "error"))
        check(res.get("device_id") == str(pid), "re-pair selects existing device", str(res))
        hub.http_post("/api/pair-session", {"action": "finish", "activities": []})
        res = wait_stage(hub, ("done", "error"), timeout=15)
        _, devs = hub.http_get("/api/devices")
        saved = next(d for d in devs["devices"] if str(d["id"]) == str(pid))
        check(res.get("stage") == "done" and saved["config"].get("port") == 7621,
              "re-pair preserves existing port", str(saved["config"]))

        # A pick list: the search's items reach the clients as short text, and nothing is saved.
        install(hub, "finder", FINDER)
        finder = PluginSocket("finder")
        st, ids = hub.http_get("/api/pair-session/devices")
        check("6" not in ids, "a device without an address is not listed for every client", str(ids))
        st, ids = hub.http_get("/api/pair-session/devices?pick=1")
        check("6" in ids, "it is listed for a caller that shows pick lists", str(ids))

        def search(client):
            write_status("finder", {})
            hub.http_post("/api/pair-session", {"action": "pair_device", "device_id": "6", "client": client})
            dg = finder.recv()
            check(dg.get("action") == "start_pair" and not dg.get("host"), "the search needs no host", str(dg))
            write_status("finder", {"ok": True, "action": "start_pair", "stage": "done", "message": "Found",
                                    "config": {"hosts": "10.0.0.2"}, "items": found})
            return wait_stage(hub, ("done", "error"))

        def saved_config():
            _, devs = hub.http_get("/api/devices")
            d = next(d for d in devs["devices"] if str(d["id"]) == "6")
            return d["config"], d.get("name")

        found = [{"id": "10.0.0.2", "label": "Console", "detail": "webMAN", "secret": "x"},
                 {"id": "", "label": "no id"}, "text", {"id": "a, b"},
                 {"id": "10.0.0.3", "label": 5, "detail": "d" * 200}]
        found += [{"id": "n%d" % i} for i in range(40)]
        res = search("app")
        items = res.get("items") or []
        check(res.get("stage") == "done" and res.get("result") is None and res.get("pick") is True
              and res.get("saved") is False, "the search ends without saving", str(res)[:300])
        check(items[:3] == [
            {"id": "10.0.0.1", "label": "10.0.0.1", "picked": True, "found": False},
            {"id": "10.0.0.2", "label": "Console", "detail": "webMAN", "picked": False, "found": True},
            {"id": "10.0.0.3", "label": "10.0.0.3", "picked": False, "found": True}],
              "the saved ids first, then what was found, as short text", str(items[:3]))
        check(len(items) == 33, "at most 32 found, with the saved one", str(len(items)))
        st, res = hub.http_post("/api/plugins/pair", {"id": "finder", "action": "status"})
        check(len(res.get("items") or []) == 32 and res["items"][1] == {"id": "10.0.0.3"},
              "the plugin route gives the filtered items", str(res)[:300])
        check(saved_config()[0] == {"hosts": "10.0.0.1"}, "the saved setting is unchanged", str(saved_config()))

        st, res = hub.http_post("/api/pair-session",
                                {"action": "pick", "device_id": "6", "client": "app", "add": ["192.0.2.9"]})
        check(st == 400, "only an id of the list can be added", str((st, res))[:300])
        st, res = hub.http_post("/api/pair-session",
                                {"action": "pick", "device_id": "6", "client": "web", "add": ["10.0.0.2"]})
        check(st == 409, "another client cannot choose", str((st, res))[:300])
        st, res = hub.http_post("/api/pair-session", {"action": "pick", "device_id": "6", "client": "app",
                                                      "add": ["10.0.0.2", "10.0.0.3"], "remove": ["10.0.0.1"]})
        check(st == 200, "the choice is taken", str((st, res))[:300])
        res = wait_stage(hub, ("done", "error"))
        check(res.get("stage") == "done" and res.get("saved") is True, "saved", str(res)[:300])
        check(saved_config() == ({"hosts": "10.0.0.2, 10.0.0.3"}, "Consoles"),
              "the setting holds the choice and the name stays", str(saved_config()))

        res = search("device:1:7")
        check(res.get("stage") == "error" and "web app" in res.get("error", ""),
              "a remote's built-in screen is sent to the web app", str(res)[:300])
        check(saved_config()[0] == {"hosts": "10.0.0.2, 10.0.0.3"}, "and nothing changes", str(saved_config()))
        finder.close()
        hub.http_post("/api/pair-session", {"action": "cancel", "device_id": "6", "client": "device:1:7"})
        st, res = hub.http_get("/api/pair-session")
        check("items" not in res and "pick" not in res, "a cancel drops the list", str(res)[:200])

        # Block the last existing map's backup even when the harness runs as root.
        # A late failure must precede the first write to the live configuration.
        paths = [os.path.join(hub.data_dir, rel) for rel in
                 ("config/devices.json", "config/activities.json",
                  "remote_slot1_map.json", "remote_slot2_map.json")]

        def snapshot():
            files = []
            for path in paths:
                with open(path, "rb") as f:
                    files.append(f.read())
            return files

        before = snapshot()
        blocked = paths[-1] + ".before-pair"
        os.unlink(blocked)
        os.mkdir(blocked)
        hub.http_post("/api/pair-session", {"action": "start", "plugin": "plain", "host": "10.9.8.10"})
        res = wait_stage(hub, ("paired", "error"))
        check(res.get("stage") == "paired", "ready for failed backup test", str(res))
        hub.http_post("/api/pair-session", {"action": "finish", "activities": [{"id": "5", "mode": "add"}]})
        res = wait_stage(hub, ("done", "error"), timeout=15)
        check(res.get("stage") == "error" and "backup" in res.get("error", "").lower(),
              "failed backup aborts finish", str(res))
        check(snapshot() == before, "failed backup leaves all live files unchanged")
        os.rmdir(blocked)
        sock.close()

    if failed:
        print("[-] FAIL: %d pairing session check(s) failed" % failed)
        sys.exit(1)
    print("[+] Pairing session: all checks passed")


if __name__ == "__main__":
    main()
