# Changelog

All notable changes to **presentlib** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Add sounds to animation steps and slide transitions, and play background music across a range of slides. Author cues in CSS or deck JavaScript, export editable audio to PowerPoint, and rehearse in Studio Presenter or Playground fullscreen.

## [0.8.0] - 2026-12-17

### Added

- Export native PowerPoint slide transitions, including Effect Options, legacy effects, and all three Morph modes. Set exact durations and click or timed advance. Decompile recovers transition settings and Morph names, and native verification compares them per slide.
- Preview transitions in Studio Presenter and Playground fullscreen. The shared player uses CSS, SVG for Morph, and Canvas for effects such as Page Curl.
- Author editable PowerPoint object animations in CSS or generate ordered sequences with deck JavaScript. Play effects and shape-triggered motion paths in Studio and Playground. The catalog includes the PowerPoint for Mac ribbon gallery and its direction and effect choices. Animate the background and paragraphs of a text box together or advance one paragraph at a time.
- Use `build --initial-preview` to hide entrance-animated objects in static SVG, PNG, and PDF previews. Use `allow-offslide` on objects and groups that intentionally extend beyond the slide.
- Configure native script and per-loop budgets with `--script-timeout-ms` and `--template-iterations`. The default native loop limit is 5,000 iterations. QuickJS supports decimal `toLocaleString` formatting for the documented locales.
- Add nine editable shape presets, including hexagons, stars, and directional arrows.
- Build `animate-sequence` steps in deck scripts with `presentlib.motion`: entrances, exits, loops, motion paths along smooth point lists, caption tracks timed by reading speed, and `end()` for the length of a self-running slide.
- Lay out Sankey flow diagrams in deck scripts with `presentlib.sankey`. Give it nodes and links; it returns a bar per node and a ribbon per link as editable shapes and pictures, with a left-to-right pour: rails first, then each column's ribbons, with each node filling as its flow arrives.
- Publish the `presentlib-deck` agent skill as a Claude Code plugin marketplace in the repository. It installs from git with Claude Code, the `skills` CLI or `gh skill`. Release source archives leave it out. Besides the general workflow, it has guides for self-running films and for corporate decks about any company: sourcing and reconciling filed figures, the slide plan of a results review, chart forms, branding for official and unofficial decks, and motion. A guide for decks that ask for a decision tells proposals and pitches to leadership in four beats: the problem and its consequence, its causes, one fix per cause, and a close on two options, one of them deliberately not acting. The deck script stops the build when a cause has no fix or a placeholder remains.
- Add the presentlib launch film to the Playground Motion examples and to `examples/transitions/presentlib-trailer/`. It replaces the continuous scroll story and plays as a self-running trailer built from native objects. It opens on what presentlib makes possible, reveals that every frame is an editable PowerPoint object, then shows code typed into a live preview, data-driven slides, templates, an AI agent's workflow, helpers to build on and the toolchain, and ends on the film's own slide and animation counts.
- Add cookbook scenario 6, an annual results review built from Apple's published FY2026 statements. A deck script checks that the statements reconcile, then derives every figure for ten infographic slides: income and cash flow diagrams, a segment map, margin waffles and a key-figures table. A two-slide opening zooms through a treemap of sales into the cover, and a two-slide close plays it in reverse, ending on a "Made with presentlib" credit. The flows pour column by column. Morph flies the product bands into the FY2026 column of the trend chart, and each category then spreads back across the years. Each part of the segment bar flies down from its region of the map. The deck embeds Inter under the SIL Open Font License and states that it is an independent demo, not affiliated with Apple.
- `lint` warns when `advance-after` fires before a slide's automatic effects end. `lint --typography` reports short text that wraps in the previews and numbers split from their units. `presentlib_svg::text_wraps` returns the wrapped lines.
- Add a four-slide decision brief to the cookbook and the deck skill. It uses an illustrative run trace to explain a missed release cutoff, maps each bottleneck to a pilot change, and ends with the pilot cost and a credible alternative.

### Changed

- Invalid transition values now produce source-located warnings. Rust callers constructing slides or transitions with struct literals should supply the new advance, option, and speed fields. Transition directions use `TransitionDirection`, which also supports diagonals and center.
- Studio and Playground start the `advance-after` timer at the end of the incoming transition. Object animations run during that interval. The Escape Velocity film and trailer specify full scene durations.
- Cache template bindings for reuse across expressions. Component props remain accessible through `props` when a name is already bound in the script or enclosing template.
- Write `verify` output to `./verify/<deck-stem>/` by default. Report-only `verify --native` uses a temporary directory unless an output directory is supplied.
- Read media parts through `PackageParts::media()` in `presentlib-pptx-core`.

### Fixed

- Expand static templates in native and WASM builds, forward use-site geometry and Morph IDs, and give multi-root templates a group when the invocation supplies root attributes.
- Decode decimal and hexadecimal HTML character references in text and attributes. Preserve non-breaking spaces through text parsing.
- Inherit slide typography, use font fallback for missing glyphs, and render letter-spaced wrapping and text opacity correctly in previews.
- Match PowerPoint's four Wipe directions and compose overlapping entrance and emphasis effects. JSON animation steps inherit the CSS trigger when they omit their own.
- Start browser Morph from the outgoing object's displayed position and keep incoming entrance objects hidden during the transition. Interpolate supported shapes' geometry, rotation, and solid paint in SVG.
- Recover Studio playback by refetching stale revisions and keep the presenter within its viewport. Keep linked slide navigation available on animated slides.
- Reuse PPTX image parts with identical bytes and formats while preserving individual crops. This reduced the Escape Velocity PPTX by 48.6%.
- Declare the Playground's WOFF2 build dependencies for local development and CI, including Brotli.
- Apply series and chart `format` codes to data labels in chart previews, so a label such as `37.0` matches the exported PowerPoint chart.
- Load embedded fonts in PowerPoint. Font parts are now EOT-wrapped and the presentation sets `embedTrueTypeFonts`; before, PowerPoint showed a fallback font such as Calibri.
- Use the deck's body font for chart text in PowerPoint. Charts now set chart-level text properties, so axis and data labels no longer fall back to Calibri.
- Animate table cell overlays (sparklines, data bars and cell shapes) and table captions with their table in PowerPoint. Before, they stayed on the slide while the table entered.
- Keep the aspect ratio of SVG fallback images, render them at up to 1,024 px on the long side and anti-alias them. Keynote, LibreOffice and Google Slides show these images.
- Draw SVG fallback images with the styles and transforms the SVG sets on groups. Shapes inherit `fill`, `stroke`, `stroke-width` and `fill-rule` from the elements around them, `transform` applies to any element, and the subpaths of a path fill together, so counters and other holes stay open. Before, an outline icon inside `<g fill="none" stroke="…">` filled solid black, and text outlines drawn through a `transform`, such as the presentlib wordmark, filled most of the image.
- Keep table sparklines in the middle half of their cell, level with the row's text.
- Keep SmartArt text at its drawn size in PowerPoint. PowerPoint draws a diagram from its data model and layout definition, not from the saved drawing. The data model now repeats each item's text size and font as custom text, and presentation points name the layout node they belong to. The layout definition starts items at the drawing's size, shrinks them only to fit, and gives chevron steps the drawing's flat-backed first step and tip depth. Before, PowerPoint used its own default size and deep chevrons, so short labels such as "Layout" broke between letters and spilled out of their shapes.
- Preserve connector directions and arrowheads, hierarchy branches, timeline stems and matrix axis labels when PowerPoint lays out SmartArt. Keep the matrix labels in the HTML when decompiling a deck.
- Keep SmartArt pictures visible after saving and reopening the deck in PowerPoint. Embed each picture in the diagram data model so PowerPoint can rebuild the picture and its caption separately.
- Repair the guide's accessibility example by placing both images beside its source. Keep the corporate Playground footer on one line and check it with the native CLI in CI. Refresh the showcase exports and bring the examples into compliance with the deck skill's accessibility and typography checks.
- Place text on the same baselines in PowerPoint and the preview. PowerPoint's single line spacing is 1.2 times the font size, so `line-height` is now divided by 1.2 when written as proportional spacing (the default 1.35 becomes 112.5%). Before, multi-line text in PowerPoint was 20% looser than its layout, and centred or bottom-aligned labels sat low; a 66 pt label in a 92 pt pill was 16 pt below centre. Previews now put the first line where PowerPoint does, decompiling reads proportional spacing back the same way, and the 1.05 minimum line height applies to PowerPoint output too.
- Keep table rows at their laid-out height in PowerPoint. Every cell paragraph now carries the cell's text size. Before, an empty cell, such as one holding a sparkline, used PowerPoint's 18 pt default. Its row grew, so later rows moved down, the last rows could cover the text below the table, and sparklines drifted off their rows.
- Play chart builds by series, category, series element or category element part by part in PowerPoint. The writer now emits one effect per part, and the chart background enters with the first. Before, PowerPoint wiped the whole chart in at once. Each part plays for the step's duration, as in the browser player, and lint counts every part against `advance-after`. Decompiling such a file gives back one build step.
- Correct four Escape Velocity figures: the Saturn V's payload to the Moon, the length of the Apollo 11 moonwalk, Hubble's observation count and Oleg Kononenko's days in space.
- Keep braces written as character references out of template expansion, so `&#123;{ name }}` shows `{{ name }}` instead of being evaluated. Decompiled decks that show `{{ }}` as text, which the decompiler writes this way, now rebuild with the script engine on. Before, the rebuild failed with a JavaScript error.

### Security

- Bound animation declarations, expanded timelines, embedded playback media, and the animation work retained by Studio and Playground. Cap the combined size of generated preview SVGs.
- Restrict Studio API and asset requests from other browser origins and enforce a same-origin script policy.
- Reject active object and control elements when copying PowerPoint slides or templates.
- Pin CI and publication actions to commit SHAs, disable checkout credential persistence, and build published documentation without a restored compiler cache.

## [0.7.0] - 2026-12-15

### Added

- Export editable PowerPoint text with paragraph indents, tabs, list markers, text columns, and vertical text. Check whether text fits its columns and report overflow.
- Animate paragraphs in sequence or start named groups on one click. Add the `blinds-in` and `fly-out` effects, adjustable preset shapes, and native connector controls.
- Bind charts and tables to PowerPoint placeholders. Resolve inherited placeholder geometry through each layout’s slide master.
- Use `presentlib inspect --native` to see which authored features export natively. Use `presentlib verify --native` to see which slide XML signatures survive decompilation and rebuild. The quarterly review example reports losses in text columns, list formatting, paragraph animations, and shape adjustments during that round trip.
- Extend the native Rust compiler with JavaScript functions, data providers, custom elements, and ordered transforms. The quarterly review example includes a custom Rust host.

### Fixed

- Make the templates and slide reuse guide build in strict mode. The example uses its generated blank PowerPoint layout and resolves colors from the inherited theme.

### Security

- Share one byte budget across deck markup, includes, linked stylesheets, and linked components. Bound expanded ZIP reads in native verification.
- Validate the content type and XML of copied PowerPoint parts. Reject unapproved PowerPoint actions during template import and slide reuse.
- Write decompiled files through directory handles and replace each output file atomically to protect existing symlink and hard-link targets.
- Update `quick-xml` to 0.41.0 and `zip` to 9.0.5 to address published dependency advisories.

## [0.6.0] - 2026-12-15

### Added

- **Standard HTML5 parity:** Native editable support for semantic elements (`h4`–`h6`, `<blockquote>`, `<figure>`/`<figcaption>`, `<dl>`/`<dt>`/`<dd>`, `<header>`, `<footer>`, `<main>`, `<article>`, `<aside>`, `<nav>`, `<address>`), rich inline elements (`<small>`, `<kbd>`, `<samp>`, `<var>`, `<ins>`, `<abbr>`, `<cite>`, `<q>`, `<time>`, `<wbr>`), block-level `<a href title>` (native `a:hlinkClick` with tooltips and internal `#slide` jumps), `<ol start type reversed>` / `<li value>`, table `<caption>`, `<colgroup>`/`<col>`, and `<tfoot>` (`lastRow="1"`).
- **Native editable HTML5 widgets:** Compile `<progress>`, `<meter>`, `<picture>`/`<source>`, `<fieldset>`/`<legend>`, and `<input type="checkbox">` / `<label>` into grouped native PowerPoint shapes and matching SVGs.
- **Reusable components everywhere:** Forward and merge `class`, `id`, `style`, `data-*`, and `aria-*` onto single-root `<component>`/`<template>` instances, support named `<slot name="...">` with fallback content, and expand static components/templates even without QuickJS (including `presentlib-wasm`).
- **Global HTML attributes & advisory diagnostics:** Support `hidden`, `lang` (`a:rPr lang`), `dir="rtl|ltr"` (`a:pPr rtl="1"`), `aria-label`, and `aria-hidden`, and emit non-fatal `DiagnosticLevel::Advisory` diagnostics with line/column for unsupported standard HTML tags.
- **CSS companion support for HTML5 & charts:** Added `accent-color`, `background`/`border-radius` styling on `<progress>`, `<meter>`, and `<input type="checkbox">`; `list-style-type` / `list-style` on `<ol>`/`<ul>`; CSS `direction: rtl|ltr`; `caption-side: top|bottom` plus CSS cascades onto `<table><caption>`, `<fieldset><legend>`, and checkbox `<label>`; HTML5 pseudo-classes (`:checked`, `:link`, `:dir(...)`, `:lang(...)`); and real stylesheet rule matching on chart `<axis>` selectors (`chart axis[pos="left"] { gridline-color; gridline-width; gridline-dash; }`).
- **Native chart axis controls, autoscaling & visual parity:** Extend `<axis>` with `major-interval`, `minor-interval`, `tick-direction`, `minor-tick-direction`, separate `major-gridlines`/`minor-gridlines`, CSS gridline color/width/dash styling (`--gridline-*` / inline axis style), and explicit `autoscale="locked|auto"` (allowing PowerPoint to rescale after Edit Data in `auto` mode while preserving `v0.5.0` locked parity by default). Align `<plot-area>`, horizontal-bar outside data labels, pie/doughnut sizing, series marker styles (`marker="..."`), and combo trendline legend entries across browser SVG and PowerPoint.
- **Decompiler recovery:** Recover shape/picture hyperlinks and tooltips (`<a href title>`), `lang`, `dir="rtl"`, `<ol type start>`, and explicit `<axis>` intervals, tick directions, and gridlines from `.pptx` files.

### Changed

- **Clean-code workspace refactor:** Split oversized modules (`presentlib-parse/src/html/lower/`, `presentlib-decompile/src/layout_infer/`, `presentlib-svg/src/table/`, `presentlib-layout/src/extract/`, `presentlib-cli/src/commands/dev/`), shortened long/multi-argument functions with crate-private parameter structs across all crates, eliminated production `expect`/`unreachable!` sites, and consolidated shared OOXML unit constants (`OOXML_ANGLE_UNITS_PER_DEG`, `OOXML_PCT_UNITS`) in `presentlib-ir::units`. No output changes.

### Security

- **Compiler, layout & export hardening:** Prevent exponential `<slot>` amplification in static component expansion, clamp table `colspan`/`rowspan` and nested-table LCM dimensions, cap `<grid columns>` track counts, enforce cumulative `<include>` nesting depth, bound CSS selector backtracking and script heap-byte emission, validate `@font-face` font headers/budgets and CSS-escape emitted family names, escape `render_reused_slide` `preview` URLs and restrict `safe_hyperlink` external whitespace/delimiters, cap ChartEx treemap depth iteratively, bound pure-Rust SVG line rasterization, disable `usvg` filesystem resolution and bound raster dimensions in `<zoom>` thumbnails, disallow `None` root CWD fallback in `read_asset_from`, and fix UTF-8 slicing panics in syntax highlighting.
- **OOXML, CLI Studio & decompiler hardening:** Block active/executable OOXML parts and relationships (VBA/ActiveX/OLE) during template/slide import, allowlist media extensions, validate Studio HTTP `Host` headers against DNS rebinding, restrict Studio static assets to safe extensions (blocking dotfiles), isolate Studio slide SVGs in `<img>` elements with security headers, bound PNG export pixel allocations, escape `{{` in decompiled HTML attributes and newlines in decompiled CSS, bound decompiler ChartEx `ptCount`/XML depth/SmartArt depth/ZIP entries, and validate decompiled external hyperlinks and non-ASCII hex colors.
- **Playground & build tooling hardening:** Eliminate DOM HTML/CSS injection in Playground Output, Assets, and Preview panels; block CSS comment/escape smuggling in `sanitizeSvg`; enforce ZIP central-directory/local-header range checks and capped streaming inflation in `importProjectZip`; guard prototype-poisoning keys (`__proto__`, `constructor`, `prototype`); upgrade `vitest` to `4.1.12` (resolving 3 npm audit advisories); and tighten shell/workflow input validation.
- **Second-pass compiler, layout, chart, diagram, math & CLI hardening:** Prevent Taffy negative-implicit grid crashes (`auto / 1`) and `find_size_of_fr` infinite loops via finite unit/CSS bounds; enforce `<slot>` depth multiplication, `<style>`/`<header>` byte budgets, `interpolate_str` mid-string caps, O(N) `dedent_code`, parent-linked CSS `VarScope`, and generated-content budgets; fix `white-space: pre` multi-line UTF-8 slicing and `font-size: 0pt` panics plus huge `box-shadow` regions in SVG; reject crafted `.ttc` collections early and cap cumulative user font bytes; eliminate `O(2^d)` measurement blowup in math `aligned` and escape math colors; harden SmartArt hierarchy recursion, timeline clamping, and Flowchart cycle/edge/dummy budgets; guard `NaN`/`Inf` across charts, SmartArt, and SVG PNG fallback (`f32::total_cmp` and pixel-blend budgets); enforce MIME-aware SVG validation during PPTX template/slide reuse; escape cross-run `{{` in decompiler spans, run `verify_roundtrip` without scripts, cap ChartEx levels and nested card inference; gate system fonts and raster dimensions during CLI PNG/PDF/Studio export; and enforce aggregate Playground upload limits.

## [0.5.0] - 2026-12-14

### Added

- Expand CSS selectors, scoped custom properties, slide-size media queries, relative units, and export-time Flexbox and Grid layout.
- Export CSS-generated text, styled table cells, independent corner radii, shadows, supported 2D transforms, and picture crops as editable PowerPoint objects.
- Report skipped CSS through advisory diagnostics, include source locations in Python diagnostics, and recover supported resolved geometry and text styles during decompile.
- Add a browser playground with a stateful WebAssembly compiler, bundled preview fonts, local project files, and editable PowerPoint export.
- Add compiler security profiles, configurable resource limits, and caller-supplied WebAssembly assets.

### Changed

- Confine authored file reads to approved asset directories, require self-contained SVG resources, and validate imported PowerPoint relationships before copying package parts.
- Use shared value-axis bounds, tick intervals, and gridlines in the browser preview and editable PowerPoint charts. Exported value axes retain these settings until they are reset to automatic in PowerPoint.
- Unsupported selectors cause an ordinary selector list to be skipped. Update rules that previously relied on partially matching an unsupported selector.
- Rust callers constructing CSS IR, computed styles, layout nodes, or rich text with struct literals should supply the new fields or use the available defaults. Exhaustive matches on affected enums need to cover the new variants.

### Fixed

- Detect custom-property cycles through every `var()` fallback, including fallbacks that are never selected.
- Resolve percentage font sizes on HTML attributes against the inherited parent font size.
- Match horizontal bar order, stacked-area totals, arrow shapes, and table borders more closely across browser and PowerPoint output. The playground roadmap uses grouped editable shapes and text.
- Use bundled fallback fonts in native PNG and PDF export when the requested font is unavailable, preserving selectable PDF text.

## [0.4.0] - 2026-12-13

### Added

- Attach connectors to native shapes and preserve supported attachments through decompile.
- Export native alt text and decorative markers, with optional accessibility checks in `lint`.
- Style individual table cells, size columns from content, and add editable data bars, sparklines, and visual overlays.
- Export native chart error bars, chart data tables, and ChartEx waterfall, funnel, and treemap charts with editable workbook data. Add editable chart callouts.
- Reuse same-size local PowerPoint slides with their native content and create Slide, Section, and Summary Zoom navigation.
- Inspect slide objects and diagnostics in Studio, navigate by section, and rehearse with a presenter view and timer.
- Export PNG previews and multi-page PDF directly from `build`.

### Changed

- Split chart OOXML generation, QuickJS expansion, and style computation into smaller modules. Consolidated shared helpers for worksheet rows, connector endpoints, and presets.
- Rewrote the user guide as ten chapters, from a first deck to templates, integration, quality checks and end-to-end recipes. Every chapter links to runnable examples in `examples/guide/`, and the README, documentation index and API reference now point at the new chapters. The `examples/v040/` decks moved into the guide as neutral examples.
- Added Mermaid diagrams and slide preview images to the user guide and the reference pages. `scripts/render-docs-images.sh` regenerates the previews from `examples/`.
- Added `scripts/build-legacy-docs.sh` and manual `docs.yml` inputs so the `v0.1.0` and `v0.2.0` docs can be rebuilt with the current Shibuya theme, and a published version can be rebuilt from a chosen ref.
- Refactored long functions and duplicated helpers in the PPTX, layout, chart, and PPTX shape emitters into smaller named functions. No output changes.

### Fixed

- Write chart data tables after the chart axes in PowerPoint files. Report an error when a table is requested on a combo chart, including a chart with a secondary axis.
- Use the presentation’s section IDs for Section and Summary Zoom destinations. Include slides outside named sections in default sections so PowerPoint can navigate to the first named section.

### Breaking Changes

- Rust callers using struct literals should supply the new fields in `ChartSpec`, `ChartSeries`, and `TableCell`, or use their defaults where available. Exhaustive matches on `NodeKind` and `PptxError` need to handle the new Zoom and slide import cases.

## [0.3.0] - 2026-12-12

This release includes the features and workspace changes recorded under the 0.2.1 development snapshot.

### Added

- **Diagram providers** for CLI builds and Studio. Use local draw.io Desktop, Mermaid CLI, or a custom provider configured with `--diagram-config`. External diagrams can embed SVG with a PNG fallback, and structured custom diagrams export as individually editable PowerPoint elements. The built-in Rust renderer remains the default.
- A user guide with runnable examples covering layout, styling, data, Studio, integration, and slide quality.

### Breaking Changes

- **`<layout>` roots no longer match `slide` CSS rules.** The root of a deck `<layout>` is now tagged `layout`. A rule such as `slide { padding: 30pt }` used to inset the layout's shapes. Style layouts with `layout { ... }` rules or attributes on `<layout>`. Remove `padding="0"` workarounds.
- **`presentlib-layout`**: `LayoutTemplate` has a new `slot: Option<Rect>` field, which affects struct literals.
- **`presentlib-style`**: `ComputedStyle::grid_template_columns` is now `Option<Vec<GridTrack>>` instead of `Option<Vec<f32>>`.

### Fixed

- **Diagram flowchart edges no longer run through nodes.** An edge that skips a layer used to be a straight line across the nodes in between, with its label on top of them. The layout now adds dummy tracks for long edges and aligns them with node centres where possible. Edges attach to the centre of a side, including the tips of diamonds and circles. Compatible branches share a right-angled channel. Labels sit on their edge and reserve space. Back edges keep the arrowhead at the original target. In the `.pptx` each flowchart edge is a freeform line (`p:sp` with `a:custGeom`). The `decompile` command reads it as a rectangle with a warning, as it does other custom paths. Layouts of existing diagrams change.
- **`<slot />` in `<layout>` now works as documented.** The slot is kept as a box (tag `slot`, `flex="1"` by default). A slide that names the layout is laid out inside the slot's rectangle, so its padding, gap and alignment apply there. Layouts without a slot still act as backdrops. A layout with several slots warns and uses the first.
- `<slot>` elements outside component bodies are no longer removed by script expansion.
- **CSS `grid-template-columns`** now accepts lengths and percentages (`200pt 1fr 25%`), `minmax()` and `repeat(N, <tracks>)` with any track. Before, lengths were dropped and `repeat()` ignored its track, so such grids collapsed to the wrong columns. A value with an unsupported track is ignored as a whole.
- **The SVG chart preview now matches the `.pptx` more closely.** It draws the legend (position, wrapping, pie and doughnut slices), data labels on column, combo and line charts (honouring `show-values` and `label-points`), value-axis numbers on every bar, column, line, area, combo and scatter chart (including the right axis, log axes and 100% stacks), and axis titles. The plot shrinks to leave room for them, so SVG output for charts changes. Radar previews still draw no value labels.

## [0.2.1] - 2026-12-11

Development snapshot included in the public v0.3.0 release.

### Breaking Changes

- New Rust IR, style, and layout fields for templates and presentation features affect callers that use struct literals. Exhaustive matches on `NodeKind` or `PptxError` need to handle the added variants.
- **`presentlib-ir` / `presentlib-parse`**: template loading moved out of the IR crate so it no longer depends on `zip` or `quick-xml`. `TemplatePackage::load` and `TemplatePackage::from_bytes` are now `presentlib_parse::load_template` and `presentlib_parse::parse_template`, and `presentlib_ir::TemplateError` is now `presentlib_parse::TemplateError`. The `TemplatePackage` data types and their lookup methods stay in `presentlib-ir`.

### Added

- **Mermaid diagrams**: new `presentlib-diagram` crate and `<diagram>` element compiling a Mermaid subset (`flowchart`/`graph` and `sequenceDiagram`) into native, editable PowerPoint shapes and connectors, with the same shapes in the SVG preview.
- **Corporate templates**: `<deck template="brand.pptx">` and the `--template FILE` flag on `build`, `lint`, `dev` and `inspect` inherit theme colours, fonts, masters and layouts from a `.pptx`/`.potx`. `<slide layout="...">` selects a template layout and `placeholder="..."` binds elements to layout placeholders.
- **Vector graphics and icons**: inline `<svg>`, `<img src="*.svg">` and built-in Lucide `<icon>` are embedded as native `asvg:svgBlip` vectors with PNG fallbacks.
- **Media**: `<video>` and `<audio>` with `poster`, `autoplay`, `loop` and `muted`.
- **Document structure**: `<section name="...">` creates native PowerPoint sections, `<notes>` accepts rich content (paragraphs, lists, inline formatting), and `<deck>` accepts `author`, `subject`, `company`, `description` and `keywords`.
- **CSS**: `radial-gradient(...)`, `background-image: url(...)` with `background-size`, `rgb()`/`rgba()` inside gradients, and `@font-face` with optional font embedding (`font-embed`).
- `examples/v021_features.html` showcasing the features above.
- Permanent snapshot test suites across the workspace covering all chart kinds (14 plus combo), computed styles, flowchart and sequence diagram layouts, syntax highlighting across 17 languages, template package extraction, OOXML presentation bundles, parser output and decompile roundtrips.
- Workspace-wide lint configuration in the root `Cargo.toml` and `clippy.toml`, checked in CI with `cargo clippy -- -D warnings`.

### Changed

- Switched the documentation site from mdBook to Sphinx with the [Shibuya](https://github.com/lepture/shibuya) theme. Configuration, static assets and pinned requirements live in `docs-assets/` (replacing `book.toml` and `book-assets/`), and pages are listed in the `toctree` of `docs/index.md` (replacing `docs/SUMMARY.md`).
- Refreshed the documentation for the current codebase: repaired the source links in `docs/extending.md` (removed line-number anchors and pointed at the split `declarations/` and `slide/` modules), brought `docs/rust-architecture.md`, `docs/rust-api.md`, `docs/css-reference.md` and `docs/llms.txt` in line with the code, and updated `README.md` and `CONTRIBUTING.md` (CI checks, Python versions, docs workflow triggers, new example).
- Fixed the `presentlib verify --help` text, which said PNGs where the command renders a PDF.
- Refactored the workspace for readability:
  - Moved trendline and axis math out of `presentlib-charts` into a `math` module and split the chart renderers into one module per chart kind.
  - Split `presentlib-decompile` slide parsing into per-shape-kind modules and `presentlib-style` declaration handlers into per-property-family modules.
  - Split `presentlib-ir` syntax highlighting into per-language modules.
  - Broke up oversized functions so every function and test is at most 99 lines.
  - Added typed parameter structs for long render signatures and retained the original public math and SmartArt render functions.
  - Consolidated duplicate base64 encoding and XML escaping into `presentlib-ir`.
  - Moved the `presentlib-pptx` tests and template fixture into a `tests` module, and split `presentlib-pptx-shapes` `shapes.rs` into `geometry`, `text`, `picture` and `connector` modules with one shared picture builder.
  - Split `presentlib-layout` extraction and font loading into smaller functions, moving `@font-face` loading into a new `fonts` module with named OS/2 constants.
  - Broke the `presentlib-math` parser's environment and n-ary parsing and the `presentlib-script` runtime setup into single-purpose helpers with named limits, and split the combo and radial plot builders in `presentlib-charts`.
  - Folded the one-file `presentlib-pptx-text` crate into `presentlib-pptx-shapes` as a private `text_body` module. Only `build_notes_tx_body` is still exported, and the other text helpers are `pub(crate)`.
  - Removed the unused `presentlib_pptx_core::template` re-export and the unused `serde_json` dependency of `presentlib-ir`.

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

[Unreleased]: https://github.com/siddharthgolecha/presentlib/compare/v0.8.0...HEAD
[0.8.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/siddharthgolecha/presentlib/releases/tag/v0.1.0
