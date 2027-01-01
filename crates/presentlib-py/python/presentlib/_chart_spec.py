"""Structured configuration specs for native charts and ChartEx items."""

from __future__ import annotations

from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any, ClassVar, Literal

from ._validation import MAX_ITEMS, bounded_items

if TYPE_CHECKING:
    from ._codec import SerializeContext

# ``int | float`` (not ``float``) so the int-vs-float formatting in ``to_attrs`` survives.
Number = int | float

_AXIS_POS = frozenset({"left", "right", "bottom", "top"})
_REF_AXES = frozenset({"left", "bottom", "x", "y"})
_TRENDLINE_KINDS = frozenset(
    {"linear", "exponential", "logarithmic", "polynomial", "power", "moving-average"}
)
_ERROR_DIRECTIONS = frozenset({"both", "plus", "minus"})


def _check_real_number(value: Any, label: str) -> Number:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise TypeError(f"{label}: expected int or float")
    return value


class _NodeSpec:
    _node_kind: ClassVar[str]

    def to_attrs(self) -> dict[str, str]:
        raise NotImplementedError

    def to_node(self, ctx: SerializeContext) -> dict[str, Any]:
        return {
            "kind": self._node_kind,
            "id": ctx.allocate(self._node_kind, None),
            "attrs": self.to_attrs(),
        }


@dataclass(frozen=True)
class Axis(_NodeSpec):
    """Primary or secondary chart axis configuration."""

    _node_kind: ClassVar[str] = "axis"

    pos: Literal["left", "right", "bottom", "top"] = "left"
    title: str | None = None
    visible: bool = True
    gridlines: bool | None = None
    min: Number | None = None
    max: Number | None = None
    scale: Literal["linear", "log"] | None = None
    log_base: Number | None = None
    format: str | None = None
    major_unit: Number | None = None
    minor_unit: Number | None = None
    gridline_color: str | None = None
    gridline_width: str | None = None
    gridline_dash: str | None = None

    def __post_init__(self) -> None:
        if self.pos not in _AXIS_POS:
            raise ValueError(f"Invalid axis pos: {self.pos!r}")
        for field_name in ("min", "max", "log_base", "major_unit", "minor_unit"):
            val = getattr(self, field_name)
            if val is not None:
                _check_real_number(val, f"Axis.{field_name}")

    def to_attrs(self) -> dict[str, str]:
        attrs: dict[str, str] = {"pos": self.pos}
        if not self.visible:
            attrs["visible"] = "false"
        if self.title is not None:
            attrs["title"] = self.title
        if self.gridlines is not None:
            attrs["gridlines"] = "true" if self.gridlines else "false"
        for field_name, key in (
            ("min", "min"),
            ("max", "max"),
            ("scale", "scale"),
            ("log_base", "log-base"),
            ("format", "format"),
            ("major_unit", "major-unit"),
            ("minor_unit", "minor-unit"),
            ("gridline_color", "gridline-color"),
            ("gridline_width", "gridline-width"),
            ("gridline_dash", "gridline-dash"),
        ):
            val = getattr(self, field_name)
            if val is not None:
                attrs[key] = f"{val:g}" if isinstance(val, float) else str(val)
        return attrs


@dataclass(frozen=True)
class Legend(_NodeSpec):
    """Chart legend visibility and placement."""

    _node_kind: ClassVar[str] = "legend"

    pos: Literal["bottom", "top", "left", "right"] = "bottom"
    visible: bool = True

    def to_attrs(self) -> dict[str, str]:
        return {"pos": self.pos, "visible": "true" if self.visible else "false"}


@dataclass(frozen=True)
class DataLabels(_NodeSpec):
    """Chart data-label formatting and positioning."""

    _node_kind: ClassVar[str] = "datalabels"

    visible: bool = True
    color: str | None = None
    show_percent: bool = False
    format: str | None = None
    position: str | None = None

    def to_attrs(self) -> dict[str, str]:
        attrs: dict[str, str] = {"visible": "true" if self.visible else "false"}
        if self.color is not None:
            attrs["color"] = self.color
        if self.show_percent:
            attrs["show-percent"] = "true"
        if self.format is not None:
            attrs["format"] = self.format
        if self.position is not None:
            attrs["position"] = self.position
        return attrs


@dataclass(frozen=True)
class RefLine(_NodeSpec):
    """Horizontal or vertical target/threshold reference line on a chart."""

    _node_kind: ClassVar[str] = "ref-line"

    value: Number
    axis: Literal["left", "bottom", "x", "y"] | None = None
    label: str | None = None
    label_size: Number | None = None
    color: str | None = None
    dashed: bool = True

    def __post_init__(self) -> None:
        _check_real_number(self.value, "RefLine.value")
        if self.axis is not None and self.axis not in _REF_AXES:
            raise ValueError(f"Invalid RefLine axis: {self.axis!r}")
        if self.label_size is not None:
            _check_real_number(self.label_size, "RefLine.label_size")

    def to_attrs(self) -> dict[str, str]:
        attrs: dict[str, str] = {"value": f"{self.value:g}"}
        if self.axis is not None:
            attrs["axis"] = self.axis
        if self.label is not None:
            attrs["label"] = self.label
        if self.label_size is not None:
            attrs["label-size"] = f"{self.label_size:g}pt"
        if self.color is not None:
            attrs["color"] = self.color
        if not self.dashed:
            attrs["dashed"] = "false"
        return attrs


@dataclass(frozen=True)
class Trendline:
    """Regression or moving-average trendline attached to a ``ChartSeries``."""

    kind: Literal[
        "linear",
        "exponential",
        "logarithmic",
        "polynomial",
        "power",
        "moving-average",
    ] = "linear"
    color: str | None = None
    dashed: bool = True
    label: str | None = None
    order: int | None = None
    period: int | None = None
    display_eq: bool = False
    display_r2: bool = False

    def __post_init__(self) -> None:
        if self.kind not in _TRENDLINE_KINDS:
            raise ValueError(f"Invalid trendline kind: {self.kind!r}")

    def to_dict(self) -> dict[str, Any]:
        out: dict[str, Any] = {"kind": self.kind}
        if self.color is not None:
            out["color"] = self.color
        if not self.dashed:
            out["dashed"] = False
        for key in ("label", "order", "period"):
            if (val := getattr(self, key)) is not None:
                out[key] = val
        for key in ("display_eq", "display_r2"):
            if getattr(self, key):
                out[key] = True
        return out


@dataclass(frozen=True)
class ErrorBars:
    """Fixed, percentage, or custom error bars attached to a ``ChartSeries``."""

    kind: Literal["fixed", "percentage", "custom"] = "fixed"
    value: Number | None = None
    plus: Iterable[Number] = ()
    minus: Iterable[Number] = ()
    direction: Literal["both", "plus", "minus"] | None = "both"
    color: str | None = None
    axis: Literal["x", "y"] | None = None

    def __post_init__(self) -> None:
        if self.value is not None:
            _check_real_number(self.value, "ErrorBars.value")
        if self.direction is not None and self.direction not in _ERROR_DIRECTIONS:
            raise ValueError(f"Invalid ErrorBars direction: {self.direction!r}")
        plus = tuple(
            _check_real_number(v, "ErrorBars.plus")
            for v in bounded_items(self.plus, MAX_ITEMS, "Error bars")
        )
        minus = tuple(
            _check_real_number(v, "ErrorBars.minus")
            for v in bounded_items(self.minus, MAX_ITEMS, "Error bars")
        )
        object.__setattr__(self, "plus", plus)
        object.__setattr__(self, "minus", minus)

    def to_dict(self) -> dict[str, Any]:
        out: dict[str, Any] = {"kind": self.kind}
        if self.value is not None:
            out["value"] = self.value
        for key in ("plus", "minus"):
            if val := getattr(self, key):
                out[key] = list(val)
        for key in ("direction", "color", "axis"):
            if (val := getattr(self, key)) is not None:
                out[key] = val
        return out


@dataclass(frozen=True)
class ChartItem(_NodeSpec):
    """Single datum for ChartEx charts (waterfall, funnel, treemap, sunburst)."""

    _node_kind: ClassVar[str] = "item"

    label: str
    value: Number
    total: bool = False
    path: Sequence[str] | None = None

    def __post_init__(self) -> None:
        _check_real_number(self.value, "ChartItem.value")

    def to_attrs(self) -> dict[str, str]:
        attrs: dict[str, str] = {"label": self.label, "value": f"{self.value:g}"}
        if self.total:
            attrs["total"] = "true"
        if self.path:
            attrs["path"] = "/".join(self.path)
        return attrs
