"""Makes the pictures in assets/scenes from the renders: the card, whose lower part melts into
frosted glass for the text, the square of a starting activity and the small tile. Also the lit
edge of a card.

python finish.py RENDERS_DIR ../../assets/scenes    (needs numpy, scipy and Pillow)
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

# The middle and the width of the square, as parts of the picture.
SQUARES = {
    "cinema": (0.5, 0.30, 0.88),
    "living": (0.5, 0.31, 0.84),
    "evening": (0.52, 0.36, 0.96),
    "record": (0.60, 0.36, 0.8),
    "game": (0.5, 0.36, 0.96),
    "speaker": (0.47, 0.40, 0.9),
    "lamp": (0.5, 0.38, 0.98),
    "desk": (0.52, 0.36, 0.98),
    "morning": (0.52, 0.38, 0.96),
}
W, H = 900, 1286


def card(image):
    small = np.asarray(image.resize((W // 4, H // 4), Image.LANCZOS)) / 255
    soft = np.stack([gaussian_filter(small[..., c], 16, mode="nearest") for c in range(3)], -1)
    soft = Image.fromarray((np.clip(soft, 0, 1) * 255).astype(np.uint8)).resize((W, H), Image.BICUBIC)
    sharp = np.asarray(image) / 255
    tint = sharp.reshape(-1, 3).mean(0)
    tint = tint / tint.max()
    down = np.clip((np.linspace(0, 1, H)[:, None, None] - 0.53) / 0.15, 0, 1)
    down = down * down * (3 - 2 * down)
    glass = np.asarray(soft) / 255 * 0.6 + tint * 0.13 + 0.03
    return Image.fromarray((np.clip(sharp * (1 - down) + glass * down, 0, 1) * 255 + 0.5).astype(np.uint8))


def edge(w=700, h=1000, r=88):
    """Light on the edges of a pane of glass, brightest at the top left."""
    y, x = np.mgrid[0:h, 0:w].astype(np.float32) + 0.5
    qx, qy = np.abs(x - w / 2) - (w / 2 - r), np.abs(y - h / 2) - (h / 2 - r)
    inside = r - np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) - np.minimum(np.maximum(qx, qy), 0)
    fall = 0.6 * x / w + 0.8 * y / h
    lit = 0.2 + 0.72 * np.exp(-(((fall - 0.05) / 0.42) ** 2)) + 0.42 * np.exp(-(((fall - 1.4) / 0.24) ** 2))
    alpha = np.exp(-(((inside - 1.8) / 1.5) ** 2)) * lit + np.exp(-((inside / 15) ** 2)) * 0.13 * lit
    alpha = np.clip(alpha, 0, 0.95) * np.clip(inside, 0, 1)
    return Image.fromarray(np.dstack([np.full((h, w, 3), 255, np.uint8), (alpha * 255).astype(np.uint8)]), "RGBA")


renders, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
edge().save(out / "edge.webp", quality=92, method=6, exact=True)
for name, (x, y, width) in SQUARES.items():
    image = Image.open(renders / f"{name}.png").convert("RGB").resize((W, H), Image.LANCZOS)
    card(image).save(out / f"{name}.webp", quality=86, method=6)
    side = round(width * W)
    left, top = min(max(round(x * W - side / 2), 0), W - side), max(round(y * H - side / 2), 0)
    square = image.crop((left, top, left + side, top + side))
    square.resize((700, 700), Image.LANCZOS).save(out / f"{name}-square.webp", quality=86, method=6)
    square.resize((200, 200), Image.LANCZOS).save(out / f"{name}-tile.webp", quality=88)
