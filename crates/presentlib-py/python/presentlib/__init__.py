"""Compose editable PowerPoint decks with the PresentLib Rust engine."""

from presentlib_rs import CompileError as CompileError
from presentlib_rs import Diagnostic as Diagnostic

from ._document import (
    ChartHandle as ChartHandle,
)
from ._document import (
    ContainerHandle as ContainerHandle,
)
from ._document import (
    ElementHandle as ElementHandle,
)
from ._document import (
    ImageHandle as ImageHandle,
)
from ._document import (
    Nodes as Nodes,
)
from ._document import (
    Presentation as Presentation,
)
from ._document import (
    SlideHandle as SlideHandle,
)
from ._document import (
    TextHandle as TextHandle,
)
from ._result import (
    CompiledResult as CompiledResult,
)
from ._result import (
    Inspection as Inspection,
)
from ._result import (
    LayoutNode as LayoutNode,
)
from ._result import (
    LayoutSlide as LayoutSlide,
)
from ._result import (
    SourceProject as SourceProject,
)
from ._spec import (
    Box as Box,
)
from ._spec import (
    Chart as Chart,
)
from ._spec import (
    ChartData as ChartData,
)
from ._spec import (
    ChartSeries as ChartSeries,
)
from ._spec import (
    Column as Column,
)
from ._spec import (
    Element as Element,
)
from ._spec import (
    Frame as Frame,
)
from ._spec import (
    Grid as Grid,
)
from ._spec import (
    Image as Image,
)
from ._spec import (
    Row as Row,
)
from ._spec import (
    Shape as Shape,
)
from ._spec import (
    Slide as Slide,
)
from ._spec import (
    Table as Table,
)
from ._spec import (
    TableData as TableData,
)
from ._spec import (
    Text as Text,
)
from ._spec import (
    TextStyle as TextStyle,
)
