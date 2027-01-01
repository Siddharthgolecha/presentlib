"""Compatibility API for the native compiler and Phase 2.1 builder."""

from typing import Literal, Protocol

from .presentlib_rs import *

Output = Literal["pptx", "svg", "layout", "lint"]


class BinaryWriter(Protocol):
    def write(self, data: bytes, /) -> int: ...
