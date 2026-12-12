# User guide

This guide teaches presentlib through complete, runnable examples. It starts with the mental model and a first deck, and ends with end-to-end scenarios that combine most features. Every example lives in [`examples/guide/`](../../examples/guide) and was run through `presentlib lint --strict` and `presentlib build`.

The reference pages ([HTML](../html-reference.md), [CSS](../css-reference.md), [JS and templates](../js-templates.md), [API](../api-reference.md)) list every element, property and flag. This guide shows how the pieces fit together, which choices to make, and where the sharp edges are.

## How to read this guide

- **New to presentlib:** read chapters 1 to 4 in order, then pick what you need. Each chapter builds on the previous ones.
- **Experienced, looking for a pattern:** jump to the chapter for the feature area. Each chapter ends with an edge-cases section and links to the matching reference page.
- **Generating decks from data or from code:** read chapters 5 and 7, then the cookbook in chapter 9.

## Chapters

| Chapter | What you learn | Examples |
|---|---|---|
| [1. Getting started](01-getting-started.md) | The HTML+CSS to `.pptx` model, the CLI workflow, deck settings, themes and slide sizes | [`01-first-deck.html`](../../examples/guide/01-first-deck.html) |
| [2. Layout and styling](02-layout-and-styling.md) | Flex, grid, stack and absolute layout, theme tokens, variables, gradients | [`02-layout.html`](../../examples/guide/02-layout.html) |
| [3. Text, media and shapes](03-text-media-shapes.md) | Rich text, code, math, images, SVG, icons, shapes, connectors, diagrams, fonts | [`03-content.html`](../../examples/guide/03-content.html) |
| [4. Data visualization](04-data-visualization.md) | Charts, trendlines, tables, SmartArt, and how to choose between them | [`04-charts-tables.html`](../../examples/guide/04-charts-tables.html), [`04-smartart.html`](../../examples/guide/04-smartart.html) |
| [5. Data-driven decks](05-data-driven-decks.md) | CSV and JSON, expressions, loops, conditions, components | [`05-data-driven.html`](../../examples/guide/05-data-driven.html) |
| [6. Structure and polish](06-structure-and-polish.md) | Sections, headers and footers, notes, links, transitions, animations, templates | [`06-polish.html`](../../examples/guide/06-polish.html) |
| [7. Integration](07-integration.md) | Multi-file decks, Python, WebAssembly, `decompile` | [`07-multifile/`](../../examples/guide/07-multifile/deck.html), [`07-python.py`](../../examples/guide/07-python.py) |
| [8. Quality and pitfalls](08-quality-and-pitfalls.md) | Lint, inspect, verify, silent failures, CI | [`08-pitfalls-broken.html`](../../examples/guide/08-pitfalls-broken.html), [`08-pitfalls-fixed.html`](../../examples/guide/08-pitfalls-fixed.html) |
| [9. Cookbook](09-cookbook.md) | Complete pitch and quarterly-report decks | [`09-cookbook/`](../../examples/guide/09-cookbook) |

## Running the examples

Build the CLI once, then run any example from the repository root:

```bash
cargo build --release -p presentlib-cli
presentlib dev examples/guide/01-first-deck.html                 # live preview
presentlib lint examples/guide/01-first-deck.html --strict       # layout check
presentlib build examples/guide/01-first-deck.html -o out.pptx   # compile
```

Examples that read data or images use paths relative to the deck file, so run them in place and do not copy a single file out of its folder.

The only example that is meant to fail is [`08-pitfalls-broken.html`](../../examples/guide/08-pitfalls-broken.html). Chapter 8 explains why.

```{toctree}
:hidden:

01-getting-started
02-layout-and-styling
03-text-media-shapes
04-data-visualization
05-data-driven-decks
06-structure-and-polish
07-integration
08-quality-and-pitfalls
09-cookbook
```
