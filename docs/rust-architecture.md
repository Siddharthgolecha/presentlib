# presentlib Rust Architecture & Distribution Guide

`presentlib` compiles standard **HTML + CSS + JS** slide decks directly to **native, editable `.pptx` (OOXML)** and fast **exact-layout SVGs** from a single Rust workspace.

## Workspace Crates

| Crate | Purpose |
| :--- | :--- |
| `presentlib-ir` | Typed `Deck`/`Slide`/`Node` IR, raw DOM, units (`pt`/`in`/`cm`/`px`/`%`), themes, CSS AST, transitions/animations |
| `presentlib-script` | Sandboxed QuickJS (`rquickjs`, 32 MB / 500 ms cap), `loadJSON`/`loadCSV`, `p-for`, `p-if`, `{{ expr }}`, `<component>` + `<slot />` |
| `presentlib-parse` | HTML slide parser + CSS parser (optional `script` feature for WASM compatibility) |
| `presentlib-style` | CSS specificity cascade, `:root` `var(...)` expansion, theme tokens, typography inheritance |
| `presentlib-layout` | `taffy` Flexbox/Grid + `cosmic-text` glyph shaping, `autofit`, overflow & bounds linting |
| `presentlib-pptx` | Direct `zip` + `quick-xml` native OOXML `.pptx` emitter (shapes, tables, `c:chartSpace` charts, transitions, animations) |
| `presentlib-svg` | Exact-layout vector SVG renderer with optional bounding-box inspector overlays |
| `presentlib-cli` | Single binary: `dev`, `build`, `lint`, `inspect`, `init`, `verify` |
| `presentlib-py` | PyO3 + `maturin` Python bindings (`presentlib_rs`) for `pip` / `uvx` |
| `presentlib-wasm` | `wasm-bindgen` bindings for browser playgrounds and `npx` |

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

# Render ground-truth PDF via LibreOffice (optional)
presentlib verify my-deck/deck.html
```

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
