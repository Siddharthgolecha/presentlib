# Harbor Market quarterly operations review

The deck reads quarterly order data using a Rust provider exposed to JavaScript.
A second Rust extension calculates Q4 growth. A custom element turns that result
into a KPI card made from editable PowerPoint text and shapes. The same data feeds
a native chart with an embedded workbook.

[Deck source](deck.html) · [Order data](metrics.json) ·
[Custom Rust host](../../crates/presentlib-cli/examples/review_host.rs)

![Quarterly orders and Q4 growth](images/slide-1.png)

![Inventory decisions and slide sequence](images/slide-2.png)

Build the example from the repository root:

```sh
presentlib build examples/v070-review/deck.html -o review.pptx
presentlib verify --native --json examples/v070-review/deck.html
```

The second slide shows native list formatting, text columns, adjustable shape
presets, and an animation sequence. Open the deck in PowerPoint to run the slide
show. The images show the compiler's static PNG preview.
