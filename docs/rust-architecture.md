# presentlib Rust Architecture & Distribution Guide

`presentlib` compiles standard **HTML + CSS + JS** slide decks directly to **native, editable `.pptx` (OOXML)** and fast **exact-layout SVGs** from a single Rust workspace.

## Workspace Crates

| Crate | Purpose |
| :--- | :--- |
| `presentlib-ir` | Typed `Deck`/`Slide`/`Node` IR, raw DOM, units (`pt`/`in`/`cm`/`px`/`%`), themes, CSS AST, transitions/animations |
| `presentlib-charts` | 14 chart kinds + combo charts, secondary Y-axis & trendlines: native `c:chartSpace` XML, embedded `.xlsx` workbook (PowerPoint "Edit Data"), and matching SVG |
| `presentlib-math` | LaTeX compiler: native OMML, SVG, inline Unicode, and equation measuring |
| `presentlib-diagram` | Pure-Rust Mermaid subset (flowchart, sequence): parser, layered layout, native shape/connector elements |
| `presentlib-smartart` | 23 SmartArt layouts: geometry and autofit engine, native OOXML diagram parts, SVG preview |
| `presentlib-script` | Sandboxed QuickJS (`rquickjs`, 32 MB / 500 ms cap), `loadJSON`/`loadCSV`, `p-for`, `p-if`, `{{ expr }}`, `<component>` + `<slot />` |
| `presentlib-parse` | HTML slide parser + CSS parser (optional `script` feature for WASM compatibility) |
| `presentlib-style` | CSS specificity cascade, `:root` `var(...)` expansion, theme tokens, typography inheritance |
| `presentlib-layout` | `taffy` Flexbox/Grid + `cosmic-text` glyph shaping, `autofit`, overflow & bounds linting |
| `presentlib-xml` | Small `quick-xml`-backed element builder (`El`) shared by every OOXML writer; escaping lives here |
| `presentlib-charts` | `lib.rs` (`resolve_palette`, `series_color`), `math.rs` (axis scaling, trendline fitting), `ooxml.rs`, `svg/` (`mod.rs` → `render_chart_svg`; `common` (`Frame`, grid, trendlines), one file per renderer: `columns`, `bars`, `line_area`, `combo`, `radial`, `radar`, `xy`) |
| `presentlib-pptx-core` | `SlideEmitter` state plus shared DrawingML and package-part helpers |
| `presentlib-pptx-text` | Text bodies, runs, math runs and paragraph properties |
| `presentlib-pptx-shapes` | Node emitters: shapes, tables, charts, SmartArt and embedded media |
| `presentlib-pptx` | Facade: `render_pptx_bytes`, slide assembly, package zip, transitions and animations |
| `presentlib-svg` | Exact-layout vector SVG renderer with optional bounding-box inspector overlays |
| `presentlib-decompile` | Reads a `.pptx` back into `deck.html`, `styles.css` and assets, with optional round-trip verification |
| `presentlib-cli` | Single binary: `dev`, `build`, `lint`, `inspect`, `init`, `verify`, `decompile` |
| `presentlib-py` | PyO3 + `maturin` Python bindings (`presentlib_rs`) for `pip` / `uvx` |
| `presentlib-wasm` | `wasm-bindgen` bindings for browser playgrounds and `npx` |

## Module Layout

Large crates are split into focused modules; the public API of each crate is re-exported from `lib.rs`.

| Crate | Modules |
| :--- | :--- |
| `presentlib-ir` | `text.rs` (shared XML escaping, `base64_encode` and run helpers), `highlight.rs` (zero-dep syntax tokenizer & palettes), `icons.rs` (Lucide icon registry), `template.rs` (`.pptx`/`.potx` template loader), `units.rs` (incl. `EMU_PER_PT`), `theme.rs` (incl. `Color::DEFAULT_*`), `chart.rs`, `smartart.rs`, `document.rs`, `dom.rs`, `css.rs` |
| `presentlib-parse` | `css.rs`; `html/` (`mod.rs` → `parse_deck`; `tokenizer`, `deck`, `includes`, `lower`, `inline`, `table`, `chart`, `smartart`, `util`) |
| `presentlib-style` | `cascade.rs` (`StyleCtx`, `cascade`), `declarations/` (`mod.rs` dispatcher; `layout`, `box_model`, `decoration`, `background`, `border`, `text`, `smartart`, `grid`, `kind`, `attrs`), `selectors.rs`, `values.rs`, `smartart.rs` |
| `presentlib-layout` | `taffy_style.rs`, `extract.rs`, `measure.rs`, `text.rs` (private; `TextConstraints`), `image.rs`, `connectors.rs`, `diagnostics.rs`. Entry points: `layout_deck` and `layout_deck_with(styled, LayoutOptions { base_dir, font_system })` |
| `presentlib-smartart` | `layout/` (`mod.rs`, `types`, `builder`, `text_fit`, one file per layout family), `ooxml/` (`mod`, `data`, `definitions`, `drawing`), `svg.rs`. `layout`, `ooxml` and `svg` are private modules |
| `presentlib-pptx-core` | `lib.rs` (`SlideEmitter`), `drawingml`, `parts`, `template` |
| `presentlib-pptx-text` | `lib.rs` (`build_run_xml`, `build_tx_body`, `build_notes_tx_body`, `RunStyle`) |
| `presentlib-pptx-shapes` | `lib.rs` (`emit_node`), `shapes`, `codeblock`, `table`, `embedded`, `charts`, `smartart`, `svg_png` (SVG/poster PNG fallbacks) |
| `presentlib-diagram` | `flowchart`, `sequence` (`SequenceLayout`), `layout` (layering, placement, `FitTransform`, emit phases); entry point `compile_diagram` |
| `presentlib-pptx` | `slide` (`emit_tree`), `package`, `animations`, `ooxml` |
| `presentlib-math` | `parser`, `omml`, `svg/` (`measure`, `render`, `inline`). Modules are private; use the functions re-exported from `lib.rs` |
| `presentlib-svg` | `renderer`, `node`, `shapes`, `text`, `paint`, `connector`, `composites`, `escape` |
| `presentlib-decompile` | `package`, `theme`, `slide/` (`mod.rs` → `parse_slide`; `types`, `scope` (`SlideScope`), `transform`, `tree`, `sp`, `group`, `pic`, `connector`, `frame`, `style`, `notes`), `text`, `table`, `chart`, `smartart`, `animations`, `layout_infer`, `emit/` (`EmitCtx`; `node`, `leaf`, `rich_text`, `table`, `chart`, `smartart`, `css`, `styles`, `format`, `deck`), `verify`, `xml_util` |
| `presentlib-xml` | `lib.rs` only: the `El` element builder |
| `presentlib-cli` | `main.rs` (argument parsing and dispatch), `pipeline.rs` (shared parse → style → layout steps and `print_diagnostics`), `commands/` (one module per command: `init`, `dev`, `build`, `lint`, `inspect`, `verify`, `decompile`) |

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

### 3. WebAssembly (`npx` / Browser via wasm-pack)
```bash
cd crates/presentlib-wasm
wasm-pack build --target bundler --release
```
