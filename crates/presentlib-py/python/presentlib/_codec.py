"""Serialization and registry-driven decoding between Python trees and SDK v1 JSON."""

from __future__ import annotations

import json
from collections.abc import Mapping, Sequence
from typing import TYPE_CHECKING, Any

from ._elements import Bold, Heading, Italic, TableCell
from ._node import (
    _ELEMENT_REGISTRY,
    MAX_DEPTH,
    MAX_NODES,
    Container,
    ContainerMixin,
    Element,
)
from ._slide import Slide
from ._style import format_duration

if TYPE_CHECKING:
    from ._deck import Deck

MAX_SLIDES = 200

_HEADING_LEVELS: dict[str, int] = {f"h{n}": n for n in range(1, 7)}
_KIND_ALIASES: dict[str, type[Element]] = {
    "strong": Bold,
    "em": Italic,
}


class SerializeContext:
    """Tracks deterministic auto-IDs, uniqueness, and Python element-to-ID links."""

    def __init__(self, explicit_ids: set[str]) -> None:
        self.explicit = explicit_ids
        self.used: set[str] = set()
        self.next_num = 1
        self.element_ids: dict[int, str] = {}
        self.node_count = 0

    def allocate(self, prefix: str, explicit: str | None, obj: object | None = None) -> str:
        if explicit is not None:
            if explicit in self.used:
                raise ValueError(f"Duplicate authored ID: {explicit}")
            self.used.add(explicit)
            chosen = explicit
        else:
            while True:
                candidate = f"{prefix}-{self.next_num}"
                self.next_num += 1
                if candidate not in self.used and candidate not in self.explicit:
                    self.used.add(candidate)
                    chosen = candidate
                    break
        if obj is not None:
            self.element_ids[id(obj)] = chosen
        return chosen


def collect_explicit_ids(slides: Sequence[Slide]) -> set[str]:
    explicit: set[str] = set()
    pending: list[tuple[Element | Slide, int]] = [(slide, 0) for slide in slides]
    while pending:
        item, depth = pending.pop()
        if depth > MAX_DEPTH or len(explicit) > MAX_NODES:
            raise ValueError("Authored document exceeds complexity limits")
        if item.id is not None:
            if item.id in explicit:
                raise ValueError(f"Duplicate authored ID: {item.id}")
            explicit.add(item.id)
        if isinstance(item, ContainerMixin):
            pending.extend((child, depth + 1) for child in item.children)
    return explicit


def serialize_deck(deck: Deck) -> tuple[dict[str, Any], dict[int, str]]:
    """Serialize a ``Deck`` to an SDK v1 JSON dict plus element-to-node-ID links."""
    if not deck.slides:
        raise ValueError("Presentation must contain at least one slide")
    if len(deck.slides) > MAX_SLIDES:
        raise ValueError(f"Presentation exceeds {MAX_SLIDES} slides")
    ctx = SerializeContext(collect_explicit_ids(deck.slides))
    doc: dict[str, Any] = {
        "version": 1,
        "title": deck.title,
        "size": deck.size,
        "author": deck.author,
        "theme": deck.theme_name,
        "template": deck.template,
        "stylesheet": deck._effective_stylesheet(),
        "slides": [slide._encode_slide(ctx) for slide in deck.slides],
    }
    if deck.transition is not None:
        doc["transition"] = deck.transition
    if deck.transition_duration is not None:
        doc["transition_duration"] = format_duration(deck.transition_duration)
    return doc, ctx.element_ids


def decode_element(node: Mapping[str, Any]) -> Element:
    """Decode one SDK v1 JSON element node using ``_ELEMENT_REGISTRY``."""
    kind = node["kind"]
    raw_attrs = dict(node.get("attrs", {}))
    common = _extract_common_kwargs(node, raw_attrs)
    children = [decode_element(ch) for ch in node.get("children", ())]

    if kind in _HEADING_LEVELS:
        return _decode_heading(node, raw_attrs, children, common)

    if kind in ("td", "th"):
        return _decode_table_cell(node, raw_attrs, children, common)

    cls = _KIND_ALIASES.get(kind) or _ELEMENT_REGISTRY.get(kind)
    if cls is not None:
        return cls._from_node(node, raw_attrs, children, common)

    # Preserve unrecognized future node kinds without registering or mutating ClassVars.
    return _UnknownElement(*children, kind=kind, attrs=raw_attrs, **common)


def _extract_common_kwargs(node: Mapping[str, Any], raw_attrs: dict[str, Any]) -> dict[str, Any]:
    """Pop the attributes shared by every element out of ``raw_attrs`` as constructor kwargs."""
    return {
        "id": node.get("id"),
        "classes": raw_attrs.pop("class", None),
        "style": raw_attrs.pop("style", None),
        "animate": raw_attrs.pop("animate", None),
        "animate_order": _parse_animate_order(raw_attrs.pop("animate-order", None)),
        "animate_trigger": raw_attrs.pop("animate-trigger", None),
        "animate_duration": raw_attrs.pop("animate-duration", None),
        "animate_delay": raw_attrs.pop("animate-delay", None),
        "animate_dir": raw_attrs.pop("animate-dir", None),
        "placeholder": raw_attrs.pop("placeholder", None),
        "_attach": False,
    }


def _parse_animate_order(raw: str | None) -> int | None:
    """Return the wire ``animate-order`` as an int, or ``None`` if absent or not all digits."""
    if raw and raw.isdigit():
        return int(raw)
    return None


def _text_and_children(node: Mapping[str, Any], children: list[Element]) -> list[Element | str]:
    text = node.get("text", "")
    return ([text] if text else []) + children


def _decode_heading(
    node: Mapping[str, Any],
    raw_attrs: dict[str, Any],
    children: list[Element],
    common: dict[str, Any],
) -> Heading:
    return Heading(
        *_text_and_children(node, children),
        level=_HEADING_LEVELS[node["kind"]],
        attrs=raw_attrs,
        **common,
    )


def _decode_table_cell(
    node: Mapping[str, Any],
    raw_attrs: dict[str, Any],
    children: list[Element],
    common: dict[str, Any],
) -> TableCell:
    return TableCell(
        *_text_and_children(node, children),
        header=(node["kind"] == "th"),
        attrs=raw_attrs,
        **TableCell._extract_spec_kwargs(raw_attrs),
        **common,
    )


class _UnknownElement(Container):
    _register = False

    def __init__(self, *children: Element | str, kind: str, **kwargs: Any) -> None:
        self._node_kind = kind
        super().__init__(*children, **kwargs)

    @property
    def _kind(self) -> str:  # type: ignore[override]
        return self._node_kind


def deserialize_deck(
    deck_cls: type[Deck],
    document: str,
    *,
    assets: Mapping[str, bytes] | None = None,
) -> Deck:
    """Reconstruct a mutable ``Deck`` from SDK v1 JSON authored intent."""
    data = json.loads(document)
    deck = deck_cls(
        data["title"],
        size=data.get("size"),
        author=data.get("author"),
        theme=data.get("theme"),
        template=data.get("template"),
        stylesheet=data.get("stylesheet", ""),
        transition=data.get("transition"),
        transition_duration=data.get("transition_duration"),
        assets=assets,
    )
    deck.slides.extend(_decode_slide(slide_data) for slide_data in data.get("slides", ()))
    return deck


def _decode_slide(slide_data: Mapping[str, Any]) -> Slide:
    slide_attrs = dict(slide_data.get("attrs", {}))
    # The wire ``fade`` flag is shorthand for ``transition="fade"``.
    transition = slide_data.get("transition") or ("fade" if slide_data.get("fade") else None)
    slide = Slide(
        id=slide_data.get("id"),
        notes=slide_data.get("notes", ""),
        layout=slide_data.get("layout"),
        transition=transition,
        transition_duration=slide_data.get("transition_duration"),
        transition_dir=slide_data.get("transition_dir"),
        advance_on_click=slide_data.get("advance_on_click"),
        advance_after=slide_data.get("advance_after"),
        classes=slide_attrs.pop("class", None),
        style=slide_attrs.pop("style", None),
        background=slide_attrs.pop("background", None),
        padding=slide_attrs.pop("padding", None),
        gap=slide_attrs.pop("gap", None),
    )
    for child in slide_data.get("children", ()):
        slide.append(decode_element(child))
    return slide
