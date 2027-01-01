"""Core element base classes, ``ContainerMixin``, and declarative serialization registry."""

from __future__ import annotations

import copy
from collections.abc import Iterable, Iterator, Mapping, Sequence
from contextvars import Token
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any, ClassVar, Literal, TypeVar

from ._context import (
    adopt_children,
    attach_to_current,
    pop_container,
    push_container,
)
from ._motion import Animation
from ._style import (
    Frame,
    Style,
    extract_style_kwargs,
    format_duration,
    format_length,
    merge_raw_styles,
)

if TYPE_CHECKING:
    from ._codec import SerializeContext

SelfElement = TypeVar("SelfElement", bound="Element")
SelfContainer = TypeVar("SelfContainer", bound="ContainerMixin")

MAX_DEPTH = 48
MAX_NODES = 100_000


@dataclass(frozen=True)
class AttrSpec:
    """Declarative mapping between a Python attribute and its SDK v1 attribute key."""

    field: str
    attr: str
    kind: Literal["str", "length", "bool", "int", "duration", "int_or_str"] = "str"
    param: str | None = None


_ELEMENT_REGISTRY: dict[str, type[Element]] = {}


def normalize_classes(classes: str | Sequence[str] | None) -> list[str]:
    if classes is None:
        return []
    if isinstance(classes, str):
        return classes.split()
    return [token for item in classes for token in item.split()]


def reset_ids(node: ContainerMixin | Element) -> None:
    node.id = None
    if isinstance(node, ContainerMixin):
        for child in node.children:
            reset_ids(child)


def override_from_preset(
    preset: object, preset_type: type, *overrides: tuple[Any, str]
) -> list[Any]:
    """Resolve each ``(explicit_value, preset_attr)``: explicit unless ``None``, else the preset's attribute.

    If ``preset`` is not an instance of ``preset_type`` the explicit values are returned unchanged.
    """
    source = preset if isinstance(preset, preset_type) else None
    return [
        value if value is not None or source is None else getattr(source, attr)
        for value, attr in overrides
    ]


def _format_attr_value(spec: AttrSpec, value: Any) -> str | None:
    if value is None:
        return None
    if spec.kind == "bool":
        return "true" if value else None
    if spec.kind == "length":
        return format_length(value, spec.attr)
    if spec.kind == "duration":
        return format_duration(value)
    return str(value)


def _parse_attr_value(spec: AttrSpec, raw: str) -> Any:
    if spec.kind == "bool":
        return raw.lower() == "true"
    if spec.kind == "int":
        return int(raw) if raw.isdigit() else None
    if spec.kind == "int_or_str":
        return int(raw) if raw.isdigit() else raw
    return raw


def deepcopy_node(obj: Any, memo: dict[int, Any], *, null_attr: str) -> Any:
    """Deep-copy a node while clearing its back-reference and context tokens."""
    result = obj.__class__.__new__(obj.__class__)
    memo[id(obj)] = result
    for key, value in obj.__dict__.items():
        if key == null_attr:
            setattr(result, key, None)
        elif key == "_ctx_tokens":
            setattr(result, key, [])
        else:
            setattr(result, key, copy.deepcopy(value, memo))
    return result


class ContainerMixin:
    """Ordered child storage and ``with`` context-manager nesting shared by ``Container`` and ``Slide``."""

    id: str | None
    children: list[Element]
    _ctx_tokens: list[Token[ContainerMixin | None]]

    def _init_children(self, children: Iterable[Element | str] = ()) -> None:
        self.children = []
        self._ctx_tokens = []
        if children:
            adopt_children(self, children)

    def __enter__(self: SelfContainer) -> SelfContainer:  # noqa: PYI019
        self._ctx_tokens.append(push_container(self))
        return self

    def __exit__(self, *exc: object) -> None:
        if self._ctx_tokens:
            pop_container(self._ctx_tokens.pop())

    def _prepare_child(self, child: Element | str) -> Element:
        from ._elements import TextRun

        node: Element = TextRun(child) if isinstance(child, str) else child
        if node._parent is not None and node._parent is not self:
            raise ValueError(
                "Element is already attached to another container; "
                "call .clone() or .detach() first"
            )
        return node

    def append(self, child: Element | str) -> Element:
        """Append a child element (plain strings are wrapped in ``TextRun``)."""
        node = self._prepare_child(child)
        if node._parent is None:
            self.children.append(node)
            node._parent = self
        return node

    def extend(self, children: Iterable[Element | str]) -> None:
        """Append multiple children in order."""
        for child in children:
            self.append(child)

    def insert(self, index: int, child: Element | str) -> Element:
        """Insert a child at ``index``."""
        node = self._prepare_child(child)
        if node._parent is self:
            self.children.remove(node)
        self.children.insert(index, node)
        node._parent = self
        return node

    def remove(self, child: Element) -> None:
        """Remove and detach ``child``."""
        self.children.remove(child)
        child._parent = None

    def clear(self) -> None:
        """Detach and remove all children."""
        for child in self.children:
            child._parent = None
        self.children.clear()

    def __len__(self) -> int:
        return len(self.children)

    def __iter__(self) -> Iterator[Element]:
        return iter(self.children)

    def __getitem__(self, index: int) -> Element:
        return self.children[index]


_ANIM_ATTRS: tuple[AttrSpec, ...] = (
    AttrSpec("animate", "animate"),
    AttrSpec("animate_order", "animate-order", "int"),
    AttrSpec("animate_trigger", "animate-trigger"),
    AttrSpec("animate_duration", "animate-duration", "duration"),
    AttrSpec("animate_delay", "animate-delay", "duration"),
    AttrSpec("animate_dir", "animate-dir"),
    AttrSpec("placeholder", "placeholder"),
)


def _extract_inline_style(style_kwargs: dict[str, Any]) -> Style | None:
    """Pop style keyword arguments into a ``Style``; reject any leftover keyword."""
    inline_style = extract_style_kwargs(style_kwargs)
    if style_kwargs:
        unexpected = ", ".join(sorted(style_kwargs))
        raise TypeError(f"Unexpected keyword argument(s): {unexpected}")
    return inline_style


class Element:
    """Base class for all mutable authored elements with declarative attr specs."""

    _kind: ClassVar[str] = ""
    _register: ClassVar[bool] = True
    _attr_specs: ClassVar[tuple[AttrSpec, ...]] = ()

    def __init_subclass__(cls, **kwargs: Any) -> None:
        super().__init_subclass__(**kwargs)
        kind = cls.__dict__.get("_kind")
        if cls.__dict__.get("_register", True) and isinstance(kind, str) and kind:
            _ELEMENT_REGISTRY[kind] = cls

    def __init__(
        self,
        *,
        id: str | None = None,
        style: Style | str | None = None,
        classes: str | Sequence[str] | None = None,
        frame: Frame | None = None,
        animate: str | Animation | None = None,
        animate_order: int | None = None,
        animate_trigger: str | None = None,
        animate_duration: int | str | None = None,
        animate_delay: int | str | None = None,
        animate_dir: str | None = None,
        placeholder: str | None = None,
        attrs: Mapping[str, str] | None = None,
        _attach: bool = True,
        **style_kwargs: Any,
    ) -> None:
        inline_style = _extract_inline_style(style_kwargs)

        self.animate: str | None = animate.kind if isinstance(animate, Animation) else animate
        (
            self.animate_order,
            self.animate_trigger,
            self.animate_duration,
            self.animate_delay,
            self.animate_dir,
        ) = override_from_preset(
            animate,
            Animation,
            (animate_order, "order"),
            (animate_trigger, "trigger"),
            (animate_duration, "duration"),
            (animate_delay, "delay"),
            (animate_dir, "direction"),
        )

        self.id = id
        self.style = style
        self._extra_style = inline_style
        self.classes = normalize_classes(classes)
        self.frame = frame
        self.placeholder = placeholder
        self.attrs: dict[str, str] = dict(attrs) if attrs else {}
        self._parent: ContainerMixin | None = None

        if _attach:
            attach_to_current(self)

    def detach(self: SelfElement) -> SelfElement:  # noqa: PYI019
        """Remove this element from its parent container and return it."""
        if self._parent is not None:
            try:
                self._parent.children.remove(self)
            except ValueError:
                pass
            self._parent = None
        return self

    def clone(self: SelfElement, *, clear_ids: bool = True) -> SelfElement:  # noqa: PYI019
        """Return a detached deep copy of this element subtree."""
        copied = copy.deepcopy(self)
        if clear_ids:
            reset_ids(copied)
        return copied

    def __deepcopy__(self, memo: dict[int, Any]) -> Any:
        return deepcopy_node(self, memo, null_attr="_parent")

    def add_class(self: SelfElement, *names: str) -> SelfElement:  # noqa: PYI019
        """Append one or more CSS class names to this element."""
        for token in normalize_classes(list(names)):
            if token not in self.classes:
                self.classes.append(token)
        return self

    def set_style(self: SelfElement, style: Style | str) -> SelfElement:  # noqa: PYI019
        """Merge or replace this element's style object."""
        self.style = (
            self.style.merge(style)
            if isinstance(self.style, Style) and isinstance(style, Style)
            else style
        )
        return self

    def _effective_attrs(self) -> dict[str, str]:
        out = dict(self.attrs)
        if self.classes:
            out["class"] = " ".join(self.classes)

        raw_css = self.style if isinstance(self.style, str) else None
        merged = self.frame.to_style() if self.frame is not None else None
        if isinstance(self.style, Style):
            merged = self.style if merged is None else merged.merge(self.style)
        if self._extra_style is not None:
            merged = (
                self._extra_style
                if merged is None
                else merged.merge(self._extra_style)
            )
        style_css = merge_raw_styles(
            raw_css, merged.to_css_declarations() if merged is not None else None
        )
        if style_css:
            out["style"] = style_css

        for spec in (*_ANIM_ATTRS, *self._attr_specs):
            formatted = _format_attr_value(spec, getattr(self, spec.field, None))
            if formatted is not None:
                out[spec.attr] = formatted
        return out

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        if depth > MAX_DEPTH:
            raise ValueError(f"Authored subtree exceeds maximum nesting depth ({MAX_DEPTH})")
        ctx.node_count += 1
        if ctx.node_count > MAX_NODES:
            raise ValueError("Authored document exceeds maximum node count")
        node: dict[str, Any] = {
            "kind": self._kind,
            "id": ctx.allocate(self._kind, self.id, self),
        }
        if attrs := self._effective_attrs():
            node["attrs"] = attrs
        return node

    @classmethod
    def _extract_spec_kwargs(cls, raw_attrs: dict[str, str]) -> dict[str, Any]:
        kwargs: dict[str, Any] = {}
        for spec in cls._attr_specs:
            if spec.attr in raw_attrs:
                kwargs[spec.param or spec.field] = _parse_attr_value(
                    spec, raw_attrs.pop(spec.attr)
                )
        return kwargs

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        spec_kwargs = cls._extract_spec_kwargs(raw_attrs)
        return cls(attrs=raw_attrs, **spec_kwargs, **common)


class Container(ContainerMixin, Element):
    """Element holding ordered child elements and supporting ``with`` nesting."""

    def __init__(
        self,
        *children: Element | str,
        _attach: bool = True,
        **kwargs: Any,
    ) -> None:
        self.children = []
        self._ctx_tokens = []
        super().__init__(_attach=_attach, **kwargs)
        if children:
            adopt_children(self, children)

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        node = super()._encode(ctx, depth)
        if self.children:
            node["children"] = [child._encode(ctx, depth + 1) for child in self.children]
        return node

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        spec_kwargs = cls._extract_spec_kwargs(raw_attrs)
        return cls(*children, attrs=raw_attrs, **spec_kwargs, **common)


class RichText(Container):
    """Container holding plain text or interleaved inline rich-text children."""

    @property
    def text(self) -> str:
        from ._elements import TextRun

        return "".join(
            child.text if isinstance(child, (TextRun, RichText)) else ""
            for child in self.children
        )

    @text.setter
    def text(self, value: str) -> None:
        from ._elements import TextRun

        self.clear()
        if value:
            self.append(TextRun(value))

    def _encode(self, ctx: SerializeContext, depth: int = 1) -> dict[str, Any]:
        from ._elements import TextRun

        node = Element._encode(self, ctx, depth)
        if len(self.children) == 1 and isinstance(self.children[0], TextRun):
            node["text"] = self.children[0].text
        elif self.children:
            node["children"] = [child._encode(ctx, depth + 1) for child in self.children]
        return node

    @classmethod
    def _from_node(
        cls,
        node: Mapping[str, Any],
        raw_attrs: dict[str, str],
        children: list[Element],
        common: dict[str, Any],
    ) -> Element:
        text = node.get("text", "")
        spec_kwargs = cls._extract_spec_kwargs(raw_attrs)
        items: list[Element | str] = ([text] if text else []) + children
        return cls(*items, attrs=raw_attrs, **spec_kwargs, **common)
