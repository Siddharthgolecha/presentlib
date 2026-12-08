"""Unit tests for the presentlib CSS-like stylesheet parser and cascade."""

from __future__ import annotations

from presentlib import Box, Deck, Row, Stat, Text, render_deck
from presentlib.css import Stylesheet, compute_node_style, ElementInfo, Gradient, Shadow
from presentlib.layout import Engine
from presentlib.theme import get_theme


def test_css_specificity_combinators_and_vars():
    ss = Stylesheet()
    ss.add_css("""
        :root { --accent: #0F62FE; --pad: 14pt; }
        text { color: #333333; font-size: 14pt; }
        row > .title { font-size: 28pt; color: var(--accent); }
        .card .muted { color: #888888; }
        #hero { font-size: 42pt; }
        .box-card {
            background: linear-gradient(135deg, #0F62FE, #A56EFF);
            border: 1.5pt dashed #000000;
            border-radius: 10pt;
            box-shadow: 0 4pt 12pt rgba(0, 0, 0, 0.25);
            padding: var(--pad) 20pt;
            opacity: 0.9;
            transform: rotate(5deg);
        }
    """)
    theme = get_theme("default")
    base_vars = ss.merge_theme_vars(theme)

    row_el = ElementInfo(tag="row", id=None, classes=frozenset(), index=0, sibling_count=1)
    title_el = ElementInfo(tag="text", id="hero", classes=frozenset({"title"}), index=0, sibling_count=1, parent=row_el)
    cs, _ = compute_node_style(title_el, ss, base_vars, None)
    assert cs.font_size == 42.0
    assert cs.color == "#0F62FE"

    card_el = ElementInfo(tag="box", id=None, classes=frozenset({"box-card"}), index=0, sibling_count=1)
    card_cs, _ = compute_node_style(card_el, ss, base_vars, None)
    assert isinstance(card_cs.background, Gradient)
    assert card_cs.background.angle == 135.0
    assert card_cs.border_width == 1.5
    assert card_cs.border_style == "dashed"
    assert card_cs.border_radius == 10.0
    assert isinstance(card_cs.box_shadow, Shadow)
    assert card_cs.box_shadow.alpha == 0.25
    assert card_cs.padding == (14.0, 20.0, 14.0, 20.0)
    assert card_cs.opacity == 0.9
    assert card_cs.rotate == 5.0


def test_css_typography_inheritance_and_pseudo_classes():
    ss = Stylesheet()
    ss.add_css("""
        .card { color: #FFFFFF; font-size: 18pt; }
        text:first-child { font-weight: bold; }
        text:last-child { color: #D0E2FF; }
    """)
    deck = Deck(
        theme="default",
        slides=[
            {
                "children": [
                    Box(
                        Text("Heading"),
                        Text("Subtitle"),
                        class_="card",
                    )
                ]
            }
        ],
    )
    eng = Engine(get_theme("default"), stylesheet=ss)
    placed = eng.layout_slide(deck.slides[0])
    texts = [p for p in placed if p.node.type == "text"]
    assert len(texts) == 2
    assert texts[0].style.color == "#FFFFFF"
    assert texts[0].style.font_weight == "bold"
    assert texts[0].style.font_size == 18.0
    assert texts[1].style.color == "#D0E2FF"
    assert texts[1].style.font_size == 18.0


def test_css_box_layout_and_ooxml_visuals(tmp_path):
    deck = Deck(
        theme="default",
        css="""
            .row-wrap { display: flex; flex-direction: row; gap: 16pt; }
            .card {
                flex: 1;
                padding: 16pt;
                border-radius: 8pt;
                background: linear-gradient(90deg, #0F62FE, #003A6D);
                box-shadow: 0 4pt 10pt rgba(0, 0, 0, 0.2);
                color: #FFFFFF;
            }
        """,
        slides=[
            {
                "children": [
                    Box(
                        Box(Text("Card A"), class_="card"),
                        Box(Text("Card B"), class_="card"),
                        class_="row-wrap",
                    )
                ]
            }
        ],
    )
    out = tmp_path / "css_cards.pptx"
    warnings = render_deck(deck, out, strict=True)
    assert warnings == []
    assert out.is_file()
