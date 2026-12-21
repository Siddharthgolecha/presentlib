# User guide

Build editable PowerPoint decks from HTML and CSS. This guide starts with a
two-slide deck and works up to data-driven reports, corporate templates, and
application integrations. Each chapter explains what an example does and why it
matters, shows the key code inline, and links to the complete runnable source.

If you are new to presentlib, read chapters 1 to 4 in order. For a recurring
report, read chapters 5, 7 and 9, then follow a recipe in chapter 10. If you
already know the basics, use chapter 9 to diagnose problems and chapter 8 to
choose an interface (CLI, Python, Rust or WebAssembly).

## Chapters

| Chapter | What you learn | Examples |
|---|---|---|
| [1. Getting started](01-getting-started.md) | The HTML+CSS to `.pptx` model, the CLI workflow, deck settings, themes and slide sizes | [`01-getting-started/`](../../examples/guide/01-getting-started) |
| [2. Layout and styling](02-layout-and-styling.md) | Flex, grid, stack and absolute layout, units, theme tokens, variables, gradients | [`02-layout-and-styling/`](../../examples/guide/02-layout-and-styling) |
| [3. Content](03-content.md) | Text, code, math, images, SVG, icons, shapes, connectors, diagrams, audio and video, fonts | [`03-content/`](../../examples/guide/03-content) |
| [4. Data visualization](04-data-visualization.md) | Charts, tables, in-cell visuals, SmartArt, ChartEx, choosing a form | [`04-data-visualization/`](../../examples/guide/04-data-visualization) |
| [5. Data-driven decks](05-data-driven-decks.md) | CSV and JSON, expressions, loops, conditions, components | [`05-data-driven-decks/`](../../examples/guide/05-data-driven-decks) |
| [6. Structure and presentation behavior](06-structure-and-presentation.md) | Sections, headers and footers, notes, links, transitions, CSS animations, timed advance, sound, turning a deck into a video, motion storytelling patterns, and Zoom | [`06-structure-and-presentation/`](../../examples/guide/06-structure-and-presentation), [Motion examples](06-structure-and-presentation.md#motion-storytelling-patterns) |
| [7. Templates and reuse](07-templates-and-reuse.md) | Corporate templates, placeholders, layouts, slide reuse, decompile | [`07-templates-and-reuse/`](../../examples/guide/07-templates-and-reuse) |
| [8. Integration](08-integration.md) | Multi-file decks, Python, Rust, WebAssembly, diagram providers | [`08-integration/`](../../examples/guide/08-integration) |
| [9. Quality, accessibility and pitfalls](09-quality-and-pitfalls.md) | Lint, previews, accessibility, verify, silent failures, CI | [`09-quality-and-pitfalls/`](../../examples/guide/09-quality-and-pitfalls) |
| [10. Cookbook](10-cookbook.md) | Ten complete decks that combine the earlier chapters: an annual results review, a self-running film, a quantum algorithm walkthrough simulated as the deck builds, a research talk on quantum error correction below threshold, an engineering conference talk, a deck built in three languages in CI, a transit ridership report from open data, a board pack on two brand templates, a kiosk explorer of climate records and a decision brief | [`10-cookbook/`](../../examples/guide/10-cookbook) |

## Running the examples

From the repository root, build the CLI and add it to your shell's search path.
Use a current Rust toolchain with Cargo.

```bash
cargo build --locked -p presentlib-cli
export PATH="$PWD/target/debug:$PATH"
presentlib lint examples/guide/01-getting-started/deck.html --strict
presentlib build examples/guide/01-getting-started/deck.html --strict -o releases.pptx
```

Every example lives in a folder named after its chapter. The main file is
`deck.html` unless the chapter says otherwise. Keep an example's data and
assets in their original locations, because paths are relative. The two decks
that use a corporate template (chapters 7 and 10) need the template `.pptx`
generated first, because `.pptx` files are build output. Each chapter gives the
script to run. Chapters that
need extra tools (LibreOffice, draw.io, Mermaid CLI, Node.js, the Python
module) say so and give separate setup commands. The chapter 9 broken deck is
designed to fail strict lint so you can compare its diagnostics with the
corrected deck.

For individual element options, see the [HTML reference](../html-reference.md),
[CSS reference](../css-reference.md), [template reference](../js-templates.md),
[diagram provider reference](../diagram-providers.md), or
[API reference](../api-reference.md).

```{toctree}
:hidden:

01-getting-started
02-layout-and-styling
03-content
04-data-visualization
05-data-driven-decks
06-structure-and-presentation
07-templates-and-reuse
08-integration
09-quality-and-pitfalls
10-cookbook
```
