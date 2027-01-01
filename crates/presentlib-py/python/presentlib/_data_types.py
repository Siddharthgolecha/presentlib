"""Immutable authoring values for charts and tables."""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass
from datetime import date
from decimal import Decimal
from math import isfinite
from typing import Any, Literal

from ._chart_spec import ErrorBars, Trendline
from ._validation import (  # noqa: F401  (bounded is re-exported for data.py)
    MAX_COLUMNS,
    MAX_ITEMS,
    bounded,
    bounded_items,
    finite_number,
    printable_label,
)

ChartKind = Literal[
    "column",
    "bar",
    "stacked-column",
    "stacked-bar",
    "stacked-column-100",
    "stacked-bar-100",
    "line",
    "area",
    "stacked-area",
    "pie",
    "doughnut",
    "radar",
    "scatter",
    "combo",
    "waterfall",
    "funnel",
    "treemap",
    "histogram",
    "box-whisker",
    "sunburst",
]
Cell = str | int | float | Decimal | date | None

_SERIES_KINDS = frozenset({"column", "line", "area"})
_SERIES_AXES = frozenset({"left", "right", "secondary", "y2"})


def _table_cell(cell: Any, where: str) -> str:
    """Stringify one table cell; ``None`` becomes ``""``."""
    if isinstance(cell, (float, Decimal)) and not isfinite(cell):
        raise ValueError(f"{where}: expected a finite value")
    if cell is not None and not isinstance(cell, (str, int, float, Decimal, date)):
        raise TypeError(f"{where}: unsupported value")
    return "" if cell is None else str(cell)


@dataclass(frozen=True)
class ChartSeries:
    """A single named numeric series with optional styling, trendlines, and error bars."""

    name: str
    values: tuple[float, ...]
    color: str | None = None
    kind: Literal["column", "line", "area"] | None = None
    axis: Literal["left", "right", "secondary", "y2"] | None = None
    smooth: bool | None = None
    marker: str | None = None
    format: str | None = None
    show_values: bool | None = None
    trendlines: tuple[Trendline, ...] = ()
    error_bars: ErrorBars | None = None

    def __init__(
        self,
        name: str,
        values: Iterable[float | Decimal],
        *,
        color: str | None = None,
        kind: Literal["column", "line", "area"] | None = None,
        axis: Literal["left", "right", "secondary", "y2"] | None = None,
        smooth: bool | None = None,
        marker: str | None = None,
        format: str | None = None,
        show_values: bool | None = None,
        trendlines: Iterable[Trendline] = (),
        error_bars: ErrorBars | None = None,
    ) -> None:
        checked_name = printable_label(name)
        normalized = tuple(
            finite_number(value, f"Series {checked_name!r}, value {index}")
            for index, value in enumerate(bounded_items(values, MAX_ITEMS, "Series"))
        )
        if kind is not None and kind not in _SERIES_KINDS:
            raise ValueError(f"Invalid series kind: {kind!r}")
        if axis is not None and axis not in _SERIES_AXES:
            raise ValueError(f"Invalid series axis: {axis!r}")
        checked_trendlines = bounded_items(trendlines, MAX_ITEMS, "Trendlines")
        object.__setattr__(self, "name", checked_name)
        object.__setattr__(self, "values", normalized)
        object.__setattr__(self, "color", color)
        object.__setattr__(self, "kind", kind)
        object.__setattr__(self, "axis", axis)
        object.__setattr__(self, "smooth", smooth)
        object.__setattr__(self, "marker", marker)
        object.__setattr__(self, "format", format)
        object.__setattr__(self, "show_values", show_values)
        object.__setattr__(self, "trendlines", checked_trendlines)
        object.__setattr__(self, "error_bars", error_bars)

    def to_dict(self) -> dict[str, Any]:
        """Serialize series, omitting unset optional fields for lean v1 JSON."""
        out: dict[str, Any] = {"name": self.name, "values": list(self.values)}
        for key in ("color", "kind", "axis", "smooth", "marker", "format", "show_values"):
            if (val := getattr(self, key)) is not None:
                out[key] = val
        if self.trendlines:
            out["trendlines"] = [tl.to_dict() for tl in self.trendlines]
        if self.error_bars is not None:
            out["error_bars"] = self.error_bars.to_dict()
        return out


@dataclass(frozen=True)
class ChartData:
    """Ordered categories and one or more matching numeric series."""

    categories: tuple[str, ...]
    series: tuple[ChartSeries, ...]

    def __init__(
        self, categories: Iterable[str | date], series: Iterable[ChartSeries]
    ) -> None:
        labels = tuple(
            printable_label(item.isoformat() if isinstance(item, date) else item)
            for item in bounded_items(categories, MAX_ITEMS, "Categories")
        )
        ordered = bounded_items(series, MAX_COLUMNS, "Series")
        if not labels or not ordered:
            raise ValueError("Expected categories and at least one series")
        for item in ordered:
            if not isinstance(item, ChartSeries):
                raise TypeError("Expected ChartSeries objects")
            if len(item.values) != len(labels):
                raise ValueError(
                    f"Series {item.name!r}: expected {len(labels)} values"
                )
        object.__setattr__(self, "categories", labels)
        object.__setattr__(self, "series", ordered)

    def to_dict(self) -> dict[str, Any]:
        return {
            "categories": list(self.categories),
            "series": [s.to_dict() for s in self.series],
        }


@dataclass(frozen=True)
class TableData:
    """A nonempty rectangular table of stringified cell values."""

    rows: tuple[tuple[str, ...], ...]

    def __init__(self, rows: Iterable[Iterable[Cell]]) -> None:
        normalized = tuple(
            tuple(
                _table_cell(cell, f"Cell ({index}, {column})")
                for column, cell in enumerate(
                    bounded_items(row, MAX_COLUMNS, f"Row {index}")
                )
            )
            for index, row in enumerate(bounded_items(rows, MAX_ITEMS, "Rows"))
        )
        if not normalized:
            raise ValueError("Expected at least one row")
        for index, row in enumerate(normalized):
            if not row or len(row) != len(normalized[0]):
                raise ValueError(f"Row {index}: expected a nonempty rectangular table")
        object.__setattr__(self, "rows", normalized)
