"""Puts the renders in the app: each place sharp, out of focus, and small for its card.

python finish.py DAY_RENDERS NIGHT_RENDERS ../TV/Assets.xcassets    (needs Pillow)
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageEnhance, ImageFilter

PLACES = ["cinema", "living", "evening", "game", "speaker", "record", "lamp", "desk", "morning"]


def put(day, night, name, quality):
    folder = Path(sys.argv[3]) / f"{name}.imageset"
    folder.mkdir(parents=True, exist_ok=True)
    for image, end in (day, ""), (night, "-night"):
        image.save(folder / f"{name}{end}.jpg", quality=quality, optimize=True, progressive=True, subsampling=0)
    dark = {"appearances": [{"appearance": "luminosity", "value": "dark"}], "filename": f"{name}-night.jpg", "idiom": "universal"}
    info = {"images": [{"filename": f"{name}.jpg", "idiom": "universal"}, dark], "info": {"author": "xcode", "version": 1}}
    (folder / "Contents.json").write_text(json.dumps(info, indent=2) + "\n")


def soft(image, light):
    small = image.resize((480, 270), Image.LANCZOS).filter(ImageFilter.GaussianBlur(34 if light else 22))
    if light: return Image.blend(small, Image.new("RGB", small.size, (247, 245, 243)), 0.5)
    return ImageEnhance.Brightness(small).enhance(0.55)


# The subject stands right of the middle, so the card leaves out part of the left side.
def card(image): return image.crop((336, 60, 1920, 1049)).resize((792, 495), Image.LANCZOS)


for place in PLACES:
    day, night = (Image.open(Path(folder) / f"{place}.png").convert("RGB").resize((1920, 1080), Image.LANCZOS)
                  for folder in sys.argv[1:3])
    put(day, night, place, 88)
    put(soft(day, True), soft(night, False), f"{place}-soft", 92)
    put(card(day), card(night), f"{place}-card", 86)
