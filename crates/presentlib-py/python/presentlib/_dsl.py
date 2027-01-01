"""Top-level DSL aliases and input-transforming factories."""

from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from datetime import date
from decimal import Decimal
from typing import Any, Literal

from ._context import current_deck
from ._data_types import ChartKind
from ._elements import (
    Bold,
    Box,
    BulletList,
    Card,
    Chart,
    CodeBlock,
    Column,
    Connector,
    Diagram,
    Divider,
    Grid,
    Heading,
    Icon,
    Image,
    InlineCode,
    Italic,
    LineBreak,
    Link,
    ListItem,
    Mark,
    Math,
    NumberedList,
    Paragraph,
    Row,
    Shape,
    SmartArt,
    Spacer,
    Span,
    Stack,
    Strikethrough,
    Subscript,
    Superscript,
    Svg,
    Table,
    Underline,
)
from ._markdown import render_markdown
from ._node import Element
from ._style import Length
from .data import coerce_chart_data, coerce_image_source, coerce_table_data

# Direct class aliases preserve real constructor signatures, docstrings, and IDE completion.
row = Row
column = Column
col = Column
grid = Grid
stack = Stack
box = Box
card = Card

p = Paragraph
text = Paragraph
span = Span
b = Bold
i = Italic
u = Underline
s = Strikethrough
code = InlineCode
sup = Superscript
sub = Subscript
mark = Mark
link = Link
br = LineBreak
li = ListItem

divider = Divider
spacer = Spacer
codeblock = CodeBlock
math = Math
svg = Svg
icon = Icon
smartart = SmartArt
diagram = Diagram
connector = Connector

markdown = render_markdown
md = render_markdown


def h1(*content: Element | str, **kwargs: Any) -> Heading:
    """Level-1 heading."""
    return Heading(*content, level=1, **kwargs)


def h2(*content: Element | str, **kwargs: Any) -> Heading:
    """Level-2 heading."""
    return Heading(*content, level=2, **kwargs)


def h3(*content: Element | str, **kwargs: Any) -> Heading:
    """Level-3 heading."""
    return Heading(*content, level=3, **kwargs)


def h4(*content: Element | str, **kwargs: Any) -> Heading:
    """Level-4 heading."""
    return Heading(*content, level=4, **kwargs)


def h5(*content: Element | str, **kwargs: Any) -> Heading:
    """Level-5 heading."""
    return Heading(*content, level=5, **kwargs)


def h6(*content: Element | str, **kwargs: Any) -> Heading:
    """Level-6 heading."""
    return Heading(*content, level=6, **kwargs)


def placeholder(
    name: str, *content: Element | str, heading: bool = False, **kwargs: Any
) -> Heading | Paragraph:
    """Create a text element bound to a PowerPoint template placeholder."""
    if heading:
        return Heading(*content, level=1, placeholder=name, **kwargs)
    return Paragraph(*content, placeholder=name, **kwargs)


def _wrap_list_items(items: Iterable[Element | str]) -> list[Element]:
    return [
        ListItem(item, _attach=False) if isinstance(item, str) else item
        for item in items
    ]


def ul(*items: Element | str, **kwargs: Any) -> BulletList:
    """Unordered bullet list container."""
    return BulletList(*_wrap_list_items(items), **kwargs)


def ol(
    *items: Element | str, start: int | None = None, **kwargs: Any
) -> NumberedList:
    """Ordered numbered list container."""
    return NumberedList(*_wrap_list_items(items), start=start, **kwargs)


def bullets(items: Iterable[Element | str], **kwargs: Any) -> BulletList:
    """Create a bullet list from an iterable of strings or elements."""
    return ul(*items, **kwargs)


def chart(
    source: Any,
    *,
    kind: ChartKind = "column",
    x: str | None = None,
    y: str | Sequence[str] | None = None,
    categories: Iterable[str | date] | None = None,
    series: Sequence[str] | Mapping[str, Iterable[float | Decimal]] | None = None,
    title: str | None = None,
    legend: str | None = None,
    data_labels: bool | str | None = None,
    stacked: bool | None = None,
    horizontal: bool | None = None,
    y_min: float | None = None,
    y_max: float | None = None,
    **kwargs: Any,
) -> Chart:
    """Create a native editable PowerPoint chart from DataFrames, arrays, dicts, or records."""
    data = coerce_chart_data(source, x=x, y=y, categories=categories, series=series)
    return Chart(
        data,
        chart_type=kind,
        title=title,
        legend=legend,
        data_labels=data_labels,
        stacked=stacked,
        horizontal=horizontal,
        y_min=y_min,
        y_max=y_max,
        **kwargs,
    )


def table(
    source: Any = None,
    *,
    columns: Sequence[str] | None = None,
    headers: Sequence[str] | None = None,
    header: bool = True,
    header_rows: int = 1,
    col_widths: Sequence[Length] | None = None,
    **kwargs: Any,
) -> Table:
    """Create a native editable PowerPoint table from DataFrames, records, or 2D sequences."""
    data = (
        None
        if source is None
        else coerce_table_data(source, columns=columns, headers=headers, header=header)
    )
    eff_header_rows = header_rows if (header or headers is not None) else 0
    return Table(data, header_rows=eff_header_rows, col_widths=col_widths, **kwargs)


def image(
    source: Any,
    *,
    fit: Literal["contain", "cover", "stretch", "fill"] | None = None,
    crop: str | None = None,
    alt: str | None = None,
    format: str = "png",
    dpi: int = 200,
    ext: str | None = None,
    **kwargs: Any,
) -> Image:
    """Embed an image from a virtual key, ``Path``, ``bytes``, PIL Image, or matplotlib Figure.

    Plain ``str`` paths remain virtual asset keys and never read local disk.
    """
    src, raw_bytes = coerce_image_source(source, format=format, dpi=dpi, ext=ext)
    asset_pair: tuple[str, bytes] | None = None
    if raw_bytes is not None:
        asset_pair = (src, raw_bytes)
        if (deck := current_deck()) is not None:
            deck.add_asset(src, raw_bytes)
    return Image(src, fit=fit, crop=crop, alt=alt, _asset_bytes=asset_pair, **kwargs)


def shape(*content: Element | str, kind: str | None = None, **kwargs: Any) -> Shape:
    """Create a native PowerPoint vector shape."""
    return Shape(*content, shape=kind, **kwargs)
