# API Reference

The CLI and Python compile HTML, CSS and build-time JavaScript. WebAssembly uses a subset of the input language. The Python SDK, new in 0.12, builds decks from Python code instead of HTML files. For complete examples, including the underlying Rust crates, see the [integration guide](guide/08-integration.md).

- [Command line](#command-line)
- [Python](#python)
- [WebAssembly](#webassembly)
- [Diagnostics](#diagnostics)

```mermaid
flowchart LR
    S[HTML, CSS and JS source] --> CLI[CLI presentlib]
    S --> PY[Python presentlib_rs]
    S --> WA[WebAssembly]
    SDK[Python code with presentlib] --> O4[pptx bytes, svg strings, layout boxes]
    CLI --> O1[pptx, svg, png, pdf, JSON, HTML]
    PY --> O2[pptx bytes or file, svg strings, lint warnings]
    WA --> O3[pptx bytes, svg JSON, diagnostics JSON]
    WA -.->|no script engine, no files| X[Subset of the input language]
```

## Command line

Install the CLI on macOS (Apple Silicon or Intel) with Homebrew.

```bash
brew install siddharthgolecha/presentlib/presentlib
```

To build from source, run `cargo build --release -p presentlib-cli` from the repository root. The binary is `target/release/presentlib`.

```bash
presentlib init my-deck                      # scaffold deck.html + theme.css
presentlib dev my-deck/deck.html             # live preview studio
presentlib render my-deck/deck.html          # write SVG previews only
presentlib build my-deck/deck.html --strict  # write my-deck/deck.pptx
```

| Command | Purpose |
|---|---|
| `init` | Create a starter project |
| `dev` | Live-reloading SVG preview |
| `render` | Write per-slide SVG previews without a `.pptx` |
| `build` | Compile to `.pptx` and optionally export SVG, PNG or PDF |
| `lint` | Check layout without writing output |
| `inspect` | Dump the parsed or laid-out deck as JSON |
| `verify` | Build, then render a PDF with LibreOffice |
| `decompile` | Convert a `.pptx` back into HTML, CSS and JS |
| `template` | Inspect, extend, compare and migrate corporate templates |

All commands take their input as the first argument. `--help` on any command prints its flags.

### Windows x64 source build (GNU)

Install the Rust GNU toolchain with `rustup toolchain install stable-x86_64-pc-windows-gnu`. Put MinGW-w64's 64-bit `gcc` and `ar` on your PATH. Install LLVM with libclang for bindgen and adjust the DLL directory below if needed. From the repository root, run these commands in PowerShell:

```powershell
$env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'
$env:CC = 'gcc'
$env:AR = 'ar'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = 'gcc'
cargo +stable-x86_64-pc-windows-gnu build --locked -p presentlib-cli --config 'profile.dev.debug=0'
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$cli = '.\target\debug\presentlib.exe'
& $cli --version
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& $cli build examples/hello.html --strict -o hello.pptx
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
```

Check that the CLI prints its version, then open `hello.pptx` in PowerPoint. If `--version` exits with `0xC0000005`, check which linker Cargo used. [Issue #14](https://github.com/Siddharthgolecha/presentlib/issues/14) reports a working development build with MinGW-w64 GCC 16.2.0 and libclang 18.1.1.

### `init [DIR]`

| Argument | Default |
|---|---|
| `DIR` | `.` (current directory) |

| Flag | Meaning |
|---|---|
| `--template FILE` | Start from a corporate `.pptx`/`.potx`. Copies it into `template/` with its brief (`TEMPLATE.md`, `template.json`) and previews, accepts it in `template-policy.json`, and writes a deck with one slide per layout family. |
| `--commit-template` | With `--template`, track `template/` in git. By default it is ignored, since it is derived from the template. |
| `--refresh FILE` | Add a new revision of the project's template under `template/rev-<sha>/`. The accepted revision stays current until the deck is migrated. |
| `--no-previews` | Skip the template previews |

Creates `theme.css` and `deck.html` in `DIR`. Existing files are not overwritten. See [Starting from a template](guide/07-templates-and-reuse.md#starting-from-a-template).

### `dev <INPUT>`

| Flag | Default | Meaning |
|---|---|---|
| `--css FILE` | none | Extra stylesheet. Repeatable. |
| `--template FILE` | none | Corporate `.pptx`/`.potx` to inherit theme, masters and layouts from. Overrides `<deck template>`. |
| `-p`, `--port N` | `3030` | Port to listen on |
| `--host ADDR` | `127.0.0.1` | Address to bind. Keep the default for private decks: Studio has no authentication or TLS, and a reachable non-loopback binding exposes the preview, download, and project assets to other clients. |

Starts the Studio at `http://127.0.0.1:3030`. It watches the deck's directory (recursively) for changes to `.html`, `.htm`, `.css`, `.pcss`, `.js`, `.json` and `.csv` files, then rebuilds and refreshes the preview over a WebSocket. A rebuild error is printed and shown in the Studio. The Studio can download the `.pptx` (`/api/download.pptx`).

### `build <INPUT>`

| Flag | Default | Meaning |
|---|---|---|
| `-o`, `--output FILE` | `<INPUT>` with `.pptx` extension | Output path |
| `--css FILE` | none | Extra stylesheet. Repeatable. |
| `--template FILE` | none | Corporate `.pptx`/`.potx` template (see [Templates](html-reference.md#templates)) |
| `--svg DIR` | none | Also write `slide-1.svg`, `slide-2.svg`, and so on |
| `--initial-preview` | off | Hide entrance-animated objects in SVG, PNG and PDF previews |
| `--png DIR` | none | Also write per-slide PNG files |
| `--png-scale N` | `1` | Raster scale relative to 96 dpi |
| `--image-density N` | `1` | Target density for selecting responsive picture assets in PPTX and preview exports; independent of PNG raster scale |
| `--pdf FILE` | none | Also write a multi-page PDF |
| `--diagram-config FILE` | none | Configure local diagram providers |
| `--show-boxes` | off | Draw dashed layout boxes in the SVG files |
| `--strict` | off | Exit with a failure and write nothing if there are any warnings. With a corporate template, also run the template conformance checks. |
| `--fail-on-unsupported` | off | Turn advisories for unsupported or lowered HTML tags and unsupported CSS selectors, declarations, values and at-rules into errors with source locations. `@import` order, load and cycle notices stay advisories. See [Compatibility and editability](css-reference.md#compatibility-and-editability). |
| `--no-template-fidelity` | off | Skip the conformance checks that `--strict` runs, as `<deck template-fidelity="off">` does for one deck |
| `--fidelity strict\|guided\|brand-only` | legacy behavior or project policy | Choose which template departures can fail the command. Does not change layout correctness checks. |

```mermaid
flowchart LR
    B[presentlib build] --> P[deck.pptx, always]
    B -->|--svg DIR| S[slide-N.svg]
    B -->|--png DIR| G[slide-N.png]
    B -->|--pdf FILE| F[multi-page PDF]
    S -.->|rasterised with --png-scale| G
```

Layout warnings are printed to stderr. On success it prints `wrote <file> (N slides in X ms)`.

### `render <INPUT>`

Render one SVG per slide without writing a `.pptx`. By default, files go into
`<input-stem>-preview/` beside the input; `-o` / `--output DIR` selects another directory.
Responsive picture sources use a 1× target density by default. Set `--image-density 2` to select
2× sources. This is independent of the raster scale used by `build --png-scale`.

| Flag | Default | Meaning |
|---|---|---|
| `-o`, `--output DIR` | `<input-stem>-preview/` | Directory for `slide-1.svg`, `slide-2.svg`, and so on |
| `--css FILE` | none | Extra stylesheet. Repeatable. |
| `--template FILE` | none | Corporate `.pptx`/`.potx` template; any package needed to draw inherited artwork is temporary |
| `--image-density N` | `1` | Target density for responsive picture source selection |
| `--show-boxes` | off | Draw dashed layout boxes in SVG files |
| `--initial-preview` | off | Hide entrance-animated objects in the SVG previews |
| `--strict` | off | Exit with a failure if any layout warning is found |
| `--fail-on-unsupported` | off | Fail for unsupported or lowered HTML and CSS |
| `--no-template-fidelity` | off | Skip template conformance checks that `--strict` runs |
| `--fidelity strict\|guided\|brand-only` | legacy behavior or project policy | Choose which template departures can fail the command |
| `--diagram-config FILE` | none | Configure local diagram providers |

`render` uses the same deck compilation, CSS, layout, diagram, diagnostics and template checks as
`build`. It writes only SVG preview files; a temporary package is created and removed only when
template artwork must be read for the preview.

### `lint <INPUT>`

| Flag | Meaning |
|---|---|
| `--css FILE` | Extra stylesheet. Repeatable. |
| `--template FILE` | Corporate `.pptx`/`.potx` template. |
| `--strict` | Exit with a failure if any warning is found |
| `--fail-on-unsupported` | Exit with a failure for unsupported or lowered HTML and unsupported CSS, as for `build` |
| `--accessibility` | Check that supported informative visuals have descriptions |
| `--typography` | Report short text (six words or fewer) that wraps in previews, numbers split from their units, titles wrapping at a hyphen, and table text below 10 pt and chart text below 8 pt per 960 pt of slide width. Report large unused bands in occupied template content slots as advisories |
| `--template-fidelity` | With a corporate template, run the [conformance checks](guide/07-templates-and-reuse.md#conformance) without `--strict`: placeholder frames and sizes, empty footer and title slots, off-theme fonts and colours, content outside the layout's region or over its artwork. `--strict` runs them too. |
| `--no-template-fidelity` | Skip the conformance checks that `--strict` runs |
| `--fidelity strict\|guided\|brand-only` | Choose a template conformance profile and report its results by dimension. |

Every run also warns when a slide's `advance-after` fires before its automatic effects end. Prints `ok: no layout warnings (N slides)` when clean. Without `--strict`, warnings do not change the exit code. Errors always fail: parse and script errors, and errors reported on an element, such as a diagram provider that cannot run.

### Template sample guidance

`template inspect` and `init --template` announce guidance when present. In `template.json`, each `samples[]` and `layouts[]` entry has a `guidance` object:

| Key | Items |
|---|---|
| `slots` | `sample` (1-based), `binding` (placeholder selector or null), `role`, `secondary` (boolean), `sizes_pt` (array), `min_lines` and `max_lines` (number or null), and `sentence_case` (boolean) |
| `prose` | `sample` and `text` from the sample |
| `conventions` | `sample`, `kind` (`source-line`, `numbered-sources`, `as-provided`, or `leave-space`), and `binding` (placeholder selector or null) |

A null binding means the sample did not identify a unique slot. The policy field `guidance` maps 1-based sample numbers to arrays of layout references. The HTML layout attribute `guidance-from` copies guidance from a stock layout when running `template build`.

| Rule | Message |
|---|---|
| `guidance-size` | An authored placeholder or run size falls outside its sample sizes |
| `guidance-lines` | A bound placeholder renders more lines than the sample allows |
| `guidance-case` | A title appears to use Title Case where the sample requests sentence case. Advisory |
| `as-provided` | A free object appears on a layout that should be used as provided |
| `source-citation` | A claim lacks a trailing superscript source number or the speaker notes lack a source URL |

`lint --typography` issues an advisory when an occupied content slot has more than 35% and more than 200 pt of unused space below or beside its content.

### `inspect <INPUT>`

| Flag | Meaning |
|---|---|
| `--layout` | Print the laid-out tree with exact positions, instead of the parsed deck |
| `--native` | Print the template layouts, the native authoring attributes the deck uses, its diagnostics and, when the deck has `<model3d>` elements, a `models3d` array. Cannot be combined with `--layout`. |
| `--template FILE` | Corporate `.pptx`/`.potx` template. |

Prints JSON to stdout. Use it to see what the parser and template engine produced.

### `verify <INPUT>`

| Flag | Default | Meaning |
|---|---|---|
| `-o`, `--output DIR` | `./verify/<deck-stem>/`, or a temporary directory with `--native` | Output directory |
| `--native` | off | Check the native package and decompile/rebuild it. |
| `--json` | off | Print native verification as JSON. |
| `--fail-on-loss` | off | With `--native`, fail on lost package signatures or changed slide settings, animation, transition, or audio comparisons. The report is still printed. |

Without `--native`, it writes the `.pptx` and runs `soffice --headless --convert-to pdf` to render it. That mode needs LibreOffice (`brew install --cask libreoffice`) and fails with a message if `soffice` is not on `PATH`. `--native` checks the editable package and decompiles and rebuilds it without LibreOffice. It also compares hidden slides and `start-slide-number` across the round trip, and `--fail-on-loss` fails when either changes.

Changed animation timelines include a list of per-effect field differences and target descriptions. For decks with presentation sounds, `verify --native --json` includes an `audio` array with the original and rebuilt cues and music settings for each affected slide. The report compares the embedded sound bytes, effect targets, background track range, looping, and playback options. Asset renames during extraction preserve identity.

For native 3D models, `inspect --native deck.html` lists each model's slide, authored assets and angles, source byte count, and SHA-256. `verify --native` compares the native camera and transform, supported ambient, point, spot and directional lighting, GLB bytes, and PNG poster through decompile and rebuild.

When either deck has hidden slides or a nondefault first slide number, native JSON includes `slide_settings`. It reports which 1-based physical slide positions are hidden and the first displayed number before and after rebuilding.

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

Decompilation preserves supported closed picture paths, crops, adjustment values, guides, and XY or polar handles as editable PowerPoint geometry. Simple polygons use `mask-polygon="width,height x,y x,y ..."`; Bézier or compound paths use `mask-path`. SVG previews use even-odd holes for compound paths and render literal paths with native guides. PowerPoint knockout behavior can differ and is diagnosed. Formula-driven path vertices or arc parameters are unsupported: decompile reports the formula construct and uses the picture bounds for its mask. Use `presentlib decompile input.pptx --report report.json --strict` to catch reported losses before rebuilding.

For an optional visual comparison, install LibreOffice, Pillow and PyMuPDF (`python -m pip install Pillow PyMuPDF`), then run:

```sh
python scripts/compare-roundtrip.py input.pptx --output roundtrip-report
```

The report contains original, rebuilt and highlighted slide previews, decompiler warnings, a font inventory and `summary.json`. Both decks are rendered by the same LibreOffice installation at the same resolution. Font availability is checked using Windows fonts or, on other platforms, `fc-list` when available. `--tolerance` sets the per-channel colour difference ignored for antialiasing (default 8); `--fail-above 0.05` exits unsuccessfully when any slide exceeds a 5% changed-pixel ratio. This ratio identifies visual differences and is not a quality score. Slide count or rendered-size mismatches also produce a non-zero exit status. Use `--presentlib` and `--soffice` to select executable paths, and `--dpi` to set the render resolution (default 120). The script runs `decompile --exact --verify-roundtrip`, writes `index.html` in the output directory, which must not already exist, and exits with 1 when a comparison fails and 2 when a tool or input fails.

The default mode is a hybrid that infers rows, columns, grids and boxes and keeps overlapping elements absolute. `--exact` and `--exact-overrides` choose the other modes, and `--exact` wins if both are given.

Output: `deck.html`, `styles.css`, `assets/`, and, depending on the flags, `exact-overrides.css`, `data.js` and `slides/`. The command prints the element counts and any warnings. It also prints next-step commands for `dev` and `build`.

### `template <COMMAND>`

| Command | Purpose |
|---|---|
| `template inspect TEMPLATE [-o DIR] [--json]` | Print the brief: masters, layout families with their placeholders, sizes and regions, sample slides and quirks. `-o` writes `TEMPLATE.md`, `template.json` and a contact sheet. |
| `template extract-slide TEMPLATE N [-o DIR]` | Turn sample slide `N` into starter HTML and CSS, normalized against its layout (default `template/samples`) |
| `template approve-slide TEMPLATE N --purpose TEXT` | Approve sample slide `N` for verbatim reuse in `template-policy.json`, tied to the template's sha256 and the slide's content |
| `template build SOURCE [--base BASE] -o OUT [--css FILE]` | Write the `<layout>` elements of `SOURCE` as layouts into a copy of `BASE`, which is never written. Without `--base`, the source deck is the whole template. |
| `template diff OLD NEW [--accept OLD=NEW] [--json]` | Map each layout of `OLD` onto `NEW` (by name, placeholder signature or position) and list the placeholder and theme changes |
| `template migrate DECK --to NEW [--write] [--accept OLD=NEW]` | Move a deck to a new revision. A dry run by default, with a before/after contact sheet (`--sheet DIR`, `--no-sheet`). `--write` edits the deck's `layout=`, `placeholder=` and `template=` values and the policy. |

See [Templates and reuse](guide/07-templates-and-reuse.md).

### Exit codes

`0` on success. `1` on any error, or when `--strict` finds warnings. Errors print as `error: <message>`.

## Python

The `presentlib-rs` wheel installs two modules. `presentlib` is the Python SDK for authoring decks in code. `presentlib_rs` is the Rust extension module that compiles deck files and version 1 SDK requests.

Build the wheel with:

```bash
cd crates/presentlib-py
uvx maturin build --release
```

Install it with `pip`. See [Stage the Python SDK](sdk/python-packaging.md) for a clean-environment check.

### Python SDK (new in 0.12)

Build slides with context managers and compile them in one Rust call. [Authoring from Python](sdk/python.md) documents the API, and [Data-driven Python reports](sdk/python-data.md) covers charts and tables from records, pandas, Polars and NumPy.

```python
import presentlib as pl

deck = pl.Deck("Quarterly review", theme=pl.Theme.corporate())
with deck.slide(id="summary", transition="fade"):
    pl.h1("Revenue grew 12%")
    with pl.row(gap=16):
        pl.components.kpi_card("Revenue", "$112M", delta="+12%")
        pl.components.kpi_card("Operating margin", "21%", delta="+2 pts")
result = deck.compile(outputs=("pptx", "layout"), strict=True)
result.save_pptx("quarterly-review.pptx")
```

`presentlib_rs` also takes [version 1 SDK requests](sdk/public-contract.md) directly. These run under the `untrusted` profile: no scripts and no file access. Pass files and binary assets in memory.

| Function | Returns | Description |
|---|---|---|
| `sdk_info()` | `dict` | Engine version, `schemaVersion`, capabilities, bundled fonts and security profile. |
| `compile_request(json: str)` | `str` | Compile a whole version 1 request given as JSON text. Returns a JSON report; check `ok` before decoding `pptxBase64`. |
| `compile_source(entry: str, files: dict[str, str], *, outputs=None, strict=False, assets=None)` | `CompiledResult` | Compile static virtual HTML and CSS. `outputs` is a sequence of `"pptx"`, `"svg"`, `"layout"` and `"lint"`. `assets` maps project paths to bytes. |
| `compile_document(document_json: str, *, outputs=None, strict=False, assets=None)` | `CompiledResult` | Compile a version 1 authored document. `Deck.compile` calls this. |

`CompiledResult` has `ok`, `pptx`, `svgs`, `layout`, `diagnostics` and `save_pptx()`. A failed compile raises `presentlib_rs.CompileError`, a `ValueError` subclass with a `diagnostics` attribute. The module also has a low-level `Presentation` builder; see [the type stubs](../crates/presentlib-py/python/presentlib_rs/__init__.pyi).

### Deck files

The deck-file functions below raise `ValueError` on parse, script, or build errors. Scripts and templates are supported.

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
| `build_file(input_path: str, output_path: str, strict: bool = False, *, security: str = "trusted-local")` | `list[str]` | Compile a file to a `.pptx` file. Returns diagnostics, including CSS advisories. |
| `build_str(html: str, base_dir: str \| None = None, strict: bool = False, *, security: str = "trusted-local")` | `bytes` | Compile a string to `.pptx` bytes in memory. |
| `render_svgs(html: str, base_dir: str \| None = None, show_boxes: bool = False, *, security: str = "trusted-local")` | `list[str]` | One SVG string per slide. |
| `lint_file(input_path: str, *, security: str = "trusted-local")` | `list[str]` | Layout diagnostics and CSS advisories. Strings include the line and column when available. Linked stylesheet advisories also name the stylesheet. |

- `base_dir` is the directory used to resolve `<link>`, `<include>`, images, data files and scripts. Without it, the string cannot read files, not even from the current working directory: an `<include>` fails with `asset is unavailable under the compiler security policy`.
- `security` selects a [compiler security profile](#compiler-security-profiles): `"trusted-local"`, `"restricted"` or `"untrusted"`.
- With `strict=True`, any warning raises `ValueError("strict layout check failed:\n...")` and no output is produced.
- Warnings are strings like `[slide 2] <p> text overflows box vertically (needs 40.0pt, has 28.0pt)`.
- The CLI `--css` option has no Python equivalent. Put the CSS in the deck with `<style>` or `<link>`.
- A deck on a corporate template compiles as it does with the CLI: theme references for theme tokens, inherited placeholder properties left to the layout, `bind="auto"` and `footers="template"`. The template conformance checks, the approval of reused template slides and the `template` commands are CLI-only, so `strict=True` checks layout warnings only. Run `presentlib lint deck.html --strict` for conformance.

## WebAssembly

The [browser playground](playground.md) runs this build. Follow the
[runnable Node example](guide/08-integration.md#webassembly) to build the bindings and call the
exports. For browsers, generate the `web` bindings and initialize the module before compiling; the
playground's worker (`playground/src/worker/worker.ts`) is a complete example, and
[Playground architecture](playground-architecture.md) describes the session API.

| Function | Returns | Description |
|---|---|---|
| `compile_to_svgs(html: string, show_boxes: boolean)` | `string` | A JSON array of SVG strings, one per slide. |
| `compile_to_pptx(html: string)` | `Uint8Array` | The `.pptx` file bytes. |
| `lint_html(html: string)` | `string` | A JSON array of [diagnostics](#diagnostics). |
| `new Compiler()` | `Compiler` | A stateful session. It builds the bundled font database once and reuses it for every compile. |

The three functions keep their signatures. They now use the bundled fonts, so ordinary headings and
paragraphs lay out in the standalone build, and compilation errors are thrown as strings. The
`Compiler` session adds structured diagnostics, uploaded fonts and images, multiple source files and
resource limits; its methods are documented in [Playground architecture](playground-architecture.md).

Limits of the WebAssembly build:

- **Fonts.** Layout and SVG use only the bundled, open-licensed fonts (Liberation, Carlito, Caladea) plus fonts you add to the session; the browser has no operating-system font database. Other family names fall back predictably to a bundled face. See [Playground fonts](playground-fonts.md) for the fallback table and for how PowerPoint substitutes fonts.
- **Template expansion.** The direct WebAssembly exports use the static compiler. It expands `<component>` and `<template>` definitions whose props and slots are static: plain attributes such as `class`, `id`, `style` and `title` pass to the component's single root element, and `<slot>` receives the caller's children, with named slots and fallback content. Dynamic props such as `bind:title="{{ title }}"`, `{{ }}` interpolation in slot content, and other script constructs are diagnosed as `unsupported-script`. The Playground SDK (`PresentlibClient`) expands scripts, components, loops and interpolations in a separate QuickJS worker before compilation. Its compile, inspect and export requests take `scriptMode: "isolated"` (the default) or `scriptMode: "disabled"`, which skips expansion and returns the static compiler's `unsupported-script` diagnostics. See the [Playground architecture](playground-architecture.md).
- **Project assets.** File references resolve against the source files and assets registered with the session. Upload a corporate `.potx` or `.pptx` and reference it with `<deck template="…">` to use its theme, masters, and layouts in the exported deck. Register binary assets for embedded media, animation sounds, transition sounds, and background music. A missing file produces a `missing-asset` diagnostic.

The WASM bindings apply the untrusted compiler profile. The one-shot functions also offer `compile_to_svgs_with_assets`, `compile_to_pptx_with_assets`, and `lint_html_with_assets` with a JSON map from project-relative paths to byte arrays.

## Compiler security profiles

The CLI and Python default to `trusted-local`. Use `presentlib --security restricted build deck.html` or the `security="restricted"` keyword on Python methods for decks that can reference files in their project but should never run diagram providers. Use `untrusted` for static in-memory compilation of user-supplied input. The compiler still reads explicitly selected CLI and Python inputs and writes explicitly selected outputs under the caller's authority.

| Profile | Authored assets | QuickJS templates | External diagram providers |
|---|---|---|---|
| `trusted-local` | Project directory and any host-approved `--asset-root` directories | Bounded runtime | Available when configured by the caller |
| `restricted` | Project directory | Bounded runtime | Disabled |
| `untrusted` | Host-supplied virtual assets | Disabled | Disabled |

Native asset reads open a regular file relative to a directory handle. The host must control the project root and any additional asset roots. `--allow-network-images` in `trusted-local` can emit HTTP(S) image references for the SVG viewer to load. The compiler itself does not fetch them. Raw SVG assets must be passive and self-contained. PowerPoint template and slide imports check declared content types and retain approved hyperlinks and slide navigation actions. Import fails when a copied part contains a blocked PowerPoint action or a relationship to an external resource.

Rust applications can apply one policy throughout the synchronous pipeline:

```rust,ignore
use presentlib_ir::security::{CompileOptions, ResourceLimits, SecurityPolicy};

let options = CompileOptions {
    security: SecurityPolicy::untrusted(),
    limits: ResourceLimits {
        input_bytes: 2 * 1024 * 1024,
        ..ResourceLimits::default()
    },
    ..CompileOptions::default()
};
let result = options.run(|| compile_deck(html));
```

Put `CompileOptions::run` inside the worker that parses, lays out and exports the deck. For untrusted or multi-tenant input, the host must provide isolation and enforce whole-job memory and time limits. Use a Web Worker with a deadline for browser compilation, and an OS-isolated process for native server compilation. The compiler limits cover individual inputs, archive parts, recursive parsing and template execution. They do not enforce an operating-system sandbox or a whole-job resource limit.

The local defaults allow 64 MiB for the combined deck markup, includes, linked stylesheets and linked components, and 64 MiB per asset. Each read of a source file counts toward the combined limit. Expanded ZIP parts are limited to 64 MiB each and 512 MiB per archive operation. HTML and template expansion are capped at 128 levels, LaTeX and imported relationship traversal at 64, and includes at 16. Template expansion processes up to 100,000 nodes and limits each `p-for` to 5,000 items. The untrusted profile lowers the combined source limit to 8 MiB, assets and ZIP parts to 16 MiB, archives to 128 MiB, includes to eight levels, HTML to 25,000 nodes, and each `p-for` to 500 items. The Playground's script worker uses the untrusted limits.

Studio, the CLI preview exports, Python `render_svgs`, and the browser compiler allow up to 64 MiB of SVG preview output per deck. Studio shares that budget between the normal and bounding-box views. PowerPoint Zoom thumbnail generation applies the same limit to each intermediate collection. Rust callers can pass their own byte ceiling to `render_deck_svgs_with_fonts_bounded`.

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
