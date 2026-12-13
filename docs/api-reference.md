# API Reference

The CLI and Python compile HTML, CSS and build-time JavaScript. WebAssembly uses a subset of the input language. For complete examples, including the underlying Rust crates, see the [integration guide](guide/08-integration.md).

- [Command line](#command-line)
- [Python](#python)
- [WebAssembly](#webassembly)
- [Diagnostics](#diagnostics)

```mermaid
flowchart LR
    S[HTML, CSS and JS source] --> CLI[CLI presentlib]
    S --> PY[Python presentlib_rs]
    S --> WA[WebAssembly]
    CLI --> O1[pptx, svg, png, pdf, JSON, HTML]
    PY --> O2[pptx bytes or file, svg strings, lint warnings]
    WA --> O3[pptx bytes, svg JSON, diagnostics JSON]
    WA -.->|no script engine, no files| X[Subset of the input language]
```

## Command line

The Rust binary is named `presentlib`. Build it with `cargo build --release -p presentlib-cli`. The binary is `target/release/presentlib`.

```bash
presentlib init my-deck                      # scaffold deck.html + theme.css
presentlib dev my-deck/deck.html             # live preview studio
presentlib build my-deck/deck.html --strict  # write my-deck/deck.pptx
```

| Command | Purpose |
|---|---|
| `init` | Create a starter project |
| `dev` | Live-reloading SVG preview |
| `build` | Compile to `.pptx` and optionally export SVG, PNG or PDF |
| `lint` | Check layout without writing output |
| `inspect` | Dump the parsed or laid-out deck as JSON |
| `verify` | Build, then render a PDF with LibreOffice |
| `decompile` | Convert a `.pptx` back into HTML, CSS and JS |

All commands take their input as the first argument. `--help` on any command prints its flags.

### `init [DIR]`

| Argument | Default |
|---|---|
| `DIR` | `.` (current directory) |

Creates `theme.css` and `deck.html` in `DIR`. Existing files are not overwritten.

### `dev <INPUT>`

| Flag | Default | Meaning |
|---|---|---|
| `--css FILE` | none | Extra stylesheet. Repeatable. |
| `--template FILE` | none | Corporate `.pptx`/`.potx` to inherit theme, masters and layouts from. Overrides `<deck template>`. |
| `-p`, `--port N` | `3030` | Port to listen on |
| `--host ADDR` | `127.0.0.1` | Address to bind |

Starts the Studio at `http://127.0.0.1:3030`. It watches the deck's directory (recursively) for changes to `.html`, `.htm`, `.css`, `.pcss`, `.js`, `.json` and `.csv` files, then rebuilds and refreshes the preview over a WebSocket. A rebuild error is printed and shown in the Studio. The Studio can download the `.pptx` (`/api/download.pptx`).

### `build <INPUT>`

| Flag | Default | Meaning |
|---|---|---|
| `-o`, `--output FILE` | `<INPUT>` with `.pptx` extension | Output path |
| `--css FILE` | none | Extra stylesheet. Repeatable. |
| `--template FILE` | none | Corporate `.pptx`/`.potx` template (see [Templates](html-reference.md#templates)) |
| `--svg DIR` | none | Also write `slide-1.svg`, `slide-2.svg`, and so on |
| `--png DIR` | none | Also write per-slide PNG files |
| `--png-scale N` | `1` | Raster scale relative to 96 dpi |
| `--pdf FILE` | none | Also write a multi-page PDF |
| `--diagram-config FILE` | none | Configure local diagram providers |
| `--show-boxes` | off | Draw dashed layout boxes in the SVG files |
| `--strict` | off | Exit with a failure and write nothing if there are any warnings |

```mermaid
flowchart LR
    B[presentlib build] --> P[deck.pptx, always]
    B -->|--svg DIR| S[slide-N.svg]
    B -->|--png DIR| G[slide-N.png]
    B -->|--pdf FILE| F[multi-page PDF]
    S -.->|rasterised with --png-scale| G
```

Layout warnings are printed to stderr. On success it prints `wrote <file> (N slides in X ms)`.

### `lint <INPUT>`

| Flag | Meaning |
|---|---|
| `--css FILE` | Extra stylesheet. Repeatable. |
| `--template FILE` | Corporate `.pptx`/`.potx` template. |
| `--strict` | Exit with a failure if any warning is found |
| `--accessibility` | Check that supported informative visuals have descriptions |

Prints `ok: no layout warnings (N slides)` when clean. Without `--strict`, warnings do not change the exit code. Parse and script errors always fail.

### `inspect <INPUT>`

| Flag | Meaning |
|---|---|
| `--layout` | Print the laid-out tree with exact positions, instead of the parsed deck |
| `--template FILE` | Corporate `.pptx`/`.potx` template. |

Prints JSON to stdout. Use it to see what the parser and template engine produced.

### `verify <INPUT>`

| Flag | Default | Meaning |
|---|---|---|
| `-o`, `--output DIR` | `verify/` next to the input | Output directory |

Writes the `.pptx` and runs `soffice --headless --convert-to pdf` to render it. It needs LibreOffice (`brew install --cask libreoffice`). It fails with a message if `soffice` is not on `PATH`.

### `decompile <INPUT.pptx>`

| Flag | Default | Meaning |
|---|---|---|
| `-o`, `--output DIR` | `<name>-decompiled` next to the input | Output directory |
| `--split-slides` | off | Write one file per slide under `slides/slide-NN.html` |
| `--exact` | off | Use absolute positions for every element and skip layout inference |
| `--exact-overrides` | off | Infer rows, columns and grids, and also write `exact-overrides.css` to pin positions |
| `--report FILE` | none | Write a JSON report with statistics and warnings |
| `--verify-roundtrip` | off | Recompile the result and report text retention and position drift |
| `--strict` | off | Fail if any unsupported OOXML warning is reported |

The default mode is a hybrid that infers rows, columns, grids and boxes and keeps overlapping elements absolute. `--exact` and `--exact-overrides` choose the other modes, and `--exact` wins if both are given.

Output: `deck.html`, `styles.css`, `assets/`, and, depending on the flags, `exact-overrides.css`, `data.js` and `slides/`. The command prints the element counts and any warnings. It also prints next-step commands for `dev` and `build`.

### Exit codes

`0` on success. `1` on any error, or when `--strict` finds warnings. Errors print as `error: <message>`.

## Python

The Rust extension module is `presentlib_rs`. Build a wheel with:

```bash
cd crates/presentlib-py
uvx maturin build --release
```

All functions raise `ValueError` on parse, script, or build errors. Scripts and templates are supported.

```python
import presentlib_rs

html = open("deck.html").read()

warnings = presentlib_rs.build_file("deck.html", "deck.pptx", strict=True)
data     = presentlib_rs.build_str(html, base_dir=".")       # bytes
svgs     = presentlib_rs.render_svgs(html, base_dir=".")     # list[str]
problems = presentlib_rs.lint_file("deck.html")              # list[str]
```

| Function | Returns | Description |
|---|---|---|
| `build_file(input_path: str, output_path: str, strict: bool = False)` | `list[str]` | Compile a file to a `.pptx` file. Returns diagnostics, including CSS advisories. |
| `build_str(html: str, base_dir: str \| None = None, strict: bool = False)` | `bytes` | Compile a string to `.pptx` bytes in memory. |
| `render_svgs(html: str, base_dir: str \| None = None, show_boxes: bool = False)` | `list[str]` | One SVG string per slide. |
| `lint_file(input_path: str)` | `list[str]` | Layout diagnostics and CSS advisories. Strings include the line and column when available. Linked stylesheet advisories also name the stylesheet. |

- `base_dir` is the directory used to resolve `<link>`, `<include>`, images, data files and scripts. Without it, relative paths resolve from the current working directory.
- With `strict=True`, any warning raises `ValueError("strict layout check failed:\n...")` and no output is produced.
- Warnings are strings like `[slide 2] <p> text overflows box vertically (needs 40.0pt, has 28.0pt)`.
- The CLI `--css` option has no Python equivalent. Put the CSS in the deck with `<style>` or `<link>`.

## WebAssembly

Follow the [runnable Node example](guide/08-integration.md#webassembly) to build
the bindings and call the three exports. For browsers, generate the `web`
bindings and initialize the module before compiling.

| Function | Returns | Description |
|---|---|---|
| `compile_to_svgs(html: string, show_boxes: boolean)` | `string` | A JSON array of SVG strings, one per slide. |
| `compile_to_pptx(html: string)` | `Uint8Array` | The `.pptx` file bytes. |
| `lint_html(html: string)` | `string` | A JSON array of [diagnostics](#diagnostics). |

Compilation errors are thrown as strings. A WebAssembly runtime trap is possible when the deck requires an unavailable font.

Limits of the WebAssembly build:

- **Text layout.** The standalone build has no default font database. Ordinary text nodes such as headings and paragraphs can trap during layout. The chart-only deck in the integration guide works with the Node bindings.

- **No script engine.** `<script>`, `<component>`, `p-for`, `p-if` and `{{ }}` are not processed. Pre-expand the deck first if you need them.
- **No file access.** Only the single HTML string is available and no base directory is set. A reference to a file (`<include src>`, `<slide src>`, `<link href>`) is read from the file system, which a browser build does not have, so expect an I/O error. Put CSS in a `<style>` block and avoid file references. Image paths cannot be resolved either. The same applies to `@font-face` files, `<deck template>`, `<video>`/`<audio>` and `<img src>`; `<icon>`, inline `<svg>` and `<diagram>` work because they need no files.

## Diagnostics

`lint`, `build` (CLI) and `lint_html` (WebAssembly) report layout problems.

| Message | Meaning |
|---|---|
| `<tag> extends outside slide bounds (x, y, WxH vs SWxSH)` | The element goes past the slide edge by more than 1 pt. |
| `<tag> text overflows box vertically (needs Npt, has Mpt)` | Text is taller than its box by more than 2.5 pt. Elements with `autofit` shrink the text instead. |
| SmartArt messages | SmartArt text or shapes do not fit. |

JSON form (WebAssembly):

```json
{ "level": "warning", "slide": 2, "node_id": null, "span": { "line": 14, "col": 7 }, "message": "..." }
```

`level` is `warning` or `error`. `slide` is 1-based. `span` is the source position of the element (the line and column are where the tag starts in the file).

The CLI prints diagnostics as `warning [slide 2 (14:7)]: <message>` to stderr.
