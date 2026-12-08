"""Design tokens: colours, fonts, type scale and spacing.

A theme is deliberately small. Good slides come from restraint: one accent
colour, a handful of semantic data colours, one type family and a strict
spacing rhythm.
"""

from __future__ import annotations

import re
from typing import Literal, Optional

from pydantic import BaseModel, ConfigDict, Field

Weight = Literal["thin", "light", "regular", "medium", "semibold", "bold"]


class FontFamily(BaseModel):
    """Maps abstract weights to concrete PowerPoint typefaces.

    Each entry is ``"Typeface Name"`` or ``"Typeface Name|bold"`` when the weight
    is produced by toggling bold on that typeface.
    """

    model_config = ConfigDict(extra="forbid")
    thin: Optional[str] = None
    light: Optional[str] = None
    regular: str
    medium: Optional[str] = None
    semibold: Optional[str] = None
    bold: Optional[str] = None

    def resolve(self, weight: Weight) -> tuple[str, bool]:
        order = {
            "thin": ["thin", "light", "regular"],
            "light": ["light", "regular"],
            "regular": ["regular"],
            "medium": ["medium", "regular"],
            "semibold": ["semibold", "bold", "medium"],
            "bold": ["bold", "semibold"],
        }[weight]
        for w in order:
            spec = getattr(self, w)
            if spec:
                name, _, flag = spec.partition("|")
                return name, flag == "bold"
        # Fallback: synthesize bold for heavy weights
        return self.regular, weight in ("semibold", "bold")


class TextStyle(BaseModel):
    model_config = ConfigDict(extra="forbid")
    size: float = 14
    weight: Weight = "regular"
    font: Literal["heading", "body"] = "body"
    color: str = "text"
    italic: bool = False
    line_spacing: float = 1.0
    space_after: float = 0


class Theme(BaseModel):
    model_config = ConfigDict(extra="forbid")
    name: str = "default"
    colors: dict[str, str] = Field(default_factory=dict)
    palette: list[str] = Field(default_factory=list, description="Default series colour order (tokens or hex)")
    fonts: dict[str, FontFamily] = Field(default_factory=dict)
    heading_font: str = "Arial"
    body_font: str = "Arial"
    styles: dict[str, TextStyle] = Field(default_factory=dict)
    margin: float = 22.0  # slide padding (pt)
    gap: float = 12.0  # default container gap (pt)
    background: str = "background"

    # -- helpers ---------------------------------------------------------
    def color(self, value: str | None) -> str | None:
        """Resolve a colour token or hex string to ``RRGGBB`` (no '#')."""
        if value is None or value == "none" or value == "transparent":
            return None
        seen = set()
        while value in self.colors and value not in seen:
            seen.add(value)
            value = self.colors[value]
        v = value.lstrip("#")
        if re.fullmatch(r"[0-9A-Fa-f]{6}", v):
            return v.upper()
        if re.fullmatch(r"[0-9A-Fa-f]{3}", v):
            return "".join(c * 2 for c in v).upper()
        raise ValueError(f"Unknown colour {value!r}. Use '#RRGGBB' or one of: {', '.join(sorted(self.colors))}")

    def series_color(self, i: int) -> str:
        return self.palette[i % len(self.palette)]

    def family(self, role: Literal["heading", "body"] | str) -> FontFamily:
        name = {"heading": self.heading_font, "body": self.body_font}.get(role, role)
        if name in self.fonts:
            return self.fonts[name]
        return FontFamily(regular=name, bold=f"{name}|bold")

    def style(self, name: str | None) -> TextStyle:
        if name is None:
            return self.styles.get("body", TextStyle())
        if name not in self.styles:
            raise ValueError(f"Unknown text style {name!r}. Available: {', '.join(self.styles)}")
        return self.styles[name]

    def merged(self, overrides: dict) -> "Theme":
        data = self.model_dump()
        for k, v in overrides.items():
            if isinstance(v, dict) and isinstance(data.get(k), dict):
                for kk, vv in v.items():
                    if isinstance(vv, dict) and isinstance(data[k].get(kk), dict):
                        data[k][kk] = {**data[k][kk], **vv}
                    else:
                        data[k][kk] = vv
            else:
                data[k] = v
        return Theme.model_validate(data)


# ---------------------------------------------------------------------------
# Built-in themes. The palette is IBM Carbon, matching the reference decks.
# ---------------------------------------------------------------------------
_CARBON_COLORS = {
    "text": "#000000",
    "muted": "#525252",
    "subtle": "#8D8D8D",
    "background": "#FFFFFF",
    "primary": "#0F62FE",
    "primary_light": "#6FA2FE",
    "primary_pale": "#D0E2FF",
    "surface": "#E5F6FF",
    "purple": "#A56EFF",
    "navy": "#003A6D",
    "teal": "#009D9A",
    "magenta": "#9F1853",
    "red": "#FA4D56",
    "green": "#24A148",
    "yellow": "#F1C21B",
    "neutral": "#D9D9D9",
    "border": "#000000",
    "white": "#FFFFFF",
    "black": "#000000",
    # semantic aliases
    "accent": "primary",
    "positive": "primary",
    "negative": "red",
}
_CARBON_PALETTE = ["primary", "purple", "navy", "teal", "magenta", "red"]

_PLEX = FontFamily(
    thin="IBM Plex Sans Thin",
    light="IBM Plex Sans Light",
    regular="IBM Plex Sans",
    medium="IBM Plex Sans Medium",
    semibold="IBM Plex Sans SemiBold",
    bold="IBM Plex Sans|bold",
)
_ARIAL = FontFamily(regular="Arial", bold="Arial|bold")
_HELVETICA = FontFamily(light="Helvetica Neue Light", regular="Helvetica Neue", medium="Helvetica Neue Medium", bold="Helvetica Neue|bold")


def _styles(**over) -> dict[str, TextStyle]:
    base = {
        "display": TextStyle(size=66, weight="bold", font="heading", line_spacing=0.9),
        "title": TextStyle(size=32, weight="bold", font="heading", line_spacing=0.95),
        "h1": TextStyle(size=24, weight="bold", font="heading"),
        "h2": TextStyle(size=20, weight="bold", font="heading"),
        "h3": TextStyle(size=16, weight="bold", font="heading"),
        "subtitle": TextStyle(size=20, weight="regular", color="primary", italic=True),
        "lead": TextStyle(size=18),
        "body": TextStyle(size=14),
        "small": TextStyle(size=12),
        "caption": TextStyle(size=10, color="muted"),
        "label": TextStyle(size=12),
        "stat": TextStyle(size=48, weight="bold", font="heading", line_spacing=0.9),
        "stat_label": TextStyle(size=16),
        "data": TextStyle(size=12, color="white"),
    }
    for k, v in over.items():
        base[k] = TextStyle(**{**base.get(k, TextStyle()).model_dump(), **v}) if isinstance(v, dict) else v
    return base


DEFAULT = Theme(
    name="default",
    colors=_CARBON_COLORS,
    palette=_CARBON_PALETTE,
    fonts={"Arial": _ARIAL, "IBM Plex Sans": _PLEX, "Helvetica Neue": _HELVETICA},
    heading_font="Arial",
    body_font="Arial",
    styles=_styles(),
)

PLEX = Theme(
    name="plex",
    colors=_CARBON_COLORS,
    palette=_CARBON_PALETTE,
    fonts={"Arial": _ARIAL, "IBM Plex Sans": _PLEX, "Helvetica Neue": _HELVETICA},
    heading_font="IBM Plex Sans",
    body_font="IBM Plex Sans",
    margin=22.7,
    styles=_styles(
        display={"size": 66, "weight": "regular", "line_spacing": 0.9},
        title={"size": 32, "weight": "light", "line_spacing": 1.0},
        h1={"size": 24, "weight": "regular"},
        h2={"size": 16, "weight": "regular", "color": "primary"},
        h3={"size": 14, "weight": "semibold"},
        subtitle={"size": 20, "weight": "light", "color": "primary", "italic": True},
        lead={"size": 16, "weight": "light"},
        body={"size": 14, "weight": "light"},
        small={"size": 12, "weight": "light"},
        caption={"size": 10, "weight": "light", "color": "muted"},
        label={"size": 12, "weight": "light"},
        stat={"size": 48, "weight": "light"},
        stat_label={"size": 14, "weight": "light", "color": "primary"},
    ),
)

DARK = DEFAULT.merged(
    {
        "name": "dark",
        "colors": {"text": "#F4F4F4", "muted": "#C6C6C6", "background": "#161616", "border": "#525252", "neutral": "#525252", "surface": "#262626", "primary": "#4589FF", "primary_light": "#A6C8FF"},
    }
)

THEMES: dict[str, Theme] = {"default": DEFAULT, "plex": PLEX, "dark": DARK}


def get_theme(theme: "str | Theme | dict | None") -> Theme:
    if theme is None:
        return DEFAULT
    if isinstance(theme, Theme):
        return theme
    if isinstance(theme, str):
        if theme not in THEMES:
            raise ValueError(f"Unknown theme {theme!r}. Built-in themes: {', '.join(THEMES)}")
        return THEMES[theme]
    if isinstance(theme, dict):
        data = dict(theme)
        base = THEMES[data.pop("base", "default")]
        return base.merged(data)
    raise TypeError(f"Invalid theme: {theme!r}")
