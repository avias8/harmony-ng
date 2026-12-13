"""Local post-build size check for the two independent Hub browser distributions."""
from pathlib import Path
from shutil import copytree
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
# Review thresholds for this candidate, not measurements of free flash or RAM.
# Include copied binary assets as well as compressed UI files.
LIMITS = {
    "android-app": (530 * 1024, 242 * 1024),
    "frontend": (276 * 1024, 143 * 1024),
}


def check(name, total_limit, file_limit):
    source = ROOT / name / "dist"
    if not (source / "index.html").is_file() or not any((source / "assets").glob("*.js")):
        raise SystemExit(f"Build {name} first")
    with tempfile.TemporaryDirectory() as temp:
        folder = copytree(source, Path(temp) / "www")
        subprocess.run([sys.executable, str(ROOT / "build/gzip_assets.py"), str(folder)],
                       check=True, stdout=subprocess.DEVNULL)
        files = [(p.stat().st_size, p.relative_to(folder).as_posix())
                 for p in folder.rglob("*") if p.is_file()]
        total = sum(size for size, _ in files)
        largest, path = max(files)
        print(f"{name} total {total}/{total_limit} bytes, largest {path} {largest}/{file_limit}")
        return total <= total_limit and largest <= file_limit


if __name__ == "__main__":
    results = [check(name, *limits) for name, limits in LIMITS.items()]
    if not all(results):
        raise SystemExit("Browser assets exceed the review budget")
