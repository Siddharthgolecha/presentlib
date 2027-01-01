"""Check the optional NumPy, pandas and Polars chart adapters.

Each adapter is checked when its package is installed and skipped otherwise.
The records adapter, which needs no extra package, is always checked.
"""

from importlib import import_module
from io import BytesIO
from types import ModuleType
from zipfile import ZipFile

import presentlib as pl
from presentlib.data import (
    chart_from_numpy,
    chart_from_pandas,
    chart_from_polars,
    chart_from_records,
)


def optional(name: str) -> ModuleType | None:
    try:
        return import_module(name)
    except ImportError:
        return None


np, pd, polars = optional("numpy"), optional("pandas"), optional("polars")

columns = {"city": ["Paris, France", "東京"], "zulu": [1.25, 2.5], "alpha": [3, 4]}
names = ("zulu", "alpha")
records = [dict(zip(columns, row)) for row in zip(*columns.values())]
data = chart_from_records(records, category="city", series=names)
checked = ["records"]

if pd is not None:
    assert data == chart_from_pandas(
        pd.DataFrame(columns), category="city", series=names
    )
    checked.append(f"pandas {pd.__version__}")
if polars is not None:
    assert data == chart_from_polars(
        polars.DataFrame(columns), category="city", series=names
    )
    checked.append(f"Polars {polars.__version__}")
if np is not None:
    assert data == chart_from_numpy(
        columns["city"], np.array([[1.25, 3], [2.5, 4]]), series=names
    )
    for invalid in (
        np.array([[1, np.nan], [2, 3]]),
        np.ma.masked_array([[1, 2], [3, 4]]),
    ):
        try:
            chart_from_numpy(columns["city"], invalid, series=names)
        except ValueError:
            pass
        else:
            raise AssertionError("Accepted invalid NumPy input")
    checked.append(f"NumPy {np.__version__}")

deck = pl.Deck("Adapter report")
for name in names:
    with deck.slide():
        pl.h2(name)
        pl.chart(data, height=240)
result = deck.compile(strict=True)
assert result.pptx is not None
with ZipFile(BytesIO(result.pptx)) as package:
    assert sum(part.endswith(".xlsx") for part in package.namelist()) == 2

skipped = [
    label
    for label, module in (("NumPy", np), ("pandas", pd), ("Polars", polars))
    if module is None
]
print("Checked " + ", ".join(checked) + ": passed")
if skipped:
    print("Skipped (not installed): " + ", ".join(skipped))
