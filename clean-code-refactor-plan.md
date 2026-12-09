# Clean-Code Refactor Plan

## Overview

**Goal:** Improve code quality and structure of the presentlib Rust workspace (14 crates) using clean-code principles (DRY, small functions, SRP, one level of abstraction, no magic numbers, few arguments).

**Scope (confirmed):** Behavior-preserving only.
- Deduplicate helpers (`xml_escape`, `flatten_bullets`, EMU factor, fallback theme colors).
- Split god modules into submodules.
- Break up long functions.
- Introduce context/param structs for functions with 8+ parameters.
- **No public API changes** (Rust, Python, WASM). `cargo test --workspace --locked` must stay green after every sub-task.

**Non-goals:**
- No crate merging or re-cutting.
- No public renames.
- No unwrap-to-Result conversions (unless trivially internal).
- No feature work.
- `presentlib-math` is left as is (it has no dependencies, and its local `xml_escape` stays).
- `svg_escape` in `presentlib-svg` stays (it emits `&#39;`, unlike `xml_escape`, which emits `&apos;`).

**Approach:**
1. Capture golden outputs first, so "behavior-preserving" is checkable byte-for-byte.
2. Introduce shared helpers in `presentlib-ir`.
3. Split modules per crate.
4. Break up long functions and introduce param structs.
5. Run the final validation.

**Precondition:** The working tree currently has many uncommitted changes, including the new `presentlib-smartart` crate. The user commits or stashes this in-progress work before implementation starts, so the refactor diff stays isolated.

**Rules for every sub-task:**
- One sub-task per commit or review unit.
- Run `cargo build --workspace`, `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets` before marking done.
- Golden tests must pass unchanged. A golden diff means a behavior change, so fix the code, never the snapshot.
- Splitting modules means moving code with `pub use` or `use` re-exports in `lib.rs`, so external paths do not change.
- Do not leave `#[allow(clippy::too_many_arguments)]` on functions that were refactored.

---

## Sub-Task 1 — Golden-output safety net

**Status:** `[x] done`

**Intent:** The existing tests are thin (about 28 Rust unit tests plus Python tests). Capture current output for the example decks so every later refactor can be verified as byte-identical.

**Expected Outcomes:**
- A test that runs the pipeline (parse → style → layout → svg and pptx) over the decks in `examples/`.
- It compares the results against stored snapshots.
- It passes on the unmodified code.
- Snapshots are deterministic (no timestamps or random GUIDs leaking in). If any are non-deterministic, the test normalizes them.

**Todo List:**
1. Confirm a clean baseline: `cargo build --workspace`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets` (record pre-existing warnings, so later steps add none).
2. List the example decks in `examples/` and choose a representative set. It should cover charts, SmartArt (`examples/smartart_gallery.html`), math, tables and connectors. `examples/research_proposal/` is a multi-slide deck.
3. Add an integration test. A good home is a `tests/` dir in `presentlib-cli` or a small dev-only crate, because those can depend on parse, style, layout, svg and pptx.
4. For SVG, snapshot the per-slide SVG strings.
5. For PPTX, unzip the bytes in the test and snapshot the XML parts, not the zip bytes. Zip timestamps may vary.
6. Add a simple update mechanism, such as an env var that rewrites the snapshots, and document it in the test file.
7. Run the test twice to confirm determinism.

**Relevant Context:**
- Pipeline entry points: `presentlib_parse::parse_deck`, `presentlib_style::style_deck`, `presentlib_layout::layout_deck_with_base`, `presentlib_svg::render_deck_svgs`, `presentlib_pptx::render_pptx_bytes`.
- Existing pipeline-style unit tests in `crates/presentlib-svg/src/lib.rs` (tests module) and `crates/presentlib-pptx/src/lib.rs` (tests module).
- CI: `.github/workflows/ci.yml` (runs `cargo test --workspace --locked`).

---

## Sub-Task 2 — Shared helpers in `presentlib-ir`

**Status:** `[x] done`

**Intent:** Remove duplicated helpers and magic values. Every crate except `presentlib-math` already depends on `presentlib-ir`.

**Expected Outcomes:**
- One `xml_escape` (in ir). The copies in pptx, charts and smartart are deleted and call the shared one.
- One `flatten_bullets` (in ir). The copies in pptx, svg and `layout/text.rs` are deleted.
- One `EMU_PER_PT` constant in `presentlib-ir::units`. `pt_to_emu` and `decompile::package::EMU_PER_PT` both use it.
- A named palette module (for example `presentlib_ir::palette` or associated constants on `Color`) replaces the repeated fallback colors:
  - text `(22,22,22)`
  - muted `(82,82,82)`
  - border `(224,224,224)`
  - `Color::rgb(15, 98, 254)` in the charts accent fallback
- Output is unchanged (golden tests green).

**Todo List:**
1. Add `xml_escape` to ir (for example a small `text` or `escape` module). Use the existing body, which is identical in all four copies.
2. Replace the pptx, charts and smartart copies with the ir function. Keep `pub fn xml_escape` in `pptx/ooxml.rs` as a re-export if anything outside the crate uses it. Check with grep first.
3. Add `flatten_bullets` to ir (next to `BulletItem` or in `document.rs`). Replace the three copies.
4. Add `EMU_PER_PT` to `units.rs`. Update `pt_to_emu`, `decompile/package.rs` (re-export or replace) and, where practical, the `12700` literals in the `pptx/lib.rs` template string (around line 1290; use a named value rather than a literal).
5. Add named fallback-color constants. Replace the occurrences found in `ir/theme.rs`, `charts/{lib,svg,ooxml}.rs`, `smartart/{lib,layout}.rs`, `pptx/{lib,composites,ooxml}.rs` and `svg/{lib,composites}.rs`.
6. Leave `contrasting_text` thresholds alone. They differ on purpose (185 in charts, 175 in smartart). Only the fallback color literal inside them changes.
7. Run the full validation and golden tests.

**Relevant Context:**
- `crates/presentlib-ir/src/{lib,units,theme,document}.rs`
- Duplicates: `pptx/src/ooxml.rs:6`, `charts/src/lib.rs:54`, `smartart/src/lib.rs:159`, `pptx/src/lib.rs:1066`, `svg/src/lib.rs:841`, `layout/src/text.rs:127`
- `presentlib-math/src/lib.rs:56` is intentionally NOT touched.

---

## Sub-Task 3 — Split `presentlib-pptx/src/lib.rs`

**Status:** `[x] done`

**Intent:** `lib.rs` is about 1,500 lines. It mixes the package writer, the slide renderer, shape emitters, text and run builders and tests. Separate those by responsibility. This crate already has `animations`, `charts`, `composites`, `ooxml` and `smartart` modules, so this follows its existing style.

**Expected Outcomes:**
- `lib.rs` keeps only the public API (`PptxError`, `write_pptx_file`, `render_pptx_bytes`), module declarations and re-exports.
- New modules by responsibility. Suggested split:
  - package/slide assembly (`render_slide`, `SlideCtx`, the part structs: `MediaItem`, `ChartPart`, `DiagramPart`, `SlideRel`)
  - node dispatch (`emit_node`)
  - DrawingML fragments (`xfrm_xml`, `color_xml`, `fill_xml`, `line_xml`, `effect_xml`, `prst_geom_xml`)
  - shape emitters (box, geom, text, math, bullets, picture, connector)
  - text runs (`build_tx_body`, `build_run_xml`, `build_rich_run_xml`)
- `emit_node` (about 350 lines, lines 314–660) is decomposed into one small handler per `NodeKind`, with `emit_node` as a thin dispatcher.
- The 6 `too_many_arguments` suppressions in this crate are removed by introducing an emit context struct. It bundles the shared mutable state: id counter, media/chart/diagram collectors, rel list and output buffer.
- Tests stay green and are moved into the module they cover, or kept in a `tests` module.
- `pub(crate) fn build_rich_run_xml` stays reachable at the same crate path (or its callers are updated).

**Todo List:**
1. Map the callers of `build_rich_run_xml` (used by sibling modules) and `emit_node`.
2. Move the DrawingML fragment helpers into a new module. Run the tests.
3. Move text-run builders into a new module. Run the tests.
4. Introduce the emit context struct. Thread it through the shape emitters, then move the emitters. Remove the `allow` attributes.
5. Split `emit_node` into per-kind handlers.
6. Review the names of the new modules and functions against the Stepdown Rule: high-level first, details below.
7. Validate (build, test, clippy, golden).

**Relevant Context:**
- `crates/presentlib-pptx/src/lib.rs` (suppressions at lines 313, 800, 891, 1002, 1096, 1209)
- Sibling modules: `animations.rs`, `charts.rs`, `composites.rs` (suppression at line 9), `smartart.rs` (suppression at line 10), `ooxml.rs`

---

## Sub-Task 4 — Split `presentlib-svg/src/lib.rs`

**Status:** `[x] done`

**Intent:** `emit_svg_node` is about 420 lines (lines 105–530) with 8 parameters. The text and bullet functions also carry many parameters.

**Expected Outcomes:**
- `lib.rs` has the public API (`SvgOptions`, `render_deck_svgs`, `render_deck_svgs_with_fonts`, `render_slide_svg`) plus module declarations.
- New modules, for example `node` (dispatch), `paint` (fill, stroke, rect), `text` (spans, tspans, paragraphs, bullets). The existing `composites` module stays.
- `emit_svg_node` becomes a dispatcher with one handler per `NodeKind`.
- A render context struct groups `sctx`, `theme`, `font_system`, `opts`, `defs`, `def_counter` and `out`. It replaces the 8-argument signatures. The 3 suppressions in this file (lines 104, 680, 760) and the one in `composites.rs:8` are removed.
- `svg_escape` is kept and not merged with `xml_escape`.

**Todo List:**
1. Introduce the render context struct. Change signatures one function at a time with tests running.
2. Move paint helpers, then text and bullet emitters, into modules.
3. Split `emit_svg_node` into per-kind handlers.
4. Validate (build, test, clippy, golden).

**Relevant Context:**
- `crates/presentlib-svg/src/lib.rs`, `crates/presentlib-svg/src/composites.rs`
- Dependencies: ir, charts, smartart, math, style, layout, cosmic-text

---

## Sub-Task 5 — Split `presentlib-parse/src/html.rs`

**Status:** `[x] done`

**Intent:** `html.rs` is about 1,870 lines. It combines three concerns: a hand-written HTML tokenizer/DOM builder (`HtmlParser`, lines 1523–1805), the DOM-to-IR lowering (`lower_node`, about 325 lines), and the chart and SmartArt spec parsers (`parse_chart_spec`, about 260 lines).

**Expected Outcomes:**
- `html.rs` becomes a small module or directory. The tokenizer, DOM lowering, chart-spec parsing, SmartArt-spec parsing, inline/rich-text extraction and include resolution each get their own file.
- `parse_deck` remains the public entry point, with the same path.
- `lower_node` is broken into one function per element family. Examples are text, table, image, chart and SmartArt.
- `parse_chart_spec` is split into smaller parsers (series, axes, legend, labels).
- Tests are preserved.

**Todo List:**
1. Convert `html.rs` into `html/mod.rs` plus submodules. Do a pure move first, with no logic change. Run the tests.
2. Break up `lower_node`.
3. Break up `parse_chart_spec`.
4. Validate (build, test, clippy, golden).

**Relevant Context:**
- `crates/presentlib-parse/src/{lib.rs,html.rs,css.rs}`
- Function list by line: `resolve_includes` 80, `lower_slide` 279, `lower_node` 353, `parse_smartart_spec` 679, `parse_chart_spec` 881, `HtmlParser` 1523

---

## Sub-Task 6 — Split `presentlib-smartart/src/layout.rs`

**Status:** `[x] done`

**Intent:** `layout.rs` is about 2,200 lines. It holds the output types, the `LayoutBuilder`, and 23 `layout_*` algorithms that together dominate the file. The long functions `place_subtree` and `place_h` each take 9–10 parameters. The code is also full of unnamed ratios (for example `0.08`, `0.26`, `0.72`).

**Expected Outcomes:**
- `layout.rs` becomes a `layout/` directory:
  - `types` (`DiagramShape`, `DiagramConnector`, `DiagramGeom`, `DiagramImage`, `SmartArtLint`, `SmartArtLayoutResult`, `SmartArtStyleCtx`)
  - `builder` (`LayoutBuilder`)
  - `compute_layout` plus quick-style handling
  - algorithm families as separate files, grouped by shape:
    - process/list (chevron, arrow, steps, timeline, lists, accent list)
    - hierarchy (org chart, horizontal hierarchy)
    - relationship (cycle, radial, matrix, titled matrix, venn, target, equation, converging)
    - pyramid-style (pyramid, inverted pyramid, funnel)
    - picture layouts
  - text-fit helpers (`estimate_wrapped_lines`, `autofit_text`)
- `place_subtree` and `place_h` take a small params/config struct instead of 9–10 arguments, and the recursion is split into smaller helpers.
- Magic ratios in the layouts are replaced with named constants close to the algorithm that uses them. Values do not change.
- The 3 suppressions in `layout.rs` (lines 224, 940, 1096) are removed. `push_shape` (line 225) gets a params struct.
- Public paths used by other crates (`compute_layout`, `SmartArtStyleCtx`, `Diagram*` types, `MIN_FONT_SIZE_PT`) are unchanged via re-exports.

**Todo List:**
1. Pure move of the types and builder into submodules. Run the tests.
2. Group the 23 `layout_*` functions into family files. Pure move. Run the tests.
3. Introduce the params struct for `push_shape`, `place_subtree` and `place_h`. Split recursion bodies into helpers.
4. Extract named constants for the magic ratios. Verify values are identical.
5. Handle the other smartart files with suppressions: `ooxml.rs` (lines 90, 744) and `svg.rs` (line 14). Group their arguments into structs only if it is a local change.
6. Validate (build, test, clippy, golden). `examples/smartart_gallery.html` is the key regression input.

**Relevant Context:**
- `crates/presentlib-smartart/src/{lib,layout,ooxml,svg}.rs`
- The 24-way dispatch inside `compute_layout` (line 376)

---

## Sub-Task 7 — Clean up `presentlib-layout` and `presentlib-style`

**Status:** `[x] done`

**Intent:** Both crates keep everything in `lib.rs`. `layout/lib.rs` has `measure_leaf` (about 150 lines) and `extract_layout_node` (12 parameters, lines 548–745). `style/lib.rs` has `apply_declaration` (about 250 lines, lines 835–1090), `style_node` (about 215 lines) and the SmartArt conversion helpers.

**Expected Outcomes:**
- `layout`:
  - New modules for Taffy conversion (`to_taffy_style`, `to_dim`, `to_lpa`), leaf measurement, node extraction, connector resolution (`resolve_connectors`, `anchor_point`) and diagnostics (the math and LaTeX checks). The existing `text.rs` stays.
  - A layout context struct bundles `font_system`, `theme`, `base_dir`, `img_cache`, `diagnostics` and the slide info. This removes the `extract_layout_node` suppression.
  - `measure_leaf` is split into one measuring function per node kind.
  - Default sizes (`20.0`, `60.0`/`40.0`, `320.0` and similar) get named constants.
  - `Rect`, `LayoutNode`, `LayoutSlide`, `LayoutDeck` and the `layout_deck*` functions keep their paths.
- `style`:
  - New modules for the computed-style types, selector matching (`matches_*`), CSS declaration parsing (`apply_declaration` and the `parse_*` helpers) and SmartArt item conversion.
  - `apply_declaration` is split by property group (box model, flex/grid, text, background and effects).
  - The `too_many_arguments` suppression at line 286 (`style_node`) is removed with a context struct.

**Todo List:**
1. Layout: pure move into modules, then the context struct, then the `measure_leaf` split, then the constants.
2. Style: pure move into modules, then the `apply_declaration` split, then the `style_node` context struct.
3. Validate (build, test, clippy, golden) after each crate.

**Relevant Context:**
- `crates/presentlib-layout/src/{lib,text}.rs`
- `crates/presentlib-style/src/lib.rs`
- Public items re-exported from `lib.rs` are used by svg, pptx, cli, wasm and py. Check these with `FindReferencingSymbols` or grep before moving anything.

---

## Sub-Task 8 — Clean up `presentlib-decompile` and charts/math argument lists

**Status:** `[x] done`

**Intent:** Finish the remaining long functions and `too_many_arguments` suppressions outside the crates handled above.

**Expected Outcomes:**
- `decompile/slide.rs` (about 926 lines): the 4 suppressions (lines 288, 531, 581, 701) are removed by using the existing `ParseContext` (line 175) more consistently. `parse_sp_tree_children` is broken up.
- `decompile/emit.rs` (about 1,130 lines): `emit_node` and `emit_leaf` are split into smaller handlers. The `writeln!(..).unwrap()` calls (about 66) are wrapped in a tiny helper, so the intent is clear. No error-behavior change (writing to a `String` cannot fail).
- `decompile` uses `presentlib_ir::units::EMU_PER_PT` (from Sub-Task 2). Its local escape helpers (`html_text_escape`, `html_attr_escape`, `css_escape`) are left alone, since they have HTML/CSS semantics.
- `charts/svg.rs:628` and `math/svg.rs:232` suppressions are resolved with small param structs where the change is local. `math/lib.rs:29` (`render_math_svg`) is a public API and stays as is.
- `cli/dev.rs`: the two `.expect()` calls on lock acquisition are reviewed. They are only changed if the change is trivially behavior-preserving.

**Todo List:**
1. `decompile/slide.rs`: apply the context struct and split the long functions.
2. `decompile/emit.rs`: split the long functions and wrap the `writeln!` calls.
3. Charts and math: group the arguments into structs where local.
4. Validate (build, test, clippy, golden). Also run the Python tests with `pytest -q` as CI does.

**Relevant Context:**
- `crates/presentlib-decompile/src/{slide,emit,package}.rs`
- `crates/presentlib-charts/src/svg.rs`
- `crates/presentlib-math/src/svg.rs`
- `crates/presentlib-cli/src/dev.rs`

---

## Sub-Task 9 — Final validation and doc touch-up

**Status:** `[x] done`

**Intent:** Confirm that nothing regressed and that the docs still match the code structure.

**Expected Outcomes:**
- `cargo build --workspace`, `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets` are clean. Warnings are no worse than the Sub-Task 1 baseline.
- Golden tests are unchanged.
- The CLI binary builds, and `pytest -q` passes (as in CI).
- `docs/rust-architecture.md` is updated to describe the new module layout, and the shared helpers in ir. This is the only doc change.
- A grep confirms that no `#[allow(clippy::too_many_arguments)]` remains, except the intentional public-API one (`render_math_svg`) and any documented exception.

**Todo List:**
1. Run the full validation suite.
2. Grep for remaining suppressions, duplicate helper definitions and the magic fallback colors.
3. Update `docs/rust-architecture.md`.
4. Summarize the remaining exceptions for the user.

**Relevant Context:**
- `docs/rust-architecture.md`
- `.github/workflows/ci.yml`

---

## Notes and Risks

- **Symbol tooling was unavailable** during planning (no symbols for Rust files). Function names and line numbers come from grep and may shift. Re-verify them when implementing.
- **Test coverage is thin**, so Sub-Task 1 is a hard prerequisite for all the other sub-tasks.
- **Ordering:** Sub-Tasks 3–8 depend only on 1 and 2. They are independent of each other and can be reviewed one at a time. Do Sub-Task 7 before relying on layout and style types in other crates' context structs, since those types are used by svg and pptx.
- **Dirty working tree:** the user must commit or stash before starting.

---

## Follow-up Cleanups

**Status:** `[x] done`

- Extracted named constants for magic ratios, clamp bounds, and padding factors across `crates/presentlib-smartart/src/layout/` (`hierarchy.rs`, `list.rs`, `cycle.rs`, `relationship.rs`, `process.rs`, `picture.rs`, `pyramid.rs`, `builder.rs`).
- Wrapped string write calls in `crates/presentlib-decompile/src/emit.rs` with `put!` and `putln!` macros, removing all 118 `.unwrap()` calls.
- Replaced hardcoded fallback colors (`Color::rgb(15, 98, 254)`) in `crates/presentlib-decompile/src/theme.rs` with `Color::DEFAULT_PRIMARY`.
- Verified 0 clippy warnings, golden test determinism, and formatting across all workspace crates.
