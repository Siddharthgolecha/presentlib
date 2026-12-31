# Playground

The playground is an in-browser editor for presentlib decks. You type slide HTML and CSS, and a live
SVG preview updates as you type. When you are happy with a deck, you download a native, editable
`.pptx`. Everything runs in your browser tab. The compiler is the real presentlib Rust compiler,
compiled to WebAssembly.

**Open it:** <https://siddharthgolecha.github.io/presentlib/playground/>

```{admonition} Experimental
:class: warning
The playground is experimental, like the rest of presentlib. It tracks the `main` branch, so the
compiler can change at any commit. The preview is not PowerPoint: always open the exported `.pptx`
and review it before you share it. See [Browser preview versus PowerPoint](#browser-preview-versus-powerpoint).
```

## Using it

1. Start from the Welcome deck, or click the project title in the top bar (Ctrl/Cmd+K) to pick an
   example. Type in the filter to narrow the list by name, topic or category, then press Enter to open
   the first match.
2. Edit `deck.html` (and `styles.css` or other text files in the project). The preview recompiles
   shortly after you stop typing.
3. Read the problems list. Each diagnostic has a severity, a stable code, and a file, line and column
   you can jump to. Compile errors never break the page: the last good preview stays visible and is
   marked as stale.
4. Export when ready from the **Export** menu: `.pptx`, the current slide as SVG, all slides as SVG,
   the source, or a `.zip` of the whole project.

## Features

- Multi-file projects: `deck.html`, CSS files and other text files, plus images and fonts you add.
- HTML and CSS editor with syntax highlighting, tag and property completion, inline diagnostics and
  search. The completion data is generated from the compiler's own documentation and sources, and CI
  fails if it drifts.
- Slide preview with thumbnails, zoom (the label shows the real percentage, also in Fit), a layout-box
  overlay and fullscreen presenting.
- Verified examples. Every bundled example compiles in WebAssembly without errors.
- Problems panel with diagnostics from the compiler: errors, warnings, layout overflow and unsupported
  features.
- Export to `.pptx`, SVG, source and project `.zip`; import a `.zip` back in.
- Local persistence: your project is stored in the browser (IndexedDB, with fallbacks) and restored on the next
  visit.
- Light and dark themes, keyboard operation and a layout for narrow screens.

## Rehearsing effects

Load **Harbor shuttle rehearsal** from Examples and click **Present** in the preview toolbar. Use the arrow keys to advance or rewind. A forward advance plays the next animation step before moving to the next slide. Click **Rehearse route** on `Extended route` to trigger the shuttle's motion path. Follow the [full rehearsal](guide/06-structure-and-presentation.md#rehearse-animations-and-transitions) to try Morph and timed advance.

## Which compiler runs

The playground is built from the `main` branch and published after each successful build, so it runs a
**development build** of the compiler. The footer shows the compiler version and the commit it was
built from. The same information is in `build-info.json` next to the page, for example
<https://siddharthgolecha.github.io/presentlib/playground/build-info.json>.

Release-specific compilers are not available yet. The planned layout is one directory per release next
to the development build:

```text
playground/             development build of main (what you get today)
playground/v0.4.0/      planned: the compiler of a release, built from its tag
playground/versions.json  planned: the list the page would use for a version picker
```

This is a plan, not a feature. Nothing publishes `playground/<version>/` today. The publishing script
replaces only `playground/` and the docs publisher does not touch it (see
[Deployment](#deployment)).

## Supported subset

The playground is the WebAssembly build of the compiler, so it supports a subset of the full language:

| Area | In the playground |
| --- | --- |
| HTML and CSS | The same parser, cascade and layout as the CLI, including Flexbox, Grid, tables, charts, shapes, equations and diagrams that need no external tool |
| Scripting | A separate QuickJS worker expands scripts and templates at build time. Add local JS, CSV, and JSON as project files. See [JavaScript and templates](js-templates.md) and the [library visits example](../examples/guide/05-data-driven-decks/modules/deck.html). |
| Playback | Fullscreen plays [transitions](transitions.md) and [object animations](animations.md), including sounds and music from imported project assets. `animate-sequence` takes literal JSON or a script expression such as `{{ steps }}`. |
| Project files | `<include>`, `<slide src>`, `<link href>` and `<deck template>` resolve against the uploaded project files and assets. |
| Corporate templates | Upload a `.potx` or `.pptx` for its slide masters, layouts, and themes. The exported deck retains its native placeholders. |
| Fonts | Only the **bundled** fonts, plus fonts you add. Operating-system fonts are never used |
| External diagram engines | Not available. The default diagram provider is used |

Use Add File to load the HTML, JavaScript, CSV, and JSON files of a scripted project. Keep their relative paths as authored. The [integration guide](guide/08-integration.md#webassembly) describes standalone WebAssembly compilation.

## Using a PowerPoint template

Open **Assets** and upload your `.potx` or `.pptx`. Reference its uploaded file name in `template`
and use a layout name from the file. For example, upload
[the sample template](../test-support/templates/fixture-rev1.potx), paste this source, and export as PowerPoint.

```html
<deck template="fixture-rev1.potx" bind="auto" footers="template">
  <slide layout="Light/Title and Content">
    <h1>Quarterly review</h1>
    <p>Service reliability improved across all regions.</p>
  </slide>
</deck>
```

The preview uses inherited slide size, backgrounds, theme colors, and placeholder positions and
formatting. PowerPoint displays the full inherited slide master and layout artwork after export.
Template inspection and migration commands, `<slide pptx=...>` slide reuse, and the template conformance and `--fidelity` checks of `lint --strict` and `build --strict` run in the native CLI.

## Browser preview versus PowerPoint

The preview is an SVG drawn from the same layout the `.pptx` is built from, but a browser and
PowerPoint are different renderers. Expect these differences.

**Fonts.** The browser has no Calibri, Cambria or Helvetica. The compiler measures and draws text
with bundled open-licence substitutes, and writes the font name **you asked for** into the `.pptx`.
On a machine that has the real font, PowerPoint uses it.

| CSS family requested | Preview and layout use | Name written to the `.pptx` |
| --- | --- | --- |
| `Helvetica Neue`, `Helvetica`, `Arial`, `sans-serif`, unknown families | Liberation Sans | the requested name |
| `Calibri` | Carlito | `Calibri` |
| `Cambria` | Caladea | `Cambria` |
| `Times New Roman`, `Georgia`, `serif` | Liberation Serif | the requested name |
| `Menlo`, `Consolas`, `Courier New`, `monospace` | Liberation Mono | the requested name |

The table is the contract in [`playground/CONTRACT.md`](../playground/CONTRACT.md#fonts), which is
authoritative. The `fonts.substituted` field of a compile result tells you which substitutions happened.

**Text metrics.** The substitutes are metric-compatible with the fonts they replace in the common cases
(Carlito with Calibri, Liberation with Arial, Times New Roman and Courier New), so line breaks usually match.
A font that is not on that list can have different widths in PowerPoint, so text can wrap or overflow
differently. Check dense slides in PowerPoint.

**Effects.** Shadows, glows, gradients, blend modes and SmartArt can look different from the SVG,
because PowerPoint draws its own versions. Treat the preview as a layout check and the `.pptx` as the
deliverable.

Text using `text-warp="arch-up"` or `text-warp="arch-down"` is emitted as editable PowerPoint text.
The browser preview and exported SVG show the text without the warp and the compiler reports this
difference as an advisory.

**Exported SVG.** Downloaded SVG files contain the sanitised preview markup. They refer to font
families by name and do not embed the font files.

## Sharing and privacy

- **Nothing leaves your browser.** The page has no backend. Your source and project assets are compiled
  in a Web Worker in your tab, stored in your browser's local storage and never uploaded. The page's
  Content Security Policy forbids connections to other origins.
- **Sharing is explicit.** The *Share* action encodes the text files into the URL fragment
  (`#p=...`), which browsers do not send to servers. Nothing is shared until you copy that link. A
  link carries at most 8 KiB of data, and the page tells you when a project does not fit. Binary assets are not part of a link; use the project `.zip` for those.
- **Opening a shared link** shows the decoded project. Size limits apply after decompression.
- **Reset** clears the stored project.

## Limits

The compiler enforces these limits and reports them as `limit-exceeded` diagnostics instead of crashing
the tab:

| Limit | Default |
| --- | --- |
| Text source per request (all text files together) | 2 MiB |
| Slides | 200 |
| Assets (per file / total / count) | 16 MiB / 64 MiB / 512 |
| Layout nodes | 100 000 |
| Script time | 500 ms per compile, with a 4-second watchdog that restarts the script worker |
| Loop iterations | 500 per `p-for` |
| JavaScript, CSV and JSON project files read by scripts | 8 MiB together |

A compile that runs longer than 10 seconds is stopped: the worker is restarted, your assets and fonts
are re-registered, and a `compile-timeout` diagnostic is shown. A WebAssembly trap is handled the
same way and shows `internal-panic`. Your text is never lost in either case.


The compiler stops at 100 nested elements with an `html-parse` error. The editor has a lower
practical limit of its own: at around 20 000 nested elements the syntax highlighter overflows the
browser's call stack, so the edit never reaches the compiler and the preview stays on the last good
version. Nothing is lost and undo restores the editor. This is a known limitation of the editor
library, not of the compiler.



## Keyboard shortcuts

Page shortcuts work everywhere on the page. The editor adds its own, listed second. Press `?` outside
the editor to open the shortcut list in the app.

| Keys | Action |
| --- | --- |
| `Ctrl`/`Cmd` + `Enter` | Compile now, without waiting for the debounce |
| `Ctrl`/`Cmd` + `S` | Save the project to browser storage |
| `Ctrl`/`Cmd` + `K` | Open the examples |
| `Ctrl`/`Cmd` + `Shift` + `E` | Open the export menu |
| `Alt` + `←`, `Alt` + `→` | Previous, next slide |
| `Alt` + `=`, `Alt` + `-`, `Alt` + `0` | Zoom in, zoom out, fit to window |
| `?` | Show the shortcut list (when not typing in a field) |
| `←`, `→`, `Page Up`, `Page Down`, `Space`, `Home`, `End` | Navigate slides while the preview has focus |

Editor shortcuts:

| Keys | Action |
| --- | --- |
| `Ctrl`/`Cmd` + `Z`, `Ctrl`/`Cmd` + `Shift` + `Z` | Undo, redo |
| `Ctrl`/`Cmd` + `F` | Search in the file |
| `Ctrl` + `Space` | Open completion |
| `Ctrl`/`Cmd` + `.` or `F8` | Jump to the next diagnostic |
| `Tab`, `Shift` + `Tab` | Indent, outdent |
| `Esc`, then `Tab` | Leave the editor and move focus to the next control (keyboard users) |

## Troubleshooting

| Symptom | What to try |
| --- | --- |
| Status stays on *Loading compiler* or shows *Failed* | Reload. The WebAssembly module (a few MiB) could not be fetched or instantiated. Check that your browser meets the [requirements](#browser-support) and that no extension blocks WebAssembly or workers. |
| The preview is marked *stale* | The last compile had an error. Open the problems list and fix the first error. The previous good preview stays visible meanwhile. |
| `compile-timeout` | The deck is too large or too complex for 10 seconds. Reduce the slide count or the number of layout nodes. |
| `internal-panic` | A compiler bug. The page recovered by restarting the worker. Please [report it](https://github.com/Siddharthgolecha/presentlib/issues) with the deck. |
| `limit-exceeded` | One of the [limits](#limits) was reached. |
| `script-expansion` | Deck JavaScript or template expansion failed. The diagnostic gives the script or element location when available. |
| `script-timeout` | The script exceeded its time budget. Correct the script and compile again. A script that stops responding is ended after 4 seconds and the next compile starts a fresh script worker. |
| `unsupported-script` | The request was compiled without script expansion, for example by an SDK caller with `scriptMode: "disabled"` or through the direct WebAssembly exports. Compile through the Playground or `PresentlibClient` with the default `scriptMode: "isolated"`. |
| `invalid-template` | The uploaded PowerPoint file cannot be used as a template. Check the file format and the named package part in the diagnostic. |
| `missing-asset` or `missing-font` | The file is not in the project. Add the file through the editor and reference it by its project path. |
| Text looks different in PowerPoint | See [Browser preview versus PowerPoint](#browser-preview-versus-powerpoint). |
| A shared link does not open | The link was cut off by a chat or e-mail client, or the project is over the limits. Ask for the `.zip` instead. |

## Browser support

The playground needs WebAssembly and module Web Workers. Browser storage is optional: without it your
project is kept in memory only. CI runs the browser tests in current Chromium, Firefox and WebKit
(the Safari engine). Module Web Workers need Firefox 114 or later. Narrow screens get an
editor/preview tab switch, but a desktop browser is the intended environment.

## Deployment

### Continuous integration

`.github/workflows/playground.yml` builds and publishes the playground:

1. **wasm.** Builds the compiler for `wasm32-unknown-unknown` and script worker for `wasm32-wasip1` with `scripts/build-wasm.sh`. The
   `wasm-bindgen` command-line tool is installed at exactly the version pinned in `Cargo.lock`
   (printed by `scripts/wasm-bindgen-version.py`).
2. **web.** `npm ci`, typecheck, unit tests and the production build.
3. **e2e.** Playwright runs the built site in Chromium, Firefox and WebKit, served under
   `/presentlib/playground/`, the same sub-path as the live site.
4. **publish.** Only on a push to `main`, and only after the three jobs above passed.
   `scripts/publish-playground.sh` replaces `playground/` on the `gh-pages` branch.

Pull requests run the first three jobs and never publish.

The public link is created last. The landing page and the docs header only link to the playground
while `playground/index.html` exists on `gh-pages`, so the link appears after the first successful
publication and a failing build can never expose it.

`gh-pages` is shared with the documentation. Docs replace only their `<version>/` directory, the
playground replaces only `playground/`, and both amend the single `gh-pages` commit with
`--force-with-lease`. If the two jobs push at the same moment, the loser starts again from the winner's
result, so neither can overwrite the other.

### Build by hand

```bash
scripts/build-wasm.sh
cd playground
python3 -m pip install -r requirements-fonts.txt
npm ci
npm run build          # output in playground/dist
```

`scripts/build-wasm.sh` needs the Rust `wasm32-unknown-unknown` and `wasm32-wasip1` targets, the `wasm-bindgen` command-line
tool at the version in `Cargo.lock`, and `wasm-opt` from [binaryen](https://github.com/WebAssembly/binaryen).
It writes the generated package to `playground/src/wasm/pkg/` and the build metadata to
`playground/public/build-info.json`.

The build uses relative URLs, so the contents of `dist/` work from any directory of any static web
server. To publish to a `gh-pages` branch yourself:

```bash
scripts/publish-playground.sh playground/dist <remote-url>
```

### Local development

```bash
scripts/build-wasm.sh          # once, and after changing Rust code
cd playground
python3 -m pip install -r requirements-fonts.txt
npm ci
npm run dev                    # http://localhost:5173
npm test                       # unit tests
npm run typecheck
npm run test:e2e               # browser tests (npx playwright install first)
```

## See also

- [Playground architecture](playground-architecture.md): layers, the WebAssembly SDK, workers, security
  and the roadmap.
- [API reference: WebAssembly](api-reference.md#webassembly)
- [Interface contract](../playground/CONTRACT.md)
