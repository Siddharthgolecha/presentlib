"""Tests for layout engine bounds, overflow detection, and autofit."""

from __future__ import annotations

from pathlib import Path

from presentlib import Column, Deck, Grid, Row, Stack, Text, lint_deck
from presentlib.layout import Engine
from presentlib.theme import get_theme

ROOT = Path(__file__).resolve().parent.parent


def test_examples_have_no_layout_warnings():
    for fname in ("proposal_sample.yaml",):
        path = ROOT / "examples" / fname
        deck = Deck.load(path)
        warnings = lint_deck(deck, base_dir=path.parent)
        assert warnings == [], f"{fname} emitted warnings: {warnings}"


def test_all_placed_boxes_within_slide_bounds():
    deck = Deck.load(ROOT / "examples" / "proposal_sample.yaml")
    eng = Engine(get_theme(deck.theme), base_dir=ROOT / "examples")
    placed = eng.layout_slide(deck.slides[0])
    assert len(placed) > 10
    for item in placed:
        b = item.box
        assert b.x >= -0.5
        assert b.y >= -0.5
        assert b.right <= 960.5
        assert b.bottom <= 540.5


def test_text_autofit_shrinks_to_fit():
    deck = Deck(theme="default")
    slide = deck.slide(
        Text(
            "This is a deliberately long paragraph that should shrink to fit inside a small fixed box.",
            width=120,
            height=40,
            size=24,
            autofit=True,
        )
    )
    eng = Engine(get_theme(deck.theme))
    placed = eng.layout_slide(slide)
    assert eng.warnings == []
    assert placed[0].data.get("size", 24) < 24


def test_text_overflow_warns_without_autofit():
    deck = Deck(theme="default")
    deck.slide(
        Text(
            "Word " * 40,
            width=100,
            height=30,
            size=16,
            autofit=False,
        )
    )
    warnings = lint_deck(deck)
    assert any("overflows" in w for w in warnings)


def test_grid_and_stack_layout():
    deck = Deck(theme="default")
    s = deck.slide(
        Grid(
            Text("A", span=4, fill="surface"),
            Text("B", span=8, fill="primary_pale"),
            columns=12,
            gap=10,
        ),
        Stack(
            Text("Base", fill="surface"),
            Text("Overlay", align="center", valign="middle"),
            height=80,
        ),
    )
    eng = Engine(get_theme(deck.theme))
    placed = eng.layout_slide(s)
    assert eng.warnings == []
    assert len(placed) >= 4


def test_donut_auto_fits_center_text_inside_hole():
    from presentlib import Donut

    deck = Deck(theme="default")
    s = deck.slide(
        Donut(
            [14, 10, 1],
            width=140,
            height=140,
            hole=60,
            center="96%",
            center_size=48,
            center_label="Reported >=30% productivity gain",
            center_label_size=16,
        )
    )
    eng = Engine(get_theme(deck.theme))
    placed = eng.layout_slide(s)
    assert eng.warnings == []
    texts = [p for p in placed if p.node.type == "text"]
    assert len(texts) == 1
    assert texts[0].node.text[0]["size"] < 48
    assert texts[0].node.text[2]["size"] < 16
