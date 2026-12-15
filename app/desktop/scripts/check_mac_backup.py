"""Check a locally built, signed, universal owner Setup ZIP on an Apple Silicon Mac.

Supply the ZIP path. The adjacent .sha256 file and Rosetta are required.
All changes are made to a disposable extraction. Never invoke the USB backend.
"""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import plistlib
import subprocess
import tarfile
import tempfile
import time


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def sample_backup(command, work, env):
    """Exercise the packaged wizard with fictional data, then read the result independently."""
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        env = dict(env, HNG_DEMO="install-run", TMPDIR=scratch + "/")
        with subprocess.Popen([*command, "--preview"], cwd=work, env=env) as proc:
            try:
                deadline = time.monotonic() + 25
                while time.monotonic() < deadline:
                    require(proc.poll() is None, "Setup exited during the sample backup")
                    samples = list(Path(scratch).rglob("*.tar"))
                    if len(samples) == 1 and not list(Path(scratch).rglob("*.partial")):
                        break
                    time.sleep(0.1)
                else:
                    raise RuntimeError("No completed sample backup")
                archive = samples[0]
                digest = sha256(archive.read_bytes()).hexdigest()
                expected = f"{digest}  {archive.name}\n".encode()
                require(archive.with_suffix(".tar.sha256").read_bytes() == expected,
                        "Incorrect backup checksum")
                with tarfile.open(archive, "r:") as tar:
                    require(sorted(tar.getnames()) == ["cache", "cache/icon", "data", "data/preferences"],
                            "Unexpected archive inventory")
                    for key, sample in [("cache/icon", b"offline"), ("data/preferences", b"demo")]:
                        require(tar.getmember(key).isfile() and tar.extractfile(key).read() == sample,
                                "Incorrect backup content")
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=8)
                    except subprocess.TimeoutExpired:
                        proc.kill()


def verify(archive, work):
    digest = sha256(archive.read_bytes()).hexdigest()
    require(Path(str(archive) + ".sha256").read_text().split()[0] == digest, "Incorrect ZIP checksum")
    subprocess.run(["ditto", "-x", "-k", archive, work], check=True)
    root = work / archive.stem
    app = root / "Harmony-NG Setup.app"
    subprocess.run(["codesign", "--verify", "--strict", "--all-architectures", app], check=True)
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    exe = app / "Contents/MacOS/harmony-ng-setup"
    require(info["CFBundleExecutable"] == exe.name, "Incorrect Setup entry point")
    slices = subprocess.check_output(["lipo", "-archs", exe], text=True).split()
    require(sorted(slices) == ["arm64", "x86_64"], "Expected universal Setup")
    env = {k: v for k, v in os.environ.items() if not k.startswith(("HARMONY_", "HNG_"))}
    env["HNG_SIMULATE"] = "1"
    tool = root / "Hub files/tools/bin/busybox"
    require(not tool.is_symlink() and tool.is_file(), "Missing Hub backup utility")
    original = tool.read_bytes()
    for cpu in slices:
        signature = subprocess.run(
            ["codesign", "--display", "--verbose=4", "--arch", cpu, app],
            check=True, capture_output=True, text=True,
        ).stderr
        require("Authority=Developer ID Application:" in signature and "Timestamp=" in signature
                and "(runtime)" in signature, f"Expected a timestamped Developer ID signature for {cpu}")
        command = ["arch", "-" + cpu, exe]
        check = [*command, "--check-bundle", "--require-owner-setup"]
        subprocess.run(check, cwd=work, env=env, timeout=30, check=True)
        sample_backup(command, work, env)
        # Corrupt a single byte without changing length. An ambient override
        # pointing at a good copy must not mask the broken packaged utility.
        other = work / "alternate"
        other.write_bytes(original)
        test_env = dict(env, HNG_STOCK_BUSYBOX=str(other))
        try:
            for mode in ("corrupt", "missing", "symlink"):
                if mode == "corrupt":
                    tool.write_bytes(original[:-1] + bytes([original[-1] ^ 1]))
                elif mode == "missing":
                    tool.unlink()
                else:
                    tool.symlink_to(other)
                failed = subprocess.run(check, cwd=work, env=test_env, timeout=30, capture_output=True)
                require(failed.returncode == 1, f"{cpu} failed to reject {mode} backup utility")
        finally:
            if tool.is_symlink():
                tool.unlink()
            tool.write_bytes(original)
        subprocess.run(check, cwd=work, env=env, timeout=30, check=True)
        print(f"{cpu} passed bundle, sample archive, checksum and utility checks")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="Setup — Vérification ") as folder:
        verify(args.archive.resolve(), Path(folder))
