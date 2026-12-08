"""Text measurement and wrapping using real font metrics."""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from .fonts import FontMetrics, load_font
from .richtext import Paragraph, Run
from .theme import Theme

_TOKEN = re.compile(r"\s+|[^\s]+")
SUPER_SCALE = 0.7


@dataclass
class TStyle:
    size: float
    weight: str
    font: str
    color: str
    italic: bool
    align: str
    valign: str
    line_spacing: float
    space_after: float


def resolve_style(theme: Theme, props, default_style: str | None = None, align: str = "left", valign: str = "top") -> TStyle:
    base = theme.style(getattr(props, "style", None) or default_style)
    g = lambda k: getattr(props, k, None)  # noqa: E731
    return TStyle(
        size=g("size") or base.size,
        weight=g("weight") or base.weight,
        font=g("font") or base.font,
        color=g("color") or base.color,
        italic=g("italic") if g("italic") is not None else base.italic,
        align=g("align") or align,
        valign=g("valign") or valign,
        line_spacing=g("line_spacing") or base.line_spacing,
        space_after=g("space_after") if g("space_after") is not None else base.space_after,
    )


def run_face(theme: Theme, ts: TStyle, run: Run) -> tuple[str, bool, bool, float]:
    """-> (typeface, bold_flag, italic, size) for a run."""
    weight = run.weight or ts.weight
    if run.bold is True and weight not in ("semibold", "bold"):
        weight = "bold"
    elif run.bold is False and weight in ("semibold", "bold"):
        weight = "regular"
    typeface, bold = theme.family(ts.font).resolve(weight)
    italic = run.italic if run.italic is not None else ts.italic
    size = run.size or ts.size
    return typeface, bold, bool(italic), size


def metrics_for(theme: Theme, ts: TStyle, run: Run | None = None) -> tuple[FontMetrics, float]:
    run = run or Run("")
    typeface, bold, italic, size = run_face(theme, ts, run)
    return load_font(typeface, bold, italic), size


@dataclass
class Line:
    width: float
    height: float
    baseline: float


@dataclass
class TextLayout:
    lines: list[list[Line]] = field(default_factory=list)  # per paragraph
    width: float = 0.0
    height: float = 0.0

    @property
    def line_count(self) -> int:
        return sum(len(p) for p in self.lines)

    @property
    def first_baseline(self) -> float:
        for p in self.lines:
            if p:
                return p[0].baseline
        return 0.0

    @property
    def wrapped(self) -> bool:
        return any(len(p) > 1 for p in self.lines)


def _line_metrics(m: FontMetrics, size: float, spacing: float) -> tuple[float, float]:
    lh = m.line_height(size) * spacing
    # baseline sits after the ascent portion; reduced spacing trims from the top
    natural = m.line_height(size)
    asc = natural * m.ascent / (m.ascent + m.descent)
    return lh, asc - (natural - lh)


def layout_text(theme: Theme, ts: TStyle, paragraphs: list[Paragraph], max_width: float | None, indent: float = 0.0) -> TextLayout:
    out = TextLayout()
    limit = None if max_width is None else max(1.0, max_width - indent) * 0.995 - 0.5
    base_m, base_size = metrics_for(theme, ts)
    total_h = 0.0
    max_w = 0.0
    for pi, para in enumerate(paragraphs):
        # Build words: (width, trailing_space_width, line_height, baseline)
        words: list[list[float]] = []
        prev_space = True
        for run in para:
            m, size = metrics_for(theme, ts, run)
            msize = size * SUPER_SCALE if run.baseline else size
            lh, bl = _line_metrics(m, size, ts.line_spacing)
            for tok in _TOKEN.findall(run.text):
                w = m.width(tok, msize)
                if tok.isspace():
                    if words:
                        words[-1][1] += w
                    prev_space = True
                else:
                    if prev_space or not words:
                        words.append([w, 0.0, lh, bl])
                    else:
                        words[-1][0] += w
                        words[-1][2] = max(words[-1][2], lh)
                        words[-1][3] = max(words[-1][3], bl)
                    prev_space = False
        lines: list[Line] = []
        if not words:
            lh, bl = _line_metrics(base_m, base_size, ts.line_spacing)
            lines.append(Line(0.0, lh, bl))
        else:
            cur_w, pending, cur_h, cur_b, started = 0.0, 0.0, 0.0, 0.0, False
            for w, sp, lh, bl in words:
                if started and limit is not None and cur_w + pending + w > limit:
                    lines.append(Line(cur_w, cur_h, cur_b))
                    cur_w, pending, cur_h, cur_b = 0.0, 0.0, 0.0, 0.0
                    started = False
                cur_w += pending + w
                pending = sp
                cur_h = max(cur_h, lh)
                cur_b = max(cur_b, bl)
                started = True
            lines.append(Line(cur_w, cur_h, cur_b))
        out.lines.append(lines)
        total_h += sum(l.height for l in lines)
        if pi < len(paragraphs) - 1:
            total_h += ts.space_after
        max_w = max(max_w, max(l.width for l in lines) + indent)
    out.width = max_w
    out.height = total_h
    return out
