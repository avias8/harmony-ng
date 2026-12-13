"""Loopback-only demo Hub for Debug simulator launches with -fixture."""
import json
from http.server import BaseHTTPRequestHandler, HTTPServer

names = ["Watch TV", "Apple TV", "Movie night", "Listen to music", "Play games",
         "Listen to radio", "Watch sports", "Blu-ray"]
commands = ["Direction" + key for key in ("Up", "Down", "Left", "Right")]
commands += "PowerOn PowerOff InputHDMI1 InputHDMI2 VolumeUp VolumeDown ChannelUp ChannelDown Select Back Home Menu Guide Info Mute Play Pause Rewind Stop FastForward".split()
data = {
    "status": {"hub_name": "Living Room", "role": "admin"},
    "activity": {"activity": "2", "state": 2},
    "activities": {"activities": [{"id": i, "name": name, "deviceIds": [1, "2"], "order": i,
                                  "startSequence": [{"type": "Command", "deviceId": "1", "command": "PowerOn", "hold": 350},
                                                    {"type": "Delay", "delay": 1500}],
                                  "stopSequence": [{"type": "Command", "deviceId": "1", "command": "PowerOff"}]}
                                  for i, name in enumerate(names, 1)]},
    "inventory": {"devices": [{"id": 1, "name": "Living Room TV", "type": "Television", "controlPort": 7, "manufacturer": "LG", "model": "OLED",
                               "commands": [{"name": key} for key in commands]},
                              {"id": "2", "name": "Receiver", "type": "Audio",
                               "commands": ["VolumeUp", "VolumeDown", "Mute"]},
                              {"id": 3, "name": "Media player", "type": "Bluetooth",
                               "commands": ["Home", "Select", "Play"]}]},
    "rf/status": {"slots": [{"slot": 1, "name": "Harmony Ultimate", "active": True,
                            "battery": {"percent": 84}, "has_screen": True}]},
    "bt-status": {"enabled": True}, "rf-mapping?slot=1": {"activities": {}},
}

class Hub(BaseHTTPRequestHandler):
    def reply(self, value):
        payload = json.dumps(value).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        self.reply(data[self.path[5:]])

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path == "/api/activity-save":
            items = data["activities"]["activities"]
            if "id" in body:
                current = next(row for row in items if str(row["id"]) == str(body["id"]))
                current.update(body)
            else:
                items.append(dict(body, id=len(items) + 1))
            items.sort(key=lambda item: item["order"])
        elif self.path == "/api/device-save":
            key = body.pop("deviceId")
            current = next(row for row in data["inventory"]["devices"] if str(row["id"]) == key)
            current.update(body)
        elif self.path == "/api/bt-bd-remote":
            data["bt-status"]["bd_remote"] = {"addr": "AB:CD:EF:12:34:56"}
        else:
            self.send_error(404)
            return
        print(self.path, body, flush=True)
        self.reply({"ok": True})

HTTPServer(("127.0.0.1", 18089), Hub).serve_forever()
