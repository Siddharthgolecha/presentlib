# 8. Integration

Split a deck across files, build it from Python, Rust or WebAssembly, run diagram providers, and pick the interface that fits your workflow.

- [Splitting a deck across files](#splitting-a-deck-across-files)
- [Python](#python)
- [Rust](#rust)
- [WebAssembly](#webassembly)
- [Diagram providers](#diagram-providers)
- [Choosing an interface](#choosing-an-interface)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The diagram compares the four interfaces by how a deck gets in and what comes out. Details are in [Choosing an interface](#choosing-an-interface).

```mermaid
flowchart LR
  Deck[deck.html and files] --> CLI[CLI: build, lint, dev, verify]
  Deck --> Py[Python: presentlib_rs]
  Deck --> Rs[Rust crates]
  Html[Self-contained HTML string] --> Wasm[WebAssembly: lint_html, compile_to_svgs, compile_to_pptx]
  CLI --> Files[PPTX, SVG, PNG, PDF files]
  Py --> Bytes[PPTX bytes and SVG strings]
  Rs --> Model[PPTX bytes, SVG strings and the layout model]
  Wasm --> Bytes2[PPTX bytes and SVG strings]
  CLI --> Studio[Studio live preview]
  CLI -.-> Prov[External diagram providers]
```

The runnable examples are in [`examples/guide/08-integration/`](../../examples/guide/08-integration/multifile/deck.html):

| Path | Used in |
|---|---|
| [`multifile/deck.html`](../../examples/guide/08-integration/multifile/deck.html) | Multi-file deck, Python and Rust |
| [`python-api.py`](../../examples/guide/08-integration/python-api.py) | Python |
| [`wasm-build.cjs`](../../examples/guide/08-integration/wasm-build.cjs), [`wasm-status.html`](../../examples/guide/08-integration/wasm-status.html) | WebAssembly |
| [`providers/deck.html`](../../examples/guide/08-integration/providers/deck.html), [`providers/providers.json`](../../examples/guide/08-integration/providers/providers.json), [`providers/steps.mjs`](../../examples/guide/08-integration/providers/steps.mjs) | Diagram providers |

## Splitting a deck across files

A deck with more than a handful of slides is hard to review as one file. Several people editing one `deck.html` collide, shared fragments such as a footer get copied between slides, and the deck file stops being a table of contents. Splitting by purpose fixes this: one file per slide, shared partials, one stylesheet, one data script.

### Minimal example

```html
<deck title="Engineering Review">
  <slide src="slides/02-metrics.html" name="Metrics" />
</deck>
```

`slides/02-metrics.html` holds only the slide body, with no `<slide>` wrapper. The referencing tag supplies `name`, `transition` and the other slide attributes.

### Full example

```text
multifile/
  deck.html               settings, includes, the slide list
  components.html         <component> definitions
  styles/brand.css        external stylesheet
  scripts/data.js         shared data
  partials/header.html, footer.html, source-note.html
  slides/01-cover.html, 02-metrics.html, 03-roadmap.html
```

```html
<deck title="Engineering Review" author="Platform Team" size="16:9" transition="fade">
  <link rel="stylesheet" href="styles/brand.css" />
  <link rel="component" href="components.html" />
  <script src="scripts/data.js"></script>

  <header><include src="partials/header.html" /></header>
  <footer><include src="partials/footer.html" /></footer>

  <include src="slides/01-cover.html" />                    <!-- file holds a whole <slide> -->
  <slide src="slides/02-metrics.html" name="Metrics" />     <!-- file holds only the body -->
  <slide src="slides/03-roadmap.html" name="Roadmap" />
</deck>
```

Validate and build it like any other deck:

```bash
presentlib lint examples/guide/08-integration/multifile/deck.html --strict
presentlib build examples/guide/08-integration/multifile/deck.html --strict -o review.pptx --svg review-preview
```

What each part does:

- **`<include>` and `<slide src>`.** `<include>` replaces itself with the parsed file, so the file carries its own `<slide>`. `<slide src>` loads the file as the slide body, and if the file contains its own `<slide>`, the referencing tag's attributes are merged in without overriding. Use `<slide src>` when the deck file should read as a table of contents.
- **Shared data.** [`scripts/data.js`](../../examples/guide/08-integration/multifile/scripts/data.js) exports `deckMeta`, `metrics` and `roadmap` once. Every included file, including the header and footer partials, can use them in `{{ }}` and `p-for`. Includes are resolved first, then scripts and templates run.
- **One component, many slides.** [`components.html`](../../examples/guide/08-integration/multifile/components.html) defines `metric-card`. The metrics slide repeats it with `p-for`, so a change to the card appears everywhere. See [chapter 5](05-data-driven-decks.md) for component rules.
- **Partials inside slide files.** `slides/02-metrics.html` includes `../partials/source-note.html`. Nested includes are allowed up to 16 levels.
- **Layout cost.** A header or footer partial is ordinary content in each slide's column, which is why the slides end with a `<spacer />`.

```mermaid
flowchart TD
  Deck[multifile/deck.html] --> Inc[include: slides/01-cover.html]
  Deck --> Src1[slide src: slides/02-metrics.html]
  Deck --> Src2[slide src: slides/03-roadmap.html]
  Deck --> Css[styles/brand.css]
  Deck --> Cmp[components.html]
  Deck --> Js[scripts/data.js]
  Deck --> Hdr[partials/header.html]
  Deck --> Ftr[partials/footer.html]
  Src1 --> Note[partials/source-note.html]
  Js -.-> Src1
  Cmp -.-> Src1
```

Solid arrows are references in the markup. Dotted arrows show shared data and the component being used inside a slide.

![Preview of the metrics slide of the multi-file deck, with three metric cards generated by one component](../images/guide/08-integration/multifile-metrics.png)

*The `02-metrics.html` slide of the multi-file deck: three cards from one `metric-card` component, a source note from a partial, and a footer from `partials/footer.html`. This is a preview rendered by presentlib, not a PowerPoint screenshot.*

### Which path resolves from where

| Reference | Resolved relative to |
|---|---|
| `<include src>`, `<slide src>`, `<link href>` (stylesheet or component) | The file that contains the reference |
| `<script src>`, `loadJSON`, `loadCSV` | The main deck file's directory, even when called from an included file |
| `<img src>` inside an included or `src` slide file | The main deck file's directory (observed, see below) |

`loadJSON` and `loadCSV` reject absolute paths and any path containing `..`.

Image paths follow the main deck, not the included file. The check below used a slide file at `slides/a.html` and an image at `assets/sample.png`, next to the main deck:

| `<img src>` in `slides/a.html` | Result |
|---|---|
| `assets/sample.png` | One image in `ppt/media`. |
| `../assets/sample.png` | No image embedded. `lint --strict` reported no warning. |

When an included slide shows no picture, check the `src` path against the main deck's directory first.

### Alternative: one big file

| Single `deck.html` | Split deck |
|---|---|
| Footer markup repeated in every slide | One `partials/footer.html`, included once in `<footer>` |
| Data hard-coded in each card | One `data.js`, cards generated with `p-for` |
| Review diffs mix every slide | One file per slide |
| Works with every interface | Needs a file system, so not WebAssembly |

The last row is the main trade-off. A split deck needs the CLI, Python or Rust. For WebAssembly, flatten the deck first (see [WebAssembly](#webassembly)).

## Python

Python fits applications that produce reports from data and want PPTX bytes in memory, without calling a subprocess. The module is `presentlib_rs`.

### Minimal example

```python
import presentlib_rs

html = '<deck><slide><h1>Hello</h1></slide></deck>'
data = presentlib_rs.build_str(html, strict=True)   # bytes of the .pptx
```

### Full example

[`python-api.py`](../../examples/guide/08-integration/python-api.py) builds a deck from Python data, renders its SVG previews, builds and lints the multi-file deck, loads files from a string through `base_dir`, and triggers both error types.

```python
data     = presentlib_rs.build_str(html, strict=True)          # bytes
svgs     = presentlib_rs.render_svgs(html)                     # list[str]
warnings = presentlib_rs.build_file("deck.html", "deck.pptx")  # list[str]
problems = presentlib_rs.lint_file("deck.html")                # list[str]
fragment = presentlib_rs.build_str(html, base_dir="multifile") # resolve files from base_dir
```

Run it from the repository root with the module importable:

```bash
.venv/bin/python examples/guide/08-integration/python-api.py
```

Output of the run in this repository, using the release extension library copied to a scratch directory as `presentlib_rs.so` and exposed with `PYTHONPATH`:

```text
build_str: 9174 bytes
render_svgs: 1 slide(s)
build_file warnings: []
lint_file problems: []
build_str with base_dir: 6480 bytes
strict build refused: strict layout check failed:
build error: Script error: JavaScript error: missing is not defined
```

To install the module from source, build a wheel with `uvx maturin build --release` in `crates/presentlib-py` and install it with `pip`. This environment did not have the module installed in `.venv`, so the run above used the already-built extension library.

What the example does and why it matters:

1. **Generate markup from data.** The script joins quarters and values into `categories` and `values` strings and escapes the text. Keep commas out of fields that are themselves comma-delimited. A chart built this way can come straight from a query or notebook.
2. **Build in memory.** `build_str` returns the whole `.pptx` as bytes. Write them to disk, return them from a web handler, or attach them to a message.
3. **Build from a file.** `build_file` resolves relative paths from the deck file, so the multi-file deck works unchanged and returns its warnings.
4. **Fail loudly in automation.** With `strict=True`, any warning raises `ValueError` and writes nothing. A parse, script or build error raises `ValueError` too.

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

- **Relative paths.** Pass `base_dir` to `build_str` and `render_svgs` when the string refers to files. Without it, paths resolve from the current working directory. In the run above, a string with `<include src="slides/01-cover.html" />` and no `base_dir` failed with `I/O error reading 'slides/01-cover.html': No such file or directory`.
- **`--css` has no Python equivalent.** Put CSS in the deck with `<style>` or `<link>`.
- **One exception type.** Parse, script and build failures all raise `ValueError`. Read the message to tell them apart. The strict message starts with `strict layout check failed:`.
- **No diagram configuration.** The Python functions take no diagram config. In the run above, a deck with `<diagram engine="steps">` built without a provider and produced a warning, `<diagram> failed to compile: unsupported or unrecognized diagram header`, and `strict=True` raised on it. Use the CLI for external providers.
- **Scripts and templates work.** `<script>`, `<component>`, `p-for` and `<include>` all work from Python.

## Rust

Use the Rust crates when an application needs the laid-out model, for example to inspect computed positions or to produce several outputs from one layout pass.

The pipeline is parse, style, layout, then one or more renderers. [`render_report.rs`](../../crates/presentlib-cli/examples/render_report.rs) renders the multi-file deck:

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

This step was not executed here, because the example needs a Cargo build. The source file points at `examples/guide/08-integration/multifile/deck.html`. The CLI run of that same deck, `lint --strict` and `build --strict`, completed without warnings.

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
- **A gate before rendering.** Any layout diagnostic stops the report. This is the library equivalent of `--strict`.
- **Consistent assets.** Pass the deck's directory as `base_dir` to the layout, PPTX and SVG stages so relative images and fonts resolve the same way in each.

The example lives in the CLI crate so Cargo reuses its dependencies. In your own binary, depend on `presentlib-parse`, `presentlib-style`, `presentlib-layout`, `presentlib-pptx` and `presentlib-svg`. Script expansion (`presentlib-script`) is part of parsing. See the [Rust API](../rust-api.md) for the crate list and entry points.

## WebAssembly

Use WebAssembly when a browser or Node process owns the input and the output and the deck is self-contained.

### Minimal example

```js
const { lint_html, compile_to_svgs, compile_to_pptx } = require("./pkg/presentlib_wasm.js");

const html = "<deck>...</deck>";
const diagnostics = JSON.parse(lint_html(html));   // array of diagnostics
const svgs = JSON.parse(compile_to_svgs(html, false)); // array of SVG strings
const pptx = compile_to_pptx(html);                    // Uint8Array
```

### Full example

[`wasm-build.cjs`](../../examples/guide/08-integration/wasm-build.cjs) reads [`wasm-status.html`](../../examples/guide/08-integration/wasm-status.html), a chart-only deck, lints it, and writes `slide-1.svg` and `order-readiness.pptx`. Build the Node bindings first:

```bash
work=$(mktemp -d)
rustup target add wasm32-unknown-unknown
bindgen=$(cargo pkgid -p wasm-bindgen)
cargo install wasm-bindgen-cli --locked --version "${bindgen##*@}" --root "$work/tools"
cargo build --locked --target wasm32-unknown-unknown -p presentlib-wasm
"$work/tools/bin/wasm-bindgen" --target nodejs --out-dir "$work/pkg" \
  target/wasm32-unknown-unknown/debug/presentlib_wasm.wasm
node examples/guide/08-integration/wasm-build.cjs "$work/pkg/presentlib_wasm.js" "$work/out"
```

This step was not executed here. The `wasm32-unknown-unknown` target and a built `presentlib_wasm.wasm` exist, but `wasm-bindgen` was not installed, so no bindings could be generated. The deck itself passes `presentlib lint --strict` with the native CLI, which checks the markup but not the WebAssembly runtime.

For a browser, generate bindings with `wasm-bindgen --target web`, serve the files over HTTP, import the module and call its default `init()` before the three exports. To download the PPTX, wrap the bytes in a `Blob` with the type `application/vnd.openxmlformats-officedocument.presentationml.presentation`.

### WebAssembly limits

| Limit | Consequence |
|---|---|
| Bundled fonts only | There is no operating-system font database. Layout and SVG use the bundled Liberation, Carlito and Caladea families, and other family names fall back to one of them. See [Playground fonts](../playground-fonts.md). |
| No script engine | `<script>`, `<component>`, `p-for`, `p-if` and `{{ }}` are not processed. Expand the deck first. |
| No file access and no base directory | The three functions read no files, so `<include src>`, `<slide src>`, `<link href>`, `<img src>`, `@font-face` files, `<deck template>`, `<video>` and `<audio>` do not work. `<icon>`, inline `<svg>` and `<diagram>` need no files and work. The stateful `Compiler` session accepts files and images in memory instead; see [Playground architecture](../playground-architecture.md). |
| External diagram engines | Not available. The default diagram provider is used and selecting another engine reports an error. |

Compilation errors are thrown as strings. Run `lint_html` before compiling and treat any returned diagnostic as a stop, as the example does. The [browser playground](../playground.md) shows the same compiler with structured diagnostics.

### Alternative: expand with the CLI, compile in the browser

If you need scripts or files but want to compile in a browser, expand the deck on a server first and send only the self-contained result. The alternative is to build the whole deck on the server with the CLI or Python and send the `.pptx` instead. Choose WebAssembly only when sending the deck to a server is not an option.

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

```html
<diagram engine="steps" output="native" height="120pt">Export → Publish → Archive</diagram>
```

```json
{ "providers": { "steps": { "command": "node", "args": ["steps.mjs"] } } }
```

```bash
presentlib build deck.html --diagram-config providers.json -o deck.pptx
```

### Full example

[`providers/deck.html`](../../examples/guide/08-integration/providers/deck.html) has a built-in flowchart on slide 1 and a custom provider diagram on slide 2. [`providers/steps.mjs`](../../examples/guide/08-integration/providers/steps.mjs) reads one JSON request from stdin, splits the arrow-separated text, and prints one JSON response with native shapes and connectors.

```bash
cd examples/guide/08-integration/providers
presentlib build deck.html --strict --diagram-config providers.json -o providers.pptx --svg preview
```

Executed here with Node available. The build wrote two slides and the SVG previews with no warnings. The PNG preview of slide 2 showed three rounded boxes joined by two arrows. Running the provider by hand with a request on stdin returned a `native` response with two shapes and one connector.

What it does and why it matters:

- **The built-in provider needs no setup.** Slide 1 is a flowchart that becomes individual PowerPoint shapes.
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

Requirements from the reference:

- draw.io Desktop 32.8.0, configured with the path to its executable. On macOS this is typically `/Applications/draw.io.app/Contents/MacOS/draw.io`. It reads the first page of a local `.drawio` file.
- Mermaid CLI 12.2.0, installed with `npm install --save-exact @mermaid-js/mermaid-cli@12.2.0`, with the path to `node_modules/.bin/mmdc` configured. It also needs Chromium. To use an installed Chrome, set `mermaid_puppeteer_config` to a Puppeteer JSON file containing its `executablePath`.

Neither tool was installed here, so these two engines were not executed. The failures that did run are useful to know:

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

- `lint` has no `--diagram-config` flag. In this run, `presentlib lint providers/deck.html --strict` exited with an error for the custom-provider slide, and `build ... --diagram-config` succeeded. Lint provider decks through `build --strict` with the config.
- Keep stdout for the single JSON response. A stray `console.log` breaks the protocol, so send logs to stderr.
- Give each diagram an `alt` text. `lint --accessibility` checks supported visuals for descriptions.

## Choosing an interface

| | CLI | Python | Rust | WebAssembly |
|---|---|---|---|---|
| Scripts, `p-for`, `{{ }}`, components | Yes | Yes | Yes (parse stage) | No |
| File access (`<include>`, images, data) | Yes | Yes, from the file or `base_dir` | Yes, through `base_dir` | No |
| `--css`, `--template` | Yes | Template in the deck only, no `--css` | Through the crate APIs | No |
| External diagram providers | Yes, `--diagram-config` | No | Not covered here | No |
| Output | Files: PPTX, SVG, PNG, PDF | PPTX bytes, SVG strings | PPTX bytes, SVG strings, layout model | PPTX bytes, SVG strings |
| Diagnostics | `lint --strict`, `build --strict` | `lint_file`, `strict=True` | `layout.diagnostics` | `lint_html` |
| Live preview | `dev` | No | No | You build it |

The CLI row for `--template` and the Python row follow the [API reference](../api-reference.md). Rust is covered through its crates, not a single function.

Choose by the question you are asking:

1. **Authors edit decks and want live preview, or CI needs files on disk.** Use the CLI.
2. **An application produces decks from data or returns bytes.** Use Python.
3. **An application needs positions or several outputs from one layout.** Use Rust.
4. **The deck is self-contained and the browser or Node owns input and output.** Use WebAssembly, and run `lint_html` first.
5. **You need a diagram type the built-in provider does not draw.** Use the CLI with a provider config.

## Edge cases

- **Two path bases.** Include, slide and link paths resolve from the containing file. Script and data paths resolve from the main deck. Images in included files follow the main deck. When a path fails, decide which kind it is.
- **No `..` in data paths.** `loadCSV` and `loadJSON` reject any path containing `..`.
- **Silent missing images.** A wrong image path in an included file embedded nothing and produced no lint warning in this run.
- **`strict` message.** In Python the exception text starts `strict layout check failed:`, followed by the warnings.
- **Bytes are the whole file.** `build_str` returns a complete `.pptx`. There is no streaming.
- **WebAssembly failures.** Foreseeable failures are errors or diagnostics, not traps. A trap is still possible for a compiler bug. Run the module in a Web Worker so that a crash can be recovered by restarting it, as the playground does.
- **Provider limits.** 30 seconds per call and 32 MiB of output.

## See also

- [API reference](../api-reference.md): every CLI flag, the Python and WebAssembly signatures, diagnostics
- [Diagram providers](../diagram-providers.md): setup and protocol reference
- [HTML reference: composing files](../html-reference.md#composing-files)
- [JS and templates](../js-templates.md): sandbox limits and path rules
- [Rust API](../rust-api.md): crate list and entry points
- Previous: [7. Templates and reuse](07-templates-and-reuse.md)
- Next: [9. Quality, accessibility and pitfalls](09-quality-and-pitfalls.md)
