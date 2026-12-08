"""Integration tests for native .pptx rendering and round-trip inspection."""

from __future__ import annotations

from pathlib import Path

from lxml import etree
from pptx import Presentation
from pptx.oxml.ns import qn

from presentlib import Bullets, Chart, ChartSeries, Deck, Divider, Table, Text, render_deck

ROOT = Path(__file__).resolve().parent.parent


def test_render_proposal_sample_with_table_bullets_and_process(tmp_path: Path):
    spec_path = ROOT / "examples" / "proposal_sample.yaml"
    deck = Deck.load(spec_path)
    out = tmp_path / "proposal_sample.pptx"
    warnings = render_deck(deck, out, base_dir=spec_path.parent, strict=True)
    assert warnings == []

    prs = Presentation(str(out))
    assert len(prs.slides) == 2

    slide2 = prs.slides[1]
    tables = [s.table for s in slide2.shapes if s.has_table]
    assert len(tables) == 1
    tbl = tables[0]
    assert len(tbl.rows) == 4
    assert len(tbl.columns) == 3
    assert tbl.cell(0, 0).text == "Metric"
    assert tbl.cell(1, 2).text == "0.0%"


def test_render_rich_text_chart_and_divider(tmp_path: Path):
    deck = Deck(title="Rich", theme="plex")
    deck.slide(
        Text("H_{2}O and x^{2} with [link](https://example.com) and {primary:**accent**}", size=18),
        Divider(color="primary", thickness=2.0, dash=True),
        Bullets(["First **bold** item", "Second *italic* item"], marker="bullet"),
        Chart(
            kind="column",
            categories=["Q1", "Q2", "Q3"],
            series=[ChartSeries(name="Revenue", values=[10, 20, 30], color="primary")],
            show_values=True,
            legend="bottom",
            height=220,
        ),
        Table(columns=["A", "B"], rows=[["1", "2"]], borders="all"),
    )
    out = tmp_path / "rich.pptx"
    warnings = render_deck(deck, out, strict=True)
    assert warnings == []

    prs = Presentation(str(out))
    slide = prs.slides[0]
    assert any(s.has_chart for s in slide.shapes)
    assert any(s.has_table for s in slide.shapes)
    # Check hyperlink & superscript/subscript XML in first text box
    xml_str = etree.tostring(slide.shapes[0]._element, encoding="unicode")
    assert "baseline=\"-25000\"" in xml_str
    assert "baseline=\"30000\"" in xml_str
    assert "hlinkClick" in xml_str
