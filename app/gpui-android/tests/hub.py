"""Android Lab fixture. Bind loopback only. No Hub discovery or forwarding."""
from pathlib import Path
from http.server import ThreadingHTTPServer
import base64
import hashlib
import importlib.util
import json
import socket
import threading
import time

APP = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("apple_fixture", APP / "macos-companion/Tests/fixture.py")
model = importlib.util.module_from_spec(spec)
spec.loader.exec_module(model)
snapshot = json.loads((APP / "input-editor/fixture.json").read_text())
model.lifecycle = True
model.auth.update(required=True)
model.status.update(auth_enabled=True, role="admin", version="4.0.2", ram_mb=64)
model.routes["auth/me"].update(role="admin", username="alex",
    lifecycle=dict(version=1, session_ttl_seconds=86400, session_sliding=False, pat_expires=False))
model.bt.update(snapshot["remote"])
model.routes["update-status"] = dict(current_version="4.0.2", remote_version="4.0.2",
    update_available=False, ota_installable=True, state="idle", channel="stable")
model.routes["plugins"] = snapshot["plugins"]
model.routes["remote-mapping"] = snapshot["map"]
for slot in model.routes["rf/status"]["slots"]:
    model.routes["rf-mapping?slot=" + str(slot["slot"])] = {"activities": {"-1": {}}}
    slot["rf_address"] = "0102030" + str(slot["slot"])
model.devices.extend(snapshot["devices"])
events = []
lock = threading.Lock()
epoch = 0
connections = 0
lost_save = False
auth_events = dict(passwords=0, logouts=0, revocations=0, status_checks=0, save_attempts=0)
test_token = "pat_" + "a"*32


def read_frame(stream):
    header = stream.read(2)
    if not header or len(header) < 2 or header[0] & 15 == 8:
        return None
    size = header[1] & 127
    if size == 126:
        size = int.from_bytes(stream.read(2), "big")
    if size > 4096 or not header[1] & 128:
        raise ValueError("invalid client frame")
    mask = stream.read(4)
    data = bytes(b ^ mask[i % 4] for i, b in enumerate(stream.read(size)))
    if header[0] & 15 == 1:
        return json.loads(data)
    return {}


class AndroidHub(model.Hub):
    def authorized(self):
        bearer = self.headers.get("Authorization")
        if bearer == "Bearer " + test_token and model.mode["name"] == "issue":
            self.headers.replace_header("Authorization", "Bearer " + model.auth["token"])
        return self.headers.get("Authorization") == "Bearer " + model.auth["token"]

    def do_GET(self):
        global epoch, lost_save
        if self.path == "/api/test/observed":
            with lock:
                return self.reply(dict(commands=list(events), connections=connections, issued=model.issued,
                    security=auth_events.copy(), rejected=model.stats["rejected"]))
        if self.path == "/api/test/drop":
            epoch += 1
            return self.reply({"ok": True})
        if self.path == "/api/test/lost":
            lost_save = True
            return self.reply({"ok": True})
        if self.path == "/api/test/clear":
            with lock:
                events.clear()
                auth_events.update({key: 0 for key in auth_events})
            return self.reply({"ok": True})
        if self.path == "/api/test/operator":
            model.status.update(role="user")
            return self.reply({"ok": True})
        if self.path == "/api/test/admin":
            model.status.update(role="admin")
            return self.reply({"ok": True})
        if self.path == "/api/test/changed":
            model.status.update(hub_id="92345678901234-123456")
            return self.reply({"ok": True})
        if self.path == "/api/test/original":
            model.status.update(hub_id="12345678901234-123456")
            return self.reply({"ok": True})
        if self.path == "/api/test/stale":
            model.activities[0]["name"] += "!"
            return self.reply({"ok": True})
        if self.path == "/api/status":
            with lock:
                auth_events["status_checks"] += 1
        if self.authorized() and self.path == "/ws" and model.mode["name"] not in ("offline", "socket-expired"):
            return self.socket()
        return super().do_GET()

    def socket(self):
        global connections
        secret = self.headers["Sec-WebSocket-Key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        accept = base64.b64encode(hashlib.sha1(secret.encode()).digest()).decode()
        self.wfile.write(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n"
            "Connection: Upgrade\r\nSec-WebSocket-Accept: " + accept + "\r\n\r\n").encode())
        current = epoch
        with lock:
            connections += 1
            number = connections
        self.close_connection = True
        active = threading.Event()
        active.set()
        def feedback():
            try:
                pressed = False
                while active.is_set() and current == epoch:
                    pressed = not pressed
                    model.send_frame(self.wfile, dict(type="button",slot=1,button="Ha1",
                        action="press" if pressed else "release", source="remote_rf"))
                    time.sleep(.65)
                if active.is_set():
                    self.connection.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
        threading.Thread(target=feedback, daemon=True).start()
        try:
            while active.is_set():
                data = read_frame(self.rfile)
                if data is None:
                    break
                if data.get("action") == "send_command":
                    with lock:
                        events.append(dict(transport="ws", connection=number,
                            command=data.get("command"), action=data.get("cmdAction", "tap")))
        except (OSError, ValueError, IndexError):
            pass
        finally:
            active.clear()

    def do_DELETE(self):
        if self.path == "/api/auth/tokens?id=tok_1234abcd" and self.headers.get("Authorization") == "Bearer " + test_token:
            with lock:
                auth_events["revocations"] += 1
        return super().do_DELETE()

    def do_POST(self):
        global lost_save
        with lock:
            if self.path == "/api/auth/token":
                auth_events["passwords"] += 1
            if self.path == "/api/auth/logout":
                auth_events["logouts"] += 1
            if self.path.startswith(("/api/remote-mapping-save", "/api/rf-mapping-save")):
                auth_events["save_attempts"] += 1
        allowed = self.authorized()
        if allowed and self.path.startswith(("/api/remote-mapping-save", "/api/rf-mapping-save")):
            if model.status["role"] != "admin":
                return self.reply({}, 403)
            value = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            if not isinstance(value, dict):
                return self.reply({}, 400)
            route = self.path[5:].replace("-save", "")
            if route not in model.routes:
                return self.reply({}, 404)
            model.routes[route] = value
            with lock:
                events.append(dict(transport="http", command=route))
            if lost_save:
                lost_save = False
                self.close_connection = True
                return
            return self.reply({"ok": True})
        if allowed and self.path == "/api/ir-send":
            with lock:
                events.append(dict(transport="http", command="ir-send"))
        if allowed and self.path == "/api/activity":
            with lock:
                events.append(dict(transport="http", command="activity"))
        return super().do_POST()


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 18189), AndroidHub) as server:
        print(server.server_port, flush=True)
        server.serve_forever()
