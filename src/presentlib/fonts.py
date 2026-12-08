"""Font discovery and text metrics (no rendering needed).

We measure text with real font metrics so that layouts are computed exactly
instead of guessed - this is what keeps generated slides from overflowing or
looking misaligned.
"""

from __future__ import annotations

import os
import re
import sys
from functools import lru_cache
from pathlib import Path

from fontTools.ttLib import TTCollection, TTFont

_FONT_DIRS = [
    "/System/Library/Fonts",
    "/System/Library/Fonts/Supplemental",
    "/Library/Fonts",
    "~/Library/Fonts",
    "/usr/share/fonts",
    "/usr/local/share/fonts",
    "~/.fonts",
    "~/.local/share/fonts",
    "C:/Windows/Fonts",
    "~/AppData/Local/Microsoft/Windows/Fonts",
]
_EXTRA_DIRS: list[str] = []
_FALLBACKS = ["Arial", "Helvetica", "Liberation Sans", "DejaVu Sans"]


def add_font_dir(path: str | os.PathLike) -> None:
    """Register an additional directory to search for fonts used in measurement."""
    _EXTRA_DIRS.append(str(path))
    _file_index.cache_clear()
    load_font.cache_clear()


def _norm(s: str) -> str:
    return re.sub(r"[^a-z0-9]", "", s.lower())


@lru_cache(maxsize=1)
def _file_index() -> dict[str, list[str]]:
    idx: dict[str, list[str]] = {}
    for d in _EXTRA_DIRS + _FONT_DIRS:
        root = Path(os.path.expanduser(d))
        if not root.is_dir():
            continue
        for p in root.rglob("*"):
            if p.suffix.lower() in (".ttf", ".otf", ".ttc"):
                idx.setdefault(_norm(p.stem), []).append(str(p))
    return idx


class FontMetrics:
    def __init__(self, font: TTFont, path: str):
        self.path = path
        self.upm = font["head"].unitsPerEm
        hhea = font["hhea"]
        self.ascent = hhea.ascent
        self.descent = abs(hhea.descent)
        self.line_gap = hhea.lineGap
        os2 = font["OS/2"] if "OS/2" in font else None
        self.win_ascent = getattr(os2, "usWinAscent", self.ascent)
        self.win_descent = getattr(os2, "usWinDescent", self.descent)
        self.cap_height = getattr(os2, "sCapHeight", 0) or int(self.ascent * 0.7)
        self.cmap = font.getBestCmap() or {}
        self.hmtx = font["hmtx"].metrics
        space = self.cmap.get(32)
        self.space = self.hmtx[space][0] if space else self.upm // 4
        n = self.cmap.get(ord("n"))
        self._fallback_adv = self.hmtx[n][0] if n else self.upm // 2
        self._cache: dict[str, float] = {}

    def advance(self, ch: str) -> int:
        g = self.cmap.get(ord(ch))
        if g is None:
            return self._fallback_adv
        return self.hmtx[g][0]

    def width(self, text: str, size: float) -> float:
        w = self._cache.get(text)
        if w is None:
            w = sum(self.advance(c) for c in text)
            if len(self._cache) < 20000:
                self._cache[text] = w
        return w * size / self.upm

    def line_height(self, size: float) -> float:
        """Height of one line at 100% line spacing, as PowerPoint lays it out."""
        return size * _line_factor(self)

    def baseline(self, size: float) -> float:
        return self.ascent * size / self.upm


def _line_factor(m: FontMetrics) -> float:
    # PowerPoint uses ~1.2 x font size for single spacing on most fonts; fonts with
    # tall vertical metrics get proportionally more. Calibrated against PowerPoint.
    natural = (m.ascent + m.descent + m.line_gap) / m.upm
    return max(1.2, natural * 1.04) if natural > 1.2 else 1.2


def _load(path: str, want: str | None = None) -> TTFont:
    if path.lower().endswith(".ttc"):
        coll = TTCollection(path, lazy=True)
        fonts = coll.fonts
        if want:
            for f in fonts:
                if _norm(_full_name(f)) == want:
                    return f
        return fonts[0]
    return TTFont(path, lazy=True)


def _full_name(f: TTFont) -> str:
    name = f["name"]
    return str(name.getDebugName(4) or name.getDebugName(1) or "")


_SUFFIXES = {
    (False, False): ["", "regular", "roman", "book", "-regular"],
    (True, False): ["bold"],
    (False, True): ["italic", "oblique"],
    (True, True): ["bolditalic", "boldoblique"],
}


def _find(typeface: str, bold: bool, italic: bool) -> tuple[str, str | None] | None:
    idx = _file_index()
    base = _norm(typeface)
    for suf in _SUFFIXES[(bold, italic)]:
        key = base + _norm(suf)
        if key in idx:
            return idx[key][0], None
    # Collections (e.g. HelveticaNeue.ttc) or unusual file names: scan names.
    want = base + ("bold" if bold else "") + ("italic" if italic else "")
    first = _norm(typeface.split()[0]) if typeface.split() else base
    for key, paths in idx.items():
        if not key.startswith(first):
            continue
        for p in paths:
            try:
                if p.lower().endswith(".ttc"):
                    for f in TTCollection(p, lazy=True).fonts:
                        if _norm(_full_name(f)) in (want, base + ("regular" if not (bold or italic) else "")):
                            return p, _norm(_full_name(f))
                else:
                    f = TTFont(p, lazy=True)
                    if _norm(_full_name(f)) == want:
                        return p, None
            except Exception:
                continue
    return None


@lru_cache(maxsize=256)
def load_font(typeface: str, bold: bool = False, italic: bool = False) -> FontMetrics:
    """Return metrics for a typeface, falling back to a metric-similar font."""
    for tf, b, i in [(typeface, bold, italic), (typeface, bold, False), (typeface, False, False)] + [
        (fb, bold, italic) for fb in _FALLBACKS
    ] + [(fb, False, False) for fb in _FALLBACKS]:
        hit = _find(tf, b, i)
        if hit:
            path, want = hit
            try:
                return FontMetrics(_load(path, want), path)
            except Exception:
                continue
    raise RuntimeError(
        "No usable font found for text measurement. Install Arial or DejaVu Sans, "
        "or call presentlib.fonts.add_font_dir()."
    )


def platform_note() -> str:
    return sys.platform
