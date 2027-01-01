"""Read-only compile artifacts and explicitly virtual source projects."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from os import PathLike
from types import MappingProxyType

import presentlib_rs as _native


def snapshot_assets(assets: Mapping[str, bytes] | None) -> dict[str, bytes]:
    """Check virtual asset sizes before copying the mapping into PyO3."""
    if assets is None:
        return {}
    if len(assets) > 64:
        raise ValueError("Too many virtual assets")
    snapshot = {}
    total = 0
    for key, value in assets.items():
        if not isinstance(value, bytes):
            raise TypeError(f"Asset {key!r} must be bytes")
        total += len(value)
        if len(value) > 16 * 1024**2 or total > 64 * 1024**2:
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


@dataclass(frozen=True)
class Inspection:
    slides: tuple[LayoutSlide, ...]


@dataclass(frozen=True)
class CompiledResult:
    _result: _native.CompiledResult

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
                    tuple(
                        LayoutNode(
                            node["id"],
                            node["tag"],
                            node["line"],
                            node["column"],
                            node["x"],
                            node["y"],
                            node["width"],
                            node["height"],
                            node["kind"],
                        )
                        for node in slide["nodes"]
                    ),
                )
                for slide in layout["slides"]
            )
        )

    def save_pptx(
        self, destination: str | PathLike[str] | _native.BinaryWriter
    ) -> None:
        self._result.save_pptx(destination)

    def _repr_svg_(self) -> str | None:
        previews = self.svgs
        return previews[0] if previews else None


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
        object.__setattr__(
            self,
            "assets",
            MappingProxyType(snapshot_assets(assets)),
        )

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
