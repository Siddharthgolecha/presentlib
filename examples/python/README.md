# Python SDK examples

The `presentlib-rs` wheel installs `presentlib`, the Pythonic context-manager
API used here, and `presentlib_rs`, the low-level Rust binding. No PowerPoint,
Node.js, or dataframe library is needed to run the quickstart.

![Sales brief summary preview](previews/sales-brief-1.png)
![Sales brief editable chart and table preview](previews/sales-brief-2.png)

These previews were rendered from the quickstart's SVG output. The generated
PowerPoint uses native editable text, chart, and table objects.

| Example | What it demonstrates |
|---|---|
| [Sales brief](quickstart.py) | Context-manager authoring, reusable `kpi_card` component, `Theme`/`Style`, rich inline text, native chart and table, `box_of()`, strict validation, and SVG previews. |
| [SDK showcase](showcase.py) | Four-slide deck combining `Theme.corporate()`, `presentlib.components`, combo charts, styled tables, and motion presets. |
| [Five migration workflows](migration/reports.py) | Basic authoring, CSV reporting, company templates, responsive grids, and pure-Python native math, transitions, and animations. |
| [Benchmark](migration/benchmark.py) | Measures equivalent title/body decks, separating authoring from export. |
| [Data adapters](../sdk/python_data_smoke.py) | The same chart from records and, when they are installed, from NumPy, pandas and Polars. |

From the repository root, build and install a local wheel:

```sh
python3 -m pip wheel --no-deps -w target/sdk-wheels crates/presentlib-py
python3 -m venv target/sdk-clean-env
target/sdk-clean-env/bin/python -m pip install --no-index --find-links target/sdk-wheels presentlib-rs
target/sdk-clean-env/bin/python -I examples/python/quickstart.py target/python-quickstart
target/sdk-clean-env/bin/python -I examples/python/showcase.py target/python-showcase
target/sdk-clean-env/bin/python -I examples/python/migration/reports.py target/python-reports
```

On Windows, use `target/sdk-clean-env/Scripts/python.exe`. See the
[macOS toolchain notes](../../docs/sdk/python-packaging.md) if the wheel will
not load. The [Python SDK guide](../../docs/sdk/python.md) and
[data guide](../../docs/sdk/python-data.md) describe the API. For the low-level
`presentlib_rs` builder, see [the compatibility example](../sdk/author.py).
