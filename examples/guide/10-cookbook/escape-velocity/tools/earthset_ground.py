"""Cut the lunar ground out of the Earthset photo, for the parallax push-in on scene IV.5.

  python tools/earthset_ground.py

Reads assets/return-earthset.jpg and writes assets/return-earthset-ground.png: the same frame,
transparent above the Moon's limb. The deck zooms the ground faster than the photo behind it,
both about Earth, so the near surface spreads out while Earth grows slowly: the parallax of
flying toward Earth. The limb is found per column as the first run of grey surface pixels below
the black sky (skipping Earth's blue and white), median-smoothed, then pulled one pixel into the
ground so the cut edge never carries sky. Also prints the anchor (Earth's centre on the limb) in
image pixels. Needs numpy, scipy and Pillow.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import median_filter

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "assets" / "return-earthset.jpg"
OUT = ROOT / "assets" / "return-earthset-ground.png"
RUN = 6         # rows of surface in a row that count as the limb
INSET_PX = 1.0  # pull the cut this far into the ground
FEATHER_PX = 1.2


def main() -> int:
    rgb = np.asarray(Image.open(SRC).convert("RGB")).astype(np.float64)
    h, w, _ = rgb.shape
    lum = rgb.mean(2)
    sat = rgb.max(2) - rgb.min(2)
    earth = ((rgb[:, :, 2] - rgb[:, :, 0] > 25) & (rgb[:, :, 2] > 80)) | (lum > 200)
    ground = (lum > 30) & (sat < 40) & ~earth
    # First row of a RUN-long stretch of ground, per column.
    runs = np.lib.stride_tricks.sliding_window_view(ground, RUN, axis=0).all(axis=2)
    limb = np.where(runs.any(axis=0), runs.argmax(axis=0), h).astype(np.float64)
    limb = median_filter(limb, size=9, mode="nearest") + INSET_PX
    rows = np.arange(h)[:, None]
    alpha = np.clip((rows - limb[None, :]) / FEATHER_PX + 0.5, 0, 1)
    out = np.dstack([rgb, alpha * 255]).round().astype(np.uint8)
    Image.fromarray(out, "RGBA").save(OUT, optimize=True)

    cols = np.where(earth[: int(h * 0.7)].any(axis=0))[0]
    ax = int(round((cols.min() + cols.max()) / 2))
    print(f"{OUT.relative_to(ROOT)}: {w}x{h}, {OUT.stat().st_size / 1e6:.2f} MB")
    print(f"Earth spans x {cols.min()}-{cols.max()} px; anchor on the limb at ({ax}, {limb[ax] - INSET_PX:.0f}) px")
    return 0


if __name__ == "__main__":
    sys.exit(main())
