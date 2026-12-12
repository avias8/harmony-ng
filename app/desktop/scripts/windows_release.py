"""Validate the Windows Setup release on the read-only builder."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

import package_setup as setup
import upgrade_runtime


def plan(ref):
    for number in [setup.VERSION, setup.HUB_VERSION]:
        if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", number):
            raise ValueError("Invalid release version")
    if ref.startswith("refs/tags/") and not re.fullmatch(
            rf"refs/tags/setup-v{re.escape(setup.VERSION)}-rc\.[1-9][0-9]*", ref):
        raise ValueError(f"Use a new tag matching setup-v{setup.VERSION}-rc.N")
    return {"firmware": setup.HUB_VERSION}


def verify_exes(paths):
    script = r"""
$ErrorActionPreference = 'Stop'
$env:PSModulePath = "$PSHOME\Modules"
Import-Module Microsoft.PowerShell.Security
foreach ($path in ($env:HNG_CHECK_FILES -split "\n")) {
    $info = (Get-Item -LiteralPath $path).VersionInfo
    if ($info.ProductName -ne 'Harmony-NG' -or $info.OriginalFilename -ne (Split-Path $path -Leaf) -or
        $info.ProductVersion -ne $env:HNG_CHECK_VERSION -or $info.FileVersion -ne $env:HNG_CHECK_VERSION) {
        throw "Unexpected Windows version metadata on $path"
    }
    if ((Get-AuthenticodeSignature -LiteralPath $path).Status -ne 'NotSigned') {
        throw 'This channel accepts unsigned executables only. Never distribute a local test signature.'
    }
}
"""
    env = dict(os.environ, HNG_CHECK_FILES="\n".join(map(str, paths)), HNG_CHECK_VERSION=setup.VERSION + ".0")
    tool = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    subprocess.run([tool, "-NoProfile", "-NonInteractive", "-Command", script], env=env, check=True, timeout=60)


def check(folder):
    name = f"Harmony-NG-Setup-{setup.VERSION}-windows-x64"
    archive = folder / f"{name}.zip"
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    if (folder / f"{name}.zip.sha256").read_bytes() != f"{digest}  {archive.name}\n".encode():
        raise ValueError("Checksum mismatch")
    exes = ["Harmony-NG Setup.exe", "hng-remote.exe"]
    pins = upgrade_runtime.pins()
    files = [*exes, "LICENSE", "Start Here.txt", *("Hub files/" + p for p in pins)]
    with zipfile.ZipFile(archive) as z, tempfile.TemporaryDirectory() as tmp:
        if sorted(z.namelist()) != sorted(f"{name}/{p}" for p in files) or z.testzip():
            raise ValueError("Unexpected ZIP contents")
        if b"Unsigned preview" not in z.read(f"{name}/Start Here.txt"):
            raise ValueError("Missing unsigned preview notice")
        for p, expected in pins.items():
            if hashlib.sha256(z.read(f"{name}/Hub files/{p}")).hexdigest() != expected:
                raise ValueError(f"Wrong payload at {p}")
        paths = []
        for exe in exes:
            file = Path(tmp) / exe
            file.write_bytes(z.read(f"{name}/{exe}"))
            paths.append(file)
        verify_exes(paths)
    return {"archive": archive.name, "digest": digest}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["plan", "check"])
    parser.add_argument("--folder", type=Path, default=Path("download"))
    args = parser.parse_args()
    result = plan(os.environ["GITHUB_REF"]) if args.action == "plan" else check(args.folder)
    for key, value in result.items():
        print(f"{key}={value}")
        if os.getenv("GITHUB_OUTPUT"):
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as stream:
                print(f"{key}={value}", file=stream)
