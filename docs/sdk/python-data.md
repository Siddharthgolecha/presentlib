# Data-driven Python reports

`presentlib` accepts charts, tables, and images with zero hard runtime
dependencies on pandas, Polars, NumPy, Pillow, or Matplotlib.

## Charts and tables

Pass `ChartData`/`TableData`, lists of record dicts, 2D sequences, or optional
pandas/Polars DataFrames and NumPy arrays directly to `pl.chart(...)` and
`pl.table(...)`:

```python
import presentlib as pl

rows = [
    {"region": "Paris, France", "plan": 100, "actual": 112},
    {"region": "東京", "plan": 104, "actual": 106},
]

deck = pl.Deck("Sales")
with deck.slide():
    pl.chart(rows, x="region", y=["plan", "actual"], kind="column", height=240)
    pl.table(rows, columns=["region", "plan", "actual"], headers=["Region", "Plan", "Actual"])
deck.save("sales.pptx")
```

For strict explicit conversion, `presentlib.data` still exposes
`chart_from_records()`, `chart_from_pandas()`, `chart_from_polars()`,
`chart_from_numpy()`, and `table_from_records()`. `ChartData` preserves label
order, commas, quotes, and Unicode, converts `date` objects to ISO strings, and
rejects booleans, missing values, numeric strings, and NaN/infinity.

## Images and templates

- `pl.image(Path("logo.png"))` and `pl.Deck(..., template=Path("brand.potx"))`
  read local files on the Python side into content-addressed deduplicated virtual
  bytes before calling Rust.
- `pl.image(raw_bytes, ext="png")`, `pl.image(pil_image)`, and
  `pl.image(matplotlib_fig, dpi=200)` (or `format="svg"`) encode directly into
  virtual asset bytes.
- Plain `str` paths (`pl.image("images/brand.png")`) remain strictly virtual
  asset keys and never read local disk silently.
