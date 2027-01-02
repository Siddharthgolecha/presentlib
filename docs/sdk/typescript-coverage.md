# Portable authoring coverage

Both adapters use the v1 document model. Numeric dimensions are points. Durations are milliseconds. Pass a virtual template path in deck options and matching bytes in compile assets. Select a slide layout and set placeholder on individual elements. Template authoring starts a new presentation.

## Native chart and media checks

Run `node --test crates/presentlib-node/author.engine.test.cjs` with a built binding. Set PRESENTLIB_PACKAGE to an absolute installed native package directory to exercise that compiler against working-tree authoring. The tests inspect ZIP part names for the embedded workbook, chart, waterfall, funnel and PNG. They do not exercise editing in Office.

Use `chart` for ordered categories and named numeric series. Pass `axes`, `refLines`, `dataTable`, `legend` and `dataLabels` in options. Series accept `trendlines` with `displayEq` and `displayR2` plus `errorBars`. Use `extendedChart` with ordered label/value items for waterfall and funnel. The other extended kinds expose engine options through `attrs` and need per-kind qualification. Never pass dates as numeric data. Convert them to ISO strings before record ingestion. For arbitrary precision integers, format as text or deliberately round to a safe finite number first.

## Authored state and host boundaries

Reusable elements are copied on insertion. Automatic IDs follow successful insertion order. Keep explicit IDs on objects used as connector targets. Removing a slide invalidates its handle. Slide move and remove operate on immediate children. Lookup and update also reach descendants. ID and shape checks occur during insertion, full validation occurs when the engine compiles. Deserialized snapshots carry document intent and exclude the virtual asset map. Supply binary assets again when compiling them.

Typed workflows use virtual image assets, template bytes and static literal text. Use a static source project for features outside the v1 element vocabulary such as embedded video and 3D where the target compiler supports them. Script execution is separate. Host path ingestion requires explicit application reads. Interactive playback, font registration and source-only media remain host-specific.

| Python family | Portable route | Verification |
| --- | --- | --- |
| Composition and identity | DeckBase, detached groups, slide edits and snapshots | author.test.cjs |
| Data | chartFromRecords, tableFromRecords, chart with typed values and explicit series order | author.test.cjs |
| Native charts | chart for standard kinds, extendedChart for ordered ChartEx items. Use generated wire attributes on axis, legend and ref-line children | ts-combo and ts-waterfall verified in PowerPoint and in the four-host gate |
| Text and motion | richText, run, Transition and Animation presets, literal text, raw element for links and lists | author.test.cjs covers motion serialization |
| Media | image with virtual bytes, svg and icon. Rendering and conversion depend on Rust support | asset ownership tested in author.test.cjs |
| Technical | math, codeBlock, smartArt, diagram, connector | Office recognized the native equation slide and saved an edited diagram. Source media playback remains case-dependent |
| Python-specific conveniences | Convert dataframe rows to plain records, format dates explicitly. Use source projects for provider-specific workflows outside v1 | No dataframe or provider runtime bundled |

Table and chart factories target native objects. Preview SVG is a display artifact. Template matching, specialized ChartEx options and vector editability require verification against the chosen template and Office version.

### What the ten authored fixtures verify

[The requests](../../examples/typescript/corpus.cjs) exercise a chart, combination chart, waterfall chart, table, math, SmartArt, SVG, icon, motion and an actual POTX template. The [comparison script](../../examples/sdk/parity.py) checks the XML objects independently of cross-host byte agreement. For example it checks the embedded workbook for a comma-bearing category and an apostrophe, verifies the line and column combination, and tests the ChartEx fallback branch for valid shape identities.

PowerPoint for Windows opened the combination series, error bars and trendline. It recognized the waterfall chart and two SmartArt nodes. Editing a diagram label persisted after reopening. The SVG and icon each produced a picture shape with a PNG fallback and SVG source. The motion fixture played an on-click fade in PowerPoint. The template bound editable content. See [the test procedure and limits](phase-2-3-evidence.md).
