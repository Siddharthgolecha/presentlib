"""Tests for Style, Theme, Frame, Animation, and Transition."""

from __future__ import annotations

import copy
import unittest
from dataclasses import fields, is_dataclass, replace

from presentlib import (
    Animation,
    Frame,
    Style,
    Theme,
    Transition,
)
from presentlib._style import DEFAULT_THEME_BASE_SIZE, format_duration


class StyleAndThemeTests(unittest.TestCase):
    def test_style_golden_css_output_and_ordering(self) -> None:
        style = Style(
            size=16,
            letter_spacing=1.5,
            width=300,
            height=200,
            radius=8,
            gap=12,
            left=50,
            top=100,
            padding=(10, 20),
            margin=5,
            family="Helvetica, sans-serif",
            color="#333333",
            align="center",
            border="1px solid #ccc",
            shadow="0 2px 4px rgba(0,0,0,0.1)",
            bold=True,
            italic=False,
            underline=True,
            background="#ffffff",
            line_height=1.4,
            opacity=0.9,
            flex=1,
            wrap=True,
            position="absolute",
            z_index=10,
            extra={"box-sizing": "border-box"},
        )

        css_dict = style.to_css_dict()
        expected_keys = [
            "font-size",
            "letter-spacing",
            "width",
            "height",
            "border-radius",
            "gap",
            "left",
            "top",
            "padding",
            "margin",
            "font-family",
            "color",
            "text-align",
            "border",
            "box-shadow",
            "font-weight",
            "font-style",
            "text-decoration",
            "background",
            "line-height",
            "opacity",
            "flex",
            "flex-wrap",
            "position",
            "z-index",
            "box-sizing",
        ]
        self.assertEqual(list(css_dict.keys()), expected_keys)
        self.assertEqual(css_dict["font-size"], "16pt")
        self.assertEqual(css_dict["letter-spacing"], "1.5pt")
        self.assertEqual(css_dict["width"], "300pt")
        self.assertEqual(css_dict["height"], "200pt")
        self.assertEqual(css_dict["border-radius"], "8pt")
        self.assertEqual(css_dict["gap"], "12pt")
        self.assertEqual(css_dict["left"], "50pt")
        self.assertEqual(css_dict["top"], "100pt")
        self.assertEqual(css_dict["padding"], "10pt 20pt")
        self.assertEqual(css_dict["margin"], "5pt")
        self.assertEqual(css_dict["font-family"], "Helvetica, sans-serif")
        self.assertEqual(css_dict["color"], "#333333")
        self.assertEqual(css_dict["text-align"], "center")
        self.assertEqual(css_dict["border"], "1px solid #ccc")
        self.assertEqual(css_dict["box-shadow"], "0 2px 4px rgba(0,0,0,0.1)")
        self.assertEqual(css_dict["font-weight"], "bold")
        self.assertEqual(css_dict["font-style"], "normal")
        self.assertEqual(css_dict["text-decoration"], "underline")
        self.assertEqual(css_dict["background"], "#ffffff")
        self.assertEqual(css_dict["line-height"], "1.4")
        self.assertEqual(css_dict["opacity"], "0.9")
        self.assertEqual(css_dict["flex"], "1")
        self.assertEqual(css_dict["flex-wrap"], "wrap")
        self.assertEqual(css_dict["position"], "absolute")
        self.assertEqual(css_dict["z-index"], "10")
        self.assertEqual(css_dict["box-sizing"], "border-box")

        declarations = style.to_css_declarations()
        self.assertIn("font-size: 16pt", declarations)
        self.assertIn("box-sizing: border-box", declarations)

    def test_style_string_and_number_variants(self) -> None:
        s1 = Style(line_height="1.5em", flex="1 1 auto", wrap="wrap-reverse")
        css1 = s1.to_css_dict()
        self.assertEqual(css1["line-height"], "1.5em")
        self.assertEqual(css1["flex"], "1 1 auto")
        self.assertEqual(css1["flex-wrap"], "wrap-reverse")

        s2 = Style(fill="#ff0000", wrap=False)
        css2 = s2.to_css_dict()
        self.assertEqual(css2["background"], "#ff0000")
        self.assertEqual(css2["flex-wrap"], "nowrap")

        # Implicit position absolute when left or top is set
        s3 = Style(left=10)
        self.assertEqual(s3.to_css_dict()["position"], "absolute")

    def test_style_error_handling(self) -> None:
        with self.assertRaises(TypeError):
            Style(width=True).to_css_declarations()  # type: ignore[arg-type]

        with self.assertRaises(TypeError):
            Style(line_height=True).to_css_declarations()  # type: ignore[arg-type]

        with self.assertRaises(TypeError):
            Style(flex=True).to_css_declarations()  # type: ignore[arg-type]

        with self.assertRaises(TypeError):
            Style(z_index=True).to_css_declarations()  # type: ignore[arg-type]

        with self.assertRaises(ValueError):
            Style(opacity=float("nan"))

        with self.assertRaises(ValueError):
            Style(width=float("inf")).to_css_declarations()

        with self.assertRaises(ValueError):
            Style(extra={"bad{{tag}}": "val"}).to_css_declarations()

        with self.assertRaises(ValueError):
            Style(extra={"prop": "bad\x01ctrl"}).to_css_declarations()

    def test_style_introspection(self) -> None:
        style_field_names = [f.name for f in fields(Style)]
        self.assertIn("size", style_field_names)
        self.assertIn("color", style_field_names)
        self.assertIn("extra", style_field_names)

    def test_theme_presets_and_overrides(self) -> None:
        self.assertEqual(DEFAULT_THEME_BASE_SIZE, 14)

        corp = Theme.corporate()
        self.assertEqual(corp.base_size, 14)
        self.assertEqual(corp.primary, "#173e43")
        self.assertEqual(corp.slide_padding, 40)

        corp_override = Theme.corporate(primary="#ff0000", base_size=18)
        self.assertEqual(corp_override.primary, "#ff0000")
        self.assertEqual(corp_override.base_size, 18)
        self.assertEqual(corp_override.background, "#f8fafc")

        dark = Theme.dark()
        self.assertEqual(dark.base_size, 14)
        self.assertEqual(dark.background, "#0f172a")

        minimal = Theme.minimal()
        self.assertEqual(minimal.base_size, 14)
        self.assertEqual(minimal.slide_padding, 44)

        editorial = Theme.editorial()
        self.assertEqual(editorial.base_size, 14)
        self.assertEqual(editorial.primary, "#7c2d12")

        # Preset equality
        self.assertEqual(Theme.corporate(), Theme.corporate())
        self.assertEqual(Theme.dark(), Theme.dark())

    def test_theme_to_css(self) -> None:
        theme = Theme(
            primary="#112233",
            font="Inter",
            heading_font="Playfair Display",
            mono_font="Fira Code",
            base_size=16,
            slide_padding=32,
            tokens={"highlight": "#ffcc00"},
        )
        css = theme.to_css()
        self.assertIn(":root {", css)
        self.assertIn("--primary: #112233;", css)
        self.assertIn("--font: Inter;", css)
        self.assertIn("--highlight: #ffcc00;", css)
        self.assertIn("slide {", css)
        self.assertIn("font-size: 16pt;", css)
        self.assertIn("padding: 32pt;", css)
        self.assertIn("h1, h2, h3 {", css)
        self.assertIn("font-family: Playfair Display;", css)
        self.assertIn("code, pre, codeblock { font-family: Fira Code; }", css)


class FrameTests(unittest.TestCase):
    def test_frame_dataclass_and_methods(self) -> None:
        self.assertTrue(is_dataclass(Frame))

        f = Frame(width=200, height=100, left=50, top=30)
        s = f.to_style()
        self.assertEqual(s.width, 200)
        self.assertEqual(s.height, 100)
        self.assertEqual(s.left, 50)
        self.assertEqual(s.top, 30)
        self.assertEqual(s.position, "absolute")

        f_dim_only = Frame(width="50%", height="100pt")
        s_dim = f_dim_only.to_style()
        self.assertIsNone(s_dim.position)

        # replace and deepcopy
        f_rep = replace(f, width=400)
        self.assertEqual(f_rep.width, 400)
        self.assertEqual(f_rep.height, 100)

        f_copy = copy.deepcopy(f)
        self.assertEqual(f, f_copy)

    def test_frame_validation_errors(self) -> None:
        # Formatting rejects bools and non-length types cleanly with zero runtime deps.
        with self.assertRaises(TypeError):
            Frame(width=True).to_style().to_css_declarations()  # type: ignore[arg-type]

        with self.assertRaises(TypeError):
            Frame(width=[100]).to_style().to_css_declarations()  # type: ignore[arg-type]

        with self.assertRaises(TypeError):
            Frame(left={"pos": 10}).to_style().to_css_declarations()  # type: ignore[arg-type]


class MotionTests(unittest.TestCase):
    def test_animation_presets_and_attributes(self) -> None:
        self.assertTrue(is_dataclass(Animation))

        anim = Animation.fade(duration=500, delay=100, order=1, trigger="on-click")
        attrs = anim.to_attrs()
        self.assertEqual(
            attrs,
            {
                "animate": "fade",
                "animate-order": "1",
                "animate-trigger": "on-click",
                "animate-duration": "500ms",
                "animate-delay": "100ms",
            },
        )

        fly = Animation.fly_in(direction="left", duration="1s", delay="200ms")
        self.assertEqual(
            fly.to_attrs(),
            {
                "animate": "fly-in",
                "animate-dir": "left",
                "animate-duration": "1s",
                "animate-delay": "200ms",
            },
        )

        # Presets check
        self.assertEqual(Animation.appear().kind, "appear")
        self.assertEqual(Animation.wipe(direction="down").direction, "down")
        self.assertEqual(Animation.zoom().kind, "zoom")
        self.assertEqual(Animation.float_in().kind, "float-in")
        self.assertEqual(Animation.split().kind, "split")
        self.assertEqual(Animation.pulse().kind, "pulse")
        self.assertEqual(Animation.grow().kind, "grow")
        self.assertEqual(Animation.fade_out().kind, "fade-out")
        self.assertEqual(Animation.fly_out().kind, "fly-out")
        self.assertEqual(Animation.disappear().kind, "disappear")

        # Dataclass operations
        anim_rep = replace(anim, duration=800)
        self.assertEqual(anim_rep.duration, 800)
        self.assertEqual(copy.deepcopy(anim), anim)

    def test_animation_validation_errors(self) -> None:
        with self.assertRaises(TypeError):
            Animation("fade", duration=True).to_attrs()  # type: ignore[arg-type]

        with self.assertRaises(ValueError):
            Animation("fade", duration="").to_attrs()

    def test_transition_presets_and_attributes(self) -> None:
        self.assertTrue(is_dataclass(Transition))

        t = Transition.push(
            direction="left",
            duration=400,
            advance_on_click=True,
            advance_after=2000,
        )
        self.assertEqual(t.kind, "push")
        self.assertEqual(t.direction, "left")
        self.assertEqual(t.duration, 400)
        self.assertTrue(t.advance_on_click)
        self.assertEqual(t.advance_after, 2000)

        # Presets check
        self.assertEqual(Transition.fade().kind, "fade")
        self.assertEqual(Transition.wipe().kind, "wipe")
        self.assertEqual(Transition.split().kind, "split")
        self.assertEqual(Transition.morph().kind, "morph")
        self.assertEqual(Transition.cut().kind, "cut")
        self.assertEqual(Transition.cover().kind, "cover")
        self.assertEqual(Transition.uncover().kind, "uncover")
        self.assertEqual(Transition.zoom().kind, "zoom")

        # Dataclass operations
        t_rep = replace(t, duration=600)
        self.assertEqual(t_rep.duration, 600)
        self.assertEqual(copy.deepcopy(t), t)

    def test_transition_validation_errors(self) -> None:
        with self.assertRaises(TypeError):
            format_duration(True)  # type: ignore[arg-type]

        with self.assertRaises(ValueError):
            format_duration("")


if __name__ == "__main__":
    unittest.main()
