"""Puts the renders in the app: each place sharp, out of focus, and small for its card.

python finish.py RENDERS_DIR ../TV/Assets.xcassets    (needs Pillow)
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageEnhance, ImageFilter

PLACES = ["cinema", "living", "evening", "game", "speaker", "record", "lamp", "desk", "morning"]


def put(image, name, quality):
    folder = Path(sys.argv[2]) / f"{name}.imageset"
    folder.mkdir(parents=True, exist_ok=True)
    image.save(folder / f"{name}.jpg", quality=quality, optimize=True, progressive=True, subsampling=0)
    info = {"images": [{"filename": f"{name}.jpg", "idiom": "universal"}], "info": {"author": "xcode", "version": 1}}
    (folder / "Contents.json").write_text(json.dumps(info, indent=2) + "\n")


for place in PLACES:
    file = Path(sys.argv[1]) / f"{place}.png"
    if not file.exists():
        print("missing", place)
        continue
    image = Image.open(file).convert("RGB").resize((1920, 1080), Image.LANCZOS)
    put(image, place, 88)
    soft = image.resize((480, 270), Image.LANCZOS).filter(ImageFilter.GaussianBlur(22))
    put(ImageEnhance.Brightness(soft).enhance(0.55), f"{place}-soft", 92)
    # The subject stands right of the middle, so the card leaves out part of the left side.
    put(image.crop((336, 60, 1920, 1049)).resize((792, 495), Image.LANCZOS), f"{place}-card", 86)
