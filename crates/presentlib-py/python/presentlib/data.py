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

from ._data_types import Cell, ChartData, ChartSeries, TableData
from ._validation import MAX_COLUMNS, MAX_ITEMS, bounded, default_series_name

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

_DEFAULT_IMAGE_FORMAT = "png"
_DEFAULT_IMAGE_DPI = 200
_ASSET_DIGEST_HEX_LEN = 16
_PIL_FORMAT_ALIASES: dict[str, str] = {"JPG": "JPEG"}
_UNSUPPORTED_CHART_SOURCE_ERROR = (
    "Unsupported chart source; expected ChartData, DataFrame, ndarray, "
    "dict of series, or sequence of record dicts"
)
_UNSUPPORTED_IMAGE_SOURCE_ERROR = (
    "Unsupported image source; expected virtual str key, Path, bytes, "
    "PIL.Image, or matplotlib Figure"
)


def chart_from_records(
    records: Iterable[Mapping[str, object]], *, category: str, series: Sequence[str]
) -> ChartData:
    """Preserve record order and the explicit series column order."""
    names = bounded(series, MAX_COLUMNS, "Series columns")
    if not names or len(set(names)) != len(names) or category in names:
        raise ValueError("Select distinct category and series columns")
    labels: list[str | date] = []
    columns: list[list[float | Decimal]] = [[] for _ in names]
    for index, record in enumerate(bounded(records, MAX_ITEMS, "Records")):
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
    if not frame.columns.is_unique or len(frame) > MAX_ITEMS:
        raise ValueError(f"Expected unique columns and at most {MAX_ITEMS} rows")
    names = bounded(series, MAX_COLUMNS, "Series columns")
    return chart_from_records(
        frame.loc[:, [category, *names]].to_dict("records"),
        category=category,
        series=names,
    )


def chart_from_polars(
    frame: pl.DataFrame, *, category: str, series: Sequence[str]
) -> ChartData:
    """Read selected columns from a Polars DataFrame (rows are observations)."""
    names = bounded(series, MAX_COLUMNS, "Series columns")
    return chart_from_records(
        frame.select(category, *names).iter_rows(named=True),
        category=category,
        series=names,
    )


def chart_from_numpy(
    categories: Iterable[str | date], values: np.ndarray, *, series: Sequence[str]
) -> ChartData:
    """Read a numeric matrix with one observation per row and one series per column."""
    names = bounded(series, MAX_COLUMNS, "Series columns")
    if (
        values.ndim != 2
        or values.shape[0] > MAX_ITEMS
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
    names = bounded(columns, MAX_COLUMNS, "Columns")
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


def _is_plain_iterable(obj: object) -> bool:
    return isinstance(obj, Iterable) and not isinstance(obj, (str, bytes, bytearray))


def _is_pil_image(obj: object) -> bool:
    return hasattr(obj, "save") and type(obj).__module__.startswith("PIL")


def _is_matplotlib_figure(obj: object) -> bool:
    return hasattr(obj, "savefig")


def _chart_series_from_mapping(
    data: Mapping[Any, Iterable[float | Decimal]],
) -> list[ChartSeries]:
    return [ChartSeries(str(name), values) for name, values in data.items()]


def _chart_from_dataframe(
    source: Any, x: str | None, series_names: list[str] | None
) -> ChartData:
    read_frame = chart_from_pandas if _is_pandas_df(source) else chart_from_polars
    cols = [str(c) for c in source.columns]
    cat_col = x or (cols[0] if cols else "")
    val_cols = series_names or [c for c in cols if c != cat_col]
    return read_frame(source, category=cat_col, series=val_cols)


def _chart_from_numpy_source(
    source: Any,
    categories: Iterable[str | date] | None,
    series_names: list[str] | None,
) -> ChartData:
    if categories is None:
        cats: list[str | date] = [str(i + 1) for i in range(int(source.shape[0]))]
    else:
        cats = list(categories)
    if series_names is None:
        n_cols = int(source.shape[1]) if source.ndim == 2 else 1
        series_names = [default_series_name(i) for i in range(n_cols)]
    matrix = source.reshape(-1, 1) if source.ndim == 1 else source
    return chart_from_numpy(cats, matrix, series=series_names)


def _chart_from_mapping(
    source: Mapping[Any, Any],
    categories: Iterable[str | date] | None,
    series: Any,
) -> ChartData:
    cats_arg = categories if categories is not None else source.get("categories")
    if cats_arg is None:
        raise ValueError("Mapping chart source requires 'categories' or categories=")
    if isinstance(series, Mapping):
        data_map = dict(series)
    else:
        data_map = {k: v for k, v in source.items() if k != "categories"}
    return ChartData(cats_arg, _chart_series_from_mapping(data_map))


def _resolve_series_names(
    y: str | Sequence[str] | None,
    series: Sequence[str] | Mapping[str, Iterable[float | Decimal]] | None,
) -> list[str] | None:
    if (names := _normalize_series_names(y)) is not None:
        return names
    if isinstance(series, Sequence) and not isinstance(series, str):
        return list(series)
    return None


def _chart_from_iterable(
    source: Iterable[Any],
    x: str | None,
    series_names: list[str] | None,
    categories: Iterable[str | date] | None,
    series: Any,
) -> ChartData:
    if categories is not None and isinstance(series, Mapping):
        return ChartData(categories, _chart_series_from_mapping(series))
    items = list(bounded(source, MAX_ITEMS, "Records"))
    if items and isinstance(items[0], Mapping):
        keys = [str(k) for k in items[0]]
        cat_col = x or keys[0]
        val_cols = series_names or [k for k in keys if k != cat_col]
        return chart_from_records(items, category=cat_col, series=val_cols)
    if categories is not None and items and isinstance(items[0], ChartSeries):
        return ChartData(categories, items)
    raise TypeError(_UNSUPPORTED_CHART_SOURCE_ERROR)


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
    series_names = _resolve_series_names(y, series)
    if _is_pandas_df(source) or _is_polars_df(source):
        return _chart_from_dataframe(source, x, series_names)
    if _is_numpy_array(source):
        return _chart_from_numpy_source(source, categories, series_names)
    if isinstance(source, Mapping):
        return _chart_from_mapping(source, categories, series)
    if _is_plain_iterable(source):
        return _chart_from_iterable(source, x, series_names, categories, series)
    raise TypeError(_UNSUPPORTED_CHART_SOURCE_ERROR)


def _table_with_header(
    head: Iterable[Cell] | None, body: Iterable[Iterable[Cell]]
) -> TableData:
    rows: list[Iterable[Cell]] = [] if head is None else [head]
    rows.extend(body)
    return TableData(rows)


def _header_row(
    header: bool, headers: Sequence[str] | None, cols: list[str] | None = None
) -> list[str] | None:
    if headers is not None:
        return list(headers)
    if not header:
        return None
    return cols


def _table_from_dataframe(
    source: Any,
    columns: Sequence[str] | None,
    headers: Sequence[str] | None,
    header: bool,
) -> TableData:
    cols = list(columns) if columns is not None else [str(c) for c in source.columns]
    if _is_pandas_df(source):
        body = source.loc[:, cols].itertuples(index=False, name=None)
    else:
        body = source.select(cols).iter_rows()
    return _table_with_header(_header_row(header, headers, cols), body)


def _table_from_items(
    items: list[Any],
    columns: Sequence[str] | None,
    headers: Sequence[str] | None,
    header: bool,
) -> TableData:
    if not isinstance(items[0], Mapping):
        return _table_with_header(_header_row(header, headers), items)
    cols = list(columns) if columns is not None else [str(k) for k in items[0]]
    body: list[Iterable[Cell]] = []
    for idx, rec in enumerate(items):
        try:
            body.append(tuple(rec[col] for col in cols))
        except KeyError as error:
            raise ValueError(
                f"Record {idx}: missing column {error.args[0]!r}"
            ) from error
    return _table_with_header(_header_row(header, headers, cols), body)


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
    if _is_pandas_df(source) or _is_polars_df(source):
        return _table_from_dataframe(source, columns, headers, header)
    if _is_plain_iterable(source):
        items = list(bounded(source, MAX_ITEMS, "Rows"))
        if not items:
            raise ValueError("Expected at least one row")
        return _table_from_items(items, columns, headers, header)

    raise TypeError(
        "Unsupported table source; expected TableData, DataFrame, "
        "sequence of record dicts, or 2D sequence"
    )


def _content_asset_key(data: bytes, ext: str) -> str:
    clean_ext = ext.lstrip(".").lower() or _DEFAULT_IMAGE_FORMAT
    digest = hashlib.sha256(data).hexdigest()[:_ASSET_DIGEST_HEX_LEN]
    return f"assets/{digest}.{clean_ext}"


def _pil_image_bytes(image: Any, fmt: str) -> bytes:
    buf = BytesIO()
    upper_fmt = fmt.upper()
    target_fmt = _PIL_FORMAT_ALIASES.get(upper_fmt, upper_fmt)
    image.save(buf, format=target_fmt)
    return buf.getvalue()


def _matplotlib_figure_bytes(figure: Any, fmt: str, dpi: int) -> bytes:
    buf = BytesIO()
    save_kwargs: dict[str, Any] = {"format": fmt, "bbox_inches": "tight"}
    if fmt != "svg":
        save_kwargs["dpi"] = dpi
        save_kwargs["transparent"] = True
    figure.savefig(buf, **save_kwargs)
    return buf.getvalue()


def _read_image_bytes(
    source: Any, *, fmt: str, dpi: int, ext: str | None
) -> tuple[bytes, str]:
    if isinstance(source, PathLike):
        path = Path(source)
        return path.read_bytes(), ext or path.suffix.lstrip(".") or fmt
    if isinstance(source, (bytes, bytearray)):
        return bytes(source), fmt
    if _is_pil_image(source):
        return _pil_image_bytes(source, fmt), fmt
    if _is_matplotlib_figure(source):
        return _matplotlib_figure_bytes(source, fmt.lower(), dpi), fmt
    raise TypeError(_UNSUPPORTED_IMAGE_SOURCE_ERROR)


def coerce_image_source(
    source: Any,
    *,
    format: str = _DEFAULT_IMAGE_FORMAT,
    dpi: int = _DEFAULT_IMAGE_DPI,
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

    fmt = ext or format or _DEFAULT_IMAGE_FORMAT
    data, resolved_ext = _read_image_bytes(source, fmt=fmt, dpi=dpi, ext=ext)
    return _content_asset_key(data, resolved_ext), data
