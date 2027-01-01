# Python SDK examples

The `presentlib-rs` wheel installs `presentlib`, the objects-first API used
here, and `presentlib_rs`, the original binding. No PowerPoint, Node.js, or
dataframe library is needed to run the quickstart.

![Sales brief summary preview](previews/sales-brief-1.png)
![Sales brief editable chart and table preview](previews/sales-brief-2.png)

These previews are rendered from the quickstart's SVG output. The corresponding
PowerPoint uses native text, chart, and table objects.

| Example | What it demonstrates |
|---|---|
| [Sales brief](quickstart.py) | Two slides with reusable styles, editable text, a chart and table, notes, strict validation, and SVG previews. |
| [Five migration workflows](migration/reports.py) | Basic authoring, CSV reporting, company templates, responsive layouts, and native math and motion. |
| [Benchmark](migration/benchmark.py) | Measures equivalent title/body decks, separating authoring from export. |
| [Data adapters](../sdk/python_data_smoke.py) | The same chart from optional NumPy, pandas and Polars packages. |

From the repository root, build and install a local wheel:

```sh
python3 -m pip wheel --no-deps -w target/sdk-wheels crates/presentlib-py
python3 -m venv target/sdk-clean-env
target/sdk-clean-env/bin/python -m pip install --no-index --find-links target/sdk-wheels presentlib-rs
target/sdk-clean-env/bin/python -I examples/python/quickstart.py target/python-quickstart
target/sdk-clean-env/bin/python -I examples/python/migration/reports.py target/python-reports
```

On Windows, use `target/sdk-clean-env/Scripts/python.exe`. If you already
have a staged wheel, install it directly instead of rebuilding. See the
[macOS toolchain notes](../../docs/sdk/python-packaging.md) if the wheel will
not load. For the original builder, see [the compatibility example](../sdk/author.py).
