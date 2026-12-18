"""Resolve Linux Companion links once when building Pages, even for visitors without JS."""

import hashlib
import json
import os
import re
import subprocess
import tomllib
from pathlib import Path

REPO = "avias8/harmony-ng"
# linux-companion-preview-N, harmony-ng-X.Y.Z-preview.N, or a unified release harmony-ng-X.Y.Z
# (published as a GitHub pre-release so a hub-v* release stays "latest" for Hub updates).
TAG = re.compile(r"linux-companion-preview-(?P<n>[1-9][0-9]*)"
                 r"|harmony-ng-(?P<v>[0-9]+\.[0-9]+\.[0-9]+)(?:-preview\.(?P<p>[1-9][0-9]*))?")
RELEASE = 1 << 30  # a release outranks every preview of its version
FILES = {
    "Harmony-NG-Companion-aarch64.flatpak",
    "Harmony-NG-Companion-x86_64.flatpak",
    "harmony-ng-companion-amd64.deb",
    "harmony-ng-companion-arm64.deb",
}
SUMS = "SHA256SUMS.txt"
PAGE = Path("docs/companion/index.html")


def order(match):
    # Unified app versions take priority over earlier standalone numbering.
    number = match["n"] or match["p"]
    return (*map(int, (match["v"] or "0.0.0").split(".")), int(number) if number else RELEASE)


def manifest(tag):
    return "Linux-Companion-SHA256SUMS.txt" if tag.startswith("harmony-ng-") else SUMS


def select_preview(releases, expected=""):
    """Only complete public Companion previews qualify. Other platforms share this repo."""
    found = {}
    for release in releases:
        tag = release["tag_name"]
        match = TAG.fullmatch(tag)
        if not match or release["draft"] or not release["prerelease"] or not release["published_at"]:
            continue
        assets = {a["name"]: a for a in release["assets"] if a["state"] == "uploaded" and a["size"] > 0}
        if not (FILES | {manifest(tag)}) <= assets.keys():
            continue
        found[order(match)] = (tag, {**assets, SUMS: assets[manifest(tag)]})
    if not found:
        raise ValueError("No complete public Linux Companion preview")
    number = max(found)
    if expected:
        minimum = TAG.fullmatch(expected)
        if not minimum or number < order(minimum):
            raise ValueError("New Companion release is not visible yet")
    return found[number]


def check_digests(assets, sums):
    if assets[SUMS]["digest"] != "sha256:" + hashlib.sha256(sums).hexdigest():
        raise ValueError("Incorrect SHA256SUMS.txt digest")
    expected = set()
    for filename in FILES:
        digest = assets[filename]["digest"]
        if not re.fullmatch(r"sha256:[0-9a-f]{64}", digest):
            raise ValueError("Missing installer digest")
        expected.add(f"{digest[7:]}  {filename}")
    if sorted(sums.decode("ascii").splitlines()) != sorted(expected):
        raise ValueError("Published checksums and release assets disagree")


def render(html, tag, version):
    match = TAG.fullmatch(tag)
    if not match or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Invalid Companion tag or version")
    if match["v"] and match["v"] != version:
        raise ValueError("Unified version and desktop crate disagree")
    # Rewrite only the standalone Companion download URLs.
    html = TAG.sub(tag, html)
    html = re.sub(rf"/releases/download/{re.escape(tag)}/(?:Linux-Companion-)?SHA256SUMS\.txt",
                  f"/releases/download/{tag}/{manifest(tag)}", html)
    number = match["n"] or match["p"]
    label = f"Linux preview {number}" if number else "Linux release"
    html, n = re.subn(r"Linux (?:preview [0-9]+|release)", label, html)
    html, v = re.subn(r"Version [0-9]+\.[0-9]+\.[0-9]+", f"Version {version}", html)
    base = f"https://github.com/{REPO}"
    if n != 1 or v != 1 or f"{base}/releases/tag/{tag}" not in html or f"{base}/blob/{tag}/" not in html:
        raise ValueError("Update the Companion page template")
    for name in FILES | {manifest(tag)}:
        if html.count(f'href="{base}/releases/download/{tag}/{name}"') != 1:
            raise ValueError(f"Missing or duplicate download link for {name}")
    return html


def api(path, *flags):
    return subprocess.check_output(["gh", "api", f"repos/{REPO}/{path}", *flags])


def main():
    pages = json.loads(api("releases?per_page=100", "--paginate", "--slurp"))
    tag, assets = select_preview((r for page in pages for r in page), os.getenv("COMPANION_TAG"))
    sums = api(f"releases/assets/{int(assets[SUMS]['id'])}", "-H", "Accept: application/octet-stream")
    check_digests(assets, sums)
    cargo = api(
        f"contents/app/desktop/Cargo.toml?ref={tag}", "-H", "Accept: application/vnd.github.raw+json"
    )
    version = tomllib.loads(cargo.decode())["package"]["version"]
    PAGE.write_text(render(PAGE.read_text(), tag, version))
    print(f"Linked {tag} (Companion {version}) and verified all four installer digests")


if __name__ == "__main__":
    main()
