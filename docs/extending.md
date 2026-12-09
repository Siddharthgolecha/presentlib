# Extending presentlib

Contributor guide for adding an HTML tag, an HTML attribute or a CSS property. Read [`html-reference.md`](html-reference.md) and [`css-reference.md`](css-reference.md) first, since they describe the current surface.

Line numbers below were checked against the working tree when this page was written. Search for the function name if a line has moved.

## Pipeline

```mermaid
flowchart LR
    A[HTML source] --> B[presentlib-parse]
    B -->|Deck IR| C[presentlib-style]
    C -->|StyledDeck| D[presentlib-layout]
    D -->|LayoutDeck + diagnostics| E[presentlib-pptx]
    D --> F[presentlib-svg]
    E -.->|decompile| G[presentlib-decompile]
    G -->|deck.html + styles.css| A
```

| Stage | Crate | Entry point | Output |
|-------|-------|-------------|--------|
| Parse | [`presentlib-parse`](../crates/presentlib-parse/src/html/mod.rs) | [`parse_deck`](../crates/presentlib-parse/src/html/mod.rs:23) | `Deck` of `Node`s (`presentlib-ir`) |
| Script expansion | [`presentlib-script`](../crates/presentlib-script/src/lib.rs) | `expand_dom_with_stdlib`, called from `parse_deck` | Expanded raw DOM. Only with the `script` feature (on by default; off for WASM). |
| Style | [`presentlib-style`](../crates/presentlib-style/src/lib.rs) | [`style_deck`](../crates/presentlib-style/src/lib.rs:370) | `StyledDeck`: each node plus a `ComputedStyle` |
| Layout | [`presentlib-layout`](../crates/presentlib-layout/src/lib.rs) | [`layout_deck`](../crates/presentlib-layout/src/lib.rs:91) | `LayoutDeck`: rectangles plus `Diagnostic`s |
| PPTX | [`presentlib-pptx`](../crates/presentlib-pptx/src/lib.rs) | [`render_pptx_bytes`](../crates/presentlib-pptx/src/lib.rs:52) | `.pptx` bytes |
| SVG | [`presentlib-svg`](../crates/presentlib-svg/src/lib.rs) | [`render_deck_svgs`](../crates/presentlib-svg/src/lib.rs:33) | One SVG string per slide |
| Decompile | [`presentlib-decompile`](../crates/presentlib-decompile/src/lib.rs) | [`decompile_pptx_bytes`](../crates/presentlib-decompile/src/lib.rs:117) | `deck.html`, `styles.css`, assets |

Shared types live in [`presentlib-ir`](../crates/presentlib-ir/src/lib.rs): `Node` and `NodeKind` ([`document.rs`](../crates/presentlib-ir/src/document.rs:304)), `Diagnostic`, units, themes, SmartArt types and the raw DOM (`RawNode`, `RawElement`).

Helper crates: `presentlib-charts`, `presentlib-math` and `presentlib-smartart` are called by layout and the renderers.

### Cascade order

[`style_node`](../crates/presentlib-style/src/cascade.rs:116) builds each node's style in this order. Later steps override earlier ones.

1. Inherit typography from the parent ([`inherit_from`](../crates/presentlib-style/src/lib.rs:279)). Everything else resets to defaults.
2. Defaults for the node kind ([`apply_kind_defaults`](../crates/presentlib-style/src/declarations.rs:14)).
3. Matching stylesheet rules that are not `!important`, sorted by specificity, then sheet order, then rule order.
4. HTML presentational attributes ([`apply_html_attrs`](../crates/presentlib-style/src/declarations.rs:72)).
5. Inline `style="..."` declarations that are not `!important`.
6. `!important` stylesheet declarations, then `!important` inline declarations.

Every declaration, whatever its source, ends in [`apply_declaration`](../crates/presentlib-style/src/declarations.rs:123).

## Add an HTML tag

### Alias for an existing kind

If the new tag should behave like an existing one, add its name to the matching arm of [`lower_node`](../crates/presentlib-parse/src/html/lower.rs:42). Example: `"box" | "div" | "card" | "section" | "group"` all produce `NodeKind::Box`.

CSS selectors match the `tag` string passed to `build_ir_node`, not the HTML tag. Some arms normalise it: `col` and `column` both become `"column"`, `img` becomes `"image"`, `hr` becomes `"divider"`. Alias arms such as `box`/`div`/`card` keep the written tag name. Choose deliberately, because it decides which CSS selectors match.

Unknown tags already fall back to `Box` (the last arm of `lower_node`), so a new container-like tag works without any change. It is only worth adding to the match if it needs defaults or documentation.

### New kind of element

Touch these places in order. The compiler flags most missing `NodeKind` arms, but not all of them (see the wildcard arms below).

1. **Void tags.** If the element has no closing tag, add it to [`VOID_TAGS`](../crates/presentlib-parse/src/html/tokenizer.rs:7). `<style>`, `<script>`, `<math>`, `<m>` and `<codeblock>` are read as raw text, in the tag-parsing code near [line 199](../crates/presentlib-parse/src/html/tokenizer.rs:199). Change that list only if your tag holds text that must not be parsed as HTML.
2. **IR.** Add a variant to [`NodeKind`](../crates/presentlib-ir/src/document.rs:304). Put any new enum or struct next to it, or in a new module re-exported from [`presentlib-ir/src/lib.rs`](../crates/presentlib-ir/src/lib.rs). If the variant has children, also add it to `Node::children` and `children_mut` ([`document.rs`](../crates/presentlib-ir/src/document.rs:501)).
3. **Parser.** Add an arm to `lower_node`. Read attributes from `el.attrs` (names are lower-cased by the tokenizer). Finish with `build_ir_node(el, tag, kind)` ([line 442](../crates/presentlib-parse/src/html/lower.rs:442)). It copies `id`, `class`, `style`, `animate*` and `group`, and keeps every other attribute in `node.attrs`.
4. **Style defaults.** If the element needs a default `display`, size or colour, add an arm to `apply_kind_defaults`. It ends in `_ => {}`, so the compiler will not tell you if you skip it.
5. **Layout.** Add the new kind to `measure_leaf` in [`presentlib-layout`](../crates/presentlib-layout/src/measure.rs:61) so it gets an intrinsic size. Leaf nodes are measured there. Containers get their children from the style tree in `build_taffy_node` ([line 9](../crates/presentlib-layout/src/taffy_style.rs:9)).
6. **SVG.** Add an arm to the node match in [`presentlib-svg`](../crates/presentlib-svg/src/node.rs:38). Nodes with `display: none` are skipped before this match ([line 33](../crates/presentlib-svg/src/node.rs:33)).
7. **PPTX.** Add an arm to the node match in [`presentlib-pptx-shapes`](../crates/presentlib-pptx-shapes/src/lib.rs:30).
8. **Decompile.** `verify.rs` has an exhaustive `NodeKind` match ([line 177](../crates/presentlib-decompile/src/verify.rs:177)) that collects words for round-trip checks. Add your kind there. To make PPTX files containing the element decompile back to HTML, also add a variant to `ElementPayload` ([`slide.rs`](../crates/presentlib-decompile/src/slide.rs:50)), detect it in the slide reader, and emit it under [`emit/`](../crates/presentlib-decompile/src/emit/node.rs). This step is optional. Skipping it means the element does not survive `presentlib decompile`.
9. **Tests and docs.** See [Tests](#tests) and the [checklist](#checklist).

### New attribute on an existing tag

- **Affects only that element's data.** Read it in that tag's `lower_node` arm and store it in the `NodeKind` variant, as `table` does with `zebra` and `col-widths`. Then consume it in layout, SVG, PPTX and, if the data round-trips, decompile.
- **Is a presentational shortcut for a CSS property** (like `gap` or `bg`). Add a case to [`apply_html_attrs`](../crates/presentlib-style/src/declarations.rs:72) that calls `apply_declaration` with the CSS name. No parser change is needed, because every attribute that `build_ir_node` does not strip reaches `node.attrs`. `apply_html_attrs` matches attribute names only, so the same name works on every element.

## Add a CSS property

The CSS parser keeps any `name: value` pair, so it needs no change. [`apply_declaration`](../crates/presentlib-style/src/declarations.rs:123) tries one handler per property group (`apply_layout_declaration`, `apply_box_model_declaration`, `apply_decoration_declaration`, `apply_text_declaration`, `apply_smartart_declaration`). Each returns `true` when it owns the name. A property that no handler claims is dropped silently. Follow these steps.

1. **Field.** Add it to [`ComputedStyle`](../crates/presentlib-style/src/lib.rs:132).
2. **Both constructors.** Initialise it in `root_default` ([line 222](../crates/presentlib-style/src/lib.rs:222)) and `inherit_from` ([line 279](../crates/presentlib-style/src/lib.rs:279)). The struct has no `Default`, so the compiler enforces this. In `inherit_from`:
   - For a non-inherited property, use the same default as `root_default`.
   - For an inherited property, copy it from `parent`. Today only the typography group (`color`, `font-*`, `line-height`, `text-align`, `vertical-align`, `letter-spacing`, `text-transform`, `text-decoration`) inherits.
3. **Parsing.** Add an arm to the handler for the property's group, or chain a new group handler in `apply_declaration`. Use `parse_pt`, `parse_length`, the colour helpers or `parse_align` and similar, so units and theme tokens work like they do for other properties. Leave the field unchanged when the value does not parse, which matches the existing arms.
4. **Shorthand or alias.** The existing arms accept vendor-style aliases, for example `smartart-style`, `-presentlib-smartart-style` and `smartart-quick-style` ([line 572](../crates/presentlib-style/src/declarations.rs:572)). Add aliases only when they help authors.
5. **HTML attribute alias.** Optional. See `apply_html_attrs` above.
6. **Consumers.** A property has no effect until something reads it:
   - **Layout:** `to_taffy_style` in [`presentlib-layout`](../crates/presentlib-layout/src/taffy_style.rs:48) maps box-model and flex properties to Taffy.
   - **PPTX:** fills, borders, shadow and rotation are written in [`presentlib-pptx-core`](../crates/presentlib-pptx-core/src/drawingml.rs:24) (`xfrm_xml` handles rotation, `effect_xml` handles box shadow at [line 135](../crates/presentlib-pptx-core/src/drawingml.rs:135)).
   - **SVG:** [`presentlib-svg`](../crates/presentlib-svg/src/node.rs:33) (for example `display` and `opacity`).
   - **Decompile:** if the property can be read back from a PPTX, emit it in `format_element_style_css` ([`emit/css.rs`](../crates/presentlib-decompile/src/emit/css.rs:91)).
7. **Docs and tests.** See below.

> **Warning:** A property has no effect until a consumer reads it. If you add a field but only some renderers use it, document it as partly supported. `z-index` is a complete example: it is parsed into `ComputedStyle.z_index`, and the PPTX and SVG renderers both sort siblings by it.

### Selectors and pseudo-classes

Selector parsing is in [`presentlib-parse/src/css.rs`](../crates/presentlib-parse/src/css.rs). Matching is in `matches_compound` ([`style/selectors.rs`](../crates/presentlib-style/src/selectors.rs:82)). To add a pseudo-class, add a variant to `PseudoClass` ([`ir/css.rs`](../crates/presentlib-ir/src/css.rs:29)), parse it in `css.rs`, and add a match arm. Today `:root`, `:first-child`, `:last-child` and `:nth-child(n)` exist. `:root` inside a compound selector never matches an element, and is used only to collect custom properties.

## Worked example: SmartArt

SmartArt touched every stage, so it is a good template. Look at the files below in this order.

| Stage | Where | What it does |
|-------|-------|--------------|
| IR types | [`ir/smartart.rs`](../crates/presentlib-ir/src/smartart.rs) | `SmartArtKind` (with `parse` and `from_ooxml_uri`), `SmartArtDirection`, `SmartArtQuickStyle`, `SmartArtColorScheme`, `SmartArtRole`, `SmartArtItem`, `SmartArtSpec` |
| IR node | [`ir/document.rs`](../crates/presentlib-ir/src/document.rs:380) | `NodeKind::SmartArt(SmartArtSpec)` |
| Parse | [`parse/html/lower.rs`](../crates/presentlib-parse/src/html/lower.rs:66), [`parse/html/smartart.rs`](../crates/presentlib-parse/src/html/smartart.rs) | `<smartart>` element, plus the `smartart="..."` attribute on any element; `parse_smartart_spec` reads the attributes |
| Style | [`style/cascade.rs`](../crates/presentlib-style/src/cascade.rs:155), [`style/smartart.rs`](../crates/presentlib-style/src/smartart.rs) | Three `ComputedStyle` fields (`smartart`, `smartart_style`, `smartart_colors`) with aliases at [`declarations.rs:572`](../crates/presentlib-style/src/declarations.rs:572); lowers `smartart: <kind>` rules into a `SmartArtSpec` |
| Layout | [`layout/measure.rs`](../crates/presentlib-layout/src/measure.rs:183), [`layout/extract.rs`](../crates/presentlib-layout/src/extract.rs:175) | Intrinsic size from `default_height_pt`, and lint diagnostics from `presentlib_smartart::compute_layout` |
| Engine | [`presentlib-smartart`](../crates/presentlib-smartart/src/lib.rs) | Shared geometry (`layout/`), native OOXML parts (`ooxml/`), and SVG preview (`svg.rs`) |
| PPTX | [`pptx-shapes/lib.rs`](../crates/presentlib-pptx-shapes/src/lib.rs:103), [`pptx-shapes/smartart.rs`](../crates/presentlib-pptx-shapes/src/smartart.rs) | Builds the diagram parts and embeds the graphic frame |
| SVG | [`svg/node.rs`](../crates/presentlib-svg/src/node.rs:233) | `render_smartart_svg` |
| Decompile | [`decompile/smartart.rs`](../crates/presentlib-decompile/src/smartart.rs), [`slide.rs`](../crates/presentlib-decompile/src/slide.rs:727), [`emit/smartart.rs`](../crates/presentlib-decompile/src/emit/smartart.rs:11), [`verify.rs`](../crates/presentlib-decompile/src/verify.rs:241) | Reads `dataN.xml` back into a spec, emits `<smartart>`, and counts words for verification |
| Tests | [`pptx/lib.rs`](../crates/presentlib-pptx/src/lib.rs:139), [`decompile/lib.rs`](../crates/presentlib-decompile/src/lib.rs:222), [`smartart/lib.rs`](../crates/presentlib-smartart/src/lib.rs:156) | Tag, attribute and CSS forms emit native parts; round trip; lint |
| Docs | [`html-reference.md`](html-reference.md#smartart), [`css-reference.md`](css-reference.md#smartart-properties), [`examples/smartart_gallery.html`](../examples/smartart_gallery.html) | |

## Diagnostics

`presentlib lint` and `build --strict` fail on any [`Diagnostic`](../crates/presentlib-ir/src/document.rs:23): `{ level: Warning | Error, slide, node_id, span, message }`. Only the layout crate creates them, in [`extract_layout_node`](../crates/presentlib-layout/src/extract.rs:49). It currently reports:

- an element outside the slide bounds (1pt tolerance);
- text overflowing its box vertically (2.5pt tolerance, skipped when `autofit` is set);
- SmartArt layout problems, forwarded from `presentlib_smartart::compute_layout`.

To add a check, push a `Diagnostic` in `extract_layout_node` using `slide_idx + 1`, `styled.node.id` and `styled.node.span`, so the CLI can point at the element. The CLI prints diagnostics with `print_diagnostics` ([`pipeline.rs`](../crates/presentlib-cli/src/pipeline.rs:36)). With `--strict`, any diagnostic, warning or error, gives exit code 1.

The parser has no diagnostics channel. A problem it can only see while parsing (for example an unknown attribute value) is silently defaulted, as the many `_ =>` arms in `lower_node` show. To report such a problem, carry it through the IR to layout.

## Tests

Rust tests are inline `#[cfg(test)]` modules, plus golden/pipeline integration tests in `presentlib-cli/tests/golden.rs`.

| Crate | Where to add a test |
|-------|---------------------|
| `presentlib-parse` | `html/mod.rs` and `css.rs` test modules. Parse a snippet and assert on the `Deck`. |
| `presentlib-style` | `style/lib.rs` test module. Style a parsed deck and assert on `ComputedStyle`. |
| `presentlib-layout` | `layout/lib.rs` test module, including diagnostics. |
| `presentlib-pptx` | `pptx/lib.rs` test module. Render a snippet and check the XML parts. |
| `presentlib-cli` | `commands/dev.rs` unit tests and `tests/golden.rs` pipeline, determinism, and golden manifest tests. |
| `presentlib-svg`, `presentlib-decompile`, `presentlib-smartart`, `presentlib-script`, `presentlib-charts`, `presentlib-math`, `presentlib-ir` | Their own `lib.rs` or module test blocks. |

Run:

```bash
cargo test --workspace                          # everything
cargo test -p presentlib-pptx smartart          # one crate, filtered by name
cargo test -p presentlib-parse --no-default-features   # parser without the script feature, as WASM builds it
cargo check -p presentlib-wasm                  # WASM crate still compiles
```

If you add script behaviour, check that the parse crate still builds without the `script` feature, because the WASM crate depends on it that way (see [`api-reference.md`](api-reference.md)).

## Checklist

- [ ] Parse: tag or attribute handled in [`html/`](../crates/presentlib-parse/src/html). New void or raw-text tags added to the lists.
- [ ] IR: new `NodeKind` variant or field, and `children`/`children_mut` updated if it has children.
- [ ] Style: `apply_kind_defaults`, `apply_html_attrs` and `apply_declaration` as needed. `ComputedStyle` field set in both constructors.
- [ ] Layout: measure arm for a new kind, and `to_taffy_style` for a layout property.
- [ ] SVG and PPTX: both renderers handle it, or the gap is documented.
- [ ] Decompile: `verify.rs` arm, and reader and emitter if the feature should round-trip.
- [ ] Diagnostics: a lint if misuse would otherwise be silent.
- [ ] Tests: at least one in the crate that owns the change, plus one end-to-end test in `presentlib-pptx` if the output changes.
- [ ] `cargo test --workspace` and `cargo check -p presentlib-wasm` pass.
- [ ] Docs: update [`html-reference.md`](html-reference.md) or [`css-reference.md`](css-reference.md), [`llms.txt`](llms.txt) and, for new CLI or API surface, [`api-reference.md`](api-reference.md). Add an example to [`examples/`](../examples) if the feature is user-visible.
