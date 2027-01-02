#!/usr/bin/env python3
"""Build and gzip the Svelte Hub UI at the web root."""
from __future__ import annotations

import argparse
import hashlib
import os
import pathlib
import shutil
import subprocess
import sys


def npm_command() -> str:
    return "npm.cmd" if sys.platform == "win32" else "npm"


LOCK_STAMP = ".harmony-lock.sha256"  # sha256 of the package-lock.json node_modules was installed from


def _lock_digest(lock: pathlib.Path) -> str:
    return hashlib.sha256(lock.read_bytes()).hexdigest()


def ensure_node_modules(app_dir: pathlib.Path) -> bool:
    """Install the web UI's packages with `npm ci` when they are missing or were installed from
    another package-lock.json (a fresh clone or worktree has none, and `npm run build` then stops
    at "vite: not found"). The lock file's content is compared, not its date: a checkout or rebase
    that rewrites the same lock file installs nothing (`npm ci` deletes node_modules first, needs
    the network, and on Windows can fail while a dev server holds files there). False when the
    install failed."""
    lock = app_dir / "package-lock.json"
    modules = app_dir / "node_modules"
    marker = modules / ".package-lock.json"  # written by npm at every install
    stamp = modules / LOCK_STAMP
    if marker.is_file():
        if not lock.is_file():
            return True
        digest = _lock_digest(lock)
        try:
            recorded = stamp.read_text(encoding="ascii").strip()
        except OSError:
            recorded = ""
        if recorded == digest:
            return True
        if not recorded and marker.stat().st_mtime >= lock.stat().st_mtime:
            # installed before the stamp existed: trust the dates once, then record the content
            try:
                stamp.write_text(digest + "\n", encoding="ascii")
            except OSError:
                pass
            return True
    args = ["ci"] if lock.is_file() else ["install"]
    print(f"[*] Installing web UI packages (npm {args[0]} in {app_dir.name})...")
    res = subprocess.run([npm_command(), *args], cwd=app_dir)
    if res.returncode != 0:
        print(f"[-] npm {args[0]} failed in {app_dir.name} (exit code {res.returncode})", file=sys.stderr)
        return False
    if lock.is_file() and modules.is_dir():
        try:
            stamp.write_text(_lock_digest(lock) + "\n", encoding="ascii")
        except OSError:
            pass
    return True


def build_extras(app_dir: pathlib.Path, repo_root: pathlib.Path) -> bool:
    """When emcc is there, build the remote screen renderer (WebAssembly) and the theme
    packages into <app>/public/assets for the screen preview. False when one of them failed
    (the previous files would otherwise be shipped as if they were new)."""
    remote_render_script = repo_root / "tools" / "remote_render" / "build.sh"
    theme_builder = repo_root / "tools" / "remote_render" / "build_theme.py"
    if not (shutil.which("emcc") and remote_render_script.is_file()):
        return True
    wasm_dest = app_dir / "public" / "assets"
    wasm_dest.mkdir(parents=True, exist_ok=True)
    print("[*] Compiling remote screen renderer WebAssembly...")
    res = subprocess.run(["bash", str(remote_render_script), "--wasm", str(wasm_dest)], capture_output=True, text=True)
    if res.returncode != 0:
        print(f"[-] WebAssembly build failed: {(res.stderr or res.stdout).strip()[-500:]}", file=sys.stderr)
        return False
    if theme_builder.is_file():
        res = subprocess.run([sys.executable, str(theme_builder), "--tar", str(wasm_dest / "themes")],
                             capture_output=True, text=True)
        if res.returncode != 0:
            print(f"[-] Theme build failed: {(res.stderr or res.stdout).strip()[-500:]}", file=sys.stderr)
            return False
    return True


def sync_dist_to_www(dist_dir: pathlib.Path, www_dir: pathlib.Path, repo_root: pathlib.Path,
                     renderer: pathlib.Path | None = None) -> bool:
    """Replace the whole content of www_dir with a Vite build and gzip it, as the Hub serves it.

    Everything in www_dir goes first: old hashed bundles, a theme removed from the project, or
    the other web UI's files would otherwise stay next to the new build. False when the copy
    or the gzip step failed."""
    if not (dist_dir / "index.html").is_file():
        print(f"[-] Expected build output {dist_dir / 'index.html'} not found.", file=sys.stderr)
        return False
    print(f"[*] Syncing compiled assets to {www_dir}...")
    www_dir.mkdir(parents=True, exist_ok=True)
    for p in www_dir.iterdir():
        if p.is_dir() and not p.is_symlink():
            shutil.rmtree(p)
        else:
            p.unlink()
    shutil.copytree(dist_dir, www_dir, dirs_exist_ok=True)
    if renderer and renderer.is_dir():
        shutil.copytree(renderer, www_dir / "assets", dirs_exist_ok=True)

    # Flash safety: Icons live in /cache/icons.tar.gz (packed: the Hub reads them from flash; an
    # archive without the pack index is unpacked to /tmp/www, as before).
    # Never copy individual icon files into payload/www flash partition.
    shutil.rmtree(www_dir / "assets" / "icons", ignore_errors=True)

    print("[*] Gzipping assets (.gz) for fast embedded delivery...")
    gzip_script = repo_root / "build" / "gzip_assets.py"
    res = subprocess.run([sys.executable, str(gzip_script), str(www_dir)], capture_output=True, text=True)
    if res.returncode != 0:
        print(f"[-] Gzip step failed: {(res.stderr or res.stdout).strip()[-500:]}", file=sys.stderr)
        return False
    return True


def run_vite_build(app_dir: pathlib.Path, extra_env: dict[str, str] | None = None) -> bool:
    """`npm run build` in app_dir; False when it failed (sync_dist_to_www checks its output)."""
    print(f"[*] Compiling frontend bundle with Vite in {app_dir.name}...")
    env = os.environ.copy()
    if extra_env:
        env.update(extra_env)
    res = subprocess.run([npm_command(), "run", "build"], cwd=app_dir, env=env)
    if res.returncode != 0:
        print(f"[-] Vite build failed in {app_dir.name} (exit code {res.returncode})", file=sys.stderr)
        return False
    return True


def sync_locales(dist_locales: pathlib.Path, locales_out: pathlib.Path) -> None:
    """Stage standalone on-demand language packs outside payload/www so they are published in the
    OTA manifest without occupying /cache/www on Hub flash."""
    shutil.rmtree(locales_out, ignore_errors=True)
    if not (dist_locales / "index.json").is_file():
        return
    locales_out.mkdir(parents=True, exist_ok=True)
    shutil.copytree(dist_locales, locales_out, dirs_exist_ok=True)
    print(f"[+] Staged on-demand language packs in {locales_out}")


def build_ui(app_dir: pathlib.Path, www_dir: pathlib.Path, repo_root: pathlib.Path) -> bool:
    """Build the shared renderer first so Vite can fingerprint it for immutable caching."""
    renderer = repo_root / "build" / "tmp" / "renderer"
    if not app_dir.is_dir():
        print(f"[-] Missing web UI source {app_dir}", file=sys.stderr)
        return False
    return (build_extras(renderer, repo_root) and ensure_node_modules(app_dir)
            and run_vite_build(app_dir)
            and sync_dist_to_www(app_dir / "dist", www_dir, repo_root, renderer / "public" / "assets"))


def build_webui(repo_root: pathlib.Path | None = None) -> bool:
    root = repo_root or pathlib.Path(__file__).resolve().parent.parent
    return build_ui(root / "app" / "ui", root / "payload" / "www", root)


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    sys.exit(0 if build_webui() else 1)
