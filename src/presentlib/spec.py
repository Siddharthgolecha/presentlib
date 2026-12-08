"""Declarative slide specification.

Every component is a pydantic model, so the *same* objects serve as:

* the Python builder API  (``Row(Text("hi"), Stat("36", "teams"))``)
* the JSON/YAML wire format (``{"type": "row", "children": [...]}``)
* a JSON Schema for LLM-driven generation (``Deck.model_json_schema()``)
"""

from __future__ import annotations

from typing import Annotated, Any, Literal, Optional, Union

from pydantic import BaseModel, BeforeValidator, ConfigDict, Field, model_validator

from .theme import Weight

Length = Union[float, str]
SpacingT = Union[float, str, list[Union[float, str]]]
RichText = Union[str, float, list[Union[str, dict[str, Any]]]]
Align = Literal["start", "center", "end", "stretch", "baseline"]
Justify = Literal["start", "center", "end", "space-between", "space-around", "space-evenly"]
HAlign = Literal["left", "center", "right", "justify"]
VAlign = Literal["top", "middle", "bottom"]

SPEC_VERSION = "0.3"


class _Base(BaseModel):
    model_config = ConfigDict(extra="forbid", populate_by_name=True)


class Node(_Base):
    """Fields shared by every component."""

    id: Optional[str] = Field(None, description="Optional identifier (for tooling / patches / #id selectors)")
    class_: Optional[Union[str, list[str]]] = Field(None, alias="class", description="CSS class name(s) (space-separated string or list)")
    style: Optional[Union[str, dict[str, Any]]] = Field(None, description="Inline CSS string or property dict")
    width: Optional[Length] = Field(None, description="Fixed width: points, '2in', '3cm', '120px' or '40%' of parent")
    height: Optional[Length] = Field(None, description="Fixed height (same units as width)")
    flex: Optional[float] = Field(None, description="Grow factor along the parent's main axis")
    span: Optional[int] = Field(None, description="Number of grid columns to span (grid parent only)")
    align_self: Optional[Align] = Field(None, description="Override parent's cross-axis alignment")
    margin: Optional[SpacingT] = Field(None, description="Outer spacing: n | [v,h] | [t,r,b,l]")
    x: Optional[Length] = Field(None, description="Absolute x within parent (removes node from flow)")
    y: Optional[Length] = Field(None, description="Absolute y within parent (removes node from flow)")

    def class_list(self) -> list[str]:
        if not self.class_:
            return []
        if isinstance(self.class_, str):
            return [c for c in self.class_.split() if c]
        return [c for c in self.class_ if c]


class TextProps(_Base):
    style: Optional[str] = Field(None, description="Theme text style: display,title,h1,h2,h3,subtitle,lead,body,small,caption,label,stat,stat_label,data")
    size: Optional[float] = Field(None, description="Font size in points")
    weight: Optional[Weight] = None
    color: Optional[str] = Field(None, description="Theme colour token or '#RRGGBB'")
    font: Optional[str] = Field(None, description="'heading', 'body' or a typeface name")
    italic: Optional[bool] = None
    align: Optional[HAlign] = None
    valign: Optional[VAlign] = None
    line_spacing: Optional[float] = Field(None, description="Line spacing multiple (1.0 = single)")
    space_after: Optional[float] = Field(None, description="Space after each paragraph (pt)")
    markup: bool = Field(True, description="Interpret **bold**, *italic*, {color:text}, [link](url), ^{sup}, _{sub}")


# ---------------------------------------------------------------------------
# Primitive leaves
# ---------------------------------------------------------------------------
class Text(Node, TextProps):
    """A block of (rich) text. Newlines start new paragraphs."""

    type: Literal["text"] = "text"
    text: RichText = ""
    padding: Optional[SpacingT] = None
    fill: Optional[str] = None
    line: Optional[str] = None
    line_width: Optional[float] = None
    radius: Optional[float] = None
    wrap: bool = True
    autofit: bool = Field(False, description="Shrink font size until the text fits its box")

    def __init__(self, text: RichText | None = None, /, **data):
        if text is not None:
            data["text"] = text
        super().__init__(**data)


class BulletItem(_Base):
    text: RichText
    children: list[Union[str, "BulletItem"]] = Field(default_factory=list)


class Bullets(Node, TextProps):
    """A bulleted or numbered list (supports nesting)."""

    type: Literal["bullets"] = "bullets"
    items: list[Union[str, BulletItem]] = Field(default_factory=list)
    marker: str = Field("bullet", description="'bullet', 'number', 'dash', 'none' or any single character")
    indent: float = Field(14, description="Indent per level (pt)")
    item_gap: Optional[float] = Field(None, description="Space between items (pt)")
    padding: Optional[SpacingT] = None

    def __init__(self, items: list | None = None, /, **data):
        if items is not None:
            data["items"] = items
        super().__init__(**data)


ShapeKind = Literal["rect", "rounded", "ellipse", "circle", "chevron", "pentagon", "arrow", "triangle", "diamond", "line"]


class Shape(Node, TextProps):
    """A native shape, optionally containing text."""

    type: Literal["shape"] = "shape"
    shape: ShapeKind = "rect"
    fill: Optional[str] = "primary"
    line: Optional[str] = None
    line_width: Optional[float] = None
    radius: Optional[float] = Field(None, description="Corner radius (pt) for 'rounded'")
    text: Optional[RichText] = None
    padding: Optional[SpacingT] = None

    def __init__(self, shape: str | None = None, /, **data):
        if shape is not None:
            data["shape"] = shape
        super().__init__(**data)


class Image(Node):
    type: Literal["image"] = "image"
    src: str = Field(..., description="Path or URL-less file path to an image")
    fit: Literal["contain", "cover", "stretch"] = "contain"
    halign: Literal["left", "center", "right"] = "center"
    valign: VAlign = "middle"
    alt: Optional[str] = None
    line: Optional[str] = None
    line_width: Optional[float] = None
    radius: Optional[float] = Field(None, description="Corner radius (pt) or 'circle' via CSS border-radius")

    def __init__(self, src: str | None = None, /, **data):
        if src is not None:
            data["src"] = src
        super().__init__(**data)


class ChartSeries(_Base):
    name: str = ""
    values: list[Optional[float]]
    color: Optional[str] = None
    point_colors: Optional[list[str]] = Field(None, description="Per-point colours (pie/doughnut/single-series bars)")
    show_values: Optional[bool] = Field(None, description="Override Chart.show_values for this series")
    label_color: Optional[str] = Field(None, description="Override Chart.label_color for this series")


ChartKind = Literal[
    "bar", "column", "stacked_bar", "stacked_column", "stacked_bar_100", "stacked_column_100",
    "line", "area", "pie", "doughnut",
]


class Chart(Node):
    """A native, editable PowerPoint chart with clean defaults (no chart junk)."""

    type: Literal["chart"] = "chart"
    kind: ChartKind = "column"
    categories: list[str] = Field(default_factory=list)
    series: list[ChartSeries] = Field(default_factory=list)
    show_values: bool = False
    number_format: Optional[str] = Field(None, description="Excel number format for labels/axis, e.g. '0%' or '0.0'")
    legend: Literal["none", "top", "bottom", "left", "right"] = "none"
    axes: bool = True
    value_axis: Optional[bool] = None
    reverse_categories: bool = False
    gridlines: bool = False
    hole: float = Field(60, description="Doughnut hole size, percent")
    first_angle: float = 0
    gap_width: int = 60
    overlap: Optional[int] = None
    smooth: bool = False
    font_size: float = 12
    label_size: Optional[float] = None
    label_color: Optional[str] = None
    label_bold: bool = False
    text_color: Optional[str] = None
    line_width: float = 2.25
    markers: bool = False
    plot_area: Optional[tuple[float, float, float, float]] = Field(
        None,
        description="Explicit normalized plot area (x, y, w, h) in [0, 1] via OOXML c:manualLayout",
    )
    min_label_fraction: Optional[float] = Field(
        None,
        description="Suppress data labels on segments narrower than this fraction of the category sum",
    )


class TableColumn(_Base):
    header: RichText = ""
    width: Optional[Length] = Field(None, description="Absolute width or relative weight (number)")
    align: HAlign = "left"


class Table(Node):
    """A native table with restrained styling: thin rules, optional tinted body."""

    type: Literal["table"] = "table"
    columns: list[Union[str, TableColumn]] = Field(default_factory=list)
    rows: list[list[RichText]] = Field(default_factory=list)
    size: float = 12
    header_size: Optional[float] = None
    header_weight: Weight = "semibold"
    header_fill: Optional[str] = None
    header_color: str = "text"
    color: str = "text"
    weight: Weight = "regular"
    fill: Optional[str] = None
    zebra: Optional[str] = Field(None, description="Fill for alternate body rows")
    border_color: str = "border"
    border_width: float = 0.75
    borders: Literal["all", "horizontal", "body", "none"] = "horizontal"
    cell_padding: SpacingT = [4, 6]
    column_gap: float = Field(0.0, description="Extra horizontal gap (pt) inserted between adjacent columns")
    valign: VAlign = "middle"
    font: Optional[str] = None
    line_spacing: float = 1.0
    space_after: float = 0.0


class Spacer(Node):
    """Empty space. Without width/height it grows (flex=1)."""

    type: Literal["spacer"] = "spacer"


class Divider(Node):
    type: Literal["divider"] = "divider"
    color: str = "neutral"
    thickness: float = 1.0
    orientation: Literal["auto", "horizontal", "vertical"] = "auto"
    dash: bool = False


# ---------------------------------------------------------------------------
# Containers
# ---------------------------------------------------------------------------
class Container(Node):
    children: list["AnyNode"] = Field(default_factory=list)
    gap: Optional[Length] = Field(None, description="Space between children (default: theme gap)")
    padding: Optional[SpacingT] = None
    align: Optional[Align] = Field(None, description="Cross-axis alignment of children (default stretch)")
    justify: Optional[Justify] = Field(None, description="Main-axis distribution of children (default start)")
    fill: Optional[str] = None
    line: Optional[str] = None
    line_width: Optional[float] = None
    radius: Optional[float] = None

    def __init__(self, *children, **data):
        if children:
            if len(children) == 1 and isinstance(children[0], (list, tuple)):
                children = tuple(children[0])
            data["children"] = list(children)
        super().__init__(**data)


class Row(Container):
    """Lays children out horizontally (flexbox row)."""

    type: Literal["row"] = "row"


class Column(Container):
    """Lays children out vertically (flexbox column)."""

    type: Literal["column"] = "column"


class Grid(Container):
    """A column grid; children flow left-to-right and may ``span`` columns."""

    type: Literal["grid"] = "grid"
    columns: Union[int, list[float]] = Field(12, description="Number of equal columns, or relative column widths")
    row_gap: Optional[Length] = None
    equal_rows: bool = False


class Stack(Container):
    """Overlays children in the same box (z-order = list order)."""

    type: Literal["stack"] = "stack"
    halign: Literal["left", "center", "right", "stretch"] = "stretch"
    valign: Literal["top", "middle", "bottom", "stretch"] = "stretch"


class Box(Container):
    """Generic CSS-driven container (layout controlled by CSS display / flex-direction)."""

    type: Literal["box"] = "box"
    columns: Union[int, list[float]] = 12
    row_gap: Optional[Length] = None
    equal_rows: bool = False
    halign: Literal["left", "center", "right", "stretch"] = "stretch"
    valign: Literal["top", "middle", "bottom", "stretch"] = "stretch"


# ---------------------------------------------------------------------------
# Composite components (expand into primitives at layout time)
# ---------------------------------------------------------------------------
class Stat(Node):
    """A headline number with a label, e.g. ``36 / participants``."""

    type: Literal["stat"] = "stat"
    value: RichText
    label: Optional[RichText] = None
    detail: Optional[RichText] = Field(None, description="Optional second line under value+label")
    layout: Literal["stacked", "inline"] = "stacked"
    align: HAlign = "center"
    value_style: str = "stat"
    label_style: str = "stat_label"
    value_size: Optional[float] = None
    label_size: Optional[float] = None
    value_color: Optional[str] = None
    label_color: Optional[str] = None
    value_weight: Optional[Weight] = None
    gap: float = 0
    font: Optional[str] = None

    def __init__(self, value: RichText | None = None, label: RichText | None = None, /, **data):
        if value is not None:
            data["value"] = value
        if label is not None:
            data["label"] = label
        super().__init__(**data)


class Callout(Node):
    """Big number beside a heading and supporting sentence."""

    type: Literal["callout"] = "callout"
    value: RichText
    title: Optional[RichText] = None
    text: Optional[RichText] = None
    value_width: Optional[Length] = None
    value_align: HAlign = "center"
    value_style: str = "stat"
    value_size: Optional[float] = None
    value_color: Optional[str] = "primary"
    title_style: str = "h2"
    title_size: Optional[float] = None
    text_style: str = "small"
    text_size: Optional[float] = None
    text_weight: Optional[Weight] = None
    gap: float = 12
    title_gap: float = 2.0
    font: Optional[str] = None

    def __init__(self, value: RichText | None = None, title: RichText | None = None, text: RichText | None = None, /, **data):
        for k, v in (("value", value), ("title", title), ("text", text)):
            if v is not None:
                data[k] = v
        super().__init__(**data)


class CalloutItem(_Base):
    """One row inside a ``CalloutList``."""

    value: RichText
    title: Optional[RichText] = None
    text: Optional[RichText] = None
    value_color: Optional[str] = None

    @model_validator(mode="before")
    @classmethod
    def _tuple(cls, v):
        if isinstance(v, (list, tuple)):
            keys = ["value", "title", "text", "value_color"]
            return dict(zip(keys, v))
        return v

    def __init__(self, value: RichText | None = None, title: RichText | None = None, text: RichText | None = None, /, **data):
        for k, v in (("value", value), ("title", title), ("text", text)):
            if v is not None:
                data[k] = v
        super().__init__(**data)


class CalloutList(Node):
    """A vertical group of callouts compiled into ONE native N×2 borderless Table."""

    type: Literal["callout_list"] = "callout_list"
    items: list[CalloutItem] = Field(default_factory=list)
    value_width: Optional[Length] = None
    value_align: HAlign = "center"
    value_style: str = "stat"
    value_size: Optional[float] = None
    value_color: Optional[str] = "primary"
    title_style: str = "h2"
    title_size: Optional[float] = None
    text_style: str = "small"
    text_size: Optional[float] = None
    text_weight: Optional[Weight] = None
    gap: float = 12
    row_gap: float = 6
    title_gap: float = 2.0
    font: Optional[str] = None

    def __init__(self, items: list | None = None, /, **data):
        if items is not None:
            data["items"] = items
        super().__init__(**data)


class LegendItem(_Base):
    label: RichText
    color: str

    @model_validator(mode="before")
    @classmethod
    def _tuple(cls, v):
        if isinstance(v, (list, tuple)) and len(v) == 2:
            return {"label": v[0], "color": v[1]}
        return v


class Legend(Node):
    type: Literal["legend"] = "legend"
    items: list[LegendItem] = Field(default_factory=list)
    direction: Literal["row", "column"] = "row"
    marker: Literal["square", "circle", "line"] = "square"
    marker_size: Optional[float] = None
    size: Optional[float] = None
    color: Optional[str] = "muted"
    font: Optional[str] = None
    gap: Optional[float] = None
    item_gap: Optional[float] = None
    line_spacing: float = 1.25
    justify: Justify = "start"

    def __init__(self, items: list | None = None, /, **data):
        if items is not None:
            data["items"] = items
        super().__init__(**data)


class BarSeries(_Base):
    name: str = ""
    color: Optional[str] = None
    label_color: str = "white"
    show_values: bool = True

    @model_validator(mode="before")
    @classmethod
    def _tuple(cls, v):
        if isinstance(v, (list, tuple)) and len(v) == 2:
            return {"name": v[0], "color": v[1]}
        if isinstance(v, str):
            return {"name": v}
        return v


class BarRow(_Base):
    label: RichText = ""
    values: list[float]
    total: Optional[RichText] = Field(None, description="Text shown right-aligned above the bar")
    value_labels: Optional[list[Optional[str]]] = Field(None, description="Override label text per segment")

    @model_validator(mode="before")
    @classmethod
    def _tuple(cls, v):
        if isinstance(v, (list, tuple)):
            keys = ["label", "values", "total", "value_labels"]
            return dict(zip(keys, v))
        return v


class StackedBars(Node):
    """Horizontal 100%-style stacked bars with a label + total line above each bar.

    Rendered as native, editable rectangles so labels sit exactly where they should.
    """

    type: Literal["stacked_bars"] = "stacked_bars"
    mode: Literal["chart", "shapes"] = Field("chart", description="'chart' = native c:chart; 'shapes' = native rectangles")
    label_position: Literal["auto", "above", "left"] = Field(
        "auto",
        description="Category label placement in chart mode: 'above' = full-width bars with label+total above; 'left' = category axis; 'auto' = 'above' when any row has total else 'left'",
    )
    gap_width: Optional[int] = Field(None, description="Chart gap_width (%) between bars in chart mode")
    series: list[BarSeries] = Field(default_factory=list)
    rows: list[BarRow] = Field(default_factory=list)
    normalize: bool = Field(True, description="Scale each row to fill the full width")
    max: Optional[float] = Field(None, description="Axis maximum when normalize=false")
    value_format: str = Field("{value}", description="Python format for segment labels, e.g. '{value}%'")
    bar_height: Length = 24
    row_gap: float = 4
    label_gap: float = 2
    label_style: str = "label"
    label_size: Optional[float] = None
    label_color: Optional[str] = None
    value_size: Optional[float] = None
    show_totals: bool = True
    min_label_fraction: float = Field(0.045, description="Hide labels for segments narrower than this fraction")
    font: Optional[str] = None
    distribute: bool = Field(False, description="Spread rows evenly over the available height")


class Donut(Node):
    """A native doughnut chart with optional centre text and legend."""

    type: Literal["donut"] = "donut"
    values: list[float]
    colors: Optional[list[str]] = None
    labels: Optional[list[str]] = Field(None, description="Category names (used for the legend)")
    hole: float = Field(68, description="Hole size as percent of the diameter")
    show_values: bool = True
    value_format: str = "{value}"
    label_color: str = "white"
    label_size: float = 12
    center: Optional[RichText] = None
    center_label: Optional[RichText] = None
    center_size: float = 40
    center_color: str = "primary"
    center_weight: Weight = "regular"
    center_label_size: float = 12
    center_label_color: str = "text"
    center_gap: float = 0.0
    first_angle: float = 0
    legend: Optional[Literal["left", "right", "top", "bottom"]] = None
    legend_align: Literal["start", "center", "end"] = "center"
    legend_size: Optional[float] = None
    legend_gap: float = 16
    font: Optional[str] = None

    def __init__(self, values: list | None = None, /, **data):
        if values is not None:
            data["values"] = values
        super().__init__(**data)


class Process(Node):
    """A left-to-right flow of chevron steps."""

    type: Literal["process"] = "process"
    steps: list[RichText] = Field(default_factory=list)
    fill: str = "primary_pale"
    line: Optional[str] = "text"
    line_width: float = 0.75
    color: str = "text"
    size: float = 11
    overlap: float = 6
    font: Optional[str] = None

    def __init__(self, steps: list | None = None, /, **data):
        if steps is not None:
            data["steps"] = steps
        super().__init__(**data)


# ---------------------------------------------------------------------------
# Union, slide and deck
# ---------------------------------------------------------------------------
def _coerce_node(v):
    if isinstance(v, (str, int, float)) and not isinstance(v, bool):
        return {"type": "text", "text": str(v)}
    return v


_NodeUnion = Annotated[
    Union[Row, Column, Grid, Stack, Box, Text, Bullets, Shape, Image, Chart, Table, Spacer, Divider,
          Stat, Callout, CalloutList, Legend, StackedBars, Donut, Process],
    Field(discriminator="type"),
]
AnyNode = Annotated[_NodeUnion, BeforeValidator(_coerce_node)]

COMPONENTS = {cls.model_fields["type"].default: cls for cls in
              (Row, Column, Grid, Stack, Box, Text, Bullets, Shape, Image, Chart, Table, Spacer, Divider,
               Stat, Callout, CalloutList, Legend, StackedBars, Donut, Process)}


class Slide(_Base):
    """A slide is a full-bleed container (column layout by default)."""

    type: Literal["slide"] = "slide"
    name: Optional[str] = None
    id: Optional[str] = None
    class_: Optional[Union[str, list[str]]] = Field(None, alias="class")
    style: Optional[Union[str, dict[str, Any]]] = None
    layout: Literal["column", "row", "grid", "stack"] = "column"
    columns: Union[int, list[float]] = 12
    padding: Optional[SpacingT] = Field(None, description="Slide margins (default: theme margin)")
    gap: Optional[Length] = None
    align: Optional[Align] = None
    justify: Optional[Justify] = None
    background: Optional[str] = None
    notes: Optional[str] = None
    children: list[AnyNode] = Field(default_factory=list)

    def class_list(self) -> list[str]:
        if not self.class_:
            return []
        if isinstance(self.class_, str):
            return [c for c in self.class_.split() if c]
        return [c for c in self.class_ if c]

    def __init__(self, *children, **data):
        if children:
            if len(children) == 1 and isinstance(children[0], (list, tuple)):
                children = tuple(children[0])
            data["children"] = list(children)
        super().__init__(**data)

    def add(self, *nodes) -> "Slide":
        for n in nodes:
            self.children.append(_coerce_to_node(n))
        return self


class Deck(_Base):
    """A presentation: theme + stylesheet + size + slides."""

    presentlib: str = SPEC_VERSION
    title: Optional[str] = None
    theme: Union[str, dict[str, Any]] = "default"
    css: Optional[Union[str, list[str]]] = Field(None, description="Inline CSS string or path(s) to .pcss files")
    styles: Optional[dict[str, dict[str, Any]]] = Field(None, description="Selector -> CSS property map")
    size: Union[Literal["16:9", "4:3", "16:10"], list[float]] = Field("16:9", description="Aspect ratio or [width, height] in points")
    slides: list[Slide] = Field(default_factory=list)

    # -- builder helpers -------------------------------------------------
    def add(self, *slides: Slide) -> "Deck":
        self.slides.extend(slides)
        return self

    def slide(self, *children, **kw) -> Slide:
        s = Slide(*children, **kw)
        self.slides.append(s)
        return s

    # -- io --------------------------------------------------------------
    def save(self, path, **kw):
        from .render import render_deck

        return render_deck(self, path, **kw)

    def lint(self):
        from .render import lint_deck

        return lint_deck(self)

    def to_dict(self) -> dict:
        raw = self.model_dump(mode="json", exclude_defaults=True, exclude_none=True)
        raw["presentlib"] = self.presentlib
        for s_obj, s_dict in zip(self.slides, raw.get("slides", [])):
            _inject_types(s_obj, s_dict)
        return raw

    def to_yaml(self) -> str:
        import yaml

        return yaml.safe_dump(self.to_dict(), sort_keys=False, allow_unicode=True)

    def to_json(self, indent: int = 2) -> str:
        import json

        return json.dumps(self.to_dict(), indent=indent, ensure_ascii=False)

    @classmethod
    def load(cls, path) -> "Deck":
        import json
        from pathlib import Path

        import yaml

        text = Path(path).read_text(encoding="utf-8")
        data = json.loads(text) if str(path).endswith(".json") else yaml.safe_load(text)
        return cls.from_data(data)

    @classmethod
    def from_data(cls, data) -> "Deck":
        if isinstance(data, dict) and "slides" not in data and ("children" in data or data.get("type") == "slide"):
            data = {"slides": [data]}
        return cls.model_validate(data)


def _inject_types(obj, data: dict) -> None:
    if isinstance(obj, Node):
        data["type"] = obj.type
    children = getattr(obj, "children", None)
    if children and isinstance(data.get("children"), list):
        for c_obj, c_dict in zip(children, data["children"]):
            if isinstance(c_dict, dict):
                _inject_types(c_obj, c_dict)


def _coerce_to_node(n):
    if isinstance(n, BaseModel):
        return n
    from pydantic import TypeAdapter

    return TypeAdapter(AnyNode).validate_python(n)


for _m in (Text, BulletItem, Bullets, Container, Row, Column, Grid, Stack, Box, Slide, Deck):
    _m.model_rebuild()
