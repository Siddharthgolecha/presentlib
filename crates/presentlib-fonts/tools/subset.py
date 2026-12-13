#!/usr/bin/env python3
"""Subset the upstream TTFs into crates/presentlib-fonts/fonts/.

Usage: subset.py SOURCE_DIR [OUT_DIR]

SOURCE_DIR holds the unmodified upstream files (LiberationSans-Regular.ttf, Carlito-Bold.ttf, ...).
Only glyphs are removed: family names, `name` table, advance widths, kerning and OpenType layout
features are untouched, so layout measured with the subset equals layout measured with the original
for every retained code point. See FONTS.md for the exact code point ranges.
"""

import hashlib
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

FILES = [
    f"{family}-{style}.ttf"
    for family in ("LiberationSans", "LiberationSerif", "LiberationMono", "Carlito", "Caladea")
    for style in ("Regular", "Bold", "Italic", "BoldItalic")
]

# (first, last) inclusive code point ranges kept in every face.
RANGES = [
    (0x0020, 0x007E),  # Basic Latin
    (0x00A0, 0x024F),  # Latin-1 Supplement, Latin Extended-A/B
    (0x02B0, 0x02FF),  # Spacing modifier letters
    (0x0300, 0x036F),  # Combining diacritical marks
    (0x0370, 0x03FF),  # Greek and Coptic
    (0x0400, 0x052F),  # Cyrillic and Cyrillic Supplement
    (0x1E00, 0x1EFF),  # Latin Extended Additional (Vietnamese)
    (0x2000, 0x206F),  # General punctuation
    (0x2070, 0x209F),  # Superscripts and subscripts
    (0x20A0, 0x20CF),  # Currency symbols
    (0x2100, 0x214F),  # Letterlike symbols
    (0x2150, 0x218F),  # Number forms
    (0x2190, 0x21FF),  # Arrows
    (0x2200, 0x22FF),  # Mathematical operators
    (0x2300, 0x23FF),  # Miscellaneous technical
    (0x2500, 0x259F),  # Box drawing and block elements
    (0x25A0, 0x25FF),  # Geometric shapes
    (0x2600, 0x26FF),  # Miscellaneous symbols
    (0x2700, 0x27BF),  # Dingbats
    (0xFB00, 0xFB06),  # Latin ligatures
    (0xFFFD, 0xFFFD),  # Replacement character
]


def codepoints() -> list[int]:
    return [cp for first, last in RANGES for cp in range(first, last + 1)]


def main() -> None:
    src = Path(sys.argv[1])
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).resolve().parent.parent / "fonts"
    out.mkdir(parents=True, exist_ok=True)
    options = subset.Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.name_languages = ["*"]
    options.notdef_outline = True
    options.glyph_names = False
    options.hinting = False
    options.legacy_kern = True
    options.legacy_cmap = False
    options.drop_tables = [t for t in options.drop_tables if t not in ("DSIG",)] + ["DSIG"]
    options.recalc_bounds = True
    options.recalc_timestamp = False
    total = 0
    for name in FILES:
        font = TTFont(src / name, recalcTimestamp=False)
        subsetter = subset.Subsetter(options)
        subsetter.populate(unicodes=codepoints())
        subsetter.subset(font)
        target = out / name
        font.save(target)
        data = target.read_bytes()
        total += len(data)
        print(f"{name:34} {len(data):8} {hashlib.sha256(data).hexdigest()}")
    print(f"total {total}")


if __name__ == "__main__":
    main()
