"""Exercise the public API from an installed wheel."""

import itertools
import json
import sys
import unittest
from dataclasses import FrozenInstanceError
from io import BytesIO
from threading import Event, Thread
from xml.etree import ElementTree
from zipfile import ZipFile

from presentlib import (
    Chart,
    ChartData,
    ChartHandle,
    ChartSeries,
    Frame,
    Presentation,
    Row,
    Slide,
    SourceProject,
    Table,
    TableData,
    Text,
    TextHandle,
    TextStyle,
)
from presentlib.data import chart_from_records, table_from_records
from presentlib_rs import compile_request


class AuthoringTests(unittest.TestCase):
    def test_other_python_thread_runs_during_compile(self):
        deck = Presentation("Thread progress")
        deck.slides.extend(Slide(Text(f"Slide {index}")) for index in range(160))
        ready, start, completed, progressed = (Event() for _ in range(4))

        def observer():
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

    def test_batch_is_atomic_and_preserves_order(self):
        deck = Presentation("Batch")
        handles = deck.slides.extend(Slide(Text(str(index))) for index in range(50))
        self.assertEqual(len(handles), 50)
        self.assertEqual(
            [slide.id for slide in deck.slides], [slide.id for slide in handles]
        )
        before = deck.to_json()
        with self.assertRaises(ValueError):
            deck.slides.extend([Slide(id="new"), Slide(id=handles[0].id)])
        self.assertEqual(deck.to_json(), before)
        handles[0].children.extend([Text("Next"), Text("Last")])
        self.assertEqual(len(handles[0].children), 3)

    def test_reuse_reorder_and_stale_handles(self):
        spec = Row(Text("Independent"), gap=12)
        deck = Presentation("One")
        first = deck.slides.append(Slide(spec, id="first"))
        second = deck.slides.insert(0, Slide(spec, id="second"))
        self.assertEqual([slide.id for slide in deck.slides], ["second", "first"])
        first.notes = "Kept after reorder"
        deck.slides.move(first, 0)
        self.assertEqual(first.notes, "Kept after reorder")
        child = first.children.append(Text("Edited", id="editable"))
        assert isinstance(child, TextHandle)
        child.set_style(TextStyle(color="#123456"))
        child.set_frame(Frame(left=14, top=30))
        original = deck.compile(outputs=("svg",))
        child.text = "Updated"
        updated = deck.compile(outputs=("svg",))
        assert original.svgs and updated.svgs
        self.assertIn("Edited", original.svgs[0])
        self.assertIn("Updated", updated.svgs[0])
        self.assertNotIn("Updated", updated.svgs[1])
        before = deck.to_json()
        with self.assertRaises(ValueError):
            second.children.append(Text("duplicate", id="editable"))
        with self.assertRaises(ValueError):
            second.children.remove(child)
        other = Presentation("Other")
        with self.assertRaises(ValueError):
            other.slides.append(Slide()).children.remove(child)
        self.assertEqual(before, deck.to_json())
        first.children.remove(child)
        replacement = first.children.append(Text("Replacement", id="editable"))
        self.assertEqual(replacement.id, child.id)
        with self.assertRaises(ReferenceError):
            child.text = "Stale"
        deck.slides.remove(first)
        deck.slides.append(Slide(id="first"))
        with self.assertRaises(ReferenceError):
            len(first.children)
        self.assertEqual(
            Presentation.from_json(deck.to_json()).to_json(), deck.to_json()
        )
        with self.assertRaises(FrozenInstanceError):
            spec.gap = 21

    def test_deterministic_ids_and_empty_documents(self):
        first = Presentation("Same")
        second = Presentation.from_json(first.to_json())
        for deck in [first, second]:
            deck.slides.append(Slide(Text("Manual", id="p-2"), Text("Automatic")))
        self.assertEqual(first.to_json(), second.to_json())
        first.slides.remove(first.slides[0])
        self.assertEqual(len(first.slides), 0)

    def test_chart_and_workbook(self):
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
        deck = Presentation("Sales")
        slide = deck.slides.append(Slide(Text("Sales", heading=True)))
        chart = slide.children.append(Chart(data, frame=Frame(height=200)))
        assert isinstance(chart, ChartHandle)
        chart.data = ChartData(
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
                list(data.categories),
            )
            self.assertEqual(
                [float(item.text) for item in series[1].findall("{*}val//{*}pt/{*}v")],
                [5, 4],
            )
            book = next(name for name in archive.namelist() if name.endswith(".xlsx"))
            with ZipFile(BytesIO(archive.read(book))) as workbook:
                xml = b"".join(
                    workbook.read(name)
                    for name in workbook.namelist()
                    if name.endswith(".xml")
                )
                self.assertIn(b"Paris,", xml)
                self.assertIn("東京".encode(), xml)
                self.assertLess(xml.index(b"Zulu"), xml.index(b"Alpha"))
        wire = {
            "version": 1,
            "input": {"type": "document", "document": json.loads(deck.to_json())},
        }
        self.assertFalse(json.loads(compile_request(json.dumps(wire)))["ok"])
        wire["require"] = ["structured-chart-data"]
        self.assertTrue(json.loads(compile_request(json.dumps(wire)))["ok"])

    def test_data_validation_and_source(self):
        for invalid in [float("nan"), float("inf"), None, True, "2"]:
            with self.assertRaises((TypeError, ValueError)):
                ChartSeries("Bad", iter([invalid]))
        with self.assertRaises(ValueError):
            ChartSeries("Too long", itertools.repeat(1))
        with self.assertRaises(ValueError):
            TableData([["a", "b"], ["c"]])
        with self.assertRaises(TypeError):
            TableData(["not a row"])
        table = table_from_records(
            [{"name": "East", "units": None}], columns=("name", "units")
        )
        self.assertEqual(table.rows, (("name", "units"), ("East", "")))
        deck = Presentation("Table")
        deck.slides.append(Slide(Table(table)))
        self.assertIsNone(deck.compile(outputs=("lint",)).pptx)
        files = {"deck.html": "<deck><slide><p>Literal source</p></slide></deck>"}
        project = SourceProject("deck.html", files)
        files.clear()
        result = project.compile(outputs=("svg",))
        self.assertIn("Literal source", result._repr_svg_())


if __name__ == "__main__":
    unittest.main()
