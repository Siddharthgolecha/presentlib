# presentlib Rust Architecture & Distribution Guide

`presentlib` compiles standard **HTML + CSS + JS** slide decks directly to **native, editable `.pptx` (OOXML)** and fast **exact-layout SVGs** from a single Rust workspace.

## Workspace Crates

| Crate | Purpose |
| :--- | :--- |
| `presentlib-ir` | Typed `Deck`/`Slide`/`Node` IR, raw DOM, units (`pt`/`in`/`cm`/`px`/`%`), themes, CSS AST, transitions/animations |
| `presentlib-fonts` | Bundled SIL OFL fonts, a predictable family fallback table and user-font management, for hosts without system fonts (the browser build) and for reproducible text measurement |
| `presentlib-charts` | 14 chart kinds + combo charts, secondary Y-axis & trendlines: native `c:chartSpace` XML, embedded `.xlsx` workbook (PowerPoint "Edit Data"), and matching SVG |
| `presentlib-math` | LaTeX compiler: native OMML, SVG, inline Unicode, and equation measuring |
| `presentlib-diagram` | Pure-Rust Mermaid subset (flowchart, sequence): parser, layered layout, native shape/connector elements |
| `presentlib-smartart` | 23 SmartArt layouts: geometry and autofit engine, native OOXML diagram parts, SVG preview |
| `presentlib-script` | Sandboxed QuickJS (`rquickjs`, 32 MB / 500 ms cap), `loadJSON`/`loadCSV`, `p-for`, `p-if`, `{{ expr }}`, `<component>` + `<slot />` |
| `presentlib-parse` | HTML slide parser + CSS parser + `.pptx`/`.potx` template loader (optional `script` feature for WASM compatibility) |
| `presentlib-style` | CSS specificity cascade, `:root` `var(...)` expansion, theme tokens, typography inheritance |
| `presentlib-layout` | `taffy` Flexbox/Grid + `cosmic-text` glyph shaping, `autofit`, overflow & bounds linting |
| `presentlib-xml` | Small `quick-xml`-backed element builder (`El`) shared by every OOXML writer; escaping lives here |
| `presentlib-pptx-core` | `SlideEmitter` state plus shared DrawingML and package-part helpers |
| `presentlib-pptx-shapes` | Node emitters: shapes, text bodies and runs, tables, charts, SmartArt and embedded media |
| `presentlib-pptx` | Facade: `render_pptx_bytes`, slide assembly, package zip, transitions and animations |
| `presentlib-svg` | Exact-layout vector SVG renderer with optional bounding-box inspector overlays |
| `presentlib-decompile` | Reads a `.pptx` back into `deck.html`, `styles.css` and assets, with optional round-trip verification |
| `presentlib-cli` | Single binary: `dev`, `build`, `lint`, `inspect`, `init`, `verify`, `decompile` |
| `presentlib-py` | PyO3 + `maturin` Python bindings (`presentlib_rs`) for `pip` / `uvx` |
| `presentlib-wasm` | `wasm-bindgen` bindings for browser playgrounds and `npx` |

## Dependency graph

Each arrow points from a crate to a crate it depends on in its `[dependencies]` section. Every crate except `presentlib-xml` and `presentlib-ir` itself also depends on `presentlib-ir`, so `presentlib-ir` and its edges are left out. `presentlib-parse` reaches `presentlib-script` only through its optional `script` feature, which `presentlib-wasm` turns off.

```mermaid
flowchart TD
    cli[presentlib-cli]
    py[presentlib-py]
    wasm[presentlib-wasm]
    decompile[presentlib-decompile]
    pptx[presentlib-pptx]
    shapes[presentlib-pptx-shapes]
    core[presentlib-pptx-core]
    svg[presentlib-svg]
    layout[presentlib-layout]
    parse[presentlib-parse]
    style[presentlib-style]
    script[presentlib-script]
    charts[presentlib-charts]
    smartart[presentlib-smartart]
    math[presentlib-math]
    diagram[presentlib-diagram]
    xml[presentlib-xml]
    fonts[presentlib-fonts]

    cli --> parse & style & layout & pptx & decompile & svg & fonts
    py --> parse & style & layout & pptx & svg
    wasm --> parse & style & layout & pptx & svg & fonts
    decompile --> parse & style & layout & pptx
    pptx --> core & shapes & svg & layout & style & xml
    shapes --> core & charts & smartart & math & layout & style & xml
    core --> layout & style & xml
    svg --> charts & smartart & math & layout & style & fonts
    layout --> style & math & smartart & diagram & fonts
    parse -.->|optional script feature| script
    charts --> xml & fonts
    smartart --> xml
```

## Layering

Dependencies only point downward. A crate may depend on crates in lower layers, never on crates in its own layer or a higher one. Cargo rejects cycles, so the compiler enforces this between crates. Modules inside one crate are not checked, so keep their direction in mind too.

| Layer | Crates | Depends on |
| :--- | :--- | :--- |
| 0. Foundation | `presentlib-ir`, `presentlib-xml` | No workspace crates (`xml` has none; `ir` has only external ones) |
| 1. Engines | `presentlib-script`, `presentlib-style`, `presentlib-math`, `presentlib-diagram`, `presentlib-smartart`, `presentlib-fonts` | Layer 0 only |
| 2. Input, layout and charts | `presentlib-parse`, `presentlib-layout`, `presentlib-charts` | `parse`: `ir` and, with its `script` feature, `script`. `layout`: `ir`, `style`, `math`, `diagram`, `smartart`, `fonts`. `charts`: `ir`, `xml`, `fonts` |
| 3. Emitters | `presentlib-pptx-core`, `presentlib-svg` | Layers 0-2 |
| 4. Shape emitters | `presentlib-pptx-shapes` | Layers 0-3 |
| 5. PPTX facade | `presentlib-pptx` | `pptx-core`, `pptx-shapes` and layers 0-2 |
| 6. Reverse path | `presentlib-decompile` | `parse`, `style`, `layout`, `pptx` |
| 7. Entry points | `presentlib-cli`, `presentlib-py`, `presentlib-wasm` | Any lower layer; nothing depends on them |

Rules that go with the table:

- `presentlib-ir` holds data and pure lookups only. File-format I/O (ZIP, XML) belongs in a higher crate: `.pptx`/`.potx` template loading lives in `presentlib-parse`.
- `presentlib-pptx-core` and `presentlib-pptx-shapes` are internal. `presentlib-pptx` is the public PPTX API, so re-export what callers need from there.
- Dev-dependencies are exempt from the layer rule (for example `presentlib-parse` in the `layout`, `svg` and `pptx` tests) but must not introduce a cycle.
- When a change needs a dependency that points upward, move the shared code down a layer instead of adding the dependency.

## Module Layout

Large crates are split into focused modules; the public API of each crate is re-exported from `lib.rs`.

| Crate | Modules |
| :--- | :--- |
| `presentlib-ir` | `text.rs` (shared XML escaping, `base64_encode` and run helpers), `highlight/` (zero-dep syntax tokenizer: `mod`, `lang`, `general`, `html`, `css`, `palette`), `icons.rs` (Lucide icon registry), `template.rs` (`TemplatePackage` data and layout/placeholder lookups; loading lives in `presentlib-parse`), `units.rs` (incl. `EMU_PER_PT`, `OOXML_ANGLE_UNITS_PER_DEG`, `OOXML_PCT_UNITS`), `theme.rs` (incl. `Color::DEFAULT_*`), `chart.rs`, `smartart.rs`, `document.rs`, `dom.rs`, `css.rs` |
| `presentlib-parse` | `css.rs`; `template.rs` (`load_template`, `parse_template`, `TemplateError`); `html/` (`mod.rs` → `parse_deck`; `tokenizer`, `deck`, `includes`, `lower/` (`mod`, `animation`, `codeblock`, `containers`, `form`, `media`, `shapes`, `table`, `text`), `inline`, `table`, `chart`, `smartart`, `util`) |
| `presentlib-script` | `lib.rs` (`expand_dom`, `expand_dom_with_stdlib`, `ScriptError`), `runtime.rs` (QuickJS sandbox limits, JS prelude, expression evaluation), `sources.rs` (script and component discovery, sandboxed path resolution), `expander.rs` (`p-for`, `p-if`, components, `{{ }}`) |
| `presentlib-style` | `computed.rs` (`ComputedStyle` and value types), `deck.rs` (`style_deck`, `Styled*` types), `cascade.rs` (`StyleCtx`, `cascade`), `declarations/` (`mod.rs` dispatcher; `layout`, `box_model`, `decoration`, `background`, `border`, `text`, `smartart`, `grid`, `kind`, `attrs`), `selectors.rs`, `values.rs`, `smartart.rs` |
| `presentlib-layout` | `taffy_style.rs`, `pass.rs`, `table_geometry.rs`, `extract/` (`mod`, `checks`, `media`, `diagram`), `measure.rs`, `text.rs` (private; `TextConstraints`), `image.rs`, `connectors.rs`, `diagnostics.rs`, `fonts.rs` (`@font-face` loading). Entry points: `layout_deck` and `layout_deck_with(styled, LayoutOptions { base_dir, font_system })` |
| `presentlib-smartart` | `layout/` (`mod.rs`, `types`, `builder`, `text_fit`, one file per layout family), `ooxml/` (`mod`, `data`, `definitions`, `drawing`), `svg.rs`. `layout`, `ooxml` and `svg` are private modules |
| `presentlib-charts` | `lib.rs` (`resolve_palette`, `series_color`), `math.rs` (axis scaling, trendline fitting), `ooxml/` (`mod.rs` chart-space frame; `elements`, `series`, `axes`, `plots`, `combo`), `xlsx.rs` (embedded workbook), `svg/` (`mod.rs` → `render_chart_svg`; `common` (`Frame`, grid, trendlines), one file per renderer: `columns`, `bars`, `line_area`, `combo`, `radial`, `radar`, `xy`) |
| `presentlib-pptx-core` | `lib.rs` (`SlideEmitter`), `drawingml`, `parts` |
| `presentlib-pptx-shapes` | `lib.rs` (`emit_node`, `build_notes_tx_body`), `shapes/` (`geometry`, `text`, `picture`, `connector`), `text_body` (private; runs, text bodies, `RunStyle`), `codeblock`, `table`, `embedded`, `charts`, `smartart`, `svg_png` (SVG/poster PNG fallbacks) |
| `presentlib-diagram` | `flowchart`, `sequence` (`SequenceLayout`), `layout/` (`layering` cycle removal and layers, `layered` dummy nodes and edge chains, `ordering` crossing minimisation, `coords` cross-axis placement and track alignment, `ports` node outlines at side centres, `routing` gaps, shared channels, orthogonal routes and label anchors, `placement` sizes and `FitTransform`, `emit`); entry point `compile_diagram` |
| `presentlib-pptx` | `slide` (`emit_tree`), `package`, `animations`, `ooxml` |
| `presentlib-fonts` | `lib.rs` (`bundled_font_system`, `preview_font_system`, `bundled_database`, `list_faces`, `add_user_font`), `catalog.rs` (`FontCatalog`, `resolve_family`), `bundled.rs` (the embedded faces) |
| `presentlib-math` | `parser`, `omml`, `svg/` (`measure`, `render`, `inline`). Modules are private; use the functions re-exported from `lib.rs` |
| `presentlib-svg` | `renderer`, `node`, `shapes`, `text`, `paint`, `connector`, `table/` (`mod`, `overlays`, `cell_text`), `widgets`, `media`, `embedded`, `codeblock`, `escape` |
| `presentlib-decompile` | `package`, `theme`, `slide/` (`mod.rs` → `parse_slide`; `types`, `scope` (`SlideScope`), `transform`, `tree`, `sp`, `group`, `pic`, `connector`, `frame`, `style`, `notes`), `text`, `table`, `chart`, `smartart`, `animations`, `layout_infer/` (`mod`, `cards`, `cluster`, `geometry`), `emit/` (`EmitCtx`; `node`, `leaf`, `rich_text`, `table`, `chart`, `smartart`, `css`, `styles`, `format`, `deck`), `verify`, `xml_util` |
| `presentlib-xml` | `lib.rs` only: the `El` element builder |
| `presentlib-cli` | `main.rs` (argument parsing and dispatch), `pipeline.rs` (shared parse → style → layout steps and `print_diagnostics`), `diagrams/` (`mod`, `media`, `process`, `protocol`), `commands/` (one module per command: `init`, `dev/` (`mod`, `routes`, `studio`, `watch`), `build`, `lint`, `inspect`, `verify`, `decompile`) |

## CLI Usage

```bash
# Scaffold a starter deck
presentlib init my-deck

# Live hot-reload SVG Studio (with bounding-box inspector & .pptx export)
presentlib dev my-deck/deck.html

# Compile to native editable .pptx with strict overflow checking
presentlib build my-deck/deck.html -o deck.pptx --strict

# Lint without writing output
presentlib lint my-deck/deck.html --strict

# Print the parsed deck as JSON (add --layout for resolved boxes)
presentlib inspect my-deck/deck.html

# Render ground-truth PDF via LibreOffice (optional)
presentlib verify my-deck/deck.html

# Convert an existing .pptx back to editable HTML + CSS
presentlib decompile deck.pptx -o my-deck-out
```

All flags and the Python and WASM APIs are in [`api-reference.md`](api-reference.md). To change the compiler, see [`extending.md`](extending.md).

## Distribution Targets

### 1. Native Single Binary (Cargo / Homebrew / GitHub Releases)
```bash
cargo build --release -p presentlib-cli
# Binary at: target/release/presentlib
```
Update `packaging/homebrew/presentlib.rb` with release tarball SHA256 hashes to publish via a Homebrew tap.

### 2. Python Wheel (`pip` / `uvx` via Maturin)
```bash
cd crates/presentlib-py
uvx maturin build --release
```

### 3. WebAssembly (browser playground)
```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version "$(python3 scripts/wasm-bindgen-version.py)" --locked
scripts/build-wasm.sh
# Package at: playground/src/wasm/pkg/ (wasm-bindgen --target web), metadata in playground/public/build-info.json
```
The script builds `presentlib-wasm` with the `wasm-release` profile, runs the exact-version `wasm-bindgen` CLI, then `wasm-opt` when binaryen is installed. Published builds must set `PLAYGROUND_DEBUG_HOOKS=0`. Toolchain, size accounting and tests are in [`playground-wasm-build.md`](playground-wasm-build.md).
