# Rust API

The generated Rust API reference (`cargo doc`) for the workspace is published next to this book. Each link below opens the rustdoc page for a public crate. The internal crates `presentlib-xml`, `presentlib-pptx-core` and `presentlib-pptx-shapes` are built into the same output and reachable from the sidebar, but they are not listed here because `presentlib-pptx` is the public PPTX API (see [Layering](rust-architecture.md#layering)). For what each crate does and how they connect, see [Rust Architecture](rust-architecture.md) and [Extending presentlib](extending.md).

Browse all crates at [`api/`](api/presentlib_ir/index.html) using the sidebar, or search with the box at the top of any rustdoc page.

## Compiler pipeline

A deck flows through these crates in order.

| Stage | Crate | Rustdoc | Key entry point |
| :--- | :--- | :--- | :--- |
| Script expansion | `presentlib-script` | [`presentlib_script`](api/presentlib_script/index.html) | `expand_dom_with_stdlib` |
| Parse | `presentlib-parse` | [`presentlib_parse`](api/presentlib_parse/index.html) | `parse_deck` |
| Style | `presentlib-style` | [`presentlib_style`](api/presentlib_style/index.html) | `style_deck` |
| Layout | `presentlib-layout` | [`presentlib_layout`](api/presentlib_layout/index.html) | `layout_deck` |
| PPTX output | `presentlib-pptx` | [`presentlib_pptx`](api/presentlib_pptx/index.html) | `render_pptx_bytes` |
| SVG output | `presentlib-svg` | [`presentlib_svg`](api/presentlib_svg/index.html) | `render_deck_svgs` |
| Decompile | `presentlib-decompile` | [`presentlib_decompile`](api/presentlib_decompile/index.html) | `decompile_pptx_bytes` |

## Shared types and engines

| Crate | Rustdoc | Purpose |
| :--- | :--- | :--- |
| `presentlib-ir` | [`presentlib_ir`](api/presentlib_ir/index.html) | `Deck`, `Slide` and `Node` IR, raw DOM, units, themes, CSS AST, `Diagnostic` |
| `presentlib-charts` | [`presentlib_charts`](api/presentlib_charts/index.html) | 14 chart kinds plus combo charts: native chart XML, embedded workbook, SVG |
| `presentlib-math` | [`presentlib_math`](api/presentlib_math/index.html) | LaTeX to OMML, SVG and Unicode |
| `presentlib-smartart` | [`presentlib_smartart`](api/presentlib_smartart/index.html) | 23 SmartArt layouts: geometry, OOXML parts, SVG preview |
| `presentlib-diagram` | [`presentlib_diagram`](api/presentlib_diagram/index.html) | Mermaid flowchart and sequence diagrams as positioned native shapes (`compile_diagram`) |

## Front ends and bindings

| Crate | Rustdoc | Purpose |
| :--- | :--- | :--- |
| `presentlib-cli` | [`presentlib`](api/presentlib/index.html) | The `presentlib` command line binary. See the [API Reference](api-reference.md) for flags. |
| `presentlib-py` | [`presentlib_rs`](api/presentlib_rs/index.html) | PyO3 Python bindings, library name `presentlib_rs` |
| `presentlib-wasm` | [`presentlib_wasm`](api/presentlib_wasm/index.html) | `wasm-bindgen` bindings for browsers |

## Building the reference locally

```bash
cargo doc --workspace --no-deps --open
```

Rustdoc output goes to `target/doc/`. In the published site it is copied to `api/` inside each version of the book, so the links above only resolve there.
