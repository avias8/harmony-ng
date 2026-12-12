"""Loopback-only demo Hub for Debug simulator launches with -fixture."""
import json
from http.server import BaseHTTPRequestHandler, HTTPServer

names = ["Watch TV", "Apple TV", "Movie night", "Listen to music", "Play games",
         "Listen to radio", "Watch sports", "Blu-ray"]
commands = ["Direction" + key for key in ("Up", "Down", "Left", "Right")]
commands += "VolumeUp VolumeDown ChannelUp ChannelDown Select Back Home Menu Guide Info Mute Play Pause Rewind Stop FastForward".split()
data = {
    "status": {"hub_name": "Living Room", "role": "admin"},
    "activity": {"activity": "2", "state": 2},
    "activities": {"activities": [{"id": i, "name": name, "deviceIds": [1, "2"]}
                                  for i, name in enumerate(names, 1)]},
    "inventory": {"devices": [{"id": 1, "name": "Living Room TV", "type": "Television",
                               "commands": [{"name": key} for key in commands]},
                              {"id": "2", "name": "Receiver", "type": "Audio",
                               "commands": ["VolumeUp", "VolumeDown", "Mute"]}]},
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
        if self.path == "/api/activity":
            data["activity"] = {"activity": body["activity"], "state": 2}
        elif self.path == "/api/poweroff":
            data["activity"] = {"activity": "-1", "state": 0}
        elif self.path == "/api/bt-bd-remote":
            data["bt-status"]["bd_remote"] = {"addr": "AB:CD:EF:12:34:56"}
        elif self.path == "/api/ir-send":
            print(body, flush=True)
        else:
            self.send_error(404)
            return
        self.reply({"ok": True})

HTTPServer(("127.0.0.1", 18089), Hub).serve_forever()
