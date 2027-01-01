# Changelog

All notable changes to **presentlib** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.12.0] - 2027-01-01

### SDK preview

- Author slides from Rust, Python, Node.js/TypeScript, or the browser worker using the same Rust compiler. Static HTML/CSS and typed documents share a pipeline for editable PPTX, SVG previews, layout inspection, and lint diagnostics.
- Build decks in Python with the context-manager `presentlib` API (`Deck`, `Slide`, `with row()/column()/card()`), including `Theme` presets, `presentlib.components`, typed `Animation`/`Transition` presets, rich native charts (axes, legends, trendlines, error bars, combo charts, and ChartEx), styled tables, inline rich text and Markdown, `box_of()` layout inspection, and `preview()`. Documents compile in one GIL-released Rust call via SDK v1 (`rich-document`), with zero runtime Python dependencies and full `presentlib_rs` compatibility.
- Compile [version 1 SDK requests](docs/sdk/public-contract.md) asynchronously through the private native Node addon or the existing browser worker. The [SDK examples](examples/sdk/README.md) cover local installation and migration.
- Build editable charts from ordered data with comma and Unicode labels, and adapt records or optional NumPy, pandas, and Polars inputs without adding core Python dependencies.
- Compile Python-authored documents and static virtual source directly to PPTX bytes, SVG and layout in one call, with typed diagnostics and atomic file saves.

### Added

- Position a non-repeating background image with CSS `background-position`, including under an existing gradient overlay.
- Indent the first line of ordinary text boxes and labeled shapes with CSS `text-indent`; PowerPoint keeps the indent editable. SVG preview line breaks may differ.
- Balance two- or three-line headings with CSS `text-wrap: balance`. SVG and PowerPoint use the same computed breaks; PowerPoint keeps editable text with native soft breaks.
- Align nested grid children to explicit parent rows with `grid-template-rows: subgrid` in the supported direct-child layout subset.
- Link to a named custom show with `#show:Name` and optional `?return=true`, or set kiosk and looping behavior with `<deck kiosk="true" show-loop="true">` for PowerPoint playback.
- Read inert inline `application/json` data in scripts and template expressions with `loadJSONBlock(id)`.
- Gate CSS rules with `@supports` declaration conditions and use `revert-layer` to recover lower-layer declarations and custom properties.
- Set editable PowerPoint text to the `arch-up` or `arch-down` warp preset. Decompile preserves named warp adjustment guides; SVG and browser previews show unwarped text and report the limit.
- Preserve supported PowerPoint 3D ambient, point, spot and directional lighting, including sRGB colors and numeric settings, in `native-view`. Native verification compares the imported light setup after rebuild; static previews continue to use the poster.
- Query a layout container's content height with `@container (min-height: …)` or `block-size` conditions. Set `container-type: size` on the ancestor; `inline-size` containers still answer width queries only.
- Align nested grids to explicit parent columns with `grid-template-columns: subgrid`. Inherited tracks share the parent gap and account for intrinsic sizes of descendants.
- Use `fit-content(length or %)` in min/max width and height to clamp a limit between the measured intrinsic sizes.
- Use a single `filter: drop-shadow(...)` on an opaque solid-filled shape or a picture. SVG uses the clipped picture's alpha, and PowerPoint keeps the cropped picture and its native shadow editable. Filter chains remain unsupported.
- Use diagonal CSS gradient directions such as `to top right`. The direction accounts for the painted box's aspect ratio in SVG previews and editable PowerPoint fills.
- Clip a picture with `circle()` or `ellipse()` using explicit radii and an optional center. The crop and mask remain editable in PowerPoint.
- Use edge-relative CSS `object-position` values such as `right 12pt bottom 8pt` for native pictures and previews.
- Preserve supported custom picture-mask adjustment values, guides, and XY or polar handles when decompiling and rebuilding native PowerPoint pictures. Literal mask paths remain available to SVG previews; formula-driven path vertices are diagnosed.
- Place project-local CSS imports in named cascade layers with `@import "theme.css" layer(theme);`; nested layers stay beneath the imported layer, and important declarations follow reversed layer precedence.
- Define ordered native PowerPoint custom shows with `<custom-show name="Executive" slides="decision,intro" />`. Decompile preserves the slide order.
- Build native ChartEx histograms from one editable raw-value series and bin width, named box-and-whisker samples with quartile and outlier settings, and hierarchical sunbursts from nested items or editable paths and values. Decompile round-trips the input data and previews show the computed distributions and rings.
- Select a responsive picture density for PPTX and preview exports with `build --image-density` and for preview-only SVGs with `render --image-density`; the default remains 1×.
- Use `<details static>` to show only a disclosure summary, or add `open` to include its body in the exported slide.
- Use adjacent `p-else-if` and `p-else` branches in templates, including inside loops. Direct WASM builds can expand static component props and slots without QuickJS.
- Preserve CSV identifiers with `loadCSV(path, { strings: ["account_id"] })`. Duplicate headers and malformed quoting now report where the problem occurred.
- The [download page](https://siddharthgolecha.github.io/presentlib/download/) detects your operating system and lets you choose a different platform or processor. It links directly to files in the latest stable release and shows installation instructions for Windows, macOS and Linux.
- The release workflow now builds a Windows x64 installer that adds presentlib to your user PATH, macOS packages for Apple Silicon and Intel, and Linux DEB and RPM packages for x86-64 and ARM64.

### Changed

- The homepage and download page share navigation, typography and light, dark and system theme settings.

### Fixed

- Keep legacy classic-script `export` handling from rewriting multiline string literals or comments.
- Resolve HTML `rowspan="0"` through the end of the current table row group, within the existing span limit.
- Render rounded corners, elliptical path arcs, basic local gradients, and transformed text in SVG-to-PNG PowerPoint fallbacks. Report omitted effects while preserving the source vector.
- Report original file locations for failing template expressions and imported modules, with component use-site context where available.
- Position implicit CSS gradient stops between their neighboring stops and keep descending explicit positions from reversing the stop order. SVG and editable PowerPoint fills use the same positions.
- Report unknown built-in icon names as errors with `--fail-on-unsupported` and suggest a known name for simple typos.
- Preserve native soft breaks and significant whitespace in decompiled text, including balanced titles and indented code. Native verification now retains all 37 animated slides in the launch film.
- Preserve literal custom shape paths and fractional absolute positions and sizes on rebuild. Native verification no longer reports lost rounded rectangles in the animation catalog or lost custom paths in Guide 02.
- Resolve named custom-show links in `lint --strict`, and place a log chart's category-axis crossing at the value-axis minimum instead of zero.
- Keep whole-point layout rounding when an absolute size or offset uses mixed percentage and length math. Decode CSS string escapes such as `\2002` in generated content.
- Reject `<ref-line>` on native ChartEx charts, including histograms, instead of silently dropping it.
- Reuse SVG fallback fonts within a PPTX build and index class and ID selectors so large decompiled decks stay within the CSS cascade budget. Local three-run median build times fell from 7.34 s to 1.37 s for Escape Velocity and from 1.93 s to 0.30 s for Annual Review.
- Correct the bivariate-bicycle encoding-rate notation to `k/(2n) = 1/24` in the QEC threshold example and replace stale slide-number references with named lookups.
- Generate valid TypeScript declarations for optional integer fields in SDK requests.
- Include `<details>` and `<summary>` in the Playground's language metadata for editor completion.

### Security

- Bound CSS cascade work across the deck, cap condition and layer nesting, and avoid repeatedly scanning stylesheet prefixes for source locations.
- Limit aggregate XML tree construction when importing PowerPoint packages, without raising the per-part limit.
- Bound expanded local SVG references before displaying Playground previews, and close idle Studio WebSockets when the client disconnects.

### Validation and known limitations

- Added a pixel regression test for mixed raster/SVG picture order in `--png` exports. The reported missing picture did not reproduce; no renderer change was needed for the tested cases.
- Explicit connector coordinates are relative to the nearest explicitly grouped ancestor, or to the slide otherwise. Add `group` to a positioned stack to use stack-local coordinates; animating the connector itself does not change its coordinate origin.
- SVG and PNG previews still draw matrix delimiters as vertical bars. Native PowerPoint equations retain the authored delimiters.

## [0.11.0] - 2026-12-31

### Added

- Add `<model3d src="model.glb" poster="model.png">` for self-contained glTF 2.0 models. Set `yaw`, `pitch` and `roll` to choose the initial view. The Playground can render supported models at that view, with the PNG as a fallback. Static SVG exports use the poster, and browser model animation is not supported. `inspect --native` reports model identity, asset size and view; `verify --native` compares them after a round trip. Try [`examples/model3d`](examples/model3d/README.md).
- Add local WebVTT captions and subtitles with `<video><track src="…" kind="captions" srclang="en" label="English" /></video>`. PowerPoint round trips retain supported media or slide caption placement. Browser playback uses `default` to select the initial track and displays captions on the video; PowerPoint uses its own caption selection setting. Try the [media deck](examples/guide/03-content/media/deck.html).
- Recover editable freeform shapes from literal DrawingML line and Bézier paths, including supported guides and adjustment handles. Decompile reports formula-driven path coordinates it cannot preserve.
- Preserve supported custom freeform connection sites and text bounds, and quadratic picture masks with their native crop.
- Preserve numeric elliptical `arcTo` commands in editable picture masks, including their clockwise sweep and crop, and render them in SVG previews.
- Skip `<slide hidden>` in sequential presentations without changing link targets; `hidden="false"` keeps a slide in the show. Set the first displayed slide number with `<deck start-slide-number="…">`. Both settings survive native round trips, and `verify --native` compares them, including with `--fail-on-loss`.
- Rotate or uniformly scale explicit groups around `transform-origin` while keeping their PowerPoint children editable and connectors attached.
- Compose stylesheets with project-local `@import`, cascade layers, and `:has()` selectors. A `@layer` order statement can come before the imports and sets layer precedence across the imported files.
- Use named or unnamed `@container` queries against the laid-out content width, including percentage, Flexbox, and Grid sizes. The compiler warns if query results do not stabilize within four passes.
- Select local audio and video files from ordered HTML `<source>` children when the parent has no `src`.
- Shorten fixed-width text with `text-overflow: ellipsis` or `line-clamp`, retaining editable visible text and reporting truncation.
- Use `calc()`, `min()`, `max()` and `clamp()` to mix absolute lengths and percentages in sizes and offsets. For example, `width: calc(100% - 24pt)` uses the same percentage basis as `width: 100%`.
- Use `repeat(auto-fit, minmax(160pt, 1fr))` on an explicit Grid axis to collapse empty tracks and give the space to populated tracks. Use `auto-fill` to keep the empty tracks instead.
- Use logical margin and padding properties, `flex-basis: content`, and `min-content`/`max-content` in min/max size properties.
- List fallback faces in `font-family`. If the first available face lacks a glyph, Presentlib tries the next face. Measurement, SVG previews and editable PowerPoint text runs use the resolved faces, and runs that use a theme face keep their native theme reference.
- Number figures or sections with `counter-reset`, `counter-increment` and `counter()` in generated text. Counters follow document order across slides, and the numbers export as editable text.
- Clip a picture with one simple `clip-path: polygon(...)` using percentages or lengths. Presentlib intersects the polygon with the existing crop and exports an editable picture mask.
- Put a linear or radial gradient over a local background image. SVG paints the image first; PowerPoint keeps the gradient and picture as editable layers grouped with the object.
- Choose a `<picture>` source using the slide’s width, height or orientation, then select a local `srcset` candidate using width or density descriptors and `sizes`. The child `<img src>` is the fallback.
- Add `--fail-on-unsupported` to `build` and `lint`. It makes skipped HTML tags and unsupported CSS selectors, declarations and values fail the command with source locations. `--strict` keeps its existing behavior.
- Load project-local ES modules with `<script type="module">`. Relative imports resolve from the importing file. Entry exports are available to deck expressions; add `namespace="name"` to expose them under `moduleExports.name` without adding globals. Classic scripts still work as before.
- Run scripted decks in the Playground, including components, loops, conditions and interpolations with uploaded project data. The isolated QuickJS worker restarts after a timeout, and browser SDK callers can opt out of script expansion. The static compiler's `unsupported-script` diagnostics now point to the script worker instead of the CLI. Try the [library visits deck](examples/guide/05-data-driven-decks/modules/deck.html).
- Iterate plain objects with `p-for`, pass typed component props with `bind:prop`, and bind data to CSS custom properties with `p-style-vars` in both native and browser builds.
- Upload a `.potx` or `.pptx` in the Playground and reference it with `<deck template="…">`. Export inherits the master, layout and theme and keeps editable placeholders, whether bound explicitly or with `bind="auto"`. Use `footers="template"` for inherited footers. [Template administration stays in the CLI](docs/playground.md#using-a-powerpoint-template).
- Use `--fidelity=strict|guided|brand-only` to separate template adherence from layout correctness. Reports show Theme, Typography, Layout, and Master/Footer outcomes and count exceptions separately.
- Align unequal rows in native PowerPoint `aligned` equations, SVG previews and width checks. Decompile preserves the alignment tabs.
- Set space above and below display equations in text slots with `margin-top` and `margin-bottom`. Both default to zero.
- Add an optional LibreOffice visual round-trip report with paired previews, highlighted differences, font checks, and a JSON summary.
- Connect scatter points without sacrificing markers (`connect-points`), format native value-axis ticks (`format`), set reference-line label sizes (`label-size`), and control error-bar stroke colours (`color`).
- Set `--font-math` to choose the equation face for previews and editable PowerPoint math runs. Support unbraced fractions such as `\tfrac12`, as well as `\bar`, `\overset`, and `\xrightarrow`.
- Set `label-position` per line, scatter, bubble, or radar series to override the chart-wide data-label position.

### Changed

- The presentlib-deck skill now holds only the craft of making a deck, and sends agents to the documentation for the installed version for elements, CSS, commands, flags, limits and pitfalls. Stale limits, workarounds and version numbers are removed from it. It starts by loading the user's saved deck preferences, and offers to save new ones. A short brief separates the questions it must ask (audience and their level, what they expect, delivery, sources) from optional ones with defaults and from what the agent works out itself. Motion follows one of four modes chosen in the brief: auto-build or click-paced when live, static, or timed when self-running. The layout, density, title and chart rules are defaults with named exceptions. A new `references/technical.md` covers formulas, code, diagrams, benchmarks and live demos. Improving an existing deck starts by agreeing the scope (review, targeted edit or rebuild), and a targeted `.pptx` edit is decompiled in exact mode, which keeps every position, and checked against an unedited round-trip baseline. `scripts/check-skill.sh` checks the skill's links, snippets, commands and plugin version in CI.
- The quality guide describes how to check a deck as PowerPoint renders it, on a scratch copy, and notes that an animated empty text element does not survive a native round trip.

### Fixed

- Format selected chart labels in previews, including zero-padded integers and radar values.
- Honor `border: none` on code blocks in previews and PPTX, including the title bar.
- Match grouped animation targets in `verify --native` when rebuilding reorders text objects or changes the Office Math fallback markup.
- Explain strict build failures and identify the destination whose previous PPTX was left untouched.
- Resolve CSS `@font-face` aliases in PNG previews. On templates, use the theme text colour at 62% opacity for `subtle`, without remapping `muted`.
- Warn about ignored table-row reveal attributes and display equations wider than their layout allows.
- Preserve chart data-label colours across native round trips, including bubble series, ChartEx charts, and colours resolved from a template. Use the theme font for chart data labels.
- Default clustered-column error bars to a shade of the series colour and place value labels at the base of the column, away from the caps.
- Fall back to Liberation Serif instead of Georgia for preview math, so digits line up on the baseline. Let display equations honor `text-align` in stretching columns instead of forcing shrink-to-fit centering.
- Preserve signed picture crop rectangles in previews, editable PowerPoint images, and `template extract-slide`. Negative values extend the source rectangle past the image edge.
- Preserve fractional vertices in polyline connector paths during `verify --native`, including circuit measurement glyphs.
- Render quoted, text-only chart number formats without a minus sign on negative values, even when the format has only one section.
- Reset a winning declaration with an unresolved `var()` to its unset value instead of keeping an earlier declaration.

- Preserve Flexbox gaps when automatic margins absorb the remaining space, including in reversed and right-to-left layouts.
- Center contained pictures at their natural aspect ratio in PowerPoint, including images stretched by flex layouts.
- Preserve supported polygon, curved, and compound picture-mask paths and crops in PowerPoint round trips. SVG previews show compound holes; PowerPoint knockout differences are reported.
- Honor tight line spacing in editable text and table cells, and report when the compiler applies its minimum spacing.
- Match supported CSS stacking contexts in SVG and PPTX and report cases that would require breaking editable groups.
- Prevent a duplicate Playground compile from interrupting fullscreen transitions after loading an example.
- Place embedded shapes in the correct cell in SVG previews of right-to-left tables.
- Match PowerPoint data-bar and sparkline geometry in SVG previews of narrow table cells.
- Match PowerPoint's theme-aware fallback for unknown inline highlight colors in SVG previews.
- Keep the Playground preview mounted while zooming and preserve custom slide proportions when resizing in Fit mode.
- Keep uploaded images and fonts available when the Playground compiler restarts, so the next preview uses the same assets.
- Replace the Playground's binary assets together when importing, resetting, or loading a project.
- Preserve narrow picture crops in SVG previews and PowerPoint, including CSS clips that remove more than 99% from one edge.
- Keep Playground project imports and asset uploads consistent when they overlap, prevent conflicting text and asset paths, and reject invalid UTF-8 on editor drop.
- Skip unused animations and release decoded textures after capturing static 3D previews; bound custom font recovery data.
- Reject corrupted ZIP entries instead of importing bytes that fail the archive checksum.

### Security

- Enforce PPTX and template byte and XML record limits before expensive processing.
- Check Playground file sizes before reading and bound 3D scene and texture processing; unsupported models keep their static posters.
- Update the embedded QuickJS runtime and the Playground test and documentation dependencies to patched versions.

## [0.10.0] - 2026-12-27

### Added

- Add `<deck footers="template">`, which puts each template layout's footer placeholder (with the text the layout holds, such as the company name) and slide-number placeholder on every slide that does not bind them. Slides marked `no-footer` or `no-master` are left out.
- Add `<deck bind="auto">`, which binds a slide's content to its template layout's placeholders when the slide does not bind them itself. The first heading takes the title, and on a title layout the next paragraph takes the subtitle. Charts, tables and pictures take slots of their type. Text takes the free content slots in order when there is exactly one slot for each element; an unstyled container of paragraphs fills one slot as one text body. Ambiguous content stays unbound with a note, and `placeholder="none"` keeps an element out. Content that binds no placeholder flows in the layout's free content slot, or below the title band, instead of from the slide's corner.
- Add `presentlib lint --template-fidelity`. With a corporate template it warns when a placeholder is moved or resized away from its layout frame, when CSS gives placeholder text another font size than the layout's, and when a slide leaves a layout footer or slide-number placeholder empty.
- Add `presentlib template inspect`, a brief of a corporate template for whoever writes on it: its layouts grouped into families by master and placeholders, the `layout="..."` value that names each one, each layout's placeholders, content regions, protected artwork and background, the template's sample slides, sizes scaled to its canvas, and quirks such as an inverted colour map. `-o DIR` writes it as `TEMPLATE.md` and `template.json` with a contact sheet of previews.
- Add `presentlib init --template brand.potx`, which starts a project from a corporate template: the template and its brief in `template/` (ignored by git unless `--commit-template`), a `template-policy.json` that accepts the template's revision, and a `bind="auto"` deck with one slide per layout family. `init --refresh new.potx` adds a new revision beside the accepted one, and `lint --strict` and `build --strict` report `[drift]` when a deck is built on a revision the policy does not accept.
- Add `presentlib template extract-slide`, which turns one of a template's sample slides into starter HTML and CSS bound to its layout: frames, sizes, faces and colours the layout supplies are left to it, theme colours and fonts become tokens, and whatever the writer still needs to resolve is listed in a comment. Add `presentlib template approve-slide`, which approves a sample slide for verbatim reuse in `template-policy.json`. In a project with a policy, `<slide pptx=...>` reuse of the template's own slides is refused unless the slide's current content is approved.
- Add `presentlib template build`, which writes a deck's `<layout>` elements as real slide layouts into a copy of a template (`--base brand.potx`, which is never written), or, without a base, writes the deck itself as the template. Inside a `<layout>`, an element with `placeholder=` (`title`, `body`, `ftr:11`, `idx:3`) declares a placeholder: its box is the frame, its CSS the text style of each level, its text the prompt, and a `<slide-number />` the field. `<layout type="obj" master="Dark">` sets the PowerPoint layout type and the base's master. Added layouts get new ids, the placeholder indexes the master's own layouts use, theme references for token colours and fonts, and leave the text properties they do not set to the master. A layout name the master already has is an error. Chapter 7 and the cookbook's branded deck build their templates with it, in place of `make-template.py`.
- Add `presentlib template diff OLD NEW`, which maps each layout of one template revision onto the next (by name, then placeholder signature, then position, each labelled) and lists the placeholder and theme changes, and `presentlib template migrate deck.html --to NEW`, which moves a deck to the new revision. The dry run prints the map, a before/after contact sheet and conformance on the new revision. `--write` edits only the `layout=`, `placeholder=` and `template=` values that change, including in `<include>`d files, and moves the accepted revision forward in `template-policy.json`. A match found only by position needs `--accept OLD=NEW`, an ambiguous match stops the run, and values the deck computes are listed for a manual change.
- Document working on a corporate template: chapter 7 of the guide gains "Starting from a template", "What follows the template", "Automatic binding", "Conformance" and "Updating a template", and the API and HTML references list the `template` commands, `init --template`, `bind`, `template-fidelity` and `template-exception`. The API reference says which template checks the Python bindings leave to the CLI.
- Check template conformance in `lint --strict` and `build --strict` (`--no-template-fidelity`, or `<deck template-fidelity="off">`, turns it off; decompile writes the attribute, because a decompiled deck's template is the file it came from). Beyond frames, sizes and footers, it reports fonts and colours outside the template's theme, content outside the layout's content slots or over the master's artwork, hidden master artwork, a missing slide title, a heading on `Blank` where a title layout fits, and `theme=` on a templated deck. Each finding names its rule, and `template-exception="rule: reason"` accepts it on an element, a container or a slide; an exception that accepts nothing warns. `template-policy.json` next to the deck approves font sizes per placeholder type. A summary counts conforming slides, exceptions by rule, and objects by how they follow the template.
- List each placeholder's resolved text style, and the default text of footer, header and date placeholders, in `presentlib inspect --native`.
- Document installing the CLI on macOS (Apple Silicon or Intel) with Homebrew: `brew install siddharthgolecha/presentlib/presentlib`. Source builds stay in the API reference.
- Add `improve.md` to the presentlib-deck skill, for improving a draft that already exists, including a `.pptx`: decompile it with a round-trip report, audit it against the skill's standard, and rebuild it without overwriting the original.
- Support independent horizontal and vertical error bars on scatter series, including plus-only and minus-only directions. Custom magnitudes stay editable in PowerPoint's workbook.
- Add per-effect animation diagnostics and an opt-in `verify --native --fail-on-loss` check for CI.
- Use `<math>` between prose paragraphs in a template text slot. `lint --typography` flags inline equations taller than their line.

- Extract authoring rules from template sample slides. The template brief and JSON report include slot sizes, line limits, case, prose and citation conventions with sample numbers. `template inspect` and `init --template` announce the guidance.
- Check sample guidance during strict lint and build. The summary counts the findings and exceptions by rule.
- Copy sample rules to an extended layout with `guidance-from` and adjust sample-to-layout mappings in `template-policy.json`.
- Report large unused bands in template content slots through `lint --typography`.

### Changed

- Text bound to a template placeholder starts from the layout's text style: its size, weight, slant, font, colour, alignment, anchor, line spacing and insets, resolved through the layout, the master's text styles, the presentation defaults and the theme. HTML tag defaults no longer apply to it, so `<h1 placeholder="title">` is no longer bold at 2em. CSS that targets the element still wins. Layout, overflow checks and previews use the inherited values.
- Leave inherited properties out of placeholder XML. A placeholder in its layout frame has no `<a:xfrm>`, and its runs, paragraphs and body omit the size, weight, font, colour, alignment, line spacing, insets, anchor and autofit they inherit, along with the default rectangle, fill and outline, so PowerPoint applies the template's own values. Placeholders are no longer marked as text boxes.
- Keep a text property you set on placeholder text even when it equals the layout's value. An explicit `font-size: 28pt` on a 28 pt layout, or `font-family: Arial` when the theme font is Arial, is now written, so it stays put when the template's master changes. Only properties the element (or a span) declares count; values it inherits stay out of the XML.
- With a corporate template, write theme colours and fonts as references to the template's theme, so free shapes, text, tables and charts follow it when someone edits the theme in PowerPoint or applies a new version. The accent tokens are written as `accent1`–`accent6`. `text`, `background`, `muted` and `surface` are written as `tx1`, `bg1`, `tx2` and `bg2`, and their values now go through the master's colour map. Text in the heading or body font uses `+mj-*` / `+mn-*`. Hex colours, derived colours and named faces stay literal. Decks without a template are unchanged.
- A theme colour that `:root` restates with the template's own value, such as `--text: #1E2329` on a template whose text colour is `#1E2329`, stays a reference to the template's theme.
- With a template of more than one master, style each slide with its layout's master theme: its colours, through the layout's colour map, and its fonts, in layout, previews and the PowerPoint file. Name a layout `Master/Layout` (for example `Dark/Title and Content`). A bare name that more than one master uses now warns with the candidates, so `--strict` fails.
- Scale default text sizes with a template's canvas. On a 1920 pt wide template, text without a size starts at twice the size it has on a 960 pt slide.
- The presentlib-deck skill works inside a corporate template: a new `references/templates.md` gives the inheritance contract, `init --template` and the brief, the order to work in (template layout, sample slide, extended template, declared exception), sample-slide extraction and approval, migration, and the conformance summary at hand-over. Its sizes are given for a 960 pt wide slide and scale with the canvas, and on a template its colours are theme tokens.
- The presentlib-deck skill plans each slide before any markup: its claim, form, data and source, and density. The plan is checked against one standard (story, facts, density, charts, look, text, accessibility, no interaction), and the hand-over checklist asks for it. The skill bans a short coloured bar above a headline or label, and asks for visual density, such as proportional bars, pictograms and maps, in decks that are read alone. The plugin version is now 0.10.0, so installed copies update.
- The presentlib-deck skill plans the story before the slides. A new `references/story.md` gives five story templates: a hero's journey for research and technical talks, a question chain for tutorials, a decision arc for proposals, before and after for launches, and a results chronicle for reviews. Choose the template first. A slide's title is now a beat in it: a claim with its number, or a question the slide answers with a takeaway line. Section dividers name their act's question, setbacks stay in, and the close calls back to the opening. The visual review and the audit of an existing draft read the titles against the template's beats.

### Fixed

- Fix native Zoom tile placement so PowerPoint displays slides without overlapping agenda thumbnails.
- Nested list items in a list bound to a template placeholder take the layout's own paragraph levels, such as a smaller second level, in the preview and in PowerPoint. A list that sets its own size keeps it at every level.
- A paragraph bound to a template content placeholder writes `buNone`. PowerPoint drew the master's body bullet in front of it, which the preview did not show.
- Decompile a group of one shape as that shape.
- Decompile a template content placeholder whose frame comes from the slide master instead of dropping it and its text, and count text the decompiler could not read as lost in the round-trip report. Title placeholders decompile as `<h1>`, and paragraphs whose bullets come from the master or layout come back as lists.
- Carry the template's `p:defaultTextStyle` into the output. Without it PowerPoint used its own 18 pt default, so text styled only by the template's defaults, such as footers, came out larger than the template's.
- Preview an inherited slide background through the layout's colour map, so a dark master's layout that maps the background back to light no longer previews dark text on dark. Decompile reads each slide through its own master's theme and colour map.
- Decompile a layout placeholder without its own frame, such as a footer that takes its position from the master, instead of dropping its binding.
- Pass the Homebrew formula's version test, which compared the CLI's output with a version object instead of its string.
- Re-export the launch trailer movie from the committed `deck.pptx`. The published picture came from an older build that collapsed leading spaces in the code cards, so nested lines sat flush with their parent. The trailer folder also keeps the soundtrack's cue reference.
- Fit the Artemis briefing and the TfL ridership guide examples with Linux font metrics, laying out the rocket facts in two flexible rows with room for wrapped labels.
- Match corporate template layout names with surrounding whitespace.
- Honor paragraph alignment for inline equations in PowerPoint.
- Keep operator limits typeset when previewing long inline equations in SVG and PNG.
- Preserve native Slide, Section, and Summary Zoom through decompile and rebuild.
- Preserve the original duration of exit effects that use a trailing visibility action.
- Preserve embedded pictures on their original items when decompiling and rebuilding native SmartArt picture layouts.
- Preserve native rounded-rectangle corner radii when decompiling shapes with explicit corner adjustments.
- Preserve double-precision chart values in previews, native PowerPoint chart data, embedded Excel workbooks, and decompile output. For example, the ply-9 perft count stays at 2,439,530,234,167. Rust chart series, ChartEx entries, reference lines, and error bars now use `f64` for data values.
- Prevent PowerPoint from rejecting decks when a generated slide master ID collides with a layout ID inherited from a template. Thanks to [@kelvinalfaro](https://github.com/kelvinalfaro) for [#11](https://github.com/Siddharthgolecha/presentlib/pull/11).
- Keep thin Sankey ribbons connected to their nodes in PowerPoint and its PNG fallback.
- Let PowerPoint size native equation scripts and limits once, preserve grouped digits such as `4,096`, and identify the specific formula in inline-math wrap advisories using its intrinsic width.
- Typeset native equations with math operator and punctuation spacing, honour explicit TeX math spaces, and use the surrounding typeface for equation prose in PowerPoint and SVG. Typography lint reports inline formulas that wrap.
- Deduplicate template rules per layout while retaining sample provenance, omit footnote digits from guidance quotes, and count primary title lines against sample line limits.
- Measure lines with smaller runs at their actual size in mixed-size placeholders and match the preview's line spacing.
- Scale default chart typography with the canvas and support CSS font sizes on charts, axes, legends and data labels. Typography lint flags undersized chart text.
- Honor table font sizes from the table, cells and inline text in PowerPoint and previews.
- Keep empty paragraphs from consecutive `<br />` tags and preserve tabs in extracted sample text without requiring explicit stops.
- Apply authored vertical alignment to layout placeholders and accept the master names printed by `template inspect`.
- Use layout footer and slide-number font sizes for overflow checks, previews and PowerPoint output.
- Replace the generic claim titles in the template starter deck with takeaway prompts.
- Flag small table text relative to the canvas and titles that wrap at a hyphen in `lint --typography`.
- Warn when an unsupported custom picture mask is replaced by its bounding rectangle during decompilation. `--strict` now rejects this loss. Thanks to [@Sylphe](https://github.com/Sylphe) for [#13](https://github.com/Siddharthgolecha/presentlib/pull/13).

## [0.9.0] - 2026-12-21

### Added

- Add four cookbook recipes. A quantum algorithm walkthrough simulates every circuit in its deck script as it builds, so each amplitude, ket and probability chart is computed rather than typed. A research talk on quantum error correction below threshold recomputes the suppression factor from the experiment's open data and checks it against the papers. An engineering conference talk is built from this repository's own crate graph, tests and CI history, with a Morph code walk and a video demo. A report on child survival builds in English, French and right-to-left Arabic from one source and three locale files, and CI publishes the three decks. A shared circuit component draws quantum circuits as editable PowerPoint shapes and connectors.
- Support category-axis label intervals and line-chart label positions. Accept `--template` and repeatable `--css` options in `verify`.
- Label each row and column of a titled matrix with `x-axis-labels` and `y-axis-labels`.
- Add sounds to animation steps and slide transitions, and play background music across a range of slides. Author cues in CSS or deck JavaScript, export editable audio to PowerPoint, and rehearse in Studio Presenter or Playground fullscreen.
- Open the presentlib launch film on the PL mark, which Morph zooms through into the first scene, and close it on the mark settling into the wordmark. Time its transitions and slide advances to a 130 BPM grid. The 720p movie export includes an original score and scene-synced effects. The editable deck embeds the music track, and the trailer folder includes the credits and synthesis script. `tools/master_audio.py` models PowerPoint's 33 ms export frames, and `mux-mp4` scores the film with your own licensed music kept in an ignored `local-export/` folder, placing each cue by slide name.
- Give the Escape Velocity film sound, all of it embedded in `deck.pptx`. Each of the 149 captions is spoken, 146 of them by a machine-generated voice (Chatterbox, Resemble AI), and holds until its line has finished, so the film now runs about 20 minutes. Stats, labels and diagrams can appear on the spoken word they illustrate: `tools/align.py` records when each word is said, and a data item pinned with `"at": [caption, "phrase"]` reveals as the narrator says it. NASA's own Apollo 11 recordings supply the launch countdown and liftoff call, "The Eagle has landed" and "one small step". Each act has one background track, which plays across its slides and mixes the original score, the narration and the repeated effects; the music is ducked under the voice in the file itself. The 79 effects that mark single events play on the animations of their elements. PowerPoint's movie export fails on a presentation with more than 100 sounds, counting each background track as one; the film has 91. The scripts in `tools/` make every sound, and `tools/timeline.py` models when each one plays in PowerPoint's movie export and checks the sound count.

### Changed

- Use group-relative coordinates for connectors inside an absolute group. To migrate a deck authored with slide-absolute endpoints, subtract the group's origin from each endpoint.
- Lay out RTL rows and horizontal chart category axes in reading order. Remove manual `row-reverse` and category-array reversal workarounds when adopting the new behavior.

- Rebuild every guide example on real, openly licensed data, with figures derived and checked in the deck script and a `SOURCES.md` for each dataset. In the cookbook, the quarterly report becomes a TfL ridership report, the branded deck a board pack built against two brand templates, the Morph tabs a kiosk explorer of climate records, and the decision brief uses this repository's own CI history. The pitch deck is folded into the conference talk, and the cookbook opens with the annual review and the film.
- Correct the user guide where it contradicted the compiler: the CSS it called ignored, component slots and attribute forwarding, loop limits and the script budget, and template placeholders. Every chapter now quotes its example files as they are.
- Build and lint every example deck in CI with `scripts/check-examples.sh`, including the decks that fail on purpose, and run the cookbook recipes' own CI scripts. Docs preview manifests accept `template=PATH` to render a deck against a template, `diagram-config=PATH` for decks with custom diagram providers, `css=PATH` for an extra stylesheet, and `roundtrip` to preview a deck as decompile gives it back.
- Rewrite the top-level examples on real data and text. `hello.html` introduces presentlib with its colours named once in `:root` as theme tokens, `data_driven.html` builds from Ember's solar generation figures, the chart gallery shows every chart kind and the SmartArt gallery every layout. `scripts/gen-animation-catalog.py` generates the animation catalog from the compiler's preset table, in native sections by class, and CI checks that it is current. The version-named feature decks move to test fixtures, and the diagram providers example reuses chapter 8's custom provider.
- Redesign the Playground and the landing page in presentlib's own slide style: sentence headlines, hairline rules, slide footers, the presentlib palette, and Lucide icons in place of text symbols. The Export button now meets WCAG AA contrast. In the Playground, the Examples dialog has a filter and keyboard navigation, Fit zoom shows its real percentage, and a stale preview links to its problems. A new Welcome deck has a native chart and table. The landing page shows the quantum tutorial's real source next to the slide it compiles to.

### Fixed

- Hide the funnel axis rule in PowerPoint while keeping its stage labels. Show vertically stacked series in top-to-bottom order in preview side legends. Add white separators between treemap tiles and keep the label separator with its value when wrapping.
- Preserve the coordinates of slides whose distinct rows would be merged and shifted by an inferred uniform gap. Keep explicit heights on text shapes with visible fills or borders.
- Write funnel label typography into PowerPoint and omit preview values that cannot fit their bar. Stagger crowded waterfall category labels and advise an explicit `label-interval` for crowded line charts.
- Wrap treemap labels inside their tiles and align them at the lower left, with left-aligned group banners. Improve how nested tiles are arranged.
- Place scatter labels above their points by default in PowerPoint and honor the chart's label position. Reduce the RTL line preview inset when the left axis is hidden, and give labels above points more clearance.
- Wrap preview text within diamond shapes' native text rectangle and use the same compact triangle bullet face in previews and PowerPoint.
- Size each wrapped line and align its baseline using its inline runs, so large inline text has room above the next paragraph.
- Measure and preview font weights of 600 and above with the bold face used in PowerPoint. This can change heading line breaks.
- Fit slightly overwide horizontal category labels before truncating them. Bring treemap tile placement closer to PowerPoint and use smaller leaf labels in both formats.
- Apply authored plot-area fractions to the full chart frame. Match clustered horizontal bar and legend order to PowerPoint, fit category labels, and keep negative column labels clear of categories.
- Draw dashed reference lines as single segments and wrap their captions. Match area previews to PowerPoint’s solid fill and inside labels.
- Export filled radar charts with unlabelled rings and no tick marks. Cross scatter axes at the plot edges and use the preview’s regular axis-title typography.
- Preserve top-level treemap tiles, tile colours, and the value separator in PowerPoint. Respect hidden waterfall axes and use circular bubble legend keys in previews.
- Use preview typography for PowerPoint chart axes and legends. Match waterfall scales and place decrease labels below their bars.
- Match PowerPoint trendline legend names and ordering, anchor native R² labels at the top right of the plot, and draw lines and markers in preview legend keys.
- Show requested value labels on narrow stacked-bar segments.
- Keep chart data labels inside the preview frame and wrap long labels. Use 10 pt for data labels in previews and PowerPoint.
- Centre category-chart reference labels above their right endpoint in previews. Place default line-chart value labels to the right of their points, matching PowerPoint.
- Keep negative bars and columns filled in PowerPoint and place category labels at the outside edge when the value axis extends below zero.
- Hide reference lines from the PowerPoint legend, keep their labels on the plot, and match the preview to the first and last category centres.
- Use a common category-label font size on line and area axes, with room for the label at the plot edge.
- Keep PowerPoint line, combo-line and scatter segments straight by default. Preserve smoothing and marker settings in decompile and compare smoothing during native verification.
- Fit line and area category labels with the column chart's text sizing. When labels need to be skipped, use a regular interval.
- Use the default theme's fonts for decompile when a PowerPoint package has no theme fonts.
- Keep unrelated animations on the main slide timeline when a shape-click sequence is present. Harbor's berth note fades in on slide entry while Dispatch still starts the shuttle path.
- Export autoplay video with native slide-entry playback so PowerPoint opens the deck cleanly and plays the clip in movie exports. Preserve autoplay, loop and mute during decompile.
- Fix PowerPoint for Mac movie export for slides with shape-click triggers. Write the native trigger timing records and omit the empty main sequence on trigger-only slides.
- Preserve chart data labels, per-series label colours, number formats, bar gaps, and precise axis intervals during decompile. Keep computed bounds and intervals implicit in the rebuilt HTML. Compare these settings in native verification.
- Fit horizontal category labels against their neighbours, tighten the advance after inline math, keep org-chart assistants from shrinking the reports' text, and skip layout diagnostics for hidden nodes.
- Correct zero-axis tick labels and Office-style tie rounding. Respect combo line markers, hidden waterfall axes, and authored or automatically contrasting pie label colours.

- Check unresolved slide links in strict builds and exclude dynamic slide-number fields from round-trip text retention.
- Preserve object identity and methods on JavaScript loop items. Improve number spacing next to thin spaces in math previews.
- Preserve authored spaces after inline code and around inline math when rasterising SVG previews.
- Keep SmartArt org-chart assistants clear of the reports' connector and use a common autofit size per level. Keep nonbreaking spaces, trim nested-item indentation, and preserve dark outline colours.
- Show titled-matrix axis titles alongside row and column labels. Round-trip the Step Up Process layout, SmartArt quick styles, colour schemes and palettes. Include SmartArt in native verification.

- Respect `gap-width` in SVG and PNG previews of bar, column, and combo charts. Place horizontal bar reference-line labels above the plot.

- Preserve precise chart axis bounds and their logarithmic tick labels. Place outside-end horizontal bar labels beyond their error caps. Accept CSV-style quoted category labels and fit long labels within their preview space.
- Draw inline radicals and compact ket notation in previews while preserving the font of surrounding text. Fix the PNG crash on mixed-font RTL text with parentheses, and wrap RTL lines that mix words and numbers.
- Report unknown HTML attributes as non-fatal advisories and suggest valid chart settings for common mistakes. Recognise documented hyphenated names and table span attributes without false advisories.
- Match deck-level language and direction in CSS selectors, honor logical text alignment, and carry RTL and language settings into native tables and charts. Honor chart font families and right-side value axes.
- Format default numeric dates for supported locales in deck scripts. Keep explicitly sized spacers fixed unless flex sizing is authored.

- Keep blank chart categories in place, colour individual bars and columns in single-series charts, and explain which axis controls the value bounds on a horizontal bar chart. Scatter charts draw a line when markers are disabled and support point labels and reference lines.
- Preserve Mermaid group geometry when decompiling, resolve explicit connector positions relative to their group, and keep fractional coordinates on slides with subpoint geometry. Draw line presets as lines in SVG and PNG previews.
- Honour display-math alignment, improve math glyph spacing, and recognise more LaTeX delimiters, spacing and phantom expressions. Keep surrounding text in its original font and weight when a single glyph needs a fallback.
- Use cell-level CSS font sizes to estimate table rows and keep table placeholders on the table itself. Reject placeholder bindings on grids with a diagnostic that points to bindable child elements. Diagnose unresolved slide hyperlinks.
- Name the editable parts of identified code blocks for Morph and accept Morph IDs on display math and connectors. Document how JavaScript loop items handle methods.
- Preserve blank chart series cells and their category positions in SVG and PNG previews, editable PowerPoint workbooks, and decompiled HTML. Draw horizontal-bar reference lines at the authored value, including stacked and percent-stacked bars, as editable chart drawings that stay out of the data series and legend.
- Emit scatter and bubble trendlines in PowerPoint and fit them against the numeric x-values in previews.
- Respect custom characters, indentation and spacing in nested lists. Recover nested list numbering and markers, native connector arrow sizes, picture-filled shapes, and box background images when decompiling PowerPoint.
- Place fieldset legends above their first child, keep wrapped text at the largest fitting autofit size, and use authored tab stops when measuring text and reporting overflow.
- Keep Mermaid sequence messages above their arrows and scale sequence diagrams to their box. Respect transparent and named flowchart colors, report unsupported block syntax and incomplete edges, and keep graph edges clear of subgraph titles. Place connector labels on their routed paths, including one-turn elbows.
- Keep RTL whitespace with its neighbouring font in mixed-font previews. Correct display-math spacing around scripts and thin spaces, and fit the two titled-matrix row labels at a shared font size.
- Match audio cue targets by visible content and position. Count inherited artwork on both sides of round-trip verification, and preserve positions inside connected groups and on slides whose objects would shift substantially under inferred alignment.
- Exit quietly when the output pipe for `presentlib inspect` closes and validate PowerPoint Zoom targets during lint.
- Respect ChartEx value labels and formats in PowerPoint and previews, and honor waterfall value-axis bounds. Match the waterfall series name to the workbook header. Put treemap groups before leaves in Edit Data and use squarified tiles in previews. Leave space above the first funnel bar and keep value labels inside their bars.
- Respect stacked-bar series label colors, show trendline R² in previews, and style row headers independently of a table's column-header fill.
- Give checkboxes and their labels room in fieldsets. Keep room for the contents of growing flex rows when a spacer follows.
- Preserve the marker and numbering of each nested list. Draw Roman and alphabetic numbering in previews, preserve tabs with custom stops, and include abbreviation tooltips in SVG and PowerPoint.
- Match preview wrapping to measured text, count authored line breaks at the actual line pitch, resolve RTL punctuation in previews, and parse scripts and spacing inside `\mathrm`.
- Route elbows through the authored anchor sides and draw a backing box under connector labels. Preserve line ends and open polyline routes when decompiling connectors.
- Render Mermaid cylinders and stadiums with distinct geometry, resolve named and theme colors in classes, and keep unrelated nodes out of subgraph frames.
- Keep authored absolute coordinates during decompile, including on Zoom slides, and report significant round-trip drift. Compare animation targets by their content and position rather than their position in the XML shape tree.
- Count leaf padding once and keep text on one line when layout reuses its intrinsic width. Keep growing spacers from inflating the implicit rows of padded grid cards.
- Warn when in-flow content extends below its parent, including text in a fixed-height absolute box and grid items that enter slide padding.
- Wrap table text within its weighted columns in SVG and PNG previews. Respect scatter marker settings and omit overlapping line-chart category labels.
- Return a failing exit status for lint errors in both modes. Treat font substitution as informational in the legacy WASM lint APIs and the Session API.
- Compare visible rounded-corner radii and ignore inactive arrowheads in native verification, so equivalent DrawingML does not register as lost.
- Round-trip the ten DrawingML theme colour tokens and use `orange` for accent6. Resolve chart preview font aliases through the same font catalog as slide text.
- Bind transparent placeholder boxes in PowerPoint and size bound tables to their content by default. Accept slide reuse from `.potx` files, share matching template master parts and give reused slides the same preview scale as authored slides.
- Preserve bottom borders at their coordinates during decompile. Carry native slide layouts and masters in a reusable template asset, restore slide placeholder bindings, and keep slide-number fields on the layout. Report bindings and artwork that could not be retained. Draw supported template artwork in native CLI previews.
- Draw titles above the plot in standard and ChartEx chart previews, reserving space for the title. Keep data-table labels at their natural width when they fit and shrink only overflowing labels.
- Use the deck's accents and body font in ChartEx previews. Show waterfall values, a value axis and full-gap running-total connectors, funnel stage values, and treemap group headers and labelled leaf tiles in distinct shades.
- Report non-fatal advisories for unknown deck themes and sizes, chart and shape kinds, SmartArt layouts, quick styles and colour schemes, text styles, and icon names. Also report slide-level deck settings, misplaced style and script blocks, CSS-only properties used as attributes, `layout` on boxes, common attribute typos, unsupported `repeat(auto-fill, …)` and `repeat(auto-fit, …)` grid tracks, and undefined components.
- Match `col`, `img` and `hr` in CSS alongside `column`, `image` and `divider`.
- Report missing video files with the same read-error wording as missing images.
- Fix the Escape Velocity audio tools. Count narration and effects already mixed into act tracks once, compare mono and stereo WAVs, rebuild audition decks without narration, create missing take directories, and accept partial act offsets with a reported 0 ms default.
- Keep the Playground's experimental notice dismissed on later visits, and show which problems filter is selected.
- Verify animation cues, transition sounds, and background tracks through PowerPoint export, decompile, and rebuild. Report changed or missing audio, point stylesheet audio errors to the winning declaration, and check for AAC audio inside M4A files.
- Preserve editable text columns, writing modes, paragraph indents, tab stops, list numbering, preset shape adjustments, and legacy paragraph builds when decompiling and rebuilding a PowerPoint deck.
- Draw chart error bars in previews for horizontal, area, stacked, and combo charts, using the same geometry and value axis as the corresponding series.
- Keep native error bars horizontal on horizontal bar charts. Preserve the implicit value-axis direction when exporting and decompiling bar and column charts.
- Keep inline SVG and built-in icons in proportion in PowerPoint. A drawing in a box of another shape is now centred in it, as in the browser, instead of stretched to fill it.
- Match the SmartArt Venn height to PowerPoint.
- Align pyramid labels with PowerPoint.
- Keep text boxes sized to their own text on one line in PowerPoint without shifting centered or right-aligned text.
- Keep editable SmartArt shapes visible when users add nodes in PowerPoint.
- Remove divider rules from the decision brief and show its alternate option as a tinted panel.
- Number slides from 1 in every diagnostic. Advisories for unrecognised HTML tags and unsupported native controls named the first slide as slide 0. The Playground, and the layout warnings in a `verify` round-trip report, named the slide after the real one.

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

[Unreleased]: https://github.com/siddharthgolecha/presentlib/compare/v0.11.0...HEAD
[0.11.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/siddharthgolecha/presentlib/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/siddharthgolecha/presentlib/releases/tag/v0.1.0
