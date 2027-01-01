"""Run after installing NumPy, pandas and Polars in the test venv."""

from io import BytesIO
from zipfile import ZipFile

import numpy as np
import pandas as pd
import polars as pl
from presentlib import Chart, Presentation, Slide, Text
from presentlib.data import chart_from_numpy, chart_from_pandas, chart_from_polars

columns = {"city": ["Paris, France", "東京"], "zulu": [1.25, 2.5], "alpha": [3, 4]}
names = ("zulu", "alpha")
data = chart_from_pandas(pd.DataFrame(columns), category="city", series=names)
assert data == chart_from_polars(pl.DataFrame(columns), category="city", series=names)
assert data == chart_from_numpy(
    columns["city"], np.array([[1.25, 3], [2.5, 4]]), series=names
)

for invalid in (np.array([[1, np.nan], [2, 3]]), np.ma.masked_array([[1, 2], [3, 4]])):
    try:
        chart_from_numpy(columns["city"], invalid, series=names)
    except ValueError:
        pass
    else:
        raise AssertionError("Accepted invalid NumPy input")

deck = Presentation("Adapter report")
deck.slides.extend(Slide(Text(name, heading=True), Chart(data)) for name in names)
result = deck.compile()
assert result.pptx is not None
with ZipFile(BytesIO(result.pptx)) as package:
    assert sum(part.endswith(".xlsx") for part in package.namelist()) == 2
print(
    f"NumPy {np.__version__}, pandas {pd.__version__}, Polars {pl.__version__}: passed"
)
