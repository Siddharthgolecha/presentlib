# presentlib Rust Architecture & Distribution Guide

`presentlib` compiles standard **HTML + CSS + JS** slide decks directly to **native, editable `.pptx` (OOXML)** and fast **exact-layout SVGs** from a single Rust workspace.

## Workspace Crates

| Crate | Purpose |
| :--- | :--- |
| `presentlib-ir` | Typed `Deck`/`Slide`/`Node` IR, raw DOM, units (`pt`/`in`/`cm`/`px`/`%`), themes, CSS AST, transitions/animations |
| `presentlib-charts` | 14 chart kinds: native `c:chartSpace` XML, embedded `.xlsx` workbook (PowerPoint "Edit Data"), and matching SVG |
| `presentlib-math` | LaTeX compiler: native OMML, SVG, inline Unicode, and equation measuring |
| `presentlib-smartart` | 23 SmartArt layouts: geometry and autofit engine, native OOXML diagram parts, SVG preview |
| `presentlib-script` | Sandboxed QuickJS (`rquickjs`, 32 MB / 500 ms cap), `loadJSON`/`loadCSV`, `p-for`, `p-if`, `{{ expr }}`, `<component>` + `<slot />` |
| `presentlib-parse` | HTML slide parser + CSS parser (optional `script` feature for WASM compatibility) |
| `presentlib-style` | CSS specificity cascade, `:root` `var(...)` expansion, theme tokens, typography inheritance |
| `presentlib-layout` | `taffy` Flexbox/Grid + `cosmic-text` glyph shaping, `autofit`, overflow & bounds linting |
| `presentlib-pptx` | Direct `zip` + `quick-xml` native OOXML `.pptx` emitter (shapes, tables, `c:chartSpace` charts, transitions, animations) |
| `presentlib-svg` | Exact-layout vector SVG renderer with optional bounding-box inspector overlays |
| `presentlib-decompile` | Reads a `.pptx` back into `deck.html`, `styles.css` and assets, with optional round-trip verification |
| `presentlib-cli` | Single binary: `dev`, `build`, `lint`, `inspect`, `init`, `verify`, `decompile` |
| `presentlib-py` | PyO3 + `maturin` Python bindings (`presentlib_rs`) for `pip` / `uvx` |
| `presentlib-wasm` | `wasm-bindgen` bindings for browser playgrounds and `npx` |

## Module Layout

Large crates are split into focused modules; the public API of each crate is re-exported from `lib.rs`.

| Crate | Modules |
| :--- | :--- |
| `presentlib-ir` | `text.rs` (shared text/XML escaping and run helpers), `units.rs` (incl. `EMU_PER_PT`), `theme.rs` (incl. `Color::DEFAULT_*`), `chart.rs`, `smartart.rs`, `document.rs`, `dom.rs`, `css.rs` |
| `presentlib-parse` | `css.rs`; `html/` (`mod.rs` → `parse_deck`; `tokenizer`, `deck`, `includes`, `lower`, `inline`, `table`, `chart`, `smartart`, `util`) |
| `presentlib-style` | `cascade.rs` (`StyleCtx`, `cascade`), `declarations.rs` (per-property-group handlers), `selectors.rs`, `values.rs`, `smartart.rs` |
| `presentlib-layout` | `taffy_style.rs`, `extract.rs`, `measure.rs`, `text.rs`, `image.rs`, `connectors.rs`, `diagnostics.rs` |
| `presentlib-smartart` | `layout/` (`mod.rs`, `types`, `builder`, `text_fit`, one file per layout family), `ooxml.rs`, `svg.rs` |
| `presentlib-pptx` | `emitter`, `package`, `parts`, `slide`, `shapes`, `text`, `drawingml`, `charts`, `smartart`, `animations`, `embedded`, `composites`, `ooxml` |
| `presentlib-svg` | `renderer`, `node`, `shapes`, `text`, `paint`, `connector`, `composites`, `escape` |
| `presentlib-decompile` | `package`, `theme`, `slide` (`SlideScope`), `text`, `table`, `chart`, `smartart`, `animations`, `layout_infer`, `emit` (`EmitCtx`), `verify`, `xml_util` |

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
