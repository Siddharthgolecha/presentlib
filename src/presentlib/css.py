"""CSS-like stylesheet parser, variable resolver, and cascade engine for presentlib."""

from __future__ import annotations

import re
from dataclasses import dataclass, field, replace
from typing import Any, Optional

from .theme import Theme, Weight
from .units import spacing, to_pt

_COMMENT_RE = re.compile(r"/\*.*?\*/", re.DOTALL)
_VAR_RE = re.compile(r"var\(\s*(--[A-Za-z0-9_-]+)\s*(?:,\s*([^)]+))?\)")
_LINEAR_GRAD_RE = re.compile(r"^linear-gradient\(\s*(.+)\s*\)$", re.IGNORECASE)
_ROTATE_RE = re.compile(r"rotate\(\s*(-?\d+(?:\.\d+)?)\s*(deg|rad)?\s*\)", re.IGNORECASE)
_RGBA_RE = re.compile(
    r"rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*(\d+(?:\.\d+)?))?\s*\)",
    re.IGNORECASE,
)

INHERITED_PROPS = frozenset({
    "color",
    "font-family",
    "font",
    "font-size",
    "size",
    "font-weight",
    "weight",
    "font-style",
    "italic",
    "line-height",
    "line-spacing",
    "text-align",
    "align-text",
})


@dataclass(frozen=True)
class GradientStop:
    color: str
    pos: float  # 0.0 - 1.0


@dataclass(frozen=True)
class Gradient:
    angle: float  # CSS degrees (0 = to top, 90 = to right, 180 = to bottom)
    stops: tuple[GradientStop, ...]


@dataclass(frozen=True)
class Shadow:
    x: float = 0.0
    y: float = 4.0
    blur: float = 8.0
    color: str = "#000000"
    alpha: float = 0.15


@dataclass
class ComputedStyle:
    # Layout
    display: str = "block"  # flex | grid | stack | block | none
    flex_direction: str = "column"  # row | column
    flex_wrap: str = "nowrap"  # nowrap | wrap
    flex: Optional[float] = None
    align_items: Optional[str] = None
    justify_content: Optional[str] = None
    align_self: Optional[str] = None
    gap: Optional[float] = None
    row_gap: Optional[float] = None
    column_gap: Optional[float] = None

    # Box model
    width: Any = None
    height: Any = None
    min_width: Any = None
    max_width: Any = None
    min_height: Any = None
    max_height: Any = None
    padding: Any = None
    margin: Any = None
    position: str = "relative"  # relative | absolute
    top: Any = None
    right: Any = None
    bottom: Any = None
    left: Any = None
    z_index: int = 0

    # Visual (native OOXML)
    background: Any = None  # str (token/hex) | Gradient | None
    border_width: float = 0.0
    border_color: Optional[str] = None
    border_style: str = "solid"  # solid | dashed | dotted | none
    border_radius: float = 0.0
    box_shadow: Optional[Shadow] = None
    opacity: float = 1.0
    rotate: float = 0.0

    # Inherited typography
    color: Optional[str] = None
    font_family: Optional[str] = None
    font_size: Optional[float] = None
    font_weight: Optional[Weight] = None
    font_style: Optional[str] = None  # normal | italic
    line_height: Optional[float] = None
    text_align: Optional[str] = None
    vertical_align: Optional[str] = None


# ---------------------------------------------------------------------------
# Selector AST & matching
# ---------------------------------------------------------------------------
@dataclass(frozen=True)
class SimpleSelector:
    tag: Optional[str] = None
    id: Optional[str] = None
    classes: tuple[str, ...] = ()
    pseudos: tuple[str, ...] = ()

    @property
    def specificity(self) -> tuple[int, int, int]:
        return (
            1 if self.id else 0,
            len(self.classes) + len(self.pseudos),
            1 if (self.tag and self.tag != "*") else 0,
        )


@dataclass(frozen=True)
class SelectorPart:
    combinator: Optional[str]  # None (first), ' ' (descendant), '>' (child)
    simple: SimpleSelector


@dataclass(frozen=True)
class Selector:
    parts: tuple[SelectorPart, ...]
    is_root: bool = False

    @property
    def specificity(self) -> tuple[int, int, int]:
        a = sum(p.simple.specificity[0] for p in self.parts)
        b = sum(p.simple.specificity[1] for p in self.parts)
        c = sum(p.simple.specificity[2] for p in self.parts)
        return (a, b, c)


@dataclass
class Rule:
    selector: Selector
    declarations: dict[str, Any]
    order: int = 0


def _parse_simple(tok: str) -> SimpleSelector:
    tag = None
    node_id = None
    classes: list[str] = []
    pseudos: list[str] = []

    # Split out :pseudo(...) first
    m_pseudo = re.findall(r":[A-Za-z0-9_-]+(?:\([^)]*\))?", tok)
    base = re.sub(r":[A-Za-z0-9_-]+(?:\([^)]*\))?", "", tok)
    for p in m_pseudo:
        pseudos.append(p.lower())

    # Parse tag, #id, .class
    i = 0
    if base and base[0] not in ".#":
        m = re.match(r"^(\*|[A-Za-z0-9_-]+)", base)
        if m:
            tag = m.group(1).lower()
            i = m.end()
    while i < len(base):
        ch = base[i]
        m = re.match(r"^[.#]([A-Za-z0-9_-]+)", base[i:])
        if not m:
            break
        if ch == "#":
            node_id = m.group(1)
        else:
            classes.append(m.group(1))
        i += m.end()

    return SimpleSelector(tag=tag, id=node_id, classes=tuple(classes), pseudos=tuple(pseudos))


def parse_selector(sel_str: str) -> Selector:
    s = sel_str.strip()
    if s == ":root":
        return Selector(parts=(), is_root=True)
    # Normalize spaces around '>'
    s = re.sub(r"\s*>\s*", " > ", s)
    tokens = s.split()
    parts: list[SelectorPart] = []
    comb: Optional[str] = None
    for tok in tokens:
        if tok == ">":
            comb = ">"
            continue
        parts.append(SelectorPart(combinator=comb if parts else None, simple=_parse_simple(tok)))
        comb = " "
    return Selector(parts=tuple(parts), is_root=False)


@dataclass
class ElementInfo:
    tag: str
    id: Optional[str]
    classes: frozenset[str]
    index: int  # 0-based among flow/all siblings
    sibling_count: int
    parent: Optional["ElementInfo"] = None


def _match_pseudo(pseudo: str, el: ElementInfo) -> bool:
    if pseudo == ":first-child":
        return el.index == 0
    if pseudo == ":last-child":
        return el.index == el.sibling_count - 1
    if pseudo.startswith(":nth-child(") and pseudo.endswith(")"):
        arg = pseudo[11:-1].strip()
        n1 = el.index + 1
        if arg == "odd":
            return n1 % 2 == 1
        if arg == "even":
            return n1 % 2 == 0
        if arg.isdigit():
            return n1 == int(arg)
        m = re.match(r"^(\d*)n(?:\+(\d+))?$", arg)
        if m:
            step = int(m.group(1)) if m.group(1) else 1
            off = int(m.group(2)) if m.group(2) else 0
            return step > 0 and (n1 - off) >= 0 and (n1 - off) % step == 0
    return False


def _match_simple(simple: SimpleSelector, el: ElementInfo) -> bool:
    if simple.tag and simple.tag != "*" and simple.tag != el.tag:
        return False
    if simple.id and simple.id != el.id:
        return False
    for cls in simple.classes:
        if cls not in el.classes:
            return False
    for p in simple.pseudos:
        if not _match_pseudo(p, el):
            return False
    return True


def matches_selector(sel: Selector, el: ElementInfo) -> bool:
    if sel.is_root or not sel.parts:
        return False
    # Match right-to-left
    idx = len(sel.parts) - 1
    if not _match_simple(sel.parts[idx].simple, el):
        return False
    cur_el: Optional[ElementInfo] = el
    while idx > 0:
        comb = sel.parts[idx].combinator
        target = sel.parts[idx - 1].simple
        if comb == ">":
            cur_el = cur_el.parent if cur_el else None
            if cur_el is None or not _match_simple(target, cur_el):
                return False
        else:  # descendant ' '
            p = cur_el.parent if cur_el else None
            while p is not None and not _match_simple(target, p):
                p = p.parent
            if p is None:
                return False
            cur_el = p
        idx -= 1
    return True


# ---------------------------------------------------------------------------
# Stylesheet parsing (CSS text + dict)
# ---------------------------------------------------------------------------
def parse_declarations(block: str) -> dict[str, Any]:
    decls: dict[str, Any] = {}
    for raw in _split_top_level(block, ";"):
        raw = raw.strip()
        if not raw or ":" not in raw:
            continue
        k, v = raw.split(":", 1)
        decls[k.strip().lower()] = v.strip()
    return decls


def _split_top_level(text: str, sep: str) -> list[str]:
    out: list[str] = []
    buf: list[str] = []
    depth = 0
    quote: Optional[str] = None
    for ch in text:
        if quote:
            buf.append(ch)
            if ch == quote:
                quote = None
            continue
        if ch in ("'", '"'):
            quote = ch
            buf.append(ch)
        elif ch == "(":
            depth += 1
            buf.append(ch)
        elif ch == ")":
            depth = max(0, depth - 1)
            buf.append(ch)
        elif ch == sep and depth == 0:
            out.append("".join(buf))
            buf.clear()
        else:
            buf.append(ch)
    if buf:
        out.append("".join(buf))
    return out


class Stylesheet:
    def __init__(self) -> None:
        self.variables: dict[str, str] = {}
        self.rules: list[Rule] = []
        self._order = 0

    def add_css(self, css_text: str) -> None:
        cleaned = _COMMENT_RE.sub("", css_text)
        # Parse selector { ... } blocks
        i = 0
        n = len(cleaned)
        while i < n:
            brace = cleaned.find("{", i)
            if brace < 0:
                break
            sel_group = cleaned[i:brace].strip()
            depth = 1
            j = brace + 1
            while j < n and depth > 0:
                if cleaned[j] == "{":
                    depth += 1
                elif cleaned[j] == "}":
                    depth -= 1
                j += 1
            body = cleaned[brace + 1 : j - 1].strip()
            i = j
            if not sel_group:
                continue
            decls = parse_declarations(body)
            for sel_str in _split_top_level(sel_group, ","):
                sel_str = sel_str.strip()
                if not sel_str:
                    continue
                sel = parse_selector(sel_str)
                if sel.is_root:
                    for k, v in decls.items():
                        if k.startswith("--"):
                            self.variables[k] = str(v)
                else:
                    self._order += 1
                    self.rules.append(Rule(selector=sel, declarations=decls, order=self._order))

    def add_dict(self, styles_dict: dict[str, dict[str, Any]]) -> None:
        for sel_group, decls in styles_dict.items():
            norm = {k.strip().lower(): v for k, v in decls.items()}
            for sel_str in _split_top_level(sel_group, ","):
                sel_str = sel_str.strip()
                if not sel_str:
                    continue
                sel = parse_selector(sel_str)
                if sel.is_root:
                    for k, v in norm.items():
                        if k.startswith("--"):
                            self.variables[k] = str(v)
                else:
                    self._order += 1
                    self.rules.append(Rule(selector=sel, declarations=norm, order=self._order))

    def merge_theme_vars(self, theme: Theme) -> dict[str, str]:
        base = {f"--{k}": v for k, v in theme.colors.items()}
        base["--margin"] = f"{theme.margin}pt"
        base["--gap"] = f"{theme.gap}pt"
        base["--heading-font"] = theme.heading_font
        base["--body-font"] = theme.body_font
        base.update(self.variables)
        return base


# ---------------------------------------------------------------------------
# Value resolution
# ---------------------------------------------------------------------------
def resolve_vars(val: Any, variables: dict[str, str]) -> Any:
    if not isinstance(val, str):
        return val
    for _ in range(8):
        if "var(" not in val:
            break
        def _sub(m: re.Match) -> str:
            name = m.group(1)
            fallback = m.group(2)
            if name in variables:
                return variables[name]
            return fallback.strip() if fallback is not None else m.group(0)
        new_val = _VAR_RE.sub(_sub, val)
        if new_val == val:
            break
        val = new_val
    return val


def _parse_color_alpha(raw: str) -> tuple[str, float]:
    raw = raw.strip()
    m = _RGBA_RE.match(raw)
    if m:
        r, g, b = int(m.group(1)), int(m.group(2)), int(m.group(3))
        a = float(m.group(4)) if m.group(4) is not None else 1.0
        return f"#{r:02X}{g:02X}{b:02X}", max(0.0, min(1.0, a))
    if raw.startswith("#") and len(raw) == 9:
        # #RRGGBBAA
        a = int(raw[7:9], 16) / 255.0
        return raw[:7].upper(), a
    return raw, 1.0


def _parse_gradient(raw: str) -> Optional[Gradient]:
    m = _LINEAR_GRAD_RE.match(raw.strip())
    if not m:
        return None
    parts = [p.strip() for p in _split_top_level(m.group(1), ",")]
    if len(parts) < 2:
        return None
    angle = 180.0
    start_idx = 0
    first = parts[0].lower()
    if first.endswith("deg"):
        angle = float(first[:-3])
        start_idx = 1
    elif first.startswith("to "):
        dir_map = {
            "to top": 0.0,
            "to right": 90.0,
            "to bottom": 180.0,
            "to left": 270.0,
            "to top right": 45.0,
            "to bottom right": 135.0,
            "to bottom left": 225.0,
            "to top left": 315.0,
        }
        angle = dir_map.get(first, 180.0)
        start_idx = 1
    stop_parts = parts[start_idx:]
    if len(stop_parts) < 2:
        return None
    stops: list[GradientStop] = []
    for idx, sp in enumerate(stop_parts):
        toks = _split_top_level(sp, " ")
        toks = [t for t in toks if t]
        col = toks[0]
        if len(toks) > 1 and toks[-1].endswith("%"):
            pos = float(toks[-1][:-1]) / 100.0
        else:
            pos = idx / (len(stop_parts) - 1)
        stops.append(GradientStop(color=col, pos=max(0.0, min(1.0, pos))))
    return Gradient(angle=angle, stops=tuple(stops))


def _parse_border(raw: Any) -> tuple[float, str, Optional[str]]:
    if raw is None or str(raw).strip().lower() in ("none", "0", "0pt"):
        return 0.0, "none", None
    parts = [p.strip() for p in _split_top_level(str(raw), " ") if p.strip()]
    width = 1.0
    style = "solid"
    color: Optional[str] = "border"
    for p in parts:
        pl = p.lower()
        if pl in ("solid", "dashed", "dotted", "none"):
            style = pl
        elif re.match(r"^-?\d+(?:\.\d+)?(pt|px|in|cm|mm)?$", pl):
            width = to_pt(pl) or 0.0
        else:
            color = p
    if style == "none" or width <= 0:
        return 0.0, "none", None
    return width, style, color


def _parse_shadow(raw: Any) -> Optional[Shadow]:
    if raw is None or str(raw).strip().lower() == "none":
        return None
    parts = [p.strip() for p in _split_top_level(str(raw), " ") if p.strip()]
    nums: list[float] = []
    col = "#000000"
    alpha = 0.18
    for p in parts:
        if re.match(r"^-?\d+(?:\.\d+)?(pt|px|in|cm|mm)?$", p.lower()):
            nums.append(to_pt(p) or 0.0)
        else:
            col, alpha = _parse_color_alpha(p)
    x = nums[0] if len(nums) > 0 else 0.0
    y = nums[1] if len(nums) > 1 else 4.0
    blur = nums[2] if len(nums) > 2 else 8.0
    return Shadow(x=x, y=y, blur=blur, color=col, alpha=alpha)


def _parse_spacing_val(val: Any) -> Any:
    if isinstance(val, str):
        parts = [p.strip() for p in val.split() if p.strip()]
        if len(parts) == 1:
            return parts[0]
        return parts
    return val


def _apply_declaration(cs: ComputedStyle, key: str, raw_val: Any, variables: dict[str, str]) -> None:
    val = resolve_vars(raw_val, variables)
    if key.startswith("--"):
        variables[key] = str(val)
        return

    k = key.lower()
    if k == "display":
        cs.display = str(val).lower()
    elif k == "flex-direction":
        cs.flex_direction = str(val).lower()
    elif k == "flex-wrap":
        cs.flex_wrap = str(val).lower()
    elif k == "flex":
        cs.flex = float(val) if val not in (None, "none") else None
    elif k in ("align-items", "align"):
        cs.align_items = str(val).lower()
    elif k in ("justify-content", "justify"):
        cs.justify_content = str(val).lower()
    elif k in ("align-self",):
        cs.align_self = str(val).lower()
    elif k == "gap":
        cs.gap = to_pt(val) if not isinstance(val, str) or not val.endswith("%") else val
    elif k == "row-gap":
        cs.row_gap = to_pt(val) if not isinstance(val, str) or not val.endswith("%") else val
    elif k == "column-gap":
        cs.column_gap = to_pt(val) if not isinstance(val, str) or not val.endswith("%") else val
    elif k == "width":
        cs.width = val
    elif k == "height":
        cs.height = val
    elif k == "min-width":
        cs.min_width = val
    elif k == "max-width":
        cs.max_width = val
    elif k == "min-height":
        cs.min_height = val
    elif k == "max-height":
        cs.max_height = val
    elif k == "padding":
        cs.padding = spacing(_parse_spacing_val(val))
    elif k == "margin":
        cs.margin = spacing(_parse_spacing_val(val))
    elif k == "position":
        cs.position = str(val).lower()
    elif k in ("top", "y"):
        cs.top = val
    elif k == "right":
        cs.right = val
    elif k == "bottom":
        cs.bottom = val
    elif k in ("left", "x"):
        cs.left = val
    elif k == "z-index":
        cs.z_index = int(float(val))
    elif k in ("background", "background-color", "fill"):
        s = str(val).strip()
        if s.lower() in ("none", "transparent"):
            cs.background = None
        else:
            grad = _parse_gradient(s)
            cs.background = grad if grad is not None else s
    elif k == "border":
        w, st, col = _parse_border(val)
        cs.border_width = w
        cs.border_style = st
        cs.border_color = col
    elif k == "border-width":
        cs.border_width = to_pt(val) or 0.0
    elif k == "border-color":
        cs.border_color = None if str(val).lower() in ("none", "transparent") else str(val)
    elif k == "border-style":
        cs.border_style = str(val).lower()
    elif k in ("border-radius", "radius"):
        cs.border_radius = to_pt(val) or 0.0
    elif k == "box-shadow":
        cs.box_shadow = _parse_shadow(val)
    elif k == "opacity":
        cs.opacity = max(0.0, min(1.0, float(val)))
    elif k == "transform":
        m = _ROTATE_RE.search(str(val))
        if m:
            deg = float(m.group(1))
            if (m.group(2) or "deg").lower() == "rad":
                import math
                deg = math.degrees(deg)
            cs.rotate = deg
    elif k == "color":
        cs.color = str(val)
    elif k in ("font-family", "font"):
        cs.font_family = str(val).strip("'\"")
    elif k in ("font-size", "size"):
        cs.font_size = to_pt(val)
    elif k in ("font-weight", "weight"):
        v = str(val).lower()
        if v == "700":
            v = "bold"
        elif v == "600":
            v = "semibold"
        elif v == "500":
            v = "medium"
        elif v == "400":
            v = "regular"
        elif v == "300":
            v = "light"
        elif v == "100":
            v = "thin"
        cs.font_weight = v  # type: ignore[assignment]
    elif k == "font-style":
        cs.font_style = str(val).lower()
    elif k == "italic":
        cs.font_style = "italic" if str(val).lower() in ("true", "1", "italic") else "normal"
    elif k in ("line-height", "line-spacing"):
        cs.line_height = float(val)
    elif k in ("text-align", "align-text"):
        cs.text_align = str(val).lower()
    elif k in ("vertical-align", "valign"):
        cs.vertical_align = str(val).lower()


def compute_node_style(
    el: ElementInfo,
    stylesheet: Stylesheet,
    base_vars: dict[str, str],
    parent_style: Optional[ComputedStyle],
    inline_style: Optional[str | dict[str, Any]] = None,
) -> tuple[ComputedStyle, dict[str, str]]:
    """Compute the final CSS ComputedStyle for an element."""
    cs = ComputedStyle()
    # 1. Inherit typography from parent
    if parent_style is not None:
        cs.color = parent_style.color
        cs.font_family = parent_style.font_family
        cs.font_size = parent_style.font_size
        cs.font_weight = parent_style.font_weight
        cs.font_style = parent_style.font_style
        cs.line_height = parent_style.line_height
        cs.text_align = parent_style.text_align

    # 2. Collect matching rules sorted by (specificity, source order)
    matched = [r for r in stylesheet.rules if matches_selector(r.selector, el)]
    matched.sort(key=lambda r: (r.selector.specificity, r.order))

    local_vars = dict(base_vars)
    # Apply custom properties first so var() in the same rule works
    for r in matched:
        for k, v in r.declarations.items():
            if k.startswith("--"):
                local_vars[k] = str(resolve_vars(v, local_vars))
    inline_decls: dict[str, Any] = {}
    if isinstance(inline_style, str):
        inline_decls = parse_declarations(inline_style)
    elif isinstance(inline_style, dict):
        inline_decls = {k.strip().lower(): v for k, v in inline_style.items()}
    for k, v in inline_decls.items():
        if k.startswith("--"):
            local_vars[k] = str(resolve_vars(v, local_vars))

    # 3. Apply matched rules then inline style
    for r in matched:
        for k, v in r.declarations.items():
            if not k.startswith("--"):
                _apply_declaration(cs, k, v, local_vars)
    for k, v in inline_decls.items():
        if not k.startswith("--"):
            _apply_declaration(cs, k, v, local_vars)

    return cs, local_vars
