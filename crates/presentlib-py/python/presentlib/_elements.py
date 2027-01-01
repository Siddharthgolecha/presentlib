"""Concrete mutable presentation elements backed by declarative attr specs."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import asdict
from typing import TYPE_CHECKING, Any, Literal

from ._data_types import ChartData, ChartKind, ChartSeries, TableData
from ._node import MAX_DEPTH, AttrSpec, Container, Element, RichText
from ._style import Length, format_length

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


class Table(Container):
    """Native editable PowerPoint table."""

    _kind = "table"

    def __init__(
        self,
        data: TableData | None = None,
        *,
        header_rows: int = 1,
        col_widths: Sequence[Length] | None = None,
        **kwargs: Any,
    ) -> None:
        self.data = data
        self.header_rows = header_rows
        self.col_widths: tuple[Length, ...] | None = (
            tuple(col_widths) if col_widths is not None else None
        )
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

        def make_row(cells: tuple[str, ...], is_header: bool) -> dict[str, Any]:
            row_children: list[dict[str, Any]] = []
            for col_idx, cell in enumerate(cells):
                tag = "th" if is_header else "td"
                cell_node: dict[str, Any] = {
                    "kind": tag,
                    "id": ctx.allocate(tag, None),
                    "text": cell,
                }
                if is_header and self.col_widths and col_idx < len(self.col_widths):
                    cell_node["attrs"] = {
                        "width": format_length(self.col_widths[col_idx], "col_width")
                    }
                row_children.append(cell_node)
            return {"kind": "tr", "id": ctx.allocate("tr", None), "children": row_children}

        rows = self.data.rows
        split = max(0, min(self.header_rows, len(rows)))
        if 0 < split < len(rows):
            node["children"] = [
                {
                    "kind": "thead",
                    "id": ctx.allocate("thead", None),
                    "children": [make_row(r, True) for r in rows[:split]],
                },
                {
                    "kind": "tbody",
                    "id": ctx.allocate("tbody", None),
                    "children": [make_row(r, False) for r in rows[split:]],
                },
            ]
        else:
            node["children"] = [make_row(r, False) for r in rows]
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


class Chart(Element):
    """Native editable PowerPoint chart."""

    _kind = "chart"
    _attr_specs = (
        AttrSpec("chart_type", "kind"),
        AttrSpec("title", "title"),
        AttrSpec("legend", "legend"),
        AttrSpec("data_labels", "data-labels", "bool"),
        AttrSpec("stacked", "stacked", "bool"),
        AttrSpec("horizontal", "horizontal", "bool"),
        AttrSpec("y_min", "y-min"),
        AttrSpec("y_max", "y-max"),
    )

    def __init__(
        self,
        data: ChartData,
        *,
        chart_type: ChartKind = "column",
        title: str | None = None,
        legend: str | None = None,
        data_labels: bool | str | None = None,
        stacked: bool | None = None,
        horizontal: bool | None = None,
        y_min: float | None = None,
        y_max: float | None = None,
        **kwargs: Any,
    ) -> None:
        self.data = data
        self.chart_type = chart_type
        self.title = title
        self.legend = legend
        self.data_labels = data_labels
        self.stacked = stacked
        self.horizontal = horizontal
        self.y_min = y_min
        self.y_max = y_max
        super().__init__(**kwargs)

    def _effective_attrs(self) -> dict[str, str]:
        attrs = super()._effective_attrs()
        if isinstance(self.data_labels, str):
            attrs["data-labels"] = self.data_labels
        elif self.data_labels is False:
            attrs["data-labels"] = "false"
        if self.stacked is False:
            attrs["stacked"] = "false"
        if self.horizontal is False:
            attrs["horizontal"] = "false"
        return attrs

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        node = super()._encode(ctx, depth)
        node["chart_data"] = asdict(self.data)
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
        raw_chart = node.get("chart_data")
        if raw_chart is not None:
            data = ChartData(
                raw_chart["categories"],
                [ChartSeries(s["name"], s["values"]) for s in raw_chart["series"]],
            )
        else:
            cats = [c.strip() for c in raw_attrs.pop("categories", "").split(",") if c.strip()]
            series_list = [
                ChartSeries(
                    ch.attrs.get("name", f"Series {idx + 1}"),
                    [float(v.strip()) for v in ch.attrs.get("values", "").split(",") if v.strip()],
                )
                for idx, ch in enumerate(children)
            ]
            data = ChartData(cats, series_list)
        return cls(data, attrs=raw_attrs, **spec_kwargs, **common)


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
