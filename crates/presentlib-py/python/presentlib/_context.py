"""Thread- and async-safe context stack for declarative nesting."""

from __future__ import annotations

from collections.abc import Iterable
from contextvars import ContextVar, Token
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from ._deck import Deck
    from ._node import ContainerMixin, Element

_CURRENT_CONTAINER: ContextVar[ContainerMixin | None] = ContextVar(
    "presentlib_container", default=None
)


def current_container() -> ContainerMixin | None:
    """Return the active container inside a ``with`` block, or ``None``."""
    return _CURRENT_CONTAINER.get()


def current_deck() -> Deck | None:
    """Return the deck owning the active container, if attached."""
    node: ContainerMixin | None = _CURRENT_CONTAINER.get()
    while node is not None:
        deck: Deck | None = getattr(node, "_deck", None)
        if deck is not None:
            return deck
        node = getattr(node, "_parent", None)
    return None


def push_container(container: ContainerMixin) -> Token[ContainerMixin | None]:
    """Enter a container context and return a reset token."""
    return _CURRENT_CONTAINER.set(container)


def pop_container(token: Token[ContainerMixin | None]) -> None:
    """Restore the previous container context."""
    _CURRENT_CONTAINER.reset(token)


def attach_to_current(element: Element) -> None:
    """Attach a newly created element to the active container, if any."""
    parent = _CURRENT_CONTAINER.get()
    if parent is None:
        return
    parent.children.append(element)
    element._parent = parent


def _coerce_child(item: Element | str) -> Element:
    from ._elements import TextRun
    from ._node import Element

    if isinstance(item, str):
        return TextRun(item)
    if isinstance(item, Element):
        return item
    raise TypeError(f"Expected Element or str child, got {type(item).__name__}")


def _release_from_active(
    child: Element, parent: ContainerMixin, active: ContainerMixin | None
) -> None:
    """Detach ``child`` from the active container, or raise if another container owns it."""
    if active is None or child._parent is not active or active is parent:
        raise ValueError(
            "Element is already attached to another container; "
            "call .clone() or .detach() first"
        )
    try:
        active.children.remove(child)
    except ValueError:
        pass


def adopt_children(parent: ContainerMixin, children: Iterable[Element | str]) -> None:
    """Attach explicit children to ``parent``, re-parenting from the active stack top.

    Plain strings become ``TextRun`` nodes. Elements already attached to the active
    ``with`` container (e.g. ``pl.row(pl.text("A"), pl.text("B"))`` inside
    ``with deck.slide():``) are moved into ``parent``; elements owned by any *other*
    container raise ``ValueError``.
    """
    active = _CURRENT_CONTAINER.get()
    for item in children:
        child = _coerce_child(item)
        if child._parent is parent:
            continue
        if child._parent is not None:
            _release_from_active(child, parent, active)
        parent.children.append(child)
        child._parent = parent
