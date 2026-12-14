#!/usr/bin/env python3
"""Back up an already authorized Logitech Hub or check a local stock TAR.

Python 3.10+ and OpenSSH. No USB, account enrollment, installation or restore.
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
import secrets
import shutil
import subprocess
import sys
import tarfile
import tempfile
from contextlib import contextmanager
from dataclasses import dataclass

HERE = Path(__file__).resolve().parent
# Matched against the Setup release inventory in the packaging tests.
BUSYBOX_SHA256 = "09035af1b52c48b817a9cee4ccdf85ae701ba142f05b6f3cf9952c369e7f6d83"
LATEST = "stock_hub_backup_latest.tar"
GOLDEN = "golden_hub_backup.tar"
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
        "ssh", "-F", "none", "-T", "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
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


SAME_HUB = ('read arch && read kernel && read interface && '
            'test "$(' + CHECK + ')" = "$arch\n$kernel\n$interface" && ')


def cleanup_issue(ssh: list[str], identity: bytes, folder: str) -> str | None:
    """Preserve the original failure even when the cleanup connection also fails."""
    message = "Could not confirm removal of the temporary backup utility."
    try:
        result = run(ssh, f"rm -f {folder}/busybox && rmdir {folder}", identity,
                     stdout=subprocess.DEVNULL, timeout=30)
    except subprocess.TimeoutExpired:
        return message + " Cleanup timed out."
    except OSError:
        return message + " Could not run the local SSH client."
    if result.returncode == 255:
        return message + " The SSH connection failed."
    if result.returncode:
        return message + f" Cleanup returned status {result.returncode}."
    return None


@contextmanager
def tar_program(ssh: list[str], identity: bytes, allow_tool: bool):
    for program in ("tar", "/cache/bin/busybox tar"):
        if run(ssh, f"{program} -cf - /etc/hosts >/dev/null", identity,
               stdout=subprocess.DEVNULL, timeout=30).returncode == 0:
            yield program
            return
    if not allow_tool:
        raise BackupError("This Hub needs the temporary backup utility. Review --allow-temp-tool "
                          "in the matching tools folder, then try again.")
    # Only the stock-compatible archive utility shipped in the same reviewed bundle.
    # Its existing transfer helper enforces a timeout even on Windows.
    tool = HERE / "bin" / "busybox"
    if not tool.is_file() or tool.is_symlink() or not (HERE / "ssh_hostkeys.py").is_file():
        raise BackupError("Use the complete tools folder with the pinned archive utility.")
    data = tool.read_bytes()
    if hashlib.sha256(data).hexdigest() != BUSYBOX_SHA256:
        raise BackupError("The backup utility does not match this version. Get a matching folder.")
    from ssh_hostkeys import stage_busybox

    folder = "/tmp/hng-backup-" + secrets.token_hex(12)
    if run(ssh, f"umask 077 && mkdir {folder}", identity,
           stdout=subprocess.DEVNULL, timeout=30).returncode:
        raise BackupError("Could not reserve temporary space on the selected Hub.")
    failure = None
    try:
        program = folder + "/busybox"
        # Pass the checked bytes to the shared transport, even if the original file changes.
        with tempfile.TemporaryDirectory() as private:
            pinned = Path(private) / "busybox"
            pinned.write_bytes(data)
            transfer = stage_busybox(ssh, pinned, remote_path=program)
        if transfer.returncode:
            raise BackupError("Could not send the temporary backup utility.")
        yield program + " tar"
    except BackupError as exc:
        failure = str(exc)
    except subprocess.TimeoutExpired:
        failure = "Temporary backup operation timed out."
    except (OSError, ImportError):
        failure = "Check local backup storage, permissions and SSH tools."
    finally:
        issue = cleanup_issue(ssh, identity, folder)
    if failure:
        if issue:
            failure += " " + issue
        raise BackupError(failure)
    if issue:
        raise BackupError(issue + " No new backup was saved. Stop before installation.")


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


def first_copy(path: Path, name: str) -> None:
    """Keep the earlier aliases, even if another backup is finishing concurrently."""
    dest = path.with_name(name)
    if os.path.lexists(dest):
        return
    out = tempfile.NamedTemporaryFile(dir=path.parent, suffix=".part", delete=False)
    part = Path(out.name)
    try:
        with out, path.open("rb") as source:
            shutil.copyfileobj(source, out)
            out.flush()
            os.fsync(out.fileno())
        try:
            os.link(part, dest)
        except FileExistsError:
            pass
    finally:
        part.unlink(missing_ok=True)


def capture(ssh: list[str], base: Path, allow_tool: bool) -> tuple[Path, Checked]:
    identity = identify(ssh) + b"\n"
    tag = hashlib.sha256(identity.splitlines()[-1].lower()).hexdigest()[:32]
    directory = base / f"stock-{tag}"
    if directory.is_symlink():
        raise BackupError("Choose a private backup directory without a redirected Hub folder.")
    directory.mkdir(parents=True, mode=0o700, exist_ok=True)
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%d_%H%M%S")
    out = tempfile.NamedTemporaryFile(dir=directory, suffix=".part", delete=False)
    part = Path(out.name)
    try:
        with out, tar_program(ssh, identity, allow_tool) as program:
            result = run(ssh, f"{program} -cf - /cache /data", identity,
                         stdout=out, timeout=600)
            if result.returncode == 255:
                raise BackupError("SSH disconnected during the stock copy. No backup was saved.")
            if result.returncode:
                raise BackupError("The stock copy did not finish cleanly. Wait for the Hub "
                                  "to be idle and retry. Do not install yet.")
            out.flush()
            os.fsync(out.fileno())
            # Check before cleanup so a second error cannot obscure a malformed copy.
            checked = verify(part)
        dated = publish(part, directory, stamp)
    finally:
        part.unlink(missing_ok=True)
    for name in (LATEST, GOLDEN):
        try:
            first_copy(dated, name)
        except OSError:
            # The verified dated copy is still present. Do not report an alias we failed to make.
            print(f"Could not create {name}. Keep the dated file.", file=sys.stderr)
    return dated, checked


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--backup-only", action="store_true", help="Stock backup only (the default).")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--hub-ip", type=local_ip, help="Private IPv4 address of the authorized stock Hub.")
    mode.add_argument("--verify", type=Path, metavar="FILE.tar", help="Check a stock TAR offline.")
    parser.add_argument("--key", type=Path, help="Existing owner SSH key (required if ambiguous).")
    parser.add_argument("--known-hosts", type=Path, help="Existing trusted SSH host records.")
    parser.add_argument("--backup-dir", type=Path, help="Private local folder. Defaults to ~/Harmony-NG/backups.")
    parser.add_argument("--allow-temp-tool", action="store_true",
                        help="If needed, temporarily use the bundle's pinned tar utility in Hub RAM.")
    args = parser.parse_args(argv)
    if args.verify and (args.key or args.known_hosts or args.backup_dir or args.allow_temp_tool):
        parser.error("--verify takes only a local archive.")
    try:
        if args.verify:
            result = verify(args.verify.expanduser())
        else:
            ssh = ssh_command(args.hub_ip, args.key, args.known_hosts)
            base = args.backup_dir or Path.home() / "Harmony-NG" / "backups"
            path, result = capture(ssh, base.expanduser().absolute(), args.allow_temp_tool)
            print(f"Saved {path}")
        print(f"Checked /cache and /data. {result.entries} entries, {result.size} bytes.")
        print(f"SHA-256  {result.sha256}")
        print("Keep a private copy off the Hub. This check does not test a restore.")
        return 0
    except BackupError as exc:
        print(f"Stock backup check failed. {exc}", file=sys.stderr)
    except subprocess.TimeoutExpired:
        print("The Hub timed out. Check its connection before retrying.", file=sys.stderr)
    except (OSError, ImportError):
        print("Check the local paths, free space and permissions. A live backup also needs OpenSSH.",
              file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
