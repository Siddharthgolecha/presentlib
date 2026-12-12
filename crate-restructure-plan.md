
> **Implementation notes (all five sub-tasks done):**
> - Sub-task 1: the wasm manifest comment was added without running the `workspace = true` experiment.
> - Sub-task 2: the module is named `text_body`, not `text`, because `pptx-shapes` already has a `shapes::text` module. Only `build_notes_tx_body` is exported.
> - Sub-task 3: the loader is `presentlib_parse::{load_template, parse_template, TemplateError}`. `match_placeholder_in_layout` stayed in `ir` with the lookup methods. The snapshot test and snapshot file moved to `crates/presentlib-parse/tests/`.
> - Sub-task 4: used `xml_escape_with_apos(s, "'")`, which leaves apostrophes literal like the old chain, so output is unchanged.
> - Sub-task 5: layering section added to `docs/rust-architecture.md`, linked from `CONTRIBUTING.md`.
> - Validation: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo check -p presentlib-wasm --target wasm32-unknown-unknown` all pass.
> - Not run: the `presentlib-py` maturin build, and the `golden` test marked `#[ignore]` (host font-metric dependent).

# Crate restructure plan

## Top-Level Overview

**Goal:** tighten the workspace crate structure without a wholesale reshuffle. The dependency layering is already sound (no cycles, no backward dependencies), so the work is a set of targeted fixes found during review.

**Scope (confirmed with the user):**
1. Delete the unused template re-export in `presentlib-pptx-core`.
2. Fold `presentlib-pptx-text` into `presentlib-pptx-shapes` (4 pptx crates become 3).
3. Move the `.pptx`/`.potx` template loader out of `presentlib-ir` into `presentlib-parse`.
4. Replace the one duplicated hand-rolled XML escape chain with the shared helper.
5. Fix doc inaccuracies and document the layering.

**Non-goals:**
- Merging `pptx-core` or `pptx-shapes` into `presentlib-pptx`. `shapes` depends on `core`, and `pptx` depends on `shapes`, so merging `core` into `pptx` would create a cycle. The `shapes`/`pptx` split keeps the facade (assembly, ZIP, animations) apart from the emitters.
- Changing `presentlib-wasm`'s `presentlib-parse` dependency to `workspace = true` (see sub-task 1).
- Touching `presentlib-decompile`'s HTML/CSS escapers. They escape for a different target (HTML, and `{{` neutralisation) and are not duplicates.
- Creating a new `presentlib-template` crate.

**Approach:** five independent sub-tasks, each leaving the workspace building and the tests passing. Run `cargo build --workspace`, `cargo test --workspace` and `cargo clippy --workspace --all-targets` after each one. The wasm target needs its own check (see sub-task 3).

**Findings from review that shaped this plan:**
- `pptx-text` is a single `lib.rs`. Its callers are `pptx-shapes` and one call in `pptx/slide.rs`. Every dependency `pptx-text` has, `pptx-shapes` already has.
- `pptx-core/src/template.rs` is `pub use presentlib_ir::template::*`, and nothing imports `presentlib_pptx_core::template`.
- `presentlib-ir` depends on `zip` and `quick-xml` only for `template.rs`. `Deck` holds `Option<Arc<TemplatePackage>>`, so the data struct has to stay in `ir`.
- `presentlib-ir` declares `serde_json`, and no use of it was found in `ir/src` or `ir/tests` (to be confirmed by building).
- Escaping: `presentlib-xml::El` escapes through `quick-xml`, and `presentlib_ir::text::xml_escape` serves the SVG/OMML string builders. These are different jobs, not duplicates. The one real duplicate is the `.replace` chain at `parse/src/html/lower.rs` line 276.

---

## Sub-Tasks

### 1. Trivial cleanups

**Intent:** remove dead code and fix documentation errors before the structural changes, so later diffs stay focused.

**Expected Outcomes:**
- `presentlib-pptx-core` no longer has a `template` module.
- `presentlib-ir` no longer lists an unused dependency.
- `docs/rust-architecture.md` lists each crate once.
- The `presentlib-wasm` manifest explains its raw path dependency.

**Todo List:**
1. Delete `crates/presentlib-pptx-core/src/template.rs` and the `pub mod template;` line in `crates/presentlib-pptx-core/src/lib.rs`.
2. Remove `serde_json` from `crates/presentlib-ir/Cargo.toml`. Run `cargo build -p presentlib-ir --all-targets` to confirm nothing needs it, and restore it if something does.
3. In `docs/rust-architecture.md`, remove the duplicate `presentlib-charts` row (line 10 is the short version, line 19 the detailed one; keep the detailed one, or merge them into one row at line 10).
4. In `crates/presentlib-wasm/Cargo.toml` line 15, add a short comment: the dependency is a raw path because `default-features = false` is needed to drop the QuickJS `script` feature and cannot be combined with the workspace entry.
5. Update the `pptx-core` module list in `docs/rust-architecture.md` line 41 (`template` removed).

**Relevant Context:**
- `crates/presentlib-pptx-core/src/lib.rs` (lines 7-9 declare the modules)
- `crates/presentlib-wasm/Cargo.toml`
- `docs/rust-architecture.md`
- Before editing the wasm manifest comment, confirm the claim: `cargo metadata` or a build with `workspace = true` plus `default-features = false` should show the warning or error. Word the comment according to what you observe.

**Status:** [x] done

---

### 2. Fold `presentlib-pptx-text` into `presentlib-pptx-shapes`

**Intent:** remove a one-file crate whose only consumers are `shapes` and one call in the facade, and shrink the public API of an internal crate.

**Expected Outcomes:**
- `presentlib-pptx-text` no longer exists.
- Its code lives in `presentlib-pptx-shapes` as a `text` module.
- Only `build_notes_tx_body` (used by `pptx/src/slide.rs`) is exported from `presentlib-pptx-shapes`. `RunStyle`, `body_pr`, `line_spacing`, `build_run_xml` and `build_rich_run_xml` become `pub(crate)`.
- No behaviour change. Generated `.pptx` output is byte-identical (existing snapshot tests pass).

**Todo List:**
1. Move `crates/presentlib-pptx-text/src/lib.rs` to `crates/presentlib-pptx-shapes/src/text.rs`. Add `mod text;` to `presentlib-pptx-shapes/src/lib.rs`, with a module doc line noting that text emission is a leaf helper used by the shape emitters and must not depend on them.
2. Rewrite imports in the shapes files that use `presentlib_pptx_text`: `shapes/text.rs`, `shapes/geometry.rs`, `codeblock.rs` and `table.rs`. The new form is `crate::text::...`.
3. In `presentlib-pptx-shapes/src/lib.rs`, re-export only `build_notes_tx_body` (`pub use crate::text::build_notes_tx_body;`). Update `presentlib-pptx/src/slide.rs` line 15 to import it from `presentlib_pptx_shapes`.
4. Reduce visibility to `pub(crate)` on everything else that was `pub` in the old `lib.rs`. Fix any dead-code warnings this exposes.
5. Remove `presentlib-pptx-text` from the `[dependencies]` of `presentlib-pptx-shapes` and `presentlib-pptx`, from `members` and `[workspace.dependencies]` in the root `Cargo.toml`, and delete `crates/presentlib-pptx-text/`.
6. Add the dependencies `text` needed that `shapes` lacks. The review found none: `ir`, `xml`, `layout`, `style` and `math` are already in `shapes`.
7. Update `docs/rust-architecture.md` (the crate table lines 21 and 42, and the `shapes` modules row) and `docs/extending.md` if it mentions the text crate. Add a CHANGELOG entry.

**Relevant Context:**
- `crates/presentlib-pptx-text/src/lib.rs` (public items: `RunStyle`, `build_rich_run_xml`, `body_pr`, `build_run_xml`, `build_tx_body`, `line_spacing`, `build_notes_tx_body`)
- `crates/presentlib-pptx-shapes/Cargo.toml` and `src/lib.rs`
- `crates/presentlib-pptx/src/slide.rs`
- The 15 files matching `presentlib_pptx_(core|text|shapes)` are listed by `grep` in the repo.
- The `pptx-text` crate has no tests of its own, so none need to move.

**Status:** [x] done

---

### 3. Move the template loader from `presentlib-ir` to `presentlib-parse`

**Intent:** keep the IR crate pure data, so it no longer depends on `zip` and `quick-xml`.

**Expected Outcomes:**
- `presentlib-ir` keeps the `TemplatePackage`, `TemplatePlaceholder`, `TemplateSlideLayout` and `TemplateZipEntry` data types and the lookup methods (`apply_to_theme`, `find_layout`, `resolve_slide_layout`, `find_placeholder`).
- The ZIP/XML loading code (about 600 lines of private helpers, `from_bytes`, `load`) and `TemplateError` live in `presentlib-parse`.
- `presentlib-ir` no longer depends on `zip` or `quick-xml`. `thiserror` stays, because `units.rs` uses it.
- `TemplatePackage` loading is exposed as free functions in `presentlib-parse`, because inherent methods cannot be defined outside the type's crate.

**Todo List:**
1. Create `crates/presentlib-parse/src/template.rs` (or `template/mod.rs`) and move into it the private parsing helpers, `TemplateError`, and the bodies of `from_bytes` and `load`. Expose them as `parse_template(bytes: &[u8])` and `load_template(path: &Path)` (or similar names), both returning `Result<TemplatePackage, TemplateError>`. Build the struct from its public fields.
2. In `presentlib-ir/src/template.rs`, keep only the data types and the four lookup methods. `match_placeholder_in_layout`, which `find_placeholder` uses, is private to `template.rs` today and must stay in `ir` with it. Check which helpers are shared and keep them in `ir` if both sides need them.
3. Update `presentlib-ir/src/lib.rs` to stop re-exporting `TemplateError`.
4. Add `zip` to `presentlib-parse/Cargo.toml`. Remove `zip` and `quick-xml` from `presentlib-ir/Cargo.toml`.
5. Update callers:
   - `presentlib-parse/src/html/mod.rs` line 108 (`TemplatePackage::load`).
   - `presentlib-parse/src/lib.rs` line 28 (`Template(#[from] ...)` must use the new `TemplateError`).
   - `presentlib-pptx/src/tests/mod.rs` line 434 and `presentlib-pptx/src/snapshot_tests.rs` line 41 (both call `from_bytes`; `presentlib-pptx` already has `presentlib-parse` as a dev-dependency).
6. Move `crates/presentlib-ir/tests/template_snapshots.rs` to `crates/presentlib-parse/tests/`. Keep the `#[path = "../../../test-support/snapshot.rs"]` line (same depth). Move the `template_package` snapshot file to wherever `test-support/snapshot.rs` expects it for the new crate, and update the `cargo test -p` hint in the file header.
7. Check the wasm build: `presentlib-wasm` uses `presentlib-parse` with `default-features = false`. Confirm `cargo check -p presentlib-wasm --target wasm32-unknown-unknown` (or the project's wasm build script) still passes. `zip` is already in the wasm dependency tree through `ir`, so this is a confirmation, not an expected problem.
8. Update `docs/rust-architecture.md` (`ir` and `parse` module rows) and add a CHANGELOG entry.

**Relevant Context:**
- `crates/presentlib-ir/src/template.rs` (data types lines 32-69; loader from line 71 on)
- `crates/presentlib-ir/src/document.rs` line 632 (`Deck.template_pkg: Option<Arc<TemplatePackage>>`), which is why the data types stay in `ir`
- `crates/presentlib-ir/tests/template_snapshots.rs` and `test-support/snapshot.rs`
- Consumers of `TemplatePackage` data (unaffected, they only read fields): `layout/src/extract.rs`, `style/src/lib.rs`, `pptx/src/package.rs`, `pptx/src/ooxml.rs`
- Risk: `Theme::apply_template_theme` and `Color` stay in `ir`, so no cycle is created (`parse` already depends on `ir`).
- Semver note: this is a public API change for `presentlib-ir` and `presentlib-parse`. The workspace is at 0.2.0, so call it out in the CHANGELOG.

**Status:** [x] done

---

### 4. Replace the duplicated XML escape chain

**Intent:** remove the one real escaping duplicate so the codebase has a single string-escaping helper for XML/SVG.

**Expected Outcomes:**
- `crates/presentlib-parse/src/html/lower.rs` (around line 276) uses `presentlib_ir::text::xml_escape` or `xml_escape_with_apos` instead of the four chained `.replace` calls.
- Behaviour is unchanged for existing tests.

**Todo List:**
1. Compare behaviour first: the current chain escapes `&`, `"`, `<` and `>` but not `'`. `xml_escape` also escapes `'` (to `&apos;`). The value is written inside a double-quoted attribute, so apostrophes were safe unescaped.
2. Decide per what tests show: if replacing changes any snapshot or test output, either use `xml_escape_with_apos(s, "'")` (leaves the apostrophe as-is) or keep the original chain and drop this sub-task.
3. Make the replacement and run the `presentlib-parse` tests plus the workspace tests.

**Relevant Context:**
- `crates/presentlib-parse/src/html/lower.rs` lines 275-281
- `crates/presentlib-ir/src/text.rs` lines 5-24
- `crates/presentlib-svg/src/escape.rs` shows the existing pattern for the `&#39;` variant.
- Leave `crates/presentlib-decompile/src/emit/format.rs` alone (different target, adds `{{` handling).

**Status:** [x] done

---

### 5. Document the layering

**Intent:** make the dependency rules explicit so future changes don't erode them. The review found no CONTRIBUTING guidance on layering.

**Expected Outcomes:**
- `docs/rust-architecture.md` describes the layers and the rule that dependencies only point downward.
- `CONTRIBUTING.md` links to that section.

**Todo List:**
1. Add a "Layering" section to `docs/rust-architecture.md`: `ir`/`xml` at the base; `style`, `math`, `diagram`, `charts`, `smartart`, `script` and `parse` above; `layout` above those; `pptx-core` then `pptx-shapes` then `pptx`, plus `svg`; `decompile`; then `cli`, `py` and `wasm`.
2. State the rules: no crate may depend on a crate in a higher layer, `ir` holds data only (no file-format I/O), and the three `pptx-*` crates are internal and only `presentlib-pptx` is a public API.
3. Add a pointer in `CONTRIBUTING.md`.
4. Re-check the whole of `docs/rust-architecture.md` against the final crate list after sub-tasks 1-3.

**Relevant Context:**
- `docs/rust-architecture.md` (crate table lines 5-28, module table lines 34-50)
- `CONTRIBUTING.md`
- Real dependency graph: see each `crates/*/Cargo.toml`. Before writing the layer list, re-derive it from the manifests after sub-tasks 2 and 3, because both change it.

**Status:** [x] done

---

## Suggested order and validation

Order: 1, 2, 3, 4, 5. Sub-tasks 2 and 3 are independent of each other and could be swapped. Sub-task 5 should be last because it describes the final state.

Validation after each sub-task (run from the workspace root):
- `cargo build --workspace`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets` (the workspace sets lints such as `too_many_lines` and `match_same_arms`, and they must stay clean)
- Sub-task 3 additionally: the wasm build check described above.
- If the Python bindings are part of the normal check, confirm `presentlib-py` still builds.
