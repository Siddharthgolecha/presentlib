# v0.12.0 qualification ledger

This records implementation and verification separately. A native package or round-trip test does not establish that desktop PowerPoint opens the same package without repair. Focused results refer to campaign heads, not necessarily to the eventual release head.

| # | Target | Implementation | Evidence or open check |
|---|---|---|---|
| 1 | CSS `@supports` | `8f419fe1` | Capability conditions and invalid-value fallbacks covered in CSS style tests. |
| 2 | Layered CSS imports | `6a34279e` | Five composition tests cover local imports and precedence. |
| 3 | CSS `revert-layer` | `8f419fe1` | Style tests cover normal, important and custom-property rollback. |
| 4 | Container height queries | `21fb98b3` | Two focused size and inline-size tests passed. |
| 5 | Column `subgrid` | `6d62e820` | Layout tests include intrinsic tracks, sparse placement and leading implicit rows; SVG and PPTX geometry compared with a browser reference. |
| 6 | `fit-content()` bounds | `bfe8c260` | Focused style and layout regressions passed. |
| 7 | Diagonal gradients | `7ec95e3c` | On 360 × 160 pt panels, all four directions place the first and last stops at the expected opposing corners in both a desktop PowerPoint PDF export and the Presentlib preview. |
| 8 | Edge-relative picture position | `7659cf93` | Focused native crop test passed. |
| 9 | Editable `drop-shadow()` | `bfc89ffe` | Native outer shadow and unsupported-input regressions passed. |
| 10 | Circular and elliptical picture clips | `cdee4245` | Editable native crop and mask regression passed. |
| 11 | Gradient stop placement | `347bfafa` | SVG and PPTX stop agreement tested. |
| 12 | CLI image density | `7fc91da0`, `1e6c844b` | Build and preview-only render select different assets at 1× and 2×. |
| 13 | Unknown icon diagnostic | `3e965828` | CLI compatibility suite passed. |
| 14 | Static disclosure | `4ddb4fef` | Focused closed and open disclosure regression passed. |
| 15 | SVG fallback geometry | `6b752286` | Rounded shape and arc fallback pixels and work limits tested. |
| 16 | SVG fallback gradients and text | `6b752286` | Fallback pixels and unsupported-effect advisories tested. |
| 17 | Template branches | `c920e1ac` | Parser and worker tests cover conditional chains, comments and loop scope. |
| 18 | CSV identifier preservation | `c920e1ac` | CSV loader regressions are in the script suite. |
| 19 | Quoted CSV records | `c920e1ac` | Multiline records, escaped quotes and location regressions are in the script suite. |
| 20 | Duplicate CSV headers | `c920e1ac` | Duplicate-column diagnostics are in the script suite. |
| 21 | Source-located template failures | `c920e1ac` | CLI and Chromium Playground agree on both the defining file, line and column and the component use site for a failed expression in an included component. The primary column identifies the enclosing element. |
| 22 | Direct WASM static components | `c920e1ac` | Static slot text and SVG geometry match CLI output in Chromium. Font fallback order can differ. A dynamic slot control is rejected as `unsupported-script`. |
| 23 | PowerPoint custom shows | `570312d5` | PowerPoint played the requested subset and retained it after save/reopen. |
| 24 | Editable text warp | `28c5e37b` | PowerPoint edited and reopened both presets with the adjustment guide retained. |
| 25 | Picture-mask arcs | `ee8f105f`, `dc40f8ee` | PowerPoint moved the editable picture by 7 pt. Reopen retained the move, crop, arc radii, start angle and sweep. |
| 26 | Guided picture masks | `2a7211df` | PowerPoint changed the adjustment from approximately 0.8333 to 0.5; save/reopen retained the new value, both handles and the crop. Decompile retained the updated guide. |
| 27 | Native 3D lighting | `13280a6a` | Decompiler namespace and round-trip tests passed. After a PowerPoint slide edit, save and reopen retained the modified ambient color, illuminance and point intensity. |
| 28 | Histogram | `5f6537bb`, `cf9e4e3c` | PowerPoint opened without repair after the bin-size fix. Editing `A2` from 3 to 23 survived save/reopen in the workbook and chart cache. |
| 29 | Box-and-whisker | `5f6537bb` | Editing `B2` from 3 to 13 survived PowerPoint save/reopen in the workbook and chart cache. |
| 30 | Sunburst | `5f6537bb`, `e5c922a6` | Nested and path-form checks passed. Editing `C2` from 42 to 49 survived PowerPoint save/reopen in the workbook and chart cache. |

The original histogram used text content for `binSize`, causing PowerPoint to repair the combined deck and remove the charts. The writer now uses the Office `val` attribute, while the importer still accepts the old form. In desktop PowerPoint, **Edit Data in Excel** opened each chart's embedded workbook in a disposable copy of the rebuilt dispatch deck. After editing the cells in Excel, saving the deck in PowerPoint, and closing and reopening it, PowerPoint still reported three native chart shapes. A read-only package check followed each chart's workbook relationship and verified that the edited worksheet cell and its corresponding numeric cache entry both matched the expected value.
