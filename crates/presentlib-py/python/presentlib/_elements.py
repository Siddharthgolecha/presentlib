"""Concrete mutable presentation elements backed by declarative attr specs."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import TYPE_CHECKING, Any, Literal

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

        pad_css = (
            f"padding: {format_spacing(self.cell_padding, 'cell_padding')}"
            if self.cell_padding is not None
            else None
        )
        hdr_css = merge_raw_styles(
            pad_css,
            self.header_style.to_css_declarations()
            if self.header_style is not None
            else None,
        )

        def make_row(
            cells: tuple[str, ...],
            *,
            is_header: bool = False,
            row_fill: str | None = None,
        ) -> dict[str, Any]:
            tag = "th" if is_header else "td"
            base_css = hdr_css if is_header else pad_css
            if not is_header and row_fill is not None:
                base_css = merge_raw_styles(base_css, f"background: {row_fill}")
            row_children: list[dict[str, Any]] = []
            for cell in cells:
                cell_node: dict[str, Any] = {
                    "kind": tag,
                    "id": ctx.allocate(tag, None),
                    "text": cell,
                }
                if base_css:
                    cell_node["attrs"] = {"style": base_css}
                row_children.append(cell_node)
            return {"kind": "tr", "id": ctx.allocate("tr", None), "children": row_children}

        children: list[dict[str, Any]] = []
        if self.caption:
            children.append(
                {
                    "kind": "caption",
                    "id": ctx.allocate("caption", None),
                    "text": self.caption,
                }
            )
        if self.col_widths:
            children.append(
                {
                    "kind": "colgroup",
                    "id": ctx.allocate("colgroup", None),
                    "children": [
                        {
                            "kind": "col",
                            "id": ctx.allocate("col", None),
                            "attrs": {"width": format_length(w, "col_width")},
                        }
                        for w in self.col_widths
                    ],
                }
            )

        rows = self.data.rows
        h_split = max(0, min(self.header_rows, len(rows)))
        f_count = max(0, min(self.footer_rows, len(rows) - h_split))
        body_end = len(rows) - f_count
        header_slice = rows[:h_split]
        body_slice = rows[h_split:body_end]
        footer_slice = rows[body_end:]

        if header_slice and (body_slice or footer_slice):
            children.append(
                {
                    "kind": "thead",
                    "id": ctx.allocate("thead", None),
                    "children": [make_row(r, is_header=True) for r in header_slice],
                }
            )
            if body_slice:
                children.append(
                    {
                        "kind": "tbody",
                        "id": ctx.allocate("tbody", None),
                        "children": [
                            make_row(
                                r,
                                row_fill=self.stripe_fill if idx % 2 == 1 else None,
                            )
                            for idx, r in enumerate(body_slice)
                        ],
                    }
                )
            if footer_slice:
                children.append(
                    {
                        "kind": "tfoot",
                        "id": ctx.allocate("tfoot", None),
                        "children": [make_row(r) for r in footer_slice],
                    }
                )
        else:
            children.extend(
                make_row(r, row_fill=self.stripe_fill if idx % 2 == 1 else None)
                for idx, r in enumerate(rows)
            )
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
        tbl = cls(attrs=raw_attrs, **common)
        tbl.extend(children)
        return tbl


def _decode_series(raw: Mapping[str, Any]) -> ChartSeries:
    trendlines = [
        Trendline(
            kind=tl["kind"],
            color=tl.get("color"),
            dashed=tl.get("dashed", True),
            label=tl.get("label"),
            order=tl.get("order"),
            period=tl.get("period"),
            display_eq=tl.get("display_eq", False),
            display_r2=tl.get("display_r2", False),
        )
        for tl in raw.get("trendlines", ())
    ]
    eb_raw = raw.get("error_bars")
    error_bars = (
        ErrorBars(
            kind=eb_raw["kind"],
            value=eb_raw.get("value"),
            plus=tuple(eb_raw.get("plus", ())),
            minus=tuple(eb_raw.get("minus", ())),
            direction=eb_raw.get("direction", "both"),
            color=eb_raw.get("color"),
            axis=eb_raw.get("axis"),
        )
        if eb_raw is not None
        else None
    )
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
        trendlines=trendlines,
        error_bars=error_bars,
    )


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
            attrs["show-legend"] = "true" if self.legend else "false"
        if isinstance(self.data_labels, bool):
            attrs["show-values"] = "true" if self.data_labels else "false"
        return attrs

    def _decoration_nodes(self, ctx: SerializeContext) -> list[dict[str, Any]]:
        nodes: list[dict[str, Any]] = [item.to_node(ctx) for item in self.items]
        nodes.extend(ax.to_node(ctx) for ax in self.axes)
        nodes.extend(rl.to_node(ctx) for rl in self.ref_lines)
        if isinstance(self.legend, Legend):
            nodes.append(self.legend.to_node(ctx))
        elif isinstance(self.legend, str):
            nodes.append(Legend(pos=self.legend).to_node(ctx))
        if isinstance(self.data_labels, DataLabels):
            nodes.append(self.data_labels.to_node(ctx))
        if self.data_table is not None:
            nodes.append(
                {
                    "kind": "data-table",
                    "id": ctx.allocate("data-table", None),
                    "attrs": {"visible": "true" if self.data_table else "false"},
                }
            )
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
        colors = [c.strip() for c in colors_raw.split(",") if c.strip()] if colors_raw else None
        show_legend = raw_attrs.pop("show-legend", None)
        show_values = raw_attrs.pop("show-values", None)
        legend: Legend | bool | None = (
            show_legend.lower() == "true" if show_legend is not None else None
        )
        data_labels: DataLabels | bool | None = (
            show_values.lower() == "true" if show_values is not None else None
        )
        axes: list[Axis] = []
        ref_lines: list[RefLine] = []
        items: list[ChartItem] = []
        data_table: bool | None = None
        for child in node.get("children", ()):
            ckind = child.get("kind")
            cattrs = child.get("attrs", {})
            if ckind == "legend":
                legend = Legend(
                    pos=cattrs.get("pos", "bottom"),
                    visible=cattrs.get("visible", "true").lower() != "false",
                )
            elif ckind == "datalabels":
                data_labels = DataLabels(
                    visible=cattrs.get("visible", "true").lower() != "false",
                    color=cattrs.get("color"),
                    show_percent=cattrs.get("show-percent", "false").lower() == "true",
                    format=cattrs.get("format"),
                    position=cattrs.get("position"),
                )
            elif ckind == "axis":
                axes.append(
                    Axis(
                        pos=cattrs.get("pos", "left"),
                        title=cattrs.get("title"),
                        visible=cattrs.get("visible", "true").lower() != "false",
                        gridlines=(
                            cattrs["gridlines"].lower() == "true"
                            if "gridlines" in cattrs
                            else None
                        ),
                        min=float(cattrs["min"]) if "min" in cattrs else None,
                        max=float(cattrs["max"]) if "max" in cattrs else None,
                        scale=cattrs.get("scale"),
                        log_base=float(cattrs["log-base"]) if "log-base" in cattrs else None,
                        format=cattrs.get("format"),
                        major_unit=float(cattrs["major-unit"]) if "major-unit" in cattrs else None,
                        minor_unit=float(cattrs["minor-unit"]) if "minor-unit" in cattrs else None,
                        gridline_color=cattrs.get("gridline-color"),
                        gridline_width=cattrs.get("gridline-width"),
                        gridline_dash=cattrs.get("gridline-dash"),
                    )
                )
            elif ckind == "ref-line":
                ref_lines.append(
                    RefLine(
                        value=float(cattrs["value"]),
                        axis=cattrs.get("axis"),
                        label=cattrs.get("label"),
                        label_size=(
                            float(cattrs["label-size"].removesuffix("pt"))
                            if "label-size" in cattrs
                            else None
                        ),
                        color=cattrs.get("color"),
                        dashed=cattrs.get("dashed", "true").lower() != "false",
                    )
                )
            elif ckind == "item":
                path_raw = cattrs.get("path")
                items.append(
                    ChartItem(
                        label=cattrs.get("label", ""),
                        value=float(cattrs.get("value", "0")),
                        total=cattrs.get("total", "false").lower() == "true",
                        path=path_raw.split("/") if path_raw else None,
                    )
                )
            elif ckind == "data-table":
                data_table = cattrs.get("visible", "true").lower() != "false"

        raw_chart = node.get("chart_data")
        data: ChartData | None = None
        if raw_chart is not None:
            data = ChartData(
                raw_chart["categories"],
                [_decode_series(s) for s in raw_chart["series"]],
            )
        elif not items:
            cats = [c.strip() for c in raw_attrs.pop("categories", "").split(",") if c.strip()]
            series_list = [
                ChartSeries(
                    ch.attrs.get("name", f"Series {idx + 1}"),
                    [float(v.strip()) for v in ch.attrs.get("values", "").split(",") if v.strip()],
                )
                for idx, ch in enumerate(children)
                if ch._kind == "series"
            ]
            data = ChartData(cats, series_list)
        return cls(
            data,
            items=items or None,
            colors=colors,
            legend=legend,
            data_labels=data_labels,
            axes=axes,
            ref_lines=ref_lines,
            data_table=data_table,
            attrs=raw_attrs,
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
        self._asset_bytes = _asset_bytes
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


class CodeBlock(Element):
    """Syntax-highlighted code block."""

    _kind = "codeblock"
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

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        node = super()._encode(ctx, depth)
        node["text"] = self.code
        return node

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        return cls(
            node.get("text", ""),
            attrs=raw_attrs,
            **cls._extract_spec_kwargs(raw_attrs),
            **common,
        )


class Math(Element):
    """Native editable PowerPoint math equation from LaTeX."""

    _kind = "math"
    _attr_specs = (AttrSpec("math_size", "size", "length"),)

    def __init__(self, latex: str, *, size: Length | None = None, **kwargs: Any) -> None:
        self.latex = latex
        self.math_size = size
        super().__init__(**kwargs)

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        node = super()._encode(ctx, depth)
        node["text"] = self.latex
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
        if "math_size" in spec_kwargs:
            spec_kwargs["size"] = spec_kwargs.pop("math_size")
        return cls(node.get("text", ""), attrs=raw_attrs, **spec_kwargs, **common)


class Svg(Element):
    """Inline or virtual-asset SVG graphic."""

    _kind = "svg"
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

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        node = super()._encode(ctx, depth)
        if self.content:
            node["text"] = self.content
        return node

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        return cls(
            node.get("text", ""),
            attrs=raw_attrs,
            **cls._extract_spec_kwargs(raw_attrs),
            **common,
        )


class Icon(Element):
    """Built-in vector icon."""

    _kind = "icon"
    _attr_specs = (
        AttrSpec("name", "name"),
        AttrSpec("icon_size", "size", "length"),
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
        if "icon_size" in spec_kwargs:
            spec_kwargs["size"] = spec_kwargs.pop("icon_size")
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


class Diagram(Element):
    """Embedded diagram source block (Mermaid, Draw.io, etc.)."""

    _kind = "diagram"
    _attr_specs = (AttrSpec("provider", "provider"),)

    def __init__(
        self, source: str, *, provider: str | None = None, **kwargs: Any
    ) -> None:
        self.source = source
        self.provider = provider
        super().__init__(**kwargs)

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        node = super()._encode(ctx, depth)
        node["text"] = self.source
        return node

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        return cls(
            node.get("text", ""),
            attrs=raw_attrs,
            **cls._extract_spec_kwargs(raw_attrs),
            **common,
        )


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
