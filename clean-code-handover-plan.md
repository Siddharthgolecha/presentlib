# Clean-code handover plan

Continuation of `clean-code-restructure-plan.md` (read its "Progress Notes" first). Branch: `refactor/clean-code`.

## Where things stand

- Sub-tasks 0-6 and most of 7-8 of the restructure plan are done and committed. Public APIs and crate names are unchanged.
- A workspace lint policy now exists (`[workspace.lints]` in `Cargo.toml`, thresholds in `clippy.toml`, every crate opts in with `[lints] workspace = true`).
- The tree is green: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` (78 tests) all pass, and the 6 example decks rebuild to byte-identical `.pptx` files.
- 10 functions are over the lint thresholds. Each carries a `#[expect(clippy::too_many_lines, reason = "...")]` (or `cognitive_complexity`) attribute. **Your job is to remove those attributes by refactoring the function**, not to add more. `#[expect]` fails the build with "unfulfilled lint expectation" once the function is short enough, so the compiler tells you when you can delete the attribute.

## Ground rules (same as before)

1. **Behavior-preserving only.** Move code before cleaning it. No public API changes, no new features.
2. **One function (or one tightly related group) per commit.**
3. **Prove equivalence before and after every refactor** with a temporary snapshot test (see "Verification recipe"). Remove the snapshot test before committing.
4. End each step with:
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets --locked -- -D warnings`
   - `cargo test --workspace --locked`
5. Never silence a lint with `#[allow]`. Use `#[expect(..., reason = "...")]` only if the user agrees, and prefer fixing.
6. Do not stage unrelated files. The working tree may contain docs/CHANGELOG/CI edits that are not part of this work. Use `git add <paths>`, not `git add -A`.
7. Do not lower thresholds or add lints without asking the user.

## Verification recipe

The test suite is thin, so equivalence is proven by snapshots. Pattern used so far:

1. Write a temporary test (an integration test in `crates/<crate>/tests/tmp_*.rs`, or a `#[cfg(test)] mod tmp_snap` inside the file for private functions) that feeds many inputs to the function and writes the `Debug`/string output to the path in `SNAP_OUT`.
2. Run it on the **original** code: `SNAP_OUT=/tmp/x_before.txt cargo test -p <crate> tmp_`. If you have already edited code, `git stash -u` first, run, then `git stash pop`.
3. Refactor, run again with `SNAP_OUT=/tmp/x_after.txt`, then `cmp /tmp/x_before.txt /tmp/x_after.txt`.
4. Delete the temporary test. Check `git status` shows no `tmp_` files.

Pitfalls seen:
- `cargo fmt --all` reformats your temporary test; do string edits to it *before* running fmt or re-read it afterwards.
- A snapshot that walks the repo (`crates/`, `docs/`) will include the files you are editing. Exclude them or capture the baseline from stashed code.
- macOS `sed -i` needs `-i ''` and cannot match `\n`. Use Python for multi-line edits.
- Rule order matters in tokenizer-style code. Keep the original priority order exactly.

End-to-end check for pipeline code: rebuild the example decks and compare with the baseline.

```sh
mkdir -p /tmp/psnap_new
for n in charts_gallery data_driven hello smartart_gallery v021_features v02_features; do
  ./target/debug/presentlib build examples/$n.html -o /tmp/psnap_new/$n.pptx >/dev/null 2>&1
  cmp -s /tmp/psnap_new/$n.pptx /tmp/dsnap/pptx/$n.pptx && echo "$n identical" || echo "$n DIFF"
done
```

`/tmp/dsnap/pptx/*.pptx` were built from the original binary and may not survive a reboot. If missing, regenerate them from commit `23dc371` (`git stash -u; git checkout 23dc371 -- .; cargo build -p presentlib-cli`, or use a separate `git worktree`) before changing anything.

Decompile has its own snapshot (81 files from 6 decks x 3 layout modes in `/tmp/dsnap/before/`). The example decks contain **no tables, no video/audio pictures and no unparseable graphic frames**, so those branches are unverified by snapshots. Add a fixture deck with a table and media before touching `decompile::table` or `decompile/slide/{pic,frame}.rs`.

## Phase A - remove the 10 `#[expect]` attributes

Find them with `grep -rn "expect(clippy::" crates`. Suggested order is easiest and best-covered first.

| # | Function | File | Lines | Suggested split | Coverage / how to verify |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 1 | `emit_node` | `crates/presentlib-svg/src/node.rs:32` | 128 | One emitter per node kind, like `charts::svg` | Example decks build SVG previews: `presentlib build examples/X.html -o /tmp/x.pptx --svg /tmp/svg_X` before and after, then `diff -r` the SVG directories |
| 2 | `emit_node` | `crates/presentlib-pptx-shapes/src/lib.rs:25` | 124 | One emitter per `NodeKind` | Example `.pptx` byte comparison |
| 3 | `emit_codeblock` | `crates/presentlib-pptx-shapes/src/codeblock.rs:67` | 152 | Frame/title bar, line numbers, token runs | Needs a fixture with `<codeblock>` in several languages, line numbers, highlights, dark/light |
| 4 | `rasterize_svg_fallback_png` and `parse_path_subpaths` | `crates/presentlib-pptx-shapes/src/svg_png.rs:369`, `:13` | 152 / 130 | Per-element draw step; per-path-command handler. The first also exceeds `cognitive_complexity` | Fixture of SVG paths (all commands, relative/absolute, arcs); compare PNG bytes |
| 5 | `from_bytes` and `parse_placeholders` | `crates/presentlib-ir/src/template.rs:80`, `:523` | 146 / 122 | Archive scan, theme, layouts, masters, placeholders | Needs a small template `.pptx` fixture; `pptx/src/lib.rs` already has one test that builds a template in memory. Compare `TemplatePackage` `Debug` output |
| 6 | `keywords` | `crates/presentlib-ir/src/highlight/lang.rs:36` | 148 | It is a data table. Either split per language into `const` slices, or keep the `#[expect]` with its reason | `highlight_code` snapshot recipe from commit `343e243` |
| 7 | two test fixtures | `crates/presentlib-style/src/lib.rs:612`, `crates/presentlib-pptx/src/lib.rs:658` | 183 / 152 | Long end-to-end tests. Split into smaller tests or helpers that build the fixture HTML; keep every assertion | Run the test before and after; assertions must be unchanged |

## Phase B - longer functions that the lint would flag at 60 lines

These do not block anything. They are the next candidates if the user wants more. Measured with `too-many-lines-threshold = 60` (clippy counts code lines, not comments/blank lines). All top-level or `impl` functions.

| Lines | Function location |
| :-- | :-- |
| 115 | `crates/presentlib-parse/src/html/inline.rs:48` (`collect_inline_spans`) |
| 112 | `crates/presentlib-parse/src/html/lower.rs:534` (`build_ir_node`) |
| 111 | `crates/presentlib-decompile/src/layout_infer.rs:182` (`absorb_cards`) |
| 104 | `crates/presentlib-layout/src/measure.rs:61` |
| 102 | `crates/presentlib-smartart/src/layout/builder.rs:128` |
| 102 | `crates/presentlib-decompile/src/table.rs:23` (`parse_table`; needs a table fixture first) |
| 100 | `crates/presentlib-parse/src/html/deck.rs:28`, `crates/presentlib-math/src/parser.rs:624` |
| 99 / 98 / 98 / 97 / 96 | `decompile/layout_infer.rs:325`, `diagram/sequence.rs:35`, `cli/commands/dev.rs:86`, `smartart/layout/matrix.rs:51`, `style/declarations/layout.rs:10` |
| 94-60 | roughly 45 more; regenerate the list with the command below |

Regenerate:

```sh
sed -i '' 's/^too-many-lines-threshold = 120/too-many-lines-threshold = 60/' clippy.toml
touch crates/presentlib-ir/src/lib.rs
cargo clippy --workspace --all-targets --locked -- -W clippy::too_many_lines 2>&1 | grep -A1 "too many lines"
git checkout clippy.toml   # restore the real threshold
```

Do not commit a lower threshold. Ask the user before ratcheting it down (a sensible path is 120 -> 100 -> 80 as Phase B progresses).

## Phase C - tests (recommended, ask the user first)

Permanent tests would make every refactor above safer. Highest value:

1. Snapshot-style tests for `charts::render_chart_svg` (all 15 kinds), `style::apply_declaration`, diagram layouts, `ir::highlight::highlight_code`, `pptx::ooxml::{content_types_xml, presentation_bundle_xml}`. Prefer small checked-in expected files over `contains` asserts. Use a tiny helper that rewrites expected files when `UPDATE_SNAPSHOTS=1`.
2. A fixture deck with a table, an image, a video/audio element and a codeblock, so `decompile` and `pptx-shapes` branches get covered.
3. `crates/presentlib-cli/tests/golden.rs` already hashes every SVG slide and PPTX part of the example decks against `tests/golden/manifest.txt`. The pipeline test is `#[ignore]`d because layout depends on installed fonts. **The checked-in manifest is stale**: 6 `[Content_Types].xml` hashes (one per deck) fail even on the original baseline commit `23dc371`, with the same sizes and the same actual hashes as the refactored branch, so the refactor did not cause it. Ask the user whether to regenerate it (`PRESENTLIB_UPDATE_GOLDEN=1 cargo test -p presentlib-cli --test golden -- --ignored`). Once it is regenerated and green, run it after every step in addition to the recipe above; it is the cheapest regression check available.

## Phase D - other known leftovers

- `charts::fmt_num`, `decompile::fmt_f` and `fmt_extent` look similar but have different tolerance/clamping. They are intentionally **not** merged. Do not merge them without a snapshot that proves identical output.
- HTML/CSS escapes in `decompile::emit::format` differ from `ir::text::xml_escape`. Also intentional.
- Colour parsing exists in several crates. Nobody has verified whether the implementations are equivalent. Investigate first; merge only where output is identical.
- `decompile::slide::sp::parse_sp` is 102 lines; split if desired.
- Existing `#[allow(clippy::too_many_arguments)]` on 15 functions (`pptx::ooxml::content_types_xml`, `pptx::slide`, `pptx-shapes::{shapes,embedded}`, `smartart::svg`, `svg::renderer`, `decompile::emit::{mod,deck}`, `math::{lib, svg::render x6}`). List them with `grep -rn "allow(clippy::too_many_arguments)" crates`. Replace each with a parameter struct, one function at a time. This is a good "next" task after Phase A because the compiler guides every call site.
- `crates/presentlib-layout/src/lib.rs:214` has `#[allow(unused_variables)] base_dir`. Check whether the parameter can be removed.
- `unwrap()` on a `Result` is used 169 times (mostly tests). Not linted; leave unless asked.
- The `unreachable_pub` (124 hits), `missing_debug_implementations` (12) and `let_underscore_drop` (14) lints were measured and **not** enabled because the volume would need its own PR.

## Lint policy reference

`Cargo.toml`:

```toml
[workspace.lints.rust]
unsafe_code = "forbid"
unused_qualifications = "warn"
rust_2018_idioms = { level = "warn", priority = -1 }

[workspace.lints.clippy]
too_many_lines = "warn"            # threshold 120, see clippy.toml
cognitive_complexity = "warn"      # threshold 25
dbg_macro = "warn"
todo = "warn"
unimplemented = "warn"
uninlined_format_args = "warn"
semicolon_if_nothing_returned = "warn"
items_after_statements = "warn"
match_same_arms = "warn"
redundant_clone = "warn"
```

CI already runs clippy with `-D warnings`, so every `warn` above is enforced on pull requests. `CONTRIBUTING.md` does not mention the lints yet; add two lines if the user wants it.
