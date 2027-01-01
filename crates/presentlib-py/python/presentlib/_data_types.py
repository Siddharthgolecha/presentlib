"""Immutable authoring values for charts and tables."""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass
from datetime import date
from decimal import Decimal
from itertools import islice
from math import isfinite
from typing import Any, Literal, TypeVar

from ._chart_spec import ErrorBars, Trendline

Item = TypeVar("Item")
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


def bounded(values: Iterable[Item], count: int, label: str) -> tuple[Item, ...]:
    """Collect up to ``count`` items from ``values``, rejecting text/bytes."""
    if isinstance(values, (str, bytes, bytearray)):
        raise TypeError(f"{label} must be an iterable of items, not text or bytes")
    items = tuple(islice(values, count + 1))
    if len(items) > count:
        raise ValueError(f"{label} exceeds {count} items")
    return items


def _label(value: str) -> str:
    if not isinstance(value, str) or not value.strip() or not value.isprintable():
        raise ValueError("Expected a nonempty printable label")
    return value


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
        normalized: list[float] = []
        for index, value in enumerate(bounded(values, 10_000, "Series")):
            if isinstance(value, bool) or not isinstance(value, (int, float, Decimal)):
                raise TypeError(f"Series {name!r}, value {index}: expected a number")
            try:
                number = float(value)
            except OverflowError as error:
                raise ValueError(
                    f"Series {name!r}, value {index}: out of range"
                ) from error
            if not isfinite(number):
                raise ValueError(
                    f"Series {name!r}, value {index}: expected a finite number"
                )
            normalized.append(number)
        object.__setattr__(self, "name", _label(name))
        object.__setattr__(self, "values", tuple(normalized))
        object.__setattr__(self, "color", color)
        object.__setattr__(self, "kind", kind)
        object.__setattr__(self, "axis", axis)
        object.__setattr__(self, "smooth", smooth)
        object.__setattr__(self, "marker", marker)
        object.__setattr__(self, "format", format)
        object.__setattr__(self, "show_values", show_values)
        object.__setattr__(self, "trendlines", tuple(trendlines))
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
            _label(item.isoformat() if isinstance(item, date) else item)
            for item in bounded(categories, 10_000, "Categories")
        )
        ordered = bounded(series, 256, "Series")
        if not labels or not ordered:
            raise ValueError("Expected categories and at least one series")
        for item in ordered:
            if not isinstance(item, ChartSeries):
                raise TypeError("Expected ChartSeries objects")
            if len(item.values) != len(labels):
                raise ValueError(f"Series {item.name!r}: expected {len(labels)} values")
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
        normalized: list[tuple[str, ...]] = []
        for index, row in enumerate(bounded(rows, 10_000, "Rows")):
            cells = bounded(row, 256, f"Row {index}")
            if not cells or (normalized and len(cells) != len(normalized[0])):
                raise ValueError(f"Row {index}: expected a nonempty rectangular table")
            converted: list[str] = []
            for column, cell in enumerate(cells):
                if isinstance(cell, (float, Decimal)) and not isfinite(cell):
                    raise ValueError(
                        f"Cell ({index}, {column}): expected a finite value"
                    )
                if cell is not None and not isinstance(
                    cell, (str, int, float, Decimal, date)
                ):
                    raise TypeError(f"Cell ({index}, {column}): unsupported value")
                converted.append("" if cell is None else str(cell))
            normalized.append(tuple(converted))
        if not normalized:
            raise ValueError("Expected at least one row")
        object.__setattr__(self, "rows", tuple(normalized))
