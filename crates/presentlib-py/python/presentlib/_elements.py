"""Concrete mutable presentation elements backed by declarative attr specs."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any, ClassVar, Literal, cast

from ._chart_spec import (
    Axis,
    ChartItem,
    DataLabels,
    ErrorBars,
    Legend,
    RefLine,
    Trendline,
)
from ._data_types import ChartData, ChartKind, ChartSeries, TableData
from ._node import MAX_DEPTH, AttrSpec, Container, Element, RichText
from ._style import (
    Length,
    Spacing,
    Style,
    format_length,
    format_spacing,
    merge_raw_styles,
)

if TYPE_CHECKING:
    from ._codec import SerializeContext


def _bool_attr(value: bool) -> str:
    return "true" if value else "false"


# ---------------------------------------------------------------------------
# Layout containers
# ---------------------------------------------------------------------------


class Row(Container):
    """Horizontal flex container usable with ``with`` or positional children."""

    _kind = "row"


class Column(Container):
    """Vertical flex container usable with ``with`` or positional children."""

    _kind = "column"


class Stack(Container):
    """Layered stack container for overlapping elements."""

    _kind = "stack"


class Box(Container):
    """Generic styled layout box."""

    _kind = "box"


class Card(Container):
    """Card container element."""

    _kind = "card"


class Grid(Container):
    """Grid layout container with ``columns`` tracks."""

    _kind = "grid"
    _attr_specs = (AttrSpec("columns", "columns", "int_or_str"),)

    def __init__(
        self,
        *children: Element | str,
        columns: int | str = 2,
        **kwargs: Any,
    ) -> None:
        self.columns: int | str = columns
        super().__init__(*children, **kwargs)


# ---------------------------------------------------------------------------
# Text & inline rich-text elements
# ---------------------------------------------------------------------------


class TextRun(Element):
    """Bare literal text run (emits ``ExpandedNode::Text`` with no wrapper tag)."""

    _kind = "text"

    def __init__(self, text: str, *, id: str | None = None, _attach: bool = False) -> None:
        self.text = text
        super().__init__(id=id, _attach=_attach)

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        if depth > MAX_DEPTH:
            raise ValueError(f"Authored subtree exceeds maximum nesting depth ({MAX_DEPTH})")
        ctx.node_count += 1
        return {
            "kind": "text",
            "id": ctx.allocate("text", self.id, self),
            "text": self.text,
        }

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        return cls(node.get("text", ""), id=common["id"], _attach=False)


class Heading(RichText):
    """Heading element ``h1``–``h6``."""

    _register = False

    def __init__(
        self,
        *content: Element | str,
        level: int = 1,
        **kwargs: Any,
    ) -> None:
        if not 1 <= level <= 6:
            raise ValueError("Heading level must be between 1 and 6")
        self.level = level
        super().__init__(*content, **kwargs)

    @property
    def _kind(self) -> str:  # type: ignore[override]
        return f"h{self.level}"


class Paragraph(RichText):
    """Paragraph supporting plain strings and interleaved inline elements."""

    _kind = "p"


Text = Paragraph


class Span(RichText):
    """Inline styled text span."""

    _kind = "span"


class Bold(RichText):
    """Bold inline text run."""

    _kind = "b"


class Italic(RichText):
    """Italic inline text run."""

    _kind = "i"


class Underline(RichText):
    """Underlined inline text run."""

    _kind = "u"


class Strikethrough(RichText):
    """Strikethrough inline text run."""

    _kind = "s"


class InlineCode(RichText):
    """Inline monospace code span."""

    _kind = "code"


class Superscript(RichText):
    """Superscript inline text run."""

    _kind = "sup"


class Subscript(RichText):
    """Subscript inline text run."""

    _kind = "sub"


class Mark(RichText):
    """Highlighted inline text run."""

    _kind = "mark"


class Link(RichText):
    """Hyperlink inline text run."""

    _kind = "a"
    _attr_specs = (AttrSpec("href", "href"), AttrSpec("target", "target"))

    def __init__(
        self,
        *content: Element | str,
        href: str,
        target: str | None = None,
        **kwargs: Any,
    ) -> None:
        self.href = href
        self.target = target
        super().__init__(*content, **kwargs)


class LineBreak(Element):
    """Explicit line break."""

    _kind = "br"


# ---------------------------------------------------------------------------
# Lists
# ---------------------------------------------------------------------------


class BulletList(Container):
    """Unordered bullet list container."""

    _kind = "ul"


class NumberedList(Container):
    """Ordered numbered list container."""

    _kind = "ol"
    _attr_specs = (AttrSpec("start", "start", "int"),)

    def __init__(
        self,
        *children: Element | str,
        start: int | None = None,
        **kwargs: Any,
    ) -> None:
        self.start = start
        super().__init__(*children, **kwargs)


class ListItem(RichText):
    """List item element."""

    _kind = "li"


# ---------------------------------------------------------------------------
# Tables & Charts
# ---------------------------------------------------------------------------


class TableCell(RichText):
    """Table data (``td``) or header (``th``) cell."""

    _register = False
    _attr_specs = (
        AttrSpec("colspan", "colspan", "int"),
        AttrSpec("rowspan", "rowspan", "int"),
    )

    def __init__(
        self,
        *content: Element | str,
        header: bool = False,
        colspan: int | None = None,
        rowspan: int | None = None,
        **kwargs: Any,
    ) -> None:
        self.header = header
        self.colspan = colspan
        self.rowspan = rowspan
        super().__init__(*content, **kwargs)

    @property
    def _kind(self) -> str:  # type: ignore[override]
        return "th" if self.header else "td"


class TableRow(Container):
    _kind = "tr"


class TableHead(Container):
    _kind = "thead"


class TableBody(Container):
    _kind = "tbody"


class TableFoot(Container):
    _kind = "tfoot"


class TableCaption(RichText):
    _kind = "caption"


class ColGroup(Container):
    _kind = "colgroup"


class TableCol(Element):
    _kind = "col"
    _attr_specs = (AttrSpec("span", "span", "int"),)

    def __init__(self, *, span: int | None = None, **kwargs: Any) -> None:
        self.span = span
        super().__init__(**kwargs)


@dataclass(frozen=True)
class _CellStyle:
    """How the cells of one table section are tagged and styled."""

    tag: str
    css: str | None
    stripe_fill: str | None = None

    def row_css(self, row_index: int) -> str | None:
        is_odd_row = row_index % 2 == 1
        if self.stripe_fill is not None and is_odd_row:
            return merge_raw_styles(self.css, f"background: {self.stripe_fill}")
        return self.css


def _row_node(
    ctx: SerializeContext, cells: Sequence[str], cell_tag: str, css: str | None
) -> dict[str, Any]:
    row_cells: list[dict[str, Any]] = []
    for cell in cells:
        cell_node: dict[str, Any] = {
            "kind": cell_tag,
            "id": ctx.allocate(cell_tag, None),
            "text": cell,
        }
        if css:
            cell_node["attrs"] = {"style": css}
        row_cells.append(cell_node)
    # The row id is allocated after its cells (existing wire id order).
    return {"kind": "tr", "id": ctx.allocate("tr", None), "children": row_cells}


def _row_nodes(
    ctx: SerializeContext, rows: Sequence[Sequence[str]], style: _CellStyle
) -> list[dict[str, Any]]:
    return [
        _row_node(ctx, cells, style.tag, style.row_css(index))
        for index, cells in enumerate(rows)
    ]


def _section_node(
    ctx: SerializeContext,
    kind: str,
    rows: Sequence[Sequence[str]],
    style: _CellStyle,
) -> dict[str, Any]:
    node: dict[str, Any] = {"kind": kind, "id": ctx.allocate(kind, None)}
    node["children"] = _row_nodes(ctx, rows, style)
    return node


class Table(Container):
    """Native editable PowerPoint table with styling, colgroups, headers, and footers."""

    _kind = "table"

    def __init__(
        self,
        data: TableData | None = None,
        *,
        header_rows: int = 1,
        footer_rows: int = 0,
        col_widths: Sequence[Length] | None = None,
        header_style: Style | None = None,
        stripe_fill: str | None = None,
        cell_padding: Spacing | None = None,
        caption: str | None = None,
        **kwargs: Any,
    ) -> None:
        self.data = data
        self.header_rows = header_rows
        self.footer_rows = footer_rows
        self.col_widths: tuple[Length, ...] | None = (
            tuple(col_widths) if col_widths is not None else None
        )
        self.header_style = header_style
        self.stripe_fill = stripe_fill
        self.cell_padding = cell_padding
        self.caption = caption
        super().__init__(**kwargs)

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        if self.children:
            return super()._encode(ctx, depth)
        if self.data is None:
            raise ValueError("Table requires data or child rows")
        node: dict[str, Any] = {
            "kind": "table",
            "id": ctx.allocate("table", self.id, self),
        }
        if attrs := self._effective_attrs():
            node["attrs"] = attrs
        node["children"] = self._data_children(ctx, self.data.rows)
        return node

    def _data_children(
        self, ctx: SerializeContext, rows: tuple[tuple[str, ...], ...]
    ) -> list[dict[str, Any]]:
        padding_css = self._padding_css()
        header_style = _CellStyle("th", self._header_css(padding_css))
        body_style = _CellStyle("td", padding_css, self.stripe_fill)
        footer_style = _CellStyle("td", padding_css)

        children = self._caption_and_colgroup_nodes(ctx)
        header, body, footer = self._split_rows(rows)
        if not (header and (body or footer)):
            children.extend(_row_nodes(ctx, rows, body_style))
            return children

        children.append(_section_node(ctx, "thead", header, header_style))
        if body:
            children.append(_section_node(ctx, "tbody", body, body_style))
        if footer:
            children.append(_section_node(ctx, "tfoot", footer, footer_style))
        return children

    def _padding_css(self) -> str | None:
        if self.cell_padding is None:
            return None
        return f"padding: {format_spacing(self.cell_padding, 'cell_padding')}"

    def _header_css(self, padding_css: str | None) -> str | None:
        header_declarations = (
            self.header_style.to_css_declarations()
            if self.header_style is not None
            else None
        )
        return merge_raw_styles(padding_css, header_declarations)

    def _caption_and_colgroup_nodes(self, ctx: SerializeContext) -> list[dict[str, Any]]:
        nodes: list[dict[str, Any]] = []
        if self.caption:
            nodes.append(
                {
                    "kind": "caption",
                    "id": ctx.allocate("caption", None),
                    "text": self.caption,
                }
            )
        if self.col_widths:
            nodes.append(self._colgroup_node(ctx))
        return nodes

    def _colgroup_node(self, ctx: SerializeContext) -> dict[str, Any]:
        node: dict[str, Any] = {"kind": "colgroup", "id": ctx.allocate("colgroup", None)}
        node["children"] = [
            {
                "kind": "col",
                "id": ctx.allocate("col", None),
                "attrs": {"width": format_length(w, "col_width")},
            }
            for w in self.col_widths or ()
        ]
        return node

    def _split_rows(
        self, rows: tuple[tuple[str, ...], ...]
    ) -> tuple[
        tuple[tuple[str, ...], ...],
        tuple[tuple[str, ...], ...],
        tuple[tuple[str, ...], ...],
    ]:
        header_end = max(0, min(self.header_rows, len(rows)))
        footer_count = max(0, min(self.footer_rows, len(rows) - header_end))
        body_end = len(rows) - footer_count
        return rows[:header_end], rows[header_end:body_end], rows[body_end:]

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        tbl = cls(attrs=raw_attrs, **common)
        tbl.extend(children)
        return tbl


def _decode_trendline(raw: Mapping[str, Any]) -> Trendline:
    return Trendline(
        kind=raw["kind"],
        color=raw.get("color"),
        dashed=raw.get("dashed", True),
        label=raw.get("label"),
        order=raw.get("order"),
        period=raw.get("period"),
        display_eq=raw.get("display_eq", False),
        display_r2=raw.get("display_r2", False),
    )


def _decode_error_bars(raw: Mapping[str, Any]) -> ErrorBars:
    return ErrorBars(
        kind=raw["kind"],
        value=raw.get("value"),
        plus=tuple(raw.get("plus", ())),
        minus=tuple(raw.get("minus", ())),
        direction=raw.get("direction", "both"),
        color=raw.get("color"),
        axis=raw.get("axis"),
    )


def _decode_series(raw: Mapping[str, Any]) -> ChartSeries:
    raw_error_bars = raw.get("error_bars")
    return ChartSeries(
        raw["name"],
        raw["values"],
        color=raw.get("color"),
        kind=raw.get("kind"),
        axis=raw.get("axis"),
        smooth=raw.get("smooth"),
        marker=raw.get("marker"),
        format=raw.get("format"),
        show_values=raw.get("show_values"),
        trendlines=[_decode_trendline(t) for t in raw.get("trendlines", ())],
        error_bars=(
            _decode_error_bars(raw_error_bars) if raw_error_bars is not None else None
        ),
    )


def _split_csv(text: str) -> list[str]:
    return [part.strip() for part in text.split(",") if part.strip()]


def _is_not_false(attrs: Mapping[str, str], key: str) -> bool:
    """Wire booleans that default to true and are only false when explicit."""
    return attrs.get(key, "true").lower() != "false"


def _is_true(attrs: Mapping[str, str], key: str) -> bool:
    """Wire booleans that default to false and are only true when explicit."""
    return attrs.get(key, "false").lower() == "true"


def _optional_float(
    attrs: Mapping[str, str], key: str, *, unit_suffix: str = ""
) -> float | None:
    return float(attrs[key].removesuffix(unit_suffix)) if key in attrs else None


def _decode_flag(value: str | None) -> bool | None:
    return value.lower() == "true" if value is not None else None


def _decode_legend(attrs: Mapping[str, str]) -> Legend:
    return Legend(
        pos=cast(Literal["bottom", "top", "left", "right"], attrs.get("pos", "bottom")),
        visible=_is_not_false(attrs, "visible"),
    )


def _decode_data_labels(attrs: Mapping[str, str]) -> DataLabels:
    return DataLabels(
        visible=_is_not_false(attrs, "visible"),
        color=attrs.get("color"),
        show_percent=_is_true(attrs, "show-percent"),
        format=attrs.get("format"),
        position=attrs.get("position"),
    )


def _decode_axis(attrs: Mapping[str, str]) -> Axis:
    return Axis(
        pos=cast(Literal["left", "right", "bottom", "top"], attrs.get("pos", "left")),
        title=attrs.get("title"),
        visible=_is_not_false(attrs, "visible"),
        gridlines=_decode_flag(attrs.get("gridlines")),
        min=_optional_float(attrs, "min"),
        max=_optional_float(attrs, "max"),
        scale=cast(Literal["linear", "log"] | None, attrs.get("scale")),
        log_base=_optional_float(attrs, "log-base"),
        format=attrs.get("format"),
        major_unit=_optional_float(attrs, "major-unit"),
        minor_unit=_optional_float(attrs, "minor-unit"),
        gridline_color=attrs.get("gridline-color"),
        gridline_width=attrs.get("gridline-width"),
        gridline_dash=attrs.get("gridline-dash"),
    )


def _decode_ref_line(attrs: Mapping[str, str]) -> RefLine:
    return RefLine(
        value=float(attrs["value"]),
        axis=cast(Literal["left", "bottom", "x", "y"] | None, attrs.get("axis")),
        label=attrs.get("label"),
        label_size=_optional_float(attrs, "label-size", unit_suffix="pt"),
        color=attrs.get("color"),
        dashed=_is_not_false(attrs, "dashed"),
    )


def _decode_item(attrs: Mapping[str, str]) -> ChartItem:
    path_raw = attrs.get("path")
    return ChartItem(
        label=attrs.get("label", ""),
        value=float(attrs.get("value", "0")),
        total=_is_true(attrs, "total"),
        path=path_raw.split("/") if path_raw else None,
    )


def _decode_data_table(attrs: Mapping[str, str]) -> bool:
    return _is_not_false(attrs, "visible")


# Chart child kind -> (Chart keyword it sets, decoder). Single children replace the
# keyword's value; repeated children are appended to its list.
_SINGLE_CHILD_DECODERS = {
    "legend": ("legend", _decode_legend),
    "datalabels": ("data_labels", _decode_data_labels),
    "data-table": ("data_table", _decode_data_table),
}
_REPEATED_CHILD_DECODERS = {
    "axis": ("axes", _decode_axis),
    "ref-line": ("ref_lines", _decode_ref_line),
    "item": ("items", _decode_item),
}


def _decode_chart_children(node: Mapping[str, Any], parts: dict[str, Any]) -> None:
    for child in node.get("children", ()):
        child_kind = child.get("kind")
        child_attrs = child.get("attrs", {})
        if child_kind in _SINGLE_CHILD_DECODERS:
            keyword, decode = _SINGLE_CHILD_DECODERS[child_kind]
            parts[keyword] = decode(child_attrs)
        elif child_kind in _REPEATED_CHILD_DECODERS:
            keyword, decode = _REPEATED_CHILD_DECODERS[child_kind]
            parts[keyword].append(decode(child_attrs))


def _decode_chart_data(
    node: Mapping[str, Any],
    raw_attrs: dict[str, str],
    children: list[Element],
    *,
    has_items: bool,
) -> ChartData | None:
    raw_chart = node.get("chart_data")
    if raw_chart is not None:
        return ChartData(
            raw_chart["categories"],
            [_decode_series(s) for s in raw_chart["series"]],
        )
    if has_items:
        return None
    categories = _split_csv(raw_attrs.pop("categories", ""))
    series_list = [
        ChartSeries(
            ch.attrs.get("name", f"Series {idx + 1}"),
            [float(v) for v in _split_csv(ch.attrs.get("values", ""))],
        )
        for idx, ch in enumerate(children)
        if ch._kind == "series"
    ]
    return ChartData(categories, series_list)


class Chart(Element):
    """Native editable PowerPoint chart or ChartEx diagram."""

    _kind = "chart"
    _attr_specs = (
        AttrSpec("chart_type", "kind"),
        AttrSpec("title", "title"),
        AttrSpec("hole", "hole"),
        AttrSpec("gap_width", "gap-width"),
        AttrSpec("first_angle", "first-angle"),
        AttrSpec("format", "format"),
    )

    def __init__(
        self,
        data: ChartData | None = None,
        *,
        chart_type: ChartKind = "column",
        items: Sequence[ChartItem] | None = None,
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
    ) -> None:
        if data is None and not items:
            raise ValueError("Chart requires either data= or items=")
        self.data = data
        self.items: tuple[ChartItem, ...] = tuple(items) if items else ()
        self.chart_type = chart_type
        self.title = title
        self.colors: tuple[str, ...] | None = tuple(colors) if colors else None
        self.legend = legend
        self.data_labels = data_labels
        self.axes: tuple[Axis, ...] = tuple(axes)
        self.ref_lines: tuple[RefLine, ...] = tuple(ref_lines)
        self.data_table = data_table
        self.hole = hole
        self.gap_width = gap_width
        self.first_angle = first_angle
        self.format = format
        super().__init__(**kwargs)

    def _effective_attrs(self) -> dict[str, str]:
        attrs = super()._effective_attrs()
        if self.colors:
            attrs["colors"] = ", ".join(self.colors)
        if isinstance(self.legend, bool):
            attrs["show-legend"] = _bool_attr(self.legend)
        if isinstance(self.data_labels, bool):
            attrs["show-values"] = _bool_attr(self.data_labels)
        return attrs

    def _legend_node(self, ctx: SerializeContext) -> dict[str, Any] | None:
        if isinstance(self.legend, Legend):
            return self.legend.to_node(ctx)
        if isinstance(self.legend, str):
            return Legend(pos=self.legend).to_node(ctx)
        return None

    def _data_table_node(self, ctx: SerializeContext) -> dict[str, Any]:
        return {
            "kind": "data-table",
            "id": ctx.allocate("data-table", None),
            "attrs": {"visible": _bool_attr(bool(self.data_table))},
        }

    def _decoration_nodes(self, ctx: SerializeContext) -> list[dict[str, Any]]:
        nodes: list[dict[str, Any]] = [item.to_node(ctx) for item in self.items]
        nodes.extend(axis.to_node(ctx) for axis in self.axes)
        nodes.extend(ref_line.to_node(ctx) for ref_line in self.ref_lines)
        if (legend_node := self._legend_node(ctx)) is not None:
            nodes.append(legend_node)
        if isinstance(self.data_labels, DataLabels):
            nodes.append(self.data_labels.to_node(ctx))
        if self.data_table is not None:
            nodes.append(self._data_table_node(ctx))
        return nodes

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        node = super()._encode(ctx, depth)
        if self.data is not None:
            node["chart_data"] = self.data.to_dict()
        if children := self._decoration_nodes(ctx):
            node["children"] = children
        return node

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        spec_kwargs = cls._extract_spec_kwargs(raw_attrs)
        colors_raw = raw_attrs.pop("colors", None)
        colors = _split_csv(colors_raw) if colors_raw else None
        parts: dict[str, Any] = {
            "legend": _decode_flag(raw_attrs.pop("show-legend", None)),
            "data_labels": _decode_flag(raw_attrs.pop("show-values", None)),
            "data_table": None,
            "axes": [],
            "ref_lines": [],
            "items": [],
        }
        _decode_chart_children(node, parts)

        items = parts.pop("items")
        data = _decode_chart_data(node, raw_attrs, children, has_items=bool(items))
        return cls(
            data,
            items=items or None,
            colors=colors,
            attrs=raw_attrs,
            **parts,
            **spec_kwargs,
            **common,
        )


# ---------------------------------------------------------------------------
# Media, shapes & technical elements
# ---------------------------------------------------------------------------


class Image(Element):
    """Embedded image referencing a virtual asset key."""

    _kind = "img"
    _attr_specs = (
        AttrSpec("src", "src"),
        AttrSpec("fit", "fit"),
        AttrSpec("crop", "crop"),
        AttrSpec("alt", "alt"),
    )

    def __init__(
        self,
        src: str,
        *,
        fit: Literal["contain", "cover", "stretch", "fill"] | None = None,
        crop: str | None = None,
        alt: str | None = None,
        _asset_bytes: tuple[str, bytes] | None = None,
        **kwargs: Any,
    ) -> None:
        self.src = src
        self.fit = fit
        self.crop = crop
        self.alt = alt
        self.embedded_asset = _asset_bytes
        super().__init__(**kwargs)

    def _effective_attrs(self) -> dict[str, str]:
        attrs = super()._effective_attrs()
        if attrs.get("fit") == "fill":
            attrs["fit"] = "stretch"
        return attrs


class Shape(RichText):
    """Native PowerPoint vector shape."""

    _kind = "shape"
    _attr_specs = (AttrSpec("shape", "shape"),)

    def __init__(
        self,
        *content: Element | str,
        shape: str | None = None,
        **kwargs: Any,
    ) -> None:
        self.shape = shape
        super().__init__(*content, **kwargs)


class Divider(Element):
    """Horizontal or vertical divider rule."""

    _kind = "divider"
    _attr_specs = (
        AttrSpec("orientation", "orientation"),
        AttrSpec("thickness", "thickness", "length"),
    )

    def __init__(
        self,
        *,
        orientation: Literal["horizontal", "vertical"] | None = None,
        thickness: Length | None = None,
        **kwargs: Any,
    ) -> None:
        self.orientation = orientation
        self.thickness = thickness
        super().__init__(**kwargs)


class Spacer(Element):
    """Flexible empty spacer."""

    _kind = "spacer"


class _TextBodyElement(Element):
    """Element carrying a single raw text payload in ``node['text']``."""

    _register = False
    _text_field: ClassVar[str]
    _omit_empty_text: ClassVar[bool] = False

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        node = super()._encode(ctx, depth)
        text: str = getattr(self, self._text_field)
        if text or not self._omit_empty_text:
            node["text"] = text
        return node

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        cls_any: Any = cls
        return cast(
            Element,
            cls_any(
                node.get("text", ""),
                attrs=raw_attrs,
                **cls._extract_spec_kwargs(raw_attrs),
                **common,
            ),
        )


class CodeBlock(_TextBodyElement):
    """Syntax-highlighted code block."""

    _kind = "codeblock"
    _text_field = "code"
    _attr_specs = (
        AttrSpec("lang", "lang"),
        AttrSpec("line_numbers", "line-numbers", "bool"),
        AttrSpec("highlight", "highlight"),
        AttrSpec("title", "title"),
        AttrSpec("code_theme", "code-theme"),
    )

    def __init__(
        self,
        code: str,
        *,
        lang: str | None = None,
        line_numbers: bool = False,
        highlight: str | None = None,
        title: str | None = None,
        code_theme: str | None = None,
        **kwargs: Any,
    ) -> None:
        self.code = code
        self.lang = lang
        self.line_numbers = line_numbers
        self.highlight = highlight
        self.title = title
        self.code_theme = code_theme
        super().__init__(**kwargs)


class Math(_TextBodyElement):
    """Native editable PowerPoint math equation from LaTeX."""

    _kind = "math"
    _text_field = "latex"
    _attr_specs = (AttrSpec("math_size", "size", "length", param="size"),)

    def __init__(self, latex: str, *, size: Length | None = None, **kwargs: Any) -> None:
        self.latex = latex
        self.math_size = size
        super().__init__(**kwargs)


class Svg(_TextBodyElement):
    """Inline or virtual-asset SVG graphic."""

    _kind = "svg"
    _text_field = "content"
    _omit_empty_text = True
    _attr_specs = (AttrSpec("src", "src"), AttrSpec("viewbox", "viewbox"))

    def __init__(
        self,
        content: str = "",
        *,
        src: str | None = None,
        viewbox: str | None = None,
        **kwargs: Any,
    ) -> None:
        self.content = content
        self.src = src
        self.viewbox = viewbox
        super().__init__(**kwargs)


class Icon(Element):
    """Built-in vector icon."""

    _kind = "icon"
    _attr_specs = (
        AttrSpec("name", "name"),
        AttrSpec("icon_size", "size", "length", param="size"),
    )

    def __init__(self, name: str, *, size: Length | None = None, **kwargs: Any) -> None:
        self.name = name
        self.icon_size = size
        super().__init__(**kwargs)

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        spec_kwargs = cls._extract_spec_kwargs(raw_attrs)
        name = spec_kwargs.pop("name", "")
        return cls(name, attrs=raw_attrs, **spec_kwargs, **common)


class SmartArt(Container):
    """Native PowerPoint SmartArt diagram."""

    _kind = "smartart"
    _attr_specs = (
        AttrSpec("layout", "layout"),
        AttrSpec("color_scheme", "color-scheme"),
    )

    def __init__(
        self,
        *items: Element | str,
        layout: str,
        color_scheme: str | None = None,
        **kwargs: Any,
    ) -> None:
        self.layout = layout
        self.color_scheme = color_scheme
        wrapped = [
            ListItem(item, _attach=False) if isinstance(item, str) else item
            for item in items
        ]
        super().__init__(*wrapped, **kwargs)

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        spec_kwargs = cls._extract_spec_kwargs(raw_attrs)
        layout = spec_kwargs.pop("layout", "process")
        return cls(*children, layout=layout, attrs=raw_attrs, **spec_kwargs, **common)


class Diagram(_TextBodyElement):
    """Embedded diagram source block (Mermaid, Draw.io, etc.)."""

    _kind = "diagram"
    _text_field = "source"
    _attr_specs = (AttrSpec("provider", "provider"),)

    def __init__(
        self, source: str, *, provider: str | None = None, **kwargs: Any
    ) -> None:
        self.source = source
        self.provider = provider
        super().__init__(**kwargs)


class Connector(Element):
    """Connector arrow linking two elements or explicit slide coordinates."""

    _kind = "connector"
    _attr_specs = (
        AttrSpec("from_id", "from"),
        AttrSpec("to_id", "to"),
        AttrSpec("from_anchor", "from-anchor"),
        AttrSpec("to_anchor", "to-anchor"),
        AttrSpec("routing", "routing"),
        AttrSpec("arrow", "arrow"),
        AttrSpec("dashed", "dashed", "bool"),
        AttrSpec("label", "label"),
        AttrSpec("x1", "x1", "length"),
        AttrSpec("y1", "y1", "length"),
        AttrSpec("x2", "x2", "length"),
        AttrSpec("y2", "y2", "length"),
        AttrSpec("stroke", "stroke"),
        AttrSpec("stroke_width", "stroke-width", "length"),
    )

    def __init__(
        self,
        *,
        from_id: str | None = None,
        to_id: str | None = None,
        from_anchor: str | None = None,
        to_anchor: str | None = None,
        routing: Literal["straight", "elbow", "curved"] | None = None,
        arrow: Literal["none", "start", "end", "both"] | None = None,
        dashed: bool = False,
        label: str | None = None,
        x1: Length | None = None,
        y1: Length | None = None,
        x2: Length | None = None,
        y2: Length | None = None,
        stroke: str | None = None,
        stroke_width: Length | None = None,
        **kwargs: Any,
    ) -> None:
        self.from_id = from_id
        self.to_id = to_id
        self.from_anchor = from_anchor
        self.to_anchor = to_anchor
        self.routing = routing
        self.arrow = arrow
        self.dashed = dashed
        self.label = label
        self.x1 = x1
        self.y1 = y1
        self.x2 = x2
        self.y2 = y2
        self.stroke = stroke
        self.stroke_width = stroke_width
        super().__init__(**kwargs)
