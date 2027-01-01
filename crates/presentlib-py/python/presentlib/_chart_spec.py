"""Structured configuration specs for native charts and ChartEx items."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any, Literal

if TYPE_CHECKING:
    from ._codec import SerializeContext


@dataclass(frozen=True)
class Axis:
    """Primary or secondary chart axis configuration."""

    pos: Literal["left", "right", "bottom", "top"] = "left"
    title: str | None = None
    visible: bool = True
    gridlines: bool | None = None
    min: float | None = None
    max: float | None = None
    scale: Literal["linear", "log"] | None = None
    log_base: float | None = None
    format: str | None = None
    major_unit: float | None = None
    minor_unit: float | None = None
    gridline_color: str | None = None
    gridline_width: str | None = None
    gridline_dash: str | None = None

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

    def to_node(self, ctx: SerializeContext) -> dict[str, Any]:
        return {"kind": "axis", "id": ctx.allocate("axis", None), "attrs": self.to_attrs()}


@dataclass(frozen=True)
class Legend:
    """Chart legend visibility and placement."""

    pos: Literal["bottom", "top", "left", "right"] = "bottom"
    visible: bool = True

    def to_attrs(self) -> dict[str, str]:
        return {"pos": self.pos, "visible": "true" if self.visible else "false"}

    def to_node(self, ctx: SerializeContext) -> dict[str, Any]:
        return {
            "kind": "legend",
            "id": ctx.allocate("legend", None),
            "attrs": self.to_attrs(),
        }


@dataclass(frozen=True)
class DataLabels:
    """Chart data-label formatting and positioning."""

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

    def to_node(self, ctx: SerializeContext) -> dict[str, Any]:
        return {
            "kind": "datalabels",
            "id": ctx.allocate("datalabels", None),
            "attrs": self.to_attrs(),
        }


@dataclass(frozen=True)
class RefLine:
    """Horizontal or vertical target/threshold reference line on a chart."""

    value: float
    axis: Literal["left", "bottom", "x", "y"] | None = None
    label: str | None = None
    label_size: float | None = None
    color: str | None = None
    dashed: bool = True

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

    def to_node(self, ctx: SerializeContext) -> dict[str, Any]:
        return {
            "kind": "ref-line",
            "id": ctx.allocate("ref-line", None),
            "attrs": self.to_attrs(),
        }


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

    def to_dict(self) -> dict[str, Any]:
        out: dict[str, Any] = {"kind": self.kind}
        if self.color is not None:
            out["color"] = self.color
        if not self.dashed:
            out["dashed"] = False
        if self.label is not None:
            out["label"] = self.label
        if self.order is not None:
            out["order"] = self.order
        if self.period is not None:
            out["period"] = self.period
        if self.display_eq:
            out["display_eq"] = True
        if self.display_r2:
            out["display_r2"] = True
        return out


@dataclass(frozen=True)
class ErrorBars:
    """Fixed, percentage, or custom error bars attached to a ``ChartSeries``."""

    kind: Literal["fixed", "percentage", "custom"] = "fixed"
    value: float | None = None
    plus: tuple[float, ...] = ()
    minus: tuple[float, ...] = ()
    direction: Literal["both", "plus", "minus"] | None = "both"
    color: str | None = None
    axis: Literal["x", "y"] | None = None

    def to_dict(self) -> dict[str, Any]:
        out: dict[str, Any] = {"kind": self.kind}
        if self.value is not None:
            out["value"] = self.value
        if self.plus:
            out["plus"] = list(self.plus)
        if self.minus:
            out["minus"] = list(self.minus)
        if self.direction is not None:
            out["direction"] = self.direction
        if self.color is not None:
            out["color"] = self.color
        if self.axis is not None:
            out["axis"] = self.axis
        return out


@dataclass(frozen=True)
class ChartItem:
    """Single datum for ChartEx charts (waterfall, funnel, treemap, sunburst)."""

    label: str
    value: float
    total: bool = False
    path: Sequence[str] | None = None

    def to_attrs(self) -> dict[str, str]:
        attrs: dict[str, str] = {"label": self.label, "value": f"{self.value:g}"}
        if self.total:
            attrs["total"] = "true"
        if self.path:
            attrs["path"] = "/".join(self.path)
        return attrs

    def to_node(self, ctx: SerializeContext) -> dict[str, Any]:
        return {"kind": "item", "id": ctx.allocate("item", None), "attrs": self.to_attrs()}
