# Examples

Run `bash scripts/check-examples.sh` from the repository root to generate the templates and check
all 65 example decks. The script builds 60 of them and checks the [five intentional failures](#guide-examples)
for the expected diagnostics. Keep each deck with its data and assets.

On Windows, start Git Bash with Python 3 on your PATH. Point `PRESENTLIB` at the extracted CLI.
Use an absolute path because the template helpers change directories.

```bash
export PYTHON=python
export PRESENTLIB="/c/path/to/presentlib.exe"
bash scripts/check-examples.sh
```

To keep a deck for review in Git Bash, run `"$PRESENTLIB" build examples/hello.html --strict -o hello.pptx`.
For the animation catalog, the trailer and Escape Velocity, start Slide Show in PowerPoint.
Static exports can show successive captions, countdown numbers and credits at once. Turn on audio
to check narration and sound cues.

## Guide examples

Each chapter of the [user guide](../docs/guide/index.md) explains its examples and quotes their code.

| Chapter | Folder | What the examples show |
|---|---|---|
| 1. Getting started | [`guide/01-getting-started/`](guide/01-getting-started) | presentlib's own release history as stat cards; deck settings, themes and slide sizes, absolute positions, silent mistakes |
| 2. Layout and styling | [`guide/02-layout-and-styling/`](guide/02-layout-and-styling) | A World Bank electricity and internet dashboard: flex, grid areas, wrapping and order, aspect ratio, `@media`, theme tokens, variables, gradients, background images; `editable-paint.html` and `balanced-title-picture-shadow.html` show diagonal gradients, `background-position`, `text-wrap: balance`, `text-indent`, picture clips and `drop-shadow`; `modern-css.html` adds `@import`, cascade layers, `:has()`, container queries, auto-fit grids, logical spacing, counters, `clip-path` and a rotated group |
| 3. Content | [`guide/03-content/`](guide/03-content) | Apollo 11: rich text, semantic HTML and widgets, lists, paragraph controls, code, math, image fit and crop, SVG, icons, shape presets, connector routing, Mermaid, video with WebVTT captions and sound cues |
| 4. Data visualization | [`guide/04-data-visualization/`](guide/04-data-visualization) | Ember electricity, US Census income and Public Health Scotland A&E data: native charts with error bars and log axes, tables, in-cell visuals, ChartEx, SmartArt; `dispatch-review.html` draws a histogram, box-and-whisker plots and a sunburst |
| 5. Data-driven decks | [`guide/05-data-driven-decks/`](guide/05-data-driven-decks) | Internet use by region: CSV and JSON data, validation, loops, conditions, components and slots, locale number formats; `modules/` adds ES modules, object loops, `bind:` props and `p-style-vars` |
| 6. Structure and presentation | [`guide/06-structure-and-presentation/`](guide/06-structure-and-presentation) | Artemis II: sections, headers and footers, hidden slides and `start-slide-number`, notes, links, transitions, sound, animation, `presentlib.motion`, Zoom; `custom-show.html` links to a named custom show and `kiosk-loop.html` sets kiosk mode and looping |
| 7. Templates and reuse | [`guide/07-templates-and-reuse/`](guide/07-templates-and-reuse) | UK Major Projects data on a generated corporate template (`.pptx` and `.potx`): placeholders, layouts, slide reuse, decompile |
| 8. Integration | [`guide/08-integration/`](guide/08-integration) | Ember and IEA data: multi-file decks, extensions, diagram providers, Python, Rust and WebAssembly |
| 9. Quality and pitfalls | [`guide/09-quality-and-pitfalls/`](guide/09-quality-and-pitfalls) | HadCRUT5 temperatures: lint diagnostics, accessibility, timing and wraps, a CI script |
| 10. Cookbook | [`guide/10-cookbook/`](guide/10-cookbook) | Ten complete decks on public data: an annual results review from published filings, a narrated film of space history, a quantum algorithm walkthrough simulated at build time with the circuit component it draws, a research talk on error correction below threshold, an engineering conference talk on this repository, a deck built in English, French and Arabic in CI, a TfL ridership report, a board pack on two brand templates, a kiosk explorer of climate records and a decision brief from this repository's CI history |

Five decks fail lint on purpose and the check expects them to:
- [`diagram-providers/`](diagram-providers) and [`guide/08-integration/providers/`](guide/08-integration/providers) need the Mermaid CLI or draw.io;
- [`conflict-demo.html`](guide/07-templates-and-reuse/conflict-demo.html), [`broken.html`](guide/09-quality-and-pitfalls/broken.html) and [`timing-and-wraps.html`](guide/09-quality-and-pitfalls/timing-and-wraps.html) demonstrate a diagnostic.

## Reference galleries

| Deck | Shows | Documented in |
|---|---|---|
| [`charts_gallery.html`](charts_gallery.html) | All 21 native chart kinds on four slides grouped by job (comparison, change over time, parts and relationships, distributions and hierarchies), one per card, each captioned with its markup. Data from NASA GISS, NOAA, NSIDC, the World Bank, Ember, NISTA, Public Health Scotland, Transport for London and this repository's CI history, read from `guide/` | [HTML reference](../docs/html-reference.md) |
| [`smartart_gallery.html`](smartart_gallery.html) | All 23 SmartArt layouts grouped by family, the three authoring forms on slide 1, and every quick style and colour scheme, each diagram captioned with its markup. Text from NASA, HM Treasury, NISTA, the National Audit Office, a surface-code paper and this repository; NASA photographs | [HTML reference](../docs/html-reference.md) |
| [`data_driven.html`](data_driven.html) | A slide generated from `metrics.csv`: solar generation from Ember's Yearly Electricity Data (CC BY 4.0) | [Template reference](../docs/js-templates.md) |
| [`hello.html`](hello.html) | A theme stylesheet | [CSS reference](../docs/css-reference.md) |
| [`animations/`](animations) | Every animation preset, sounds on animations, a harbour dispatch scene built with `presentlib.motion` | [Animations](../docs/animations.md) |
| [`transitions/`](transitions) | Every transition, a launch sequence and the presentlib trailer | [Transitions](../docs/transitions.md) |
| [`diagram-providers/`](diagram-providers) | Mermaid CLI and draw.io diagrams | [Diagram providers](../docs/diagram-providers.md) |
| [`model3d/`](model3d) | An editable glTF 2.0 cube with a PNG poster, `inspect --native` and `verify --native --fail-on-loss` | [HTML reference](../docs/html-reference.md) |

## SDK examples

These build decks from code instead of HTML, with the same Rust compiler.

| Folder | Shows | Documented in |
|---|---|---|
| [`python/`](python/README.md) | The `presentlib` Python package: a quickstart, a showcase of themes, components, charts and tables, and five report workflows beside a python-pptx baseline | [Python SDK](../docs/sdk/python.md) |
| [`sdk/`](sdk/README.md) | Version 1 SDK requests from Python, Rust, Node.js, TypeScript and the browser worker, with parity and smoke checks | [SDK contract](../docs/sdk/public-contract.md) |

`scripts/check-examples.sh` checks only the HTML decks. Each README says how to run its examples.

## Test fixtures

`hello.html`, `charts_gallery.html`, `smartart_gallery.html`, `data_driven.html` and `guide/08-integration/multifile/`
are also inputs to the parse, decompile and golden snapshot tests in `crates/presentlib-cli/tests/`. Editing one changes
those snapshots: regenerate them with `UPDATE_SNAPSHOTS=1` (and `PRESENTLIB_UPDATE_GOLDEN=1` for the golden manifest) and
review the diff. The older feature decks (`v02_features.html`, `v021_features.html` and `v060_features.html`) are test
fixtures only, in `crates/presentlib-cli/tests/fixtures/features/`; their features are taught in the guide.
