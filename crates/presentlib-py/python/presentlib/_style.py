"""Styles, themes, frames, and CSS length/spacing normalization."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from dataclasses import dataclass, fields, replace
from math import isfinite
from types import MappingProxyType
from typing import Any, ClassVar, Literal, Protocol, TypeAlias

Length: TypeAlias = int | float | str
Spacing: TypeAlias = (
    Length | tuple[Length, Length] | tuple[Length, Length, Length, Length]
)
Align: TypeAlias = Literal["left", "center", "right", "justify"]
Position: TypeAlias = Literal["static", "relative", "absolute"]

DEFAULT_THEME_BASE_SIZE: int = 14
_MAX_LENGTH_PT: float = 1_000_000.0

_LENGTH_PROPS: tuple[tuple[str, str], ...] = (
    ("size", "font-size"),
    ("letter_spacing", "letter-spacing"),
    ("width", "width"),
    ("height", "height"),
    ("min_width", "min-width"),
    ("max_width", "max-width"),
    ("min_height", "min-height"),
    ("max_height", "max-height"),
    ("radius", "border-radius"),
    ("gap", "gap"),
    ("left", "left"),
    ("top", "top"),
    ("right", "right"),
    ("bottom", "bottom"),
)
_SPACING_PROPS: tuple[tuple[str, str], ...] = (
    ("padding", "padding"),
    ("margin", "margin"),
)
_RAW_PROPS: tuple[tuple[str, str], ...] = (
    ("family", "font-family"),
    ("color", "color"),
    ("align", "text-align"),
    ("border", "border"),
    ("shadow", "box-shadow"),
    ("align_items", "align-items"),
    ("justify_content", "justify-content"),
    ("align_self", "align-self"),
)
_BOOL_PROPS: tuple[tuple[str, str, str, str], ...] = (
    ("bold", "font-weight", "bold", "normal"),
    ("italic", "font-style", "italic", "normal"),
    ("underline", "text-decoration", "underline", "none"),
)
_THEME_VARS: tuple[tuple[str, str], ...] = (
    ("primary", "--primary"),
    ("secondary", "--secondary"),
    ("accent", "--accent"),
    ("background", "--background"),
    ("surface", "--surface"),
    ("text", "--text"),
    ("muted", "--muted"),
    ("border", "--border"),
    ("font", "--font"),
    ("heading_font", "--heading-font"),
    ("mono_font", "--mono-font"),
)


def _clean_text(value: str, label: str) -> str:
    if not value or not value.strip():
        raise ValueError(f"Empty {label}")
    if "{{" in value or "{%" in value or any(ord(ch) < 32 or ord(ch) == 127 for ch in value):
        raise ValueError(f"Invalid {label}: {value!r}")
    return value.strip()


def _format_number(value: float, label: str, *, limit: float | None = None) -> str:
    if isinstance(value, bool):
        raise TypeError(f"Invalid {label}: expected number, got bool")
    num = float(value)
    if not isfinite(num) or (limit is not None and abs(num) > limit):
        raise ValueError(f"Invalid {label}: expected finite number")
    return str(int(num)) if num.is_integer() else f"{num:g}"


def _format_text_or_number(value: float | str, label: str) -> str:
    if isinstance(value, str):
        return _clean_text(value, label)
    return _format_number(value, label)


def format_length(value: Length, label: str = "length") -> str:
    """Format a point number or CSS length string safely."""
    if isinstance(value, bool):
        raise TypeError(f"Invalid {label}: expected number or string, got bool")
    if isinstance(value, (int, float)):
        return f"{_format_number(value, label, limit=_MAX_LENGTH_PT)}pt"
    if isinstance(value, str):
        return _clean_text(value, label)
    raise TypeError(f"Invalid {label}: expected int, float, or str")


def format_spacing(value: Spacing, label: str = "spacing") -> str:
    """Format a scalar, 2-tuple, or 4-tuple padding/margin value."""
    if isinstance(value, tuple):
        if len(value) not in (2, 4):
            raise ValueError(f"Invalid {label}: expected 1, 2, or 4 values")
        return " ".join(format_length(part, label) for part in value)
    return format_length(value, label)


def format_duration(value: int | str) -> str:
    """Format integer milliseconds or a duration string such as ``'500ms'``."""
    if isinstance(value, bool):
        raise TypeError("Duration/delay must be int milliseconds or str")
    return f"{value}ms" if isinstance(value, int) else _clean_text(value, "duration")


@dataclass(frozen=True, kw_only=True)
class Frame:
    """Optional element dimensions and absolute position (points or CSS units)."""

    width: Length | None = None
    height: Length | None = None
    left: Length | None = None
    top: Length | None = None

    def to_style(self) -> Style:
        pos: Position | None = (
            "absolute" if self.left is not None or self.top is not None else None
        )
        return Style(
            width=self.width,
            height=self.height,
            left=self.left,
            top=self.top,
            position=pos,
        )


@dataclass(frozen=True, kw_only=True)
class Style:
    """Composable CSS style object for typography, box model, layout, and position."""

    size: Length | None = None
    family: str | None = None
    color: str | None = None
    bold: bool | None = None
    italic: bool | None = None
    underline: bool | None = None
    align: Align | None = None
    line_height: float | str | None = None
    letter_spacing: Length | None = None
    padding: Spacing | None = None
    margin: Spacing | None = None
    width: Length | None = None
    height: Length | None = None
    min_width: Length | None = None
    max_width: Length | None = None
    min_height: Length | None = None
    max_height: Length | None = None
    fill: str | None = None
    background: str | None = None
    border: str | None = None
    radius: Length | None = None
    shadow: str | None = None
    opacity: float | None = None
    gap: Length | None = None
    flex: int | float | str | None = None
    align_items: str | None = None
    justify_content: str | None = None
    wrap: bool | str | None = None
    align_self: str | None = None
    position: Position | None = None
    left: Length | None = None
    top: Length | None = None
    right: Length | None = None
    bottom: Length | None = None
    z_index: int | None = None
    extra: Mapping[str, str] | None = None

    def __post_init__(self) -> None:
        if self.extra is not None:
            object.__setattr__(self, "extra", MappingProxyType(dict(self.extra)))
        if self.opacity is not None:
            _format_number(self.opacity, "opacity")

    def merge(self, other: Style | None) -> Style:
        """Return a new ``Style`` where fields set on ``other`` override ``self``."""
        if other is None:
            return self
        updates: dict[str, object] = {
            name: val if (val := getattr(other, name)) is not None else getattr(self, name)
            for name in _STYLE_DATA_FIELDS
        }
        if self.extra or other.extra:
            updates["extra"] = {**(self.extra or {}), **(other.extra or {})}
        return Style(**updates)  # type: ignore[arg-type]

    def __or__(self, other: Style) -> Style:
        return self.merge(other)

    def to_css_dict(self) -> dict[str, str]:
        """Convert style properties to an ordered CSS declaration mapping."""
        decls: dict[str, str] = {}
        self._collect_props(decls, _LENGTH_PROPS, format_length)
        self._collect_props(decls, _SPACING_PROPS, format_spacing)
        self._collect_props(decls, _RAW_PROPS, _clean_text)
        self._collect_bool_props(decls)
        self._collect_special_props(decls)
        self._collect_extra_props(decls)
        return decls

    def _collect_props(
        self,
        decls: dict[str, str],
        table: tuple[tuple[str, str], ...],
        formatter: Callable[[Any, str], str],
    ) -> None:
        for attr, prop in table:
            if (val := getattr(self, attr)) is not None:
                decls[prop] = formatter(val, attr)

    def _collect_bool_props(self, decls: dict[str, str]) -> None:
        for attr, prop, truthy, falsy in _BOOL_PROPS:
            if (val := getattr(self, attr)) is not None:
                decls[prop] = truthy if val else falsy

    def _collect_special_props(self, decls: dict[str, str]) -> None:
        bg = self.background if self.background is not None else self.fill
        if bg is not None:
            decls["background"] = _clean_text(bg, "background")
        if self.line_height is not None:
            decls["line-height"] = _format_text_or_number(
                self.line_height, "line_height"
            )
        if self.opacity is not None:
            decls["opacity"] = _format_number(self.opacity, "opacity")
        if self.flex is not None:
            decls["flex"] = _format_text_or_number(self.flex, "flex")
        if self.wrap is not None:
            decls["flex-wrap"] = (
                ("wrap" if self.wrap else "nowrap")
                if isinstance(self.wrap, bool)
                else _clean_text(self.wrap, "wrap")
            )
        if self.position is not None:
            decls["position"] = self.position
        elif self.left is not None or self.top is not None:
            decls["position"] = "absolute"
        if self.z_index is not None:
            if isinstance(self.z_index, bool):
                raise TypeError("Invalid z_index: got bool")
            decls["z-index"] = str(int(self.z_index))

    def _collect_extra_props(self, decls: dict[str, str]) -> None:
        if self.extra:
            for key, value in self.extra.items():
                clean_key = _clean_text(key, "CSS property")
                decls[clean_key] = _clean_text(value, f"CSS value for {clean_key}")

    def to_css_declarations(self) -> str:
        """Render declarations as a single CSS inline ``style`` string."""
        return "; ".join(f"{k}: {v}" for k, v in self.to_css_dict().items())


_STYLE_FIELD_NAMES: frozenset[str] = frozenset(f.name for f in fields(Style))
_STYLE_DATA_FIELDS: tuple[str, ...] = tuple(
    f.name for f in fields(Style) if f.name != "extra"
)


def extract_style_kwargs(kwargs: dict[str, object]) -> Style | None:
    """Pop recognized ``Style`` keyword arguments from ``kwargs``."""
    extracted = {k: kwargs.pop(k) for k in list(kwargs) if k in _STYLE_FIELD_NAMES}
    return Style(**extracted) if extracted else None  # type: ignore[arg-type]


def merge_raw_styles(base: str | None, override: str | None) -> str | None:
    """Concatenate two inline CSS declaration strings safely."""
    parts = [s.strip().rstrip(";") for s in (base, override) if s and s.strip()]
    return "; ".join(parts) if parts else None


class _ThemePreset(Protocol):
    def __call__(self, **overrides: object) -> Theme: ...


@dataclass(frozen=True, kw_only=True)
class Theme:
    """Typed design-token helper compiling to ``:root`` CSS variables and base rules."""

    name: str | None = None
    primary: str | None = None
    secondary: str | None = None
    accent: str | None = None
    background: str | None = None
    surface: str | None = None
    text: str | None = None
    muted: str | None = None
    border: str | None = None
    font: str | None = None
    heading_font: str | None = None
    mono_font: str | None = None
    base_size: Length | None = None
    slide_padding: Spacing | None = None
    tokens: Mapping[str, str] | None = None

    corporate: ClassVar[_ThemePreset]
    dark: ClassVar[_ThemePreset]
    minimal: ClassVar[_ThemePreset]
    editorial: ClassVar[_ThemePreset]

    def to_css(self) -> str:
        """Render CSS custom properties and baseline slide/heading rules."""
        vars_map = {
            var: _clean_text(val, attr)
            for attr, var in _THEME_VARS
            if (val := getattr(self, attr)) is not None
        }
        if self.tokens:
            for key, val in self.tokens.items():
                name = key if key.startswith("--") else f"--{key}"
                vars_map[name] = _clean_text(val, f"theme token {key}")

        blocks: list[str] = []
        if vars_map:
            root_rules = " ".join(f"{k}: {v};" for k, v in vars_map.items())
            blocks.append(f":root {{ {root_rules} }}")

        base_size_css = (
            format_length(self.base_size, "base_size")
            if self.base_size is not None
            else None
        )
        slide_padding_css = (
            format_spacing(self.slide_padding, "slide_padding")
            if self.slide_padding is not None
            else None
        )
        slide_decls = [
            f"{prop}: {val};"
            for prop, val in (
                ("background", self.background),
                ("color", self.text),
                ("font-family", self.font),
                ("font-size", base_size_css),
                ("padding", slide_padding_css),
            )
            if val is not None
        ]
        if slide_decls:
            blocks.append(f"slide {{ {' '.join(slide_decls)} }}")

        heading_decls = [
            f"{prop}: {val};"
            for prop, val in (
                ("font-family", self.heading_font),
                ("color", self.primary),
            )
            if val is not None
        ]
        if heading_decls:
            blocks.append(f"h1, h2, h3 {{ {' '.join(heading_decls)} }}")

        if self.mono_font is not None:
            blocks.append(f"code, pre, codeblock {{ font-family: {self.mono_font}; }}")
        return "\n".join(blocks)


_THEME_PRESETS: dict[str, tuple[str, dict[str, object]]] = {
    "corporate": (
        "Crisp slate-and-teal corporate theme preset.",
        {
            "background": "#f8fafc",
            "surface": "#ffffff",
            "text": "#0f172a",
            "muted": "#475569",
            "primary": "#173e43",
            "secondary": "#334155",
            "accent": "#17665b",
            "border": "#cbd5e1",
            "slide_padding": 40,
        },
    ),
    "dark": (
        "High-contrast dark-slate presentation theme preset.",
        {
            "background": "#0f172a",
            "surface": "#1e293b",
            "text": "#f8fafc",
            "muted": "#94a3b8",
            "primary": "#38bdf8",
            "secondary": "#818cf8",
            "accent": "#34d399",
            "border": "#334155",
            "slide_padding": 40,
        },
    ),
    "minimal": (
        "Clean monochrome theme preset with crisp blue accent.",
        {
            "background": "#ffffff",
            "surface": "#f3f4f6",
            "text": "#111827",
            "muted": "#6b7280",
            "primary": "#111827",
            "secondary": "#374151",
            "accent": "#2563eb",
            "border": "#e5e7eb",
            "slide_padding": 44,
        },
    ),
    "editorial": (
        "Warm paper-and-rust editorial theme preset.",
        {
            "background": "#fbf9f5",
            "surface": "#f5f0e8",
            "text": "#1c1917",
            "muted": "#57534e",
            "primary": "#7c2d12",
            "secondary": "#44403c",
            "accent": "#b45309",
            "border": "#e7e0d6",
            "slide_padding": 44,
        },
    ),
}


def _theme_preset_factory(
    name: str, doc: str, defaults: dict[str, object]
) -> _ThemePreset:
    def _preset(**overrides: object) -> Theme:
        base = Theme(base_size=DEFAULT_THEME_BASE_SIZE, **defaults)  # type: ignore[arg-type]
        return replace(base, **overrides) if overrides else base  # type: ignore[arg-type]

    _preset.__name__ = name
    _preset.__qualname__ = f"Theme.{name}"
    _preset.__doc__ = doc
    return _preset


for _name, (_doc, _defaults) in _THEME_PRESETS.items():
    setattr(Theme, _name, staticmethod(_theme_preset_factory(_name, _doc, _defaults)))
