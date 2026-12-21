"""Shrink a docs preview PNG to 256 colours when that keeps it faithful.

Usage: python3 -I scripts/docs-images/quantize.py IMAGE.png [IMAGE.png ...]

scripts/render-docs-images.sh calls this when neither oxipng nor pngquant is installed. Each image is
reduced to a 256-colour palette (median cut refined by k-means, no dithering) and written back only
if the result is smaller and close to the original: at most 0.05% of pixels may differ by more than
24 levels of luminance, and the 99.9th percentile difference may not exceed 24. Otherwise the file is
left as it is. Needs Pillow; without it the script exits quietly and leaves the files alone.
"""

import io
import sys
from pathlib import Path

try:
    from PIL import Image, ImageChops
except ImportError:
    sys.exit(0)

LIMIT = 24          # luminance levels
SHARE = 0.0005      # of all pixels


def faithful(original, reduced):
    hist = ImageChops.difference(original, reduced).convert("L").histogram()
    total = sum(hist)
    if sum(hist[LIMIT + 1:]) > total * SHARE:
        return False
    seen = 0
    for level, count in enumerate(hist):
        seen += count
        if seen >= total * 0.999:
            return level <= LIMIT
    return True


for name in sys.argv[1:]:
    path = Path(name)
    data = path.read_bytes()
    image = Image.open(io.BytesIO(data))
    if "A" in image.getbands() and image.getchannel("A").getextrema()[0] < 255:
        continue  # real transparency: a palette would lose it
    original = image.convert("RGB")
    reduced = original.quantize(colors=256, method=Image.Quantize.MEDIANCUT, kmeans=4, dither=Image.Dither.NONE)
    out = io.BytesIO()
    reduced.save(out, "PNG", optimize=True)
    if len(out.getvalue()) < len(data) and faithful(original, reduced.convert("RGB")):
        path.write_bytes(out.getvalue())
