# Authoring from Python

Install the `presentlib-rs` wheel and import `presentlib` for the objects-first
API. `presentlib_rs` still exposes the original builder and compiler functions.

Run the [sales brief quickstart](../../examples/python/quickstart.py) or choose
from the [full Python example list](../../examples/python/README.md).

```python
from presentlib import Presentation, Row, Slide, Text, TextStyle

deck = Presentation("Regional sales", size="16:9", author="Finance")
slide = deck.slides.append(Slide(
    Text("Regional sales", heading=True, style=TextStyle(font_size=32, bold=True)),
    Row(Text("East: $112M"), Text("West: $104M"), gap=16),
    id="summary",
))
slide.notes = "Discuss both regions."
result = deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
with open("regional-sales.pptx", "wb") as output:
    result.save_pptx(output)
```

Pass a path instead of a stream for atomic replacement. Specs are immutable
and reusable; if you intend to add the same spec more than once to a deck,
omit explicit IDs. Collection operations return live handles, not a mutable
view into the input spec. Indices in collections are zero-based; inspection
indices are one-based. Removing a node invalidates its handles and descendants
even if the same explicit ID is used again. `to_json()` saves authored intent,
not virtual assets or a PowerPoint package. Supply assets again to `from_json()`.

For generated reports, use `deck.slides.extend(slide_specs)` (or
`container.children.extend(element_specs)`) to append an iterable atomically.
Rust validates the complete batch once; a rejected batch inserts nothing.

`deck.validate()` checks layout without exporting. Use `deck.save(path)` for
PPTX-only export and `SourceProject` for advanced, static virtual source. The
typed result uses immutable layout objects; the original native result keeps
its inspection dictionary for compatibility. See [data](python-data.md),
[migration](python-migration.md), and [package staging](python-packaging.md).

## Native compatibility interface

The Python entry point is [presentlib_rs](../../crates/presentlib-py) with the existing distribution name presentlib-rs. Its Rust objects work without a browser, CLI binary or PowerPoint. The [build instructions](../../examples/sdk/README.md) produce a local Maturin wheel. The [complete example](../../examples/sdk/author.py) is tested against an installed wheel, including the SVG and PPTX byte APIs.

```python
from presentlib_rs import Presentation, CompileError

deck = Presentation("Regional sales", size="16:9", author="Finance")
slide = deck.add_slide("summary", fade=True)
slide.notes = "Discuss both regions."
slide.add_title("heading", "Regional sales")
row = slide.row("numbers", gap=12)
row.add_text("east", "East: $112M", bold=True)
row.add_text("west", "West: $104M")
try:
    result = deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
    result.save_pptx("regional-sales.pptx")
except CompileError as exc:
    for item in exc.diagnostics:
        print(item.code, item.message)
    raise
```

Use a column or grid under a row for responsive layout. Add an image with add_image("logo","images/brand.png") and register virtual data on pptx_bytes(assets={"images/brand.png": data}). An asset dictionary owns bytes, with no inferred base directory. A template and named layout use the same approach. Call add_table with rows or add_chart with kind, categories and numeric series. The [installed .pyi](../../crates/presentlib-py/python/presentlib_rs/__init__.pyi) defines the available options. The builder accepts a version-one slide dictionary for more advanced elements. add returns a nested container handle. IDs stay valid after move_slide.

`compile()` defaults to PPTX. Unrequested result fields are `None`; `outputs=("lint",)` checks input and layout without producing any deliverable. `result.svgs` is a tuple of per-slide previews; `result.layout` gives a fresh inspection dictionary with one-based slide indices and geometry in points. Mutating the inspection dictionary or the deck cannot change an earlier result. `Presentation.from_json(deck.to_json())` restores an authored document, not an existing PPTX file.

`save_pptx()` accepts a string path, `Path`, or a binary writer such as `BytesIO`. A path is replaced only after all bytes have been written to a temporary file in the same directory. A binary stream gets one `write(bytes)` call, remains open, and may contain partial output if its write fails. Compilation itself never writes files.

`compile_source("deck.html", {"deck.html": html}, outputs=("svg", "lint"))` uses the static, virtual SDK. Pass assets explicitly as bytes with project-relative names; this entry point does not load files, fetch remote resources, or execute scripts. The existing trusted-local source helpers are separate. The old wire endpoint and JSON `CompileError` messages remain available. See [migration](migration.md) for both input modes.
