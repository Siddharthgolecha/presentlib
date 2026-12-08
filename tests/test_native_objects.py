"""Verify every composite compiles to a single native, editable PPTX object."""

from __future__ import annotations

from pathlib import Path

from lxml import etree
from PIL import Image as PILImage
from pptx import Presentation
from pptx.oxml.ns import qn

from presentlib import (
    BarRow,
    BarSeries,
    Callout,
    CalloutItem,
    CalloutList,
    Column,
    Deck,
    Image,
    Legend,
    Row,
    StackedBars,
    Stat,
    render_deck,
)


def test_single_native_objects_counts(tmp_path: Path):
    img_path = tmp_path / "avatar.png"
    PILImage.new("RGB", (120, 120), color=(15, 98, 254)).save(img_path)

    deck = Deck(
        theme="default",
        css="""
            .avatar { border-radius: 60pt; width: 60pt; height: 60pt; }
        """,
        slides=[
            {
                "children": [
                    # 1. Unstyled Row/Column -> 0 wrapper shapes
                    Row(
                        # 2. Stat -> 1 native TextBox (not 3)
                        Stat("88.8%", "positive", detail="across 5 dims", layout="inline"),
                        # 3. Legend -> 1 native TextBox (not 6)
                        Legend([("A", "primary"), ("B", "purple"), ("C", "navy")]),
                    ),
                    # 4. Callout -> 1 native 1x2 Table (not 3 textboxes)
                    Callout("91%", "Cross-team impact", "10 of 11 teams."),
                    # 5. StackedBars -> 1 native c:chart (not 15 rectangles)
                    StackedBars(
                        series=[BarSeries(name="Yes", color="primary"), BarSeries(name="No", color="neutral")],
                        rows=[BarRow(label="Ease", values=[76, 24]), BarRow(label="Speed", values=[60, 40])],
                        height=140,
                    ),
                    # 6. Rounded Image -> 1 native p:pic with ellipse prstGeom
                    Image(str(img_path), class_="avatar"),
                ]
            }
        ],
    )
    out = tmp_path / "native.pptx"
    warnings = render_deck(deck, out, strict=True)
    assert warnings == []

    prs = Presentation(str(out))
    shapes = list(prs.slides[0].shapes)
    # Exact total objects on slide: 1 Stat + 1 Legend + 1 Callout (table) + 1 StackedBars (chart) + 1 Image = 5!
    assert len(shapes) == 5

    text_shapes = [s for s in shapes if s.has_text_frame]
    table_shapes = [s for s in shapes if s.has_table]
    chart_shapes = [s for s in shapes if s.has_chart]
    pic_shapes = [s for s in shapes if s.shape_type == 13]

    assert len(text_shapes) == 2
    assert len(table_shapes) == 1
    assert len(table_shapes[0].table.rows) == 1
    assert len(table_shapes[0].table.columns) == 2
    assert len(chart_shapes) == 1
    assert len(pic_shapes) == 1

    pic_xml = etree.tostring(pic_shapes[0]._element, encoding="unicode")
    assert 'prst="ellipse"' in pic_xml


def test_stacked_bars_shapes_mode(tmp_path: Path):
    deck = Deck(
        theme="default",
        slides=[
            {
                "children": [
                    StackedBars(
                        mode="shapes",
                        series=[BarSeries(name="Yes", color="primary"), BarSeries(name="No", color="neutral")],
                        rows=[BarRow(label="Ease", values=[76, 24], total="100%")],
                        height=80,
                    )
                ]
            }
        ],
    )
    out = tmp_path / "bars_shapes.pptx"
    render_deck(deck, out, strict=True)
    prs = Presentation(str(out))
    shapes = list(prs.slides[0].shapes)
    assert not any(s.has_chart for s in shapes)
    all_text = "\n".join(s.text_frame.text for s in shapes if s.has_text_frame)
    assert "Ease" in all_text
    assert "100%" in all_text


def test_callout_list_and_above_bar_native_chart(tmp_path: Path):
    deck = Deck(
        theme="default",
        slides=[
            {
                "children": [
                    StackedBars(
                        label_position="above",
                        gap_width=110,
                        value_format="{value}%",
                        min_label_fraction=0.10,
                        height=180,
                        series=[
                            BarSeries(name="Agree", color="primary"),
                            BarSeries(name="Neutral", color="neutral", show_values=False),
                            BarSeries(name="Disagree", color="red"),
                        ],
                        rows=[
                            BarRow(label="Ease", values=[76, 20, 4], total="96%"),
                            BarRow(label="Speed", values=[60, 25, 15], total="85%"),
                        ],
                    ),
                    CalloutList(
                        [
                            CalloutItem("91%", "Cross-team", "10 of 11 teams."),
                            CalloutItem("86%", "Early value", "6 of 7 respondents."),
                            CalloutItem("100%", "Usability", "All positive."),
                        ],
                        gap=14,
                        title_gap=2,
                    ),
                ]
            }
        ],
    )
    out = tmp_path / "v03_native.pptx"
    warnings = render_deck(deck, out, strict=True)
    assert warnings == []

    prs = Presentation(str(out))
    shapes = list(prs.slides[0].shapes)

    # 1 native chart with c:manualLayout, per-series c:dLbls, and deleted tiny point (4%)
    charts = [s.chart for s in shapes if s.has_chart]
    assert len(charts) == 1
    chart_xml = etree.tostring(charts[0]._chartSpace, encoding="unicode")
    assert "manualLayout" in chart_xml
    assert '<c:delete val="1"/>' in chart_xml  # 4% < 0.10 suppressed on Disagree series
    assert charts[0].category_axis.visible is False
    assert charts[0].value_axis.visible is False

    # Above-bar labels & totals present as native textboxes
    all_text = "\n".join(s.text_frame.text for s in shapes if s.has_text_frame)
    assert "Ease" in all_text
    assert "96%" in all_text
    assert "85%" in all_text

    # CalloutList compiled into ONE native 3x2 table
    tables = [s.table for s in shapes if s.has_table]
    assert len(tables) == 1
    assert len(tables[0].rows) == 3
    assert len(tables[0].columns) == 2
    assert tables[0].cell(0, 0).text == "91%"
    assert "Cross-team" in tables[0].cell(0, 1).text
