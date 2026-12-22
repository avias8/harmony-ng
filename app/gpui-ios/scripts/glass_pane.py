"""Draws assets/activities/glass.webp: a pane of frosted glass with light on its edges.

python glass_pane.py OUT.webp    (needs numpy and Pillow)
"""
import sys
import numpy as np
from PIL import Image

W, H, R = 700, 1000, 88
y, x = np.mgrid[0:H, 0:W].astype(np.float32) + 0.5
# The distance to the edge of a round rectangle, inside positive.
qx, qy = np.abs(x - W / 2) - (W / 2 - R), np.abs(y - H / 2) - (H / 2 - R)
edge = R - np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) - np.minimum(np.maximum(qx, qy), 0)
inside = np.clip(edge, 0, 1)
u, v = x / W, y / H
# Light from the top left, a little from the bottom right.
fall = 0.6 * u + 0.8 * v
body = 0.21 - 0.15 * np.clip(fall / 1.1, 0, 1) + 0.05 * np.exp(-((fall - 1.4) / 0.22) ** 2)
# A soft band of light across the pane.
body += 0.055 * np.exp(-((u - 0.55 * v - 0.42) / 0.13) ** 2) * (1 - v) ** 0.5
rim_light = 0.2 + 0.72 * np.exp(-((fall - 0.05) / 0.42) ** 2) + 0.42 * np.exp(-((fall - 1.4) / 0.24) ** 2)
rim = np.exp(-((edge - 1.8) / 1.5) ** 2) * rim_light
# Thick glass bends light just inside its edge.
bevel = np.exp(-(edge / 15) ** 2) * 0.13 * rim_light
frost = np.random.default_rng(7).normal(0, 0.0035, (H, W))
alpha = np.clip(body + bevel + rim + frost, 0, 0.95) * inside
out = np.dstack([np.full((H, W, 3), 255, np.uint8), (alpha * 255).astype(np.uint8)])
Image.fromarray(out, "RGBA").save(sys.argv[1], quality=92, method=6, exact=True)
