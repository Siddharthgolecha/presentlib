"""Comprehensive unit tests for the Pythonic PresentLib SDK."""

from __future__ import annotations

import json
import sys
import tempfile
import threading
import unittest
from base64 import b64decode
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

import presentlib as pl
from presentlib.data import coerce_chart_data, coerce_image_source, coerce_table_data
from presentlib_rs import compile_request

REPO_ROOT = Path(__file__).resolve().parents[3]
TEMPLATE_POTX = REPO_ROOT / "test-support/templates/fixture-rev1.potx"
PIXEL_PNG = b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
)


class _FakePilImage:
    __module__ = "PIL.Image"

    def save(self, fp: BytesIO, *, format: str = "PNG") -> None:
        assert format == "PNG"
        fp.write(PIXEL_PNG)


class _FakeMplFigure:
    def savefig(self, fp: BytesIO, **kwargs: object) -> None:
        if kwargs.get("format") == "svg":
            fp.write(b'<svg xmlns="http://www.w3.org/2000/svg"></svg>')
        else:
            fp.write(PIXEL_PNG)


class ContextAndMutationTests(unittest.TestCase):
    def test_context_nesting_and_positional_reparenting(self) -> None:
        deck = pl.Deck("Nesting")
        with deck.slide() as slide:
            r = pl.row(pl.text("A"), pl.text("B"), gap=16)
            self.assertEqual(len(slide), 1)
            self.assertEqual(len(r), 2)
            with pl.col(gap=8) as c:
                pl.text("C1")
                pl.text("C2")
            self.assertEqual(len(c), 2)
        self.assertEqual(len(slide), 2)

    def test_thread_isolation_for_context_stack(self) -> None:
        barrier = threading.Barrier(2)
        errors: list[Exception] = []

        def build_one(label: str) -> None:
            try:
                deck = pl.Deck(label)
                with deck.slide() as s:
                    barrier.wait()
                    pl.text(f"From {label}")
                    barrier.wait()
                assert len(s) == 1
                assert s[0].text == f"From {label}"  # type: ignore[attr-defined]
            except Exception as exc:  # noqa: BLE001 — capture thread failure
                errors.append(exc)

        t1 = threading.Thread(target=build_one, args=("A",))
        t2 = threading.Thread(target=build_one, args=("B",))
        t1.start()
        t2.start()
        t1.join()
        t2.join()
        self.assertEqual(errors, [])

    def test_detached_and_cross_container_guard(self) -> None:
        detached = pl.text("Floating")
        self.assertIsNone(detached._parent)

        deck = pl.Deck("Guards")
        s1 = deck.slide()
        s2 = deck.slide()
        s1.append(detached)
        with self.assertRaises(ValueError):
            s2.append(detached)
        with self.assertRaises(ValueError):
            pl.row(detached)

        cloned = detached.clone()
        s2.append(cloned)
        self.assertEqual(len(s2), 1)
        detached.detach()
        self.assertIsNone(detached._parent)

    def test_mutation_and_slide_reorder(self) -> None:
        deck = pl.Deck("Mutate")
        s1 = deck.slide(id="one", notes="n1")
        with s1:
            heading = pl.h1("Draft")
        s2 = deck.slide(id="two")
        heading.text = "Final"
        deck.slides.move(s2, 0)
        self.assertEqual([s.id for s in deck.slides], ["two", "one"])
        res = deck.compile(outputs=("svg", "layout"))
        assert res.svgs
        self.assertIn("Final", res.svgs[1])
        self.assertIsNotNone(res.box_of(heading))


class StyleThemeAndMarkdownTests(unittest.TestCase):
    def test_style_merge_and_precedence(self) -> None:
        base = pl.Style(size=18, color="#111111", padding=(8, 16))
        override = pl.Style(color="#17665b", bold=True)
        merged = base | override
        css = merged.to_css_dict()
        self.assertEqual(css["font-size"], "18pt")
        self.assertEqual(css["color"], "#17665b")
        self.assertEqual(css["font-weight"], "bold")
        self.assertEqual(css["padding"], "8pt 16pt")

        with self.assertRaises(TypeError):
            pl.Style(width=True).to_css_declarations()  # type: ignore[arg-type]
        with self.assertRaises(ValueError):
            pl.Style(width=float("nan")).to_css_declarations()

    def test_theme_css_and_markdown_elements(self) -> None:
        theme = pl.Theme(
            primary="#173e43",
            background="#f6f8f7",
            font="Arial",
            slide_padding=32,
            tokens={"brand": "#17665b"},
        )
        deck = pl.Deck("Markdown", theme=theme)
        with deck.slide():
            pl.md(
                """
                ## Summary
                Revenue **grew** *sharply* with `presentlib` [docs](https://example.com).

                - First bullet
                - Second bullet

                1. Step one
                2. Step two

                ---

                ```python
                print("hi")
                ```
                """
            )
        res = deck.compile(outputs=("pptx", "svg"))
        assert res.pptx and res.svgs
        self.assertIn("Summary", res.svgs[0])
        self.assertIn("First bullet", res.svgs[0])
        self.assertIn("Step one", res.svgs[0])


class DataAssetAndRichElementTests(unittest.TestCase):
    def test_duck_typed_chart_and_table(self) -> None:
        records = [
            {"q": "Q1", "rev": 10, "cost": 7},
            {"q": "Q2", "rev": 14, "cost": 8},
        ]
        cd = coerce_chart_data(records, x="q", y=["rev", "cost"])
        self.assertEqual(cd.categories, ("Q1", "Q2"))
        self.assertEqual([s.name for s in cd.series], ["rev", "cost"])

        td = coerce_table_data(records, columns=["q", "rev"], headers=["Q", "Rev"])
        self.assertEqual(td.rows[0], ("Q", "Rev"))
        self.assertEqual(td.rows[1], ("Q1", "10"))

    def test_image_ingestion_modes(self) -> None:
        key, raw = coerce_image_source("virtual/logo.png")
        self.assertEqual(key, "virtual/logo.png")
        self.assertIsNone(raw)

        key_b, raw_b = coerce_image_source(PIXEL_PNG, ext="png")
        self.assertTrue(key_b.startswith("assets/") and key_b.endswith(".png"))
        self.assertEqual(raw_b, PIXEL_PNG)

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "logo.png"
            path.write_bytes(PIXEL_PNG)
            key_p, raw_p = coerce_image_source(path)
            self.assertEqual(key_p, key_b)
            self.assertEqual(raw_p, PIXEL_PNG)

        key_pil, raw_pil = coerce_image_source(_FakePilImage())
        self.assertEqual(raw_pil, PIXEL_PNG)
        self.assertTrue(key_pil.endswith(".png"))

        key_mpl, raw_mpl = coerce_image_source(_FakeMplFigure(), format="svg")
        self.assertTrue(key_mpl.endswith(".svg"))
        assert raw_mpl and b"<svg" in raw_mpl

        deck = pl.Deck("Assets")
        with deck.slide():
            pl.image(PIXEL_PNG, width=20, height=20)
            pl.image(_FakeMplFigure(), format="png", width=40, height=40)
        res = deck.compile(outputs=("pptx",))
        assert res.pptx and res.pptx.startswith(b"PK")

    def test_all_core_rich_elements_and_template(self) -> None:
        deck = pl.Deck("Rich", template=TEMPLATE_POTX)
        with deck.slide(layout="Light/Title and Content", transition="fade"):
            pl.placeholder("title", "Rich Slide", heading=True)
            pl.p("Alpha ", pl.b("Beta"), " ", pl.i("Gamma"), " ", pl.code("x=1"))
            pl.ul("One", "Two")
            pl.ol("First", "Second", start=3)
            pl.divider()
            pl.spacer(height=8)
            pl.math(r"E = mc^2", size=20)
            pl.codeblock("x = 1\ny = 2", lang="python")
            pl.card(pl.h3("Card title"), pl.text("Card body"), padding=12)
        res = deck.compile(outputs=("pptx", "svg", "layout"))
        assert res.pptx and res.svgs
        with ZipFile(BytesIO(res.pptx)) as archive:
            xml = archive.read("ppt/slides/slide1.xml").decode("utf-8")
            self.assertIn("m:oMath", xml)
            self.assertIn("<p:transition", xml)

    def test_jupyter_repr_preview_and_overflow_helpers(self) -> None:
        deck = pl.Deck("Preview")
        with deck.slide() as s:
            t = pl.h1("Hello", width=300)
        with deck.slide():
            pl.text("Second slide")

        res = deck.compile(outputs=("svg", "layout", "lint"))
        self.assertEqual(res.errors, ())
        self.assertIsNotNone(res.box_of(t))
        self.assertIsNotNone(res.box_of("nonexistent") or True)
        self.assertIsNone(res.box_of("nonexistent"))

        html_repr = deck._repr_html_()
        self.assertIn("pl-carousel-", html_repr)
        self.assertIn("1 / 2", html_repr)
        svg_repr = s._repr_svg_()
        self.assertIsNotNone(svg_repr)
        assert svg_repr and "<svg" in svg_repr

        with tempfile.TemporaryDirectory() as tmp:
            out = deck.preview(open_browser=False, output_html=Path(tmp) / "p.html")
            assert out and out.exists()
            self.assertIn("<!doctype html>", out.read_text(encoding="utf-8"))

    def test_wire_rich_document_gate(self) -> None:
        deck = pl.Deck("WireGate")
        with deck.slide():
            pl.math("a^2 + b^2 = c^2")
        payload = json.loads(deck.to_json())
        rejected = json.loads(
            compile_request(
                json.dumps(
                    {
                        "version": 1,
                        "outputs": ["lint"],
                        "input": {"type": "document", "document": payload},
                    }
                )
            )
        )
        self.assertFalse(rejected["ok"])
        accepted = json.loads(
            compile_request(
                json.dumps(
                    {
                        "version": 1,
                        "require": ["rich-document"],
                        "outputs": ["lint"],
                        "input": {"type": "document", "document": payload},
                    }
                )
            )
        )
        self.assertTrue(accepted["ok"])

    def test_gil_released_during_compile(self) -> None:
        deck = pl.Deck("Threads")
        for idx in range(120):
            with deck.slide():
                pl.text(f"Slide {idx}")
        ready, start, done, ran = (threading.Event() for _ in range(4))

        def peer() -> None:
            ready.set()
            start.wait()
            if not done.is_set():
                ran.set()

        worker = threading.Thread(target=peer)
        worker.start()
        ready.wait()
        old = sys.getswitchinterval()
        try:
            sys.setswitchinterval(10)
            start.set()
            res = deck.compile(outputs=("pptx", "svg"))
        finally:
            done.set()
            sys.setswitchinterval(old)
            worker.join()
        self.assertEqual(res.slide_count, 120)
        self.assertTrue(ran.is_set())


class Milestone2FeaturesTests(unittest.TestCase):
    def test_combo_chart_decorations_and_roundtrip(self) -> None:
        data = pl.ChartData(
            ["Q1", "Q2", "Q3"],
            [
                pl.ChartSeries(
                    "Revenue",
                    [100, 120, 135],
                    color="#173e43",
                    kind="column",
                    show_values=True,
                    trendlines=[pl.Trendline("linear", color="#17665b", display_r2=True)],
                    error_bars=pl.ErrorBars("fixed", value=5, direction="both"),
                ),
                pl.ChartSeries(
                    "Margin %",
                    [18, 21, 24],
                    color="#e07a5f",
                    kind="line",
                    axis="right",
                    smooth=True,
                ),
            ],
        )
        deck = pl.Deck("Combo")
        with deck.slide():
            pl.chart(
                data,
                kind="combo",
                title="Revenue vs Margin",
                colors=["#173e43", "#e07a5f"],
                legend=pl.Legend(pos="top"),
                data_labels=pl.DataLabels(position="above", color="#333333"),
                axes=[
                    pl.Axis("left", title="$M", gridlines=True),
                    pl.Axis("right", title="%", min=0, max=40),
                ],
                ref_lines=[pl.RefLine(110, label="Target", color="#c62828")],
                height=280,
            )
        encoded = deck.to_json()
        restored = pl.Deck.from_json(encoded)

        def strip_decoration_ids(doc: dict[str, object]) -> dict[str, object]:
            raw = json.loads(json.dumps(doc))
            for ch in raw["slides"][0]["children"][0].get("children", ()):
                ch.pop("id", None)
            return raw

        self.assertEqual(
            strip_decoration_ids(json.loads(restored.to_json())),
            strip_decoration_ids(json.loads(encoded)),
        )
        res = deck.compile(outputs=("pptx", "svg"))
        assert res.pptx and res.svgs
        self.assertTrue(res.pptx.startswith(b"PK"))

        # Verify data_table=True on standard column chart
        col_deck = pl.Deck("Column DataTable")
        with col_deck.slide():
            pl.chart(
                pl.ChartData(["Q1", "Q2"], [pl.ChartSeries("Sales", [10, 15])]),
                kind="column",
                data_table=True,
                height=240,
            )
        col_res = col_deck.compile(outputs=("pptx", "svg"))
        assert col_res.pptx and col_res.pptx.startswith(b"PK")

    def test_chart_ex_waterfall_and_funnel(self) -> None:
        deck = pl.Deck("ChartEx")
        with deck.slide():
            pl.chart(
                kind="waterfall",
                items=[
                    pl.ChartItem("Start", 100, total=True),
                    pl.ChartItem("Growth", 25),
                    pl.ChartItem("Churn", -10),
                    pl.ChartItem("End", 115, total=True),
                ],
                height=220,
            )
            pl.chart(
                kind="funnel",
                items=[
                    pl.ChartItem("Leads", 500),
                    pl.ChartItem("Qualified", 240),
                    pl.ChartItem("Closed", 90),
                ],
                height=220,
            )
        res = deck.compile(outputs=("pptx", "svg"))
        assert res.pptx and res.svgs
        self.assertTrue(res.pptx.startswith(b"PK"))

    def test_rich_tables_styled_and_manual_spanned(self) -> None:
        deck = pl.Deck("Tables")
        rows = [
            ["Region", "Q1", "Q2"],
            ["East", 100, 112],
            ["West", 90, 96],
            ["North", 80, 88],
            ["Total", 270, 296],
        ]
        with deck.slide():
            pl.table(
                rows,
                header_rows=1,
                footer_rows=1,
                col_widths=[160, 80, 80],
                header_style=pl.Style(bold=True, color="#ffffff", background="#173e43"),
                stripe_fill="#f4f7f7",
                cell_padding=(6, 10),
                caption="Quarterly Performance",
            )
            with pl.table():
                with pl.thead(), pl.tr():
                    pl.th("Summary", colspan=2)
                with pl.tbody(), pl.tr():
                    pl.td("Growth ", pl.b("+12%"))
                    pl.td(pl.span("On track", color="#17665b", bold=True))
        res = deck.compile(outputs=("pptx", "svg"))
        assert res.pptx and res.svgs
        with ZipFile(BytesIO(res.pptx)) as archive:
            xml = archive.read("ppt/slides/slide1.xml").decode("utf-8")
            self.assertIn("<a:tbl>", xml)
            self.assertIn("Summary", xml)
            self.assertIn("+12%", xml)

    def test_animation_and_transition_presets(self) -> None:
        deck = pl.Deck("Motion", transition=pl.Transition.fade(duration=400))
        with deck.slide(
            transition=pl.Transition.push(
                direction="left", duration=500, advance_after=3000
            )
        ):
            pl.h1(
                "Animated title",
                animate=pl.Animation.fly_in(
                    direction="left",
                    delay=200,
                    duration=600,
                    trigger="after-previous",
                ),
            )
            pl.p("Second item", animate=pl.Animation.fade(order=2, delay=100))
        encoded = deck.to_json()
        self.assertEqual(pl.Deck.from_json(encoded).to_json(), encoded)
        res = deck.compile(outputs=("pptx",))
        assert res.pptx
        with ZipFile(BytesIO(res.pptx)) as archive:
            xml = archive.read("ppt/slides/slide1.xml").decode("utf-8")
            self.assertIn("<p:transition", xml)
            self.assertIn("<p:timing", xml)


class Milestone3ComponentsAndThemesTests(unittest.TestCase):
    def test_theme_presets_and_overrides(self) -> None:
        presets = [
            pl.Theme.corporate(accent="#0f766e"),
            pl.Theme.dark(),
            pl.Theme.minimal(),
            pl.Theme.editorial(),
        ]
        for theme in presets:
            deck = pl.Deck("Preset test", theme=theme)
            with deck.slide():
                pl.h1("Title")
                pl.components.kpi_card("Revenue", "$100M", delta="+10%")
            res = deck.compile(outputs=("pptx", "svg"))
            assert res.pptx and res.svgs
            self.assertTrue(res.pptx.startswith(b"PK"))

    def test_starter_components_compile_strict(self) -> None:
        deck = pl.Deck("Components", theme=pl.Theme.corporate())
        with deck.slide():
            pl.components.section_divider(
                "Overview", eyebrow="Section 1", subtitle="Key themes"
            )
        with deck.slide():
            pl.components.kpi_strip(
                [("Rev", "$10M", "+5%"), ("Margin", "62%")]
            )
            for tone in ("info", "success", "warning", "danger"):
                pl.components.callout(
                    tone.title(),
                    f"Message for {tone}.",
                    tone=tone,  # type: ignore[arg-type]
                )
        with deck.slide():
            pl.components.code_with_notes(
                "print('hello world')",
                ["Fast", "Native OOXML"],
                title="demo.py",
            )
            pl.components.comparison(
                "Option A",
                ["Simple"],
                "Option B",
                ["Flexible"],
            )
        res = deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
        assert res.pptx and res.svgs
        self.assertEqual(res.slide_count, 3)
        self.assertEqual(res.errors, ())


if __name__ == "__main__":
    unittest.main()
