"""Tests for declarative spec validation, JSON Schema, and serialization."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from pydantic import ValidationError

from presentlib import Deck, Row, Stat, Text

ROOT = Path(__file__).resolve().parent.parent


def test_json_schema_exports_all_components():
    schema = Deck.model_json_schema()
    assert schema["type"] == "object"
    defs = schema.get("$defs", {})
    for name in ("Slide", "Row", "Column", "Grid", "Stack", "Text", "Bullets", "Chart", "Table", "Stat", "Callout", "Legend", "StackedBars", "Donut", "Process"):
        assert name in defs, f"Missing {name} in JSON Schema $defs"


def test_examples_load_and_roundtrip():
    for fname in ("proposal_sample.yaml",):
        deck = Deck.load(ROOT / "examples" / fname)
        assert len(deck.slides) >= 1
        dumped_json = deck.to_json()
        reloaded = Deck.from_data(json.loads(dumped_json))
        assert len(reloaded.slides) == len(deck.slides)
        assert reloaded.title == deck.title


def test_python_builder_builds_valid_deck():
    deck = Deck(title="Test", theme="default")
    deck.slide(
        Row(
            Text("Hello", style="title"),
            Stat("42", "answers", value_color="primary"),
        )
    )
    assert len(deck.slides) == 1
    assert deck.slides[0].children[0].type == "row"


def test_unknown_field_rejected():
    with pytest.raises(ValidationError):
        Deck.from_data({"slides": [{"children": [{"type": "text", "text": "hi", "bogus": 1}]}]})
