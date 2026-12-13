# Clean-Code Improvement Plan

## Top-Level Overview

**Goal:** Improve code quality of the `presentlib` Rust workspace using the Martin clean-code principles (small single-purpose functions, no flag arguments, intention-revealing names, no magic numbers, DRY, Boy Scout Rule).

**Approach (audit-first, per user decision):**
1. Measure before changing: run clippy and gather real function-length / complexity data per crate.
2. Refactor only *verified* hotspots, one focused sub-task at a time, keeping behavior identical (snapshot and round-trip tests are the safety net).

**Non-goals:** No new features, no behavior or output changes, no changes to examples/, generated output, or snapshot files (a snapshot diff means a regression, not something to re-bless). No speculative abstractions.

**Baseline facts (verified in repo):**
- Workspace lints in [`Cargo.toml`](Cargo.toml) enable `too_many_lines`, `cognitive_complexity`, `todo`, `unimplemented`, `dbg_macro`; thresholds in [`clippy.toml`](clippy.toml) are 120 lines / complexity 25.
- CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`. Therefore no function over 120 lines should currently exist in lint-covered code; the explore pass's "~120 line" figure for `lower_element` is an estimate and must be verified.
- Only one `#[allow(clippy::too_many_arguments)]`, at `crates/presentlib-charts/src/chartex.rs:351`, already justified by a comment.

**Unverified candidates from the exploration pass (to be confirmed in sub-task 1):**

| Smell (skill code) | Location |
|---|---|
| Boolean flag args (F3) | `presentlib-math/src/omml.rs:141` `emit_run(.., normal, bold)`; `presentlib-smartart/src/ooxml/drawing.rs:152` `xfrm(flip_v, x, y, w, h)`; `presentlib-parse/src/html/table.rs:61` `covered_placeholder(covered_h, covered_v)`; `presentlib-charts/src/ooxml/series.rs:17` `show_flags(show_val, show_pct)` |
| Long argument lists (F1) | `presentlib-pptx-shapes/src/svg_png.rs:355` `fill_rect(img,x,y,w,h,c)`; `presentlib-charts/src/svg/common.rs:104` `value_label(x,y,v,color,theme,out)`; `presentlib-math/src/svg/render.rs:117` `emit_svg` |
| Large function (G30) | `presentlib-parse/src/html/lower.rs:66` `lower_element` |
| Magic numbers (G25) | `presentlib-pptx-shapes/src/svg_png.rs:100-101` (512.0, 8192) and `presentlib-cli/src/diagrams/media.rs:15`; `presentlib-svg/src/zoom.rs:259-264`; `presentlib-diagram/src/lib.rs:116` |
| Poor names (N1) | `presentlib-parse/src/html/chart.rs:447` `ce`; short names `s`, `sw`, `fc`, `sc` in `svg_png.rs:72-82` |
| Large files | `presentlib-pptx-shapes/src/svg_png.rs` (~675), `presentlib-pptx/src/slide.rs` (~800), `presentlib-diagram/src/layout/routing.rs` |

Explicitly **not** treated as defects: format-specific duplication between `ooxml/` and `svg/` emitters (different output formats), geometric short names (`w`, `h`, `px`) in tight numeric code, test-only `unwrap/expect/panic`.

---

## Sub-Tasks

### 1. Audit: measure and confirm hotspots
- **Intent:** Replace estimates with measured data so later sub-tasks target real problems only.
- **Expected Outcomes:** A short findings section appended to this file listing verified hotspots (file:line, measured length, which smell) and dropping false positives. Baseline clippy/test results recorded.
- **Todo List:**
  1. Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked`, `cargo test --workspace --locked`; record baseline (must be green before any refactor).
  2. Run clippy with temporarily lowered thresholds (e.g. `-W clippy::too_many_lines -W clippy::cognitive_complexity -W clippy::too_many_arguments -W clippy::fn_params_excessive_bools -W clippy::struct_excessive_bools` and `too-many-lines-threshold = 60`, passed via a temporary `CLIPPY_CONF_DIR` or a scratch copy — do not commit config changes) to list functions over 60 lines or with high complexity per crate.
  3. Confirm or discard each candidate in the table above by reading the actual code (`lower_element`, flag-arg functions, magic numbers).
  4. Get line counts of source files (excluding tests) to confirm which files are genuinely oversized and whether they mix responsibilities (SRP), not just length.
  5. Write verified results into a "Audit Findings" section and re-order/remove sub-tasks 2–6 accordingly.
- **Relevant Context:** [`Cargo.toml`](Cargo.toml) `[workspace.lints]`, [`clippy.toml`](clippy.toml), `.github/workflows/ci.yml`; skill smell catalog `~/.bob/skills/clean-code-skill/cheatsheet.md`.
- **Status:** [x] done (see Audit Findings below)

### 2. Replace boolean flag arguments with named types
- **Intent:** Flag arguments hide meaning at call sites (`emit_run(.., true, false)`) and signal a function doing more than one thing.
- **Expected Outcomes:** Verified flag-arg functions take a small struct or enum with self-describing fields/variants; call sites read clearly; output byte-identical.
- **Todo List:**
  1. For each verified function (`emit_run`, `xfrm`, `covered_placeholder`, `show_flags`, plus any found by `fn_params_excessive_bools` in sub-task 1), introduce the narrowest local type (private to the module unless shared).
  2. Update all callers (use `FindReferencingSymbols`).
  3. Run crate tests and snapshot tests for each touched crate; no snapshot may change.
- **Relevant Context:** `crates/presentlib-math/src/omml.rs`, `crates/presentlib-smartart/src/ooxml/drawing.rs`, `crates/presentlib-parse/src/html/table.rs`, `crates/presentlib-charts/src/ooxml/series.rs`.
- **Status:** [x] done for `omml.rs`, `render.rs`, `html/table.rs`, `codeblock.rs`, `ooxml/series.rs`, `smartart/ooxml/drawing.rs`, `diagram/layout/routing.rs`. Remaining flag args listed under "Remaining work" below.

### 3. Group long parameter lists into cohesive parameters
- **Intent:** Reduce 5–6 argument functions where the arguments naturally form one concept (rectangle, anchor point).
- **Expected Outcomes:** Verified long-argument functions take a geometry value (e.g. rect/point) instead of loose floats; no new abstractions beyond what a function needs. Leave `chartex.rs:351` as is (already justified).
- **Todo List:**
  1. From audit, select only functions where an existing IR/geometry type can be reused before inventing one (search existing `Rect`/`Point`-like types in `presentlib-ir` and `presentlib-layout`).
  2. Refactor `fill_rect`, `value_label`, `emit_svg` (and others the audit confirms), updating callers.
  3. Run crate tests plus `cargo clippy`.
- **Relevant Context:** `crates/presentlib-pptx-shapes/src/svg_png.rs`, `crates/presentlib-charts/src/svg/common.rs`, `crates/presentlib-math/src/svg/render.rs`.
- **Status:** [x] partially done (`svg_png.rs` `PixelRect`/`Pen`, `codeblock.rs` `RunStyle`, `routing.rs` `Inputs`, `omml.rs`, `render.rs` cursor). Remaining items under "Remaining work".

### 4. Extract magic numbers and improve names
- **Intent:** Make intent searchable and self-documenting (G25, N1).
- **Expected Outcomes:** Bare literals confirmed in the audit become named `const`s with a one-line reason; abbreviated non-geometric names (`ce`, style locals in `svg_png.rs`) renamed. Numeric results unchanged.
- **Todo List:**
  1. Introduce constants for PNG clamps (512.0 / 8192) once, shared between `svg_png.rs` and `presentlib-cli/src/diagrams/media.rs` only if they truly represent the same rule; otherwise keep separate.
  2. Name the ellipse multipliers in `zoom.rs` and bounds in `diagram/src/lib.rs` if the audit confirms they are unexplained.
  3. Rename `ce` → descriptive name in `html/chart.rs`; rename `s/sw/fc/sc` in `svg_png.rs` if the scope is larger than a few lines.
  4. Run tests and clippy.
- **Relevant Context:** files listed above.
- **Status:** [x] done for the files listed in "Genuine bare literals" (consts added in `omml.rs`, `render.rs`, `svg_png.rs`, `extras.rs`, `table.rs`, `sequence.rs`; `ce` renamed to `entry_el`).

### 5. Decompose verified long/complex functions
- **Intent:** Apply "small, do one thing, one level of abstraction" and the Stepdown Rule to functions the audit measures as over ~60 lines or high complexity.
- **Expected Outcomes:** `lower_element` (if verified) becomes a thin dispatcher calling per-element helpers; other verified hotspots similarly split. No function newly exceeds clippy thresholds. Behavior identical.
- **Todo List:**
  1. Take hotspots in descending order of measured size/complexity from the audit.
  2. For each: confirm existing tests cover it (add a characterization test only where coverage is missing, before refactoring).
  3. Extract helpers with intention-revealing names; keep the public signature unchanged.
  4. Run tests for the crate after each function.
- **Relevant Context:** `crates/presentlib-parse/src/html/lower.rs:66`, others TBD by audit.
- **Status:** [x] done for `lower_element`, `emit_svg`, `parse_raw_cell`, `parse_cell_overlays`, `parse_chart_spec`, `apply_series`, `build_ooxml_chartex`, `render_chartex_svg`, `draw_data_table`, `connector_shape`, `plan_gaps`, `render_pptx_bytes`, `build_deck_html`, `emit_slide`, `verify_roundtrip`, leaf collectors in `verify.rs`.

### 6. Split oversized modules only where responsibilities are mixed
- **Intent:** Address SRP/cohesion for files the audit shows hold more than one responsibility; do not split purely by line count.
- **Expected Outcomes:** For each qualifying file (candidates: `svg_png.rs`, `pptx/src/slide.rs`, `diagram/src/layout/routing.rs`) a module split with unchanged public API (re-exports as needed). If a file is cohesive, it is left alone and noted in the plan.
- **Todo List:**
  1. Read each candidate and list its responsibilities (e.g. rasterization primitives vs. SVG parsing vs. path flattening in `svg_png.rs`).
  2. Decide split or leave; record the decision here.
  3. Move code into submodules without logic edits; run tests and clippy after each move.
- **Relevant Context:** candidate files above; follow existing submodule conventions (e.g. `crates/presentlib-decompile/src/emit/` is a well-factored example).
- **Status:** [x] done. Split `diagram/src/layout/routing.rs` into `routing/{mod,geometry,sizing,gaps,plan}.rs` and `pptx/src/ooxml.rs` into `ooxml/{mod,content_types,relationships,properties,theme,layouts,slide}.rs`. Left `svg_png.rs`, `ir/src/document.rs`, `math/src/parser.rs`, `parse/src/css.rs` intact (cohesive: one data model / one single-pass parser / one grammar).

### 7. Final validation
- **Intent:** Prove the cleanup changed no behavior and introduced no lint regressions.
- **Expected Outcomes:** `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` all pass; no snapshot files modified; `git diff` contains only intended refactors.
- **Todo List:**
  1. Run the three CI commands.
  2. Confirm `git status` shows no changed snapshot/fixture files.
  3. Add a CHANGELOG entry only if the project convention requires one for internal refactors (check `CHANGELOG.md` style first).
- **Relevant Context:** `.github/workflows/ci.yml`, `CONTRIBUTING.md`.
- **Status:** [x] done. After passes 1 and 2 and the splits: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` all pass. Only `.rs` files changed (50 files); no snapshot or fixture files modified. No CHANGELOG entry added (internal refactor only).

---

## Audit Findings (sub-task 1, verified)

**Baseline (before any refactor):** `cargo clippy --workspace --all-targets --locked -- -D warnings` passes. `cargo test --workspace --locked` passes (1 ignored: `pipeline_output_matches_golden_manifest`, host-font dependent). The disk was full (115 MiB free, `target/` = 51 GB), so `target/debug/incremental` (~11 GB) was deleted with user approval. Run tests with `env CARGO_INCREMENTAL=0 cargo test --workspace --locked` to avoid regrowing it.

**Method:** clippy with a scratch config in `/tmp/clippy-audit/clippy.toml` (lines 50, complexity 12, args 4, bools 1), passed via `CLIPPY_CONF_DIR`. The repo's `clippy.toml` was not modified. About 300 warnings, mostly 5-6 argument functions and 50-90 line functions, so the code is clean by CI's thresholds (120 lines / complexity 25).

**Corrections to the exploration pass:**
- `MAX_PNG_SIDE_PX = 8192` in `presentlib-cli/src/diagrams/media.rs:15` is already a named const. The `512.0` clamp in `svg_png.rs:100-101` is a separate fallback-raster limit, so the two should not be merged.
- Most "magic number" hits are already named consts (`RADIAL_SPOKE_HEIGHT_RATIO`, `VENN_OFFSET_RATIO_LARGE`, `ASST_TRUNK_OFFSET_RATIO`, `FUNNEL_MAX_INSET_RATIO`, `SUPERSCRIPT_LIFT_RATIO`). `diagram/src/lib.rs:116` is inside a test assertion.
- `fill_polygon`, `cubic` and `cell_borders` were not flagged as long. `lower_element` measured 118 lines, but it is a flat dispatch `match` where only a few arms are large.
- `svg_png.rs` is 674 lines and `pptx/src/slide.rs` is not in the top 15 (not ~800). The largest non-test files are `diagram/src/layout/routing.rs` 869, `pptx/src/ooxml.rs` 863, `ir/src/document.rs` 785, `math/src/parser.rs` 750, `parse/src/html/lower.rs` 749.

**Verified hotspots:**

| Smell | Location (measured) |
|---|---|
| Functions over 100 lines | `math/src/svg/render.rs:117` `emit_svg` (106 lines, 6 args); `parse/src/html/table.rs:596` (105); `pptx/src/lib.rs:66` (102); `cli/src/diagrams/protocol.rs:151` (98); `cli/src/diagrams/mod.rs:77` (97); `parse/src/html/smartart.rs:109` (94, complexity 15); `decompile/src/emit/deck.rs:27` (91, complexity 17); `parse/src/html/tokenizer.rs:150` (90); `charts/src/chartex.rs:231` (88 lines, 7 args, complexity 13) |
| Highest cognitive complexity | `ir/src/smartart.rs:169` (23); `diagram/src/flowchart.rs:126` (19); `decompile/src/text.rs:194` (18, 5 args); `decompile/src/verify.rs:179` (18); `decompile/src/emit/deck.rs:27` (17); `smartart/src/svg.rs:396` (16) |
| Flag arguments (more than 1 bool) | `math/src/omml.rs:31` `emit_fallback_run(.., italic, bold, ..)` (7 args); `omml.rs:141` `emit_run(.., normal, bold)`; `omml.rs:273`; `math/src/svg/render.rs:565`; `charts/src/ooxml/series.rs:17` `show_flags` and `:27`; `charts/src/svg/common.rs:237`; `diagram/src/layout/routing.rs:147` and `:219` (7 args); `layout/src/measure.rs:240`; `svg/src/text.rs:239` (7 args); `pptx-shapes/src/codeblock.rs:44` (7 args); `pptx-shapes/src/table.rs:194`; `pptx-shapes/src/text_body.rs:82` and `:132`; `parse/src/html/table.rs:61` `covered_placeholder` |
| Bool-heavy structs | `pptx-core/src/lib.rs:22`, `decompile/src/text.rs:13`, `cli/src/commands/decompile.rs:13` (more than 3 bools each; these may be plain option/CLI structs, so check before changing) |
| Highest arg counts (7) | `math/src/omml.rs:31`, `:221`, `:273`; `charts/src/svg/common.rs:167`, `:363`; `charts/src/svg/combo.rs:190`; `charts/src/svg/extras.rs:212`; `charts/src/svg/mod.rs:28`; `diagram/src/layout/emit.rs:80`; `smartart/src/layout/hierarchy.rs:207`; `layout/src/text.rs:156`; `pptx-shapes/src/shapes/connector.rs:202`; `pptx-shapes/src/table.rs:362`; `pptx-shapes/src/zoom.rs:165`; `decompile/src/emit/leaf.rs:262` |
| Duplicated threaded params | `emit_fallback_runs` in `math/src/omml.rs:57` passes `(fs, clr, baseline, bold, out)` through every recursive call, and `emit_svg` threads `(x, y, fs, paint, out)`. A small context struct per module is the natural fix. |
| Names | `ce` in `parse/src/html/chart.rs:68-99` (a loop-local `Element`; rename to something like `entry_el`). Not worth touching: `cx`, `em`, `w`, `h`, `fs`, `px` in geometry code. |
| Genuine bare literals | `math/src/svg/render.rs:312` `fs * 0.22`; `omml.rs:97-114` baseline values `30000` / `-25000` (superscript/subscript shifts, repeated 4 times); `pptx-shapes/src/svg_png.rs:100-101` (512.0, clamps 16.0, 8.0, scale 2.0) and `:259-264` (play-triangle ratios); `charts/src/svg/extras.rs:10` `0.42`; `parse/src/html/table.rs:188` `0.48`; `diagram/src/sequence.rs:398` `0.28` |

**Decisions made from the audit:**
- Sub-tasks 2 and 3 are merged in practice for `math/src/omml.rs`, because `emit_fallback_run`, `emit_run` and `emit_fallback_runs` share the same flags and thread the same parameters. Handle them together with one small style struct (bold / italic / baseline), which removes both the bool args and the long arg lists.
- Sub-task 3: do not mass-refactor all ~190 "too many arguments" warnings (many are `out: &mut String` plus geometry, idiomatic in the emitters). Limit it to functions with 7 args and to those already touched in sub-task 2.
- Sub-task 4: limit to the genuine bare literals listed above; skip already-named constants.
- Sub-task 5: start with `lower_element` (extract the `zoom`, `grid`, `math`, `diagram`, `chart` arms into `lower_*` helpers, matching the existing `lower_text_element`/`lower_shape` pattern), then `emit_svg`, then the other functions over 100 lines in order of measured length.
- Sub-task 6: only `routing.rs` (869) and `ooxml.rs` (863) are plausible; read them before deciding whether they mix responsibilities. `svg_png.rs` (674) is likely cohesive and should be left alone unless it clearly mixes parsing with rasterization.

## Progress: parallel pass 1 (sub-tasks 2-5)

Validated after the pass: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked` all pass. No snapshot or fixture files changed (`git status` shows only the 17 refactored source files plus this plan).

## Progress: parallel pass 2 and module splits

Pass 2 covered the items left after pass 1: `Stacking` enum for `bar_axis_max`, `Point`/`TickAxis`/`SideMaxes` for the chart helpers, `ShowFlags` for `dlbls_el`; long functions in `cli/src/diagrams/*`, `parse/src/html/{smartart,tokenizer,deck,includes}.rs`, `ir/src/smartart.rs`, `diagram/src/flowchart.rs`, `smartart/src/svg.rs`, `decompile/src/{text,chart,layout_infer}.rs`, `decompile/src/emit/chart.rs`; flag args and long arg lists in `pptx-shapes/src/{table,text_body,zoom}.rs` and `shapes/connector.rs`, `layout/src/measure.rs`, `svg/src/{text,zoom,composites}.rs`. Two fixes were needed after the build: a wrong type name (`Token` vs `CodeToken`) and an 8-argument helper in `svg/src/composites.rs` (replaced by a `DataBar` struct, plus an `overlay_color` helper that removed three copies of the same fallback).

### Left as is, by decision
- `plan_gaps`/`gap_labels` (one `horizontal` bool each), `message`/`note` in `diagram/src/sequence.rs`, `emit_highlight_bands`/`emit_code_text` in `codeblock.rs` (grouping needs a parameter struct that touches several callers and is not clearly better).
- `ParsedTextBody` in `decompile/src/text.rs` (4 bools, but a plain output record).
- Cosmetic leftovers: a few bare ratios in `pptx-shapes/src/table.rs` (0.35, 0.3, 0.2, 0.1) and in `svg/src/composites.rs`.
