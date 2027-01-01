"""Typed handles over the Rust-owned authored document."""

from __future__ import annotations

import json
from collections.abc import Iterable, Iterator, Mapping, Sequence
from dataclasses import asdict
from os import PathLike
from threading import RLock
from typing import Any, Generic, TypeVar, cast

import presentlib_rs as _native

from ._result import CompiledResult, snapshot_assets
from ._spec import (
    Chart,
    ChartData,
    ChartSeries,
    Element,
    Frame,
    Grid,
    Group,
    Image,
    Shape,
    Slide,
    Table,
    Text,
    TextStyle,
    bounded,
)

Spec = TypeVar("Spec", Slide, Element)
Handle = TypeVar("Handle", bound="ElementHandle")
Node = dict[str, Any]


def _walk(nodes: list[Node]) -> Iterator[Node]:
    for node in nodes:
        yield node
        yield from _walk(node.get("children", []))


def _frame(frame: Frame | None) -> dict[str, str]:
    if frame is None:
        return {}
    attrs = {
        key: f"{value}pt" for key, value in asdict(frame).items() if value is not None
    }
    if "left" in attrs or "top" in attrs:
        attrs["position"] = "absolute"
    return attrs


def _style(style: TextStyle) -> dict[str, str]:
    return {
        key: value
        for key, value in {
            "font-size": None if style.font_size is None else f"{style.font_size}pt",
            "font-family": style.font_family,
            "color": style.color,
            "align": style.align,
            "font-weight": "bold" if style.bold else None,
        }.items()
        if value is not None
    }


class Presentation:
    """A mutable authored presentation, validated and compiled by Rust."""

    def __init__(
        self,
        title: str,
        *,
        size: str | None = None,
        author: str | None = None,
        theme: str | None = None,
        template: str | None = None,
        stylesheet: str | None = None,
        assets: Mapping[str, bytes] | None = None,
    ) -> None:
        self._native = _native.Presentation(
            title,
            size=size,
            author=author,
            theme=theme,
            template=template,
            stylesheet=stylesheet,
        )
        self._initialize(assets)

    def _initialize(self, assets: Mapping[str, bytes] | None) -> None:
        self._assets = snapshot_assets(assets)
        self._lock = RLock()
        self._generations = {node["id"]: 0 for node in _walk(self._read()["slides"])}
        self._next = 1

    @property
    def slides(self) -> Nodes[Slide, SlideHandle]:
        return Nodes(self, None, Slide)

    def _read(self) -> Node:
        return json.loads(self._native.to_json())

    def _commit(self, draft: Node, next_id: int) -> None:
        nodes = tuple(_walk(draft["slides"]))
        generations = {
            node["id"]: self._generations.get(node["id"], next_id) for node in nodes
        }
        self._native._replace_authored(
            json.dumps(draft, ensure_ascii=False, allow_nan=False)
        )
        self._generations = generations
        self._next = next_id + 1

    def to_json(self) -> str:
        """Serialize authored data. Virtual asset bytes are not included."""
        return self._native.to_json()

    @classmethod
    def from_json(
        cls, document: str, *, assets: Mapping[str, bytes] | None = None
    ) -> Presentation:
        deck = cls.__new__(cls)
        deck._native = _native.Presentation.from_json(document)
        deck._initialize(assets)
        return deck

    def compile(
        self,
        *,
        outputs: Sequence[_native.Output] | None = None,
        strict: bool = False,
        assets: Mapping[str, bytes] | None = None,
    ) -> CompiledResult:
        return CompiledResult(
            self._native.compile(
                outputs=outputs,
                strict=strict,
                assets=snapshot_assets(self._assets | snapshot_assets(assets)),
            )
        )

    def validate(self, *, strict: bool = False) -> tuple[_native.Diagnostic, ...]:
        return self.compile(outputs=("lint",), strict=strict).diagnostics

    def save(
        self,
        destination: str | PathLike[str] | _native.BinaryWriter,
        *,
        strict: bool = False,
    ) -> None:
        self.compile(strict=strict).save_pptx(destination)


class _Encoder:
    def __init__(
        self, deck: Presentation, draft: Node, specs: Sequence[Slide | Element]
    ) -> None:
        self.next_id = deck._next
        self.used = {node["id"] for node in _walk(draft["slides"])}
        self.explicit: set[str] = set()
        pending = [(spec, 0) for spec in specs]
        count = 0
        while pending:
            item, depth = pending.pop()
            count += 1
            if depth > 48 or count > 100_000:
                raise ValueError("Authored subtree exceeds document complexity limits")
            if not isinstance(item, (Slide, Element)):
                raise TypeError("Expected typed authoring objects")
            if item.id is not None:
                if item.id in self.used or item.id in self.explicit:
                    raise ValueError(f"Duplicate authored ID: {item.id}")
                self.explicit.add(item.id)
            if isinstance(item, (Slide, Group)):
                pending.extend((child, depth + 1) for child in item.children)

    def _id(self, prefix: str, explicit: str | None = None) -> str:
        if explicit is not None:
            return explicit
        while True:
            candidate = f"{prefix}-{self.next_id}"
            self.next_id += 1
            if candidate not in self.used and candidate not in self.explicit:
                return candidate

    def encode(self, item: Slide | Element) -> Node:
        if isinstance(item, Slide):
            return {
                "id": self._id("slide", item.id),
                "notes": item.notes,
                "layout": item.layout,
                "fade": item.fade,
                "children": [self.encode(child) for child in item.children],
            }
        kind = "h1" if isinstance(item, Text) and item.heading else item.kind
        node: Node = {"id": self._id(kind, item.id), "kind": kind}
        attrs = _frame(item.frame)
        if item.animate is not None:
            attrs["animate"] = item.animate
        if isinstance(item, Text):
            node["text"] = item.text
            attrs.update(_style(item.style))
            if item.placeholder is not None:
                attrs["placeholder"] = item.placeholder
        elif isinstance(item, Group):
            node["children"] = [self.encode(child) for child in item.children]
            if item.gap is not None:
                attrs["gap"] = f"{item.gap}pt"
            if isinstance(item, Grid):
                attrs["columns"] = str(item.columns)
        elif isinstance(item, Image):
            attrs["src"] = item.src
            if item.fit is not None:
                attrs["fit"] = item.fit
        elif isinstance(item, Table):
            node["children"] = [
                {
                    "kind": "tr",
                    "id": self._id("tr"),
                    "children": [
                        {"kind": "td", "id": self._id("td"), "text": value}
                        for value in row
                    ],
                }
                for row in item.data.rows
            ]
        elif isinstance(item, Chart):
            attrs["kind"] = item.chart_type
            node["chart_data"] = asdict(item.data)
        if isinstance(item, (Group, Shape)) and item.fill is not None:
            attrs["fill"] = item.fill
        if isinstance(item, Shape) and item.radius is not None:
            attrs["radius"] = f"{item.radius}pt"
        node["attrs"] = attrs
        return node


class ElementHandle:
    def __init__(self, deck: Presentation, id: str) -> None:
        self._deck = deck
        self._id = id
        self._generation = deck._generations[id]

    @property
    def id(self) -> str:
        return self._id

    def _node(self, draft: Node) -> Node:
        if self._deck._generations.get(self.id) == self._generation:
            for node in _walk(draft["slides"]):
                if node["id"] == self.id:
                    return node
        raise ReferenceError(f"Authored object {self.id!r} was removed")

    def _get(self, key: str, default: Any = None) -> Any:
        with self._deck._lock:
            return self._node(self._deck._read()).get(key, default)

    def _update(self, key: str, value: Any) -> None:
        with self._deck._lock:
            draft = self._deck._read()
            self._node(draft)[key] = value
            self._deck._commit(draft, self._deck._next)

    def set_frame(self, frame: Frame) -> None:
        """Replace placement and dimensions without changing unrelated style."""
        self._update_attrs(
            {"width", "height", "left", "top", "position"}, _frame(frame)
        )

    def _update_attrs(self, keys: set[str], values: dict[str, str]) -> None:
        with self._deck._lock:
            draft = self._deck._read()
            node = self._node(draft)
            node["attrs"] = {
                key: value
                for key, value in node.get("attrs", {}).items()
                if key not in keys
            } | values
            self._deck._commit(draft, self._deck._next)


class ContainerHandle(ElementHandle):
    @property
    def children(self) -> Nodes[Element, ElementHandle]:
        return Nodes(self._deck, self, Element)


class SlideHandle(ContainerHandle):
    @property
    def notes(self) -> str:
        return self._get("notes", "")

    @notes.setter
    def notes(self, value: str) -> None:
        self._update("notes", value)


class TextHandle(ElementHandle):
    @property
    def text(self) -> str:
        return self._get("text", "")

    @text.setter
    def text(self, value: str) -> None:
        self._update("text", value)

    def set_style(self, style: TextStyle) -> None:
        self._update_attrs(
            {"font-size", "font-family", "color", "align", "font-weight"}, _style(style)
        )


class ImageHandle(ElementHandle):
    @property
    def src(self) -> str:
        return self._get("attrs")["src"]

    @src.setter
    def src(self, value: str) -> None:
        self._update_attrs({"src"}, {"src": value})


class ChartHandle(ElementHandle):
    @property
    def data(self) -> ChartData:
        data = self._get("chart_data")
        if data is None:
            raise ValueError(
                "Legacy chart data is only available through the authored JSON"
            )
        return ChartData(
            data["categories"], (ChartSeries(**series) for series in data["series"])
        )

    @data.setter
    def data(self, value: ChartData) -> None:
        self._update("chart_data", asdict(value))


class Nodes(Generic[Spec, Handle]):
    """An ordered view of slides or immediate children; iteration snapshots IDs."""

    def __init__(
        self, deck: Presentation, parent: ContainerHandle | None, kind: type[Spec]
    ) -> None:
        self._deck = deck
        self._parent = parent
        self._kind: type[Spec] = kind

    def _items(self, draft: Node) -> list[Node]:
        return (
            draft["slides"]
            if self._parent is None
            else self._parent._node(draft).setdefault("children", [])
        )

    def _handle(self, node: Node) -> Handle:
        classes = {
            "h1": TextHandle,
            "p": TextHandle,
            "span": TextHandle,
            "chart": ChartHandle,
            "img": ImageHandle,
            "row": ContainerHandle,
            "column": ContainerHandle,
            "grid": ContainerHandle,
            "box": ContainerHandle,
        }
        kind = (
            SlideHandle
            if self._parent is None
            else classes.get(node["kind"], ElementHandle)
        )
        return cast(Handle, kind(self._deck, node["id"]))

    def __len__(self) -> int:
        with self._deck._lock:
            return len(self._items(self._deck._read()))

    def __iter__(self) -> Iterator[Handle]:
        with self._deck._lock:
            return iter(
                tuple(self._handle(node) for node in self._items(self._deck._read()))
            )

    def __getitem__(self, index: int) -> Handle:
        with self._deck._lock:
            return self._handle(self._items(self._deck._read())[index])

    def by_id(self, id: str) -> Handle:
        for handle in self:
            if handle.id == id:
                return handle
        raise KeyError(id)

    def append(self, spec: Spec) -> Handle:
        return self.extend((spec,))[0]

    def extend(self, specs: Iterable[Spec]) -> tuple[Handle, ...]:
        """Append a batch atomically, validating the resulting document once."""
        limit = 200 if self._parent is None else 100_000
        batch = bounded(specs, limit, "Authored objects")
        if not batch:
            return ()
        if any(not isinstance(spec, self._kind) for spec in batch):
            raise TypeError(f"Expected {self._kind.__name__}")
        with self._deck._lock:
            draft = self._deck._read()
            items = self._items(draft)
            encoder = _Encoder(self._deck, draft, batch)
            nodes = [encoder.encode(spec) for spec in batch]
            items.extend(nodes)
            self._deck._commit(draft, encoder.next_id)
            return tuple(self._handle(node) for node in nodes)

    def insert(self, index: int, spec: Spec) -> Handle:
        if not isinstance(spec, self._kind):
            raise TypeError(f"Expected {self._kind.__name__}")
        with self._deck._lock:
            draft = self._deck._read()
            items = self._items(draft)
            if not 0 <= index <= len(items):
                raise IndexError(index)
            encoder = _Encoder(self._deck, draft, (spec,))
            node = encoder.encode(spec)
            items.insert(index, node)
            self._deck._commit(draft, encoder.next_id)
            return self._handle(node)

    def _index(self, draft: Node, handle: Handle) -> int:
        if handle._deck is not self._deck:
            raise ValueError("Handle belongs to another presentation")
        target = handle._node(draft)
        for index, node in enumerate(self._items(draft)):
            if node is target:
                return index
        raise ValueError("Handle is not in this collection")

    def move(self, handle: Handle, index: int) -> None:
        with self._deck._lock:
            draft = self._deck._read()
            items = self._items(draft)
            if not 0 <= index < len(items):
                raise IndexError(index)
            old_index = self._index(draft, handle)
            items.insert(index, items.pop(old_index))
            self._deck._commit(draft, self._deck._next)

    def remove(self, handle: Handle) -> None:
        with self._deck._lock:
            draft = self._deck._read()
            index = self._index(draft, handle)
            del self._items(draft)[index]
            self._deck._commit(draft, self._deck._next)
