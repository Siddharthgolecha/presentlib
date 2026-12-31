# Authoring from Python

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
    pptx = deck.pptx_bytes()
except CompileError as exc:
    import json
    for item in json.loads(str(exc)):
        print(item["code"], item["message"])
    raise
```

Use a column or grid under a row for responsive layout. Add an image with add_image("logo","images/brand.png") and register virtual data on pptx_bytes(assets={"images/brand.png": data}). An asset dictionary owns bytes, with no inferred base directory. A template and named layout use the same approach. Call add_table with rows or add_chart with kind, categories and numeric series. The [installed .pyi](../../crates/presentlib-py/presentlib_rs.pyi) defines the available options. The builder accepts a version-one slide dictionary for more advanced elements. add returns a nested container handle. IDs stay valid after move_slide.

For SVG and Office bytes from one layout, call compile_request with outputs ["svg","pptx"] and input.document from json.loads(deck.to_json()). The response describes diagnostics, success and either encoded outputs or no artifacts. New direct bytes are Python bytes. Input validation errors can raise ValueError; failed authored exports raise CompileError. The compiled snapshots do not share mutable builder state. The [installed-wheel test](../../examples/sdk/wheel_smoke.py) also exercises old source functions and preserves the existing file on strict failure.

Use a project request to compile a virtual source tree. Keep legacy file compilation and security profiles for authorized local assets. See [migration](migration.md) for both input modes.
