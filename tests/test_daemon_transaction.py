#!/usr/bin/env python3
"""Exercise the maintenance worker on an isolated Linux host with synthetic daemons."""
from hashlib import sha256
from pathlib import Path
import os
import select
import signal
import shlex
import sys
import subprocess
import time

if __name__ != "__main__":
    import unittest
    raise unittest.SkipTest("Opt-in isolated container only")

shell = ["bash"]
if not Path("/.dockerenv").exists() or os.getenv("TEST_MOCK_HUB") != "1":
    raise SystemExit("Run only inside the test container")
assert {p.name for p in Path("/sys/class/net").iterdir()} == {"lo"}
assert not Path("/data/harmony").exists()
if Path("/review-shell/busybox").is_file():
    import json
    import shutil
    lib = Path("/tmp/target/lib")
    lib.mkdir(parents=True)
    for file in Path("/libraries").glob("*.so"):
        shutil.copyfile(file, lib/file.name)
        (lib/file.name).chmod(0o755)
    for name, target in json.loads(Path("/links.json").read_text()).items():
        (lib/name).symlink_to(target)
    shutil.copyfile("/review-shell/busybox","/tmp/busybox")
    Path("/tmp/busybox").chmod(0o755)
    shell = ["qemu-mips","-L","/tmp/target","/tmp/busybox","sh"]
binary = Path("/data/harmony/bin/hub_daemon")
binary.parent.mkdir(parents=True)
init = Path("/data/harmony/init.sh")
init.write_bytes(b"fixture")
Path("/etc/harmony").mkdir()
Path("/etc/harmony/platform").write_text("v4")
state = Path("/tmp/activity_state")
state.write_text("idle")
Path("/tmp/current_activity").write_text("-1")
lock = Path("/tmp/ota_update.lock")
worker = Path("/worker.sh")
for version in ["before", "after"]:
    subprocess.run(["gcc", "-static", "-x", "c", "-", "-o", "/tmp/" + version],
                   input=('#include <unistd.h>\nconst char *v = "'+version+
                          '"; int main(void) { for (;;) pause(); }').encode(), check=True)
old, new = [Path("/tmp/"+s).read_bytes() for s in ("before","after")]
digest = lambda b: sha256(b).hexdigest()
binary.write_bytes(old)
binary.chmod(0o755)
supervisor = subprocess.Popen(["bash", "-c",
    'echo $$ > /tmp/harmony_supervisors.pid; while :; do /data/harmony/bin/hub_daemon; sleep 0.1; done'],
    start_new_session=True, stderr=subprocess.DEVNULL)

def is_running(expected):
    pid = subprocess.check_output(["pidof", "hub_daemon"]).decode().strip()
    assert Path("/proc/"+pid+"/exe").read_bytes()==expected
    assert binary.read_bytes()==expected

def run(case, current, incoming):
    is_running(current)
    if case=="busy": state.write_text("running")
    if case=="locked": lock.mkdir()
    if case=="stale": Path("/data/harmony/bin/.daemon-update").mkdir()
    p = subprocess.Popen(shell + [str(worker),digest(current),digest(incoming),str(len(incoming)),digest(init.read_bytes())],
                         stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    def send(data):
        p.stdin.write(data)
        p.stdin.flush()
    def expect(line):
        assert select.select([p.stdout], [], [], 12)[0], case
        result=p.stdout.readline().strip()
        assert result==line,(case,result,p.poll(),p.stderr.read(220) if not result else b"")
    if case not in ("busy","locked","stale"):
        send(incoming if case!="corrupt" else incoming[:-1]+bytes([incoming[-1]^1]))
        if case!="corrupt":
            expect(b"STAGED")
            is_running(current)
            if case=="busy-after-stage":state.write_text("starting")
            if case!="disconnect-before":
                send(b"SWITCH\n")
                if case!="busy-after-stage":
                    expect(b"VERIFY")
                    is_running(incoming)
                    if case=="commit":send(b"COMMIT\n")
                    elif case=="failed-sign-in":send(b"ROLLBACK\n")
    p.stdin.close()
    if case in ("failed-sign-in","disconnect-after"):expect(b"RESTORED")
    assert p.wait(timeout=10)==0 if case=="commit" else p.wait(timeout=10)!=0
    if case=="locked":lock.rmdir()
    if case=="stale":Path("/data/harmony/bin/.daemon-update").rmdir()
    assert not lock.exists()
    assert not Path("/data/harmony/bin/.daemon-update").exists()
    state.write_text("idle")
    is_running(incoming if case=="commit" else current)
    print("PASS",case,flush=True)

try:
    time.sleep(.3)
    for scenario in ("busy","locked","stale","corrupt","disconnect-before","busy-after-stage",
                     "failed-sign-in","disconnect-after","commit"):
        run(scenario,old,new)
    run("commit",new,old)
    print("PASS explicit reversion",flush=True)
    if Path("/tools/review_daemon_update.py").exists():
        sys.path.insert(0,"/tools")
        from review_daemon_update import transaction, Stop

        def client(case, current, incoming):
            def confirm(stage, data):
                is_running(data)
                if stage == case:
                    raise Stop("simulated rejection")
            remote = shlex.join(shell + ["-c", worker.read_text(), "hng-daemon",
                                 digest(current),digest(incoming),str(len(incoming)),digest(init.read_bytes())])
            try:
                transaction(["sh","-c",remote],
                            incoming,lambda:confirm("before",current),lambda:confirm("after",incoming))
                assert case=="commit"
            except Stop as error:
                assert case!="commit" and str(error)=="simulated rejection"
            is_running(incoming if case=="commit" else current)
            assert not lock.exists()
            assert not Path("/data/harmony/bin/.daemon-update").exists()
            print("PASS client",case,flush=True)

        client("before",old,new)
        client("after",old,new)
        client("commit",old,new)
        client("commit",new,old)
finally:
    os.killpg(supervisor.pid,signal.SIGTERM)
    supervisor.wait(timeout=5)
