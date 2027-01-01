# 8. Integration

Split a deck across files, author decks in Python, build deck files from Python, Rust or WebAssembly, compile SDK requests from Node.js, run diagram providers, and pick the interface that fits your workflow.

- [Splitting a deck across files](#splitting-a-deck-across-files)
- [Author decks in Python](#author-decks-in-python)
- [Python](#python)
- [Rust](#rust)
- [WebAssembly](#webassembly)
- [Node.js and TypeScript](#nodejs-and-typescript)
- [Diagram providers](#diagram-providers)
- [Security profiles](#security-profiles)
- [Choosing an interface](#choosing-an-interface)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The diagram compares the interfaces by how a deck gets in and what comes out. Details are in [Choosing an interface](#choosing-an-interface).

```mermaid
flowchart LR
  Deck[deck.html and files] --> CLI[CLI: build, lint, dev, verify]
  Deck --> Py[Python: presentlib_rs]
  Deck --> Rs[Rust crates]
  Code[Python code] --> Sdk[Python SDK: presentlib.Deck]
  Req[Version 1 SDK request] --> Node[Node.js addon and browser worker]
  Html[HTML string and optional asset map] --> Wasm[WebAssembly: lint_html, compile_to_svgs, compile_to_pptx]
  CLI --> Files[PPTX, SVG, PNG, PDF files]
  Py --> Bytes[PPTX bytes and SVG strings]
  Rs --> Model[PPTX bytes, SVG strings and the layout model]
  Wasm --> Bytes2[PPTX bytes and SVG strings]
  Sdk --> Bytes3[PPTX bytes, SVG strings and layout boxes]
  Node --> Report[PPTX, SVG and layout in one report]
  CLI --> Studio[Studio live preview]
  CLI -.-> Prov[External diagram providers]
```

The runnable examples are in [`examples/guide/08-integration/`](../../examples/guide/08-integration/):

| Path | Used in |
|---|---|
| [`multifile/deck.html`](../../examples/guide/08-integration/multifile/deck.html) | Multi-file deck on solar and wind electricity, used from the CLI, Python and Rust |
| [`python-api.py`](../../examples/guide/08-integration/python-api.py), [`solar-leaders.csv`](../../examples/guide/08-integration/solar-leaders.csv) | Python |
| [`extensions/deck.html`](../../examples/guide/08-integration/extensions/deck.html), [`extensions/metrics.json`](../../examples/guide/08-integration/extensions/metrics.json) | Rust extensions: electric car sales |
| [`wasm-build.cjs`](../../examples/guide/08-integration/wasm-build.cjs), [`wasm-status.html`](../../examples/guide/08-integration/wasm-status.html), [`wasm-status.css`](../../examples/guide/08-integration/wasm-status.css) | WebAssembly |
| [`providers/deck.html`](../../examples/guide/08-integration/providers/deck.html), [`providers/providers.json`](../../examples/guide/08-integration/providers/providers.json), [`providers/steps.mjs`](../../examples/guide/08-integration/providers/steps.mjs) | Diagram providers: Artemis II |
| [`make-data.py`](../../examples/guide/08-integration/make-data.py), [`SOURCES.md`](../../examples/guide/08-integration/SOURCES.md) | Regenerates the data files from the published datasets, and lists each source and licence |

The figures are real: Ember electricity data through Our World in Data, IEA electric car sales, and NASA mission facts. `make-data.py` downloads the source files, writes the small CSV and JSON files the decks read, and checks the numbers quoted in the deck text. The builds themselves read only local files.

## Splitting a deck across files

A deck with more than a handful of slides is hard to review as one file. Several people editing one `deck.html` collide, shared fragments such as a footer get copied between slides, and the deck file stops being a table of contents. Splitting by purpose fixes this: one file per slide, shared partials, one stylesheet, one data script.

### Minimal example

A deck that is only a list of slide files (simplified from the full example below):

```html
<deck title="Solar and wind electricity, 2015 to 2025">
  <slide src="slides/02-metrics.html" name="Metrics" />
  <slide src="slides/03-trend.html" name="Trend" />
</deck>
```

`slides/02-metrics.html` holds only the slide body, with no `<slide>` wrapper. The referencing tag supplies `name`, `transition` and the other slide attributes.

### Full example

The [multi-file deck](../../examples/guide/08-integration/multifile/) tells one story in four slides: solar electricity grew almost elevenfold from 2015 to 2025 and passed wind in 2025. Every number on the slides comes from one CSV file.

```text
multifile/
  deck.html               settings, includes, the slide list
  components.html         <component> definitions
  styles/brand.css        external stylesheet
  scripts/data.js         reads the CSV, checks it, and computes every figure
  data/electricity.csv    world solar and wind generation, 2015 to 2025
  partials/header.html, footer.html, source-note.html
  slides/01-cover.html, 02-metrics.html, 03-trend.html, 04-milestones.html
```

```html
<!doctype html>
<deck title="Solar and wind electricity, 2015 to 2025" author="presentlib guide" size="16:9" transition="fade">
  <!-- <link href> resolves from this file. -->
  <link rel="stylesheet" href="styles/brand.css" />
  <link rel="component" href="components.html" />

  <!-- <script src> resolves from the main deck directory. -->
  <script src="scripts/data.js"></script>

  <header>
    <include src="partials/header.html" />
  </header>
  <footer>
    <include src="partials/footer.html" />
  </footer>

  <!-- The file holds a whole <slide>. -->
  <include src="slides/01-cover.html" />

  <!-- The file holds only the slide body. The tag supplies the attributes. -->
  <slide src="slides/02-metrics.html" name="Metrics" />
  <slide src="slides/03-trend.html" name="Trend" transition="push" />
  <slide src="slides/04-milestones.html" name="Milestones" />
</deck>
```

Validate and build it like any other deck:

```bash
presentlib lint examples/guide/08-integration/multifile/deck.html --strict
presentlib build examples/guide/08-integration/multifile/deck.html --strict -o review.pptx --svg review-preview
```

What each part does:

- **`<include>` and `<slide src>`.** `<include>` replaces itself with the parsed file, so the file carries its own `<slide>`. `<slide src>` loads the file as the slide body, and if the file contains its own `<slide>`, the referencing tag's attributes are merged in without overriding. Use `<slide src>` when the deck file should read as a table of contents.
- **Shared data.** [`scripts/data.js`](../../examples/guide/08-integration/multifile/scripts/data.js) reads `data/electricity.csv` once and exports `deckMeta`, `metrics`, `trend` and `milestones`, among others. Every included file, including the header and footer partials, can use them in `{{ }}` and `p-for`. Includes are resolved first, then scripts and templates run.
- **Checks in the data script.** The script throws when the CSV does not cover the expected years, or when the two shares imply different total generation. A thrown error stops `lint` and `build`, so a bad data file never becomes a deck:

  ```js
  const rows = loadCSV("data/electricity.csv");
  const first = rows[0];
  const prev = rows[rows.length - 2];
  const last = rows[rows.length - 1];
  if (rows.length !== 11 || first.year !== 2015 || last.year !== 2025) {
    throw new Error("electricity.csv should hold the years 2015 to 2025");
  }
  ```

- **One component, many cards.** [`components.html`](../../examples/guide/08-integration/multifile/components.html) defines `metric-card`. The metrics slide repeats it with `p-for`, so a change to the card appears in every card. See [chapter 5](05-data-driven-decks.md) for component rules.
- **Charts from the same data.** `slides/03-trend.html` fills a native line chart from `trend`, which `data.js` builds from the same rows:

  ```html
  <chart kind="line" flex="3" categories="{{ trend.years }}" show-legend="false"
         alt="World electricity generation from 2015 to 2025. Solar rose from {{ trend.solarFirst }} to {{ trend.solarLast }} TWh and wind from {{ trend.windFirst }} to {{ trend.windLast }} TWh; solar passed wind in 2025.">
    <series name="Solar" values="{{ trend.solar }}" color="primary" marker="circle" />
    <series name="Wind" values="{{ trend.wind }}" color="teal" marker="circle" />
    <axis pos="left" title="TWh" min="0" max="3000" major-interval="500" />
    <callout series="1" point="4" dx="-6pt" dy="-26pt">Wind</callout>
    <callout series="0" point="6" dx="14pt" dy="22pt">Solar</callout>
  </chart>
  ```

- **Partials inside slide files.** Slides 1 to 4 each include `../partials/source-note.html`, which prints the source and retrieval date from `deckMeta`. Nested includes are allowed up to 16 levels.
- **Layout cost.** A header or footer partial is ordinary content in each slide's column, so it takes height from every slide it appears on.

```mermaid
flowchart TD
  Deck[multifile/deck.html] --> Inc[include: slides/01-cover.html]
  Deck --> Src1[slide src: slides/02-metrics.html]
  Deck --> Src2[slide src: slides/03-trend.html]
  Deck --> Src3[slide src: slides/04-milestones.html]
  Deck --> Css[styles/brand.css]
  Deck --> Cmp[components.html]
  Deck --> Js[scripts/data.js]
  Deck --> Hdr[partials/header.html]
  Deck --> Ftr[partials/footer.html]
  Js --> Csv[data/electricity.csv]
  Inc --> Note[partials/source-note.html]
  Src1 --> Note
  Src2 --> Note
  Src3 --> Note
  Js -.-> Src1
  Js -.-> Src2
  Cmp -.-> Src1
```

Solid arrows are references in the markup and the data script. Dotted arrows show shared data and the component being used inside a slide.

![Preview of the metrics slide of the multi-file deck: three cards from one component give 2025 solar generation of 2,779 TWh, wind of 2,713 TWh, and their 17.3% share of world electricity](../images/guide/08-integration/multifile-metrics.png)

*The `02-metrics.html` slide: three cards from one `metric-card` component, the header and footer partials, and the source note partial. The title's growth rates and every card value are computed in `data.js`. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

![Preview of the trend slide: a line chart of world solar and wind generation from 2015 to 2025, with solar rising from 256 to 2,779 TWh and passing wind in 2025](../images/guide/08-integration/multifile-trend.png)

*The `03-trend.html` slide: a native line chart with an embedded workbook, labelled directly with two callouts, and the growth multiples beside it. The title's "10.9 times" is `{{ trend.solarTimes }}`.*

### Which path resolves from where

| Reference | Resolved relative to |
|---|---|
| `<include src>`, `<slide src>`, `<link href>` (stylesheet or component) | The file that contains the reference |
| `<script src>`, `loadJSON`, `loadCSV` | The main deck file's directory, even when called from an included file |
| `<img src>` inside an included or `src` slide file | The main deck file's directory |

`loadJSON` and `loadCSV` reject absolute paths and any path containing `..`.

Image paths follow the main deck, not the included file. With a slide file at `slides/a.html` and an image at `assets/sample.png`, next to the main deck:

| `<img src>` in `slides/a.html` | Result |
|---|---|
| `assets/sample.png` | One image in `ppt/media`. |
| `../assets/sample.png` | No image embedded, and the warning `missing-asset: image '../assets/sample.png' could not be read: ../assets/sample.png: a path led outside of the filesystem`. |

A path that does not exist warns `missing-asset: image 'missing.png' could not be read: missing.png: No such file or directory (os error 2)`. Both are warnings: `build` still writes the `.pptx` without the picture, and `lint --strict` and `build --strict` fail. When an included slide shows no picture, check the `src` path against the main deck's directory first.

### Alternative: one big file

| Single `deck.html` | Split deck |
|---|---|
| Footer markup repeated in every slide | One `partials/footer.html`, included once in `<footer>` |
| Data hard-coded in each card | One `data.js`, cards generated with `p-for` |
| Review diffs mix every slide | One file per slide |
| Works with every interface | Needs a file system, or every file passed to WebAssembly as an asset |

The last row is the main trade-off. A split deck that uses scripts, such as this one, needs the CLI, the Python deck-file functions, Rust or the Playground SDK's script worker. For the direct WebAssembly exports, expand the scripts first and pass the remaining files as assets (see [WebAssembly](#webassembly)).

## Author decks in Python

New in 0.12, the `presentlib` package builds a deck in Python code instead of HTML. Slides, rows, cards, text, charts and tables are Python objects nested with `with` blocks, and `Deck.compile` lays them out in one Rust call. The same `presentlib-rs` wheel installs it. See [Authoring from Python](../sdk/python.md) for the API, and [Data-driven Python reports](../sdk/python-data.md) for charts and tables from records and DataFrames.

This script reads the same [`solar-leaders.csv`](../../examples/guide/08-integration/solar-leaders.csv) as the full Python example below and builds an editable bar chart. Run it from the repository root:

```python
import csv
import presentlib as pl

path = "examples/guide/08-integration/solar-leaders.csv"
with open(path, newline="", encoding="utf-8") as handle:
    rows = [
        {"country": row["country"], "share": float(row["solar_share_pct"])}
        for row in csv.DictReader(handle)
    ]
rows.sort(key=lambda row: row["share"])  # a bar chart draws its first category at the bottom

deck = pl.Deck("Solar leaders, 2025", stylesheet="slide { padding: 40pt; gap: 16pt; }")
with deck.slide(id="solar"):
    title = pl.h1(f"{rows[-1]['country']} had the highest solar share in 2025")
    pl.chart(rows, x="country", y="share", kind="bar", height=320)

result = deck.compile(outputs=("pptx", "svg", "layout"), strict=True)
box = result.box_of(title)
print(f"title at ({box.x}, {box.y}) pt, {len(result.svgs)} slide")
result.save_pptx("solar-leaders.pptx")
```

It prints `title at (40.0, 40.0) pt, 1 slide` and writes `solar-leaders.pptx`, whose title reads "Spain had the highest solar share in 2025". The chart is native and editable, and the category labels need no escaping because the SDK passes data to the compiler as structured values, not comma-joined strings. `strict=True` raises `presentlib.CompileError` on any layout warning, and `box_of` returns the computed position of an element.

The SDK builds static decks. Loops, conditions and reusable pieces are ordinary Python, and `presentlib.components` has ready-made cards, callouts and dividers. It runs no `<script>`, reads only the image and template files you pass as `Path` objects, and has no diagram providers. To compile an existing `deck.html`, use the deck-file functions in the next section.

## Python

Use `presentlib_rs` to compile existing deck files from Python, for applications that produce reports from HTML templates and want PPTX bytes in memory without calling a subprocess.

### Minimal example

```python
import presentlib_rs

html = '<deck><slide><h1>Hello</h1></slide></deck>'
data = presentlib_rs.build_str(html, strict=True)   # bytes of the .pptx
```

### Full example

[`python-api.py`](../../examples/guide/08-integration/python-api.py) reads [`solar-leaders.csv`](../../examples/guide/08-integration/solar-leaders.csv), the ten largest solar producers of 2025, and generates a one-slide bar chart deck whose title names the country with the highest solar share. It then renders the SVG previews, builds and lints the multi-file deck, loads files from a string through `base_dir`, and triggers the refusals and errors described below. The calls, copied from the script:

```python
data = presentlib_rs.build_str(html, strict=True, security="untrusted")  # bytes of the .pptx
svgs = presentlib_rs.render_svgs(html, security="untrusted")
warnings = presentlib_rs.build_file(
    str(deck), str(OUT / "multifile.pptx"), strict=True, security="restricted"
)
print(f"lint_file problems: {presentlib_rs.lint_file(str(deck), security='restricted')}")
with_base = presentlib_rs.build_str(fragment, base_dir=str(HERE / "multifile"))
```

The generated string reads no files and runs no scripts, so it builds under the strictest profile, `untrusted`. The multi-file deck needs its scripts and its own directory, which `restricted` allows.

To install the module from source, build a wheel with `uvx maturin build --release` in `crates/presentlib-py` and install it with `pip`. Then run the example from the repository root:

```bash
python examples/guide/08-integration/python-api.py
```

The script writes its files to a new temporary directory and prints its path (`writing to ...`), then:

```text
build_str: 9978 bytes
render_svgs: 1 slide(s)
build_file warnings: []
lint_file problems: []
build_str with base_dir: 7058 bytes
untrusted build refused: I/O error reading 'slides/01-cover.html': asset is unavailable under the compiler security policy
strict build refused: strict layout check failed:
build error: Script error: JavaScript error: element at <deck>:1:14: missing is not defined
```

What the example does and why it matters:

1. **Generate markup from data.** The script sorts the countries, joins them and their shares into `categories` and `values` strings, and escapes the text. It refuses a country name that contains a comma, because those strings are comma-delimited. A chart built this way can come straight from a query or notebook.
2. **Build in memory.** `build_str` returns the whole `.pptx` as bytes. Write them to disk, return them from a web handler, or attach them to a message.
3. **Build from a file.** `build_file` resolves relative paths from the deck file, so the multi-file deck works unchanged and returns its warnings.
4. **Choose a security profile per call.** The same `fragment` that builds with `base_dir` is refused under `security="untrusted"`, because that profile reads no files at all.
5. **Fail loudly in automation.** With `strict=True`, any warning raises `ValueError` and writes nothing. CSS advisories do not count, as with the CLI's `--strict`. A parse, script or build error raises `ValueError` too.

```mermaid
sequenceDiagram
  participant App as Python application
  participant Mod as presentlib_rs
  App->>Mod: build_str(html, strict=True)
  alt clean deck
    Mod-->>App: PPTX bytes
  else warning, parse error or script error
    Mod-->>App: ValueError, nothing written
  end
```

### Before and after: shelling out

```python
# Before: write a temp file, run the CLI, read the result back.
import subprocess, pathlib
pathlib.Path("tmp.html").write_text(html)
subprocess.run(["presentlib", "build", "tmp.html", "--strict", "-o", "tmp.pptx"], check=True)
data = pathlib.Path("tmp.pptx").read_bytes()

# After: one call, no temp files, the error arrives as an exception.
data = presentlib_rs.build_str(html, strict=True)
```

Shelling out is still the right choice when you need CLI-only features such as `--css`, `--template`, `--diagram-config`, `--png`, `--pdf` or `verify`.

### Python edge cases

- **Relative paths.** Pass `base_dir` to `build_str` and `render_svgs` when the string refers to files. Without it, the string cannot read files, not even from the current working directory: a string with `<include src="slides/01-cover.html" />` and no `base_dir` raises `I/O error reading 'slides/01-cover.html': asset is unavailable under the compiler security policy`.
- **`--css` has no Python equivalent.** Put CSS in the deck with `<style>` or `<link>`.
- **One exception type.** Parse, script and build failures all raise `ValueError`. Read the message to tell them apart. The strict message starts with `strict layout check failed:`.
- **No diagram configuration.** The Python functions take no diagram config. A deck with `<diagram engine="steps">` raises `ValueError: <diagram engine="steps">: external diagram providers require a configured CLI or Studio host`, with or without `strict`. Use the CLI for external providers.
- **Scripts and templates work.** `<script>`, `<component>`, `p-for` and `<include>` all work in the `presentlib_rs` deck-file functions.
- **Security profile.** Every function takes a keyword-only `security` argument: `"trusted-local"` (the default), `"restricted"` or `"untrusted"`, as described in [Security profiles](#security-profiles). Any other value raises `ValueError: security must be trusted-local, restricted, or untrusted`.

## Rust

Use the Rust crates when an application needs the laid-out model, for example to inspect computed positions or to produce several outputs from one layout pass.

The pipeline is parse, style, layout, then one or more renderers. [`render_report.rs`](../../crates/presentlib-cli/examples/render_report.rs) renders the multi-file deck. Simplified, with the error handling shortened to a comment:

```rust
let deck = parse_deck_file(&source)?;
let styled = style_deck(&deck);
let base_dir = source.parent();
let layout = layout_deck_with(&styled, LayoutOptions { base_dir, ..Default::default() });

if !layout.diagnostics.is_empty() {
    // report each diagnostic.message, then fail
}

let pptx = render_pptx_bytes(&layout, base_dir)?;
let previews = render_deck_svgs(&layout, SvgOptions { base_dir: base_dir.map(PathBuf::from), ..Default::default() });
```

Run it from the repository root:

```bash
cargo run --locked -p presentlib-cli --example render_report -- rust-report
```

The example reads `examples/guide/08-integration/multifile/deck.html` and writes `report.pptx` and `slide-1.svg` to `slide-4.svg` into the directory given as its argument, here `rust-report/`. It prints nothing when the deck is clean.

```mermaid
flowchart LR
  A[parse_deck_file] --> B[style_deck]
  B --> C[layout_deck_with]
  C --> D{layout.diagnostics empty?}
  D -->|No| E[Report and stop]
  D -->|Yes| F[render_pptx_bytes]
  D -->|Yes| G[render_deck_svgs]
```

What it does and why it matters:

- **One layout, many outputs.** The PPTX bytes and the SVG previews come from the same `layout`, so they cannot drift apart.
- **A gate before rendering.** Any layout diagnostic stops the report. This is stricter than the CLI's `--strict`, which ignores CSS advisories: `layout.diagnostics` holds advisories too. To match `--strict`, stop only on diagnostics whose `level` is not `DiagnosticLevel::Advisory`.
- **Consistent assets.** Pass the deck's directory as `base_dir` to the layout, PPTX and SVG stages so relative images and fonts resolve the same way in each.

The example lives in the CLI crate so Cargo reuses its dependencies. In your own binary, depend on `presentlib-parse`, `presentlib-style`, `presentlib-layout`, `presentlib-pptx` and `presentlib-svg`. Script expansion (`presentlib-script`) is part of parsing. See the [Rust API](../rust-api.md) for the crate list and entry points.

### Extending the compiler from Rust

A Rust host can add JavaScript functions, data providers, custom elements and transforms with `presentlib_parse::ExtensionRegistry`, and pass the registry in `CompilerOptions` to `parse_deck_file_with_options` or `parse_deck_str_with_options`. Deck scripts call the functions with `presentlib.call(name, args)` and `presentlib.data(name, args)`. [`review_host.rs`](../../crates/presentlib-cli/examples/review_host.rs) registers the review extensions and one transform that sets the deck's author, then builds the [electric car sales deck](../../examples/guide/08-integration/extensions/README.md):

```bash
cargo run --locked -p presentlib-cli --example review_host -- examples/guide/08-integration/extensions/deck.html review-host.pptx
```

The deck reads world and regional sales from [`metrics.json`](../../examples/guide/08-integration/extensions/metrics.json) with the `review.metrics` data provider and computes the 2025 growth with `review.growth`:

```js
const growth = presentlib.call("review.growth", world.slice(-2));
```

`<review-kpi>` is a custom element that the extension expands into an editable card. The stock CLI registers the same three extensions, so `presentlib build examples/guide/08-integration/extensions/deck.html` also works without a custom host.

Registered callbacks run in the compiler process with the host's authority. WebAssembly uses the static authoring pipeline and runs no extensions. See [Native compiler extensions](../js-templates.md#native-compiler-extensions) for naming rules and errors.

## WebAssembly

Use the direct WebAssembly exports when a browser or Node process owns the input and the output and the deck needs no scripts. The direct exports expand `<component>` and `<template>` definitions whose props and slots are static; dynamic props and `{{ }}` interpolation are reported as `unsupported-script`. For scripted decks in a browser, use the Playground SDK's `PresentlibClient`, which expands scripts in an isolated QuickJS worker (`scriptMode: "isolated"`, the default) before it compiles.

### Minimal example

```js
const { lint_html, compile_to_svgs, compile_to_pptx } = require("./pkg/presentlib_wasm.js");

const html = "<deck>...</deck>";
const diagnostics = JSON.parse(lint_html(html));   // array of diagnostics
const svgs = JSON.parse(compile_to_svgs(html, false)); // array of SVG strings
const pptx = compile_to_pptx(html);                    // Uint8Array
```

### Full example

[`wasm-build.cjs`](../../examples/guide/08-integration/wasm-build.cjs) reads [`wasm-status.html`](../../examples/guide/08-integration/wasm-status.html), a one-slide deck on 2025 electric car sales by market, passes its stylesheet [`wasm-status.css`](../../examples/guide/08-integration/wasm-status.css) as an asset, lints it, and writes `slide-1.svg` and `ev-sales.pptx`. The deck has no scripts, so its figures are typed in, and `make-data.py` checks them against the IEA data. Build the Node bindings first. The `wasm-bindgen` command-line tool must be exactly the version pinned in `Cargo.lock`, which [`scripts/wasm-bindgen-version.py`](../../scripts/wasm-bindgen-version.py) prints:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked --version "$(python3 scripts/wasm-bindgen-version.py)"
cargo build --locked --target wasm32-unknown-unknown -p presentlib-wasm
work=$(mktemp -d)
wasm-bindgen --target nodejs --out-dir "$work/pkg" \
  target/wasm32-unknown-unknown/debug/presentlib_wasm.wasm
node examples/guide/08-integration/wasm-build.cjs "$work/pkg/presentlib_wasm.js" "$work/out"
```

The script prints nothing when the deck is clean. It writes `ev-sales.pptx` and `slide-1.svg` to `$work/out`. If the lint returns a diagnostic that should stop the build, it prints the messages and exits with `1`.

For a browser package, run [`scripts/build-wasm.sh`](../../scripts/build-wasm.sh). It builds the static compiler for `wasm32-unknown-unknown` and the separate QuickJS script worker for `wasm32-wasip1`, then writes both to `playground/src/wasm/pkg/`. Install both Rust targets and WASI SDK 24 (set `WASI_SDK` to use an existing installation; otherwise the QuickJS dependency downloads it), and use the `wasm-bindgen-cli` version pinned in `Cargo.lock`. If `wasm-opt` is installed, the script optimises the compiler module. Serve the package over HTTP, import the compiler module and call its default `init()` before the other exports. To download the PPTX, wrap the bytes in a `Blob` with the type `application/vnd.openxmlformats-officedocument.presentationml.presentation`. The [Playground](../playground.md) uses the compiler and script worker; direct WebAssembly exports use the static compiler.

### Project files as assets

The three functions above see only the HTML string. `lint_html_with_assets(html, assets)`, `compile_to_svgs_with_assets(html, show_boxes, assets)` and `compile_to_pptx_with_assets(html, assets)` also take a JSON string: an object that maps project-relative paths to arrays of byte values. References in the deck resolve against it. From `wasm-build.cjs`:

```js
const assets = JSON.stringify({
  "wasm-status.css": [...readFileSync(join(__dirname, "wasm-status.css"))],
});

// Advisories report skipped input. missing-font reports that a bundled font measures the text in
// place of the theme font, which the .pptx still names. Stop on anything else.
const problems = JSON.parse(lint_html_with_assets(html, assets)).filter(
  (diagnostic) => diagnostic.level === "warning" || diagnostic.level === "error",
);
```

```js
const slides = JSON.parse(compile_to_svgs_with_assets(html, false, assets));
const pptx = compile_to_pptx_with_assets(html, assets);
```

`<img src>`, `<include src>`, `<slide src>` and `<link rel="stylesheet" href>` and `<deck template>` all resolve from the map. A stylesheet or include missing from it is an error, thrown as `'wasm-status.css' is not in the project (add the file, or check the path)`. A missing image is a warning, `missing-asset: image 'a.png' could not be read: 'a.png' is not in the project assets`, and the slide is built without it. The WebAssembly build applies the `untrusted` [security profile](#security-profiles), so the map's size limits are lower than on the command line.

The WebAssembly build measures default-theme text with a bundled substitute. The one-shot lint reports `missing-font:` at level `advisory`, and the Session API reports it as information. The `.pptx` keeps the authored font name.

### WebAssembly limits

| Limit | Consequence |
|---|---|
| Bundled fonts only | There is no operating-system font database. Layout and SVG use the bundled Liberation, Carlito and Caladea families, and other family names fall back to one of them. See [Playground fonts](../playground-fonts.md). |
| Standalone WebAssembly compiles static markup | The Playground SDK runs template expansion in a separate QuickJS worker. The direct WebAssembly exports expand components with static props and slots, and report scripts, loops and `{{ }}` interpolation as `unsupported-script`. Pass static or pre-expanded markup. |
| No file system and no base directory | Files come only from memory: the asset map of the `*_with_assets` functions, or the stateful `Compiler` session, which also accepts fonts and multiple source files (see [Playground architecture](../playground-architecture.md)). The three plain functions see no files at all. `<icon>`, inline `<svg>` and `<diagram>` need no files and work everywhere. |
| Verbatim slide reuse requires the native CLI | A `.pptx` or `.potx` supplied as an asset can be used with `<deck template>`. The browser does not support importing an entire slide with `<slide pptx>`. |
| External diagram engines | Not available. The default diagram provider is used and selecting another engine reports an error. |

Compilation errors are thrown as strings. Run `lint_html` before compiling and stop on warnings or errors, as the example does. The [browser playground](../playground.md) shows the same compiler with structured diagnostics.

### Alternative: expand with the CLI, compile in the browser

If you need scripts in a browser without the Playground SDK, expand the deck on a server first and send only the expanded result, with its files as assets. The alternative is to build the whole deck on the server with the CLI or Python and send the `.pptx` instead. Choose WebAssembly only when sending the deck to a server is not an option.

## Node.js and TypeScript

New in 0.12, the `@presentlib/native` package compiles [version 1 SDK requests](../sdk/public-contract.md) in a Node.js process with a native Rust addon. It takes a typed document or a static virtual source project, and `await compile(request)` returns PPTX, SVG and layout in one report without blocking the event loop. It needs no CLI, browser or WebAssembly. The package is not published yet: build the platform tarball locally as described in the [SDK examples](../../examples/sdk/README.md#native-node).

Requests are static. They carry their files and assets in memory, a script element is rejected, and components expand only with static props and slots. See [TypeScript and the native Node package](../sdk/typescript.md) for the API, and [Browser and WebAssembly](../sdk/browser.md) for the same requests in the Playground worker through `PresentlibClient.compileRequest`. [SDK host support](../sdk/hosts.md) compares the Rust, Python, Node and browser hosts.

## Diagram providers

```mermaid
sequenceDiagram
  participant P as presentlib build
  participant D as Provider, for example steps.mjs
  P->>D: one JSON request on stdin: version, source, width_pt, height_pt, theme, output
  D-->>P: one JSON response on stdout: svg, png or native
  Note over P,D: 30 second timeout and 32 MiB output limit. Logs go to stderr.
  P->>P: embed the picture or create editable shapes
```

The default provider compiles flowcharts and sequence diagrams into editable PowerPoint shapes. Add a provider when you need other diagram types, existing artwork, or a layout library of your own. Provider settings are in [Diagram providers](../diagram-providers.md).

### Minimal example

A diagram that a provider named `steps` draws, its configuration, and the build command (simplified from the full example below):

```html
<diagram engine="steps" output="native" height="80pt" alt="Artemis I, then Artemis II">Artemis I, 2022 → Artemis II, 2026</diagram>
```

```json
{ "providers": { "steps": { "command": "node", "args": ["steps.mjs"] } } }
```

```bash
presentlib build deck.html --diagram-config providers.json -o deck.pptx
```

### Full example

[`providers/deck.html`](../../examples/guide/08-integration/providers/deck.html) covers the Artemis II crewed lunar flyby of April 2026. Slide 1 draws the flight sequence with the built-in flowchart provider, beside a NASA photograph and the mission's distances. Slide 2 places Artemis II among the four Artemis missions with a custom provider. [`providers/steps.mjs`](../../examples/guide/08-integration/providers/steps.mjs) reads one JSON request from stdin, splits the arrow-separated text, and prints one JSON response with native shapes and connectors:

```html
<diagram engine="steps" output="native" height="80pt"
         alt="Artemis I in 2022, then Artemis II in 2026, Artemis III targeted for 2027 and Artemis IV targeted for 2028.">Artemis I, 2022 → Artemis II, 2026 → Artemis III, 2027 → Artemis IV, 2028</diagram>
```

```bash
cd examples/guide/08-integration/providers
presentlib build deck.html --strict --diagram-config providers.json -o providers.pptx --svg preview
```

The build needs Node on `PATH`. It writes two slides and their SVG previews with no warnings. For the four-step source, `steps.mjs` returns a `native` response with four shapes and three connectors, so slide 2 shows four rounded boxes joined by three arrows.

![Preview of the custom provider slide: four Artemis missions as native boxes and arrows drawn by steps.mjs, above a card for each mission and the Artemis II crew](../images/guide/08-integration/custom-provider.png)

*Preview of slide 2. The four boxes and three arrows at the top come from `steps.mjs`; in PowerPoint each is a shape or connector you can select and edit.*

What it does and why it matters:

- **The built-in provider needs no setup.** Slide 1 is a flowchart from launch to splashdown that becomes individual PowerPoint shapes.
- **A custom provider is a small program.** `steps.mjs` can call any local library, run another CLI, or be written in another language. Replace the layout code and keep the protocol.
- **`output="native"` keeps the result editable.** Each box is its own PowerPoint object.

### The request and response protocol

Presentlib writes one JSON request to stdin and closes the stream. The request contains `version: 1`, `source`, `width_pt`, `height_pt`, `theme` and `output`. The provider returns one JSON object on stdout and exits. Write diagnostics to stderr.

| Response `type` | Fields beyond `version: 1` and `type` |
|---|---|
| `svg` | `svg`, the whole static self-contained SVG. Optional `fallback_png` as base64 PNG for automatic mode. |
| `png` | `png`, base64 PNG data. |
| `native` | `width_pt`, `height_pt`, and `elements` in points relative to the provider viewport. |

Native elements are `shape` (`rect`, `label`, optional `fill`, `stroke`, `font_size`, `bold`), `text` (`rect`, `text`) and `connector` (`points`, optional `arrow`, `stroke`, `dashed`, `label`, `label_at`). Colours use `{"r":15,"g":98,"b":254,"a":1.0}`. Keep coordinates inside the declared viewport.

### Output modes

| `output` | Behaviour |
|---|---|
| `auto` (default) | Embed vector output as one picture when both PowerPoint and the SVG preview can show it. Otherwise use a provider-rendered PNG with a warning. Structured output stays editable. |
| `svg` | Require compatible vector output. The picture is selectable as one object. Text inside it can become outlines. |
| `native` | Require structured output. The optional draw.io and Mermaid adapters return images, so `native` suits custom providers. |

### draw.io and Mermaid CLI

```html
<diagram engine="drawio" src="architecture.drawio" height="300pt"></diagram>
<diagram engine="mermaid" output="svg" height="300pt">
  stateDiagram-v2
    [*] --> Draft
    Draft --> Review
</diagram>
```

[`providers/providers-external.json`](../../examples/guide/08-integration/providers/providers-external.json) shows the configuration keys: `drawio`, `mermaid`, `mermaid_puppeteer_config` and `providers`.

Requirements:

- draw.io Desktop 32.8.0, configured with the path to its executable. On macOS this is typically `/Applications/draw.io.app/Contents/MacOS/draw.io`. It reads the first page of a local `.drawio` file.
- Mermaid CLI 12.2.0, installed with `npm install --save-exact @mermaid-js/mermaid-cli@12.2.0`, with the path to `node_modules/.bin/mmdc` configured. It also needs Chromium. To use an installed Chrome, set `mermaid_puppeteer_config` to a Puppeteer JSON file containing its `executablePath`.

When an engine is missing or misconfigured, the build stops with an error:

| Situation | Message |
|---|---|
| `engine="mermaid"` with an empty provider config | `configure mermaid in --diagram-config` |
| `mermaid` set to a program that does not exist | `could not start nonexistent-mmdc: No such file or directory` |
| `engine="steps"` without `--diagram-config` | `unknown diagram provider "steps"; register it in --diagram-config` |

### Configuration, timeouts and limits

- Bare executable names use `PATH`. Relative paths that include a directory resolve from the configuration file, and custom providers run with that directory as their working directory. The example config uses `"args": ["steps.mjs"]` for that reason.
- Provider calls have a 30-second timeout and a 32 MiB output limit.
- Providers run with your user permissions. Use only configurations and providers you trust.
- `src` is relative to the deck directory and supplies the entire source. Mermaid also accepts an inline block.
- Restart Studio after changing the provider configuration. Source edits trigger a rebuild, and a failed rebuild keeps the previous preview visible.

### Provider edge cases

- `lint` has no `--diagram-config` flag. `presentlib lint providers/deck.html` reports `error [slide 2 (47:5)]: <diagram engine="steps">: external diagram providers require a configured CLI or Studio host` and exits with `1`, with or without `--strict`, while `build ... --diagram-config` succeeds. Check provider decks with `build --strict` and the config.
- Keep stdout for the single JSON response. A stray `console.log` breaks the protocol, so send logs to stderr.
- Give each diagram an `alt` text. `lint --accessibility` checks supported visuals for descriptions.

## Security profiles

A security profile bounds what a deck can read and run. The CLI and Python default to `trusted-local`. WebAssembly always uses `untrusted`.

| Profile | Files the deck can read | Scripts and templates | External diagram providers |
|---|---|---|---|
| `trusted-local` | The deck's directory and each `--asset-root` directory | Run, within the time and loop budgets | Run when configured |
| `restricted` | The deck's directory | Run | Disabled |
| `untrusted` | Only assets the host supplies in memory | Not run. `{{ }}` stays as literal text. | Disabled |

Select a profile with `--security` on any CLI command, or with the `security=` keyword in Python:

```bash
presentlib build deck.html --security restricted --strict
presentlib build deck.html --asset-root ../shared-assets --strict
```

```python
data = presentlib_rs.build_str(html, security="untrusted")
```

A path outside the allowed directories reports `a path led outside of the filesystem`, and a file the profile does not allow at all reports `asset is unavailable under the compiler security policy`. For an image this is a `missing-asset` warning. For an include it is an error. A provider diagram under `restricted` fails with `external diagram providers are disabled by the compiler security policy`. The profile does not limit the input and output files you name on the command line or in a Python call. For limits, Rust options and isolation advice, see [Compiler security profiles](../api-reference.md#compiler-security-profiles).

## Choosing an interface

| | CLI | Python SDK (`presentlib`) | Python deck files (`presentlib_rs`) | Rust | Node.js SDK | WebAssembly |
|---|---|---|---|---|---|---|
| Scripts, `p-for`, `{{ }}`, components | Yes | No markup: write loops and reusable pieces in Python | Yes | Yes (parse stage) | No scripts. Source requests expand components with static props and slots | Direct exports: components with static props and slots only. `PresentlibClient`: yes, in a QuickJS worker |
| File access (`<include>`, images, data) | Yes | Images and templates passed as `Path` objects, read by Python | Yes, from the file or `base_dir` | Yes, through `base_dir` | Only files and assets passed in the request | Only from an in-memory asset map or session files |
| `--css`, `--template` | Yes | `Deck(stylesheet=...)` and `Deck(template=Path(...))` | Template in the deck only, no `--css` | Through the crate APIs | Stylesheet and template in the request, template bytes as an asset | No `--css`. `<deck template>` with an uploaded `.potx` or `.pptx` |
| External diagram providers | Yes, `--diagram-config` | No | No | Not covered here | No | No |
| Output | Files: PPTX, SVG, PNG, PDF | PPTX bytes or file, SVG strings, layout boxes | PPTX bytes, SVG strings | PPTX bytes, SVG strings, layout model | PPTX, SVG and layout in one report | PPTX bytes, SVG strings |
| Diagnostics | `lint --strict`, `build --strict` | `deck.validate()`, `strict=True`, `result.warnings` | `lint_file`, `strict=True` | `layout.diagnostics` | `result.diagnostics`, `strict` | `lint_html`, session diagnostics |
| Live preview | `dev` | `deck.preview()` and notebook display | No | No | No | You build it, as the [Playground](../playground.md) does |

The CLI row for `--template` and the Python deck-file column follow the [API reference](../api-reference.md). The SDK columns follow [SDK host support](../sdk/hosts.md). Rust is covered through its crates, not a single function.

Choose by the question you are asking:

1. **Authors edit decks and want live preview, or CI needs files on disk.** Use the CLI.
2. **An application produces decks from data in Python.** Use the Python SDK. To render existing deck files from Python, use `presentlib_rs`.
3. **An application needs positions or several outputs from one layout.** Use Rust, or the Python SDK's `box_of` for element positions.
4. **A Node.js service builds decks from data.** Use the Node.js SDK.
5. **The browser owns input and output.** Use WebAssembly and run `lint_html` first, or the Playground's `PresentlibClient` when the deck has scripts.
6. **You need a diagram type the built-in provider does not draw.** Use the CLI with a provider config.

## Edge cases

- **Two path bases.** Include, slide and link paths resolve from the containing file. Script and data paths resolve from the main deck. Images in included files follow the main deck. When a path fails, decide which kind it is.
- **No `..` in data paths.** `loadCSV` and `loadJSON` reject any path containing `..`.
- **Missing images warn.** A wrong image path, including one in an included file, embeds nothing and gives a `missing-asset` warning. `build` without `--strict` still writes the `.pptx`.
- **`strict` message.** In Python the exception text starts `strict layout check failed:`, followed by the warnings.
- **Bytes are the whole file.** `build_str` returns a complete `.pptx`. There is no streaming.
- **WebAssembly failures.** Foreseeable failures are errors or diagnostics, not traps. A trap is still possible for a compiler bug. Run the module in a Web Worker so that a crash can be recovered by restarting it, as the playground does.
- **Provider limits.** 30 seconds per call and 32 MiB of output.

## See also

- [API reference](../api-reference.md): every CLI flag, the Python and WebAssembly signatures, diagnostics
- [Authoring from Python](../sdk/python.md): the Python SDK, with [data-driven reports](../sdk/python-data.md)
- [SDK host support](../sdk/hosts.md): the Rust, Python, Node.js and browser SDK hosts
- [Diagram providers](../diagram-providers.md): setup and protocol reference
- [HTML reference: composing files](../html-reference.md#composing-files)
- [JS and templates](../js-templates.md): sandbox limits and path rules
- [Rust API](../rust-api.md): crate list and entry points
- [Playground](../playground.md): the WebAssembly build in the browser, and its supported subset
- Previous: [7. Templates and reuse](07-templates-and-reuse.md)
- Next: [9. Quality, accessibility and pitfalls](09-quality-and-pitfalls.md)
