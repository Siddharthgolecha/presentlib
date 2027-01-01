"""Exercise the redesigned public API from an installed wheel."""

import json
import sys
import unittest
from io import BytesIO
from threading import Event, Thread
from xml.etree import ElementTree
from zipfile import ZipFile

import presentlib as pl
from presentlib import (
    ChartData,
    ChartSeries,
    Deck,
    SourceProject,
    TableData,
)
from presentlib.data import chart_from_records, table_from_records
from presentlib_rs import compile_request


class AuthoringTests(unittest.TestCase):
    def test_other_python_thread_runs_during_compile(self) -> None:
        deck = Deck("Thread progress")
        for index in range(160):
            with deck.slide():
                pl.text(f"Slide {index}")
        ready, start, completed, progressed = (Event() for _ in range(4))

        def observer() -> None:
            ready.set()
            start.wait()
            if not completed.is_set():
                progressed.set()

        worker = Thread(target=observer)
        worker.start()
        ready.wait()
        interval = sys.getswitchinterval()
        try:
            sys.setswitchinterval(10)
            start.set()
            result = deck.compile(outputs=("pptx", "svg", "layout"))
        finally:
            completed.set()
            sys.setswitchinterval(interval)
            worker.join()
        self.assertEqual(result.slide_count, 160)
        self.assertTrue(progressed.is_set())

    def test_context_mutation_reorder_and_json_roundtrip(self) -> None:
        deck = Deck("One")
        with deck.slide(id="first") as first:
            first.notes = "Kept after reorder"
            pl.row(pl.text("Independent"), gap=12)
        second = deck.slide(id="second")
        deck.slides.move(first, 0)
        self.assertEqual([s.id for s in deck.slides], ["first", "second"])
        self.assertEqual(first.notes, "Kept after reorder")

        with first:
            editable = pl.text("Edited", id="editable", color="#123456", left=14, top=30)
        original = deck.compile(outputs=("svg", "layout"))
        editable.text = "Updated"
        updated = deck.compile(outputs=("svg", "layout"))
        assert original.svgs and updated.svgs
        self.assertIn("Edited", original.svgs[0])
        self.assertIn("Updated", updated.svgs[0])
        self.assertNotIn("Updated", updated.svgs[1])
        self.assertIsNotNone(updated.box_of(editable))

        # Duplicate explicit ID rejected cleanly at compile time
        with second:
            dup = pl.text("duplicate", id="editable")
        with self.assertRaises(ValueError):
            deck.compile(outputs=("lint",))
        second.remove(dup)

        # Round-trip JSON preserves authored intent
        encoded = deck.to_json()
        restored = Deck.from_json(encoded)
        self.assertEqual(restored.to_json(), encoded)

    def test_rich_text_math_codeblock_and_markdown(self) -> None:
        deck = Deck("Technical", transition="fade")
        with deck.slide():
            title = pl.h1("Overview", animate="appear")
            pl.p("Revenue grew ", pl.b("+24%"), " ", pl.span("YoY", color="#17665b"))
            pl.math(r"x^2 + y^2 = z^2", size=22)
            pl.codeblock("def f(x): return x * 2", lang="python", line_numbers=True)
            pl.md(
                """
                ## Takeaways
                - **Fast** compile
                - *Editable* slides
                """
            )
        result = deck.compile(outputs=("pptx", "svg", "layout"))
        assert result.pptx and result.svgs
        self.assertIsNotNone(result.box_of(title))
        self.assertIn("+24%", result.svgs[0])
        self.assertIn("Takeaways", result.svgs[0])
        with ZipFile(BytesIO(result.pptx)) as archive:
            slide_xml = archive.read("ppt/slides/slide1.xml").decode("utf-8")
            self.assertIn("<p:transition", slide_xml)
            self.assertIn("m:oMath", slide_xml)

    def test_deterministic_ids_and_empty_decks(self) -> None:
        first = Deck("Same")
        second = Deck("Same")
        for deck in (first, second):
            with deck.slide():
                pl.text("Manual", id="p-2")
                pl.text("Automatic")
        self.assertEqual(first.to_json(), second.to_json())
        first.slides.clear()
        with self.assertRaises(ValueError):
            first.compile(outputs=("lint",))

    def test_chart_and_workbook(self) -> None:
        data = chart_from_records(
            iter(
                [
                    {"city": 'Paris, "France"', "Zulu": 1.25, "Alpha": 3},
                    {"city": "東京", "Zulu": 2.5, "Alpha": 4},
                ]
            ),
            category="city",
            series=("Zulu", "Alpha"),
        )
        deck = Deck("Sales")
        with deck.slide():
            pl.h1("Sales")
            chart_el = pl.chart(data, height=200)
        chart_el.data = ChartData(
            data.categories, [data.series[0], ChartSeries("Alpha", [5, 4])]
        )
        result = deck.compile(outputs=("pptx", "layout"))
        assert result.layout and result.pptx
        self.assertEqual(result.layout.slides[0].index, 1)
        with ZipFile(BytesIO(result.pptx)) as archive:
            chart_part = next(
                name
                for name in archive.namelist()
                if name.startswith("ppt/charts/chart") and name.endswith(".xml")
            )
            chart_xml = ElementTree.fromstring(archive.read(chart_part))
            series = chart_xml.findall(".//{*}ser")
            self.assertEqual(
                [item.findtext("{*}tx//{*}v") for item in series], ["Zulu", "Alpha"]
            )
            self.assertEqual(
                [item.text for item in series[0].findall("{*}cat//{*}pt/{*}v")],
                ['Paris, "France"', "東京"],
            )
        wire = json.loads(
            compile_request(
                json.dumps(
                    {
                        "version": 1,
                        "outputs": ["lint"],
                        "input": {"type": "document", "document": json.loads(deck.to_json())},
                    }
                )
            )
        )
        self.assertFalse(wire["ok"])

    def test_source_project_and_table_adapter(self) -> None:
        table = table_from_records(
            [{"region": "East", "plan": 100}, {"region": "West", "plan": 104}],
            columns=("region", "plan"),
        )
        self.assertIsInstance(table, TableData)
        project = SourceProject(
            "deck.html", {"deck.html": "<deck><slide><h1>Hi</h1></slide></deck>"}
        )
        result = project.compile(outputs=("svg", "lint"), strict=True)
        self.assertTrue(result.ok)
        assert result.svgs
        self.assertIn("Hi", result.svgs[0])


if __name__ == "__main__":
    unittest.main()
