"""Python-owned mutable ``Deck`` with single-shot Rust compilation."""

from __future__ import annotations

import json
from collections.abc import Iterable, Mapping, MutableSequence, Sequence
from os import PathLike
from pathlib import Path
from typing import overload

import presentlib_rs as _native

from ._codec import deserialize_deck, serialize_deck
from ._context import adopt_children
from ._elements import Image
from ._motion import Transition
from ._node import ContainerMixin, Element
from ._preview import preview_result
from ._result import CompiledResult, snapshot_assets
from ._slide import Slide
from ._style import Length, Spacing, Style, Theme


class SlideList(MutableSequence[Slide]):
    """Mutable ordered slide collection keeping ``slide._deck`` synchronized."""

    def __init__(self, deck: Deck) -> None:
        self._deck = deck
        self._items: list[Slide] = []

    def _claim(self, slide: Slide) -> None:
        if not isinstance(slide, Slide):
            raise TypeError(f"Expected Slide, got {type(slide).__name__}")
        if slide._deck is not None and slide._deck is not self._deck:
            raise ValueError("Slide belongs to another deck; call .clone() first")
        slide._deck = self._deck

    @overload
    def __getitem__(self, index: int) -> Slide: ...
    @overload
    def __getitem__(self, index: slice) -> list[Slide]: ...
    def __getitem__(self, index: int | slice) -> Slide | list[Slide]:
        return self._items[index]

    @overload
    def __setitem__(self, index: int, value: Slide) -> None: ...
    @overload
    def __setitem__(self, index: slice, value: Iterable[Slide]) -> None: ...
    def __setitem__(self, index: int | slice, value: Slide | Iterable[Slide]) -> None:
        if isinstance(index, slice):
            assert not isinstance(value, Slide)
            new_items = list(value)
            for item in new_items:
                self._claim(item)
            for old in self._items[index]:
                old._deck = None
            self._items[index] = new_items
        else:
            assert isinstance(value, Slide)
            self._claim(value)
            self._items[index]._deck = None
            self._items[index] = value

    def __delitem__(self, index: int | slice) -> None:
        if isinstance(index, slice):
            for old in self._items[index]:
                old._deck = None
        else:
            self._items[index]._deck = None
        del self._items[index]

    def __len__(self) -> int:
        return len(self._items)

    def insert(self, index: int, value: Slide) -> None:
        self._claim(value)
        self._items.insert(index, value)

    def move(self, slide: Slide, index: int) -> None:
        """Move an existing slide in this deck to zero-based ``index``."""
        if not 0 <= index < len(self._items):
            raise IndexError(index)
        old = self._items.index(slide)
        self._items.insert(index, self._items.pop(old))

    def by_id(self, slide_id: str) -> Slide:
        """Return the slide with explicit ID ``slide_id``."""
        for slide in self._items:
            if slide.id == slide_id:
                return slide
        raise KeyError(slide_id)


class Deck:
    """A mutable presentation compiled to PPTX/SVG/layout in one Rust call."""

    def __init__(
        self,
        title: str,
        *,
        size: str | None = None,
        author: str | None = None,
        theme: str | Theme | None = None,
        template: str | PathLike[str] | None = None,
        stylesheet: str = "",
        transition: str | Transition | None = None,
        transition_duration: int | str | None = None,
        assets: Mapping[str, bytes] | None = None,
    ) -> None:
        self.title = title
        self.size = size
        self.author = author
        self.theme = theme
        self.stylesheet = stylesheet
        if isinstance(transition, Transition):
            self.transition: str | None = transition.kind
            self.transition_duration = (
                transition_duration if transition_duration is not None else transition.duration
            )
        else:
            self.transition = transition
            self.transition_duration = transition_duration
        self._assets: dict[str, bytes] = snapshot_assets(assets)

        if isinstance(template, PathLike):
            path = Path(template)
            key = f"templates/{path.name}"
            self.add_asset(key, path.read_bytes())
            self.template: str | None = key
        else:
            self.template = template

        self.slides = SlideList(self)

    @property
    def assets(self) -> Mapping[str, bytes]:
        return dict(self._assets)

    def add_asset(self, path: str, data: bytes) -> str:
        """Register virtual asset bytes on this deck under canonical ``path``."""
        if not isinstance(data, bytes):
            raise TypeError(f"Asset {path!r} must be bytes")
        updated = dict(self._assets)
        updated[path] = data
        self._assets = snapshot_assets(updated)
        return path

    def slide(
        self,
        *children: Element | str,
        id: str | None = None,
        notes: str = "",
        layout: str | None = None,
        transition: str | Transition | None = None,
        transition_duration: int | str | None = None,
        transition_dir: str | None = None,
        fade: bool = False,
        advance_on_click: bool | None = None,
        advance_after: int | str | None = None,
        style: Style | str | None = None,
        classes: str | Sequence[str] | None = None,
        background: str | None = None,
        padding: Spacing | None = None,
        gap: Length | None = None,
    ) -> Slide:
        """Create, append, and return a new ``Slide`` (usable with ``with``)."""
        item = Slide(
            id=id,
            notes=notes,
            layout=layout,
            transition=transition,
            transition_duration=transition_duration,
            transition_dir=transition_dir,
            fade=fade,
            advance_on_click=advance_on_click,
            advance_after=advance_after,
            style=style,
            classes=classes,
            background=background,
            padding=padding,
            gap=gap,
            _deck=self,
        )
        if children:
            adopt_children(item, children)
        self.slides.append(item)
        return item

    def _effective_stylesheet(self) -> str:
        parts: list[str] = []
        if isinstance(self.theme, Theme) and (css := self.theme.to_css()):
            parts.append(css)
        if self.stylesheet and self.stylesheet.strip():
            parts.append(self.stylesheet)
        return "\n".join(parts)

    def _theme_name(self) -> str | None:
        return self.theme.name if isinstance(self.theme, Theme) else self.theme

    def _collect_assets(self, extra: Mapping[str, bytes] | None = None) -> dict[str, bytes]:
        collected = dict(self._assets)
        pending: list[Element] = [c for slide in self.slides for c in slide.children]
        while pending:
            item = pending.pop()
            if isinstance(item, Image) and item._asset_bytes is not None:
                key, data = item._asset_bytes
                collected.setdefault(key, data)
            if isinstance(item, ContainerMixin):
                pending.extend(item.children)
        if extra:
            collected.update(snapshot_assets(extra))
        return snapshot_assets(collected)

    def to_json(self) -> str:
        """Serialize authored presentation intent to SDK v1 JSON."""
        doc, _ = serialize_deck(self)
        return json.dumps(doc, ensure_ascii=False, allow_nan=False)

    @classmethod
    def from_json(
        cls, document: str, *, assets: Mapping[str, bytes] | None = None
    ) -> Deck:
        """Reconstruct a mutable ``Deck`` from SDK v1 JSON authored intent."""
        return deserialize_deck(cls, document, assets=assets)

    def compile(
        self,
        *,
        outputs: Sequence[_native.Output] | None = None,
        strict: bool = False,
        assets: Mapping[str, bytes] | None = None,
    ) -> CompiledResult:
        """Serialize once and compile requested outputs in a GIL-released Rust call."""
        doc, element_ids = serialize_deck(self)
        payload = json.dumps(doc, ensure_ascii=False, allow_nan=False)
        native_result = _native.compile_document(
            payload,
            outputs=outputs,
            strict=strict,
            assets=self._collect_assets(assets),
        )
        return CompiledResult(native_result, _element_ids=element_ids)

    def validate(self, *, strict: bool = False) -> tuple[_native.Diagnostic, ...]:
        """Run layout and validation checks without exporting PPTX bytes."""
        return self.compile(outputs=("lint",), strict=strict).diagnostics

    def save(
        self,
        destination: str | PathLike[str] | _native.BinaryWriter,
        *,
        strict: bool = False,
    ) -> None:
        """Compile and atomically save the deck as a PowerPoint ``.pptx`` file."""
        self.compile(outputs=("pptx",), strict=strict).save_pptx(destination)

    def preview(
        self,
        *,
        open_browser: bool = True,
        port: int = 0,
        output_html: str | PathLike[str] | None = None,
    ) -> Path | None:
        """Render a self-contained HTML preview of all slides."""
        return preview_result(
            self.compile(outputs=("svg", "lint")),
            open_browser=open_browser,
            port=port,
            output_html=output_html,
            title=self.title,
        )

    def _repr_html_(self) -> str:
        """Render an interactive SVG slide carousel inside Jupyter notebooks."""
        return self.compile(outputs=("svg", "lint"))._repr_html_()


Presentation = Deck
