# Documentation site (mdBook + cargo doc, versioned) plan

## Overview

Publish the existing hand-written `docs/*.md` as an mdBook site, ship the `cargo doc` Rust API reference next to it, and keep one built copy per version on a `gh-pages` branch served by GitHub Pages.

Decisions made with the user:
- Tooling is mdBook plus `cargo doc`. Sphinx is not used. The legacy Python package has been removed, so there is no Python autodoc.
- `docs/*.md` contain relative links such as `../crates/.../lib.rs:31` and `../examples/...`. The source files stay unchanged so the links keep working on GitHub and in editors. A `sed` step rewrites them to GitHub blob URLs at build time.
- Docs are versioned. Each version's source links point at a fixed ref for that version (a commit SHA or a tag), so line anchors such as `lib.rs:229` stay correct for that version.
- Everything is published, including `presentlib-py` and `presentlib-wasm` in rustdoc.
- Versions are kept on a `gh-pages` branch. Each CI run builds only its own ref into `/<version>/` and keeps the other versions (`keep_files`). Pages source is "Deploy from a branch" (`gh-pages`). The user previously set the source to GitHub Actions, so that setting must be changed. This is a manual step in repository settings.

Facts from the repo that shape the plan:
- No doc tooling exists today. There is no `book.toml`, no `docs/SUMMARY.md`, and `.github/workflows/ci.yml` only runs `cargo test --workspace --locked` and one CLI build.
- `docs/` holds `README.md`, `api-reference.md`, `css-reference.md`, `html-reference.md`, `js-templates.md`, `extending.md`, `rust-architecture.md` and `llms.txt`.
- Root `Cargo.toml` has 14 workspace members, including `presentlib-py` (PyO3, `abi3-py310`) and `presentlib-script` (rquickjs with `bindgen`). CI already installs `clang libclang-dev` and sets `PYO3_PYTHON=python3.12` for these.
- Link shapes in `docs/`: `(../crates/<crate>/src/<file>.rs:LINE)`, `(../crates/...)` without a line, `(../examples/<file>)`, `(../examples)`, plus in-book links with `#anchors`. In-book links work in mdBook as is.
- `.github/workflows/ci.yml` checks out with `GIT_DEFAULT_HASH: sha256`. Mirror that in the docs workflow.
- Rust doc comments cover crate-level `//!` and the main public entry points, but are sparse on internal helpers. This plan does not add doc comments.

Non-goals: writing new doc comments, rewriting markdown content, `.pyi` stubs, npm package docs.

## Versioning model

- `dev`: built from every push to `main`. Source links point at that build's commit SHA.
- `vX.Y.Z`: built when a tag matching `v*` is pushed. Source links point at the tag.
- `latest`: the site root redirects to the newest release version, or to `dev` while no release tag exists.
- `versions.json` at the site root lists all published versions. It drives the root redirect and a version selector inside each book.

Layout of the `gh-pages` branch:

- `index.html` (redirect to latest)
- `versions.json`
- `dev/` (book at the top, rustdoc under `api/`)
- `v0.1.0/` (same shape)

## Sub-tasks

### 1. Add the mdBook skeleton
**Intent:** Make `docs/` buildable as a book without moving or editing existing pages.
**Expected Outcomes:**
- `mdbook build` at the repo root produces `book/` with all existing pages, a sidebar, and `llms.txt` copied through.
- `docs/README.md` is the landing page.
**Todo List:**
1. Create `book.toml` at the repo root with `[book] title`, `src = "docs"`, and `[build] build-dir = "book"`.
2. Create `docs/SUMMARY.md` listing pages in the order used by `docs/README.md`: overview (`README.md`), user pages (`html-reference`, `css-reference`, `js-templates`, `api-reference`), then contributor pages (`rust-architecture`, `extending`).
3. Add `book/` to `.gitignore`.
4. Run `mdbook build` locally. Check the sidebar and in-book links (for example `js-templates.md#sandbox`).
**Relevant Context:** `docs/README.md` (index and reading paths), `.gitignore`. mdBook copies non-markdown files in `src` (so `llms.txt`) to the output unchanged and renders `README.md` as `index.html`.
**Status:** [x] done

### 2. Add a Rust API landing page and generate `cargo doc`
**Intent:** Link the Rust API reference from inside each versioned book, and make `cargo doc` build cleanly for the whole workspace.
**Expected Outcomes:**
- `docs/rust-api.md` lists every crate by pipeline stage, each linking to `api/<crate_name>/index.html`. It is added to `SUMMARY.md`.
- `cargo doc --workspace --no-deps --locked` succeeds with no warnings, including `presentlib-py` and `presentlib-wasm`.
- Within one version, the book is at `<version>/` and rustdoc at `<version>/api/`.
**Todo List:**
1. Write `docs/rust-api.md` using the crate map in `docs/rust-architecture.md` and the pipeline table in `docs/extending.md`. Cover all 14 crates. Relative links to `api/...` are left alone by mdBook.
2. Run `cargo doc --workspace --no-deps --locked` locally. If `presentlib-py` or `presentlib-wasm` fail to document, fix the build configuration. Do not silently drop them, since the user wants everything published.
3. Resolve any rustdoc warnings. Do not add doc comments beyond what is needed to fix warnings.
4. Confirm the rustdoc output copied into `book/api/` works with the relative links.
**Relevant Context:** `Cargo.toml` (workspace members), `docs/rust-architecture.md`, `docs/extending.md`. Rustdoc paths use underscores (`presentlib_ir`).
From sub-task 1:
- `book.toml` has only `[book] title`/`src = "docs"` and `[build] build-dir = "book"`. `docs/SUMMARY.md` has three parts: an unnumbered `[Overview](README.md)`, then `# Using presentlib` (html-reference, css-reference, js-templates, api-reference) and `# Contributing` (rust-architecture, extending). Add `rust-api.md` under `# Contributing`, after `rust-architecture.md`, so it sits next to the crate map.
- mdBook was not installed. `cargo install mdbook --locked` took about 50 s and installed mdBook 0.5.4 into `~/.cargo/bin`. Pin CI to a 0.5.x release.
- mdBook only copies files that are in `docs/`. `book/` is wiped on each build, so copy `target/doc` into `book/api` after `mdbook build`, not before.
- mdBook does not fail on a SUMMARY entry whose file is missing. It silently creates an empty stub file in `docs/`. Create `docs/rust-api.md` before adding it to `SUMMARY.md` so no stub is generated.
- `book/` is in `.gitignore`. The file tools cannot edit `.gitignore` (it matches the ignore rules), so edit it with a shell command.
From sub-task 2:
- `docs/rust-api.md` is added and listed in `SUMMARY.md`. `cargo doc --workspace --no-deps --locked` builds all 14 crates with no warnings. One rustdoc warning in `crates/presentlib-cli/src/main.rs` (unclosed `<input-stem>` tag) was fixed by wrapping it in backticks.
- Rustdoc directory names: CLI is `presentlib`, `presentlib-py` is `presentlib_rs`, `presentlib-wasm` is `presentlib_wasm`; the rest use the crate name with underscores. All `api/...` links in `rust-api.html` were checked to resolve after `cp -R target/doc book/api`.
- `rust-api.md` itself contains no `../crates` or `../examples` links, so the rewrite script does not affect it.
**Status:** [x] done

### 3. Add the link rewrite script
**Intent:** Make source and example links in a published book point to GitHub at the version's fixed ref, without editing the markdown.
**Expected Outcomes:**
- A script (for example `docs/scripts/rewrite-links.sh`) takes `<repo-slug>`, `<ref>` and an output directory. It copies `docs/` into that directory and rewrites links in the copy only.
- `../crates/foo/src/lib.rs:31` becomes `https://github.com/<slug>/blob/<ref>/crates/foo/src/lib.rs#L31`.
- `../examples/x.html` becomes a blob URL. A bare directory link such as `../examples` or `../crates/foo` becomes a tree URL.
- Source files in `docs/` are unchanged.
**Todo List:**
1. Define the patterns for `](../crates/...)` and `](../examples/...)`, with an optional `:LINE` suffix converted to `#LINE`. Handle bare directory links as `tree`.
2. Implement the script with `sed -E`. It must behave the same with GNU sed (CI) and BSD sed (macOS). Prefer `sed -E` with a temp file rather than `sed -i`.
3. Make mdBook read the rewritten copy in CI. Check whether the installed mdBook version supports overriding `book.src` through the `MDBOOK_BOOK__SRC` environment variable. If it does not, have the script also write a `book.toml` for the CI run.
4. Verify locally. Run the script, build, and grep the output HTML for leftover `../crates` or `../examples` strings. Spot-check the `:1608` form and the `[line 1608]` prose link in `extending.md`.
**Relevant Context:** `docs/extending.md` has most `:LINE` links. `docs/html-reference.md` and `docs/css-reference.md` link to `../examples/...`.
From sub-task 3:
- The script is `scripts/rewrite-docs-links.sh <repo-slug> <ref> <output-dir>` (at the repo root, not under `docs/`, so it is never part of the book source). It copies `docs/` to `<output-dir>` and rewrites only the copy. It refuses an output directory that is, contains or sits inside `docs/`.
- mdBook 0.5.4 honours `MDBOOK_BOOK__SRC`. Build with `MDBOOK_BOOK__SRC=<output-dir> mdbook build -d <dest>`. `book.toml` needs no change. `-d` sets the destination, so `build-dir` is overridden.
- Verified on macOS (BSD sed): every `../crates` and `../examples` link target in all pages is rewritten, including the `:LINE` form (`#L1608`), links without a line, and the bare directories `../examples` and `../crates` (these become `tree` URLs). The built HTML has no `../crates` left. Link text such as `` [`../examples/`](...) `` keeps its visible text. The script uses only `sed -E` with `@` as the delimiter, so it is GNU-sed compatible, but only BSD sed has been run so far; CI will be its first GNU sed run.
- The script prints a warning if any `](../` target is left over.
- Because `-d <dest>` replaces `book/`, copy `target/doc` into `<dest>/api` after the build.
**Status:** [x] done

### 4. Add version metadata and a version selector
**Intent:** Let readers switch between versions and make the site root land on the right one.
**Expected Outcomes:**
- `versions.json` at the `gh-pages` root lists the versions, with the latest release marked.
- The root `index.html` redirects to the latest release, or to `dev` if none exists.
- Each book shows a version selector fed by `versions.json`.
**Todo List:**
1. Define the `versions.json` format: a list of version names, plus the name of the latest.
2. Write a small script (shell, or a short Python or JS helper) that updates `versions.json` and regenerates the root `index.html` after a version is added. Order versions by semantic version, with `dev` first.
3. Add a small `docs/theme/version-selector.js` and register it with `additional-js` in `book.toml`. It fetches `../versions.json` relative to the current version path and renders a `<select>` that navigates to the same page in the chosen version, falling back to that version's root if the page does not exist.
4. Test locally by serving a fake `gh-pages` tree with two version folders.
**Relevant Context:** `book.toml` (`additional-js`), the `gh-pages` layout above. mdBook has no built-in version switcher, so this is custom.
From sub-task 4:
- `scripts/update-versions.py <site-dir> <version>` (stdlib Python 3) adds a version to `<site-dir>/versions.json`, orders it (`dev` first, then releases newest first, pre-releases such as `v0.3.0-rc.1` below the stable release of the same number), sets `latest` to the newest stable release (`dev` if none), rewrites `<site-dir>/index.html` as a redirect, and creates `.nojekyll`. The version directory must already exist in `<site-dir>`. It also drops manifest entries whose directory is gone. Accepted names: `dev` and `vMAJOR.MINOR.PATCH[-pre]`.
- `versions.json` format: `{"latest": "v0.2.0", "versions": ["dev", "v0.2.0", "v0.1.0"]}`.
- The selector is `book-assets/version-selector.js` (outside `docs/`, so it is not copied into the book as source), registered in `book.toml` under `[output.html] additional-js`. mdBook fingerprints it into the output. It fetches `../versions.json`, adds a `<select>` to the menu bar, and on change goes to the same page in the chosen version, falling back to that version's root if a HEAD request for the page fails. It does nothing when `versions.json` is missing or lists fewer than two versions.
- Verified locally with a fake site of four versions (`dev`, `v0.1.0`, `v0.2.0`, `v0.3.0-rc.1`) served over HTTP and loaded in headless Chrome: the select is rendered with `v0.2.0 (latest)`, and the site root redirects to `v0.2.0`. The page-switch click path was not exercised in a browser.
- For the workflow: after copying the new build to `<site>/<version>/`, run `python3 scripts/update-versions.py <site> <version>`.
**Status:** [x] done

### 5. Add the docs workflow with `gh-pages` publishing
**Intent:** Build and publish one version per CI run, and keep older versions in place.
**Expected Outcomes:**
- `.github/workflows/docs.yml` runs on push to `main` (version `dev`), on push of tags `v*` (version is the tag), and on `workflow_dispatch`. Pull requests touching `docs/**`, `book.toml` or `crates/**` build the docs but do not publish.
- Each publishing run writes only `<version>/` on `gh-pages` and updates `versions.json` and `index.html`. Other version folders are untouched.
- Concurrent publishing runs are serialized with a `concurrency` group so they do not overwrite each other's `versions.json`.
**Todo List:**
1. Workflow steps: checkout (with `GIT_DEFAULT_HASH: sha256` as in `ci.yml`), install `clang libclang-dev`, setup Python 3.12 and set `PYO3_PYTHON`, `dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2`.
2. Install a pinned prebuilt mdBook release binary rather than using `cargo install`.
3. Compute the version and ref: for `main`, version `dev` and ref `${{ github.sha }}`. For a tag, version is the tag name and ref is the tag.
4. Run the link rewrite script, then `mdbook build`, then `cargo doc --workspace --no-deps --locked`, then copy `target/doc` into `book/api`.
5. Check out the `gh-pages` branch, replace `<version>/` with the new build, update `versions.json` and the root `index.html`, commit and push. Either use `peaceiris/actions-gh-pages` with `destination_dir: <version>` and `keep_files: true`, or do the git steps by hand (the user explicitly asked for the `keep_files` approach). Handle `versions.json` and the root `index.html` in a second step, because the action only publishes the build directory.
6. Set `permissions: contents: write` on the publishing job only. Keep the PR build job on `contents: read`.
7. Create the `gh-pages` branch on first run if it does not exist, and add a `.nojekyll` file at its root.
**Relevant Context:** `.github/workflows/ci.yml` (toolchain and native dependency setup to mirror). Pages source must be changed in repository settings to "Deploy from a branch", `gh-pages`, `/ (root)`. The user currently has it on GitHub Actions, so this is a manual step after the first successful run.
From sub-task 5:
- `.github/workflows/docs.yml` has two jobs. `build` (all triggers) works out the version and ref (`main` gives `dev` with the commit SHA, a `v*` tag gives the tag name and the tag; a tag that is not `vMAJOR.MINOR.PATCH[-pre]` fails), installs a pinned mdBook 0.5.4 (SHA-256 checked) and the native dependencies, runs `scripts/rewrite-docs-links.sh`, builds the book with `MDBOOK_BOOK__SRC`, runs `cargo doc --workspace --no-deps --locked` with `RUSTDOCFLAGS=-D warnings`, copies `target/doc` to `site/<version>/api`, and uploads `site/` as an artifact. `publish` (not on pull requests, `contents: write` only here) downloads the artifact and runs `scripts/publish-docs.sh`.
- `scripts/publish-docs.sh <build-dir> <version> <remote-url> [message]` clones `gh-pages` (or creates it as an orphan branch), replaces only `<version>/`, runs `scripts/update-versions.py`, and pushes. It keeps `gh-pages` as one commit by amending, uses `--force-with-lease`, and retries up to 5 times from the current remote if a push loses a race. Tested locally against a bare repo: first publish creates the branch, a second version leaves the first intact, republishing `dev` replaces only `dev/`, an unchanged rebuild is a no-op, and a missing version directory exits 2.
- Pull requests that touch `docs/**`, `book.toml`, `book-assets/**`, `scripts/**`, `crates/**`, the Cargo files or the workflow build the docs but do not publish.
- The workflow itself has not run on GitHub. Locally I checked that the YAML parses and that the build steps work. Not checked: the Linux mdBook download and checksum step, GNU sed in `rewrite-docs-links.sh`, and the token push to GitHub.
- After the first successful publish run, the repo owner must set Settings > Pages > Source to "Deploy from a branch", `gh-pages`, `/ (root)`.
**Status:** [x] done

### 6. Update contributor-facing docs
**Intent:** Tell contributors the site exists, how versions are published and how to preview locally.
**Expected Outcomes:**
- `CONTRIBUTING.md` or `docs/README.md` has a short "Building the docs" section.
- `README.md` links to the published site once the URL is known.
**Todo List:**
1. Add the local preview commands: `mdbook serve`, and `cargo doc --workspace --no-deps --open`.
2. Explain that source links are rewritten only by the script, and show how to run it locally.
3. Describe the release step: pushing a `v*` tag publishes that version's docs.
4. Add the Pages URL to `README.md` after the first successful deploy.
**Relevant Context:** `README.md` (docs table, lines 37–47), `CONTRIBUTING.md`, `docs/README.md`.
From sub-task 6:
- `CONTRIBUTING.md` has a new "Build the documentation" section: `mdbook serve`, `cargo doc`, how to run the link rewrite locally, how `docs.yml` publishes, the tag format, and the reminder to add new pages to `docs/SUMMARY.md`.
- `README.md` now links the published site `https://siddharthgolecha.github.io/presentlib/` (derived from the `origin` remote, not yet confirmed live) and the `dev` Rust API page. `docs/README.md` lists `rust-api.md`.
**Status:** [x] done

## Final validation (run once after all sub-tasks)
- Full local pipeline: link rewrite, `mdbook build` with `MDBOOK_BOOK__SRC`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`, copy to `api/`. No warnings. No `../crates` or `../examples` targets left. All in-book and `api/` links resolve (two `components.html` hits are example code, not links).
- `PYO3_PYTHON=python3 cargo test --workspace --locked` passes.
- Not verifiable locally: the workflow on GitHub, GNU sed, the Linux mdBook download, and the token push.

## Open items to confirm before implementing
- The GitHub repository slug is taken from `${{ github.repository }}`, so it is not hardcoded. The Pages URL depends on it.
- Pages source must be switched from "GitHub Actions" to "Deploy from a branch" (`gh-pages`) after the `gh-pages` branch exists. The branch is created by the first workflow run.
- Whether the repo has any existing release tags. If there are none, `dev` is the only version until the first `v*` tag.
- The semantic-version tag pattern. The plan assumes `v*` tags such as `v0.1.0`, matching the workspace version `0.1.0` in `Cargo.toml`.
