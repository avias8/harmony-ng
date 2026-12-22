"""Fetches the models and landscapes of the scenes from Poly Haven (CC0) and cuts the views the
screens and the window show.

python fetch.py WORK_DIR    (needs numpy, scipy, Pillow and ImageMagick)
"""
import json
import subprocess
import sys
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import map_coordinates

MODELS = """modern_wooden_cabinet potted_plant_01 potted_plant_04 brass_vase_03 modern_coffee_table_01 sofa_02
mid_century_lounge_chair side_table_tall_01 desk_lamp_arm_01""".split()
# Panorama, direction, tilt and width of the view in degrees, aspect, then its grading.
VIEWS = {
    "cinema": ("lakeside_sunrise", 41, 7, 34, 2.2, "-gamma 0.24 -modulate 110,170"),
    "living": ("qwantani_dusk_2", 24, 7, 50, 1.78, "-gamma 0.38 -modulate 105,185"),
    "evening": ("lago_disola", 88, 17, 46, 1.78, "-gamma 0.42 -modulate 105,150"),
    "morning": ("qwantani_dusk_2", 24, 9, 55, 1.76, "-gamma 0.75 -modulate 105,140"),
}
Image.MAX_IMAGE_PIXELS = None
work = Path(sys.argv[1])


def get(url):
    request = urllib.request.Request(url, headers={"User-Agent": "asset-fetch"})
    return urllib.request.urlopen(request, timeout=300).read()


def save(url, path):
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(get(url))


def view(panorama, yaw, tilt, width, aspect):
    """A flat picture of what a camera in the panorama sees."""
    image = np.asarray(Image.open(panorama).convert("RGB"))
    rows, columns = image.shape[:2]
    w, h = 1600, int(1600 / aspect)
    focal = w / 2 / np.tan(np.radians(width / 2))
    x, y = np.meshgrid(np.arange(w) - w / 2, np.arange(h) - h / 2)
    t = np.radians(tilt)
    ahead, down = focal * np.cos(t) + y * np.sin(t), y * np.cos(t) - focal * np.sin(t)
    u = ((np.arctan2(x, ahead) + np.radians(yaw)) / (2 * np.pi) + 0.5) % 1 * (columns - 1)
    v = (np.arctan2(down, np.hypot(x, ahead)) / np.pi + 0.5) * (rows - 1)
    return Image.fromarray(np.stack([map_coordinates(image[..., c], [v, u], order=1) for c in range(3)], -1))


for name in MODELS:
    files = json.loads(get(f"https://api.polyhaven.com/files/{name}"))["gltf"]["2k"]["gltf"]
    save(files["url"], work / name / f"{name}.gltf")
    for path, part in files["include"].items():
        save(part["url"], work / name / path)
for name, (panorama, yaw, tilt, width, aspect, grade) in VIEWS.items():
    source = work / f"{panorama}.jpg"
    save(json.loads(get(f"https://api.polyhaven.com/files/{panorama}"))["tonemapped"]["url"], source)
    plain = work / f"plain-{name}.png"
    view(source, yaw, tilt, width, aspect).save(plain)
    subprocess.run(["convert", plain, *grade.split(), "-quality", "94", work / f"view-{name}.jpg"], check=True)
