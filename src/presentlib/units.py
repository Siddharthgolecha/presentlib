"""Length parsing. Internally every length is expressed in points (1/72 in)."""

from __future__ import annotations

import re
from typing import Union

Length = Union[float, int, str]

EMU_PER_PT = 12700
_UNITS = {
    "pt": 1.0,
    "in": 72.0,
    "cm": 72.0 / 2.54,
    "mm": 72.0 / 25.4,
    "px": 72.0 / 96.0,  # CSS pixel; a 16:9 slide is 1280x720 px
    "emu": 1.0 / EMU_PER_PT,
}
_RE = re.compile(r"^\s*(-?\d+(?:\.\d+)?)\s*(pt|in|cm|mm|px|emu|%)?\s*$")


def is_percent(value: Length | None) -> bool:
    return isinstance(value, str) and value.strip().endswith("%")


def to_pt(value: Length | None, reference: float | None = None) -> float | None:
    """Convert a length to points.

    Bare numbers are points. Percentages require ``reference`` (in points).
    """
    if value is None:
        return None
    if isinstance(value, (int, float)):
        return float(value)
    m = _RE.match(value)
    if not m:
        raise ValueError(f"Invalid length: {value!r} (use e.g. 12, '12pt', '1in', '2cm', '40px', '50%')")
    num, unit = float(m.group(1)), m.group(2) or "pt"
    if unit == "%":
        if reference is None:
            raise ValueError(f"Percentage length {value!r} used where no reference size is available")
        return num / 100.0 * reference
    return num * _UNITS[unit]


def emu(pt: float) -> int:
    return int(round(pt * EMU_PER_PT))


def spacing(value, reference_w: float | None = None, reference_h: float | None = None) -> tuple[float, float, float, float]:
    """Parse CSS-like spacing -> (top, right, bottom, left) in points."""
    if value is None:
        return (0.0, 0.0, 0.0, 0.0)
    if isinstance(value, (int, float, str)):
        v = to_pt(value, reference_w)
        return (v, v, v, v)
    vals = list(value)
    if len(vals) == 1:
        vals = vals * 4
    elif len(vals) == 2:
        vals = [vals[0], vals[1], vals[0], vals[1]]
    elif len(vals) == 3:
        vals = [vals[0], vals[1], vals[2], vals[1]]
    elif len(vals) != 4:
        raise ValueError(f"Spacing must have 1-4 values, got {value!r}")
    t, r, b, l = vals
    return (to_pt(t, reference_h), to_pt(r, reference_w), to_pt(b, reference_h), to_pt(l, reference_w))
