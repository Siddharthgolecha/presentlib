# Moving new PowerPoint generation to PresentLib

Run `examples/python/migration/reports.py OUTPUT` from an installed
PresentLib wheel. Add `--backend python-pptx` for the separate baseline;
install `python-pptx==1.0.2` only for that run. The script writes five cases.

| Workflow | PresentLib | Baseline and caveats |
|---|---|---|
| Basic | `Slide(Text(...), Shape(...), Image(...), notes=...)` | Layout placeholders plus manually positioned textbox, picture, and shape. |
| Data | `Chart(ChartData(...))` and `Table(TableData(...))` | Native chart/workbook and table in both; baseline explicitly positions and sizes them. |
| Corporate | Supply template bytes, then author against a named layout and placeholder. | The script converts the fixture package content type in memory so `python-pptx` can consume it. Not a general POTX converter. |
| Responsive | `Grid(..., columns=2)` and a positioned `Frame`. | Baseline calculates each grid cell’s position and fixed width/height. PresentLib can lint actual layout, not just input dimensions. |
| Technical | `SourceProject` exports editable math, animation, transition, SVG and diagnostics. | The baseline writes an ordinary equation string. It is not an equivalent native motion or math test. |

Use source mode for advanced chart formatting, equations, diagrams, and media
not exposed by typed classes. Static source does not execute scripts or fetch
external resources. For arbitrary existing PPTX editing, continue using the
appropriate existing tool; `Presentation.from_json()` loads authored specs only.
