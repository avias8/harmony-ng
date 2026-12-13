"""Resolve Linux Companion links once when building Pages, even for visitors without JS."""

import hashlib
import json
import os
import re
import subprocess
import tomllib
from pathlib import Path

REPO = "avias8/harmony-ng"
TAG = re.compile(r"linux-companion-preview-([1-9][0-9]*)")
FILES = {
    "Harmony-NG-Companion-aarch64.flatpak",
    "Harmony-NG-Companion-x86_64.flatpak",
    "harmony-ng-companion-amd64.deb",
    "harmony-ng-companion-arm64.deb",
}
SUMS = "SHA256SUMS.txt"
PAGE = Path("docs/companion/index.html")


def select_preview(releases, expected=""):
    """Only complete public Companion previews qualify. Other platforms share this repo."""
    found = {}
    for release in releases:
        tag = release["tag_name"]
        match = TAG.fullmatch(tag)
        if not match or release["draft"] or not release["prerelease"] or not release["published_at"]:
            continue
        assets = {a["name"]: a for a in release["assets"] if a["state"] == "uploaded" and a["size"] > 0}
        if not (FILES | {SUMS}) <= assets.keys():
            continue
        found[int(match[1])] = (tag, assets)
    if not found:
        raise ValueError("No complete public Linux Companion preview")
    number = max(found)
    if expected:
        minimum = TAG.fullmatch(expected)
        if not minimum or number < int(minimum[1]):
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
    # Use the working Preview 1 HTML as a local fallback. Never copy URLs or HTML from release notes.
    html = TAG.sub(tag, html)
    html, n = re.subn(r"Linux preview [0-9]+", f"Linux preview {match[1]}", html)
    html, v = re.subn(r"Version [0-9]+\.[0-9]+\.[0-9]+", f"Version {version}", html)
    base = f"https://github.com/{REPO}"
    if n != 1 or v != 1 or f"{base}/releases/tag/{tag}" not in html or f"{base}/blob/{tag}/" not in html:
        raise ValueError("Update the Companion page template")
    for name in FILES | {SUMS}:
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
