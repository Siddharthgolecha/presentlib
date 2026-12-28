# Extending presentlib

Contributor guide for adding an HTML tag, an HTML attribute or a CSS property. Read [`html-reference.md`](html-reference.md) and [`css-reference.md`](css-reference.md) first, since they describe the current surface.

Links point at files, not lines, so they survive edits. Search the file for the function name.

## Pipeline

```mermaid
flowchart LR
    A[HTML source] --> B[presentlib-parse]
    B <-->|script feature| S[presentlib-script]
    B -->|Deck IR| C[presentlib-style]
    C -->|StyledDeck| D[presentlib-layout]
    D -->|LayoutDeck + diagnostics| E[presentlib-pptx]
    D --> F[presentlib-svg]
    E -.->|decompile| G[presentlib-decompile]
    G -->|deck.html + styles.css| A
```

| Stage | Crate | Entry point | Output |
|-------|-------|-------------|--------|
| Parse | [`presentlib-parse`](../crates/presentlib-parse/src/html/mod.rs) | [`parse_deck`](../crates/presentlib-parse/src/html/mod.rs) | `Deck` of `Node`s (`presentlib-ir`) |
| Script expansion | [`presentlib-script`](../crates/presentlib-script/src/lib.rs) | `expand_dom_with_stdlib`, called from `parse_deck` | Expanded raw DOM. Only with the `script` feature (on by default; off for WASM). |
| Style | [`presentlib-style`](../crates/presentlib-style/src/lib.rs) | [`style_deck`](../crates/presentlib-style/src/deck.rs) | `StyledDeck`: each node plus a `ComputedStyle` |
| Layout | [`presentlib-layout`](../crates/presentlib-layout/src/lib.rs) | [`layout_deck`](../crates/presentlib-layout/src/lib.rs) | `LayoutDeck`: rectangles plus `Diagnostic`s |
| PPTX | [`presentlib-pptx`](../crates/presentlib-pptx/src/lib.rs) | [`render_pptx_bytes`](../crates/presentlib-pptx/src/lib.rs) | `.pptx` bytes |
| SVG | [`presentlib-svg`](../crates/presentlib-svg/src/lib.rs) | [`render_deck_svgs`](../crates/presentlib-svg/src/lib.rs) | One SVG string per slide |
| Decompile | [`presentlib-decompile`](../crates/presentlib-decompile/src/lib.rs) | [`decompile_pptx_bytes`](../crates/presentlib-decompile/src/lib.rs) | `deck.html`, `styles.css`, assets |

Shared types live in [`presentlib-ir`](../crates/presentlib-ir/src/lib.rs): `Node` and `NodeKind` ([`document.rs`](../crates/presentlib-ir/src/document.rs)), `Diagnostic`, units, themes, SmartArt types and the raw DOM (`RawNode`, `RawElement`).

Helper crates: `presentlib-charts`, `presentlib-math`, `presentlib-smartart` and `presentlib-diagram` are called by layout and the renderers. `presentlib-xml` holds the element builder shared by the OOXML writers.

### Where a change goes

Use this to find the crate for a change. Each branch ends at the section of this page with the steps.

```mermaid
flowchart TD
    Q{What are you adding?}
    Q -->|Tag that behaves like an existing one| A[lower_node arm in presentlib-parse]
    Q -->|New kind of element| N[NodeKind in presentlib-ir]
    Q -->|Attribute for one element| B[lower_node arm and NodeKind field]
    Q -->|Attribute that is a CSS shortcut| H[apply_html_attrs in presentlib-style]
    Q -->|CSS property| C[ComputedStyle and apply_declaration in presentlib-style]
    N --> P[lower_node in presentlib-parse]
    P --> K[apply_kind_defaults in presentlib-style]
    K --> L[measure_leaf in presentlib-layout]
    L --> R[presentlib-svg node match and presentlib-pptx-shapes emit_node]
    R --> D[verify.rs in presentlib-decompile]
    C --> U[Consumers: layout, pptx-core, svg, decompile]
```

Details: [alias](#alias-for-an-existing-kind), [new kind](#new-kind-of-element), [attribute](#new-attribute-on-an-existing-tag) and [CSS property](#add-a-css-property).

### Cascade order

[`style_node`](../crates/presentlib-style/src/cascade.rs) builds each node's style in this order. Later steps override earlier ones.

1. Inherit typography from the parent ([`inherit_from`](../crates/presentlib-style/src/computed.rs)). Everything else resets to defaults.
2. Defaults for the node kind ([`apply_kind_defaults`](../crates/presentlib-style/src/declarations/kind.rs)).
3. Matching stylesheet rules that are not `!important`, sorted by specificity, then sheet order, then rule order.
4. HTML presentational attributes ([`apply_html_attrs`](../crates/presentlib-style/src/declarations/attrs.rs)).
5. Inline `style="..."` declarations that are not `!important`.
6. `!important` stylesheet declarations, then `!important` inline declarations.

Every declaration, whatever its source, ends in [`apply_declaration`](../crates/presentlib-style/src/declarations/mod.rs).

## Add an HTML tag

### Alias for an existing kind

If the new tag should behave like an existing one, add its name to the matching arm of [`lower_node`](../crates/presentlib-parse/src/html/lower/mod.rs). Example: `"box" | "div" | "card" | "section" | "group"` all produce `NodeKind::Box`.

CSS selectors match the `tag` string passed to `build_ir_node`, not the HTML tag. Some arms normalise it: `col` and `column` both become `"column"`, `img` becomes `"image"`, `hr` becomes `"divider"`. Alias arms such as `box`/`div`/`card` keep the written tag name. Choose deliberately, because it decides which CSS selectors match.

Unknown tags already fall back to `Box` (the last arm of `lower_node`), so a new container-like tag works without any change. It is only worth adding to the match if it needs defaults or documentation.

### New kind of element

Touch these places in order. The compiler flags most missing `NodeKind` arms, but not all of them (see the wildcard arms below).

1. **Void tags.** If the element has no closing tag, add it to [`VOID_TAGS`](../crates/presentlib-parse/src/html/tokenizer.rs). `<style>`, `<script>`, `<math>`, `<m>`, `<codeblock>`, `<svg>` and `<diagram>` are read as raw text, in the tag-parsing code of the [same file](../crates/presentlib-parse/src/html/tokenizer.rs). Change that list only if your tag holds text that must not be parsed as HTML.
2. **IR.** Add a variant to [`NodeKind`](../crates/presentlib-ir/src/document.rs). Put any new enum or struct next to it, or in a new module re-exported from [`presentlib-ir/src/lib.rs`](../crates/presentlib-ir/src/lib.rs). If the variant has children, also add it to `Node::children` and `children_mut` ([`document.rs`](../crates/presentlib-ir/src/document.rs)).
3. **Parser.** Add an arm to `lower_node`. Read attributes from `el.attrs` (names are lower-cased by the tokenizer). Finish with `build_ir_node(el, tag, kind)` (also in [`lower.rs`](../crates/presentlib-parse/src/html/lower/mod.rs)). It copies `id`, `class`, `style`, `animate*` and `group`, and keeps every other attribute in `node.attrs`.
4. **Style defaults.** If the element needs a default `display`, size or colour, add an arm to `apply_kind_defaults`. It ends in `_ => {}`, so the compiler will not tell you if you skip it.
5. **Layout.** Add the new kind to `measure_leaf` in [`presentlib-layout`](../crates/presentlib-layout/src/measure.rs) so it gets an intrinsic size. Leaf nodes are measured there. Containers get their children from the style tree in `build_taffy_node` ([`taffy_style.rs`](../crates/presentlib-layout/src/taffy_style.rs)).
6. **SVG.** Add an arm to the node match in [`presentlib-svg`](../crates/presentlib-svg/src/node.rs). Nodes with `display: none` are skipped before this match.
7. **PPTX.** Add an arm to the node match in [`presentlib-pptx-shapes`](../crates/presentlib-pptx-shapes/src/lib.rs).
8. **Decompile.** [`verify.rs`](../crates/presentlib-decompile/src/verify.rs) has an exhaustive `NodeKind` match that collects words for round-trip checks. Add your kind there. To make PPTX files containing the element decompile back to HTML, also add a variant to `ElementPayload` ([`slide/types.rs`](../crates/presentlib-decompile/src/slide/types.rs)), detect it in the slide reader (see [`slide/frame.rs`](../crates/presentlib-decompile/src/slide/frame.rs) for how SmartArt is detected), and emit it under [`emit/`](../crates/presentlib-decompile/src/emit/node.rs). This step is optional. Skipping it means the element does not survive `presentlib decompile`.
9. **Tests and docs.** See [Tests](#tests) and the [checklist](#checklist).

### New attribute on an existing tag

- **Affects only that element's data.** Read it in that tag's `lower_node` arm and store it in the `NodeKind` variant, as `table` does with `zebra` and `col-widths`. Then consume it in layout, SVG, PPTX and, if the data round-trips, decompile.
- **Is a presentational shortcut for a CSS property** (like `gap` or `bg`). Add a case to [`apply_html_attrs`](../crates/presentlib-style/src/declarations/attrs.rs) that calls `apply_declaration` with the CSS name. No parser change is needed, because every attribute that `build_ir_node` does not strip reaches `node.attrs`. `apply_html_attrs` matches attribute names only, so the same name works on every element.

## Add a CSS property

The CSS parser keeps any `name: value` pair, so it needs no change. [`apply_declaration`](../crates/presentlib-style/src/declarations/mod.rs) tries one handler per property group (`apply_layout_declaration`, `apply_box_model_declaration`, `apply_decoration_declaration`, `apply_text_declaration`, `apply_smartart_declaration`). Each returns `true` when it owns the name, and each lives in its own file under [`declarations/`](../crates/presentlib-style/src/declarations). The decoration group lives in `decoration.rs`, with related `background.rs` and `border.rs` modules beside it. A property that no handler claims is dropped silently. Follow these steps.

1. **Field.** Add it to [`ComputedStyle`](../crates/presentlib-style/src/computed.rs).
2. **Both constructors.** Initialise it in `root_default` and `inherit_from` (both in [`style/computed.rs`](../crates/presentlib-style/src/computed.rs)). The struct has no `Default`, so the compiler enforces this. In `inherit_from`:
   - For a non-inherited property, use the same default as `root_default`.
   - For an inherited property, copy it from `parent`. Today only the typography group (`color`, `font-*`, `line-height`, `text-align`, `vertical-align`, `letter-spacing`, `text-transform`, `text-decoration`) inherits.
3. **Parsing.** Add an arm to the handler for the property's group, or chain a new group handler in `apply_declaration`. Use `parse_pt`, `parse_length`, the colour helpers or `parse_align` and similar, so units and theme tokens work like they do for other properties. Leave the field unchanged when the value does not parse, which matches the existing arms.
4. **Shorthand or alias.** The existing arms accept vendor-style aliases, for example `smartart-style`, `-presentlib-smartart-style` and `smartart-quick-style` ([`declarations/smartart.rs`](../crates/presentlib-style/src/declarations/smartart.rs)). Add aliases only when they help authors.
5. **HTML attribute alias.** Optional. See `apply_html_attrs` above.
6. **Consumers.** A property has no effect until something reads it:
   - **Layout:** `to_taffy_style` in [`presentlib-layout`](../crates/presentlib-layout/src/taffy_style.rs) maps box-model and flex properties to Taffy.
   - **PPTX:** fills, borders, shadow and rotation are written in [`presentlib-pptx-core`](../crates/presentlib-pptx-core/src/drawingml.rs) (`xfrm_xml` handles rotation, `effect_xml` handles box shadow).
   - **SVG:** [`presentlib-svg`](../crates/presentlib-svg/src/node.rs) (for example `display` and `opacity`).
   - **Decompile:** if the property can be read back from a PPTX, emit it in `format_element_style_css` ([`emit/css.rs`](../crates/presentlib-decompile/src/emit/css.rs)).
7. **Docs and tests.** See below.

> **Warning:** A property has no effect until a consumer reads it. If you add a field but only some renderers use it, document it as partly supported. `z-index` is a complete example: it is parsed into `ComputedStyle.z_index`, and the PPTX and SVG renderers both sort siblings by it.

### Selectors and pseudo-classes

Selector parsing is in [`presentlib-parse/src/css.rs`](../crates/presentlib-parse/src/css.rs). Matching is in `matches_compound` ([`style/selectors.rs`](../crates/presentlib-style/src/selectors.rs)). To add a pseudo-class, add a variant to `PseudoClass` ([`ir/css.rs`](../crates/presentlib-ir/src/css.rs)), parse it in `css.rs`, and add a match arm. Today `:root`, `:first-child`, `:last-child` and `:nth-child(n)` exist. `:root` inside a compound selector never matches an element, and is used only to collect custom properties.

## Worked example: SmartArt

SmartArt touched every stage, so it is a good template. Look at the files below in this order.

| Stage | Where | What it does |
|-------|-------|--------------|
| IR types | [`ir/smartart.rs`](../crates/presentlib-ir/src/smartart.rs) | `SmartArtKind` (with `parse` and `from_ooxml_uri`), `SmartArtDirection`, `SmartArtQuickStyle`, `SmartArtColorScheme`, `SmartArtRole`, `SmartArtItem`, `SmartArtSpec` |
| IR node | [`ir/document.rs`](../crates/presentlib-ir/src/document.rs) | `NodeKind::SmartArt(SmartArtSpec)` |
| Parse | [`parse/html/lower/mod.rs`](../crates/presentlib-parse/src/html/lower/mod.rs), [`parse/html/smartart.rs`](../crates/presentlib-parse/src/html/smartart.rs) | `<smartart>` element, plus the `smartart="..."` attribute on any element; `parse_smartart_spec` reads the attributes |
| Style | [`style/cascade.rs`](../crates/presentlib-style/src/cascade.rs), [`style/smartart.rs`](../crates/presentlib-style/src/smartart.rs) | Three `ComputedStyle` fields (`smartart`, `smartart_style`, `smartart_colors`) with aliases in [`declarations/smartart.rs`](../crates/presentlib-style/src/declarations/smartart.rs); lowers `smartart: <kind>` rules into a `SmartArtSpec` |
| Layout | [`layout/measure.rs`](../crates/presentlib-layout/src/measure.rs), [`layout/extract/checks.rs`](../crates/presentlib-layout/src/extract/checks.rs) | Intrinsic size from `default_height_pt`, and lint diagnostics from `presentlib_smartart::compute_layout` |
| Engine | [`presentlib-smartart`](../crates/presentlib-smartart/src/lib.rs) | Shared geometry (`layout/`), native OOXML parts (`ooxml/`), and SVG preview (`svg.rs`) |
| PPTX | [`pptx-shapes/lib.rs`](../crates/presentlib-pptx-shapes/src/lib.rs), [`pptx-shapes/smartart.rs`](../crates/presentlib-pptx-shapes/src/smartart.rs) | Builds the diagram parts and embeds the graphic frame |
| SVG | [`svg/node.rs`](../crates/presentlib-svg/src/node.rs) | `render_smartart_svg_with_params` |
| Decompile | [`decompile/smartart.rs`](../crates/presentlib-decompile/src/smartart.rs), [`slide/frame.rs`](../crates/presentlib-decompile/src/slide/frame.rs), [`emit/smartart.rs`](../crates/presentlib-decompile/src/emit/smartart.rs), [`verify.rs`](../crates/presentlib-decompile/src/verify.rs) | Reads `dataN.xml` back into a spec, emits `<smartart>`, and counts words for verification |
| Tests | [`pptx/tests/mod.rs`](../crates/presentlib-pptx/src/tests/mod.rs) (`emits_native_smartart_from_tag_attr_and_css`), [`decompile/lib.rs`](../crates/presentlib-decompile/src/lib.rs) (`test_roundtrip_smartart`), [`smartart/lib.rs`](../crates/presentlib-smartart/src/lib.rs) | Tag, attribute and CSS forms emit native parts; round trip; lint |
| Docs | [`html-reference.md`](html-reference.md#smartart), [`css-reference.md`](css-reference.md#smartart-properties), [`examples/smartart_gallery.html`](../examples/smartart_gallery.html) | |

## Diagnostics

`presentlib lint` and `build --strict` fail on any [`Diagnostic`](../crates/presentlib-ir/src/document.rs): `{ level: Warning | Error, slide, node_id, span, message }`. Only the layout crate creates them, in [`extract_layout_node`](../crates/presentlib-layout/src/extract/mod.rs). It currently reports:

- an element outside the slide bounds (1pt tolerance);
- text overflowing its box vertically (2.5pt tolerance, skipped when `autofit` is set);
- SmartArt layout problems, forwarded from `presentlib_smartart::compute_layout`.

To add a check, push a `Diagnostic` in `extract_layout_node` using `slide_idx + 1`, `styled.node.id` and `styled.node.span`, so the CLI can point at the element. The CLI prints diagnostics with `print_diagnostics` ([`pipeline.rs`](../crates/presentlib-cli/src/pipeline.rs)). With `--strict`, any diagnostic, warning or error, gives exit code 1.

The parser has no diagnostics channel. A problem it can only see while parsing (for example an unknown attribute value) is silently defaulted, as the many `_ =>` arms in `lower_node` show. To report such a problem, carry it through the IR to layout.

## Tests

Rust tests are inline `#[cfg(test)]` modules, plus golden/pipeline integration tests in `presentlib-cli/tests/golden.rs`.

Several crates also have snapshot tests that compare generated output with text files in `<crate>/tests/snapshots/` (the helper is [`test-support/snapshot.rs`](../test-support/snapshot.rs)). After an intentional output change, rerun with `UPDATE_SNAPSHOTS=1`, for example `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-parse --test template_snapshots`, and review the diff.

| Crate | Where to add a test |
|-------|---------------------|
| `presentlib-parse` | `html/mod.rs` and `css.rs` test modules. Parse a snippet and assert on the `Deck`. |
| `presentlib-style` | `style/lib.rs` test module. Style a parsed deck and assert on `ComputedStyle`. |
| `presentlib-layout` | `layout/lib.rs` test module, including diagnostics. |
| `presentlib-pptx` | `src/tests/mod.rs` (render a snippet and check the XML parts) and `src/snapshot_tests.rs` (OOXML snapshots). |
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
