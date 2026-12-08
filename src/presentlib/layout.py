"""Layout engine: resolves a component tree into absolutely positioned primitives.

The model is a small subset of CSS flexbox / grid, evaluated with real text
metrics, so every element gets an exact box (in points) before rendering.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from . import css as CSS
from . import spec as S
from .richtext import Paragraph, Run, parse, plain
from .textlayout import TextLayout, layout_text, resolve_style
from .theme import Theme
from .units import spacing, to_pt

_NODE_FIELDS = ("id", "class_", "style", "width", "height", "flex", "span", "align_self", "margin", "x", "y")


@dataclass
class Box:
    x: float
    y: float
    w: float
    h: float

    def inset(self, t: float, r: float, b: float, l: float) -> "Box":
        return Box(self.x + l, self.y + t, max(0.0, self.w - l - r), max(0.0, self.h - t - b))

    @property
    def right(self) -> float:
        return self.x + self.w

    @property
    def bottom(self) -> float:
        return self.y + self.h


@dataclass
class Placed:
    node: Any
    box: Box
    data: dict = field(default_factory=dict)
    style: Optional[CSS.ComputedStyle] = None


def _fmt_number(v: float) -> Any:
    return int(v) if float(v).is_integer() else v


class Engine:
    def __init__(
        self,
        theme: Theme,
        base_dir: str | Path | None = None,
        slide_size: tuple[float, float] = (960, 540),
        stylesheet: CSS.Stylesheet | None = None,
    ):
        self.theme = theme
        self.base_dir = Path(base_dir or ".")
        self.slide_w, self.slide_h = slide_size
        self.stylesheet = stylesheet or CSS.Stylesheet()
        self.base_vars = self.stylesheet.merge_theme_vars(theme)
        self.placed: list[Placed] = []
        self.warnings: list[str] = []
        self._expanded: dict[int, tuple[Any, Any]] = {}
        self._cstyles: dict[int, CSS.ComputedStyle] = {}

    # ------------------------------------------------------------------ utils
    def warn(self, msg: str) -> None:
        if msg not in self.warnings:
            self.warnings.append(msg)

    def is_color(self, token: str) -> bool:
        try:
            self.theme.color(token)
            return True
        except ValueError:
            return False

    def paragraphs(self, text, markup: bool = True):
        return parse(text if text is not None else "", self.is_color, markup)

    def cstyle(self, node) -> CSS.ComputedStyle:
        return self._cstyles.get(id(node), CSS.ComputedStyle())

    def _resolve_css_tree(self, node, parent_el: CSS.ElementInfo | None, parent_cs: CSS.ComputedStyle | None,
                          base_vars: dict[str, str], index: int = 0, sibling_count: int = 1) -> None:
        tag = getattr(node, "type", "slide")
        cls_fn = getattr(node, "class_list", None)
        classes = frozenset(cls_fn()) if callable(cls_fn) else frozenset()
        el = CSS.ElementInfo(
            tag=tag,
            id=getattr(node, "id", None),
            classes=classes,
            index=index,
            sibling_count=sibling_count,
            parent=parent_el,
        )
        cs, local_vars = CSS.compute_node_style(el, self.stylesheet, base_vars, parent_cs, getattr(node, "style", None))

        # Explicit node attributes (outside defaults) override stylesheet rules
        fset = getattr(node, "model_fields_set", set())
        if "width" in fset and node.width is not None:
            cs.width = node.width
        if "height" in fset and node.height is not None:
            cs.height = node.height
        if "flex" in fset and node.flex is not None:
            cs.flex = node.flex
        if "align_self" in fset and node.align_self is not None:
            cs.align_self = node.align_self
        if "margin" in fset and node.margin is not None:
            cs.margin = spacing(node.margin)
        if "padding" in fset and getattr(node, "padding", None) is not None:
            cs.padding = spacing(node.padding)
        if "gap" in fset and getattr(node, "gap", None) is not None:
            cs.gap = to_pt(node.gap) if not isinstance(node.gap, str) or not node.gap.endswith("%") else node.gap
        if "align" in fset and getattr(node, "align", None) is not None:
            if tag in ("text", "bullets", "shape", "stat"):
                cs.text_align = node.align
            else:
                cs.align_items = node.align
        if "justify" in fset and getattr(node, "justify", None) is not None:
            cs.justify_content = node.justify
        if "fill" in fset and getattr(node, "fill", None) is not None:
            cs.background = None if node.fill in ("none", "transparent") else node.fill
        if "line" in fset and getattr(node, "line", None) is not None:
            cs.border_color = None if node.line in ("none", "transparent") else node.line
            if cs.border_width <= 0 and cs.border_color:
                cs.border_width = getattr(node, "line_width", None) or 0.75
        if "line_width" in fset and getattr(node, "line_width", None) is not None:
            cs.border_width = node.line_width
        if "radius" in fset and getattr(node, "radius", None) is not None:
            cs.border_radius = node.radius
        if "x" in fset and node.x is not None:
            cs.position = "absolute"
            cs.left = node.x
        if "y" in fset and node.y is not None:
            cs.position = "absolute"
            cs.top = node.y
        if "color" in fset and getattr(node, "color", None) is not None:
            cs.color = node.color
        if "size" in fset and getattr(node, "size", None) is not None:
            cs.font_size = node.size
        if "weight" in fset and getattr(node, "weight", None) is not None:
            cs.font_weight = node.weight
        if "font" in fset and getattr(node, "font", None) is not None:
            cs.font_family = node.font
        if "italic" in fset and getattr(node, "italic", None) is not None:
            cs.font_style = "italic" if node.italic else "normal"
        if "line_spacing" in fset and getattr(node, "line_spacing", None) is not None:
            cs.line_height = node.line_spacing
        if "valign" in fset and getattr(node, "valign", None) is not None:
            cs.vertical_align = node.valign

        self._cstyles[id(node)] = cs
        children = getattr(node, "children", None) or []
        for idx, ch in enumerate(children):
            self._resolve_css_tree(ch, el, cs, local_vars, idx, len(children))

    def _effective_ts(self, node, default_style: str | None = None, align: str = "left", valign: str = "top"):
        from .textlayout import TStyle

        cs = self.cstyle(node)
        style_name = getattr(node, "style", None) if isinstance(getattr(node, "style", None), str) and getattr(node, "style", None) in self.theme.styles else default_style
        base = self.theme.style(style_name)
        fset = getattr(node, "model_fields_set", set())
        return TStyle(
            size=getattr(node, "size", None) if "size" in fset and getattr(node, "size", None) is not None else (cs.font_size or base.size),
            weight=getattr(node, "weight", None) if "weight" in fset and getattr(node, "weight", None) is not None else (cs.font_weight or base.weight),
            font=getattr(node, "font", None) if "font" in fset and getattr(node, "font", None) is not None else (cs.font_family or base.font),
            color=getattr(node, "color", None) if "color" in fset and getattr(node, "color", None) is not None else (cs.color or base.color),
            italic=getattr(node, "italic", None) if "italic" in fset and getattr(node, "italic", None) is not None else ((cs.font_style == "italic") if cs.font_style else base.italic),
            align=getattr(node, "align", None) if "align" in fset and getattr(node, "align", None) is not None else (cs.text_align or align),
            valign=getattr(node, "valign", None) if "valign" in fset and getattr(node, "valign", None) is not None else (cs.vertical_align or valign),
            line_spacing=getattr(node, "line_spacing", None) if "line_spacing" in fset and getattr(node, "line_spacing", None) is not None else (cs.line_height or base.line_spacing),
            space_after=getattr(node, "space_after", None) if "space_after" in fset and getattr(node, "space_after", None) is not None else base.space_after,
        )

    def text_layout(self, node, width: float | None, default_style: str | None = None, text=None) -> TextLayout:
        ts = self._effective_ts(node, default_style)
        return layout_text(self.theme, ts, self.paragraphs(node.text if text is None else text, getattr(node, "markup", True)), width)

    def margins(self, node) -> tuple[float, float, float, float]:
        m = getattr(node, "margin", None)
        if m is not None:
            return spacing(m)
        cs = self._cstyles.get(id(node))
        if cs and cs.margin is not None:
            return cs.margin if isinstance(cs.margin, tuple) else spacing(cs.margin)
        return (0.0, 0.0, 0.0, 0.0)

    def padding(self, node, w: float | None = None, h: float | None = None) -> tuple[float, float, float, float]:
        p = getattr(node, "padding", None)
        if p is not None:
            return spacing(p, w, h)
        cs = self._cstyles.get(id(node))
        if cs and cs.padding is not None:
            return cs.padding if isinstance(cs.padding, tuple) else spacing(cs.padding, w, h)
        return (0.0, 0.0, 0.0, 0.0)

    def gap(self, node, ref: float | None = None) -> float:
        g = getattr(node, "gap", None)
        if g is not None:
            return to_pt(g, ref)
        cs = self._cstyles.get(id(node))
        if cs and cs.gap is not None:
            return to_pt(cs.gap, ref)
        return self.theme.gap

    def absolute(self, node) -> bool:
        if getattr(node, "x", None) is not None or getattr(node, "y", None) is not None:
            return True
        cs = self._cstyles.get(id(node))
        return bool(cs and cs.position == "absolute")

    @staticmethod
    def _len(value, ref):
        if value is None:
            return None
        if isinstance(value, str) and value.strip().endswith("%") and ref is None:
            return None
        return to_pt(value, ref)

    # -------------------------------------------------------------- expansion
    def expand(self, node):
        key = id(node)
        hit = self._expanded.get(key)
        if hit is not None:
            return hit[1]
        fn = getattr(self, f"_expand_{node.type}", None)
        out = fn(node) if fn else node
        if out is not node:
            for f in _NODE_FIELDS:
                if f == "style":
                    continue
                v = getattr(node, f)
                if v is not None:
                    object.__setattr__(out, f, v)
            if id(node) in self._cstyles:
                self._cstyles[id(out)] = self._cstyles[id(node)]
            out = self.expand(out)
        self._expanded[key] = (node, out)
        return out

    def _expand_box(self, n: S.Box):
        cs = self.cstyle(n)
        kw = dict(
            children=n.children,
            gap=n.gap if n.gap is not None else cs.gap,
            padding=n.padding,
            align=n.align if n.align is not None else cs.align_items,
            justify=n.justify if n.justify is not None else cs.justify_content,
            fill=n.fill,
            line=n.line,
            line_width=n.line_width,
            radius=n.radius,
        )
        if cs.display == "grid":
            return S.Grid(**kw, columns=n.columns, row_gap=n.row_gap or cs.row_gap, equal_rows=n.equal_rows)
        if cs.display == "stack":
            return S.Stack(**kw, halign=n.halign, valign=n.valign)
        if cs.display == "flex" and cs.flex_direction == "row":
            return S.Row(**kw)
        return S.Column(**kw)

    def _expand_stat(self, n: S.Stat):
        """Compile Stat into ONE native multi-paragraph/multi-run TextBox."""
        cs = self.cstyle(n)
        vs = self.theme.style(n.value_style)
        ls = self.theme.style(n.label_style)
        v_size = n.value_size or cs.font_size or vs.size
        v_weight = n.value_weight or vs.weight
        v_color = n.value_color or cs.color or vs.color
        l_size = n.label_size or ls.size
        l_color = n.label_color or cs.color or ls.color

        runs: list[Any] = [
            {"text": plain(n.value), "size": v_size, "weight": v_weight, "color": v_color}
        ]
        if n.label is not None:
            if n.layout == "inline":
                runs.append({"text": " ", "size": l_size, "weight": ls.weight, "color": l_color})
            else:
                runs.append("\n")
            runs.append({"text": plain(n.label), "size": l_size, "weight": ls.weight, "color": l_color})
        if n.detail is not None:
            runs.append("\n")
            runs.append({"text": plain(n.detail), "size": l_size, "weight": ls.weight, "color": l_color})

        return S.Text(
            runs,
            style=n.value_style,
            size=v_size,
            weight=v_weight,
            color=v_color,
            align=n.align,
            font=n.font or cs.font_family,
            space_after=n.gap if n.gap else None,
            wrap=(n.layout != "inline" or n.detail is not None),
            markup=False,
        )

    def _callout_body_runs(self, title, text, ts, bs, t_size: float, b_size: float, b_weight) -> list[Any]:
        body_runs: list[Any] = []
        if title is not None:
            body_runs.append({"text": plain(title), "size": t_size, "weight": ts.weight, "color": ts.color})
        if text is not None:
            if body_runs:
                body_runs.append("\n")
            for p_idx, para in enumerate(self.paragraphs(text, True)):
                if p_idx > 0:
                    body_runs.append("\n")
                for r in para:
                    d: dict[str, Any] = {"text": r.text, "size": r.size or b_size, "color": r.color or bs.color}
                    if r.bold is not None:
                        d["bold"] = r.bold
                    if r.weight or b_weight:
                        d["weight"] = r.weight or b_weight
                    if r.italic is not None:
                        d["italic"] = r.italic
                    body_runs.append(d)
        return body_runs

    def _measure_callout_value_width(self, values: list[Any], vs, v_size: float, font: str | None, gap: float) -> float:
        probe_ts = resolve_style(self.theme, S.Text(size=v_size, weight=vs.weight, font=font), None)
        max_w = 0.0
        for val in values:
            lay = layout_text(self.theme, probe_ts, self.paragraphs(plain(val), False), None)
            max_w = max(max_w, lay.width)
        return max(48.0, max_w * 1.04 + gap / 2.0 + 8.0)

    def _expand_callout(self, n: S.Callout):
        """Compile Callout into ONE native borderless 1x2 Table."""
        vs = self.theme.style(n.value_style)
        ts = self.theme.style(n.title_style)
        bs = self.theme.style(n.text_style)

        v_size = n.value_size or vs.size
        v_color = n.value_color or vs.color
        t_size = n.title_size or ts.size
        b_size = n.text_size or bs.size
        b_weight = n.text_weight or bs.weight

        body_runs = self._callout_body_runs(n.title, n.text, ts, bs, t_size, b_size, b_weight)
        val_runs = [{"text": plain(n.value), "size": v_size, "weight": vs.weight, "color": v_color}]
        vw = (
            to_pt(n.value_width)
            if n.value_width is not None
            else self._measure_callout_value_width([n.value], vs, v_size, n.font, n.gap)
        )
        return S.Table(
            columns=[
                S.TableColumn(header="", width=f"{vw}pt", align=n.value_align),
                S.TableColumn(header="", align="left"),
            ],
            rows=[[val_runs, body_runs]],
            borders="none",
            cell_padding=[2, 0, 2, 0],
            column_gap=n.gap,
            valign="middle",
            font=n.font,
            size=b_size,
            space_after=n.title_gap,
        )

    def _expand_callout_list(self, n: S.CalloutList):
        """Compile CalloutList into ONE native borderless N×2 Table."""
        vs = self.theme.style(n.value_style)
        ts = self.theme.style(n.title_style)
        bs = self.theme.style(n.text_style)

        v_size = n.value_size or vs.size
        default_v_color = n.value_color or vs.color
        t_size = n.title_size or ts.size
        b_size = n.text_size or bs.size
        b_weight = n.text_weight or bs.weight

        vw = (
            to_pt(n.value_width)
            if n.value_width is not None
            else self._measure_callout_value_width([it.value for it in n.items], vs, v_size, n.font, n.gap)
        )
        rows = []
        for it in n.items:
            v_color = it.value_color or default_v_color
            val_runs = [{"text": plain(it.value), "size": v_size, "weight": vs.weight, "color": v_color}]
            body_runs = self._callout_body_runs(it.title, it.text, ts, bs, t_size, b_size, b_weight)
            rows.append([val_runs, body_runs])

        vpad = n.row_gap / 2.0
        return S.Table(
            columns=[
                S.TableColumn(header="", width=f"{vw}pt", align=n.value_align),
                S.TableColumn(header="", align="left"),
            ],
            rows=rows,
            borders="none",
            cell_padding=[vpad, 0, vpad, 0],
            column_gap=n.gap,
            valign="middle",
            font=n.font,
            size=b_size,
            space_after=n.title_gap,
        )

    def _expand_legend(self, n: S.Legend):
        """Compile Legend into ONE native TextBox with colored marker runs."""
        cs = self.cstyle(n)
        size = n.size or cs.font_size or self.theme.style("label").size
        ms = n.marker_size or size * 1.1
        glyph = {"square": "■", "circle": "●", "line": "━"}.get(n.marker, "■")
        if n.direction == "column":
            sep = "\n"
        elif n.item_gap is not None:
            n_spaces = max(1, int(round(n.item_gap / max(1.0, size * 0.28))))
            sep = " " * n_spaces
        else:
            sep = "   "
        runs: list[Any] = []
        for idx, it in enumerate(n.items):
            if idx > 0:
                runs.append(sep)
            runs.append({"text": f"{glyph} ", "color": it.color, "size": ms})
            runs.append({"text": plain(it.label), "color": n.color or cs.color or "muted", "size": size})
        align = "center" if n.justify == "center" else ("right" if n.justify == "end" else "left")
        return S.Text(
            runs,
            size=size,
            color=n.color or cs.color or "muted",
            font=n.font or cs.font_family,
            align=align,
            line_spacing=n.line_spacing if n.direction == "column" else 1.0,
            wrap=False,
            markup=False,
        )

    def _stacked_bars_label_pos(self, n: S.StackedBars) -> str:
        if n.label_position != "auto":
            return n.label_position
        return "above" if (n.show_totals and any(r.total is not None for r in n.rows)) else "left"

    def _build_stacked_bars_chart(
        self,
        n: S.StackedBars,
        *,
        axes: bool,
        gap_width: int,
        plot_area: tuple[float, float, float, float] | None = None,
    ) -> S.Chart:
        kind = "stacked_bar_100" if n.normalize else "stacked_bar"
        categories = [plain(r.label) for r in n.rows]
        num_series = max([len(n.series)] + [len(r.values) for r in n.rows], default=0)
        series = []
        for i in range(num_series):
            s = n.series[i] if i < len(n.series) else S.BarSeries()
            vals = [float(r.values[i]) if i < len(r.values) else 0.0 for r in n.rows]
            series.append(S.ChartSeries(
                name=s.name or f"Series {i + 1}",
                values=vals,
                color=s.color or self.theme.series_color(i),
                show_values=s.show_values,
                label_color=s.label_color,
            ))
        pre, _, post = n.value_format.partition("{value}")
        number_format = None if (pre, post) == ("", "") else (f'"{pre}"' if pre else "") + "General" + (f'"{post}"' if post else "")
        ls = self.theme.style(n.label_style)
        return S.Chart(
            kind=kind,
            categories=categories,
            series=series,
            show_values=any(s.show_values for s in n.series) if n.series else True,
            number_format=number_format,
            legend="none",
            axes=axes,
            value_axis=False,
            reverse_categories=True,
            gridlines=False,
            font_size=n.label_size or ls.size,
            label_size=n.value_size or ls.size,
            label_color="white",
            text_color=n.label_color or "text",
            gap_width=gap_width,
            overlap=100,
            plot_area=plot_area,
            min_label_fraction=n.min_label_fraction,
        )

    def _expand_stacked_bars(self, n: S.StackedBars):
        """Compile StackedBars into native PowerPoint Chart (or shapes if mode='shapes')."""
        if n.mode == "shapes":
            return self._expand_stacked_bars_shapes(n)
        if self._stacked_bars_label_pos(n) == "above":
            # Handled directly in _m_stacked_bars / _a_stacked_bars using exact box geometry
            return n
        gap_w = n.gap_width if n.gap_width is not None else 45
        return self._build_stacked_bars_chart(n, axes=True, gap_width=gap_w)

    def _expand_stacked_bars_shapes(self, n: S.StackedBars):
        ls = self.theme.style(n.label_style)
        vsize = n.value_size or ls.size
        scale_max = n.max or max((sum(r.values) for r in n.rows), default=1.0)
        rows = []
        for r in n.rows:
            total = sum(r.values) or 1.0
            denom = total if n.normalize else scale_max
            segs = []
            for i, v in enumerate(r.values):
                if v is None or v <= 0:
                    continue
                s = n.series[i] if i < len(n.series) else S.BarSeries()
                color = s.color or self.theme.series_color(i)
                label = None
                if r.value_labels and i < len(r.value_labels):
                    label = r.value_labels[i]
                elif s.show_values:
                    label = n.value_format.format(value=_fmt_number(v))
                if label is not None and v / denom < n.min_label_fraction:
                    label = None
                segs.append(S.Shape("rect", fill=color, flex=v, text=label, color=s.label_color, size=vsize,
                                    align="center", valign="middle", padding=0, font=n.font))
            if not n.normalize and scale_max - total > 0:
                segs.append(S.Spacer(flex=scale_max - total))
            bar = S.Row(*segs, gap=0, height=n.bar_height, align="stretch")
            parts = []
            if r.label not in (None, "") or (n.show_totals and r.total is not None):
                head = [S.Text(r.label or "", style=n.label_style, size=n.label_size, color=n.label_color, font=n.font, wrap=False), S.Spacer()]
                if n.show_totals and r.total is not None:
                    head.append(S.Text(r.total, style=n.label_style, size=n.label_size, color=n.label_color, font=n.font, align="right", wrap=False))
                parts.append(S.Row(*head, gap=8, align="end"))
            parts.append(bar)
            rows.append(S.Column(*parts, gap=n.label_gap, align="stretch"))
        return S.Column(*rows, gap=n.row_gap, align="stretch", justify="space-between" if n.distribute else None)

    # ------------------------------------------------------------ measurement
    def measure(self, node, max_w: float | None, max_h: float | None, ref_w: float | None = None, ref_h: float | None = None) -> tuple[float, float]:
        node = self.expand(node)
        cs = self.cstyle(node)
        if cs.display == "none":
            return 0.0, 0.0
        ref_w = max_w if ref_w is None else ref_w
        ref_h = max_h if ref_h is None else ref_h
        fw = self._len(node.width if node.width is not None else cs.width, ref_w)
        fh = self._len(node.height if node.height is not None else cs.height, ref_h)
        if fw is not None and fh is not None:
            w, h = fw, fh
        else:
            mw = fw if fw is not None else max_w
            mh = fh if fh is not None else max_h
            w, h = getattr(self, f"_m_{node.type}")(node, mw, mh)
            w = fw if fw is not None else w
            h = fh if fh is not None else h
        min_w, max_wc = self._len(cs.min_width, ref_w), self._len(cs.max_width, ref_w)
        min_h, max_hc = self._len(cs.min_height, ref_h), self._len(cs.max_height, ref_h)
        if min_w is not None:
            w = max(w, min_w)
        if max_wc is not None:
            w = min(w, max_wc)
        if min_h is not None:
            h = max(h, min_h)
        if max_hc is not None:
            h = min(h, max_hc)
        return w, h

    def outer(self, node, max_w, max_h, ref_w=None, ref_h=None) -> tuple[float, float]:
        t, r, b, l = self.margins(node)
        w, h = self.measure(node, None if max_w is None else max_w - l - r, None if max_h is None else max_h - t - b, ref_w, ref_h)
        return w + l + r, h + t + b

    def _m_text(self, n, mw, mh):
        pt, pr, pb, pl = self.padding(n)
        inner = None if (mw is None or not n.wrap) else mw - pl - pr
        lay = self.text_layout(n, inner)
        w = lay.width * 1.01 + 1.0 + pl + pr
        if mw is not None and n.wrap:
            w = min(w, mw)
        return w, lay.height + pt + pb

    def _bullet_paras(self, n: S.Bullets):
        out = []  # (level, text)

        def walk(items, level):
            for it in items:
                if isinstance(it, str):
                    out.append((level, it))
                else:
                    out.append((level, it.text))
                    walk(it.children, level + 1)

        walk(n.items, 0)
        return out

    def bullet_layouts(self, n: S.Bullets, width: float | None):
        ts = resolve_style(self.theme, n, "body")
        res = []
        for level, text in self._bullet_paras(n):
            ind = n.indent * (level + (0 if n.marker == "none" else 1))
            res.append((level, text, layout_text(self.theme, ts, self.paragraphs(text, n.markup), width, indent=ind)))
        return ts, res

    def item_gap(self, n: S.Bullets, ts) -> float:
        return n.item_gap if n.item_gap is not None else ts.size * 0.5

    def _m_bullets(self, n, mw, mh):
        pt, pr, pb, pl = self.padding(n)
        ts, lays = self.bullet_layouts(n, None if mw is None else mw - pl - pr)
        h = sum(l.height for _, _, l in lays) + self.item_gap(n, ts) * max(0, len(lays) - 1)
        w = max((l.width for _, _, l in lays), default=0) * 1.01 + 1 + pl + pr
        if mw is not None:
            w = min(w, mw)
        return w, h + pt + pb

    def _m_shape(self, n, mw, mh):
        if n.shape == "line":
            return (mw or 0, n.line_width or 1)
        if n.text in (None, ""):
            return (0.0, 0.0)
        pt, pr, pb, pl = self.padding(n) if n.padding is not None else (4, 6, 4, 6)
        lay = self.text_layout(n, None if mw is None else mw - pl - pr)
        return lay.width * 1.01 + 1 + pl + pr, lay.height + pt + pb

    def image_size(self, n: S.Image) -> tuple[float, float]:
        from PIL import Image as PILImage

        with PILImage.open(self.resolve_path(n.src)) as im:
            return im.size[0] * 0.75, im.size[1] * 0.75

    def resolve_path(self, src: str) -> Path:
        p = Path(src).expanduser()
        return p if p.is_absolute() else self.base_dir / p

    def _m_image(self, n, mw, mh):
        iw, ih = self.image_size(n)
        if mw is None and mh is None:
            return iw, ih
        s = min(mw / iw if mw is not None else float("inf"), mh / ih if mh is not None else float("inf"))
        return iw * s, ih * s

    def _m_chart(self, n, mw, mh):
        w = mw if mw is not None else 320.0
        if n.kind in ("pie", "doughnut"):
            side = min(w, mh) if mh is not None else w
            return (w if mw is not None else side), side
        return w, (mh if mh is not None else w * 0.6)

    def _m_spacer(self, n, mw, mh):
        return 0.0, 0.0

    def _m_divider(self, n, mw, mh):
        return n.thickness, n.thickness

    # tables -------------------------------------------------------------
    def table_columns(self, n: S.Table) -> list[S.TableColumn]:
        cols = [S.TableColumn(header=c) if isinstance(c, str) else c for c in n.columns]
        ncols = max([len(cols)] + [len(r) for r in n.rows])
        while len(cols) < ncols:
            cols.append(S.TableColumn())
        return cols

    def table_widths(self, n: S.Table, W: float) -> list[float]:
        cols = self.table_columns(n)
        fixed, weights = {}, {}
        for i, c in enumerate(cols):
            if c.width is None:
                weights[i] = 1.0
            elif isinstance(c.width, (int, float)):
                weights[i] = float(c.width)
            elif str(c.width).endswith("%"):
                fixed[i] = to_pt(c.width, W)
            else:
                fixed[i] = to_pt(c.width)
        rest = max(0.0, W - sum(fixed.values()))
        tw = sum(weights.values()) or 1.0
        return [fixed[i] if i in fixed else rest * weights[i] / tw for i in range(len(cols))]

    def table_cell_style(self, n: S.Table, header: bool):
        return resolve_style(self.theme, S.Text(
            size=(n.header_size or n.size) if header else n.size,
            weight=n.header_weight if header else n.weight,
            color=n.header_color if header else n.color,
            font=n.font, line_spacing=n.line_spacing, space_after=n.space_after), "body")

    def table_row_heights(self, n: S.Table, widths: list[float]) -> list[float]:
        pt, pr, pb, pl = spacing(n.cell_padding)
        cols = self.table_columns(n)
        ncols = len(cols)
        cg = n.column_gap / 2.0
        heights = []
        all_rows = ([[c.header for c in cols]] if any(c.header not in ("", None) for c in cols) else []) + n.rows
        has_header = len(all_rows) > len(n.rows)
        for ri, row in enumerate(all_rows):
            ts = self.table_cell_style(n, has_header and ri == 0)
            h = 0.0
            for ci, cell in enumerate(row):
                cl = pl + (cg if ci > 0 else 0.0)
                cr = pr + (cg if ci < ncols - 1 else 0.0)
                lay = layout_text(self.theme, ts, self.paragraphs(cell), max(1.0, widths[ci] - cl - cr))
                h = max(h, lay.height)
            heights.append(h + pt + pb)
        return heights

    def _m_table(self, n, mw, mh):
        W = mw if mw is not None else 480.0
        return W, sum(self.table_row_heights(n, self.table_widths(n, W)))

    # donut / process ------------------------------------------------------
    def donut_legend(self, n: S.Donut):
        if not n.legend:
            return None
        labels = n.labels or [str(_fmt_number(v)) for v in n.values]
        colors = self.donut_colors(n)
        return self.expand(S.Legend(items=[S.LegendItem(label=l, color=c) for l, c in zip(labels, colors)],
                                    direction="column" if n.legend in ("left", "right") else "row",
                                    size=n.legend_size, font=n.font, color="text"))

    def donut_colors(self, n: S.Donut) -> list[str]:
        return [(n.colors[i] if n.colors and i < len(n.colors) else self.theme.series_color(i)) for i in range(len(n.values))]

    def _m_donut(self, n, mw, mh):
        leg = self.donut_legend(n)
        lw, lh = self.measure(leg, None, None) if leg else (0.0, 0.0)
        horizontal = n.legend in ("left", "right")
        g = n.legend_gap if leg else 0.0
        if horizontal:
            avail_w = None if mw is None else mw - lw - g
            side = min(x for x in (avail_w, mh, 10_000) if x is not None) if (avail_w or mh) else 160.0
            return lw + g + side, max(lh, side)
        avail_h = None if mh is None else mh - lh - g
        side = min(x for x in (mw, avail_h, 10_000) if x is not None) if (mw or avail_h) else 160.0
        return max(lw, side), lh + g + side

    def _m_stacked_bars(self, n: S.StackedBars, mw, mh):
        w = mw if mw is not None else 360.0
        h = mh if mh is not None else max(80.0, len(n.rows) * 44.0)
        return w, h

    def _m_process(self, n, mw, mh):
        W = mw if mw is not None else 600.0
        k = max(1, len(n.steps))
        ts = resolve_style(self.theme, S.Text(size=n.size, font=n.font), "body")
        h = 0.0
        for st in n.steps:
            lay = layout_text(self.theme, ts, self.paragraphs(st), W / k - 24)
            h = max(h, lay.height)
        return W, h + 16

    # containers -------------------------------------------------------------
    def _flow(self, n):
        out = []
        for c in n.children:
            ec = self.expand(c)
            if self.cstyle(ec).display == "none":
                continue
            if not self.absolute(ec):
                out.append(c)
        return out

    def _eff_flex(self, c, default_spacer: bool = False) -> float:
        if c.flex is not None:
            return c.flex
        cs = self.cstyle(c)
        if cs.flex is not None:
            return cs.flex
        return 1.0 if default_spacer else 0.0

    def _eff_len(self, c, attr: str, ref):
        v = getattr(c, attr, None)
        if v is None:
            v = getattr(self.cstyle(c), attr, None)
        return self._len(v, ref)

    def _row_solve(self, n, W, H, warn: bool = False):
        kids = [self.expand(c) for c in self._flow(n)]
        gap = self.gap(n, W)
        widths, flexes, kinds = [], [], []
        for c in kids:
            t, r, b, l = self.margins(c)
            fw = self._eff_len(c, "width", W)
            flex = self._eff_flex(c, default_spacer=(c.type == "spacer" and fw is None))
            if fw is not None:
                base, kind = fw, "fixed"
            elif flex and W is not None:
                base, kind = 0.0, "flex"
            else:
                base = self.measure(c, None if W is None else W - l - r, None if H is None else H - t - b, W, H)[0]
                kind = "flex" if flex else "auto"
            widths.append(base + l + r)
            flexes.append(flex)
            kinds.append(kind)
        free = 0.0
        if W is not None:
            free = W - sum(widths) - gap * max(0, len(kids) - 1)
            tf = sum(f for f, k in zip(flexes, kinds) if k == "flex")
            if free > 0.01 and tf > 0:
                for i, k in enumerate(kinds):
                    if k == "flex":
                        widths[i] += free * flexes[i] / tf
                free = 0.0
            elif free < -0.01:
                autos = [i for i, k in enumerate(kinds) if k == "auto"]
                tot = sum(widths[i] for i in autos)
                if tot > 0:
                    cut = min(-free, tot * 0.9)
                    for i in autos:
                        widths[i] -= cut * widths[i] / tot
                    free += cut
                if free < -0.5 and warn:
                    self.warn(f"Row{self._label(n)} overflows its width by {-free:.1f}pt")
        heights = []
        for c, w in zip(kids, widths):
            t, r, b, l = self.margins(c)
            fh = self._eff_len(c, "height", H)
            h = fh if fh is not None else self.measure(c, w - l - r, None if H is None else H - t - b, W, H)[1]
            heights.append(h + t + b)
        return kids, widths, heights, free, gap

    def _col_solve(self, n, W, H, warn: bool = False, measure_mode: bool = False):
        kids = [self.expand(c) for c in self._flow(n)]
        gap = self.gap(n, H)
        align = n.align or self.cstyle(n).align_items or "stretch"
        widths, heights, flexes, kinds = [], [], [], []
        for c in kids:
            t, r, b, l = self.margins(c)
            fw = self._eff_len(c, "width", W)
            a = c.align_self or self.cstyle(c).align_self or align
            if fw is not None:
                cw = fw
            elif a == "stretch" and W is not None and not measure_mode:
                cw = W - l - r
            else:
                cw = self.measure(c, None if W is None else W - l - r, None, W, H)[0]
            fh = self._eff_len(c, "height", H)
            flex = self._eff_flex(c, default_spacer=(c.type == "spacer" and fh is None))
            if fh is not None:
                base, kind = fh, "fixed"
            elif flex and H is not None:
                base, kind = 0.0, "flex"
            else:
                base = self.measure(c, cw, None if H is None else H - t - b, W, H)[1]
                kind = "flex" if flex else "auto"
            widths.append(cw + l + r)
            heights.append(base + t + b)
            flexes.append(flex)
            kinds.append(kind)
        free = 0.0
        if H is not None:
            free = H - sum(heights) - gap * max(0, len(kids) - 1)
            tf = sum(f for f, k in zip(flexes, kinds) if k == "flex")
            if free > 0.01 and tf > 0:
                for i, k in enumerate(kinds):
                    if k == "flex":
                        heights[i] += free * flexes[i] / tf
                free = 0.0
            elif free < -0.5 and warn:
                self.warn(f"Column{self._label(n)} overflows its height by {-free:.1f}pt")
        return kids, widths, heights, free, gap

    def _grid_cols(self, n, W):
        weights = [1.0] * n.columns if isinstance(n.columns, int) else list(n.columns)
        gap = self.gap(n, W)
        avail = W - gap * (len(weights) - 1)
        tw = sum(weights)
        return [avail * w / tw for w in weights], gap

    def _grid_solve(self, n, W, H):
        kids = [self.expand(c) for c in self._flow(n)]
        cols, gap = self._grid_cols(n, W)
        rgap = gap if n.row_gap is None else to_pt(n.row_gap, H)
        rows, cur, used = [], [], 0
        for c in kids:
            span = min(c.span or 1, len(cols))
            if used + span > len(cols):
                rows.append(cur)
                cur, used = [], 0
            cur.append((c, used, span))
            used += span
        if cur:
            rows.append(cur)
        cell_w = lambda start, span: sum(cols[start:start + span]) + gap * (span - 1)  # noqa: E731
        heights = []
        for row in rows:
            h = 0.0
            for c, start, span in row:
                h = max(h, self.outer(c, cell_w(start, span), None, W, H)[1])
            heights.append(h)
        if n.equal_rows and H is not None and rows:
            heights = [(H - rgap * (len(rows) - 1)) / len(rows)] * len(rows)
        return rows, cols, gap, rgap, heights, cell_w

    def _m_row(self, n, mw, mh):
        pt, pr, pb, pl = self.padding(n, mw, mh)
        W = None if mw is None else mw - pl - pr
        H = None if mh is None else mh - pt - pb
        kids, widths, heights, free, gap = self._row_solve(n, W, H)
        total = sum(widths) + gap * max(0, len(kids) - 1)
        has_flex = any((c.flex or c.type == "spacer") for c in kids)
        if W is not None and has_flex:
            total = W
        return total + pl + pr, (max(heights) if heights else 0.0) + pt + pb

    def _m_column(self, n, mw, mh):
        pt, pr, pb, pl = self.padding(n, mw, mh)
        W = None if mw is None else mw - pl - pr
        kids, widths, heights, free, gap = self._col_solve(n, W, None, measure_mode=True)
        w = max(widths) if widths else 0.0
        return w + pl + pr, sum(heights) + gap * max(0, len(kids) - 1) + pt + pb

    def _m_grid(self, n, mw, mh):
        pt, pr, pb, pl = self.padding(n, mw, mh)
        W = (mw if mw is not None else 600.0) - pl - pr
        H = None if mh is None else mh - pt - pb
        rows, cols, gap, rgap, heights, _ = self._grid_solve(n, W, H)
        return W + pl + pr, sum(heights) + rgap * max(0, len(rows) - 1) + pt + pb

    def _m_stack(self, n, mw, mh):
        pt, pr, pb, pl = self.padding(n, mw, mh)
        W = None if mw is None else mw - pl - pr
        H = None if mh is None else mh - pt - pb
        w = h = 0.0
        for c in self._flow(n):
            cw, ch = self.outer(c, W, H)
            w, h = max(w, cw), max(h, ch)
        return w + pl + pr, h + pt + pb

    @staticmethod
    def _label(n) -> str:
        return f" '{n.id}'" if getattr(n, "id", None) else ""

    # -------------------------------------------------------------- baselines
    def first_baseline(self, node, w: float) -> float | None:
        node = self.expand(node)
        if node.type == "text":
            pt, pr, pb, pl = self.padding(node)
            return pt + self.text_layout(node, w - pl - pr if node.wrap else None).first_baseline
        if node.type in ("column", "stack") and node.children:
            pt, *_ = self.padding(node)
            sub = self.first_baseline(node.children[0], w)
            return None if sub is None else pt + sub
        if node.type == "row" and node.children:
            pt, *_ = self.padding(node)
            kids, widths, *_ = self._row_solve(node, w, None)
            bls = [self.first_baseline(c, cw) for c, cw in zip(kids, widths)]
            bls = [b for b in bls if b is not None]
            return pt + max(bls) if bls else None
        return None

    # -------------------------------------------------------------- arrange
    def place(self, node, outer_box: Box):
        node = self.expand(node)
        t, r, b, l = self.margins(node)
        self.arrange(node, outer_box.inset(t, r, b, l))

    def place_absolute(self, node, content: Box):
        node = self.expand(node)
        cs = self.cstyle(node)
        if cs.display == "none":
            return
        left = node.x if node.x is not None else cs.left
        top = node.y if node.y is not None else cs.top
        x_off = to_pt(left or 0, content.w) if left is not None else 0.0
        y_off = to_pt(top or 0, content.h) if top is not None else 0.0
        w, h = self.measure(node, content.w - x_off, content.h - y_off, content.w, content.h)
        if left is None and cs.right is not None:
            x_off = content.w - w - to_pt(cs.right, content.w)
        if top is None and cs.bottom is not None:
            y_off = content.h - h - to_pt(cs.bottom, content.h)
        self.arrange(node, Box(content.x + x_off, content.y + y_off, w, h))

    def arrange(self, node, box: Box):
        node = self.expand(node)
        cs = self.cstyle(node)
        if cs.display == "none":
            return
        fn = getattr(self, f"_a_{node.type}", None)
        if fn is None:
            self.placed.append(Placed(node, box, style=cs))
        else:
            fn(node, box)
        if node.type not in ("spacer",):
            self._check_bounds(node, box)

    def _check_bounds(self, node, box: Box):
        eps = 0.5
        if box.x < -eps or box.y < -eps or box.right > self.slide_w + eps or box.bottom > self.slide_h + eps:
            self.warn(f"{node.type}{self._label(node)} extends outside the slide ({box.x:.0f},{box.y:.0f},{box.w:.0f}x{box.h:.0f})")

    def _background(self, n, box):
        cs = self.cstyle(n)
        has_bg = cs.background is not None or getattr(n, "fill", None)
        has_border = (cs.border_width > 0 and cs.border_color and cs.border_style != "none") or getattr(n, "line", None)
        has_shadow = cs.box_shadow is not None
        if has_bg or has_border or has_shadow:
            rad = getattr(n, "radius", None)
            if rad is None:
                rad = cs.border_radius
            fill_tok = getattr(n, "fill", None) or (cs.background if isinstance(cs.background, str) else None)
            line_tok = getattr(n, "line", None) or cs.border_color
            lw = getattr(n, "line_width", None) or (cs.border_width if cs.border_width > 0 else None)
            shp = S.Shape(
                "rounded" if rad else "rect",
                fill=fill_tok,
                line=line_tok,
                line_width=lw,
                radius=rad if rad else None,
            )
            self.placed.append(Placed(shp, box, style=cs))

    def _justify(self, mode, free, count):
        mode = mode or "start"
        if free <= 0 or count == 0:
            return 0.0, 0.0
        return {
            "start": (0.0, 0.0),
            "center": (free / 2, 0.0),
            "end": (free, 0.0),
            "space-between": (0.0, free / (count - 1) if count > 1 else 0.0),
            "space-around": (free / count / 2, free / count),
            "space-evenly": (free / (count + 1), free / (count + 1)),
        }[mode]

    def _a_row(self, n, box):
        self._background(n, box)
        pt, pr, pb, pl = self.padding(n, box.w, box.h)
        c = box.inset(pt, pr, pb, pl)
        kids, widths, heights, free, gap = self._row_solve(n, c.w, c.h, warn=True)
        off, extra = self._justify(n.justify or self.cstyle(n).justify_content, free, len(kids))
        align = n.align or self.cstyle(n).align_items or "stretch"
        baselines = {}
        if align == "baseline" or any((k.align_self or self.cstyle(k).align_self) == "baseline" for k in kids):
            for i, k in enumerate(kids):
                if (k.align_self or self.cstyle(k).align_self or align) == "baseline":
                    t, r, b, l = self.margins(k)
                    bl = self.first_baseline(k, widths[i] - l - r)
                    baselines[i] = (bl if bl is not None else heights[i] - t - b) + t
        max_bl = max(baselines.values(), default=0.0)
        x = c.x + off
        for i, (k, w, h) in enumerate(zip(kids, widths, heights)):
            a = k.align_self or self.cstyle(k).align_self or align
            fixed_h = self._eff_len(k, "height", c.h) is not None
            ch = h if (fixed_h or a != "stretch") else c.h
            if a == "center":
                y = c.y + (c.h - ch) / 2
            elif a == "end":
                y = c.y + c.h - ch
            elif a == "baseline":
                y = c.y + max_bl - baselines[i]
            else:
                y = c.y
            self.place(k, Box(x, y, w, ch))
            x += w + gap + extra
        for k in n.children:
            if self.absolute(self.expand(k)):
                self.place_absolute(k, c)

    def _a_column(self, n, box):
        self._background(n, box)
        pt, pr, pb, pl = self.padding(n, box.w, box.h)
        c = box.inset(pt, pr, pb, pl)
        kids, widths, heights, free, gap = self._col_solve(n, c.w, c.h, warn=True)
        off, extra = self._justify(n.justify or self.cstyle(n).justify_content, free, len(kids))
        align = n.align or self.cstyle(n).align_items or "stretch"
        y = c.y + off
        for k, w, h in zip(kids, widths, heights):
            a = k.align_self or self.cstyle(k).align_self or align
            if a == "center":
                x = c.x + (c.w - w) / 2
            elif a == "end":
                x = c.x + c.w - w
            else:
                x = c.x
            self.place(k, Box(x, y, w, h))
            y += h + gap + extra
        for k in n.children:
            if self.absolute(self.expand(k)):
                self.place_absolute(k, c)

    def _a_grid(self, n, box):
        self._background(n, box)
        pt, pr, pb, pl = self.padding(n, box.w, box.h)
        c = box.inset(pt, pr, pb, pl)
        rows, cols, gap, rgap, heights, cell_w = self._grid_solve(n, c.w, c.h)
        starts = [c.x + sum(cols[:i]) + gap * i for i in range(len(cols))]
        y = c.y
        align = n.align or "stretch"
        for row, rh in zip(rows, heights):
            for k, start, span in row:
                w = cell_w(start, span)
                a = k.align_self or align
                if a == "stretch" or self._len(k.height, c.h) is not None and a == "stretch":
                    self.place(k, Box(starts[start], y, w, rh))
                else:
                    _, h = self.outer(k, w, rh)
                    dy = {"start": 0, "center": (rh - h) / 2, "end": rh - h}.get(a, 0)
                    self.place(k, Box(starts[start], y + dy, w, h))
            y += rh + rgap
        for k in n.children:
            if self.absolute(self.expand(k)):
                self.place_absolute(k, c)

    def _a_stack(self, n, box):
        self._background(n, box)
        pt, pr, pb, pl = self.padding(n, box.w, box.h)
        c = box.inset(pt, pr, pb, pl)
        for k in n.children:
            k = self.expand(k)
            if self.absolute(k):
                self.place_absolute(k, c)
                continue
            w, h = self.outer(k, c.w, c.h, c.w, c.h)
            if n.halign == "stretch" and self._len(k.width, c.w) is None:
                w = c.w
            if n.valign == "stretch" and self._len(k.height, c.h) is None:
                h = c.h
            x = c.x + {"left": 0, "center": (c.w - w) / 2, "right": c.w - w}.get(n.halign, 0)
            y = c.y + {"top": 0, "middle": (c.h - h) / 2, "bottom": c.h - h}.get(n.valign, 0)
            self.place(k, Box(x, y, w, h))

    def _a_text(self, n, box):
        cs = self.cstyle(n)
        pt, pr, pb, pl = self.padding(n)
        lay = self.text_layout(n, box.w - pl - pr if n.wrap else None)
        data = {"layout": lay, "ts": self._effective_ts(n, None)}
        if n.autofit and lay.height > box.h - pt - pb + 0.5:
            ts = self._effective_ts(n, None)
            size = ts.size
            while size > 6:
                size -= 0.5
                probe = n.model_copy(update={"size": size})
                lay = self.text_layout(probe, box.w - pl - pr)
                if lay.height <= box.h - pt - pb:
                    break
            data = {"layout": lay, "size": size, "ts": self._effective_ts(probe, None)}
        elif lay.height > box.h - pt - pb + 1.0:
            snippet = plain(n.text)[:40].replace("\n", " ")
            self.warn(f"Text overflows its box by {lay.height - (box.h - pt - pb):.1f}pt: '{snippet}'")
        self.placed.append(Placed(n, box, data, style=cs))

    def _a_bullets(self, n, box):
        cs = self.cstyle(n)
        pt, pr, pb, pl = self.padding(n)
        ts, lays = self.bullet_layouts(n, box.w - pl - pr)
        h = sum(l.height for _, _, l in lays) + self.item_gap(n, ts) * max(0, len(lays) - 1)
        if h > box.h - pt - pb + 1.0:
            self.warn(f"Bullets overflow their box by {h - (box.h - pt - pb):.1f}pt")
        self.placed.append(Placed(n, box, {"ts": ts}, style=cs))

    def _a_shape(self, n, box):
        cs = self.cstyle(n)
        data = {}
        if n.text not in (None, ""):
            pt, pr, pb, pl = self.padding(n) if n.padding is not None else (4, 6, 4, 6)
            nat = self.text_layout(n, None)
            data["single_line"] = nat.width <= box.w - pl - pr + 0.5 and len(nat.lines) == 1
        self.placed.append(Placed(n, box, data, style=cs))

    def _a_divider(self, n, box):
        self.placed.append(Placed(n, box, style=self.cstyle(n)))

    def _a_stacked_bars(self, n: S.StackedBars, box: Box):
        """Render native BAR_STACKED_100 chart with exact c:manualLayout + above-bar label/total rows."""
        nrows = max(1, len(n.rows))
        gap_w = n.gap_width if n.gap_width is not None else 110
        probe_lbl = S.Text("Ag", style=n.label_style, size=n.label_size, color=n.label_color, font=n.font, wrap=False)
        _, label_h = self.measure(probe_lbl, None, None)

        # Reserve minimal top offset y0 so row 0's label + label_gap fits cleanly inside box
        need_above = label_h + n.label_gap
        gap_ratio = (gap_w / 100.0) / (1.0 + gap_w / 100.0)
        # Solve: box.h * y0 + (box.h * (1 - y0) / nrows) * (gap_ratio / 2) >= need_above
        slot_frac = gap_ratio / (2.0 * nrows)
        if box.h > 0:
            raw_y0 = (need_above / box.h - slot_frac) / max(1e-6, 1.0 - slot_frac)
            y0 = max(0.0, min(0.20, raw_y0))
        else:
            y0 = 0.0
        ph = max(0.1, 1.0 - y0)

        chart = self._build_stacked_bars_chart(n, axes=False, gap_width=gap_w, plot_area=(0.0, y0, 1.0, ph))
        self.placed.append(Placed(chart, box, style=self.cstyle(n)))

        plot_top = box.y + box.h * y0
        plot_h = box.h * ph
        slot_h = plot_h / nrows
        bar_h = slot_h / (1.0 + gap_w / 100.0)

        for i, r in enumerate(n.rows):
            bar_top = plot_top + i * slot_h + (slot_h - bar_h) / 2.0
            lbl_y = max(box.y, bar_top - label_h - n.label_gap)
            if r.label not in (None, ""):
                lt = S.Text(
                    r.label,
                    style=n.label_style,
                    size=n.label_size,
                    color=n.label_color,
                    font=n.font,
                    align="left",
                    wrap=False,
                )
                lw, lh = self.measure(lt, box.w, label_h)
                self.arrange(lt, Box(box.x, lbl_y, min(lw, box.w), lh))
            if n.show_totals and r.total is not None:
                rt = S.Text(
                    r.total,
                    style=n.label_style,
                    size=n.label_size,
                    color=n.label_color,
                    font=n.font,
                    align="right",
                    wrap=False,
                )
                rw, rh = self.measure(rt, box.w, label_h)
                rw = min(rw, box.w)
                self.arrange(rt, Box(box.right - rw, lbl_y, rw, rh))

    def _a_donut(self, n, box):
        leg = self.donut_legend(n)
        lw, lh = self.measure(leg, None, None) if leg else (0.0, 0.0)
        g = n.legend_gap if leg else 0.0
        if n.legend in ("left", "right"):
            side = max(0.0, min(box.w - lw - g, box.h))
            total = lw + g + side
            if n.legend_align == "start":
                x0 = box.x
            elif n.legend_align == "end":
                x0 = box.right - total
            else:
                x0 = box.x + (box.w - total) / 2
            if n.legend == "left":
                lx, sx = x0, x0 + lw + g
            else:
                sx, lx = x0, x0 + side + g
            sy = box.y + (box.h - side) / 2
            self.arrange(leg, Box(lx, box.y + (box.h - lh) / 2, lw, lh))
        elif n.legend in ("top", "bottom"):
            side = max(0.0, min(box.w, box.h - lh - g))
            sx = box.x + (box.w - side) / 2
            if n.legend == "top":
                ly, sy = box.y, box.y + lh + g
            else:
                sy, ly = box.y, box.y + side + g
            self.arrange(leg, Box(box.x + (box.w - lw) / 2, ly, lw, lh))
        else:
            side = min(box.w, box.h)
            sx, sy = box.x + (box.w - side) / 2, box.y + (box.h - side) / 2
        fmt = n.value_format
        pre, _, post = fmt.partition("{value}")
        number_format = None if (pre, post) == ("", "") else (f'"{pre}"' if pre else "") + "General" + (f'"{post}"' if post else "")
        chart = S.Chart(
            kind="doughnut",
            categories=n.labels or [str(i + 1) for i in range(len(n.values))],
            series=[S.ChartSeries(values=n.values, point_colors=self.donut_colors(n))],
            show_values=n.show_values,
            hole=n.hole,
            first_angle=n.first_angle,
            label_size=n.label_size,
            label_color=n.label_color,
            number_format=number_format,
            font_size=n.label_size,
            plot_area=(0.02, 0.02, 0.96, 0.96),
        )
        self.placed.append(Placed(chart, Box(sx, sy, side, side), style=self.cstyle(n)))
        if n.center is not None or n.center_label is not None:
            hole_d = side * 0.96 * (n.hole / 100.0)
            # Cap inscribed box so center text stays clear of the ring in both PowerPoint and LibreOffice
            inner = min(hole_d * 0.65, side * 0.44)
            c_size = n.center_size
            cl_size = n.center_label_size

            def _make_center(cs: float, cls: float):
                runs: list[Any] = []
                if n.center is not None:
                    runs.append({"text": plain(n.center), "size": cs, "color": n.center_color, "weight": n.center_weight})
                if n.center_label is not None:
                    if runs:
                        runs.append("\n")
                    runs.append({"text": plain(n.center_label), "size": cls, "color": n.center_label_color})
                return S.Text(
                    runs,
                    size=cs,
                    color=n.center_color,
                    weight=n.center_weight,
                    align="center",
                    valign="middle",
                    font=n.font,
                    line_spacing=0.95,
                    space_after=n.center_gap if n.center_gap else None,
                    markup=False,
                )

            txt = _make_center(c_size, cl_size)
            for _ in range(8):
                cw, ch = self.measure(txt, inner, None)
                if cw <= inner + 0.5 and ch <= inner + 0.5:
                    break
                scale = min(inner / max(cw, 1.0), inner / max(ch, 1.0), 0.92)
                c_size = max(6.0, c_size * scale)
                cl_size = max(5.0, cl_size * scale)
                txt = _make_center(c_size, cl_size)
            self.arrange(txt, Box(sx + (side - inner) / 2, sy + (side - inner) / 2, inner, inner))

    def _a_process(self, n, box):
        k = max(1, len(n.steps))
        d = min(box.h * 0.3, box.w / k * 0.25)
        gap = 3.0
        step_w = (box.w + (k - 1) * (d - gap)) / k
        for i, st in enumerate(n.steps):
            x = box.x + i * (step_w - d + gap)
            kind = "pentagon" if i == 0 else "chevron"
            shp = S.Shape(kind, fill=n.fill, line=n.line, line_width=n.line_width, text=st, color=n.color,
                          size=n.size, font=n.font, align="center", valign="middle",
                          padding=[4, d * 0.7, 4, (d * 0.9 if i else 6)])
            self.placed.append(Placed(shp, Box(x, box.y, step_w, box.h), {"adj": d / box.h if box.h else 0.3}))

    # -------------------------------------------------------------- entry
    def layout_slide(self, slide: S.Slide) -> list[Placed]:
        self._resolve_css_tree(slide, None, None, self.base_vars)
        slide_cs = self.cstyle(slide)
        pad = slide.padding if slide.padding is not None else (slide_cs.padding if slide_cs.padding is not None else self.theme.margin)
        root_cls = {"column": S.Column, "row": S.Row, "grid": S.Grid, "stack": S.Stack}[slide.layout]
        kw = dict(
            children=slide.children,
            padding=pad,
            gap=slide.gap if slide.gap is not None else slide_cs.gap,
            align=slide.align if slide.align is not None else slide_cs.align_items,
            justify=slide.justify if slide.justify is not None else slide_cs.justify_content,
        )
        if slide.layout == "grid":
            kw["columns"] = slide.columns
        root = root_cls(**kw)
        self._cstyles[id(root)] = CSS.ComputedStyle(
            color=slide_cs.color,
            font_family=slide_cs.font_family,
            font_size=slide_cs.font_size,
            font_weight=slide_cs.font_weight,
            font_style=slide_cs.font_style,
            line_height=slide_cs.line_height,
            text_align=slide_cs.text_align,
        )
        self.placed = []
        self.arrange(root, Box(0, 0, self.slide_w, self.slide_h))
        self.placed.sort(key=lambda p: p.style.z_index if p.style else 0)
        return self.placed
