"""Mutable ``Slide`` using ``ContainerMixin`` without leaking ``Element`` fields."""

from __future__ import annotations

import copy
from collections.abc import Sequence
from typing import TYPE_CHECKING, Any, TypeVar

from ._motion import Transition
from ._node import ContainerMixin, Element, normalize_classes, reset_ids
from ._style import (
    Length,
    Spacing,
    Style,
    format_duration,
    format_length,
    format_spacing,
    merge_raw_styles,
)

if TYPE_CHECKING:
    from ._codec import SerializeContext
    from ._deck import Deck

SelfSlide = TypeVar("SelfSlide", bound="Slide")


class Slide(ContainerMixin):
    """A mutable presentation slide usable directly as a ``with`` context manager."""

    def __init__(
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
        _deck: Deck | None = None,
    ) -> None:
        if fade and transition is not None:
            raise ValueError("Specify either fade=True or transition=..., not both")
        self.id = id
        self.notes = notes
        self.layout = layout
        if isinstance(transition, Transition):
            self.transition: str | None = transition.kind
            self.transition_duration = (
                transition_duration if transition_duration is not None else transition.duration
            )
            self.transition_dir = (
                transition_dir if transition_dir is not None else transition.direction
            )
            self.advance_on_click = (
                advance_on_click if advance_on_click is not None else transition.advance_on_click
            )
            self.advance_after = (
                advance_after if advance_after is not None else transition.advance_after
            )
        else:
            self.transition = transition
            self.transition_duration = transition_duration
            self.transition_dir = transition_dir
            self.advance_on_click = advance_on_click
            self.advance_after = advance_after
        self.fade = fade
        self.style = style
        self.classes = normalize_classes(classes)
        self.background = background
        self.padding = padding
        self.gap = gap
        self._deck = _deck
        self._init_children(children)

    def clone(self: SelfSlide, *, clear_ids: bool = True) -> SelfSlide:  # noqa: PYI019
        """Return a detached deep copy of this slide and its elements."""
        copied = copy.deepcopy(self)
        if clear_ids:
            reset_ids(copied)
        return copied

    def __deepcopy__(self, memo: dict[int, Any]) -> Any:
        result = self.__class__.__new__(self.__class__)
        memo[id(self)] = result
        for key, value in self.__dict__.items():
            if key == "_deck":
                result._deck = None
            elif key == "_ctx_tokens":
                result._ctx_tokens = []
            else:
                setattr(result, key, copy.deepcopy(value, memo))
        return result

    def _slide_attrs(self) -> dict[str, str]:
        out: dict[str, str] = {}
        if self.classes:
            out["class"] = " ".join(self.classes)
        raw_css = self.style if isinstance(self.style, str) else None
        style_css = merge_raw_styles(
            raw_css,
            self.style.to_css_declarations() if isinstance(self.style, Style) else None,
        )
        if style_css:
            out["style"] = style_css
        if self.background is not None:
            out["background"] = self.background
        if self.padding is not None:
            out["padding"] = format_spacing(self.padding, "padding")
        if self.gap is not None:
            out["gap"] = format_length(self.gap, "gap")
        return out

    def _encode_slide(self, ctx: SerializeContext) -> dict[str, Any]:
        node: dict[str, Any] = {
            "id": ctx.allocate("slide", self.id, self),
            "fade": self.fade,
            "notes": self.notes,
            "layout": self.layout,
            "children": [child._encode(ctx, 1) for child in self.children],
        }
        if self.transition is not None:
            node["transition"] = self.transition
        if self.transition_duration is not None:
            node["transition_duration"] = format_duration(self.transition_duration)
        if self.transition_dir is not None:
            node["transition_dir"] = self.transition_dir
        if self.advance_on_click is not None:
            node["advance_on_click"] = self.advance_on_click
        if self.advance_after is not None:
            node["advance_after"] = format_duration(self.advance_after)
        if attrs := self._slide_attrs():
            node["attrs"] = attrs
        return node

    def _repr_svg_(self) -> str | None:
        """Compile a standalone SVG preview of this slide for Jupyter notebooks."""
        from ._deck import Deck

        owner = self._deck
        preview = Deck(
            owner.title if owner is not None else "Slide preview",
            size=owner.size if owner is not None else None,
            author=owner.author if owner is not None else None,
            theme=owner.theme if owner is not None else None,
            template=owner.template if owner is not None else None,
            stylesheet=owner.stylesheet if owner is not None else "",
            assets=dict(owner._assets) if owner is not None else None,
        )
        preview.slides.append(self.clone(clear_ids=False))
        result = preview.compile(outputs=("svg",))
        return result.svgs[0] if result.svgs else None
