# Data-driven Python reports

Use immutable, reusable data objects. `ChartData` takes observations in category
order and `ChartSeries` in displayed series order. Labels preserve commas,
quotes, Unicode, and surrounding spaces; dates become ISO labels. Chart
values become finite double-precision numbers. Reject missing values,
booleans, numeric strings, and NaN/infinity rather than replacing them.

```python
from presentlib import Chart, ChartData, ChartSeries, Frame, Presentation, Slide

sales = ChartData(["Paris, France", "東京"], [ChartSeries("Actual", [112, 106])])
deck = Presentation("Sales")
deck.slides.append(Slide(Chart(sales, frame=Frame(height=240))))
deck.save("sales.pptx")
```

`presentlib.data.chart_from_records()` takes the category column and ordered
series columns explicitly. Convert CSV numeric columns before passing records.
`chart_from_pandas()` and `chart_from_polars()` select the same named columns;
`chart_from_numpy()` expects an unmasked numeric matrix with observations down
the rows. No dataframe package is imported by the SDK at runtime. `TableData`
requires a rectangular table, converts text/date/numeric cells to display
strings, and renders `None` as an empty cell. Oversized iterables are rejected;
the Rust document and virtual asset limits still apply.
