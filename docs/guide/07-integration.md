# 7. Integration

This chapter covers working with presentlib beyond one hand-written file: splitting a deck across files, driving it from Python or a browser, and turning an existing `.pptx` back into source.

- [Splitting a deck across files](#splitting-a-deck-across-files)
- [Python](#python)
- [WebAssembly](#webassembly)
- [Choosing an interface](#choosing-an-interface)
- [Round-tripping with decompile](#round-tripping-with-decompile)
- [Edge cases](#edge-cases)
- [See also](#see-also)

The examples are [`examples/guide/07-multifile/`](../../examples/guide/07-multifile/deck.html) and [`examples/guide/07-python.py`](../../examples/guide/07-python.py).

## Splitting a deck across files

A deck that grows past a few slides is easier to review when it is split by purpose. The example's layout:

```text
07-multifile/
  deck.html            the deck: settings, includes, slide list
  styles/brand.css     external stylesheet
  scripts/data.js      shared data, loaded by <script src>
  partials/header.html, footer.html
  slides/01-cover.html, 02-metrics.html, 03-roadmap.html
```

```html
<deck title="Engineering Review" size="16:9" transition="fade">
  <link rel="stylesheet" href="styles/brand.css" />
  <script src="scripts/data.js"></script>

  <header><include src="partials/header.html" /></header>
  <footer><include src="partials/footer.html" /></footer>

  <include src="slides/01-cover.html" />                       <!-- file holds a whole <slide> -->
  <slide src="slides/02-metrics.html" name="Metrics" />        <!-- file holds only the body -->
  <slide src="slides/03-roadmap.html" name="Roadmap" />
</deck>
```

- **Two ways to include a slide.** `<include>` inlines a file as is, so the file carries its own `<slide>` wrapper. `<slide src>` loads the file as the slide body and the referencing tag supplies `name`, `transition` and the like. Use `<slide src>` when you want the deck file to be the table of contents.
- **Shared data.** `scripts/data.js` declares `deckMeta`, `metrics` and `roadmap` once. Every included file can use them in `{{ }}` and `p-for`, including the header and footer partials. Includes are resolved first, then scripts and templates run.
- **Data in any element.** The roadmap slide generates SmartArt items with `<item p-for="r in roadmap" ...>`, so a data change updates a native diagram.
- **Paths.** `<include>`, `<slide src>` and `<link href>` resolve relative to the file that contains them. `<script src>` and data-file paths resolve relative to the main deck. Nesting stops at 16 levels.
- **Layout cost.** A partial is ordinary content. The header and footer partials are part of every slide's column, which is why the example slides end with a `<spacer />` (chapter 6).

Build it like any other deck: `presentlib build examples/guide/07-multifile/deck.html --strict`.

## Python

The extension module is `presentlib_rs`. Building the wheel follows the [API reference](../api-reference.md#python): run `uvx maturin build --release` in `crates/presentlib-py`, then install the wheel into a virtual environment. The example below ran against a wheel built that way.

```python
import presentlib_rs

data     = presentlib_rs.build_str(html)                    # bytes of the .pptx
svgs     = presentlib_rs.render_svgs(html)                  # list of SVG strings
warnings = presentlib_rs.build_file("deck.html", "out.pptx")  # list of warnings
problems = presentlib_rs.lint_file("deck.html")             # list of warnings
```

[`07-python.py`](../../examples/guide/07-python.py) shows the useful patterns. Its output:

```text
built 9174 bytes
rendered 1 svg slide(s)
multifile warnings: []
lint problems: []
strict build refused: strict layout check failed:
build error: Script error: JavaScript error: missing is not defined
```

1. **Generate markup from Python data.** The script builds the `categories` and `values` strings from a list of tuples and interpolates them into a chart. This is plain string work, so it needs no `<script>` in the deck, and it composes with whatever data source you already have.
2. **Build in memory.** `build_str` returns bytes. Write them to disk, return them from a web handler, or attach them to an email.
3. **Build from a file.** `build_file` resolves relative paths from the deck's own folder, so the multi-file example works unchanged. It returns the warnings.
4. **Fail loudly in automation.** `strict=True` raises `ValueError` for any layout warning and produces nothing. A build error, such as an undefined variable in a template, also raises `ValueError`.

Notes:

- Pass `base_dir` to `build_str` and `render_svgs` when the string refers to files. Without it, paths resolve from the current working directory.
- The `--css` command-line option has no Python equivalent. Put CSS in the deck with `<style>` or `<link>`.
- The script engine, templates and `<include>` all work from Python.

## WebAssembly

The WebAssembly build exposes `compile_to_svgs`, `compile_to_pptx` and `lint_html` for a browser or a Node service:

```js
import init, { compile_to_svgs, compile_to_pptx, lint_html } from "./pkg/presentlib_wasm.js";

await init();                                              // not needed with the bundler target
const svgs = JSON.parse(compile_to_svgs(html, false));     // string[]
const pptx = compile_to_pptx(html);                        // Uint8Array
const diagnostics = JSON.parse(lint_html(html));           // Diagnostic[]
```

I did not run this example. `wasm-pack` was not installed in the environment used to write this guide, so the snippet is taken from the [API reference](../api-reference.md#webassembly) and not tested here.

What the reference says you give up in the browser:

- **No script engine.** `<script>`, `<component>`, `p-for`, `p-if` and `{{ }}` are not processed. Expand the deck first, with the CLI or Python, or generate the final markup in JavaScript.
- **No file access.** There is no base directory. `<include>`, `<slide src>`, `<link href>`, images, `@font-face` files, templates and media will fail. Put CSS in a `<style>` block.
- **What still works.** `<icon>`, inline `<svg>` and `<diagram>` need no files, so a self-contained deck compiles fine.

A good pattern is to let the browser edit and preview a self-contained deck, and let a server with the CLI or Python produce the final file from the same source.

## Choosing an interface

| | CLI | Python | WebAssembly |
|---|---|---|---|
| Typical use | Authoring, CI | Services, notebooks, reports | In-browser editors |
| Scripts and `p-for` | Yes | Yes | No |
| Files, images, fonts | Yes | Yes | No |
| Templates | `--template` | In the deck | No |
| Output | File, SVG folder | `bytes`, SVG strings | `Uint8Array`, SVG strings |
| Strict mode | `--strict` | `strict=True` | Check `lint_html` output |
| Extra CSS | `--css` | Put it in the deck | Put it in the deck |

## Round-tripping with decompile

`decompile` turns a `.pptx` into HTML and CSS you can edit. It is the way in when you have a deck that already exists:

```bash
presentlib decompile deck.pptx -o deck-src --verify-roundtrip --report report.json
presentlib dev deck-src/deck.html
```

I ran it on the compiled multi-file deck. The output:

```text
decompiled g07.pptx -> dec (3 slides, 960x540pt)
  elements: 25 text, 3 shapes, 0 images, 0 tables, 0 charts, 0 groups (3 transitions, 0 animations)
  round-trip: OK (3 slides, 100.0% text retention, 29.6pt mean drift, 0 layout warnings)
```

What to expect, from that run:

- **Text is kept.** All text survived (100% retention) and the result recompiled without warnings.
- **Geometry is approximate.** Mean position drift was 29.6 pt overall, and the metrics slide drifted most (77 pt mean, 177 pt at worst). Slide 1 moved by 0.5 pt. Use `--verify-roundtrip` to see this per slide, and treat a decompiled deck as a starting point, not an identical copy.
- **Dynamic content is flattened.** The live "Slide 1 of 3" field came back as plain text, and the three `p-for` cards came back as three separate boxes. The original script, data and `<include>` structure are not recovered.
- **Modes.** The default infers rows, columns and grids. `--exact` keeps absolute positions for everything. `--exact-overrides` infers structure and writes an `exact-overrides.css` to pin positions. `--split-slides` writes one file per slide.

Decompile is for adopting an existing deck. After that, move the content to the data-driven form from chapter 5.

## Edge cases

- **Two path bases.** Data and script paths resolve from the main deck. Include, slide and link paths resolve from the file that contains them. When a path fails, check which kind it is.
- **No `..` in data paths.** `loadCSV` and `loadJSON` reject any path containing `..`.
- **`strict` message.** In Python the exception text starts `strict layout check failed:` followed by the warnings.
- **Python errors are one type.** Parse, script and build failures all raise `ValueError`. Read the message to tell them apart.
- **Bytes are the whole file.** `build_str` returns a complete `.pptx`. There is no streaming.
- **WebAssembly is untested here.** Confirm the snippet in your own environment before relying on it.
- **Template and layout.** A deck-level `<layout>` cannot be used together with `template` (chapter 6).

## See also

- [API reference](../api-reference.md): every CLI flag, the Python and WebAssembly signatures, diagnostics
- [HTML reference: composing files](../html-reference.md#composing-files)
- Previous: [6. Structure and polish](06-structure-and-polish.md)
- Next: [8. Quality and pitfalls](08-quality-and-pitfalls.md)
