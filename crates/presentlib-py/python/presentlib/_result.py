"""Read-only compile artifacts, element-linked inspection, and virtual source projects."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from os import PathLike
from types import MappingProxyType
from typing import TYPE_CHECKING

import presentlib_rs as _native

from ._preview import render_carousel_html

if TYPE_CHECKING:
    from ._node import Element


_BYTES_PER_MIB = 1024 * 1024
_MAX_ASSET_COUNT = 64
_MAX_ASSET_BYTES = 16 * _BYTES_PER_MIB
_MAX_TOTAL_ASSET_BYTES = 64 * _BYTES_PER_MIB


def snapshot_assets(assets: Mapping[str, bytes] | None) -> dict[str, bytes]:
    """Check virtual asset sizes before copying the mapping into PyO3."""
    if assets is None:
        return {}
    if len(assets) > _MAX_ASSET_COUNT:
        raise ValueError("Too many virtual assets")
    snapshot: dict[str, bytes] = {}
    total = 0
    for key, value in assets.items():
        if not isinstance(value, bytes):
            raise TypeError(f"Asset {key!r} must be bytes")
        total += len(value)
        if len(value) > _MAX_ASSET_BYTES or total > _MAX_TOTAL_ASSET_BYTES:
            raise ValueError(f"Virtual asset budget exceeded by {key!r}")
        snapshot[key] = value
    return snapshot


@dataclass(frozen=True)
class LayoutNode:
    id: str | None
    tag: str
    line: int | None
    column: int | None
    x: float
    y: float
    width: float
    height: float
    kind: str


@dataclass(frozen=True)
class LayoutSlide:
    index: int
    width: float
    height: float
    nodes: tuple[LayoutNode, ...]

    def by_id(self, node_id: str) -> LayoutNode | None:
        """Find the first layout node on this slide with ``node_id``."""
        return next((node for node in self.nodes if node.id == node_id), None)


@dataclass(frozen=True)
class Inspection:
    slides: tuple[LayoutSlide, ...]

    def by_id(self, node_id: str) -> LayoutNode | None:
        """Find the first layout node across all slides with ``node_id``."""
        for slide in self.slides:
            if (found := slide.by_id(node_id)) is not None:
                return found
        return None


@dataclass(frozen=True)
class CompiledResult:
    """Immutable snapshot of a single Rust compilation."""

    _result: _native.CompiledResult
    _element_ids: Mapping[int, str] = field(default_factory=dict, repr=False)

    @property
    def pptx(self) -> bytes | None:
        return self._result.pptx

    @property
    def svgs(self) -> tuple[str, ...] | None:
        return self._result.svgs

    @property
    def diagnostics(self) -> tuple[_native.Diagnostic, ...]:
        return self._result.diagnostics

    @property
    def warnings(self) -> tuple[_native.Diagnostic, ...]:
        return tuple(d for d in self.diagnostics if d.severity == "warning")

    @property
    def errors(self) -> tuple[_native.Diagnostic, ...]:
        return tuple(d for d in self.diagnostics if d.severity == "error")

    @property
    def has_overflow(self) -> bool:
        return any(
            "overflow" in d.code.lower() or "overflow" in d.message.lower()
            for d in self.diagnostics
        )

    @property
    def slide_count(self) -> int:
        return self._result.slide_count

    @property
    def version(self) -> int:
        return self._result.version

    @property
    def ok(self) -> bool:
        return self._result.ok

    @property
    def layout(self) -> Inspection | None:
        layout = self._result.layout
        if layout is None:
            return None
        return Inspection(
            tuple(
                LayoutSlide(
                    slide["index"],
                    slide["width"],
                    slide["height"],
                    tuple(LayoutNode(**node) for node in slide["nodes"]),
                )
                for slide in layout["slides"]
            )
        )

    def box_of(self, target: Element | str) -> LayoutNode | None:
        """Return the measured ``LayoutNode`` for an element object or explicit node ID."""
        if (inspection := self.layout) is None:
            return None
        if isinstance(target, str):
            return inspection.by_id(target)
        node_id = self._element_ids.get(id(target)) or getattr(target, "id", None)
        return inspection.by_id(node_id) if node_id else None

    def save_pptx(
        self, destination: str | PathLike[str] | _native.BinaryWriter
    ) -> None:
        self._result.save_pptx(destination)

    def _repr_svg_(self) -> str | None:
        previews = self.svgs
        return previews[0] if previews else None

    def _repr_html_(self) -> str:
        return render_carousel_html(self)


@dataclass(frozen=True, init=False)
class SourceProject:
    entry: str
    files: Mapping[str, str]
    assets: Mapping[str, bytes]

    def __init__(
        self,
        entry: str,
        files: Mapping[str, str],
        *,
        assets: Mapping[str, bytes] | None = None,
    ) -> None:
        object.__setattr__(self, "entry", entry)
        object.__setattr__(self, "files", MappingProxyType(dict(files)))
        object.__setattr__(self, "assets", MappingProxyType(snapshot_assets(assets)))

    def compile(
        self, *, outputs: Sequence[_native.Output] | None = None, strict: bool = False
    ) -> CompiledResult:
        return CompiledResult(
            _native.compile_source(
                self.entry,
                dict(self.files),
                outputs=outputs,
                strict=strict,
                assets=dict(self.assets),
            )
        )
