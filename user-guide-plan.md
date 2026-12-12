# presentlib User Guide Plan

## Top-Level Overview

**Goal.** Write a multi-chapter user guide for presentlib. The guide teaches new users the fundamentals and gives experienced users a reference for advanced patterns. Each chapter is backed by complete, runnable examples.

**Locations.**
- Chapters: `docs/guide/*.md`
- Runnable examples: `examples/guide/`
- Navigation: a new "Guide" toctree in `docs/index.md`

**Approach.**
- The guide runs from fundamentals to advanced use. The order is getting started, layout, content, data visualization, data-driven decks, structure and polish, integration, quality and pitfalls, then end-to-end cookbook scenarios.
- Each chapter explains what an example does and why it matters, with only the key snippets inline. It links to the full file in `examples/guide/`.
- Chapters show before-and-after or alternative approaches where they clarify the benefit. One example is a hand-positioned slide against flex/grid layout. Another is a repeated slide against `p-for` with a component.
- Each chapter has a section on edge cases and gotchas, taken from the documented limitations.
- Nothing in the guide uses version-specific framing. Version history stays in `CHANGELOG.md`.

**Non-goals.**
- No changes to Rust code, the existing reference pages, or the existing examples.
- No new library features.

**Conventions (from the existing docs).**
- H1 page title, H2 sections and H3 subsections.
- A table of contents and a short intro at the top of each page.
- A "See also" section at the end that links to the reference pages.
- Fenced code blocks with language tags, and a technical, imperative tone.
- Backticks for tags, attributes, properties and paths.
- Relative links to `../../examples/guide/...` from chapters.
- Facts must come from the reference docs or from running the CLI. Do not invent behaviour.

**Validation for every example.**
- Run `presentlib lint <file> --strict` and `presentlib build <file> -o <out>.pptx`.
- A prebuilt CLI exists at `target/release/presentlib`.
- Use `presentlib build --svg <dir>` to check the layout visually.
- Python examples run against the `presentlib_rs` wheel, which is built per `docs/api-reference.md`.

**Tooling facts for implementers.**
- The docs site is Sphinx with the Shibuya theme. Build it with `sphinx-build -b html -c docs-assets docs /tmp/site/dev`.
- `docs/index.md` carries two toctrees, "Using presentlib" and "Contributing". New pages do not appear in navigation until they are added to a toctree.
- `scripts/rewrite-docs-links.sh` rewrites relative links on publish. Check how links that point outside `docs/` (for example `../../examples/...`) are handled before using them. Match how the existing pages reference `examples/`.
- The existing tests (`parse_snapshots`, `golden`) cover only the existing examples. New guide examples are validated by the lint and build commands above. Adding them to the Rust tests is out of scope unless the user asks.

---

## Sub-Tasks

### 1. Scaffold: navigation, conventions and examples folder
**Intent.** Set up the skeleton and settle the link and example conventions before any chapter is written.

**Expected Outcomes**
- `docs/guide/index.md` exists and lists all chapters with one-line summaries.
- `docs/index.md` has a new "Guide" toctree with the chapters in order.
- `examples/guide/` exists, and a short note records how examples are validated.
- Link handling to `examples/` is verified, either with the Sphinx build or by reading `scripts/rewrite-docs-links.sh`.

**Todo List**
1. Read `scripts/rewrite-docs-links.sh`, `docs-assets/`, and how `docs/README.md` links to `examples/`.
2. Decide the link form for chapter-to-example links and record it in the Relevant Context section of this plan.
3. Create `docs/guide/index.md` with the chapter list and a "how to read this guide" section for new and experienced users.
4. Add the Guide toctree to `docs/index.md`, placed before "Using presentlib" or between the two existing toctrees.
5. Create the empty `examples/guide/` folder structure for the later chapters. Skip any placeholder files that would fail lint.
6. Run the Sphinx build and confirm there are no new warnings.

**Relevant Context**
- `docs/index.md`
- `docs/README.md`
- `CONTRIBUTING.md` (docs section)
- `scripts/rewrite-docs-links.sh`
- `docs-assets/`
- `.github/workflows/docs.yml`

**Status** `[ ] pending`

---

### 2. Chapter 1: Getting started
**Intent.** Give a new user the mental model and a first working deck.

**Expected Outcomes**
- The page explains the HTML+CSS to native `.pptx` pipeline, the editable native objects, and the SVG preview.
- It walks through `init`, `dev`, `lint` and `build`.
- It covers `<deck>` attributes (`title`, `theme`, `size`) and the built-in themes and slide sizes.
- `examples/guide/01-first-deck.html` passes strict lint and build.

**Todo List**
1. Re-read `README.md`, `docs/api-reference.md` (CLI) and `docs/html-reference.md` (deck and slide attributes, themes, sizes).
2. Write `examples/guide/01-first-deck.html` as a small multi-slide deck with a title slide, a content slide and a theme choice.
3. Compare themes and sizes. Show a short table of `size` values and themes, and describe what changes between them, based on `docs/css-reference.md`.
4. Write `docs/guide/01-getting-started.md`. Include a "what you should see" description and the commands.
5. Add an edge-case section: `<style>` and `<script>` belong at deck level, `size` and `theme` belong on `<deck>`, and misspelt tags become generic containers.
6. Validate with lint (strict) and build.

**Relevant Context**
- `README.md`
- `docs/html-reference.md`
- `docs/api-reference.md`
- `examples/hello.html`

**Status** `[ ] pending`

---

### 3. Chapter 2: Layout and styling
**Intent.** Teach the layout model, which is the main source of leverage over manual PowerPoint placement.

**Expected Outcomes**
- The chapter covers `row`, `column`, `grid` and `stack`. It covers flex properties, `gap`, grid spans, absolute positioning with `z-index`, and percentage sizing.
- It covers theme tokens, `:root` CSS variables, gradients, borders, `border-radius` and `box-shadow`.
- One before/after comparison contrasts coordinate-style positioning with flex/grid layout.
- `examples/guide/02-layout.html` passes strict lint and build.

**Todo List**
1. Read the layout and visual sections of `docs/css-reference.md` and the layout element section of `docs/html-reference.md`.
2. Write the example deck with one slide per technique: flex row/column, a grid dashboard, a stack overlay, and absolute positioning.
3. Build the alternative-approach slide, using `position: absolute` for everything against flex, and explain the trade-offs.
4. Write the chapter, with a table of supported selectors and units.
5. Add the unsupported-CSS gotchas: `calc()`, `em`/`rem`, `@media`, and variables outside `:root`. Mention that they are silently ignored.
6. Validate, then review the SVG output for the layout.

**Relevant Context**
- `docs/css-reference.md`
- `examples/hello.html`
- `examples/v02_features.html` (grid and z-index slides)

**Status** `[ ] pending`

---

### 4. Chapter 3: Text, media and shapes
**Intent.** Cover content primitives and how they map to native objects.

**Expected Outcomes**
- The chapter covers headings, paragraphs and inline formatting, lists, `codeblock`/`pre`+`code`, `math` and `<m>`, `img` (crop, fit, rounded), inline `svg`, `icon`, `shape`, `connector`, `diagram` (Mermaid), and `@font-face`.
- `examples/guide/03-content.html` passes strict lint and build, and uses assets under `examples/guide/assets/`.

**Todo List**
1. Read `docs/html-reference.md` for the text, graphics and specialized sections.
2. Create small assets in `examples/guide/assets/`, or reuse files from `examples/assets/` by relative path. Prefer reuse.
3. Write the example deck, with one idea per slide.
4. Write the chapter. Explain what becomes a native object (editable shapes, math) and what stays an image.
5. Add edge cases: the Mermaid subset (a syntax error produces a lint warning and an empty box), image `border-radius` applying to the element itself, the font embedding flag, and missing font warnings.
6. Validate.

**Relevant Context**
- `docs/html-reference.md`
- `docs/css-reference.md` (`@font-face`)
- `examples/v021_features.html`
- `examples/v02_features.html`
- `examples/assets/`

**Status** `[ ] pending`

---

### 5. Chapter 4: Data visualization
**Intent.** Show the native chart, table and SmartArt capabilities and when to use each.

**Expected Outcomes**
- The chapter covers the chart types, series, axes and legends, combo charts with trendlines, data labels, and the embedded workbook for "Edit Data". It covers tables (borders, header fill, zebra, column widths, alignment) and SmartArt (categories, quick-styles, color schemes, per-item styling, picture layouts).
- A decision table helps pick between a chart, a table and SmartArt.
- `examples/guide/04-charts-tables.html` and `examples/guide/04-smartart.html` pass strict lint and build.

**Todo List**
1. Read the chart, table and SmartArt sections of `docs/html-reference.md`.
2. Write the charts and tables example deck. Choose a representative selection, not every type, and link to `examples/charts_gallery.html` for the full set.
3. Write the SmartArt example deck, with one layout per category plus a styled variant.
4. Write the chapter, with attribute tables kept short and linked to the reference.
5. Add edge cases: SmartArt text that does not fit (strict lint reports it), and quick-style or color-scheme values that are misspelt silently fall back to the default.
6. Validate both files.

**Relevant Context**
- `docs/html-reference.md`
- `examples/charts_gallery.html`
- `examples/smartart_gallery.html`
- `examples/v02_features.html` (combo chart and trendline)

**Status** `[ ] pending`

---

### 6. Chapter 5: Data-driven decks
**Intent.** Show how to generate slides from data with build-time JavaScript and templates.

**Expected Outcomes**
- The chapter covers `loadCSV` and `loadJSON`, `{{ }}` expressions, `p-for` (including the index form and numeric ranges), `p-if`, `<component>` with `<slot />`, and shared script scope.
- A before/after comparison shows a hand-repeated set of slides against a loop with a component.
- `examples/guide/05-data-driven.html` and its data files in `examples/guide/data/` pass strict lint and build.

**Todo List**
1. Read `docs/js-templates.md` in full.
2. Create a small CSV and JSON dataset under `examples/guide/data/`.
3. Write the example deck, with the aggregation done in a `<script>` block and the output driven by `p-for`, `p-if` and a component.
4. Write the chapter, with the sandbox rules and ES2020 limits in a "what is not available" section.
5. Add edge cases: paths resolve relative to the main deck file, scripts are dropped in the WebAssembly build, and `{{ }}` stays literal there. Also cover the one-`export`-per-line limit.
6. Validate.

**Relevant Context**
- `docs/js-templates.md`
- `examples/data_driven.html`
- `examples/metrics.csv`

**Status** `[ ] pending`

---

### 7. Chapter 6: Structure and polish
**Intent.** Cover deck-level structure and presentation behaviour.

**Expected Outcomes**
- The chapter covers sections, deck headers and footers, `slide-number` and `slide-count`, speaker notes, internal links with `href="#Slide Name"`, slide transitions, element animations, and templates with placeholders.
- `examples/guide/06-polish.html` passes strict lint and build.
- The template section is documented with a template workflow that can be verified (see Open Items).

**Todo List**
1. Read the relevant parts of `docs/html-reference.md`, covering transitions, animations, notes, sections, headers and footers, templates and placeholders.
2. Write the example deck.
3. Resolve the template example (Open Items). Document only a workflow that was actually run.
4. Write the chapter, with a table of transition and animation values and a note on ordering and triggers.
5. Validate.

**Relevant Context**
- `docs/html-reference.md`
- `examples/v02_features.html`
- `examples/v021_features.html`

**Status** `[ ] pending`

---

### 8. Chapter 7: Integration
**Intent.** Show how to use presentlib outside the CLI and how to organize large decks.

**Expected Outcomes**
- The chapter covers multi-file decks (`<include>`, `<slide src>`, external CSS and JS). It covers the Python API (`build_file`, `build_str`, `render_svgs`, `lint_file`), including strict mode and `base_dir`. It covers the WebAssembly API and what it cannot do. It covers `decompile` for turning an existing `.pptx` into HTML and CSS.
- `examples/guide/07-multifile/` and `examples/guide/07-python.py` run successfully. A short JavaScript snippet for WebAssembly is shown but not executed unless the wasm toolchain is available.

**Todo List**
1. Read `docs/api-reference.md` (Python, WebAssembly), `docs/js-templates.md` and `examples/multifile/`.
2. Create the multi-file example with the folder layout from `examples/multifile/` as a model.
3. Write the Python example that builds a deck from a string, writes the bytes, and lints. Build the wheel with maturin, or check whether `.venv` already has `presentlib_rs`.
4. Write the chapter, with a table comparing the CLI, Python and WebAssembly (scripting, file access, output).
5. Add edge cases: the `--css` option has no Python equivalent, strict mode raises `ValueError`, and WebAssembly has no file access.
6. Add a short `decompile` round-trip walkthrough, with a command run on one of the generated decks. Report only what the run outputs.
7. Validate everything that is runnable.

**Relevant Context**
- `docs/api-reference.md`
- `examples/multifile/`
- `crates/presentlib-py`
- `crates/presentlib-wasm`
- `.venv/`

**Status** `[ ] pending`

---

### 9. Chapter 8: Quality and pitfalls
**Intent.** Give users a checklist and a reference for diagnosing problems.

**Expected Outcomes**
- The chapter covers `lint --strict`, `inspect`, `verify` (LibreOffice), `--show-boxes` and `--svg`. It explains diagnostics and `autofit`, `wrap`, and a CI pattern for strict builds.
- It has a consolidated "silently ignored" table: unsupported CSS, misplaced attributes and tags, and common mistakes (`align` against `text-align`, selector `col`/`img` against `column`/`image`).
- `examples/guide/08-pitfalls.html` shows a deck with intentional problems and its fixed version, with before/after outputs of `lint`.

**Todo List**
1. Re-read the limitations sections in `docs/css-reference.md` and `docs/html-reference.md`.
2. Write the broken and fixed example decks. Capture the real lint output from running the CLI.
3. Write the chapter. Provide a short CI snippet using `lint --strict` and `build --strict`.
4. Make sure the broken example is clearly marked as intentionally failing, and keep it out of anything that expects every guide example to pass.
5. Validate the fixed deck. Confirm the broken deck fails as described.

**Relevant Context**
- `docs/api-reference.md` (Diagnostics, exit codes)
- `docs/css-reference.md`
- `docs/html-reference.md`

**Status** `[ ] pending`

---

### 10. Chapter 9: Cookbook (end-to-end scenarios)
**Intent.** Show how features compose in realistic, copyable decks.

**Expected Outcomes**
- Three scenarios, each a complete deck under `examples/guide/09-cookbook/`:
  1. A quarterly report from CSV, which combines data loading, loops, components, charts, a table and sections.
  2. A pitch deck, which combines layout, SmartArt, icons, transitions, animations and speaker notes.
  3. A branded deck from a template, which combines a template `.pptx`, placeholders, and theme inheritance.
- Each scenario states the problem, the features combined, the design decisions, and a checklist for adapting it.
- All three pass strict lint and build.

**Todo List**
1. Settle the template approach (Open Items) before starting scenario 3.
2. Write each deck, reusing patterns from chapters 2 to 7.
3. Write the chapter, with one section per scenario and cross-links to the earlier chapters.
4. Validate each deck and review the SVG output.

**Relevant Context**
- All earlier chapters and their examples
- `examples/data_driven.html`
- `docs/html-reference.md` (template and placeholder sections)

**Status** `[ ] pending`

---

### 11. Final review and integration
**Intent.** Make sure the guide is consistent, accurate and published correctly.

**Expected Outcomes**
- All chapters link correctly to each other, to the reference pages and to the examples.
- No version-specific wording remains in the guide.
- The Sphinx build has no new warnings.
- All guide examples (except the intentionally broken one) pass strict lint and build.
- `README.md` and `docs/README.md` point to the guide.

**Todo List**
1. Search the guide for version numbers and phrases such as "new in" or "added in".
2. Run the validation commands over every file in `examples/guide/`, with a script file if a loop is needed.
3. Run the Sphinx build and fix any warnings from the new pages.
4. Add the guide to the documentation tables in `README.md` and `docs/README.md`. Add the guide to `docs/llms.txt` only if it fits that file's purpose.
5. Add a short entry for the guide to `CHANGELOG.md` if the project's convention requires it. Check that convention first.
6. Read each chapter once for accuracy against the reference docs.

**Relevant Context**
- `README.md`
- `docs/README.md`
- `docs/index.md`
- `CHANGELOG.md`
- `CONTRIBUTING.md`

**Status** `[ ] pending`

---

## Open Items (resolve before the dependent sub-task)

1. **Template `.pptx` for the branded-deck scenario.** No sample `.pptx` template was found in `examples/` or `test-support/`. Options: build a template from a presentlib-generated deck and document that workflow, or use a minimal binary file committed under `examples/guide/assets/`. Decide this in sub-task 7 (Chapter 6), and reuse the decision in sub-task 10. Only document a workflow that was run.
2. **Link form to `examples/`.** Resolve in sub-task 1.
3. **Python and WebAssembly runnability.** Check whether `presentlib_rs` is installed in `.venv` and whether the wasm toolchain exists. If either is missing, mark the example as not executed and say so in the chapter.
4. **Existing uncommitted changes.** The git status shows modified docs and the files `docs-staleness-*.md` and `crate-restructure-plan.md`. Those belong to other work. Sub-tasks must not modify or revert them, apart from the planned edits to `docs/index.md`, `docs/README.md` and `README.md` in sub-tasks 1 and 11. Check `git diff` on those files before editing.
