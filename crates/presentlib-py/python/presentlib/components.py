"""Reusable pure-Python slide component recipes that adapt to the active ``Theme``."""

from __future__ import annotations

from collections.abc import Sequence
from typing import Literal, TypeAlias

from ._dsl import bullets, card, codeblock, column, h2, h3, p, row
from ._elements import Card, Column, Divider, Row
from ._node import Element
from ._style import Length, Spacing

Tone: TypeAlias = Literal["info", "success", "warning", "danger"]
KpiItem: TypeAlias = tuple[str, str] | tuple[str, str, str]

_TONE_PALETTE: dict[Tone, tuple[str, str, str]] = {
    "info": ("#0284c7", "#f0f9ff", "#0c4a6e"),
    "success": ("#16a34a", "#f0fdf4", "#14532d"),
    "warning": ("#d97706", "#fffbeb", "#78350f"),
    "danger": ("#dc2626", "#fef2f2", "#7f1d1d"),
}

__all__ = [
    "callout",
    "code_with_notes",
    "comparison",
    "kpi_card",
    "kpi_strip",
    "section_divider",
]


def kpi_card(
    label: str,
    value: str,
    *,
    delta: str | None = None,
    delta_color: str | None = None,
    accent: str | None = None,
    fill: str = "var(--surface, #ffffff)",
    border: str = "1pt solid var(--border, #d4dde0)",
    padding: Spacing = 16,
    radius: Length = 8,
    flex: float | str = 1,
) -> Card:
    """Metric card displaying a label, headline value, and optional delta."""
    extra = {"border-top": f"3pt solid {accent}"} if accent else None
    with card(
        fill=fill,
        border=border,
        padding=padding,
        radius=radius,
        gap=4,
        flex=flex,
        extra=extra,
    ) as el:
        p(label, size=11, color="var(--muted, #475569)")
        p(value, size=24, bold=True, color=accent or "var(--primary, #173e43)")
        if delta is not None:
            p(
                delta,
                size=11,
                bold=True,
                color=delta_color or "var(--accent, #17665b)",
            )
    return el


def kpi_strip(
    items: Sequence[KpiItem],
    *,
    gap: Length = 16,
    accent: str | None = None,
) -> Row:
    """Horizontal strip of equal-width KPI cards from ``(label, value[, delta])`` tuples."""
    with row(gap=gap) as el:
        for item in items:
            if len(item) == 3:
                label, value, delta = item
                kpi_card(label, value, delta=delta, accent=accent)
            else:
                label, value = item
                kpi_card(label, value, accent=accent)
    return el


def callout(
    title: str,
    body: str | Element,
    *,
    tone: Tone = "info",
    padding: Spacing = (12, 16),
    radius: Length = 6,
) -> Card:
    """Highlighted callout card with tone-coded accent bar."""
    if tone not in _TONE_PALETTE:
        raise ValueError(f"Unsupported callout tone: {tone!r}")
    border_color, bg_color, title_color = _TONE_PALETTE[tone]
    with card(
        fill=bg_color,
        padding=padding,
        radius=radius,
        gap=4,
        extra={"border-left": f"4pt solid {border_color}"},
    ) as el:
        p(title, size=13, bold=True, color=title_color)
        if isinstance(body, str):
            p(body, size=12, color="#1f2937")
        else:
            el.append(body)
    return el


def comparison(
    left_title: str,
    left_items: Sequence[str | Element],
    right_title: str,
    right_items: Sequence[str | Element],
    *,
    gap: Length = 24,
    left_accent: str = "var(--primary, #173e43)",
    right_accent: str = "var(--accent, #17665b)",
) -> Row:
    """Two side-by-side equal-width cards comparing two lists of points."""
    with row(gap=gap) as el:
        for title, items, accent in (
            (left_title, left_items, left_accent),
            (right_title, right_items, right_accent),
        ):
            with card(
                fill="var(--surface, #ffffff)",
                border="1pt solid var(--border, #d4dde0)",
                padding=16,
                radius=8,
                gap=10,
                flex=1,
                extra={"border-top": f"3pt solid {accent}"},
            ):
                h3(title, size=16, bold=True, color=accent)
                bullets(items, size=12, color="var(--text, #0f172a)")
    return el


def section_divider(
    title: str,
    *,
    subtitle: str | None = None,
    eyebrow: str | None = None,
    accent: str = "var(--accent, #17665b)",
) -> Column:
    """Centered section opener with optional eyebrow, accent rule, and subtitle."""
    with column(
        gap=12,
        flex=1,
        align_items="center",
        justify_content="center",
    ) as el:
        if eyebrow is not None:
            p(eyebrow.upper(), size=11, bold=True, color=accent, align="center")
        h2(title, size=36, bold=True, color="var(--primary, #173e43)", align="center")
        Divider(width=64, thickness=3, color=accent)
        if subtitle is not None:
            p(subtitle, size=15, color="var(--muted, #475569)", align="center")
    return el


def code_with_notes(
    code: str,
    notes: Sequence[str | Element],
    *,
    lang: str = "python",
    title: str | None = None,
    line_numbers: bool = True,
    gap: Length = 20,
) -> Row:
    """Two-column split pairing a syntax-highlighted code block with bullet notes."""
    with row(gap=gap, align_items="stretch") as el:
        codeblock(
            code,
            lang=lang,
            title=title,
            line_numbers=line_numbers,
            flex=3,
            size=10,
        )
        with column(gap=8, flex=2, padding=(4, 0)):
            p("Highlights", size=13, bold=True, color="var(--primary, #173e43)")
            bullets(notes, size=12, color="var(--text, #0f172a)")
    return el
