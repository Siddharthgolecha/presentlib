"""Top-level DSL aliases and input-transforming factories."""

from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from datetime import date
from decimal import Decimal
from typing import Any, Literal, Protocol

from ._chart_spec import Axis, ChartItem, DataLabels, Legend, RefLine
from ._context import current_deck
from ._data_types import ChartData, ChartKind, TableData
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
    TableBody,
    TableCell,
    TableFoot,
    TableHead,
    TableRow,
    Underline,
)
from ._markdown import render_markdown
from ._node import Element
from ._style import Length, Spacing, Style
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
tr = TableRow
thead = TableHead
tbody = TableBody
tfoot = TableFoot

markdown = render_markdown
md = render_markdown


def th(
    *content: Element | str,
    colspan: int | None = None,
    rowspan: int | None = None,
    **kwargs: Any,
) -> TableCell:
    """Table header cell supporting rich inline content and spans."""
    return TableCell(*content, header=True, colspan=colspan, rowspan=rowspan, **kwargs)


def td(
    *content: Element | str,
    colspan: int | None = None,
    rowspan: int | None = None,
    **kwargs: Any,
) -> TableCell:
    """Table data cell supporting rich inline content and spans."""
    return TableCell(*content, header=False, colspan=colspan, rowspan=rowspan, **kwargs)


class _HeadingFactory(Protocol):
    def __call__(self, *content: Element | str, **kwargs: Any) -> Heading: ...


def _heading_factory(level: int) -> _HeadingFactory:
    def _heading(*content: Element | str, **kwargs: Any) -> Heading:
        return Heading(*content, level=level, **kwargs)

    _heading.__name__ = f"h{level}"
    _heading.__doc__ = f"Level-{level} heading."
    return _heading


h1 = _heading_factory(1)
h2 = _heading_factory(2)
h3 = _heading_factory(3)
h4 = _heading_factory(4)
h5 = _heading_factory(5)
h6 = _heading_factory(6)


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


def _chart_data(
    source: Any,
    *,
    x: str | None,
    y: str | Sequence[str] | None,
    categories: Iterable[str | date] | None,
    series: Sequence[str] | Mapping[str, Iterable[float | Decimal]] | None,
) -> ChartData | None:
    if source is None:
        return None
    return coerce_chart_data(source, x=x, y=y, categories=categories, series=series)


def _table_data(
    source: Any,
    *,
    columns: Sequence[str] | None,
    headers: Sequence[str] | None,
    header: bool,
) -> TableData | None:
    if source is None:
        return None
    return coerce_table_data(source, columns=columns, headers=headers, header=header)


def chart(
    source: Any = None,
    *,
    kind: ChartKind = "column",
    items: Sequence[ChartItem] | None = None,
    x: str | None = None,
    y: str | Sequence[str] | None = None,
    categories: Iterable[str | date] | None = None,
    series: Sequence[str] | Mapping[str, Iterable[float | Decimal]] | None = None,
    title: str | None = None,
    colors: Sequence[str] | None = None,
    legend: Legend | Literal["top", "bottom", "left", "right"] | bool | None = None,
    data_labels: DataLabels | bool | None = None,
    axes: Sequence[Axis] = (),
    ref_lines: Sequence[RefLine] = (),
    data_table: bool | None = None,
    hole: int | str | None = None,
    gap_width: int | None = None,
    first_angle: int | None = None,
    format: str | None = None,
    **kwargs: Any,
) -> Chart:
    """Create a native editable PowerPoint chart or ChartEx diagram."""
    return Chart(
        _chart_data(source, x=x, y=y, categories=categories, series=series),
        chart_type=kind,
        items=items,
        title=title,
        colors=colors,
        legend=legend,
        data_labels=data_labels,
        axes=axes,
        ref_lines=ref_lines,
        data_table=data_table,
        hole=hole,
        gap_width=gap_width,
        first_angle=first_angle,
        format=format,
        **kwargs,
    )


def table(
    source: Any = None,
    *,
    columns: Sequence[str] | None = None,
    headers: Sequence[str] | None = None,
    header: bool = True,
    header_rows: int = 1,
    footer_rows: int = 0,
    col_widths: Sequence[Length] | None = None,
    header_style: Style | None = None,
    stripe_fill: str | None = None,
    cell_padding: Spacing | None = None,
    caption: str | None = None,
    **kwargs: Any,
) -> Table:
    """Create a native editable PowerPoint table from DataFrames, records, or 2D sequences."""
    has_header_row = header or headers is not None
    return Table(
        _table_data(source, columns=columns, headers=headers, header=header),
        header_rows=header_rows if has_header_row else 0,
        footer_rows=footer_rows,
        col_widths=col_widths,
        header_style=header_style,
        stripe_fill=stripe_fill,
        cell_padding=cell_padding,
        caption=caption,
        **kwargs,
    )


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
