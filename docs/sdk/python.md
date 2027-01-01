# Authoring from Python

Install the `presentlib-rs` wheel and import `presentlib` for the Pythonic
context-manager API. `presentlib_rs` remains available as the low-level native
binding and compatibility interface.

Run the [sales brief quickstart](../../examples/python/quickstart.py) or choose
from the [full Python example list](../../examples/python/README.md).

```python
import presentlib as pl

deck = pl.Deck(
    "Regional sales",
    size="16:9",
    author="Finance",
    theme=pl.Theme(background="#f6f8f7", primary="#173e43", accent="#17665b"),
    stylesheet="slide { padding: 42pt; gap: 16pt; }",
)

def kpi_card(label: str, value: str) -> pl.Card:
    with pl.card(padding=16, fill="#ffffff", radius=8) as card:
        pl.text(label, size=12, color="#556668")
        pl.text(value, size=22, bold=True, color="#17665b")
    return card

with deck.slide(id="summary", transition="fade") as slide:
    slide.notes = "Discuss both regions."
    title = pl.h1("Regional sales", size=32, bold=True)
    with pl.row(gap=16):
        kpi_card("East", "$112M")
        kpi_card("West", "$104M")
    pl.p("East beat plan by ", pl.b("+$12M"), ".")

result = deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
print(result.box_of(title))
result.save_pptx("regional-sales.pptx")
```

## Key design principles

- **Python-owned mutable tree:** Build slides, rows, cards, text, charts, tables,
  math, code blocks, lists, and Markdown directly in Python with zero
  per-mutation Rust round-trips. Compilation serializes once and runs inside a
  single GIL-released Rust call (`presentlib_rs.compile_document`).
- **Context managers + positional children:** Use `with pl.row():` for natural
  `for`/`if` composition, or pass children directly (`pl.row(pl.text("A"),
  pl.text("B"))`) for compact layouts. Nesting uses `contextvars.ContextVar` so
  threads and async tasks stay isolated.
- **Styling precedence:** `Deck.theme` → `Deck.stylesheet` → element `classes` →
  element `style=Style(...)` (composable via `|`) → direct keyword arguments.
  Numeric lengths normalize to `pt`; strings like `"50%"` or `"1fr"` pass through.
- **Rich elements without raw HTML:** Interleaved inline text (`pl.p("A ",
  pl.b("B"))`), `pl.md(...)`, `pl.ul`/`pl.ol`, `pl.math(...)`,
  `pl.codeblock(...)`, `pl.divider()`, `pl.spacer()`, `pl.card()`, `pl.stack()`,
  and slide transitions (`transition="fade"`) compile natively through the
  additive `"rich-document"` `v1` capability.
- **Notebooks & AI agents:** `Deck._repr_html_()` renders an interactive
  zero-CDN SVG slide carousel, `Slide._repr_svg_()` renders single-slide
  previews, `deck.preview()` serves or writes a standalone HTML viewer, and
  `result.box_of(el)` / `result.warnings` / `result.has_overflow` support layout
  inspection.

`deck.validate()` checks layout without exporting. Use `deck.save(path)` for
atomic PPTX export, `Deck.from_json(deck.to_json())` for authored-intent
round-trips, and `SourceProject` for static virtual HTML/CSS projects. See
[data](python-data.md), [migration](python-migration.md), and
[package staging](python-packaging.md).

## Rich charts, tables and motion

```python
import presentlib as pl

deck = pl.Deck("Executive review", transition=pl.Transition.fade(duration=400))
with deck.slide(transition=pl.Transition.push(direction="left", advance_after=5000)):
    pl.h1("Revenue vs Margin", animate=pl.Animation.fly_in(direction="left", delay=150))
    data = pl.ChartData(
        ["Q1", "Q2", "Q3"],
        [
            pl.ChartSeries("Revenue", [100, 120, 135], kind="column", color="#173e43",
                           trendlines=[pl.Trendline("linear", display_r2=True)],
                           error_bars=pl.ErrorBars("fixed", value=5)),
            pl.ChartSeries("Margin %", [18, 21, 24], kind="line", axis="right", smooth=True),
        ],
    )
    pl.chart(
        data,
        kind="combo",
        legend=pl.Legend(pos="top"),
        data_labels=pl.DataLabels(position="above"),
        axes=[pl.Axis("left", title="$M"), pl.Axis("right", title="%")],
        ref_lines=[pl.RefLine(110, label="Target")],
        height=240,
    )
```

Use `pl.ChartItem` for ChartEx visuals (`waterfall`, `funnel`, `treemap`,
`histogram`, `box-whisker`, `sunburst`). `pl.table(...)` supports
`header_style`, `stripe_fill`, `cell_padding`, `col_widths`, `caption`, and
`footer_rows`, or compose custom spanned tables with `pl.thead`/`pl.tbody`/
`pl.tfoot`/`pl.tr`/`pl.th`/`pl.td`.

## Theme presets & starter components

Choose from built-in themes (`pl.Theme.corporate()`, `pl.Theme.dark()`,
`pl.Theme.minimal()`, `pl.Theme.editorial()`, each accepting keyword overrides)
and pure-Python recipes in `presentlib.components` that automatically inherit
the active theme's CSS custom properties:

- `pl.components.section_divider(title, eyebrow=..., subtitle=...)`
- `pl.components.kpi_card(label, value, delta=...)` and `pl.components.kpi_strip(...)`
- `pl.components.callout(title, body, tone="info"|"success"|"warning"|"danger")`
- `pl.components.comparison(left_title, left_items, right_title, right_items)`
- `pl.components.code_with_notes(code, notes, lang="python", title=...)`

See the four-slide [SDK showcase](../../examples/python/showcase.py).

## Native compatibility interface

`presentlib_rs` is the native module underneath `presentlib`. Its deck-file
functions `build_file`, `build_str`, `render_svgs`, and `lint_file` keep their
0.11 arguments and results. 0.12 adds the version 1 request functions
`sdk_info`, `compile_request`, `compile_source`, and `compile_document`, and a
low-level builder with `Presentation`, `Slide`, and `Container`. See the [complete compatibility example](../../examples/sdk/author.py)
and [type stubs](../../crates/presentlib-py/python/presentlib_rs/__init__.pyi).
