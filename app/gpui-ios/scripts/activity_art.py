"""Draws the activity icons in assets/activities: Phosphor's shapes (MIT, the set and the version
Harmony-NG's web app and remotes use) as frosted glass, lit from the top left like glass.webp.

python activity_art.py PHOSPHOR OUT_DIR    (needs numpy, scipy, Pillow and cairosvg)

PHOSPHOR is the unpacked npm package @phosphor-icons/core 2.1.1. An icon has the name of its
keyword's art in `ui::activity_art`.
"""
import io
import sys
from pathlib import Path

import cairosvg
import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter as blur

# Phosphor's name (tools/remote_render/icon_sets.json) and the colour of the glass.
ICONS = {
    "tv": ("television", 0x4A8BFF),
    "stream": ("monitor-play", 0x7A6BFF),
    "movie": ("film-slate", 0xA968FF),
    "film": ("film-strip", 0xFF5A7A),
    "game": ("game-controller", 0x35E0B0),
    "music": ("music-notes", 0xFF6F9C),
    "vinyl": ("vinyl-record", 0xFF9A5C),
    "speaker": ("speaker-hifi", 0xFF5F9A),
    "soundbar": ("speaker-simple-high", 0xFF7F8A),
    "projector": ("projector-screen", 0x5AA8FF),
    "disc": ("disc", 0x6FC3FF),
    "satellite": ("broadcast", 0x4FC8E8),
    "pc": ("desktop", 0x5AB4FF),
    "bulb": ("lightbulb", 0xFFC24A),
    "night": ("moon-stars", 0x8A8CFF),
    "fire": ("fire", 0xFF7A3C),
    "sunrise": ("sun-horizon", 0xFFA24F),
    "fan": ("fan", 0x4FD8D0),
    "power": ("power", 0xFF6B7A),
}
SIDE = 640
# Room around the shape for its shadow.
SHAPE = round(SIDE * 0.72)
Y, X = np.mgrid[0:SIDE, 0:SIDE] / SIDE


def shape(svg):
    png = cairosvg.svg2png(svg.replace("currentColor", "#000").encode(), output_width=SHAPE * 2, output_height=SHAPE * 2)
    alpha = np.asarray(Image.open(io.BytesIO(png)).resize((SHAPE, SHAPE), Image.LANCZOS))[..., 3] / 255
    full, edge = np.zeros((SIDE, SIDE)), (SIDE - SHAPE) // 2
    full[edge : edge + SHAPE, edge : edge + SHAPE] = alpha
    return full


def over(image, colour, alpha):
    alpha = np.clip(alpha, 0, 1)[..., None]
    image[..., :3] = colour * alpha + image[..., :3] * (1 - alpha)
    image[..., 3:] = alpha + image[..., 3:] * (1 - alpha)


def glass(svg, colour):
    body = shape(svg)
    tint = np.array([colour >> 16 & 255, colour >> 8 & 255, colour & 255]) / 255
    down = np.clip((X * 0.35 + Y * 0.9 - 0.2) / 0.8, 0, 1)
    image = np.zeros((SIDE, SIDE, 4))
    over(image, tint * 0.12, np.roll(blur(body, 20), 18, 0) * 0.42 * (1 - body))
    share = down[..., None]
    over(image, (1 - share) + (tint * 0.72 + 0.28) * share, body * (0.9 - 0.42 * down))
    # The rim catches the light where it faces it, and a little of the icon's colour opposite.
    slope_y, slope_x = np.gradient(blur(body, 2))
    facing = (slope_x * 0.5 + slope_y * 0.87) * 9
    rim = np.exp(-distance_transform_edt(body > 0.5) / 2)
    over(image, np.ones(3), body * (np.clip(facing, 0, 1) * 0.95 + rim * 0.35))
    over(image, tint * 0.55 + 0.45, body * np.clip(-facing, 0, 1) * 0.45)
    alpha = image[..., 3:]
    colours = image[..., :3] / np.maximum(alpha, 1e-4)
    return Image.fromarray((np.clip(np.concatenate([colours, alpha], 2), 0, 1) * 255 + 0.5).astype(np.uint8))


if __name__ == "__main__":
    phosphor, out = Path(sys.argv[1]), Path(sys.argv[2])
    for art, (name, colour) in ICONS.items():
        svg = (phosphor / f"assets/fill/{name}-fill.svg").read_text()
        glass(svg, colour).save(out / f"{art}.webp", quality=90, method=6)
