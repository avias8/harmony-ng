#!/usr/bin/env python3
"""Back up an already authorized Logitech Hub or check a local stock TAR.

Setup 0.50.0 preview. Python 3.10+ and OpenSSH. No upload, installation or restore.
The local verifier never contacts a Hub and never extracts files.
"""
from __future__ import annotations

import argparse
import collections
import stat
import datetime
import hashlib
import ipaddress
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile
from dataclasses import dataclass

BLOCK = tarfile.BLOCKSIZE
MAX_BYTES = 128 * 1024 * 1024


class BackupError(Exception):
    """A user-facing failure, with no remote output or private file names."""


@dataclass(frozen=True)
class Checked:
    size: int
    entries: int
    sha256: str
    empty_cache: bool = False


def verify(path: Path, *, empty_cache=False, expected=None) -> Checked:
    """Read a bounded USTAR without extraction. Check explicit roots and every member."""
    members = {}
    roots = set()
    end = 0
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        size = os.fstat(stream.fileno()).st_size
        if size % BLOCK or not 2 * BLOCK <= size <= MAX_BYTES:
            raise BackupError("Incomplete or oversized TAR.")
        try:
            # Parse raw headers rather than expanding extension records, links or sparse files.
            while True:
                block = stream.read(BLOCK)
                if len(block) != BLOCK:
                    raise BackupError("Missing TAR end markers.")
                if not any(block):
                    break
                item = tarfile.TarInfo.frombuf(block, "utf-8", "surrogateescape")
                name = item.name
                parts = name.split("/")
                if (not parts or parts[0] not in ("cache", "data") or len(members) >= 16384
                        or name in members or any(p in ("", ".", "..") for p in parts)
                        or "\\" in name or ":" in name or any(ord(c) < 32 or ord(c) == 127 for c in name)
                        or item.type not in (tarfile.REGTYPE, tarfile.AREGTYPE, tarfile.DIRTYPE)
                        or (item.isdir() and item.size) or item.size < 0 or item.size > size):
                    raise BackupError("Unexpected path, size or file type in the settings archive.")
                members[name] = None if item.isdir() else item.size
                if item.isfile() and item.size:
                    roots.add(parts[0])
                end = stream.tell() + ((item.size + BLOCK - 1) // BLOCK) * BLOCK
                if end > size:
                    raise BackupError("A file in the archive was cut off.")
                stream.seek(end)
        except (tarfile.TarError, ValueError, OverflowError, EOFError):
            raise BackupError("Invalid or incomplete settings TAR.") from None
        if size - end < 2 * BLOCK or any(any(chunk) for chunk in iter(lambda: stream.read(65536), b"")):
            raise BackupError("The TAR end markers are incomplete or there is trailing data.")
        if (not all(root in members and members[root] is None for root in ("cache", "data"))
                or "data" not in roots or ("cache" not in roots and not empty_cache)):
            raise BackupError("Expected readable files in both /cache and /data, or live proof of an empty /cache.")
        if empty_cache and any(n.startswith("cache/") for n in members):
            raise BackupError("The cache changed while copying.")
        for name in members:
            parent, _, _ = name.rpartition("/")
            if parent and (parent not in members or members[parent] is not None):
                raise BackupError("A parent directory is missing.")
        if expected is not None and expected != members:
            raise BackupError("Archive and Hub inventories differ.")
        # Read every byte including file bodies and verify the two zero blocks above.
        stream.seek(0)
        for chunk in iter(lambda: stream.read(256 * 1024), b""):
            digest.update(chunk)
        if stream.tell() != size:
            raise BackupError("The archive changed during verification.")
    return Checked(size, len(members), digest.hexdigest(), empty_cache)


def local_ip(value: str) -> str:
    try:
        addr = ipaddress.IPv4Address(value)
    except ValueError:
        raise argparse.ArgumentTypeError("Enter the Hub's local IPv4 address.") from None
    if not any(addr in ipaddress.ip_network(net) for net in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")):
        raise argparse.ArgumentTypeError("Use the Hub's private LAN address.")
    return str(addr)


def ssh_command(host: str, key: Path | None, known: Path | None) -> list[str]:
    """Use one existing identity and only host records the owner already trusts."""
    folder = Path.home() / ".ssh"
    if key is None:
        choices = [p for p in folder.glob("harmony_owner_*") if p.is_file()
                   and not p.name.endswith((".pub", ".bak", "~"))]
        if len(choices) != 1:
            raise BackupError("Select one existing Harmony owner key with --key PATH.")
        key = choices[0]
    key = key.expanduser().absolute()
    if not key.is_file() or key.name.endswith(".pub"):
        raise BackupError("Choose an existing private owner key with --key PATH.")
    if known is None:
        known = Path(os.environ.get("HARMONY_KNOWN_HOSTS") or folder / "harmony_ng_known_hosts")
    known = known.expanduser().absolute()
    if not known.is_file() or not known.stat().st_size:
        raise BackupError("A trusted SSH host record is required. Select it with --known-hosts PATH.")
    record = known.as_posix()
    if any(c in record for c in '"\r\n%$\\'):
        raise BackupError("Choose a known-hosts path without SSH expansion characters.")
    return [
        "ssh", "-F", "none", "-T", "-o", "PreferredAuthentications=publickey",
        "-o", "LogLevel=ERROR", "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
        "-o", "StrictHostKeyChecking=yes", "-o", "UpdateHostKeys=no",
        "-o", "GlobalKnownHostsFile=none", "-o", f'UserKnownHostsFile="{record}"',
        "-o", "ConnectTimeout=12", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3",
        "-i", str(key), f"root@{host}",
    ]


def run(ssh: list[str], command: str, identity: bytes = b"", **kwargs):
    # Send the expected ID on stdin, never on a process command line.
    if identity:
        command = SAME_HUB + command
    return subprocess.run([*ssh, command], input=identity, stderr=subprocess.PIPE, **kwargs)


# Same stable hardware identifier used by the ordinary configuration backup.
# Keep its value out of messages and file names. Recheck on the actual TAR connection.
CHECK = ("test -d /cache && test -d /data && test ! -L /cache && test ! -L /data && test ! -e /data/harmony && "
         "uname -m && uname -r && cat /sys/class/net/ath0/address")


def identify(ssh: list[str]) -> bytes:
    result = run(ssh, CHECK, stdout=subprocess.PIPE, timeout=30)
    if result.returncode == 255:
        detail = (result.stderr or b"").lower()
        if b"host key verification failed" in detail or b"host identification has changed" in detail:
            raise BackupError("SSH host trust failed. Check the existing trusted file and selected Hub. "
                              "Do not delete or replace a host record.")
        if b"permission denied" in detail:
            raise BackupError("SSH owner key was not accepted. Confirm existing authorized access.")
        raise BackupError("SSH unavailable. Wait for the Hub to finish starting, then check the "
                          "address, existing owner key and trusted host record before retrying.")
    if result.returncode or result.stderr or not re.fullmatch(
            rb"mips[0-9a-z_]*\n2\.6\.[0-9]+[0-9A-Za-z._+-]*\n(?:[a-fA-F0-9]{2}:){5}[a-fA-F0-9]{2}\n?",
            result.stdout):
        raise BackupError("Could not confirm a Logitech stock Hub. Check the address and firmware.")
    if result.stdout.splitlines()[-1].lower() in (b"ff:ff:ff:ff:ff:ff", b"00:00:00:00:00:00"):
        raise BackupError("Could not confirm the Hub's identity.")
    return result.stdout.strip()


# A failed identity guard must never look like a missing program. Normalize only
# the archive probes to exit 1. OpenSSH uses 255 for a connection failure.
SAME_HUB = ('read arch && read kernel && read interface && '
            'current="$(' + CHECK + ')" && test "$current" = "$arch\n$kernel\n$interface" '
            '|| exit 73; ')

# Fixed paths only. Do not run an old utility left in a writable Hub folder.
NATIVE_TAR = ("/bin/tar", "/usr/bin/tar", "/bin/busybox tar", "/usr/bin/busybox tar")
CACHE = "test -r /cache && test -x /cache && grep -q ' /cache ' /proc/mounts && LC_ALL=C ls -A /cache"
LIST = "cd / && find cache data -print0"
NO_NATIVE = ("No working built-in TAR or complete read-only file inventory with metadata was confirmed. "
             "Nothing was uploaded. Stop before installation.")
CHILDREN = (r''' && test -r . && test -x . && for f in * .[!.]* ..?*; do '''
            r'''if test -e "$f" || test -L "$f"; then printf '%s\000' "$f" || exit 1; fi; '''
            r'''done && printf '\000' '''.rstrip())


def response(ssh, identity, command, phase, *, target=subprocess.PIPE, timeout=30):
    try:
        result = run(ssh, command, identity, stdout=target, timeout=timeout)
    except subprocess.TimeoutExpired:
        raise BackupError(f"The {phase} timed out. No backup was made.") from None
    if result.returncode == 255:
        raise BackupError(f"SSH disconnected during the {phase}. Check the existing trusted connection.")
    if result.returncode == 73:
        raise BackupError("Hub identity changed or was unavailable. Check the same stock Hub.")
    if result.returncode < 0:
        raise BackupError("SSH stopped. No backup was made.")
    return result


def tar_probe(program):
    # BusyBox can skip the dev/null device with status 0 and a warning.
    # Keep in sync with app/core/src/hub/stock_export.rs.
    return ('cd / && for sample in etc/hosts etc/issue proc/version; do '
            'if test -f "$sample" && test ! -L "$sample" && test -r "$sample"; then '
            f'{program} -cf - "$sample"; exit $?; fi; done; exit 1')


def native_tar(ssh: list[str], identity: bytes) -> str | None:
    """A missing program can fall back. A failed connection or changed Hub cannot."""
    for program in NATIVE_TAR:
        cmd = tar_probe(program)
        reply = response(ssh, identity, cmd, "archive check")
        size = len(reply.stdout)
        if not reply.returncode and not reply.stderr and 1536 <= size <= 65536 and size % 512 == 0:
            return program
    return None


def cache_empty(ssh, identity):
    r = response(ssh, identity, CACHE, "cache check")
    return None if r.returncode or r.stderr else not r.stdout


def guarded(name):
    parts = name.split("/")
    if (parts[0] not in ("cache", "data") or any(s in ("", ".", "..") for s in parts)
            or not re.fullmatch(r"[a-zA-Z0-9/ _+.,@%=()-]{1,100}", name)):
        raise BackupError("Unsupported file name in the settings folders.")
    return "cd /" + "".join(" && test ! -L '" + "/".join(parts[:i]) + "'"
                             for i in range(1, len(parts) + 1))


def metadata(ssh, identity, name):
    cmd = guarded(name) + f" && stat -c '%f %u %g %s %Y %i %d %h %Z' '{name}'"
    result = response(ssh, identity, cmd, "metadata check")
    tokens = result.stdout.split()
    if result.returncode or result.stderr or len(tokens) != 9:
        raise BackupError("No working built-in file metadata reader. No tool was uploaded." if result.returncode in (0, 126, 127)
                          else "Couldn't read complete Hub file metadata. Stop before installation.")
    if not re.fullmatch(rb"[0-9A-Fa-f]{1,8}", tokens[0]) or not all(
            re.fullmatch(rb"[0-9]{1,20}", t) for t in tokens[1:]):
        raise BackupError(NO_NATIVE)
    meta = (int(tokens[0], 16), *(int(t) for t in tokens[1:]))
    mode, _, _, size, _, _, _, links, _ = meta
    if not stat.S_ISDIR(mode) and (not stat.S_ISREG(mode) or links != 1 or size > MAX_BYTES):
        raise BackupError("The Hub contains an unsupported item. No backup was made.")
    return meta


def listing(data):
    if not data.endswith(b"\0") or len(data) > 1024 * 1024:
        raise BackupError(NO_NATIVE)
    try:
        return data[:-1].decode("ascii").split("\0")
    except UnicodeError:
        raise BackupError("Unsupported file name. Stop before installation.") from None


def inventory(ssh, identity):
    result = response(ssh, identity, LIST, "file list")
    shell = result.returncode in (1, 2, 126, 127) and not result.stdout
    if not shell and (result.returncode or result.stderr):
        raise BackupError("The Hub could not provide a complete file list. Stop before installation.")
    queue = collections.deque(["cache", "data"] if shell else listing(result.stdout))
    records = {}
    while queue:
        if len(records) + len(queue) > 4096:
            raise BackupError("Too many settings entries for this preview.")
        name = queue.popleft()
        parent = name.rpartition("/")[0]
        if name in records or (parent and (parent not in records or not stat.S_ISDIR(records[parent][0]))):
            raise BackupError("The Hub file list is incomplete or ambiguous.")
        meta = metadata(ssh, identity, name)
        if (not parent and not stat.S_ISDIR(meta[0])) or (parent and records[parent][6] != meta[6]):
            raise BackupError("A folder is missing or the settings include another volume.")
        records[name] = meta
        if shell and stat.S_ISDIR(meta[0]):
            cmd = guarded(name) + f" && cd '{name}'" + CHILDREN
            r = response(ssh, identity, cmd, "folder list")
            if r.returncode or r.stderr or not r.stdout.endswith(b"\0"):
                raise BackupError(NO_NATIVE)
            if r.stdout != b"\0":
                for child in listing(r.stdout[:-1]):
                    if "/" in child:
                        raise BackupError("A folder listing could not be verified.")
                    queue.append(name + "/" + child)
    if not {"cache", "data"}.issubset(records):
        raise BackupError("Missing /cache or /data.")
    return records


def file_sizes(records):
    return {n: None if stat.S_ISDIR(m[0]) else m[3] for n, m in records.items()}


def check_sizes(records, empty):
    sizes = file_sizes(records)
    if (not any(n.startswith("data/") and v for n, v in sizes.items())
            or (not empty and not any(n.startswith("cache/") and v for n, v in sizes.items()))
            or (empty and any(n.startswith("cache/") for n in sizes))):
        raise BackupError("Cannot confirm the complete contents of /cache and /data.")
    if sum(BLOCK + (((n or 0) + BLOCK - 1) // BLOCK) * BLOCK for n in sizes.values()) + 2*BLOCK > MAX_BYTES:
        raise BackupError("The settings exceed the supported archive size.")


def copy_files(ssh, identity, records, out):
    """One fixed read per regular file. The computer writes USTAR headers and padding."""
    sizes = file_sizes(records)
    for name, meta in sorted(records.items()):
        mode, uid, gid, size, modified, *_ = meta
        h = tarfile.TarInfo(name)
        h.mode, h.uid, h.gid, h.mtime = stat.S_IMODE(mode), uid, gid, modified
        h.type = tarfile.DIRTYPE if stat.S_ISDIR(mode) else tarfile.REGTYPE
        h.size = sizes[name] or 0
        try:
            out.write(h.tobuf(format=tarfile.USTAR_FORMAT))
        except (ValueError, OverflowError):
            raise BackupError("Some metadata cannot be stored safely in the archive.") from None
        if h.isdir():
            continue
        if metadata(ssh, identity, name) != meta:
            raise BackupError("The settings changed. Wait for the Hub to be idle and retry.")
        out.flush()
        start = out.tell()
        cmd = guarded(name) + f" && test -f '{name}' && cat '{name}'"
        r = response(ssh, identity, cmd, "copy", target=out, timeout=120)
        if r.returncode or r.stderr or out.seek(0, os.SEEK_END) != start + size:
            raise BackupError("The Hub did not return a complete settings file. Stop before installation.")
        out.write(bytes((-size) % BLOCK))
    if inventory(ssh, identity) != records:
        raise BackupError("The Hub inventory changed. Wait for the Hub to be idle and retry.")
    out.write(bytes(2 * BLOCK))


def publish(part: Path, directory: Path, stamp: str, checked: Checked) -> Path:
    """Reserve both names exclusively. Never overwrite any previous recovery file."""
    for number in range(1000):
        suffix = f"_{number:03}" if number else ""
        dest = directory / f"stock_hub_backup_{stamp}{suffix}.tar"
        checksum = dest.with_suffix(".tar.sha256")
        if os.path.lexists(dest):
            continue
        line = f"{checked.sha256}  {dest.name}\n".encode("ascii")
        try:
            fd = os.open(checksum, os.O_CREAT | os.O_EXCL | os.O_WRONLY | getattr(os, "O_BINARY", 0), 0o600)
        except FileExistsError:
            continue
        linked = done = False
        try:
            with os.fdopen(fd, "wb") as f:
                f.write(line)
                f.flush()
                os.fsync(f.fileno())
            try:
                os.link(part, dest)
            except FileExistsError:
                continue
            except OSError:
                raise BackupError("Cannot finalize the backup. Use a private local disk with hard link support.") from None
            linked = True
            if (checksum.read_bytes() != line or not os.path.samefile(dest, part)
                    or checked_file(dest, empty_cache=checked.empty_cache) != checked):
                raise BackupError("The final copy did not match its checksum.")
            done = True
            return dest
        finally:
            if not done:
                if linked and dest.is_file() and os.path.samefile(dest, part):
                    dest.unlink()
                checksum.unlink(missing_ok=True)
    raise BackupError("Too many backups with the same time. Try again shortly.")


def default_directory() -> Path:
    local = os.environ.get("LOCALAPPDATA") if os.name == "nt" else None
    if os.name == "nt" and not local:
        raise BackupError("Choose a private local backup directory.")
    base = Path(local) if local else Path.home()
    if sys.platform == "darwin":
        base = base / "Library" / "Application Support"
    return base / "Harmony-NG" / "Backups" / "Logitech"


def checked_file(path: Path, *, empty_cache=False, expected=None) -> Checked:
    try:
        return verify(path, empty_cache=empty_cache, expected=expected)
    except BackupError as exc:
        raise BackupError(f"Archive verification failed. {exc}") from None
    except OSError:
        raise BackupError("Cannot read the local archive. Check its path and permissions.") from None


def offline(path: Path) -> Checked:
    # A sidecar establishes copy integrity, not what was mounted on a remote host.
    sidecar = path.with_suffix(".tar.sha256")
    matched = os.path.lexists(sidecar)
    if matched:
        if not stat.S_ISREG(sidecar.lstat().st_mode) or sidecar.stat().st_size > 512:
            raise BackupError("Invalid checksum file.")
        line = sidecar.read_bytes()
        if not re.fullmatch(rb"[0-9a-f]{64}  " + re.escape(os.fsencode(path.name)) + rb"\n", line):
            raise BackupError("Checksum format or file name mismatch.")
    # Offline verification may report a checksum-matched empty directory. Never
    # promote that to proof of the live mount or an installation approval.
    try:
        checked = checked_file(path)
    except BackupError as original:
        if not matched:
            raise
        try:
            checked = checked_file(path, empty_cache=True)
        except BackupError:
            raise original from None
    if matched and checked.sha256.encode() != line[:64]:
        raise BackupError("The TAR does not match the saved checksum.")
    if not matched:
        print("No companion checksum. Compare the calculated digest to your original.")
    else:
        print("File matches the companion checksum.")
    return checked


def private_folder(directory):
    for path in [directory, *directory.parents]:
        if (str(path).startswith(("\\\\", "//")) or path.name.casefold().startswith("onedrive")
                or path.is_symlink() or getattr(path, "is_junction", lambda: False)()):
            raise BackupError("Choose a private local NTFS, APFS or ext4 folder outside sync.")


def capture(ssh: list[str], base: Path, *, check_only: bool = False) -> tuple[Path, Checked] | None:
    identity = identify(ssh) + b"\n"
    before = cache_empty(ssh, identity)
    program = native_tar(ssh, identity)
    records = None
    if program:
        print("Method - built-in TAR on the Hub.")
    else:
        print("No built-in TAR confirmed. Checking read-only file access.")
        records = inventory(ssh, identity)
        check_sizes(records, before is True)
        print("Method - build a TAR on this computer from the Hub file list and metadata.")
    if check_only:
        return None

    # Stable, private per-Hub folder. Neither the address nor a user-supplied
    # folder name identifies the unit. All reads use the same live identity.
    tag = hashlib.sha256(identity.splitlines()[-1].lower()).hexdigest()[:32]
    directory = base / f"stock-{tag}"
    private_folder(directory)
    directory.mkdir(parents=True, mode=0o700, exist_ok=True)
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%d_%H%M%S")
    out = tempfile.NamedTemporaryFile(dir=directory, suffix=".part", delete=False)
    part = Path(out.name)
    try:
        with out:
            if program:
                result = response(ssh, identity, f"cd / && {program} -cf - cache data",
                                  "copy", target=out, timeout=600)
                if result.returncode or result.stderr:
                    raise BackupError("Archive command failed. Keep the Hub idle and check read access.")
            else:
                copy_files(ssh, identity, records, out)
            out.flush()
            os.fsync(out.fileno())
        if cache_empty(ssh, identity) != before:
            raise BackupError("The cache changed. Stop before installation.")
        checked = checked_file(part, empty_cache=before is True,
                               expected=file_sizes(records) if records is not None else None)
        return publish(part, directory, stamp, checked), checked
    finally:
        try:
            part.unlink(missing_ok=True)
        except OSError:
            print("A private local .part file could not be removed. Do not use it as a backup.", file=sys.stderr)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--version", action="version", version="Harmony-NG settings backup 0.50.0 preview")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--hub-ip", type=local_ip, help="Private IPv4 address of your stock Hub.")
    mode.add_argument("--verify", type=Path, metavar="FILE.tar", help="Check one local TAR offline.")
    parser.add_argument("--check-native", action="store_true",
                        help="Check the available read-only backup method. No local backup.")
    parser.add_argument("--key", type=Path, help="Existing private owner key, if needed.")
    parser.add_argument("--known-hosts", type=Path, help="Existing trusted SSH hosts file.")
    parser.add_argument("--backup-dir", type=Path, help="Private local backup folder.")
    args = parser.parse_args(argv)
    if args.verify and (args.check_native or args.key or args.known_hosts or args.backup_dir):
        parser.error("--verify takes only a local archive.")
    try:
        if args.verify:
            checked = offline(args.verify.expanduser())
        else:
            ssh = ssh_command(args.hub_ip, args.key, args.known_hosts)
            folder = args.backup_dir or default_directory()
            result = capture(ssh, folder.expanduser().absolute(), check_only=args.check_native)
            if result is None:
                print("Backup method check passed. No backup was made. "
                      "Run the same command without --check-native to save a copy.")
                return 0
            path, checked = result
            print(f"Saved {path}")
        if checked.empty_cache:
            if args.verify:
                print("Read /data and the empty /cache directory. An offline copy cannot prove a live mount.")
            else:
                print("Checked /data and confirmed a mounted, empty /cache before and after the copy.")
        else:
            print("Checked /cache and /data.")
        print(f"{checked.entries} entries, {checked.size} bytes.")
        print(f"SHA-256  {checked.sha256}")
        print("Keep a private copy off the Hub. This does not test a restore.")
        return 0
    except BackupError as exc:
        print(f"Stock backup check failed. {exc} Do not continue to installation.", file=sys.stderr)
    except subprocess.TimeoutExpired:
        print("SSH timed out during the identity check. No backup was made.", file=sys.stderr)
    except FileNotFoundError as exc:
        if exc.filename == "ssh":
            print("OpenSSH is unavailable. No backup was made.", file=sys.stderr)
        else:
            print("Check local paths and permissions. No backup was made.", file=sys.stderr)
    except OSError:
        print("Check OpenSSH, free space and permissions on the local disk. "
              "No verified backup was saved.", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
