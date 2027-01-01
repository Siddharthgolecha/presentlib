"""Immutable authoring values."""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass, field
from datetime import date
from decimal import Decimal
from itertools import islice
from math import isfinite
from typing import ClassVar, Literal, TypeVar

Item = TypeVar("Item")
ChartKind = Literal["column", "bar", "line", "area", "pie", "doughnut", "radar"]
Cell = str | int | float | Decimal | date | None


def bounded(values: Iterable[Item], count: int, label: str) -> tuple[Item, ...]:
    if isinstance(values, (str, bytes, bytearray)):
        raise TypeError(f"{label} must be an iterable of items, not text or bytes")
    items = tuple(islice(values, count + 1))
    if len(items) > count:
        raise ValueError(f"{label} exceeds {count} items")
    return items


@dataclass(frozen=True)
class ChartSeries:
    name: str
    values: tuple[float, ...]

    def __init__(self, name: str, values: Iterable[float | Decimal]) -> None:
        normalized = []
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


def _label(value: str) -> str:
    if not isinstance(value, str) or not value.strip() or not value.isprintable():
        raise ValueError("Expected a nonempty printable label")
    return value


@dataclass(frozen=True)
class ChartData:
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


@dataclass(frozen=True)
class TableData:
    rows: tuple[tuple[str, ...], ...]

    def __init__(self, rows: Iterable[Iterable[Cell]]) -> None:
        normalized: list[tuple[str, ...]] = []
        for index, row in enumerate(bounded(rows, 10_000, "Rows")):
            cells = bounded(row, 256, f"Row {index}")
            if not cells or (normalized and len(cells) != len(normalized[0])):
                raise ValueError(f"Row {index}: expected a nonempty rectangular table")
            converted = []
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


@dataclass(frozen=True, kw_only=True)
class TextStyle:
    font_size: float | None = None
    font_family: str | None = None
    color: str | None = None
    bold: bool = False
    align: Literal["left", "center", "right", "justify"] | None = None


@dataclass(frozen=True, kw_only=True)
class Frame:
    width: float | None = None
    height: float | None = None
    left: float | None = None
    top: float | None = None


@dataclass(frozen=True, kw_only=True)
class Element:
    id: str | None = None
    frame: Frame | None = None
    animate: Literal["fade", "appear", "fly-in", "wipe"] | None = None
    kind: ClassVar[str]


@dataclass(frozen=True)
class Text(Element):
    text: str
    style: TextStyle = field(default_factory=TextStyle, kw_only=True)
    heading: bool = field(default=False, kw_only=True)
    placeholder: str | None = field(default=None, kw_only=True)
    kind: ClassVar[str] = "p"


@dataclass(frozen=True, init=False)
class Group(Element):
    children: tuple[Element, ...]
    gap: float | None
    fill: str | None

    def __init__(
        self,
        *children: Element,
        id: str | None = None,
        gap: float | None = None,
        fill: str | None = None,
        frame: Frame | None = None,
    ) -> None:
        super().__init__(id=id, frame=frame)
        object.__setattr__(self, "children", children)
        object.__setattr__(self, "gap", gap)
        object.__setattr__(self, "fill", fill)


@dataclass(frozen=True, init=False)
class Row(Group):
    kind: ClassVar[str] = "row"


@dataclass(frozen=True, init=False)
class Column(Group):
    kind: ClassVar[str] = "column"


@dataclass(frozen=True, init=False)
class Box(Group):
    kind: ClassVar[str] = "box"


@dataclass(frozen=True, init=False)
class Grid(Group):
    kind: ClassVar[str] = "grid"
    columns: int

    def __init__(
        self,
        *children: Element,
        columns: int,
        id: str | None = None,
        gap: float | None = None,
        fill: str | None = None,
        frame: Frame | None = None,
    ) -> None:
        super().__init__(*children, id=id, gap=gap, fill=fill, frame=frame)
        object.__setattr__(self, "columns", columns)


@dataclass(frozen=True)
class Shape(Element):
    fill: str | None = field(default=None, kw_only=True)
    radius: float | None = field(default=None, kw_only=True)
    kind: ClassVar[str] = "shape"


@dataclass(frozen=True)
class Image(Element):
    src: str
    fit: Literal["contain", "cover", "fill"] | None = field(default=None, kw_only=True)
    kind: ClassVar[str] = "img"


@dataclass(frozen=True)
class Table(Element):
    data: TableData
    kind: ClassVar[str] = "table"


@dataclass(frozen=True)
class Chart(Element):
    data: ChartData
    chart_type: ChartKind = field(default="column", kw_only=True)
    kind: ClassVar[str] = "chart"


@dataclass(frozen=True, init=False)
class Slide:
    children: tuple[Element, ...]
    id: str | None
    notes: str
    layout: str | None
    fade: bool

    def __init__(
        self,
        *children: Element,
        id: str | None = None,
        notes: str = "",
        layout: str | None = None,
        fade: bool = False,
    ) -> None:
        object.__setattr__(self, "children", children)
        object.__setattr__(self, "id", id)
        object.__setattr__(self, "notes", notes)
        object.__setattr__(self, "layout", layout)
        object.__setattr__(self, "fade", fade)
