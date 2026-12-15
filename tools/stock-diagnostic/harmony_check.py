"""Read-only Harmony backup checks. Standard Python 3.10+ and OpenSSH."""
import argparse
import ipaddress
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

# Only constants below generate shell code. No CLI values enter this program.
APPS = "sh uname cat test printf grep ls find stat tar busybox mkdir chmod rm rmdir sha256sum md5sum wc dd readlink".split()
BASIC = {
    "mips": 'test "$(uname -m)" = mips',
    "kernel26": "uname -r | grep -q '^2[.]6[.]'",
    "kernel6": "uname -r | grep -q '^6[.]'",
    "ng_marker": "test -e /data/harmony",
    "id_read": "test -r /sys/class/net/ath0/address",
    "tmp_dir": "test -d /tmp", "tmp_access": "test -x /tmp",
    "tmp_writable": "test -w /tmp", "tmp_mount": "grep -q ' /tmp ' /proc/mounts",
    "tmp_noexec": "grep -q ' /tmp .*noexec' /proc/mounts",
    "printf_nul": r"printf '\000'", "find_nul": "find /bin/sh -print0",
    "ls_flags": "ls -A -d /bin", "cat_read": "cat /proc/version",
    "link_test": "test ! -L /", "cache_tool": "test -x /cache/bin/busybox",
    "tmp_tool": "test -e /tmp/busybox", "tmp_list": "test -r /tmp",
}
ROOTS = ("cache","data")
DIRS = {"dir":"-d","read":"-r","enter":"-x","notlink":"! -L"}
STATS = {"path":"stat","bb":"/bin/busybox stat","ubb":"/usr/bin/busybox stat"}
TARS = {"path":"tar","bin":"/bin/tar","usr":"/usr/bin/tar",
        "bb":"/bin/busybox tar","ubb":"/usr/bin/busybox tar"}
SAMPLES = {"null":"dev/null","hosts":"etc/hosts","regular":"etc/passwd","shell":"bin/sh"}
FMT = "'%f %u %g %s %Y %i %d %h %Z'"
HEADER = r"""
PATH=/bin:/usr/bin:/sbin:/usr/sbin
LC_ALL=C
export PATH LC_ALL
cd / || exit 71
echo HNG1
residue=unknown
if test -d /tmp && test ! -L /tmp && test -r /tmp && test -x /tmp; then
    residue=unseen
    for p in /tmp/hng-backup-*; do
        if test -L "$p"; then residue=entry; break; fi
        if test -e "$p"; then
            residue=entry
            if test -d "$p" && test -e "$p/busybox"; then residue=helper; break; fi
        fi
    done
fi
echo "residue $residue"
set -f
shape() {
    tag=$1
    shift
    fields=$("$@" 2>/dev/null)
    status=$?
    set -- $fields
    n=$#
    valid=bad
    if test "$status" = 0 && test "$n" = 9; then
        valid=ok
        case "$1" in ''|*[!0-9a-fA-F]*|?????????*) valid=bad;; esac
        shift
        for v in "$@"; do
            case "$v" in ''|*[!0-9]*|?????????????????????*) valid=bad;; esac
        done
    fi
    echo "$tag $n/$valid"
}
"""

def build():
    lines = [HEADER]
    keys = ["residue"]
    def add(label, command):
        keys.append(label)
        lines.extend(['err=$( ( '+command+' ) 2>&1 >/dev/null )',
                      'code=$?', 'if test -n "$err"; then code="$code!"; fi',
                      'echo "'+label+' $code"'])
    for app in APPS:
        add("cmd."+app,"command -v "+app)
    for k,c in BASIC.items():
        add(k,c)
    for root in ROOTS:
        for name,opt in DIRS.items():
            add(root+"."+name,"test "+opt+" "+root)
        add(root+".mount","grep -q ' /"+root+" ' /proc/mounts")
        lines.append("if test -d "+root+" && test ! -L "+root+"; then")
        for name,cmd in STATS.items():
            tag=root+"."+name
            add(tag+".simple",cmd+" -c '%s' "+root)
            full=cmd+" -c "+FMT+" "+root
            add(tag+".full",full)
            keys.append(tag+".shape")
            lines.append("shape "+tag+".shape "+full)
        lines.append("fi")
    for sample,path in SAMPLES.items():
        cond="test -c dev/null" if sample=="null" else "test -f "+path
        add("sample."+sample,cond)
        lines.append("if "+cond+"; then")
        for name,cmd in TARS.items():
            add("tar."+name+"."+sample,cmd+" -cf - "+path)
            if sample=="null":
                # Classify the prior stderr locally. No stderr text is returned.
                tag="null."+name
                keys.append(tag)
                lines.extend([
                    'case "$err" in',
                    '  "") kind=clean;;',
                    '  *[Ss]ocket*|*[Dd]evice*|*[Ss]pecial*|*[Ii]gnor*|*[Ss]kip*) kind=skip;;',
                    '  *"not found"*) kind=missing;;',
                    '  *"denied"*) kind=denied;;',
                    '  *) kind=other;;',
                    'esac',
                    'bytes=unknown',
                    'if command -v wc >/dev/null 2>&1 && test "$code" != "127!"; then',
                    '  count=$('+cmd+' -cf - dev/null 2>/dev/null | wc -c 2>/dev/null)',
                    '  set -- $count',
                    '  if test "$#" = 1; then bytes=$1; fi',
                    'fi',
                    'echo "'+tag+' $kind/$bytes"'])
        lines.append("fi")
    lines.append("echo HNG_END")
    return ("\n".join(lines)+"\n").encode("ascii"),keys

PROGRAM,KEYS=build()

def parse(raw):
    # Only emit recognized labels and narrowly typed values. Never show raw output.
    values={}
    started=done=extra=False
    for line in raw.decode("ascii","replace").splitlines():
        if line=="HNG1" and not started:
            started=True
            continue
        if started and line=="HNG_END":
            done=True
            break
        k,_,v=line.partition(" ")
        pattern = ("unknown|entry|helper|unseen" if k=="residue" else
                   "(?:clean|skip|missing|denied|other)/(?:unknown|[0-9]{1,7})" if k.startswith("null.") else
                   "[0-9]{1,3}/(?:ok|bad)" if k.endswith(".shape") else "[0-9]{1,3}!?")
        if started and k in KEYS and k not in values and re.fullmatch(pattern,v):
            values[k]=v
        else:
            extra=True
    if not started:
        return ["Remote checks did not start"],False
    def val(k):
        return values.get(k,"-")
    rows=["0=success  !=stderr  -=skipped/missing","Previous helper check "+val("residue")]
    for label,found in [("Found",True),("Unavailable or unchecked",False)]:
        names=[a for a in APPS if (val("cmd."+a).rstrip("!")=="0")==found]
        if names:
            rows.append(label+" "+" ".join(names))
    basic=list(BASIC)
    for i in range(0,len(basic),5):
        rows.append(" ".join(k+"="+val(k) for k in basic[i:i+5]))
    for root in ROOTS:
        rows.append(root+" "+" ".join(k+"="+val(root+"."+k) for k in [*DIRS,"mount"]))
    rows.append("stat simple/full/fields/shape")
    for r in ROOTS:
        for n in STATS:
            tag=r+"."+n
            rows.append(tag+" "+"/".join(val(tag+"."+s) for s in ("simple","full","shape")))
    rows.append("tar null/hosts/regular/shell + null warning/bytes")
    for n in TARS:
        rows.append(n+" "+"/".join(val("tar."+n+"."+s) for s in SAMPLES)+" "+val("null."+n))
    if extra:
        rows.append("Unexpected output suppressed")
    required=["residue",*BASIC]+["cmd."+a for a in APPS]
    for r in ROOTS:
        required.extend(r+"."+k for k in [*DIRS,"mount"])
        if val(r+".dir")==val(r+".notlink")=="0":
            required.extend(k for k in KEYS if k.startswith(r+"."))
    for sample in SAMPLES:
        required.append("sample."+sample)
        if val("sample."+sample)=="0":
            required.extend("tar."+name+"."+sample for name in TARS)
            if sample=="null":
                required.extend("null."+name for name in TARS)
    return rows,done and all(k in values for k in required)

def reason(err):
    for terms,label in [
        (("host identification has changed","offending "), "Host identity mismatch. Stop. Keep existing records."),
        (("host key verification failed","no matching host key"), "Host trust or algorithm failed. Stop. Keep existing records."),
        (("bad permissions","unprotected private key","invalid format","load key"), "Local key unreadable or rejected"),
        (("permission denied",), "Owner authentication rejected or key locked"),
        (("connection reset","connection closed","kex_exchange"), "SSH connection interrupted"),
        (("connection refused",), "SSH service refused connection"),
        (("timed out","no route","unreachable"), "SSH timeout or network unavailable"),
        (("bad configuration","unsupported option"), "Unsupported OpenSSH option")]:
        if any(s.encode() in err.lower() for s in terms):
            return label
    return "SSH or remote shell error"

def diagnose(ip,key,known):
    try:
        a=ipaddress.IPv4Address(ip)
    except ValueError:
        return ["Invalid IPv4 address"],False
    if not any(a in ipaddress.ip_network(n) for n in ("10.0.0.0/8","172.16.0.0/12","192.168.0.0/16")):
        return ["Private LAN IPv4 address required"],False
    ssh=(Path(os.environ.get("SystemRoot",r"C:\Windows"))/"System32/OpenSSH/ssh.exe"
         if os.name=="nt" else shutil.which("ssh"))
    issues=[]
    if not ssh or not Path(ssh).is_file():
        issues.append("OpenSSH client missing")
    for p,label in ((key,"Owner key"),(known,"Host record file")):
        if not p.is_file() or not p.stat().st_size:
            issues.append(label+" missing or empty")
    if key.suffix.lower()==".pub" or key.resolve()==known.resolve():
        issues.append("Check owner key and host record selection")
    record=known.absolute().as_posix()
    if any(c in record for c in '"\r\n%$\\'):
        issues.append("Unsupported host record path")
    if issues:
        return issues,False
    opts=["BatchMode=yes","IdentitiesOnly=yes","IdentityAgent=none","PreferredAuthentications=publickey",
          "StrictHostKeyChecking=yes","GlobalKnownHostsFile=none",'UserKnownHostsFile="'+record+'"',
          "UpdateHostKeys=no","ClearAllForwardings=yes","ForwardAgent=no","ConnectionAttempts=1",
          "ConnectTimeout=12","ServerAliveInterval=8","ServerAliveCountMax=2","LogLevel=ERROR"]
    cmd=[str(ssh),"-F","none","-T",*[item for opt in opts for item in ("-o",opt)],
         "-i",str(key.absolute()),"root@"+str(a),"sh -s"]
    out=["Local SSH client and files present"]
    try:
        result=subprocess.run(cmd,input=PROGRAM,capture_output=True,timeout=65,check=False)
    except subprocess.TimeoutExpired as exc:
        out.append("SSH deadline reached")
        if exc.stdout:
            out.extend(parse(exc.stdout)[0])
        return out,False
    if result.returncode==255:
        out.append(reason(result.stderr))
        if b"HNG1" in result.stdout:
            out.extend(parse(result.stdout)[0])
        return out,False
    if b"HNG1" in result.stdout:
        out.append("SSH authenticated with existing trust")
    if result.stderr:
        out.append("SSH or shell stderr suppressed")
    rows,ok=parse(result.stdout)
    return out+rows,ok and result.returncode==0

def main():
    folder=Path.home()/".ssh"
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--hub-ip",required=True)
    ap.add_argument("--key",type=Path,default=folder/"harmony_owner_ed25519")
    ap.add_argument("--known-hosts",type=Path,default=folder/"known_hosts")
    args=ap.parse_args()
    print("Checking existing SSH access. Allow up to 65 seconds.",flush=True)
    try:
        rows,ok=diagnose(args.hub_ip,args.key,args.known_hosts)
    except KeyboardInterrupt:
        rows,ok=["Cancelled"],False
    except Exception:
        rows,ok=["Local diagnostic error. Details suppressed for privacy."],False
    print("BEGIN HARMONY CHECK 1.0")
    print(*rows,sep="\n")
    print("Checks completed" if ok else "Checks incomplete")
    print("Diagnostic only. No backup made. Stop before installation.")
    print("END HARMONY CHECK")
    return 0 if ok else 1

if __name__=="__main__":
    sys.exit(main())
