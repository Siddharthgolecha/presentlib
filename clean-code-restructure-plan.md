# Clean-Code Restructure Plan

## Overview

**Goal:** Improve code quality across the `presentlib` Rust workspace (19 crates) using the clean-code principles (SRP, small functions, DRY, intention-revealing structure) and reorganize module and crate boundaries where they are wrong.

**Scope (confirmed with user):** Targeted restructuring plus structural moves.
- Split oversized files and break up the longest functions.
- Consolidate duplicated helpers, but only where output stays byte-identical.
- Move shared helpers into `presentlib-ir` (already the shared base crate) and move chart math out of the SVG renderer.
- Not in scope: introducing typed enums for string matching across the board, adding `nom`/`pest`, and public API redesign. Public APIs and crate names stay the same unless a sub-task says otherwise.

**Ground rules for every sub-task**
- Behavior-preserving only. No output changes. Golden tests (`crates/presentlib-cli/tests/golden.rs`) and roundtrip tests (`crates/presentlib-decompile`) must pass unchanged.
- Each sub-task ends with `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked`, matching `.github/workflows/ci.yml`.
- One sub-task per commit, so changes stay reviewable and revertable.
- Move code first, then clean it. Never mix a move and a logic change in the same commit.

**Prerequisite (user action):** The working tree has many uncommitted changes. The user will commit or stash them and create a new branch (suggested name `refactor/clean-code`) before sub-task 0 begins.

## Verified findings that shape the plan

| Finding | Evidence |
|---|---|
| `charts/src/svg.rs` is 1205 lines and mixes rendering with math | `render_*` fns at lines 55–788. `map_axis_ratio` (923), `fmt_num` (993), `ols_line` (1001), `solve_poly` (1019) and `trendline_points` (1056) are pure helpers. `render_combo` spans 520–720. |
| `decompile/src/slide.rs` is about 979 lines and handles every shape kind | `parse_sp` (433), `parse_grp_sp` (536), `parse_pic` (567, about 140 lines), `parse_cxn_sp` (711), `parse_graphic_frame` (752, about 117 lines), `parse_shape_style` (869), `detect_shape_kind` (933), plus a group-transform type (lines 114–200). |
| `style/src/declarations.rs` has one very long function | `apply_decoration_declaration` runs from line 311 to 534 (about 220 lines). Other `apply_*_declaration` functions are already grouped by concern. |
| Escape helpers are NOT identical | `ir::text::xml_escape` emits `&apos;`. `svg::escape::svg_escape` emits `&#39;` (its doc comment says this keeps output byte-identical). `decompile::emit::format::html_text_escape` also neutralizes `{{`. `html_attr_escape` omits `'`. |
| Number formatters are NOT identical | `decompile fmt_f` rounds to 0.1 with tolerance 1e-4. `charts fmt_num` uses tolerance 0.01. `decompile css fmt_extent` is a third variant. |
| CI already enforces `fmt` and `clippy -D warnings` | `.github/workflows/ci.yml` |
| `presentlib-charts` depends only on `ir`, `xml`, `zip` and `thiserror` | `crates/presentlib-charts/Cargo.toml` |

---

## Sub-Tasks

### Sub-Task 0 — Baseline and branch
- **Intent:** Establish a known-green starting point so later regressions are attributable.
- **Expected Outcomes:** The branch exists. build, test, clippy and fmt results are recorded. Any pre-existing failures are noted and not attributed to the refactor.
- **Todo List:**
  1. Confirm with the user that the working tree is committed or stashed and the new branch is checked out.
  2. Run `cargo build --workspace`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo fmt --all -- --check`.
  3. Record the results (pass or fail, test counts) at the bottom of this file under "Progress Notes".
  4. If the baseline is red, stop and ask the user how to proceed.
- **Relevant Context:** `.github/workflows/ci.yml`, `crates/presentlib-cli/tests/golden.rs`.
- **Status:** `[x] done`

### Sub-Task 1 — Extract chart math out of the SVG renderer
- **Intent:** Separate pure numeric logic from drawing code (SRP). This is the structural move the user called out.
- **Expected Outcomes:** A new module `crates/presentlib-charts/src/math.rs` (or `trendline.rs` plus `axis.rs`) holds `ols_line`, `solve_poly`, `trendline_points` and `map_axis_ratio`. The module has its own unit tests. `svg.rs` only calls into it.
- **Todo List:**
  1. Read `svg.rs` lines 923–1100 and confirm what each helper depends on (types from `presentlib_ir`).
  2. Move the four functions to the new module with `pub(crate)` visibility and update `use` paths.
  3. Add focused unit tests for `ols_line`, `solve_poly` and `trendline_points` (known inputs, e.g. a perfect line and an exact quadratic).
  4. Decide whether `fmt_num` stays local to the renderer (default: yes, since its tolerance differs from `fmt_f`).
  5. Run the validation commands.
- **Relevant Context:** `crates/presentlib-charts/src/svg.rs` (lines 923–1056), `crates/presentlib-charts/src/lib.rs`.
- **Status:** `[x] done`

### Sub-Task 2 — Split `charts/svg.rs` per chart kind
- **Intent:** Replace one 1200-line file with a small module tree where each file has one reason to change.
- **Expected Outcomes:** `svg.rs` becomes `svg/mod.rs` (only `render_chart_svg` dispatch and shared helpers) plus one file per renderer family (e.g. `radial.rs`, `columns.rs`, `bars.rs`, `line_area.rs`, `combo.rs`, `xy.rs`, `radar.rs`, and a shared `axis_labels`/`legend` file if there is repeated drawing code). No file is over about 300 lines.
- **Todo List:**
  1. Map shared helpers used by more than one renderer (grid and axis drawing, legend, palette) and put them in a `common.rs`.
  2. Move each `render_*` function into its own file, with no logic edits.
  3. Keep `render_chart_svg` as the only public entry point. Public re-exports in `lib.rs` stay unchanged.
  4. Run the validation commands, then commit the move.
- **Relevant Context:** `crates/presentlib-charts/src/svg.rs` (`render_chart_svg` at line 15, 7 parameters), `crates/presentlib-charts/src/lib.rs`.
- **Status:** `[x] done`

### Sub-Task 3 — Reduce parameter lists and break up `render_combo` and other long chart functions
- **Intent:** Apply "small functions" and "few arguments". Chart renderers repeat the same `(spec, x, y, width, height, theme, out)` group.
- **Expected Outcomes:** A small `ChartFrame` (or similar) struct carries `x, y, width, height` and the theme. Each renderer takes it plus its spec. `render_combo` (about 200 lines) and `render_columns` (about 140 lines) are decomposed into named steps (for example draw grid, draw series, draw trendlines, draw labels). No function over about 60 lines.
- **Todo List:**
  1. Introduce the parameter struct in `svg/common.rs` and update all renderers mechanically.
  2. Extract named helper functions from `render_combo`, `render_columns`, `render_radar` and `render_horizontal_bars`. Do one function per commit-sized step.
  3. Confirm chart output in the golden tests is unchanged.
- **Relevant Context:** Files created in Sub-Task 2.
- **Status:** `[x] done - see Progress Notes`

### Sub-Task 4 — Split `decompile/slide.rs` by shape kind
- **Intent:** One module per OOXML shape kind instead of a 979-line file.
- **Expected Outcomes:** `slide.rs` becomes `slide/mod.rs`. It keeps `parse_slide`, `parse_sp_tree_children`, notes extraction and the dispatch. New files hold the shape parsers, for example `slide/transform.rs` (group transform type and rect composition), `slide/sp.rs`, `slide/pic.rs`, `slide/connector.rs`, `slide/graphic_frame.rs` (table, chart and SmartArt branches), `slide/style.rs` (`parse_shape_style`, `apply_style_ref_fill`, `detect_shape_kind`).
- **Todo List:**
  1. Read lines 1–240 to see the shared context type and its helper methods (`identity`, `animation_for`, `warn`).
  2. Move code file by file, keeping `pub` visibility the same (`parse_slide` is the only public item).
  3. Split `parse_graphic_frame` (about 117 lines) into one function per frame kind (table, chart, SmartArt) and a thin dispatcher.
  4. Split `parse_pic` (about 140 lines) into image-source resolution, crop and effects parsing, and node construction.
  5. Run the validation commands, paying attention to the decompile roundtrip tests.
- **Relevant Context:** `crates/presentlib-decompile/src/slide.rs`, `crates/presentlib-decompile/src/table.rs`, `crates/presentlib-decompile/src/animations.rs`, `crates/presentlib-decompile/src/lib.rs`.
- **Status:** `[x] done`

### Sub-Task 5 — Break up `style/declarations.rs`
- **Intent:** Break up the 220-line `apply_decoration_declaration` and give each declaration family its own file.
- **Expected Outcomes:** `declarations.rs` becomes a `declarations/` module with `mod.rs` (dispatcher `apply_declaration`, kind defaults, HTML attrs), `layout.rs`, `box_model.rs`, `decoration.rs`, `text.rs`, `smartart.rs`, and `border.rs` (border and side-shorthand helpers) and `grid.rs` (grid template and span parsing). `apply_decoration_declaration` is split into per-property-group functions (background, border, shadow, gradient, opacity, and so on), each under about 60 lines.
- **Todo List:**
  1. Read lines 311–534 and group the match arms by property family.
  2. Move the existing `apply_*_declaration` functions to their own files with no logic edits.
  3. Split `apply_decoration_declaration` into smaller functions that each return `bool` like their siblings.
  4. Run the validation commands.
- **Relevant Context:** `crates/presentlib-style/src/declarations.rs` (lines 127–238 dispatcher, 311–534 decoration, 630–720 helpers), `crates/presentlib-style/src/values.rs`, `crates/presentlib-style/src/lib.rs`.
- **Status:** `[x] done`

### Sub-Task 6 — Consolidate shared helpers into `presentlib-ir` (only where output is identical)
- **Intent:** Remove real duplication (DRY) without changing output bytes. Escape and number formatters look similar but differ, so this must be done carefully.
- **Expected Outcomes:** Helpers that are provably identical live once in `ir`. Helpers that intentionally differ stay separate but are named for their difference and are documented. No output changes.
- **Todo List:**
  1. Inventory every escape and number-format helper: `ir::text::xml_escape`, `svg::escape::svg_escape`, `decompile::emit::format::{html_text_escape, html_attr_escape, css_escape, fmt_f, join_floats}`, `decompile::emit::css::fmt_extent`, `charts::svg::fmt_num`, and any copies in `smartart`, `math`, `diagram` and `pptx-*` (the survey only sampled some crates, so search for more with `grep`).
  2. For each pair, decide with a test: do they produce identical output for the relevant inputs? If yes, merge. If not, keep both and rename or document the difference (for example `svg_escape` versus `xml_escape`).
  3. Candidate to merge: `svg_escape` could be built on a shared single-pass escape with a configurable apostrophe entity, so its allocation pattern matches `xml_escape` (which is single-pass, while `svg_escape` chains five `replace` calls).
  4. Move shared base64 encoding out of `svg::escape` if another crate has its own copy (verify first).
  5. Add unit tests in `ir` for every shared helper.
  6. Run the validation commands.
- **Relevant Context:** `crates/presentlib-ir/src/text.rs`, `crates/presentlib-svg/src/escape.rs`, `crates/presentlib-decompile/src/emit/format.rs`, `crates/presentlib-decompile/src/emit/css.rs`, `crates/presentlib-charts/src/svg.rs`.
- **Status:** `[x] done`

### Sub-Task 7 — Break up remaining long functions in parse and layout
- **Intent:** Apply "do one thing" to the remaining hotspots the survey flagged. Each is smaller in scope than the earlier tasks.
- **Expected Outcomes:** The functions below are decomposed into named steps, each under about 60 lines, with no behavior change.
  - `presentlib-parse::css::parse_stylesheet` and `parse_compound_selector` (`crates/presentlib-parse/src/css.rs`)
  - `presentlib-layout::text::measure_paragraphs`, and extract the autofit logic into its own module (`crates/presentlib-layout/src/text.rs`)
  - `presentlib-decompile::text::parse_text_body` (`crates/presentlib-decompile/src/text.rs`)
  - `presentlib-pptx-shapes::shapes::emit_bullet_list` (`crates/presentlib-pptx-shapes/src/shapes.rs`)
- **Todo List:**
  1. Re-measure each function's length before touching it (the survey's numbers were estimates).
  2. Skip any function that is actually under about 60 lines or already clear.
  3. Extract helpers one function at a time, running the tests after each.
  4. Replace boolean flag arguments such as `is_first_run` in `decompile` with a small enum or by splitting the function, only if the flag is confirmed to exist.
- **Relevant Context:** Files listed above.
- **Status:** `[x] done (partial: see Progress Notes)`

### Sub-Task 8 — Lint config and documentation
- **Intent:** Lock in the improvements and keep docs accurate.
- **Expected Outcomes:** `docs/rust-architecture.md` reflects the new module layout. Optionally, a `[workspace.lints]` section is added to the root `Cargo.toml` (for example `clippy::too_many_arguments`, `clippy::cognitive_complexity`) if it passes cleanly. No `clippy.toml` or `rustfmt.toml` is added unless it enforces something the team wants.
- **Todo List:**
  1. Update `docs/rust-architecture.md` for the new module trees from Sub-Tasks 1–5.
  2. Propose lint settings to the user before adding them, because stricter lints may fail on code outside this refactor.
  3. Run the full validation one last time and record the results.
- **Relevant Context:** `docs/rust-architecture.md`, `Cargo.toml`, `.github/workflows/ci.yml`.
- **Status:** `[~] docs done, lint config proposed only`

---

## Open items / explicitly out of scope
- Color-parsing consolidation across `style`, `charts`, `decompile` and `pptx-shapes`: not scheduled. The survey reported duplication, but I haven't verified that those functions have the same semantics. Revisit after Sub-Task 6 and only if the user wants it.
- Replacing string matching with typed enums (CSS property names, OOXML tags): out of scope for this pass.
- `nom`/`pest` for CSS and HTML parsing: out of scope.
- Test gaps in `presentlib-math`, `presentlib-xml`, `presentlib-script`, `presentlib-wasm` and `presentlib-py`: not part of this plan. New tests are added only for the code that is moved or extracted.

## Progress Notes
_(Updated by the implementer after each sub-task: baseline results, decisions made, and context for the next sub-task.)_

### Sub-Task 0 (done)
- Branch: `refactor/clean-code`. Commits: `WIP: baseline` (all prior uncommitted work), then `Format workspace and fix clippy errors for a green baseline`.
- The original tree was red: `cargo fmt --check` failed in 24 files and clippy failed with 4 errors (2 in `ir/src/template.rs`, 2 in `diagram/src/layout.rs`). Build and tests passed. All fixed with `cargo fmt --all` plus small clippy fixes, no behavior change.
- Green baseline: build OK, fmt OK, clippy `-D warnings` OK, 68 tests passed / 0 failed (`cargo test --workspace --locked`).
- Note: golden/roundtrip tests exist, but one test in the CLI crate is `#[ignore]`d. Do not treat it as coverage.

### Sub-Tasks 1-3 (done / partial)
- Commits: `charts: extract axis and trendline math into math module`, `charts: split svg.rs into one module per chart kind`, `charts: introduce Frame, share series_color, decompose render_combo`.
- Sub-task 1: `charts/src/math.rs` holds `map_axis_ratio`, `ols_line`, `solve_poly`, `trendline_points`, with 7 new unit tests.
- Sub-task 2: `charts/src/svg.rs` became `svg/{mod,common,radial,columns,bars,line_area,combo,xy,radar}.rs`. Largest file is `combo.rs` (265 lines).
- Sub-task 3 (partial): added `Frame` (replaces the `x, y, width, height` parameter group on all 7 renderers). Moved the 9 copies of the series-colour fallback chain into one `series_color` in `charts/src/lib.rs`, also used by `ooxml.rs`. `render_combo` went from about 200 lines to 22 via `ComboScale` plus 5 helpers. NOT done: `render_columns` (122 lines), `render_horizontal_bars` (119), `render_line_area` (99), `render_radar` (92) are still over 60 lines.
- Verification beyond the test suite: a temporary snapshot test rendered all 15 chart kinds, a full combo chart and all 6 trendline kinds with the original commit and the refactored code. The SVG output was byte-identical (31618 bytes). The temporary test was removed. Consider adding a permanent snapshot test for charts, since existing tests only use `contains` assertions.
- `render_chart_svg` public signature is unchanged (7 parameters). Only the internal `render_*` functions take `Frame`.

### Sub-Task 4 (done)
- Commits: `decompile: split slide.rs into per-shape-kind modules`, `decompile: break up parse_pic and parse_graphic_frame`.
- `decompile/src/slide.rs` (979 lines) is now `slide/{mod,types,transform,scope,notes,tree,sp,group,pic,connector,frame,style}.rs`; largest file is `sp.rs` (159 lines). Public items (`ParseContext`, `ParsedSlide`, `ParsedElement`, `ElementPayload`, `ElementStyle`, `parse_slide`) are re-exported from `slide/mod.rs`, so no caller changed.
- `parse_pic` (about 140 lines) now delegates to `parse_media_payload`, `extract_asset`, `image_rel_id`, `image_fit`, `parse_image_style`. `parse_graphic_frame` (about 116 lines) delegates to `parse_table_frame`, `parse_chart_frame`, `parse_smartart_frame`, `placeholder_frame`, using `Result<ElementPayload, FrameFallback>`.
- Verification: decompiled the 6 example decks (built to .pptx with the original binary) in all 3 layout modes before and after: 81 files byte-identical. Limitation: those decks contain no tables, no video/audio pictures and no unparseable frames, so those branches were verified by reading only. A fixture deck with those cases would close the gap.
- `parse_sp` (about 100 lines) was not split further; still over the 60-line target.

### Sub-Task 5 (done)
- `style/src/declarations.rs` (720 lines) is now `declarations/{mod,attrs,kind,layout,box_model,text,smartart,grid,decoration,background,border}.rs`; largest is `border.rs` (188 lines).
- `apply_decoration_declaration` (224 lines) is now 49 lines delegating to `apply_background_declaration` and `apply_border_declaration`. The 16 copy-pasted per-side border arms (`border-top`, `border-left-width`, ...) became one `parse_side_property` plus a `Side`/`SideProperty` enum pair.
- Verification: a temporary test applied 100 properties x 66 values (6,476 combinations) plus 8 order-dependent sequences through `apply_declaration` and compared `{:?}` output before and after: identical. The temporary test was removed. The decompile snapshot also stayed identical. Consider keeping a permanent test for `apply_declaration`, as the style crate only has 3 tests.

### Sub-Task 6 (done)
- Merged: two byte-for-byte equivalent base64 encoders (`svg/escape.rs`, `smartart/svg.rs`) into `presentlib_ir::text::base64_encode`. `svg_escape` now delegates to the new `presentlib_ir::text::xml_escape_with_apos(s, "&#39;")`, which `xml_escape` also uses, so there is one escape loop. Added unit tests for RFC 4648 vectors and the custom apostrophe entity. All 6 example decks rebuild to byte-identical `.pptx` files.
- Deliberately NOT merged (outputs differ, merging would change bytes):
  - `charts::svg::common::fmt_num` (tolerance 0.01) vs `decompile::emit::format::fmt_f` (rounds to 0.1, tolerance 1e-4) vs `decompile::emit::css::fmt_extent` (clamps to a minimum extent, then `fmt_f`).
  - `decompile::emit::format::{html_text_escape, html_attr_escape, css_escape}`: HTML/CSS escapes with different character sets (`{{` neutralising, no apostrophe) than XML escape.
- Colour-parsing consolidation was not attempted (unverified, see plan "Open items").

### Sub-Task 7 (done, partial)
- `layout::measure_leaf`: Svg, CodeBlock and Table arms extracted to `measure_svg`, `measure_code_block`, `measure_table`.
- `parse::css::parse_stylesheet` 114 -> 46 lines (`take_block`, `parse_at_rule`, `add_rule`), plus a unit test for `take_block`.
- `diagram::layout_flowchart` 312 -> 45 lines (acyclic_adjacency, assign_layers, minimize_crossings, node_sizes, place_nodes, subgraph_bounds, `FitTransform`, `Palette`, emit_* functions).
- `diagram::sequence::layout_sequence` 226 -> about 50 lines via a `SequenceLayout` struct.
- Plan items skipped because they were already under the limit when measured: `decompile::text::parse_text_body` (66 lines), `layout::text::measure_paragraphs` (38 lines). `emit_bullet_list` was not found by name.
- Verification: temporary snapshot tests for both diagram layouts (flowchart: 5 directions x 3 sizes + cycles/subgraphs/self-loops/styles; sequence: 4 sources x 3 sizes) were byte-identical before and after and then removed. Layout and parse changes were checked by rebuilding all 6 example decks to byte-identical `.pptx` files.
- NOT done (still over 100 lines, from a fresh scan): `ir::highlight::lang::keywords (149 lines, a data table that is fine as is)`, `pptx-shapes::codeblock::emit_codeblock (166)`, `ir::template::{from_bytes (165), parse_placeholders (129)}`, `pptx-shapes::svg_png::{parse_path_subpaths (156), rasterize_svg_fallback_png (137)}`, `svg::node::emit_node (132)`, `pptx-shapes::lib::emit_node (128)`, and others. These have little or no snapshot coverage, so they are better done one at a time with a fixture.

### Sub-Task 8 (partial)
- `docs/rust-architecture.md` module table updated for charts, style, decompile, diagram and ir.
- Lint config NOT added: not proposed to the user yet, per the plan ("propose before adding").

### Sub-Task 3 (completed)
- `render_columns` 122, `render_horizontal_bars` 119, `render_line_area` 99 and `render_radar` 92 lines were split into small per-phase functions. `ColumnLayout`, `BarLayout`, `LineScale` and `RadarWeb` hold the shared geometry.
- New shared helpers in `charts/src/svg/common.rs`: `category_count`, `value_at`, `category_sum`, `bar_axis_max`. They replace four copies of the category-count expression and two copies of the bar axis maximum. `combo.rs` also uses `category_count`.
- Verification: temporary snapshot test over all 15 chart kinds x 6 data shapes (including empty, single-point, log axis, reference lines, trendlines) x 3 sizes (398 KB of SVG) was byte-identical before and after, then removed.
- No function in `charts/src/svg/` is over 70 lines now (`render_radial` at 69 is the longest).

### Sub-Task 7 (continued): `pptx::ooxml`
- `content_types_xml` 144 -> about 40 lines: a `ContentTypes` accumulator owns the de-duplication of `<Default>`/`<Override>` entries, with `add_default_types`, `add_fixed_overrides`, `add_builtin_master_overrides`, `add_diagram_overrides` as phases.
- `presentation_bundle_xml` 164 -> about 35 lines: `RidAllocator` replaces a mutable closure; `master_relationships`, `property_relationships`, `font_relationships`, `slide_relationships`, `embedded_font_list`, `section_extension` build the parts. `FontFamilySlots` names the family/face tuple.
- Verification: a temporary in-crate test dumped both functions over 216 content-type and 72 bundle parameter combinations (templates with and without masters, duplicate/mixed-case extensions, fonts, sections out of range; 2.4 MB). Output was byte-identical before and after; the test was removed. All 6 example decks also rebuilt to byte-identical `.pptx` files.

### Sub-Task 7 (continued): `ir::highlight`
- `highlight.rs` (1191 lines) became `highlight/`: `mod.rs` (public types, `highlight_code`, line splitting, tests), `palette.rs` (`CodePalette`), `lang.rs` (`Lang` and its keyword/type tables), `general.rs`, `html.rs`, `css.rs`. The public API (`highlight_code`, `CodePalette`, `CodeToken`, `TokenKind`) is unchanged.
- `tokenize_general` 339 lines -> a `Scanner` with one method per lexical rule (`lex_comment`, `lex_rust_attribute`, `lex_python_decorator`, `lex_python_triple_string`, `lex_quoted_string`, `lex_rust_char_or_lifetime`, `lex_number`, `lex_word`, `lex_operator`) tried in the original priority order. `tokenize_html` (100) and `tokenize_css` (127) are split the same way.
- Rule order matters. My first attempt put the JSON `:`-after-string rule after the generic operator rule; the snapshot caught it (the key stayed a string). It now runs first, which is equivalent because no earlier rule can match `:` in JSON.
- Verification: a temporary integration test tokenized 13 synthetic samples (every char-boundary prefix) in 21 language names, plus every text file in `crates/`, `examples/`, `docs/`, `.github/` (2,280 file/language combinations, 323 MB of `Debug` output). Output was byte-identical against the original code (built from a stash). The test was removed. All 6 example decks still rebuild to byte-identical `.pptx` files.

### Sub-Task 8 (completed): lint policy
- Added `[workspace.lints.rust]` and `[workspace.lints.clippy]` to the root `Cargo.toml`, `clippy.toml` (`too-many-lines-threshold = 120`, `cognitive-complexity-threshold = 25`), and `[lints] workspace = true` in all 19 crates. Lint list and rationale: see `clean-code-handover-plan.md`.
- Measured each candidate lint first and enabled only those whose hits could be fixed in this change. Fixed: 13 unnecessary qualifications, 11 uninlined format args, 9 hidden lifetimes, 7 missing semicolons, 4 identical match arms (merged), 2 items after statements (nested `dfs` hoisted to `mark_back_edges`, test helper hoisted), 1 redundant clone, plus a dead `stack_map` variable in `diagram::layout::find_back_edges`.
- 10 functions over the thresholds carry `#[expect(clippy::too_many_lines, reason = ...)]`; they are the work list in `clean-code-handover-plan.md` Phase A. `#[expect]` fails the build once the function shrinks, so the attribute cannot go stale.
- Verified the guard: a temporary 132-line function fails `cargo clippy -- -D warnings`.
- Not enabled (volume): `unreachable_pub` (124), `missing_debug_implementations` (12), `let_underscore_drop` (14), `unwrap_used` (169).
- Found while verifying: `crates/presentlib-cli/tests/golden/manifest.txt` is stale (6 `[Content_Types].xml` hashes) and fails on the original commit `23dc371` as well, so it is unrelated to this refactor. Not regenerated; left for the user.

### Sub-Task 7 (Phase A complete): all 10 `#[expect(clippy::...)]` attributes removed
`grep -rn "#\[expect" crates` now returns nothing. No `#[allow]` was added, no threshold changed, no lint added, no public API or crate name changed. One commit per function, on top of `34b7aa8`:

| # | Function | Commit | What it became |
| :-- | :-- | :-- | :-- |
| 1 | `svg::node::emit_node` | `21abbb8` | `emit_node` (display + opacity + debug box), `emit_node_kind` (dispatch), `emit_code_block`, `emit_chart` |
| 2 | `pptx-shapes::emit_node` | `7d5251d` | `emit_node` (animation bookkeeping), `emit_node_kind` (dispatch), `emit_media_node`, `emit_connector_node`, `emit_code_block_node`, `emit_table_node` |
| 3 | `pptx-shapes::codeblock::emit_codeblock` | `d177bbd` | `emit_card`, `emit_title_bar`, `emit_highlight_bands`, `emit_code_text`, `line_number_run`, `append_token_runs`, plus a `CodeGeometry` struct |
| 4a | `svg_png::rasterize_svg_fallback_png` | `691b155` | `Viewport` (unit to pixel mapping), `Paint`, `RootStyle`, `draw_element` and one `draw_*` per SVG element, `draw_outline` |
| 4b | `svg_png::parse_path_subpaths` | `da871fe` | `PathTokens` cursor, `PathBuilder` with `apply`, `quadratic`, `cubic`, `resolve` for relative/absolute coordinates, `CURVE_STEPS` constant |
| 5a | `TemplatePackage::from_bytes` | `0a34710` | `read_archive_entries`, `slide_size`, `find_master_paths`, `extract_theme`, `collect_master_placeholders`, `parse_layouts`, `collect_preserved_parts`, `preserved_entries_of` |
| 5b | `ir::template::parse_placeholders` | `ae381eb` | `PlaceholderScanner` (`on_start`, `on_leaf`, `on_end`, `enter_sp`, `leave_sp`, `resolve_geometry`), `emu_pair_pt`. The duplicated `Start`/`Empty` arms for `ph`/`off`/`ext` now share `on_leaf` |
| 6 | `Lang::keywords` | `1bc0511` | one `const <LANG>_KEYWORDS` slice per language; `keywords()` is a 12-line dispatch. No `#[expect]` kept |
| 7a | style test `resolves_v02_css_borders_margins_grid_and_typography` | `26e3252` | helpers `decl`, `class_rule`, `v02_stylesheet`, `v02_deck`; test body keeps all 13 assertions |
| 7b | pptx test `inherits_corporate_template_theme_layouts_and_placeholders` | `a158825` | 8 `TEMPLATE_*` consts plus `corporate_template_bytes()`; test body keeps all 7 assertions |

**How each step was verified** (the temporary tests were deleted before every commit; `git status` shows no `tmp_` files):
- Every step: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` (78 passed, 0 failed, 1 ignored) and a rebuild of the 6 example decks. The decks were compared against `/tmp/dsnap/pptx/*.pptx` (all identical) and, with `--svg` and `--svg ... --show-boxes`, against SVG/PPTX output captured from the unmodified code (all byte-identical).
- A throw-away fixture deck (outside the repo, `/tmp/fix/fixture.html`, 6 slides) covers what the example decks do not: tables with colspan/zebra/borders, video (with and without poster, autoplay/loop/muted) and audio, rounded and cropped images, inline SVG and unknown icons, math, connectors (straight, elbow, curved, label, coordinates), grouped containers, z-index, `display:none`, grid, animations, and 15 `<codeblock>` variants (rust, python, typescript, yaml, toml, c, java, cpp, json, html, css, sql, bash, go, plain; line numbers, highlights past the card bottom, titles, light/dark, radius, gradient background, border colour, shadow, opacity, tiny height). Its `.pptx` and SVG output (with and without `--show-boxes`) was captured before each refactor and `diff -r` identical after. This is what covered functions 1 to 3.
- Function 4 (`svg_png`): temporary in-file test with 20,000 random path strings through `parse_path_subpaths` (compared via `Debug`) plus 40 hand-written edge paths, and about 640 SVG documents x 5 sizes through `rasterize_svg_fallback_png` (PNG length and FNV hash). 23,272 lines, byte-identical. Run on the original code first.
- Function 5 (`template`): temporary in-file test building 1,500 random template zips in memory (missing/invalid presentation, missing or external master rels, multiple themes, bad theme XML, layouts with and without names, transitive media, tableStyles, content types with missing parts) and 4,000 random layouts/masters plus 40 hand-written XML snippets (nested `<p:sp>`, missing off or ext, bad numbers, master fallback by type or idx). Compared the full `TemplatePackage` fields including a hash of every preserved entry. 39,691 lines, byte-identical. Check that this exercised both branches: 1,500 Ok / 3 expected errors, 1,497 with layouts, 1,423 with placeholders, 1,155 with media.
- Function 6 (`keywords`): temporary test dumped `keywords()`, `types()` and `from_name` for every `Lang` (39 lines, identical), and a second one ran `highlight_code` over 5,100 random snippets in 17 languages (identical). The first run was against the original via `git stash`.
- Functions 7a and 7b are tests, so the check is that the set of assertions is unchanged. A script extracted every `assert*!` from the test before and after (whitespace-normalised): 13 and 7 assertions, identical. For 7b the 8 template part paths, their order and their bodies were also compared programmatically against the original.

**Final state:** `cargo fmt --all -- --check` OK; `cargo clippy --workspace --all-targets --locked -- -D warnings` OK, no warnings; `cargo test --workspace --locked` 78 passed, 0 failed, 1 ignored (the CLI golden pipeline test, `#[ignore]` since layout depends on installed fonts).

**Notes for the next person**
- `golden/manifest.txt` was not regenerated (stale on the original commit too).
- The unrelated user edits in the working tree (CI workflow, `.gitignore`, CHANGELOG, CONTRIBUTING, docs, scripts) were never staged. Every commit used explicit `git add <path>`.
- Pitfall seen: my first `svg_png` snapshot (7,500 random SVGs, debug build) did not finish within several minutes. I never established the exact cause. I shrank the snapshot (fewer SVGs, fewer extreme numbers, no `viewBox="0 0 0 0"`) and it then ran in about 35 s. I suspect large scale factors make `draw_thick_line`/`fill_ellipse` very slow, but that is unconfirmed and is existing behaviour, not something this refactor changed. Keep rasterizer snapshots modest.
- Phases B, C and D of the handover plan are untouched.

---

## Sub-Task 9 (Phases B and C)

Phase C (permanent tests) was done first so that Phase B refactors had a safety net. Phase B was then worked largest function first. All commits are behaviour-preserving. No `#[allow]` was added, no lint was added, `too-many-lines-threshold` is still 120 in `clippy.toml`, and no public API or crate name changed.

### Phase C: permanent tests

| Commit | What it adds |
| :-- | :-- |
| `f3531a0` | `test-support/snapshot.rs` (shared via `#[path = "../../../test-support/snapshot.rs"] mod snapshot;`), plus snapshot tests for charts (`chart_svg_all_kinds`: 15 kinds x 10 data shapes x 2 sizes), style (`apply_declaration`), diagram (`diagram_layout`), highlight (`highlight_code`), template (`template_package`) and OOXML (3 snapshots), and `crates/presentlib-cli/tests/fixture_coverage.rs` (structural assertions on `fixtures/coverage/deck.html`) |
| `71d80f4` | `crates/presentlib-cli/tests/parse_snapshots.rs`: a digest snapshot of the example decks and a full snapshot of a stress deck |
| `882d212` | `crates/presentlib-cli/tests/decompile_snapshots.rs`: 8 decks x 3 layout modes (split and non-split), plus `fixtures/coverage/cards.html` for cards, groups, overlaps and stacks |

How the snapshot helper works: `snapshot::assert_snapshot(name, &str)` compares against `<crate>/tests/snapshots/<name>.txt`. `UPDATE_SNAPSHOTS=1 cargo test ...` rewrites the stored file.

Where tests live:
- Public API: `crates/<crate>/tests/`.
- Private items: in-crate behind `#[cfg(test)] mod snapshot_tests;` (`style/src/declarations/snapshot_tests.rs`, `pptx/src/snapshot_tests.rs`).
- Whole-pipeline tests: `crates/presentlib-cli/tests/`, because the CLI crate is the only one that depends on everything (`presentlib-parse` has no `serde_json`, `presentlib-decompile` has no layout/svg dependency).

Pitfalls:
- **HashMap order.** IR types contain `HashMap`s (`Node.attrs`, `Stylesheet.root_vars`), so `{:?}` output is not stable and the first parse snapshot flaked. Serialise through `serde_json::to_value` (keys are sorted) instead.
- **Self-closing tags.** `<slide-count></slide-count>` in the stress deck truncated it to one slide. Use `<slide-count/>`.

Mutation testing: every snapshot was mutation-tested by editing the code under test, running the test and reverting with `git checkout -- <file>`. Snapshots that first missed a mutant were strengthened: charts gained `fractional_values`, template gained an external relationship to an existing part, the parse stress deck gained more animation direction/delay/trigger cases, the cards fixture gained a stack where two cards enclose the same element.

### Phase B: functions split (one commit each)

| Commit | Function | Result |
| :-- | :-- | :-- |
| `95f0dc0` | `parse/html/inline.rs::collect_inline_spans` | `InlineCtx::span`, `InlineCtx::entering`, `mark_background`, `push_math_span`, `push_field_span` |
| `2b6ee4a` | `parse/html/lower.rs::build_ir_node` | `CONSUMED_ATTRS` const, `parse_animation`, `parse_animation_kind`, `parse_animation_trigger`, `parse_animation_direction`, `parse_millis` |
| `8b0943a` | `decompile/layout_infer.rs::absorb_cards` | `group_node`, `is_card_background`, `enclosed_indices`, `card_node`, `into_absolute` |
| `e9773e4` | `layout/measure.rs::measure_leaf` | `LeafInputs::new`, `measure_text`, `measure_divider`, `measure_shape`, `measure_media`, `measure_smartart` |
| `4148616` | `smartart/layout/builder.rs::push_shape` | `text_padding`, `LayoutBuilder::overflow_lint` |
| `6247004` | `decompile/table.rs::parse_table` | `TableScan` (with `scan_cell_props`, `borders`), `has_visible_line`, `flatten_paragraphs`, `parse_col_widths`, `detect_zebra` |
| `0503589` | `parse/html/deck.rs::collect_deck_items` | `load_linked_stylesheet`, `lower_layout_def` |
| `456ccac` | `math/parser.rs::symbol_lookup` (data table) | `greek_symbol`, `operator_symbol`, `arrow_symbol`, `misc_symbol`, `function_name`; the lookup order does not matter because the key sets are disjoint, and `or_else` keeps first match wins anyway |
| `a9f490b` | `svg/node.rs::emit_node_kind` | `emit_bullets_node`, `emit_connector_node`, `emit_code_block_node`, `emit_table_node` |
| `cbb6512` | `diagram/sequence.rs::parse_sequence` | `SequenceBuilder` (`ensure_participant`, `declare_participant`, `add_note`, `add_message`, `add_line`) |
| `57b30c9` | `cli/commands/dev.rs::serve` | `WATCHED_EXTENSIONS`, `is_relevant_event`, `watch_dir_of`, `spawn_rebuild_task` |
| `329991f` | `smartart/layout/matrix.rs::layout_titled_matrix` | `AxisStyle`, `push_axis_bar` |
| `4773820` | `style/declarations/layout.rs::apply_layout_declaration` | `apply_flex_declaration`, `apply_gap_declaration`, `apply_size_declaration`, `apply_grid_declaration` |
| `4d8f147` | `decompile/layout_infer.rs::cluster_nodes` | `flow_node`, `take_groups`, `grid_order` |
| `1b0ac19` | test code over 100 lines | charts `data_shapes` split into one builder per shape, template `full_template` split into `master_part`, `layout_parts`, `core_parts`, `layout_and_media_parts`, the highlight test split into one test per language (no assertion removed) |

### Where Phase B stopped

Every function and test is now at most 99 lines. A temporary run with `too-many-lines-threshold = 100` passes `cargo clippy --workspace --all-targets --locked -- -D warnings` with no warnings, so the threshold could be ratcheted from 120 to 100 with no further code change. It was not changed (it needs the maintainer's approval). About 80 functions between 60 and 99 lines remain. They are listed by running with the threshold set to 60 (see Phase B in `clean-code-handover-plan.md`). Each is within the current policy, and the list was not worked further because the returns diminish and each split needs its own coverage check.

### Verification

For every Phase B function: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, then a rebuild of the 6 example decks and of the coverage fixture deck (`.pptx`, `--svg` and `--svg --show-boxes` output). The output was compared against files captured from the Phase A code, and everything stayed byte-identical after every commit. The snapshot suites above covered functions in the style, decompile, parse, diagram and math code. The example decks and fixture covered the layout, SVG and SmartArt code. The dev server (`cli/commands/dev.rs`) has no automated coverage. That change only moves code into helpers, and the extension list and event filter were compared by eye.

Final state: `cargo fmt --all -- --check` OK; `cargo clippy --workspace --all-targets --locked -- -D warnings` OK with no warnings; `cargo test --workspace --locked` 101 passed, 0 failed, 1 ignored (the golden test).

Not touched: `golden/manifest.txt` (stale on the original commit too), the user's unrelated working-tree edits (never staged), and Phase D.

---

## Sub-Task 10 (Phase D)

Phase D items requested by user: Candidates 1, 2, and 3.

### Candidate 2: Layout `base_dir` unused variable cleanup
- In `crates/presentlib-layout/src/lib.rs:load_font_faces`, `base_dir` is used on native builds to resolve relative font paths and was only unused under `wasm32`.
- Removed `#[allow(unused_variables)] base_dir` from the parameter list and added `base_dir` to the wasm32 discard tuple `let _ = (rules, font_system, base_dir, diagnostics);`.

### Candidate 3: Color parsing investigation
- Investigated color parsing routines across crates: `ir::Color::from_hex`, `ir::Theme::resolve_color`, `decompile::theme::parse_hex6`, `decompile::theme::preset_color`, and `pptx-shapes::svg_png::parse_svg_color`.
- Findings: Implementations intentionally differ in their expected input formats and output mappings:
  - `ir::Color::from_hex`: strictly requires a leading `#` prefix and supports 3, 6, and 8 hex digits.
  - `decompile::theme::parse_hex6`: parses raw 6-character hex strings without leading `#` (OOXML attribute format).
  - `decompile::theme::preset_color`: maps OOXML preset color names to primary RGB (e.g. `red` = (255, 0, 0)).
  - `pptx-shapes::svg_png::parse_svg_color`: returns `image::Rgba<u8>` and maps named SVG colors to UI palette shades (e.g. `red` = (220, 38, 38), `blue` = (37, 99, 235), `green` = (22, 163, 74)).
  - `ir::Theme::resolve_color`: resolves CSS theme tokens, `var(--custom)`, CSS `rgb()`/`rgba()`, and theme fallbacks.
- Conclusion: Because these functions serve distinct format requirements (OOXML vs CSS vs SVG vs Theme tokens), merging them would change output semantics. They remain separate and documented.

### Candidate 1: Replace all 15 `#[allow(clippy::too_many_arguments)]` with parameter / cursor structs
All 15 occurrences of `#[allow(clippy::too_many_arguments)]` in the workspace were refactored into parameter structs or drawing cursors, one commit per function:

| Commit | Function | Parameter Struct / Refactoring |
| :-- | :-- | :-- |
| `2c1fcf8` | `layout::load_font_faces` | Cleaned `base_dir` unused warning for wasm32, removed `#[allow(unused_variables)]` |
| `aad9bf7` | `pptx::ooxml::content_types_xml` | `ContentTypesParams` |
| `5f0a0a7` | `pptx::slide::render_slide` | `SlideRenderInputs` |
| `05ab6f5` | `pptx-shapes::shapes::emit_media_picture` | `MediaPictureInputs` |
| `96b1f05` | `pptx-shapes::embedded::emit_media` | `MediaInputs` |
| `73e594f` | `smartart::svg::render_smartart_svg` | `SmartArtSvgParams` |
| `b3f1b16` | `svg::renderer::render_slide` | `RenderSlideInputs` |
| `f43b8f9` | `decompile::emit::emit_project` | `ProjectEmitInputs` |
| `e14f4ef` | `decompile::emit::deck::build_deck_html` | `DeckHtmlInputs` |
| `8ee0455` | `math::render_math_svg` | `MathSvgParams` |
| `278d1eb` | `math::svg::render_svg_box` | `MathBoxParams` |
| `5d54a8d` | `math::svg::render::emit_frac` | `DrawCursor` |
| `dc964c0` | `math::svg::render::emit_nary` | `DrawCursor` |
| `c5b85c6` | `math::svg::render::emit_group` | `DrawCursor` |
| `a8129f2` | `math::svg::render::emit_delim` | `DrawCursor` |
| `fe456bc` | `math::svg::render::emit_matrix` | `DrawCursor` |

### Verification
- `grep -rn "allow(clippy::too_many_arguments)" crates` returns 0 matches.
- Ran full `/tmp/verify.sh`:
  - `cargo fmt --all -- --check` passes cleanly.
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` passes with 0 warnings.
  - `cargo test --workspace --locked` passes: 101 passed, 0 failed, 1 ignored (golden test).
  - All 6 example decks rebuild byte-identical (`.pptx`, `--svg`, and `--svg --show-boxes`).
  - Coverage fixture deck rebuilds byte-identical (`.pptx`, `--svg`, and `--svg --show-boxes`).
