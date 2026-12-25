#!/usr/bin/env python3
"""Turn a published upstream release into a fork-signed "handover" release.

A fork Hub only installs releases signed with the fork's key. This takes upstream's own build,
checks it, and writes the same files with a new manifest for the fork's key holder to sign. A Hub
whose owner installs it then runs upstream firmware, with upstream's keys and update feed.
Nothing here signs or publishes. See docs/UPSTREAM_SWITCH.md.
"""

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent

# Upstream's release keys (payload/source/ota_keys.h of Harmony-NG/harmony-ng). Used on this PC
# to check what is about to be signed again. No firmware trusts them because of this.
UPSTREAM_KEYS = (
    "8dc02c332477f77994e21e3bb4f6c4103c7a8c01d8e2ce49d27373109af71e06",
    "de5a64f49b11994e1b9b0e5af35f8ce9fce81b60dba9af55817c480cf8159ff0",
)
PLATFORM = "v4-time64"
MANIFEST = "manifest.json"


class Refused(Exception):
    pass


def git(repo: Path, *args: str) -> str:
    done = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)
    if done.returncode != 0:
        raise Refused(f"git {' '.join(args)}: {done.stderr.strip() or 'failed'}")
    return done.stdout.strip()


def build_ota_sign(directory: Path) -> Path:
    tool = directory / "ota_sign"
    source = REPO_ROOT / "payload" / "source"
    subprocess.run(["cc", "-O2", f"-I{source}", "-o", str(tool), str(REPO_ROOT / "tools" / "ota_sign.c"),
                    str(source / "tweetnacl.c")], check=True)
    return tool


def signed_manifest(release: Path, ota_sign: Path, keys) -> dict:
    manifest, signature = release / MANIFEST, release / (MANIFEST + ".sig")
    if not manifest.is_file() or not signature.is_file():
        raise Refused(f"{release} has no {MANIFEST} with its signature")
    for key in keys:
        if subprocess.run([str(ota_sign), "verify", str(manifest), str(signature), key]).returncode == 0:
            return json.loads(manifest.read_bytes())
    raise Refused("the manifest is not signed by an upstream release key")


def release_files(release: Path, manifest: dict) -> list:
    """The manifest's files, each checked against its SHA-256"""
    names = []
    for name, entry in manifest.get("files", {}).items():
        parts = name.split("/")
        if name.startswith("/") or "\\" in name or ".." in parts or "" in parts:
            raise Refused(f"unsafe file name in the manifest: {name}")
        path = release / name
        if not path.is_file():
            raise Refused(f"{name} is in the manifest and missing")
        if hashlib.sha256(path.read_bytes()).hexdigest() != entry.get("sha256"):
            raise Refused(f"{name} does not match the manifest")
        names.append(name)
    if "hub_ota.tar.gz" not in names:
        raise Refused("the release has no hub_ota.tar.gz")
    return names


def fields(version: str) -> tuple:
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise Refused(f"not an x.y.z version: {version}")
    return tuple(int(n) for n in version.split("."))


def check_commit(repo: Path, release: Path, version: str, commit: str, upstream_ref: str, fork_ref: str) -> str:
    """The release was built from commit, and commit has everything the fork took from upstream.
    A release from before that would drop settings the Hub already holds."""
    full = git(repo, "rev-parse", "--verify", commit + "^{commit}")
    built = re.search(rb"v" + re.escape(version.encode()) + rb" \(([0-9a-f]{7,40})\)",
                      (release / "bin" / "mips" / "hub_daemon").read_bytes())
    if not built or not full.startswith(built.group(1).decode()):
        raise Refused(f"the release was not built from {commit}"
                      + (f" but from {built.group(1).decode()}" if built else ""))
    taken = git(repo, "merge-base", fork_ref, upstream_ref)
    if subprocess.run(["git", "-C", str(repo), "merge-base", "--is-ancestor", taken, full]).returncode != 0:
        raise Refused(f"upstream {version} ({full[:8]}) is older than what the fork has taken from upstream "
                      f"({taken[:8]}): switching would drop settings. Wait for a newer upstream release.")
    return full


def make_handover(release: Path, out: Path, version: str, commit: str, ota_sign: Path,
                  repo: Path = REPO_ROOT, upstream_ref: str = "upstream/main", fork_ref: str = "HEAD",
                  keys=UPSTREAM_KEYS) -> dict:
    manifest = signed_manifest(release, ota_sign, keys)
    if manifest.get("platform") != PLATFORM:
        raise Refused(f"the release is not for {PLATFORM}")
    if manifest.get("ota_installable", True) is False or "dev" in manifest:
        raise Refused("the release does not install as an online update")
    names = release_files(release, manifest)
    upstream_version = str(manifest.get("version", "")).lstrip("v")
    full = check_commit(repo, release, upstream_version, commit, upstream_ref, fork_ref)

    # A Hub installs only a newer version of the same major one (update.sh)
    installed = git(repo, "show", f"{fork_ref}:VERSION")
    if fields(version)[0] != fields(installed)[0] or fields(version) <= fields(installed):
        raise Refused(f"the handover version must be above the fork's {installed}, "
                      f"with the same first number")
    if out.exists() and any(out.iterdir()):
        raise Refused(f"{out} is not empty")

    for name in names:
        (out / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(release / name, out / name)
    manifest["version"] = version
    manifest["handover"] = {"upstream_version": upstream_version, "upstream_commit": full}
    (out / MANIFEST).write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    (out / "VERSION").write_text(version + "\n", encoding="utf-8")
    (out / "release.json").write_text(json.dumps({"version": version, "ota_installable": True}) + "\n",
                                      encoding="utf-8")
    return manifest


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--upstream", required=True, type=Path,
                        help="a checkout of upstream's ota4-time64 branch")
    parser.add_argument("--upstream-commit", required=True, help="the commit that release was built from")
    parser.add_argument("--version", required=True, help="the handover's version, above the fork's")
    parser.add_argument("--out", required=True, type=Path, help="an empty folder for the handover release")
    parser.add_argument("--upstream-ref", default="upstream/main")
    parser.add_argument("--fork-ref", default="HEAD", help="the fork firmware the Hubs run (its release tag)")
    args = parser.parse_args()
    try:
        with tempfile.TemporaryDirectory() as tmp:
            done = make_handover(args.upstream, args.out, args.version, args.upstream_commit,
                                 build_ota_sign(Path(tmp)), upstream_ref=args.upstream_ref,
                                 fork_ref=args.fork_ref)
    except Refused as why:
        print(f"[-] {why}", file=sys.stderr)
        return 1
    print(f"[+] Handover {done['version']} (upstream {done['handover']['upstream_version']}) is in {args.out}.\n"
          f"    Not signed, not published. Next: docs/UPSTREAM_SWITCH.md")
    return 0


if __name__ == "__main__":
    sys.exit(main())
