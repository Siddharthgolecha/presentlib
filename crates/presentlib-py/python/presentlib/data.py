"""Explicit optional data adapters; importing this module needs no dependencies."""

from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from datetime import date
from decimal import Decimal
from typing import TYPE_CHECKING

from ._spec import Cell, ChartData, ChartSeries, TableData, bounded

if TYPE_CHECKING:
    import numpy as np  # type: ignore[import-not-found]
    import pandas as pd  # type: ignore[import-untyped]
    import polars as pl  # type: ignore[import-not-found]


def chart_from_records(
    records: Iterable[Mapping[str, object]], *, category: str, series: Sequence[str]
) -> ChartData:
    """Preserve record order and the explicit series column order."""
    names = bounded(series, 256, "Series columns")
    if not names or len(set(names)) != len(names) or category in names:
        raise ValueError("Select distinct category and series columns")
    labels: list[str | date] = []
    columns: list[list[float | Decimal]] = [[] for _ in names]
    for index, record in enumerate(bounded(records, 10_000, "Records")):
        try:
            label = record[category]
            if not isinstance(label, (str, date)):
                raise TypeError(
                    f"Record {index}, column {category!r}: expected text or date"
                )
            labels.append(label)
            for name, values in zip(names, columns):
                value = record[name]
                if not isinstance(value, (float, int, Decimal)) or isinstance(
                    value, bool
                ):
                    raise TypeError(
                        f"Record {index}, column {name!r}: expected a numeric scalar"
                    )
                values.append(value)
        except KeyError as error:
            raise ValueError(
                f"Record {index}: missing column {error.args[0]!r}"
            ) from error
    return ChartData(
        labels, (ChartSeries(name, values) for name, values in zip(names, columns))
    )


def chart_from_pandas(
    frame: pd.DataFrame, *, category: str, series: Sequence[str]
) -> ChartData:
    """Read selected columns from a pandas DataFrame (rows are observations)."""
    if not frame.columns.is_unique or len(frame) > 10_000:
        raise ValueError("Expected unique columns and at most 10000 rows")
    names = bounded(series, 256, "Series columns")
    return chart_from_records(
        frame.loc[:, [category, *names]].to_dict("records"),
        category=category,
        series=names,
    )


def chart_from_polars(
    frame: pl.DataFrame, *, category: str, series: Sequence[str]
) -> ChartData:
    """Read selected columns from a Polars DataFrame (rows are observations)."""
    names = bounded(series, 256, "Series columns")
    return chart_from_records(
        frame.select(category, *names).iter_rows(named=True),
        category=category,
        series=names,
    )


def chart_from_numpy(
    categories: Iterable[str | date], values: np.ndarray, *, series: Sequence[str]
) -> ChartData:
    """Read a numeric matrix with one observation per row and one series per column."""
    names = bounded(series, 256, "Series columns")
    if (
        values.ndim != 2
        or values.shape[0] > 10_000
        or values.shape[1] != len(names)
        or values.dtype.kind not in "iuf"
        or hasattr(values, "mask")
    ):
        raise ValueError(
            "Expected an unmasked numeric matrix with one column per series"
        )
    return ChartData(
        categories,
        (
            ChartSeries(name, values[:, index].tolist())
            for index, name in enumerate(names)
        ),
    )


def table_from_records(
    records: Iterable[Mapping[str, Cell]],
    *,
    columns: Sequence[str],
    header: bool = True,
) -> TableData:
    """Read explicit columns in order; render None as an empty table cell."""
    names = bounded(columns, 256, "Columns")
    if not names or len(set(names)) != len(names):
        raise ValueError("Select at least one column, without duplicates")

    def rows() -> Iterable[Iterable[Cell]]:
        if header:
            yield names
        for index, record in enumerate(records):
            try:
                yield tuple(record[name] for name in names)
            except KeyError as error:
                raise ValueError(
                    f"Record {index}: missing column {error.args[0]!r}"
                ) from error

    return TableData(rows())
