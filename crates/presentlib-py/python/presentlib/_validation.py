"""Shared limits and validation helpers for authoring values."""

from __future__ import annotations

from collections.abc import Iterable
from decimal import Decimal
from itertools import islice
from math import isfinite
from typing import Any, TypeVar

MAX_ITEMS = 10_000
MAX_COLUMNS = 256

Item = TypeVar("Item")


def bounded(values: Iterable[Item], count: int, label: str) -> tuple[Item, ...]:
    """Collect up to ``count`` items from ``values``, rejecting text/bytes."""
    if isinstance(values, (str, bytes, bytearray)):
        raise TypeError(f"{label} must be an iterable of items, not text or bytes")
    items = tuple(islice(values, count + 1))
    if len(items) > count:
        raise ValueError(f"{label} exceeds {count} items")
    return items


def bounded_items(values: Iterable[Item], count: int, label: str) -> tuple[Item, ...]:
    """Like :func:`bounded`, but every failure is a ``ValueError`` (Pydantic validators)."""
    try:
        return bounded(values, count, label)
    except TypeError as error:
        raise ValueError(str(error)) from error


def printable_label(value: str) -> str:
    """Return ``value`` if it is a nonempty printable string."""
    if not isinstance(value, str) or not value.strip() or not value.isprintable():
        raise ValueError("Expected a nonempty printable label")
    return value


def finite_number(value: Any, where: str) -> float:
    """Return ``value`` as a finite float; reject bool, non-numbers, NaN and infinity."""
    if isinstance(value, bool) or not isinstance(value, (int, float, Decimal)):
        raise TypeError(f"{where}: expected a number")
    try:
        number = float(value)
    except OverflowError as error:
        raise ValueError(f"{where}: out of range") from error
    if not isfinite(number):
        raise ValueError(f"{where}: expected a finite number")
    return number


def default_series_name(index: int) -> str:
    """Return the 1-based fallback name for an unnamed chart series."""
    return f"Series {index + 1}"
