#!/usr/bin/env python3
"""Back up an already authorized Logitech Hub or check a local stock TAR.

Native-only preview 2. Python 3.10+ and OpenSSH. No upload, installation or restore.
The local verifier never contacts a Hub and never extracts files.
"""
from __future__ import annotations

import argparse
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


class BackupError(Exception):
    """A user-facing failure, with no remote output or private file names."""


@dataclass(frozen=True)
class Checked:
    size: int
    entries: int
    sha256: str


def verify(path: Path) -> Checked:
    """Read all file bodies and check both roots, headers and TAR end markers."""
    roots = set()
    entries = end = 0
    with path.open("rb") as stream:
        size = os.fstat(stream.fileno()).st_size
        if size % BLOCK or size < 2 * BLOCK:
            raise BackupError("Incomplete TAR. Keep your earlier backup.")
        try:
            with tarfile.open(fileobj=stream, mode="r:", errorlevel=2) as archive:
                for item in archive:
                    parts = [p for p in item.name.split("/") if p not in ("", ".")]
                    if (not parts or parts[0] not in ("cache", "data")
                            or ".." in parts or "\\" in item.name):
                        raise BackupError("Unexpected path in the stock archive.")
                    entries += 1
                    end = archive.offset
                    if end > size or item.size < 0:
                        raise BackupError("A file in the archive was cut off.")
                    if item.isfile():
                        if len(parts) < 2 or item.issparse():
                            raise BackupError("Unexpected file in the stock archive.")
                        data = archive.extractfile(item)
                        if data is None:
                            raise BackupError("Could not read a file in the archive.")
                        with data:
                            remaining = item.size
                            while remaining:
                                chunk = data.read(min(remaining, 256 * 1024))
                                if not chunk:
                                    raise BackupError("A file in the archive was cut off.")
                                remaining -= len(chunk)
                        if item.size:
                            roots.add(parts[0])
        except (tarfile.TarError, ValueError, OverflowError, EOFError):
            raise BackupError("Invalid or incomplete stock TAR.") from None
        # tarfile may stop at a bad header or accept EOF after just one zero block.
        stream.seek(end)
        if size - end < 2 * BLOCK or any(any(chunk) for chunk in iter(lambda: stream.read(65536), b"")):
            raise BackupError("The TAR end markers are incomplete or there is trailing data.")
        if roots != {"cache", "data"}:
            raise BackupError("Expected readable, non-empty files in both /cache and /data.")
        stream.seek(0)
        digest = hashlib.sha256()
        for chunk in iter(lambda: stream.read(256 * 1024), b""):
            digest.update(chunk)
    return Checked(size, entries, digest.hexdigest())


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
        "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
        "-o", "StrictHostKeyChecking=yes", "-o", "UpdateHostKeys=no",
        "-o", "GlobalKnownHostsFile=none", "-o", f'UserKnownHostsFile="{record}"',
        "-o", "ConnectTimeout=12", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=3",
        "-i", str(key), f"root@{host}",
    ]


def run(ssh: list[str], command: str, identity: bytes = b"", **kwargs):
    # Send the expected ID on stdin, never on a process command line.
    if identity:
        command = SAME_HUB + command
    return subprocess.run([*ssh, command], input=identity, stderr=subprocess.DEVNULL, **kwargs)


# Same stable hardware identifier used by the ordinary configuration backup.
# Keep its value out of messages and file names. Recheck on the actual TAR connection.
CHECK = ("test -d /cache && test -d /data && test ! -e /data/harmony && "
         "uname -m && uname -r && cat /sys/class/net/ath0/address")


def identify(ssh: list[str]) -> bytes:
    result = run(ssh, CHECK, stdout=subprocess.PIPE, timeout=30)
    if result.returncode == 255:
        raise BackupError("SSH unavailable. Wait for the Hub to finish starting, then check the "
                          "address, existing owner key and trusted host record before retrying.")
    if result.returncode or not re.fullmatch(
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

# Fixed names only. Some stock systems have a multi-call binary but no tar link.
NATIVE_TAR = ("tar", "/cache/bin/busybox tar", "/bin/busybox tar", "/usr/bin/busybox tar")
NO_NATIVE = ("No working built-in archive tool was confirmed. No files were sent to the Hub. "
             "No backup was made. Stop before installation.")


def native_tar(ssh: list[str], identity: bytes) -> str:
    """Read-only check. Never stage a file or infer absence from an SSH failure."""
    for program in NATIVE_TAR:
        # Test a relative member just like the capture. Some stock images have
        # no /etc/hosts. Discard the test archive on the Hub.
        probe = ("cd / || exit 74; sample=etc/hosts; test -f etc/hosts && test -r etc/hosts "
                 "|| sample=bin/sh; "
                 f'{program} -cf - "$sample" >/dev/null || exit 1')
        try:
            result = run(ssh, probe, identity, stdout=subprocess.DEVNULL, timeout=30)
        except subprocess.TimeoutExpired:
            raise BackupError("Archive check timed out. No backup was made.") from None
        if result.returncode == 0:
            return program
        if result.returncode == 255:
            raise BackupError("SSH disconnected during the archive check. Check the existing "
                              "trusted connection. No backup was made.")
        if result.returncode != 1:
            raise BackupError("Could not confirm the same stock Hub during the archive check. "
                              "Stop and check the selected Hub.")
    raise BackupError(NO_NATIVE)


def publish(part: Path, directory: Path, stamp: str) -> Path:
    """Publish a verified dated file without replacing any previous backup."""
    for number in range(1000):
        suffix = f"_{number:02}" if number else ""
        dest = directory / f"stock_hub_backup_{stamp}{suffix}.tar"
        try:
            os.link(part, dest)
            return dest
        except FileExistsError:
            continue
        except OSError as exc:
            raise BackupError("Cannot publish the backup. Select a private local folder "
                              "with hard link support and enough free space.") from exc
    raise BackupError("Too many backups with the same timestamp. Try again shortly.")


def default_directory() -> Path:
    # Avoid redirected Desktop/Documents folders in Windows VMs.
    local = os.environ.get("LOCALAPPDATA") if os.name == "nt" else None
    return (Path(local) if local else Path.home()) / "Harmony-NG" / "backups"


def checked_file(path: Path) -> Checked:
    try:
        return verify(path)
    except BackupError as exc:
        raise BackupError(f"Archive verification failed. {exc}") from None
    except OSError:
        raise BackupError("Cannot read the local archive. Check its path and permissions.") from None


def capture(ssh: list[str], base: Path, *, check_only: bool = False) -> tuple[Path, Checked] | None:
    identity = identify(ssh) + b"\n"
    program = native_tar(ssh, identity)
    if check_only:
        return None

    # Compute the same private per-Hub folder as the first backup tool.
    tag = hashlib.sha256(identity.splitlines()[-1].lower()).hexdigest()[:32]
    directory = base / f"stock-{tag}"
    if (str(base).startswith(("\\\\", "//")) or directory.is_symlink()
            or getattr(directory, "is_junction", lambda: False)()):
        raise BackupError("Choose a private local NTFS, APFS or ext4 folder.")
    directory.mkdir(parents=True, mode=0o700, exist_ok=True)
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%d_%H%M%S")
    out = tempfile.NamedTemporaryFile(dir=directory, suffix=".part", delete=False)
    part = Path(out.name)
    try:
        with out:
            # Keep both members relative. A changed Hub fails the guard before tar.
            try:
                result = run(ssh, f"cd / && {program} -cf - cache data", identity,
                             stdout=out, timeout=600)
            except subprocess.TimeoutExpired:
                raise BackupError("The stock copy timed out. No backup was saved.") from None
            if result.returncode == 255:
                raise BackupError("SSH disconnected during the copy. No backup was saved.")
            if result.returncode == 73:
                raise BackupError("Hub identity changed or was unavailable. No backup was saved.")
            if result.returncode:
                raise BackupError(f"Archive command failed (status {result.returncode}). "
                                  "Check that the Hub is idle. No backup was saved.")
            out.flush()
            os.fsync(out.fileno())
        checked = checked_file(part)
        # Link only a closed, verified local TAR. Never truncate an earlier copy.
        dated = publish(part, directory, stamp)
        return dated, checked
    finally:
        try:
            part.unlink(missing_ok=True)
        except OSError:
            print("Warning: could not remove a local .part file. Keep it private. "
                  "Never use it as a backup.", file=sys.stderr)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--version", action="version", version="Harmony-NG native stock backup preview 2")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--hub-ip", type=local_ip, help="Private IPv4 address of your stock Hub.")
    mode.add_argument("--verify", type=Path, metavar="FILE.tar", help="Check one local TAR offline.")
    parser.add_argument("--check-native", action="store_true",
                        help="Check access and existing archive tools only. No local backup.")
    parser.add_argument("--key", type=Path, help="Existing private owner key, if needed.")
    parser.add_argument("--known-hosts", type=Path, help="Existing trusted SSH hosts file.")
    parser.add_argument("--backup-dir", type=Path, help="Private local backup folder.")
    args = parser.parse_args(argv)
    if args.verify and (args.check_native or args.key or args.known_hosts or args.backup_dir):
        parser.error("--verify takes only a local archive.")
    try:
        if args.verify:
            checked = checked_file(args.verify.expanduser())
        else:
            ssh = ssh_command(args.hub_ip, args.key, args.known_hosts)
            folder = args.backup_dir or default_directory()
            result = capture(ssh, folder.expanduser().absolute(), check_only=args.check_native)
            if result is None:
                print("Built-in archive check passed. No backup was made. "
                      "Run the same command without --check-native to save a copy.")
                return 0
            path, checked = result
            print(f"Saved {path}")
        print(f"Checked /cache and /data. {checked.entries} entries, {checked.size} bytes.")
        print(f"SHA-256  {checked.sha256}")
        print("Keep a private copy off the Hub. This does not test a restore.")
        return 0
    except BackupError as exc:
        print(f"Stock backup check failed. {exc}", file=sys.stderr)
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
