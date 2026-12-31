# Moving new PowerPoint generation to PresentLib

Run `examples/python/migration/reports.py OUTPUT` from an installed
PresentLib wheel. Add `--backend python-pptx` for the separate baseline;
install `python-pptx==1.0.2` only for that run. The script writes five cases,
all authored in pure Python.

| Workflow | PresentLib | Baseline and caveats |
|---|---|---|
| Basic | `with deck.slide(): pl.h1(...); pl.shape(...); pl.image(...)` | Layout placeholders plus manually positioned textbox, picture, and shape. |
| Data | `pl.chart(rows, x=..., y=...)` and `pl.table(rows, ...)` | Native chart/workbook and table in both; baseline explicitly positions and sizes them. |
| Corporate | `pl.Deck(..., template=Path(...))` and `pl.placeholder("title", ...)` | The script converts the fixture package content type in memory so `python-pptx` can consume it. Not a general POTX converter. |
| Responsive | `with pl.grid(columns=2, gap=10):` with strict layout validation | Baseline calculates each grid cell's position and fixed width/height. PresentLib lints actual layout geometry. |
| Technical | `pl.Deck(..., transition="fade")`, `pl.h1(..., animate="appear")`, `pl.math(...)` | The baseline writes an ordinary equation string; not an equivalent native motion or math test. |

Use `SourceProject` when you explicitly want static virtual HTML/CSS markup.
Static source does not execute scripts or fetch external resources. For
arbitrary existing PPTX editing, continue using the appropriate existing tool;
`Deck.from_json()` loads authored specs only.
