"""Stable type information for the Python extension."""

from collections.abc import Sequence
from os import PathLike
from typing import Any, Literal, Protocol, TypeAlias, TypedDict

class Diagnostic:
    severity: Literal["error", "warning", "info"]
    code: str
    message: str
    file: str | None
    line: int | None
    column: int | None
    slide: int | None
    node_id: str | None

class LayoutNode(TypedDict):
    id: str | None
    tag: str
    line: int | None
    column: int | None
    x: float
    y: float
    width: float
    height: float
    kind: str

class LayoutSlide(TypedDict):
    index: int
    width: float
    height: float
    nodes: list[LayoutNode]

class Inspection(TypedDict):
    slides: list[LayoutSlide]

class BinaryWriter(Protocol):
    def write(self, data: bytes, /) -> int: ...

Output: TypeAlias = Literal["pptx", "svg", "layout", "lint"]

class CompileError(ValueError):
    """JSON-encoded diagnostics from an SDK export."""

    diagnostics: tuple[Diagnostic, ...]

class CompiledResult:
    @property
    def ok(self) -> bool: ...
    @property
    def version(self) -> int: ...
    @property
    def slide_count(self) -> int: ...
    @property
    def pptx(self) -> bytes | None: ...
    @property
    def svgs(self) -> tuple[str, ...] | None: ...
    @property
    def layout(self) -> Inspection | None: ...
    @property
    def diagnostics(self) -> tuple[Diagnostic, ...]: ...
    def save_pptx(self, destination: str | PathLike[str] | BinaryWriter) -> None: ...

class Container:
    def add_title(self, id: str, text: str) -> None: ...
    def add_text(
        self,
        id: str,
        text: str,
        *,
        bold: bool = False,
        color: str | None = None,
        font_size: float | None = None,
    ) -> None: ...
    def row(self, id: str, *, gap: float | None = None) -> Container: ...
    def column(self, id: str, *, gap: float | None = None) -> Container: ...
    def grid(self, id: str, columns: int) -> Container: ...
    def add_image(self, id: str, src: str) -> None: ...
    def add_table(self, id: str, rows: list[list[str]]) -> None: ...
    def add_chart(
        self, id: str, kind: str, categories: list[str], series: dict[str, list[float]]
    ) -> None: ...
    def add(self, spec: dict[str, Any]) -> Container: ...

class Slide(Container):
    @property
    def id(self) -> str: ...
    notes: str

class Presentation:
    def __init__(
        self,
        title: str,
        *,
        size: str | None = None,
        author: str | None = None,
        theme: str | None = None,
        template: str | None = None,
        stylesheet: str | None = None,
    ) -> None: ...
    def add_slide(
        self,
        slide: str | dict[str, Any],
        *,
        fade: bool = False,
        notes: str | None = None,
        layout: str | None = None,
    ) -> Slide: ...
    def move_slide(self, id: str, index: int) -> None: ...
    def to_json(self) -> str: ...
    def _replace_authored(self, json: str) -> None: ...
    @staticmethod
    def from_json(json: str) -> Presentation: ...
    def compile(
        self,
        *,
        outputs: Sequence[Output] | None = None,
        strict: bool = False,
        assets: dict[str, bytes] | None = None,
    ) -> CompiledResult: ...
    def pptx_bytes(
        self, strict: bool = False, *, assets: dict[str, bytes] | None = None
    ) -> bytes: ...
    def render_svgs(self) -> list[str]: ...

def sdk_info() -> dict[str, Any]: ...
def compile_request(json: str) -> str: ...
def compile_source(
    entry: str,
    files: dict[str, str],
    *,
    outputs: Sequence[Output] | None = None,
    strict: bool = False,
    assets: dict[str, bytes] | None = None,
) -> CompiledResult: ...
def compile_document(
    document_json: str,
    *,
    outputs: Sequence[Output] | None = None,
    strict: bool = False,
    assets: dict[str, bytes] | None = None,
) -> CompiledResult: ...
def build_document(json: str) -> bytes: ...
def export_project(json: str, strict: bool = False) -> bytes: ...
def preview_project(json: str, strict: bool = False) -> list[str]: ...
def build_file(
    input_path: str,
    output_path: str,
    strict: bool = False,
    *,
    security: str = "trusted-local",
) -> list[str]: ...
def build_str(
    html: str,
    base_dir: str | None = None,
    strict: bool = False,
    *,
    security: str = "trusted-local",
) -> bytes: ...
def render_svgs(
    html: str,
    base_dir: str | None = None,
    show_boxes: bool = False,
    *,
    security: str = "trusted-local",
) -> list[str]: ...
def lint_file(input_path: str, *, security: str = "trusted-local") -> list[str]: ...
