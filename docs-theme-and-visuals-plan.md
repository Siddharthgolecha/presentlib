# Docs theme parity and visuals plan (v0.4.0)

## Top-Level Overview

**Goal.** Two documentation improvements for the 0.4.0 release:

1. Every published docs version uses the current Sphinx + Shibuya theme, so the version selector shows one consistent look.
2. The user guide and the reference pages get diagrams and real slide images, so readers can see what the text describes.

**Findings that shape the plan** (from `https://siddharthgolecha.github.io/presentlib/versions.json` and the published pages):

- Published versions: `dev`, `v0.4.0`, `v0.3.0`, `v0.2.0`, `v0.1.0`.
- `dev`, `v0.4.0` and `v0.3.0` already render with Sphinx and Shibuya.
- `v0.1.0` and `v0.2.0` are still mdBook builds ("Book generated using mdBook", `book-assets/version-selector`). `v0.2.0` also has an mdBook `book-assets/theme` stylesheet.
- The Sphinx config lives in [`docs-assets/conf.py`](docs-assets/conf.py). It expects a `docs/index.md` with a `toctree`. The mdBook-era tags list pages in `docs/SUMMARY.md` instead (see CHANGELOG 0.2.1, "Changed").
- Publishing writes one `<version>/` directory to `gh-pages` through [`scripts/publish-docs.sh`](scripts/publish-docs.sh), which keeps the other versions. [`.github/workflows/docs.yml`](.github/workflows/docs.yml) only builds the version of the ref that triggered it (`dev` for `main`, the tag for `v*`).
- Mermaid is already wired (`sphinxcontrib.mermaid`, `myst_fence_as_directive = ["mermaid"]`), but only two diagrams exist: `docs/guide/01-getting-started.md` and `docs/extending.md`. No images exist in `docs/` at all.
- `scripts/rewrite-docs-links.sh` copies `docs/` into the Sphinx source directory, so image files under `docs/` are published with the pages.
- The guide's example decks live in `examples/guide/01-…` to `10-…`. `presentlib build --svg DIR`, `--png DIR`, `--show-boxes` can render them.

**Approach.**

- Theme parity: rebuild only `v0.1.0` and `v0.2.0` with the current theme, add a manual workflow input for it, and republish only those two directories. Old page content stays as it was. The version selector stays unchanged.
- Visuals: add Mermaid for concepts and flows. Add slide previews rendered from the example decks by a regeneration script, and commit the images under `docs/`.

**Non-goals.**

- Rewriting the text of old versions.
- Changing the theme, colours or the version selector.
- Rebuilding `v0.3.0`, `v0.4.0` or `dev` for theme reasons. They already match.
- New example decks beyond what a diagram or preview needs.

## Sub-Tasks

Sub-tasks are independent and processed one at a time. Sub-tasks 1 to 2 handle theme parity. Sub-tasks 3 to 7 handle visuals. Do 3 before 4 to 7, because the others reuse its image directory and script.

---

### 1. Make the current Sphinx config build the mdBook-era tags

**Status:** `[x] done` (`scripts/build-legacy-docs.sh <tag> <out-dir>`; v0.1.0 and v0.2.0 build with `sphinx-build -W --keep-going`, zero warnings)

**Intent.** `v0.1.0` and `v0.2.0` have no `docs/index.md` or `toctree`. Without an adapter the current `docs-assets/` config cannot build them.

**Expected Outcomes**

- A repeatable local command builds `v0.1.0` and `v0.2.0` docs from their tag with the current `docs-assets/` theme and static files, with zero Sphinx warnings, the same standard as `docs.yml` (`-W --keep-going`).
- The built pages have the same sidebar, header, favicon, logo and version selector as `v0.4.0`.
- Page text and file names stay those of the tag.

**Todo List**

1. Inspect `docs/` at tags `v0.1.0` and `v0.2.0` with `git show <tag>:docs/SUMMARY.md` and `git ls-tree`. Record: page list, whether `docs/README.md` is the landing page, whether `llms.txt`, `changelog.md`, `rust-api.md` and any `api/` links exist.
2. Write a small script (for example `scripts/build-legacy-docs.sh`) that:
   - exports the tag's `docs/` into a temporary directory (`git archive` or `git worktree`),
   - generates `index.md` there from `SUMMARY.md`, with the landing text from the old overview page and a hidden `toctree` in the same order,
   - keeps `docs-assets/` from the **current** checkout (theme, `conf.py`, static files, pinned requirements),
   - runs `scripts/rewrite-docs-links.sh <slug> <tag> <dir>` so source links point to the tag,
   - runs `sphinx-build -b html -W --keep-going -c docs-assets`.
3. Fix whatever Sphinx or MyST reports for those two tags. Examples: heading levels, mdBook-only syntax (`{{#include}}`, `<!-- toc -->`), links to `.md` pages that are not in the `toctree`. Make the fix in the script's staging copy, never in the tag.
4. Build the `cargo doc` API reference for each tag if the old site had one (`api/`). Check how the old `v0.1.0` and `v0.2.0` directories were laid out on `gh-pages` and keep the same paths so old links still work.
5. Check the build output visually (sidebar, search, version selector, dark mode) and compare with `https://siddharthgolecha.github.io/presentlib/v0.4.0/`.

**Relevant Context**

- [`docs-assets/conf.py`](docs-assets/conf.py), [`docs-assets/static/version-selector.js`](docs-assets/static/version-selector.js), [`docs-assets/requirements.txt`](docs-assets/requirements.txt)
- [`scripts/rewrite-docs-links.sh`](scripts/rewrite-docs-links.sh)
- CHANGELOG 0.2.1: the mdBook to Sphinx switch.
- Git tags `v0.1.0`, `v0.2.0` exist locally (`.git/packed-refs`).

---

### 2. Publish the rebuilt legacy versions

**Status:** `[x] done` (`docs.yml` `workflow_dispatch` inputs `legacy_tag`, `source_ref` + `version`; not yet run on GitHub; CONTRIBUTING.md documents it)

**Intent.** Replace only the `v0.1.0/` and `v0.2.0/` directories on `gh-pages` with the new builds, without touching other versions.

**Expected Outcomes**

- `https://siddharthgolecha.github.io/presentlib/v0.1.0/` and `/v0.2.0/` render with Shibuya. `v0.3.0`, `v0.4.0`, `dev` are byte-identical to before.
- `versions.json` is unchanged (same four releases plus `dev`, `latest` is `v0.4.0`).
- The rebuild can be repeated later through a documented, manually triggered path.

**Todo List**

1. Extend [`.github/workflows/docs.yml`](.github/workflows/docs.yml) with a `workflow_dispatch` input (for example `legacy_tag`, restricted to `v0.1.0` or `v0.2.0`). When set, the build job checks out `main`'s `docs-assets/` and scripts and the tag's `docs/`, runs the sub-task 1 script, and the existing `publish` job publishes it. Keep the existing `dev` and `v*` behaviour untouched.
2. Make sure the existing tag-name validation, `concurrency` group and `publish-docs.sh` retry logic are reused, not duplicated.
3. Dry-run the workflow's build step on a pull request (build only, nothing published), then trigger it once per legacy tag.
4. Verify on the live site: both versions, a deep link (for example `/v0.2.0/html-reference.html`), and the version selector switching between all five entries.
5. Document the legacy rebuild in `CONTRIBUTING.md`, next to the existing docs workflow paragraph (line 20).

**Relevant Context**

- [`scripts/publish-docs.sh`](scripts/publish-docs.sh) replaces only `<version>/` and amends `gh-pages` as a single commit.
- [`scripts/update-versions.py`](scripts/update-versions.py) accepts any `vX.Y.Z` tag.
- Open point to confirm before publishing: that nobody relies on old mdBook URL forms such as `print.html` or `searchindex-*.js`. Sphinx has different file names.

---

### 3. Image pipeline: generate and commit slide previews

**Status:** `[x] done` (script `scripts/render-docs-images.sh`, manifest format in `scripts/docs-images/README.md`; CONTRIBUTING.md note is owned by sub-task 1/2 worker)

**Intent.** Provide one repeatable way to turn example decks into images that the docs can embed, and the directory layout the other visual sub-tasks use.

**Expected Outcomes**

- A script (for example `scripts/render-docs-images.sh`) builds chosen decks from `examples/guide/*` and writes images into `docs/images/<chapter>/…`.
- Image files are committed, so the docs build in CI does not need the Rust toolchain or LibreOffice to show them.
- Images are referenced in pages as normal Markdown images, and are published through `scripts/rewrite-docs-links.sh` (the whole `docs/` tree is copied).
- Sphinx builds with `-W` and finds no missing images.

**Todo List**

1. Decide the format. Recommended: PNG from `build --png DIR --png-scale N`, because the published page cannot load fonts or linked images from an SVG used through `<img>`, and PNG from the Rust renderer matches `--svg`. Keep file sizes modest (scale and optional lossless optimisation) and add a size budget to the script's output summary.
2. Choose the images per chapter with a manifest file (deck, slide number, output name, alt text), so regeneration is deterministic and reviewable.
3. Write the script to build the CLI once (`cargo build --locked -p presentlib-cli`), render every manifest entry and fail when a deck does not compile with `--strict`.
4. Add a Markdown convention for images: always include alt text and a caption sentence, and use a single directory layout (`docs/images/guide/NN-chapter/name.png`, `docs/images/reference/…`).
5. Note in `CONTRIBUTING.md` how to regenerate images and when (after a rendering change).
6. Keep `.gitignore` in mind: `*.pptx` and `examples/*.png` are ignored. `docs/images/` is not. Confirm.

**Relevant Context**

- `presentlib build --svg/--png/--png-scale/--show-boxes` (see `docs/guide/09-quality-and-pitfalls.md` lines 164 to 210).
- `examples/guide/*/` decks. Existing untracked outputs in the working tree (`examples/guide/07-templates-and-reuse/deck-svg/`, `layouts-svg/`, `decompiled/`) are unrelated local runs. Do not commit them.
- CHANGELOG 0.3.0 and the guide say that SVG and PNG previews approximate PowerPoint. Captions should say "preview", not "PowerPoint screenshot".

---

### 4. Visuals for guide chapters 1 to 5

**Status:** `[x] completed`

**Intent.** Add diagrams and slide images where each chapter explains something visual.

**Expected Outcomes**

- Each of chapters 1 to 5 has at least one diagram or image per major section, placed next to the text it explains.
- Every image is generated from a deck already referenced in the chapter, so reader and image match.

**Todo List** (proposed, to be confirmed against each chapter when implementing)

1. `01-getting-started.md`: keep the existing compile-model flowchart. Add a rendered first-deck slide (before) and the same slide after styling, in the "Before and after" section. Add a diagram of the `init` → `dev` → `lint` → `build` loop.
2. `02-layout-and-styling.md`: a box-model diagram (padding, gap, margin), a flex row/column distribution picture, a grid track picture, and a stack/absolute layering picture. Render the chapter's deck with `--show-boxes` to show real boxes.
3. `03-content.md`: a "what becomes what" diagram (HTML element to PowerPoint object). Add slide images for text, code blocks, images/cropping, shapes and Mermaid diagrams. Show the manual-shapes versus Mermaid comparison as two images.
4. `04-data-visualization.md`: choose-a-form decision flow (Mermaid), and images for a column chart, combo chart, table with in-cell visuals, SmartArt and a ChartEx waterfall.
5. `05-data-driven-decks.md`: data flow (CSV/JSON → script → `p-for` → slides) as a flowchart, plus a rendered result slide.
6. Run `sphinx-build -W` locally and check each page.

**Relevant Context**

- [`docs/guide/`](docs/guide/) (chapters already contain "Before and after" sections that can hold the images).
- `examples/guide/01-getting-started/` to `05-data-driven-decks/`.

---

### 5. Visuals for guide chapters 6 to 10

**Status:** `[x] completed`

**Intent.** Same as sub-task 4 for the remaining chapters.

**Expected Outcomes**

- Chapters 6 to 10 each have at least one diagram or image per major section.

**Todo List** (proposed)

1. `06-structure-and-presentation.md`: sections, notes, transitions, Zoom navigation and presenter flow as diagrams, plus a section/zoom slide image.
2. `07-templates-and-reuse.md`: template → layouts → slots → slides diagram, decompile → edit → rebuild loop, and a before/after image of a deck with and without a template.
3. `08-integration.md`: integration options (CLI, Python, WASM/Node, Studio) as a Mermaid diagram showing which feature each one has. Add the multi-file include structure.
4. `09-quality-and-pitfalls.md`: the quality gate sequence (`lint` → `build --strict` → render → `verify`) as a flowchart, an image of `--show-boxes` output, and an overflow warning before/after.
5. `10-cookbook.md`: one finished slide image per recipe (report, pitch, template deck, and so on).
6. Run `sphinx-build -W` locally and check each page.

**Relevant Context**

- [`docs/guide/06-…`](docs/guide/06-structure-and-presentation.md) to [`10-…`](docs/guide/10-cookbook.md)
- `examples/guide/06-…` to `10-…`

---

### 6. Visuals for the reference pages

**Status:** `[x] done` (5 PNGs in `docs/images/reference/` from `scripts/docs-images/reference.tsv`; 10 new Mermaid diagrams (plus one existing updated) across the seven pages; `sphinx-build -W` clean)

**Intent.** Reference pages stay compact, but get diagrams for structure and a few images for the visual features they list.

**Expected Outcomes**

- Each of the following has at least one diagram or image: `html-reference.md`, `css-reference.md`, `js-templates.md`, `api-reference.md`, `rust-architecture.md`, `extending.md`, `diagram-providers.md`.

**Todo List** (proposed)

1. `html-reference.md`: document tree (`deck` → `slide`/`layout`/`section` → elements) and a gallery of images for charts, tables and SmartArt (reuse sub-task 3 images where possible).
2. `css-reference.md`: cascade/specificity flow, and a theme-token picture (tokens to colours and fonts).
3. `js-templates.md`: expansion pipeline (script, `{{ }}`, `p-for`, `p-if`, components, slots) and the sandbox boundary.
4. `api-reference.md`: which surface does what (CLI, Python `presentlib_rs`, WASM). Add a table-like diagram of command outputs (`pptx`, `svg`, `png`, `pdf`).
5. `rust-architecture.md`: crate dependency graph, derived from the actual workspace crates. Verify names against the workspace `Cargo.toml` before drawing, because the crates were restructured in this release.
6. `extending.md`: it already has one pipeline diagram. Review it against the current crate layout and add a diagram for "where a new tag or property goes".
7. `diagram-providers.md`: provider selection flow (built-in Rust renderer, draw.io Desktop, Mermaid CLI, custom).
8. Run `sphinx-build -W` locally.

**Relevant Context**

- [`docs/`](docs/) reference pages, `docs/extending.md` line 9 (existing diagram), `Cargo.toml` (workspace members).

---

### 7. Validation, links and release notes

**Status:** `[ ] pending`

**Intent.** Make sure the whole result builds cleanly and is described in the release.

**Expected Outcomes**

- `docs.yml` build (sphinx `-W --keep-going` plus `cargo doc` with `-D warnings`) passes on a pull request.
- No Mermaid syntax errors and no missing images.
- Light and dark mode both read well, because Mermaid and PNG backgrounds can clash with dark mode.
- CHANGELOG records the docs changes under 0.4.0.

**Todo List**

1. Run the docs build the same way CI does: `scripts/rewrite-docs-links.sh`, then `sphinx-build -b html -W --keep-going -c docs-assets`.
2. Review every new Mermaid diagram in the built HTML in light and dark mode. If Mermaid defaults look wrong in dark mode, add a theme setting in `docs-assets/conf.py` (`mermaid_init_js`) rather than per-diagram styling.
3. Check the images' repository size added and the page weights.
4. Update `CHANGELOG.md` under `[0.4.0]` `### Changed`. The release is already tagged, so confirm with the owner whether this goes under `[0.4.0]` (retagging or a docs-only republish) or `[Unreleased]`.
5. Update `README.md` and `docs/guide/index.md` only if they list contents that changed.

**Relevant Context**

- [`.github/workflows/docs.yml`](.github/workflows/docs.yml), `CHANGELOG.md`, `CONTRIBUTING.md`.

## Decisions (confirmed)

- **Publishing the visuals:** republish the `v0.4.0` docs from the `release/v0.4.0` branch as a docs-only change, so both `v0.4.0` and `dev` get the visuals. The workflow currently builds a tag from the tag's own commit, so sub-task 2 must also allow a manual run that builds `v0.4.0` from a chosen ref (the release branch) while publishing it as `v0.4.0`. Do not move or recreate the `v0.4.0` tag unless the owner asks.
- **Preview format:** PNG, from `build --png`.
- **Scope:** only `v0.1.0` and `v0.2.0` are rebuilt for theme parity. Visuals go into the guide chapters and the reference pages (HTML, CSS, JS templates, API, architecture, extending, diagram providers).
