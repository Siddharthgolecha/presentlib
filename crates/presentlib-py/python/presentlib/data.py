"""Explicit optional data adapters plus zero-dependency duck-typed coercion."""

from __future__ import annotations

import hashlib
from collections.abc import Iterable, Mapping, Sequence
from datetime import date
from decimal import Decimal
from io import BytesIO
from os import PathLike
from pathlib import Path
from typing import TYPE_CHECKING, Any

from ._data_types import Cell, ChartData, ChartSeries, TableData, bounded

if TYPE_CHECKING:
    import numpy as np  # type: ignore[import-not-found]
    import pandas as pd  # type: ignore[import-untyped]
    import polars as pl  # type: ignore[import-not-found]

__all__ = [
    "Cell",
    "ChartData",
    "ChartSeries",
    "TableData",
    "bounded",
    "chart_from_numpy",
    "chart_from_pandas",
    "chart_from_polars",
    "chart_from_records",
    "coerce_chart_data",
    "coerce_image_source",
    "coerce_table_data",
    "table_from_records",
]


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


def _is_pandas_df(obj: object) -> bool:
    return (
        hasattr(obj, "to_dict")
        and hasattr(obj, "columns")
        and hasattr(obj, "loc")
        and type(obj).__module__.startswith("pandas")
    )


def _is_polars_df(obj: object) -> bool:
    return (
        hasattr(obj, "iter_rows")
        and hasattr(obj, "select")
        and hasattr(obj, "columns")
        and type(obj).__module__.startswith("polars")
    )


def _is_numpy_array(obj: object) -> bool:
    return (
        hasattr(obj, "ndim")
        and hasattr(obj, "shape")
        and hasattr(obj, "dtype")
        and type(obj).__module__.startswith("numpy")
    )


def _normalize_series_names(y: str | Sequence[str] | None) -> list[str] | None:
    if y is None:
        return None
    if isinstance(y, str):
        return [y]
    return list(y)


def coerce_chart_data(
    source: Any,
    *,
    x: str | None = None,
    y: str | Sequence[str] | None = None,
    categories: Iterable[str | date] | None = None,
    series: Sequence[str] | Mapping[str, Iterable[float | Decimal]] | None = None,
) -> ChartData:
    """Convert ``ChartData``, DataFrames, NumPy arrays, mappings, or records to ``ChartData``."""
    if isinstance(source, ChartData):
        return source

    series_names = _normalize_series_names(y)
    if series_names is None and isinstance(series, Sequence) and not isinstance(series, str):
        series_names = list(series)

    if _is_pandas_df(source):
        cols = [str(c) for c in source.columns]
        cat_col = x or (cols[0] if cols else "")
        val_cols = series_names or [c for c in cols if c != cat_col]
        return chart_from_pandas(source, category=cat_col, series=val_cols)

    if _is_polars_df(source):
        cols = [str(c) for c in source.columns]
        cat_col = x or (cols[0] if cols else "")
        val_cols = series_names or [c for c in cols if c != cat_col]
        return chart_from_polars(source, category=cat_col, series=val_cols)

    if _is_numpy_array(source):
        if categories is None:
            cats: list[str | date] = [str(i + 1) for i in range(int(source.shape[0]))]
        else:
            cats = list(categories)
        if series_names is None:
            n_cols = int(source.shape[1]) if source.ndim == 2 else 1
            series_names = [f"Series {i + 1}" for i in range(n_cols)]
        matrix = source.reshape(-1, 1) if source.ndim == 1 else source
        return chart_from_numpy(cats, matrix, series=series_names)

    if isinstance(source, Mapping):
        cats_arg = categories if categories is not None else source.get("categories")
        if cats_arg is None:
            raise ValueError("Mapping chart source requires 'categories' or categories=")
        data_map = {
            k: v
            for k, v in source.items()
            if k != "categories"
        }
        if isinstance(series, Mapping):
            data_map = dict(series)
        return ChartData(
            cats_arg,
            [ChartSeries(str(name), vals) for name, vals in data_map.items()],
        )

    if isinstance(source, Iterable) and not isinstance(source, (str, bytes, bytearray)):
        if categories is not None and isinstance(series, Mapping):
            return ChartData(
                categories,
                [ChartSeries(str(name), vals) for name, vals in series.items()],
            )
        items = list(bounded(source, 10_000, "Records"))
        if items and isinstance(items[0], Mapping):
            keys = [str(k) for k in items[0]]
            cat_col = x or keys[0]
            val_cols = series_names or [k for k in keys if k != cat_col]
            return chart_from_records(items, category=cat_col, series=val_cols)
        if categories is not None and items and isinstance(items[0], ChartSeries):
            return ChartData(categories, items)

    raise TypeError(
        "Unsupported chart source; expected ChartData, DataFrame, ndarray, "
        "dict of series, or sequence of record dicts"
    )


def coerce_table_data(
    source: Any,
    *,
    columns: Sequence[str] | None = None,
    headers: Sequence[str] | None = None,
    header: bool = True,
) -> TableData:
    """Convert ``TableData``, DataFrames, record dicts, or 2D sequences to ``TableData``."""
    if isinstance(source, TableData):
        return source

    if _is_pandas_df(source):
        cols = list(columns) if columns is not None else [str(c) for c in source.columns]
        selected = source.loc[:, cols]
        rows: list[Iterable[Cell]] = []
        if header:
            rows.append(list(headers) if headers is not None else cols)
        rows.extend(selected.itertuples(index=False, name=None))
        return TableData(rows)

    if _is_polars_df(source):
        cols = list(columns) if columns is not None else [str(c) for c in source.columns]
        selected = source.select(cols)
        rows = []
        if header:
            rows.append(list(headers) if headers is not None else cols)
        rows.extend(selected.iter_rows())
        return TableData(rows)

    if isinstance(source, Iterable) and not isinstance(source, (str, bytes, bytearray)):
        items = list(bounded(source, 10_000, "Rows"))
        if not items:
            raise ValueError("Expected at least one row")
        if isinstance(items[0], Mapping):
            cols = list(columns) if columns is not None else [str(k) for k in items[0]]
            rows = []
            if header:
                rows.append(list(headers) if headers is not None else cols)
            for idx, rec in enumerate(items):
                try:
                    rows.append(tuple(rec[col] for col in cols))
                except KeyError as error:
                    raise ValueError(
                        f"Record {idx}: missing column {error.args[0]!r}"
                    ) from error
            return TableData(rows)
        rows = []
        if headers is not None:
            rows.append(tuple(headers))
        rows.extend(items)
        return TableData(rows)

    raise TypeError(
        "Unsupported table source; expected TableData, DataFrame, "
        "sequence of record dicts, or 2D sequence"
    )


def _content_asset_key(data: bytes, ext: str) -> str:
    clean_ext = ext.lstrip(".").lower() or "png"
    digest = hashlib.sha256(data).hexdigest()[:16]
    return f"assets/{digest}.{clean_ext}"


def coerce_image_source(
    source: Any,
    *,
    format: str = "png",
    dpi: int = 200,
    ext: str | None = None,
) -> tuple[str, bytes | None]:
    """Ingest ``Path``, ``bytes``, PIL Image, or matplotlib Figure into a virtual asset key.

    Plain ``str`` values are treated strictly as virtual asset keys and never read
    from the local filesystem.
    """
    if isinstance(source, str):
        if not source.strip():
            raise ValueError("Image virtual path cannot be empty")
        return source, None

    if isinstance(source, PathLike):
        path = Path(source)
        data = path.read_bytes()
        suffix = ext or path.suffix.lstrip(".") or format
        return _content_asset_key(data, suffix), data

    if isinstance(source, (bytes, bytearray)):
        data = bytes(source)
        return _content_asset_key(data, ext or format), data

    # Duck-typed PIL.Image.Image
    if hasattr(source, "save") and type(source).__module__.startswith("PIL"):
        buf = BytesIO()
        target_fmt = (ext or format or "png").upper()
        if target_fmt == "JPG":
            target_fmt = "JPEG"
        source.save(buf, format=target_fmt)
        data = buf.getvalue()
        return _content_asset_key(data, (ext or format or "png").lower()), data

    # Duck-typed matplotlib.figure.Figure
    if hasattr(source, "savefig"):
        buf = BytesIO()
        target_ext = (ext or format or "png").lower()
        save_kwargs: dict[str, Any] = {"format": target_ext, "bbox_inches": "tight"}
        if target_ext != "svg":
            save_kwargs["dpi"] = dpi
            save_kwargs["transparent"] = True
        source.savefig(buf, **save_kwargs)
        data = buf.getvalue()
        return _content_asset_key(data, target_ext), data

    raise TypeError(
        "Unsupported image source; expected virtual str key, Path, bytes, "
        "PIL.Image, or matplotlib Figure"
    )
