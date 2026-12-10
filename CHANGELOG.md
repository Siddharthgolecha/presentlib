# Changelog

All notable changes to **presentlib** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Added permanent snapshot test suites across the workspace covering all 15 chart kinds, computed styles, flowchart and sequence diagram layouts, syntax highlighting tokenization across 17 languages, template package extraction, OOXML presentation bundles, and decompile roundtrips.
- Added workspace-wide lint configuration in root `Cargo.toml` and `clippy.toml` with strict `-D warnings` clippy guards.

### Changed

- Switched the documentation site from mdBook to Sphinx with the [Shibuya](https://github.com/lepture/shibuya) theme. Configuration, static assets and pinned requirements live in `docs-assets/` (replacing `book.toml` and `book-assets/`), and pages are listed in the `toctree` of `docs/index.md` (replacing `docs/SUMMARY.md`).
- Refreshed `docs/extending.md` source links and descriptions (`apply_declaration` property-group handlers, `z-index` now consumed by PPTX and SVG, inherited typography properties) and added `presentlib-xml` and `presentlib-cli` to the module layout in `docs/rust-architecture.md`.
- Refactored and modularized codebase for clean-code principles across all 19 workspace crates:
  - Extracted trendline and axis math from `presentlib-charts` into a dedicated math module and split chart renderers into per-kind modules.
  - Split `presentlib-decompile` slide parsing into per-shape-kind modules (`sp`, `pic`, `connector`, `frame`, `style`, `transform`).
  - Split `presentlib-style` declaration handlers into per-concern modules (`layout`, `box_model`, `decoration`, `text`, `smartart`, `border`, `grid`).
  - Decomposed oversized functions so every function and test across the workspace is $\le 99$ lines.
  - Replaced all 15 `#[allow(clippy::too_many_arguments)]` instances with typed parameter structs (`ContentTypesParams`, `SlideRenderInputs`, `MediaPictureInputs`, `MediaInputs`, `SmartArtSvgParams`, `RenderSlideInputs`, `ProjectEmitInputs`, `DeckHtmlInputs`, `MathSvgParams`, `MathBoxParams`) and drawing cursors.
  - Consolidated duplicate RFC 4648 base64 encoding and single-pass XML escaping into `presentlib-ir`.

## [0.2.0] - 2026-12-09

### Breaking Changes

- **`presentlib-ir`**: Added `strikethrough`, `highlight`, and `code` fields to `RichSpan`, `NodeKind::CodeBlock`, `direction` to `Transition`, `trigger` / `direction` / `delay_ms` to `Animation`, and `kind` / `secondary_axis` / `trendlines` to `ChartSeries` (all new fields use `#[serde(default)]` for JSON backwards compatibility).
- **`presentlib-style`**: Extended `ComputedStyle` with `border_style`, `border_sides`, `grid_template_columns`, `letter_spacing`, `text_transform`, and `text_decoration`. Callers inspecting borders should use `ComputedStyle::resolved_borders()`.
- **`presentlib-pptx` / internal crates**: Split monolithic `presentlib-pptx` internals into `presentlib-pptx-core`, `presentlib-pptx-text`, `presentlib-pptx-shapes`, and `presentlib-xml` (keeping `presentlib-pptx` as the public facade). `SlideEmitter::new` and `RunStyle` now carry `slide_targets` and typography transform/spacing fields.

### Added

- **Syntax-highlighted code blocks**: Added `<codeblock lang="..." title="..." line-numbers highlight="2,4-6" theme="light|dark">` and `<pre><code class="language-...">` backed by a zero-dependency, WASM-safe tokenizer (`presentlib-ir::highlight`) supporting Rust, Python, JavaScript/TypeScript, HTML/XML, CSS, JSON, Bash, SQL, YAML/TOML, and Go/C/C++/Java, rendered as editable PowerPoint shapes and matching SVGs.
- **Inline rich-text tags**: Added `<code>` (monospace font with subtle tint), `<s>` / `<del>` (strikethrough), and `<mark>` (highlight color via `bg` or inline `style="background: ..."`).
- **Internal slide links**: `<a href="#slide-N">` and `<a href="#SlideName">` now emit native PowerPoint slide-jump actions (`ppaction://hlinksldjump`) and internal slide relationships, plus matching SVG links.
- **CSS & layout polish**:
  - Wired `z-index` paint ordering across slides and containers in both PPTX and SVG.
  - Added `border-style` (`solid`, `dashed`, `dotted`), `border` style keywords, and per-side borders (`border-top`, `border-right`, `border-bottom`, `border-left` plus `-width`, `-color`, `-style`).
  - Added `margin-top`, `margin-right`, `margin-bottom`, and `margin-left` longhands.
  - Added `letter-spacing`, `text-transform` (`uppercase`, `lowercase`, `capitalize`, `none`), and `text-decoration` (`underline`, `line-through`, `none`).
  - Added CSS Grid stylesheet properties `grid-template-columns` (including `repeat(N, 1fr)`) and `grid-column: span N`.
- **Combo charts, secondary Y-axis & trendlines**:
  - Added `<chart kind="combo">` and per-series `kind="column|line|area"` and `axis="right"` across OOXML `<c:plotArea>` and SVG.
  - Added `<trendline type="linear|exponential|logarithmic|polynomial|power|moving-average" order period color dashed label display-eq display-r2 />` with native OOXML `<c:trendline>` and SVG regression curves.
- **Richer animations & transitions**:
  - Added `morph` (`<mc:AlternateContent>` with `p159:morph` and `fade` fallback), `split`, `reveal`, `cover` transitions, and `transition-dir="left|right|up|down"`.
  - Added `zoom`, `float-in`, `split`, exit (`fade-out`, `disappear`), and emphasis (`pulse`, `grow`) animations, plus `animate-trigger="on-click|with-previous|after-previous"`, `animate-delay`, and `animate-dir`.
- **Decompiler parity**: Best-effort round-trip parsing and HTML/CSS emission in `presentlib-decompile` for strikethrough, highlights, `letter-spacing`, internal slide links, dashed/dotted borders, combo charts/secondary axes/trendlines, and new transitions/animations/triggers.
- **Changelog & examples**: Added `CHANGELOG.md`, mdBook changelog integration, `scripts/extract-release-notes.py` for GitHub Releases, and `examples/v02_features.html`.

### Changed

- Modularized the Rust workspace with `presentlib-xml` (typed `quick-xml` writer), `presentlib-pptx-{core,text,shapes}`, `presentlib-decompile/src/emit/`, and `presentlib-cli/src/commands/`.
- Upgraded the mdBook documentation theme (`book-assets/`) with custom light/dark tokens, logo/favicon branding, callouts, and branded version redirect page.
- Updated `docs/html-reference.md`, `docs/css-reference.md`, `docs/rust-architecture.md`, and `docs/llms.txt` for v0.2.0 features and previously undocumented v0.1.0 primitives (`<connector>`, `<layout>`, `colspan`/`rowspan`, `crop`, log scale, `<ref-line>`).

## [0.1.0] - 2026-12-09

### Added

- Initial Rust compiler workspace (`presentlib-ir`, `presentlib-parse`, `presentlib-style`, `presentlib-layout`, `presentlib-charts`, `presentlib-math`, `presentlib-smartart`, `presentlib-script`, `presentlib-pptx`, `presentlib-svg`, `presentlib-decompile`, `presentlib-cli`, `presentlib-py`, `presentlib-wasm`).
- HTML + CSS + sandboxed QuickJS (`<script>`, `loadCSV`, `loadJSON`, `{{ }}`, `p-for`, `p-if`, `<component>`, `<slot />`) compiler producing native `.pptx` files and exact-layout SVGs via Taffy Flexbox/Grid and `cosmic-text`.
- 14 native OOXML chart types with embedded `.xlsx` workbooks, logarithmic axes, reference lines, and selective data labels.
- 23 native SmartArt diagram layouts with OOXML diagram parts and SVG rendering.
- LaTeX-to-OMML and SVG math compiler (`<math>` and inline `<m>`).
- `<connector>`, `<layout>`, merged table cells (`colspan`/`rowspan`), image `crop`, `dev` live-reloading Studio, `decompile` `.pptx` reverse-compiler, `lint`, `inspect`, and `verify` CLI commands, plus Python (`presentlib_rs`) and WebAssembly bindings.
- Versioned mdBook + `cargo doc` documentation workflow.

[Unreleased]: https://github.com/siddharthgolecha/presentlib/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/siddharthgolecha/presentlib/releases/tag/v0.1.0
