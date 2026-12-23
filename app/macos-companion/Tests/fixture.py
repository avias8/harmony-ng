"""A loopback-only simulation. No forwarding or hardware access."""
import sys, os, base64, hashlib, json, time, copy
from pathlib import Path
from threading import Event, Thread
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

keys = "DirectionUp DirectionDown DirectionLeft DirectionRight Select Back Menu Guide Home Info Exit Play Pause Stop Rewind FastForward ChannelUp ChannelDown PowerOn PowerOff InputHDMI1".split()
devices = [
 dict(id="1", name="Living Room TV", type="Television", manufacturer="LG", model="OLED C4", commands=keys+["Source","InputHDMI2"], controlPort=7, privateField=42),
 dict(id="2", name="Receiver", type="Audio", manufacturer="Denon", model="AVR-X2800H", commands=["Mute","VolumeUp","VolumeDown","PowerOn"]),
 dict(id="3", name="Apple TV 4K", type="Bluetooth", manufacturer="Apple", model="A2843", commands=[dict(name=k,id="key_"+k,transport="bt",plugin="player") for k in keys[:15]]),
 dict(id="4", name="Game console", type="Console", manufacturer="Sony", model="PS5", commands=["PowerOn"])]
# Plugins as GET /api/plugins lists them (plugin_mgr.c): the Hub copies device_definition from the manifest.
def plugin(id,name,version,definition=None,pairing=None,running=True,**more):
    manifest=dict(id=id,name=name,version=version,author="Harmony-NG Community",homepage="https://github.com/Harmony-NG/harmony-ng-plugins",**more)
    row=dict(id=id,name=name,version=version,description=more.pop("description",""),enabled=True,running=running,stopped=not running,
             restarts=0,compatible=True,kind=more.get("kind","device"),size_bytes=412000,size_formatted="402 KB",manifest=manifest)
    if running:row.update(pid=600+len(id),rss_kb=1480)
    if pairing:manifest["pairing"]=dict(supported=True,**pairing)
    if definition:row["device_definition"]=manifest["device_definition"]=definition
    return row
def commands(id,*names):return [dict(name=n,keyCode=f"PLUGIN:{id}:{n}") for n in names]
nav=("PowerToggle","DirectionUp","DirectionDown","DirectionLeft","DirectionRight","Select","Back","Home")
plugins=[
 plugin("android-tv","Android TV","1.4.2",dict(device_type="android-tv",display_name="Android TV",config_fields=[
   dict(key="host",label="IP address or host name",type="string",placeholder="192.168.1.60"),
   dict(key="port",label="Remote port",type="number",default=6466),
   dict(key="cert_token",label="Pairing key (auto-filled by pairing)",type="password"),
   dict(key="wake",label="Wake on power on",type="boolean",default=True),
   dict(key="mac",label="MAC address (optional, for wake)",type="string")],default_commands=commands("android-tv",*nav)),
   dict(type="pin_display",pin_length=6,title="Enter the code on your TV",button_label="Pair TV",
        description="Turn the TV on. It shows a six-character code.",prompt="Type the six characters shown on the TV."),
   description="Controls Google TV and Android TV over Wi-Fi."),
 plugin("lg-webos","LG webOS TV","0.9.1",dict(device_type="lg-webos",display_name="LG TV",config_fields=[
   dict(key="host",label="IP address or host name",type="string",placeholder="192.168.1.61"),
   dict(key="client_key",label="Client key (auto-filled by pairing)",type="string"),
   dict(key="mac",label="MAC address (optional, for wake)",type="string")],default_commands=commands("lg-webos",*nav)),
   dict(type="confirm",timeout_s=30,title="Accept on your TV",instructions="Choose Allow on the TV’s screen."),
   description="Controls LG TVs over Wi-Fi."),
 plugin("roku-ecp","Roku","1.0.3",dict(device_type="roku",display_name="Roku",config_fields=[
   dict(key="ip_address",label="IP address",type="string",placeholder="192.168.1.62"),
   dict(key="port",label="Port",type="number",default=8060)],default_commands=commands("roku-ecp",*nav)),
   description="Controls Roku players and TVs over Wi-Fi."),
 plugin("ps3-bd-remote","PS3 Blu-ray remote","1.1.0",kind="remote",description="Use the Blu-ray remote to control your devices.")]
devices.append(dict(id="5",name="Shield",type="plugin:android-tv",manufacturer="Android TV",model="Plugin",plugin="android-tv",
 config=dict(host="192.168.1.60",port=6466,cert_token="fixture-secret",wake=True,mac="",paired_at=1734800000),
 commands=[dict(c,id="c_%08x"%i) for i,c in enumerate(plugins[0]["device_definition"]["default_commands"])]))
installed=copy.deepcopy([plugins,devices[-1]])
pairs={}
testing={}
names=["Watch TV","Apple TV","Movie night","Play games","Listen to music"]
activities=[dict(id=str(i),name=n,order=i,deviceIds=["1","2",str(i+1)] if i in (2,3) else ["1","2"],
 startSequence=[dict(type="Command",deviceId="1",command="PowerOn",hold=350,custom=42),dict(type="Delay",delay=1500),dict(type="Command",deviceId="2",command="PowerOn"),dict(type="Command",deviceId="1",command="InputHDMI1")],
 stopSequence=[dict(type="Command",deviceId="1",command="PowerOff")],bindings={"extra":"keep"}) for i,n in enumerate(names,1)]
status={"hub_name":"Living Room","role":"admin","auth_enabled":True,"hub_id":"12345678901234-123456",
 "capabilities":["input_switching","device_inputs","input_switching_list","activity_help_fix"]}
state={"activity":"2","state":2}
# HNG_FIXTURE_SCENE: "many" for long names and long lists, "empty" for a new Hub, "operator" for a person without admin rights.
scene=os.environ.get("HNG_FIXTURE_SCENE")
if scene=="many":
    activities[1]["name"]="Watch the late movie in the living room with everyone"
    devices[0].update(name="Living Room Television Above the Fireplace",model="OLED65C4PUA Evo Gallery Edition 2024")
    status["hub_name"]="Downstairs Living Room and Kitchen Hub"
    for i in range(6,31):
        devices.append(dict(copy.deepcopy(devices[1]),id=str(i),name="Bedroom %d Soundbar"%i,plugin=None))
        devices[-1].pop("plugin")
        activities.append(dict(copy.deepcopy(activities[0]),id=str(i),name="Bedroom %d"%i,order=i,deviceIds=["1","2",str(i)]))
if scene=="operator":status["role"]="user"
# How this Hub keeps inputs. HNG_FIXTURE_INPUTS: "list" (default), "inside" (released 4.1.9),
# "none" (older still), or stored data that doesn't match the capabilities: "list-mismatch"
# (4.1.9's data) and "inside-mismatch" (the newer data).
inputs_mode=os.environ.get("HNG_FIXTURE_INPUTS") or "list"
if inputs_mode not in ("list","inside","none","list-mismatch","inside-mismatch"):sys.exit("unknown HNG_FIXTURE_INPUTS")
listed=inputs_mode.startswith("list")
if not listed:status["capabilities"].remove("input_switching_list")
if inputs_mode=="none":
    status["capabilities"]=["activity_help_fix"]
walk=dict(mode="current",open="Source",next="DirectionDown",previous="DirectionUp",confirm="Select",menuDelayMs=600,stepDelayMs=250)
if inputs_mode in ("list","inside-mismatch"):
    devices[0].update(inputSwitching=walk,inputs=[dict(name="TV"),dict(name="HDMI 1",command="InputHDMI1"),dict(name="HDMI 2"),dict(name="HDMI 3")])
elif inputs_mode!="none":
    devices[0].update(inputSwitching=dict(walk,inputs=["TV","HDMI 1","HDMI 2","HDMI 3"]))
if inputs_mode!="none":
    activities[1]["inputTargets"]={"1":"HDMI 1"}
    activities[3]["inputTargets"]={"1":"HDMI 2"}
positions={"1":"HDMI 1"}
if scene=="empty":
    devices.clear();activities.clear();positions.clear();state.update(activity="-1",state=0)

# The checks of payload/source/config_sanitize.c. The older ones are from the tag hub-v4.1.9.
def input_text(s):
    return isinstance(s,str) and 0<len(s.encode())<64 and s[0]!=" " and s[-1]!=" " and not any(ord(c)<32 or c in "\x7f<>" for c in s)
def input_name(s):
    return isinstance(s,str) and 0<len(s.encode())<64 and s[0]!=" " and s[-1]!=" " and not any(ord(c)<32 or 127<=ord(c)<160 for c in s)
def profile_valid(p):
    if not isinstance(p,dict):return False
    m=p.get("mode")
    menu=m in ("fixed","current")
    if m not in ("fixed","current","cycle") and not (m=="direct" and not listed):return False
    if not listed:
        names=p.get("inputs")
        if not isinstance(names,list) or not (1 if m=="direct" else 2)<=len(names)<=32:return False
        if not all(map(input_text,names)) or len(set(names))<len(names):return False
    if m!="direct" and "next" not in p or menu and "open" not in p:return False
    for k,v in p.items():
        if k=="mode" or k=="inputs" and not listed:continue
        if k in ("menuDelayMs","stepDelayMs"):
            if type(v) not in (int,float) or v!=int(v) or not 100<=v<=5000:return False
        elif k=="next" and m!="direct" or k in ("open","confirm") and menu or k=="previous" and m=="current":
            if not input_text(v):return False
        else:return False
    return True
def fold(s):return "".join(c.lower() if c.isascii() else c for c in s)
def command_named(device,name):
    names=[c if isinstance(c,str) else c["name"] for c in device["commands"]]
    return next((n for n in names if fold(n)==fold(name)),None)
def check_inputs(rows,device):
    """The list as the Hub stores it, or the text of its 400."""
    if not isinstance(rows,list):return 'inputs must be a list of {"name", "command"}, or null'
    if len(rows)>32:return "inputs: at most 32 entries (this list has %d)"%len(rows)
    out=[]
    for i,e in enumerate(rows):
        where="inputs[%d]"%i
        if not isinstance(e,dict):return where+": must be an object with name and command"
        name,command=e.get("name"),e.get("command")
        if not input_name(name):return where+": name must be 1 to 63 bytes of UTF-8 text without control characters, and not start or end with a space"
        where+=' "%s": '%name
        if any(fold(o["name"])==fold(name) for o in out):return where+"the name is used twice (case ignored)"
        if command in (None,""):
            # 4.1.9 lists inputs too, but always with a command.
            if not listed or not profile_valid(device.get("inputSwitching")):return where+"command must name a command of the device"
            out.append(dict(name=name));continue
        stored=command_named(device,command) if isinstance(command,str) else None
        if not stored:return where+'command "%s" is not a command of the device'%command
        out.append(dict(name=name,command=stored))
    return out
def save_inputs(device,row):
    """Apply the input fields of a device save. The text of the 400, or None."""
    after=dict(device)
    if "inputSwitching" in row:
        p=row["inputSwitching"]
        if p is not None and not profile_valid(p):return "Invalid inputSwitching mode, commands or delays"
        after.pop("inputSwitching",None)
        if p is not None:after["inputSwitching"]=p
    if "inputs" in row or "inputSwitching" in row and row["inputSwitching"] is None:
        rows=check_inputs(row["inputs"] if "inputs" in row else device.get("inputs"),after) if row.get("inputs",device.get("inputs")) not in (None,"") else []
        if isinstance(rows,str):return rows
        after.pop("inputs",None)
        if rows:after["inputs"]=rows
    if any(after.get(k)!=device.get(k) for k in ("inputs","inputSwitching")):positions.pop(device["id"],None)
    for k in ("inputs","inputSwitching"):
        device.pop(k,None)
        if k in after:device[k]=after[k]
        row.pop(k,None)
def targets_valid(t):
    return isinstance(t,dict) and len(t)<=8 and all(input_text(k) and len(k.encode())<32 and (input_name if listed else input_text)(v) for k,v in t.items())
def menu_names(device):
    if not device or not profile_valid(device.get("inputSwitching")):return []
    return [e["name"] for e in device.get("inputs",[])] if listed else device["inputSwitching"]["inputs"]
bt={"enabled":True}
log=[]
auth={"required":False,"token":"mock-session"}
routes={"plugins":{"ok":True,"platform":"v4","ipv6_available":True,"config_migrations":1,"plugins":plugins,
  "storage":{"total_bytes":25165824,"free_bytes":11534336},"mem_total_kb":126000,"mem_available_kb":58000},
 "plugins/marketplace":{"ok":True,"marketplace":[]},"auth/me":{"auth_enabled":True,"authenticated":True},"status":status,"activities":{"activities":activities},"activity":state,"inventory":{"devices":devices},"bt-status":bt,
 "rf/status":{"slots":[dict(slot=1,active=True,model="companion",name="Harmony Companion",battery={"percent":84}),dict(slot=2,active=True,model="elite",name="Harmony Elite",has_screen=True,battery={"percent":68})]},
 "rf-mapping?slot=2":{"activities":{"2":{"DirectionUp":{"deviceId":"3","command":"Up"},"VolumeMute":{"deviceId":"2","command":"Mute"}}}},"log":log,"now-playing":{"state":"stopped"}}
# Optional shared Companion scenario. Exercise a real drop before the running event.
reconnect = "--reconnect" in sys.argv
# Log what a client sends over its WebSocket too, such as the remote's keys.
socket_log = "--log-socket" in sys.argv
# Opt-in auth lifecycle shared by Swift and Rust. Never record authorization headers.
lifecycle = "--lifecycle" in sys.argv
mode = {"name": "online"}
# Devices with a power toggle that wait for an answer.
asking = []
stats = {"rejected": 0, "attempts": 0, "accepted": 0}
if lifecycle:
    routes["auth/me"]["lifecycle"] = dict(version=1, session_ttl_seconds=86400, session_sliding=False, pat_expires=False)
    auth["required"] = True
started = Event()
release = Event()
issued = 0
connections = 0
if reconnect:
    snapshot = json.loads((Path(__file__).resolve().parents[3] /
                           "tests/fixtures/activity-reconnect.json").read_text())
    auth["required"] = True
    state.update(activity="-1", state=0)

def send_frame(stream, message):
    data = json.dumps(message).encode()
    size = len(data)
    length = bytes([size]) if size < 126 else b"\x7e" + size.to_bytes(2, "big")
    stream.write(b"\x81" + length + data)

# POST /api/plugins/pair (http_api_plugins.c): a failed step answers 400 with its status.
def pair(row):
    p=next((p for p in plugins if p["id"]==row.get("id")),None)
    spec=p and p["manifest"].get("pairing")
    act=row.get("action","start")
    if not spec or (act!="status" and not row.get("host")):
        return {"ok":False,"error":"Missing or invalid plugin id, host or port"},400
    failed={"ok":False,"stage":"error","message":"Device did not respond or pairing timed out"},400
    if spec["type"]=="confirm":
        if act=="start":
            pairs[p["id"]]=0
            return {"ok":True,"stage":"confirm_on_device","timeout_s":spec["timeout_s"]},200
        pairs[p["id"]]=pairs.get(p["id"],0)+1
        if testing.get("pair")=="wait" or pairs[p["id"]]<2:return {"ok":True,"stage":"confirm_on_device"},200
        return {"ok":True,"stage":"done","config":{"client_key":"fixture-key"}},200
    if act=="status":return {"ok":True,"stage":"waiting"},200
    if act=="start":return {"ok":True,"action":"start_pair","stage":"pin"},200
    if row.get("pin")!="12AB34":return failed
    return {"ok":True,"action":"finish_pair","stage":"done","config":{"cert_token":"fixture-key"}},200
# POST /api/plugins/action
def act(row):
    p=next((p for p in plugins if p["id"]==row.get("id")),None)
    if not p:return {"ok":False,"error":"Plugin not installed"},404
    a=row.get("action")
    if a not in ("start","stop","restart","enable","disable"):return {"ok":False,"error":"Action failed or invalid plugin ID"},400
    if a in ("enable","disable"):p["enabled"]=a=="enable"
    p["running"]=a in ("start","restart","enable")
    p["stopped"]=not p["running"]
    old=p.pop("pid",700)
    p.pop("rss_kb",0)
    if p["running"]:p.update(pid=old+1,rss_kb=1480)
    return {"ok":True,"id":p["id"],"action":a,"running":p["running"]},200
def definition(row):
    return next((p["device_definition"] for p in plugins if p["id"]==row.get("plugin")),{"config_fields":[],"default_commands":[]})
# A device save with a plugin (http_api_devices.c): config may be JSON text, missing settings get
# the plugin's defaults, and a declared top-level key changes only that setting.
def save_plugin(row,device=None):
    fields=definition(row)["config_fields"]
    if device is None:
        device=dict(id=str(next(i for i in range(1,999) if all(d["id"]!=str(i) for d in devices))))
        for k in ("name","manufacturer","model","type","plugin"):device[k]=row.get(k,"")
        device["config"]=json.loads(row.get("config") or "{}")
        device["commands"]=json.loads(row.get("commands") or "[]")
        devices.append(device)
    else:
        expected=row.get("expectedPairHost")
        if expected is not None and (device["config"].get("host")!=expected or device["plugin"]!=row["plugin"]):
            return {"ok":False,"error":"Pairing target changed"},400
        for f in fields:
            if f["key"] in row:device["config"][f["key"]]=row[f["key"]]
    for f in fields:
        device["config"].setdefault(f["key"],f.get("default",False if f["type"]=="boolean" else ""))
    return {"ok":True,"deviceId":device["id"],"id":device["id"]},200

def log_socket(stream):
    """Logs each text message of a client as [its action, the rest]. Clients mask theirs."""
    try:
        while head := stream.read(2):
            size = head[1] & 0x7f
            if size > 125:
                size = int.from_bytes(stream.read(2 if size == 126 else 8), "big")
            mask, data = stream.read(4), stream.read(size)
            if head[0] & 0xf == 8:
                return
            if head[0] & 0xf == 1:
                row = json.loads(bytes(b ^ mask[i % 4] for i, b in enumerate(data)))
                log.append([row.pop("action", "ws"), row])
    except (OSError, ValueError, IndexError):
        return

class Hub(BaseHTTPRequestHandler):
 def log_message(self,*args):pass
 def reply(self,v,code=200):
    data=json.dumps(v).encode()
    self.send_response(code)
    self.send_header("Content-Type","application/json")
    self.send_header("Content-Length",str(len(data)))
    self.end_headers()
    self.wfile.write(data)
 def lifecycle_denied(self, write=False):
    if mode["name"] == "offline":
        self.reply({},503)
    elif (mode["name"] == "socket-expired" and self.path == "/ws") or self.headers.get("Authorization") != "Bearer "+auth["token"]:
        if self.headers.get("Authorization"):
            stats["rejected"] += 1
        self.reply({},401)
    elif mode["name"] == "forbidden" and (write or self.path == "/ws"):
        self.reply({},403)
    else:
        return False
    return True
 def do_GET(self):
    if lifecycle:
        # A rejected WebSocket upgrade is still an HTTP/1.1 handshake.
        if self.path == "/ws":
            self.protocol_version = "HTTP/1.1"
        if self.path.startswith("/api/test/"):
            action = self.path.split("/")[-1]
            if action in ("offline","online","forbidden","socket-expired"):
                mode["name"] = action
            elif action == "expire":
                auth.update(token=auth["token"]+"-new")
            elif action in ("hold","deny","ambiguous","delay-logout","issue"):
                mode["name"]=action
            elif action=="waiting":
                return self.reply({"waiting":int(started.is_set())})
            elif action=="issued":
                return self.reply({"requests":issued})
            elif action=="release":
                release.set()
            elif action != "stats":
                return self.reply({},404)
            return self.reply(stats)
        if self.path=="/api/activity" and mode["name"] in ("hold","deny"):
            started.set()
            release.wait(10)
            return self.reply({"activity":"5","state":2},401 if mode["name"]=="deny" else 200)
        if self.lifecycle_denied():
            return
    if self.path=="/api/test/auth":auth.update(required=True)
    if self.path=="/api/test/expire":auth.update(token="expired")
    if auth["required"] and not self.path.startswith("/api/test/") and self.headers.get("Authorization")!="Bearer "+auth["token"]:
        return self.reply({},401)
    if self.path=="/ws":
        key=self.headers["Sec-WebSocket-Key"]+"258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        val=base64.b64encode(hashlib.sha1(key.encode()).digest()).decode()
        self.wfile.write(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: "+val+"\r\n\r\n").encode())
        if reconnect:
            global connections
            connections += 1
            if connections == 1:
                send_frame(self.wfile, {"type":"snapshot", "activity_state":state,
                                        "sleep_timer":{"active":False}, "device_state":[]})
                started.wait(15)
                self.close_connection = True
                return
            running = snapshot["activity_state"]
            state.update(activity=running["activity"], state=running["state"])
            send_frame(self.wfile, snapshot)
            # A duplicate snapshot must also be side-effect free.
            send_frame(self.wfile, snapshot)
            self.connection.settimeout(15)
            try:
                while self.connection.recv(4096):
                    log.append(["unexpected-ws-write", {}])
            except OSError:
                pass
            return
        if socket_log:
            Thread(target=log_socket, args=(self.rfile,), daemon=True).start()
        try:
            told = routes["now-playing"]
            while True:
                if routes["now-playing"] is not told:
                    told = routes["now-playing"]
                    send_frame(self.wfile, dict(told, type="now_playing", ts=int(time.time())))
                for k in ["Ha1","Ha2","Ha3","Ha4","RockerUp","RockerDown"]:
                    for a in ["press","release"]:
                        data=json.dumps(dict(type="button",slot=1,button=k,action=a,source="remote_rf")).encode()
                        self.wfile.write(bytes([129,len(data)])+data)
                        time.sleep(0.72 if a=="press" else 0.45)
        except OSError:return
    if reconnect and self.path=="/api/test/reconnect":
        return self.reply({"connections": connections, "writes":log})
    if self.path=="/api/test/reset":
        log.clear();state.update(activity="2",state=2);status.update(role="admin");bt.clear();bt.update(enabled=True)
        plugins[:]=copy.deepcopy(installed[0]);devices[:]=[d for d in devices if not d.get("plugin")]+[copy.deepcopy(installed[1])]
        pairs.clear();testing.clear()
    if self.path=="/api/test/pair-wait":testing.update(pair="wait")
    if self.path=="/api/test/lose-reply":testing.update(lose=True)
    if self.path=="/api/test/stale-device":devices[-1]["config"]["port"]=7000
    if self.path=="/api/test/masked":devices[-1]["config"]["cert_token"]="********"
    if self.path=="/api/test/operator":status.update(role="user")
    if self.path=="/api/test/stale-inputs":devices[0]["inputSwitching"]=dict(devices[0]["inputSwitching"],stepDelayMs=300)
    if self.path=="/api/test/stale":activities[0]["name"]+="!"
    if self.path=="/api/test/lost":mode["name"]="lost"
    if self.path in ("/api/test/nocode","/api/test/expired"):mode["name"]=self.path.split("/")[-1]
    if self.path.startswith("/api/test/"):return self.reply({})
    if self.path[5:] not in routes:return self.reply({},404)
    self.reply(routes[self.path[5:]])
 def do_DELETE(self):
    if not lifecycle or self.path!="/api/auth/tokens?id=tok_1234abcd":
        return self.reply({},404)
    if self.headers.get("Authorization")!="Bearer pat_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa":
        return self.reply({},401)
    if mode["name"]=="offline":return self.reply({},503)
    if mode["name"]=="ambiguous":return self.reply({"ok":False})
    return self.reply({"ok":True})
 def do_POST(self):
    global issued
    row=json.loads(self.rfile.read(int(self.headers.get("Content-Length",0))) or b"{}")
    route=self.path[5:]
    if route=="auth/token":
        if row=={"username":"alex","password":"demo"}:return self.reply({"access_token":auth["token"], "expires_in":86400})
        return self.reply({},401)
    if lifecycle and route != "auth/tokens":
        stats["attempts"] += 1
        if self.lifecycle_denied(write=True):
            return
        stats["accepted"] += 1
    if reconnect or lifecycle:
        if self.headers.get("Authorization")!="Bearer "+auth["token"]:
            return self.reply({},401)
        if route=="auth/tokens":
            issued+=1
            if mode["name"]=="issue":
                return self.reply({"id":"tok_1234abcd","token":"pat_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"})
            return self.reply({},403)
        if route=="auth/logout":
            if mode["name"]=="delay-logout":
                started.set()
                release.wait(10)
                return self.reply({},503)
            if mode["name"]=="ambiguous":return self.reply({})
            return self.reply({"ok":True})
    if self.path=="/ir/new-device":route="ir/new-device"
    log.append([route,copy.deepcopy(row)])
    if route in ("plugins/pair","plugins/action","ir/new-device") or (route=="device-save" and row.get("plugin")):
        if route=="plugins/pair":answer=pair(row)
        elif route=="plugins/action":answer=act(row)
        else:answer=save_plugin(row,next((d for d in devices if d["id"]==row.get("deviceId")),None))
        # The write is done, but its answer never arrives.
        if testing.pop("lose",False):
            self.close_connection=True
            return self.connection.close()
        return self.reply(*answer)
    if route=="activity-save":
        if "inputTargets" in row and not targets_valid(row["inputTargets"]):
            return self.reply({"ok":False,"error":"inputTargets must map up to eight device IDs to input names"},400)
        if "id" in row:next(a for a in activities if a["id"]==row["id"]).update(row)
        else:
            row["id"]=str(len(activities)+1)
            activities.append(row)
        saved=next(a for a in activities if a["id"]==row["id"])
        kept={k:v for k,v in saved.pop("inputTargets",{}).items() if k in map(str,saved["deviceIds"])}
        if kept:saved["inputTargets"]=kept
    elif route=="device-save" and "deviceId" not in row:
        item=dict(row,id=str(len(devices)+1))
        devices.append(item)
        return self.reply({"ok":True,"deviceId":item["id"]})
    elif route=="commands-batch":
        next(d for d in devices if d["id"]==row["deviceId"])["commands"].extend(row["commands"])
        return self.reply({"ok":True,"count":len(row["commands"])})
    elif route=="activity/help":
        if state["activity"]!=row["activity"]:return self.reply({"ok":False},409)
        asking.clear()
        asking.append("4")
        if mode["name"]=="lost":
            self.close_connection=True
            return
        return self.reply({"ok":True,"activity":row["activity"],"toggleDevices":[{"id":"4","name":"Game console","command":"PowerToggle"}],"devices":[]})
    elif route=="activity/help/answer":
        if row["device"] not in asking:return self.reply({"ok":False},404)
        if mode["name"]=="nocode":return self.reply({"ok":False,"error":"this command has no infrared code"},409)
        if mode["name"]=="expired":return self.reply({"ok":False,"error":"The Help question is no longer valid"},409)
        asking.remove(row["device"])
        if mode["name"]=="lost":
            self.close_connection=True
            return
        return self.reply({"ok":True,"sent":not row["on"]})
    elif route=="device-delete":
        used=[a for a in activities if row["deviceId"] in a["deviceIds"] or any(x.get("deviceId")==row["deviceId"] for x in a["startSequence"]+a["stopSequence"])]
        if used:return self.reply({"ok":False,"users":[{"id":a["id"]} for a in used]},409)
        devices[:]=[d for d in devices if d["id"]!=row["deviceId"]]
    elif route=="device-save":
        device=next(d for d in devices if d["id"]==row["deviceId"])
        problem=save_inputs(device,row)
        if problem:return self.reply({"ok":False,"error":problem},400)
        device.update(row)
    elif route=="input-position":
        key=row.get("deviceId")
        names=menu_names(next((d for d in devices if d["id"]==key),None))
        want=row.get("input","")
        if not names or not isinstance(want,str) or want and want not in names:
            return self.reply({"ok":False,"error":"Unknown device or input"},400)
        if "input" in row and state["state"] in (1,3):
            return self.reply({"ok":False,"error":"Wait for the activity to finish"},409)
        if want:positions[key]=want
        elif "input" in row:positions.pop(key,None)
        return self.reply({"ok":True,"input":positions.get(key,"")})
    elif route=="activity":
        state.update(activity=row["activity"],state=1 if reconnect else 2)
        started.set()
    elif route=="now-playing":routes[route]=dict(row,updated_ts=int(time.time()))
    elif route=="poweroff":state.update(activity="-1",state=0)
    elif route=="bt-bd-remote":bt["bd_remote"]={"addr":"AA:BB:CC:DD:EE:FF"}
    elif route!="ir-send":return self.reply({},404)
    self.reply({"ok":True})
if __name__ == "__main__":
    server=ThreadingHTTPServer(("127.0.0.1",int(sys.argv[1]) if len(sys.argv)>1 else 18189),Hub)
    print(server.server_port,flush=True)
    server.serve_forever()
