from __future__ import annotations

import dataclasses
import unittest
from datetime import date
from decimal import Decimal

from presentlib import Axis, ChartItem, ErrorBars, RefLine, Trendline
from presentlib._data_types import ChartData, ChartSeries, TableData


class ChartSeriesTests(unittest.TestCase):
    def test_bool_is_not_a_number(self) -> None:
        with self.assertRaises(TypeError):
            ChartSeries("A", [1, True])

    def test_non_finite_values_rejected(self) -> None:
        for bad in (float("nan"), float("inf"), float("-inf"), Decimal("NaN")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                ChartSeries("A", [1, bad])

    def test_overflow_is_value_error(self) -> None:
        with self.assertRaises(ValueError):
            ChartSeries("A", [10**400])

    def test_text_values_rejected(self) -> None:
        with self.assertRaises(ValueError):
            ChartSeries("A", "12")
        with self.assertRaises(TypeError):
            ChartSeries("A", ["1"])

    def test_bad_literal_rejected(self) -> None:
        with self.assertRaises(ValueError):
            ChartSeries("A", [1], kind="bogus")
        with self.assertRaises(ValueError):
            ChartSeries("A", [1], axis="middle")

    def test_blank_and_unprintable_names_rejected(self) -> None:
        for bad in ("", "  ", "a\nb"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                ChartSeries(bad, [1])

    def test_generator_and_decimal_inputs(self) -> None:
        series = ChartSeries("A", (v for v in (1, Decimal("2.5"))))
        self.assertEqual(series.values, (1.0, 2.5))
        self.assertTrue(all(isinstance(v, float) for v in series.values))

    def test_trendlines_accept_generators(self) -> None:
        series = ChartSeries("A", [1], trendlines=(t for t in [Trendline()]))
        self.assertEqual(series.trendlines, (Trendline(),))

    def test_keyword_only_options(self) -> None:
        with self.assertRaises(TypeError):
            ChartSeries("A", [1], "#fff")  # type: ignore[misc]

    def test_frozen_and_replace(self) -> None:
        series = ChartSeries("A", [1])
        with self.assertRaises(dataclasses.FrozenInstanceError):
            series.name = "B"  # type: ignore[misc]
        self.assertEqual(dataclasses.replace(series, color="#fff").color, "#fff")


class ChartDataTests(unittest.TestCase):
    def test_wrong_length_series_rejected(self) -> None:
        with self.assertRaises(ValueError):
            ChartData(["a", "b"], [ChartSeries("A", [1])])

    def test_empty_inputs_rejected(self) -> None:
        with self.assertRaises(ValueError):
            ChartData([], [ChartSeries("A", [])])
        with self.assertRaises(ValueError):
            ChartData(["a"], [])

    def test_series_must_be_chart_series(self) -> None:
        with self.assertRaises(TypeError):
            ChartData(["a"], [{"name": "A", "values": [1]}])  # type: ignore[list-item]

    def test_bad_category_labels_rejected(self) -> None:
        for bad in ("", "a\tb", 3):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                ChartData([bad], [ChartSeries("A", [1])])  # type: ignore[list-item]

    def test_generators_and_date_categories(self) -> None:
        data = ChartData(
            (c for c in [date(2026, 1, 2), "b"]),
            (ChartSeries("A", [1, 2]) for _ in range(2)),
        )
        self.assertEqual(data.categories, ("2026-01-02", "b"))
        self.assertEqual(len(data.series), 2)

    def test_to_dict_golden(self) -> None:
        data = ChartData(
            ["Q1", "Q2"],
            [
                ChartSeries("Plain", [1, 2.5]),
                ChartSeries(
                    "Styled",
                    [Decimal(3), 4],
                    color="#17665b",
                    kind="line",
                    axis="right",
                    smooth=True,
                    marker="circle",
                    format="0.0",
                    show_values=False,
                    trendlines=[Trendline("linear", dashed=False, display_r2=True)],
                    error_bars=ErrorBars("fixed", value=5, plus=[1, 2.5]),
                ),
            ],
        )
        self.assertEqual(
            data.to_dict(),
            {
                "categories": ["Q1", "Q2"],
                "series": [
                    {"name": "Plain", "values": [1.0, 2.5]},
                    {
                        "name": "Styled",
                        "values": [3.0, 4.0],
                        "color": "#17665b",
                        "kind": "line",
                        "axis": "right",
                        "smooth": True,
                        "marker": "circle",
                        "format": "0.0",
                        "show_values": False,
                        "trendlines": [
                            {"kind": "linear", "dashed": False, "display_r2": True}
                        ],
                        "error_bars": {
                            "kind": "fixed",
                            "value": 5,
                            "plus": [1, 2.5],
                            "direction": "both",
                        },
                    },
                ],
            },
        )


class TableDataTests(unittest.TestCase):
    def test_ragged_rows_rejected(self) -> None:
        with self.assertRaises(ValueError):
            TableData([["a", "b"], ["c"]])

    def test_empty_table_and_rows_rejected(self) -> None:
        with self.assertRaises(ValueError):
            TableData([])
        with self.assertRaises(ValueError):
            TableData([[]])

    def test_non_finite_cells_rejected(self) -> None:
        for bad in (float("nan"), float("inf"), Decimal("NaN")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                TableData([[bad]])

    def test_unsupported_cell_rejected(self) -> None:
        with self.assertRaises(TypeError):
            TableData([[object()]])

    def test_text_rows_rejected(self) -> None:
        with self.assertRaises(ValueError):
            TableData(["ab"])
        with self.assertRaises(ValueError):
            TableData("ab")  # type: ignore[arg-type]

    def test_cells_are_stringified_and_generators_accepted(self) -> None:
        table = TableData(
            (c for c in row)
            for row in [["a", 1, 2.5], [None, Decimal("1.5"), date(2026, 1, 2)]]
        )
        self.assertEqual(
            table.rows, (("a", "1", "2.5"), ("", "1.5", "2026-01-02"))
        )


class ChartSpecTests(unittest.TestCase):
    def test_axis_preserves_int_and_float(self) -> None:
        attrs = Axis(min=1_000_000, max=2.5, major_unit=10).to_attrs()
        self.assertEqual(
            attrs, {"pos": "left", "min": "1000000", "max": "2.5", "major-unit": "10"}
        )

    def test_error_bars_preserve_int_and_float(self) -> None:
        bars = ErrorBars("custom", value=5, plus=[1, 2.5], minus=(3,))
        self.assertEqual(
            bars.to_dict(),
            {
                "kind": "custom",
                "value": 5,
                "plus": [1, 2.5],
                "minus": [3],
                "direction": "both",
            },
        )
        self.assertIsInstance(bars.to_dict()["value"], int)

    def test_ref_line_and_chart_item_attrs(self) -> None:
        self.assertEqual(
            RefLine(110, label_size=12).to_attrs(),
            {"value": "110", "label-size": "12pt"},
        )
        self.assertEqual(
            ChartItem("Leaf", 25, path=["Root", "Branch"]).to_attrs(),
            {"label": "Leaf", "value": "25", "path": "Root/Branch"},
        )

    def test_bad_literals_and_bools_rejected(self) -> None:
        for factory in (
            lambda: Axis(pos="middle"),
            lambda: Trendline("bogus"),
            lambda: ErrorBars(direction="sideways"),
            lambda: RefLine(1, axis="z"),
        ):
            with self.subTest(factory=factory), self.assertRaises(ValueError):
                factory()
        for factory in (
            lambda: Axis(min=True),
            lambda: ErrorBars(plus=[True]),
            lambda: RefLine(True),
        ):
            with self.subTest(factory=factory), self.assertRaises(TypeError):
                factory()


if __name__ == "__main__":
    unittest.main()
