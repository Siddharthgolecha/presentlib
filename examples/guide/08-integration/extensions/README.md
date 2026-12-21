# Electric car sales, 2020 to 2025

The deck reads world and regional electric car sales through `review.metrics`, a Rust data
provider exposed to JavaScript. A second Rust extension, `review.growth`, calculates each year-on-year
change. The custom element `<review-kpi>` turns the world figure into a KPI card made of editable
PowerPoint text and shapes. The same data feeds a native column chart with an embedded workbook.

[Deck source](deck.html) · [Sales data](metrics.json) ·
[Custom Rust host](../../../../crates/presentlib-cli/examples/review_host.rs) ·
[Sources](../SOURCES.md)

![World electric car sales by year, 2020 to 2025, with the 2025 growth KPI](images/slide-1.png)

![2025 sales and growth by market, a two-column note and a 2024 to 2025 sequence](images/slide-2.png)

Build the example from the repository root:

```sh
presentlib build examples/guide/08-integration/extensions/deck.html -o review.pptx
presentlib verify --native --json examples/guide/08-integration/extensions/deck.html
```

The stock CLI registers the three extensions, so the first command needs no custom host. To build
with your own host, see [Extending the compiler from Rust](../../../../docs/guide/08-integration.md#extending-the-compiler-from-rust).

The second slide shows native list numbering and indents, text columns, adjustable shape presets
and an animation sequence. Open the deck in PowerPoint to run the slide show. The images are the
compiler's static PNG preview.
