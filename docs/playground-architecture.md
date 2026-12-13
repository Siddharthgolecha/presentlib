# Playground architecture

How the browser playground is put together, why, and where it is going. For using it, see the
[playground guide](playground.md). The interface between the parts is defined in
[`playground/CONTRACT.md`](../playground/CONTRACT.md), which is the source of truth: where this page
says "see CONTRACT.md", the contract has the exact types and this page may lag behind it.

## Layers

```mermaid
flowchart TB
    UI["playground/src/ui<br/>editor, preview, panels, export, persistence"] --> SDK
    Editor["playground/src/editor<br/>CodeMirror 6 + language metadata"] --> UI
    Examples["playground/src/examples<br/>verified example projects (data)"] --> UI
    SDK["playground/src/sdk<br/>PresentlibClient: ids, timeouts, recovery"] -- postMessage --> Worker
    Worker["playground/src/worker<br/>owns one Compiler"] --> Pkg["src/wasm/pkg<br/>wasm-bindgen output"]
    Pkg --> Wasm["crates/presentlib-wasm<br/>Compiler session over the real compiler"]
    Wasm --> Core["parse, style, layout, svg, pptx crates"]
```

| Layer | Responsibility | Must not |
| --- | --- | --- |
| `crates/presentlib-wasm` | A `Compiler` session: JSON in, JSON or bytes out. Enforces limits and never traps on user input | Know about the browser UI |
| `playground/src/sdk` | Typed client, request ids, superseding, timeouts, recovery | Touch the DOM or import UI code |
| `playground/src/worker` | Loads the WebAssembly module, owns one `Compiler`, answers protocol messages | Hold project state beyond the compiler |
| `playground/src/ui` | Editor, preview, panels, examples, persistence, export | Import `src/wasm/pkg` or talk to the worker directly: only `src/sdk` |
| `playground/src/examples` | Example projects as data | Contain UI |

This separation is deliberate. The SDK has no DOM dependency, so the same client can drive a preview
in another web application or a Node test. The UI can be replaced without touching the compiler
boundary.

## The WebAssembly SDK

`PresentlibClient` (see CONTRACT.md, "SDK") is the only way the UI reaches the compiler:

- `ready()` resolves with the build info, the bundled fonts and the initialisation time.
- `compile()` returns `ok`, `stale` or `error`. A newer request supersedes an older in-flight compile,
  so typing quickly never queues work or shows an old result late.
- `exportPptx()`, `addAsset()`, `addFont()` and `inspect()` map one to one onto the worker protocol.
- `status` is one of `loading`, `idle`, `compiling`, `recovering`, `failed`, with events for status
  changes and crashes.

The worker protocol is a small request/response set over `postMessage`. Every message carries an
`id` that the client allocates and the worker echoes. Binary payloads (assets, fonts, the `.pptx`) are
transferred, not copied. The exact message types are in CONTRACT.md, "Worker protocol".

## Compiler sessions

`presentlib-wasm` exports a stateful `Compiler` next to the older free functions (`compile_to_svgs`,
`compile_to_pptx`, `lint_html`), which now run on a lazily created shared compiler instead of
trapping when no font database exists.

A session holds what is expensive to rebuild or that the user registered:

- The in-memory font database, built once in the constructor from the bundled fonts.
- Binary assets (`addAsset`) and extra fonts (`addFont`), which persist across compiles.

Text files are different: they travel in **every** compile request (`files`), so the worker keeps no
copy of the user's source and a restarted worker needs nothing replayed except assets and fonts.
Entries in `files` shadow registered assets with the same project path. Compile requests are
independent of each other, so a failed compile cannot poison the next one.

`compile()` never throws: it returns a response that is valid JSON with `ok`, SVGs, diagnostics, slide
size, title, timings and the fonts used or substituted. `compilePptx()` throws a JSON array of
diagnostics on failure. Diagnostic codes are stable kebab-case identifiers (see CONTRACT.md).

## Assets and fonts

**Fonts are bundled and embedded in the WebAssembly binary.** There is no network fetch and no operating
system font database, so a family name resolves to the same face on every machine, and layout and SVG
generation share one font system. The substitution table (Liberation, Carlito, Caladea) is in
[the user guide](playground.md#browser-preview-versus-powerpoint) and in CONTRACT.md, "Fonts".

In the page, `scripts/build-web-fonts.py` converts the same font files to WOFF2 and generates
`@font-face` rules with relative URLs, so inline SVG text is drawn with the face layout measured.
The compiler writes the SVG `font-family` as a stack that starts with the bundled family layout used.

**User assets** (images, fonts) are sent to the worker as transferable buffers and registered with the
compiler. The SDK keeps its own copy so it can replay them into a new worker after a crash. Limits are
enforced in Rust (see the user guide).

**Build outputs.** `scripts/build-wasm.sh` writes `playground/src/wasm/pkg/` (the `wasm-bindgen`
`--target web` output, optimised with `wasm-opt`) and `playground/public/build-info.json`
(`version`, `commit`, `dirty`, `builtAt`, `wasmBytes`, `wasmGzipBytes`). Vite then produces
`playground/dist/` with `base: "./"`, so every URL is relative and the same build works at
`/presentlib/playground/`, behind a local preview server and under any other path.

## Worker model

```mermaid
sequenceDiagram
    participant UI
    participant SDK as PresentlibClient
    participant W as Web Worker
    UI->>SDK: compile(request)
    SDK->>W: compile, id 7
    UI->>SDK: compile(request2), user kept typing
    SDK-->>UI: stale, requestId 7
    SDK->>W: compile, id 8
    W-->>SDK: compiled, id 8
    SDK-->>UI: ok, response
    Note over SDK,W: Timeout or trap: terminate the worker, start a new one,<br/>replay assets and fonts, return a synthetic diagnostic
```

Compilation runs in a dedicated worker so the editor stays responsive during a compile and a long
compile cannot freeze the page. A worker that does not answer within the timeout (default 10 s) is
terminated, which is the only reliable way to stop WebAssembly that is running. A trap leaves the module
instance in an unknown state, so it is also replaced rather than reused. In both cases the client
reports `compile-timeout` or `internal-panic`, goes through `recovering`, and returns to `idle`. If the
module cannot be loaded at all, the status is `failed` and every call rejects until `retry()` succeeds.

## Security

The playground compiles untrusted text in the visitor's own browser, so the risks are in what the
compiler's output can do to the page, and in what the page can be made to send elsewhere.

- **Sanitised output.** Every compiler SVG passes through an allow-list sanitiser
  (`src/ui/lib/sanitize-svg.ts`) before it reaches the DOM: no `script`, `foreignObject`, event
  handler attributes, `style` with `url()` or `@import`, or external `href`. Only `#fragment` and
  `data:image/(png|jpeg|webp|gif|svg+xml)` references survive.
- **Why inline SVG.** An SVG in an `<img>` cannot use the page's `@font-face`, so the preview would
  not use the fonts layout measured. Inline SVG can, which is why the sanitiser matters.
- **Content Security Policy.** The page sets a strict CSP: `default-src 'none'`, scripts, workers,
  fonts and connections only from the page's own origin, `img-src` limited to the origin, `data:` and
  `blob:`, no `base-uri` and no `form-action`, and `wasm-unsafe-eval` for WebAssembly. The page has no
  server to talk to.
- **No scripting engine.** The WebAssembly build omits the QuickJS script engine, so deck text cannot
  execute code.
- **Resource limits.** Source size, slide count, asset sizes and layout nodes are limited in Rust, and
  the worker timeout bounds the time. A hostile deck can cost the visitor a few seconds in a throwaway
  worker, not the tab.
- **Privacy.** There is no analytics or upload path. Sharing is a URL fragment the user copies, with a
  size cap that is enforced again after decompression.

The full threat model and the tests that back it are in [Playground security](playground-security.md);
this page only summarises the design.

(performance-measured)=
## Performance

Measured with `playground/bench/bench.mjs` in Node against the real release WebAssembly package.
Environment: Apple M1 Pro (10 cores, 32 GiB), macOS (darwin 27.2.0 arm64), Node v25.9.0, rustc 1.97.1,
wasm-opt 134, wasm-bindgen 0.2.130, commit `f845188`, 30 warm iterations, machine otherwise idle.
Raw output: `playground/bench/results.json`. Numbers from other machines and from browsers will
differ; browser timings add worker start-up and `postMessage` copies, and are not included here.

| Area | Measured |
| --- | --- |
| Module size | 6,265 KiB raw, 2,943 KiB gzip -9, 2,123 KiB brotli -11 (fonts are 2,844 KiB of the raw size) |
| App JavaScript | 1,105 KiB raw, 251 KiB gzip (mostly CodeMirror and the PPTX inspector/zip code) |
| Preview fonts (lazy, per face) | 20 WOFF2 files, 1,047 KiB in total |
| Initialisation (instantiate + first `Compiler`, fonts included) | about 9 ms |
| Cold compile of an example | 1 to 38 ms (the chart deck is the slowest at 38 ms, everything else is under 17 ms) |
| Warm compile to SVG | 1.0 to 15.7 ms per example; the 3-slide welcome deck takes 8.4 ms |
| Warm compile to PPTX | 1.4 to 41 ms; the research deck is the outlier |
| Multi-slide scaling | about 0.95 ms per slide, linear (100 slides: 93 ms) |
| Memory over 300 compiles | WebAssembly linear memory flat at 9.94 MiB |

Reading these numbers: compilation is not the bottleneck. Download and instantiating the module
dominate the first preview, and the 350 ms edit debounce dominates the later ones. The remedies, in
order, if that changes: a smaller module (font subsetting or a lazily fetched font pack), fewer
re-layouts per keystroke (debounce, supersede), then incremental compilation (see below).

## Deployment shape

`gh-pages` holds the docs versions and the playground side by side:

```text
/                     landing page (generated)
/versions.json        manifest of docs versions (+ "playground": "playground/" once published)
/dev/  /v0.4.0/ ...   documentation, one directory per version
/playground/          the playground (dev build of main)
```

Two publishers share that branch. `scripts/publish-docs.sh` replaces only `<version>/` and
`scripts/publish-playground.sh` replaces only `playground/`. Both use `scripts/publish-lib.sh`:
clone the current `gh-pages`, change only their own path, regenerate the landing page, manifest and
Sphinx header links with `scripts/update-versions.py`, amend the single commit and push with
`--force-with-lease`. A lost race is retried from the new remote state, so each publisher re-applies its
own change on top of the other's. `update-versions.py` never treats `playground/` as a docs version and
never writes inside it; it only reads `playground/index.html` to decide whether to render the links.

---

## Future work

Everything below is a plan. None of it exists yet, and the order is not a commitment.

### Virtual file system

Today a project is a flat map of text files plus registered binary assets, passed or registered by
path. A virtual file system would give the compiler a real, in-memory directory tree with a base
directory, so `<include>`, `<slide src>`, `<link href>`, templates and `@font-face` could resolve
like they do for the CLI. It needs a file-access abstraction in the Rust core (the core currently reads
the host file system directly), a path-normalisation and escape-prevention policy, and a way to
sync the tree between the UI, the SDK and the worker. This is the prerequisite for most of the items
below.

### Incremental compilation

Every edit recompiles the whole deck. Options, from cheapest to most ambitious: cache per-slide
results keyed by a hash of the slide's source and the CSS that applies to it; reuse the font database
(already done); then make the layout engine incremental. Per-slide caching only pays off if slides
are independent, which needs a dependency analysis for shared CSS, counters and cross-slide
references. The first step is to measure (see Performance targets) which stage dominates before
building anything.

### Slide geometry

`inspect()` is already reserved in the contract and returns per-node geometry in slide points. The
plan is to use it for selection overlays, snapping hints, overflow explanations and accessible
descriptions of the preview. Open question: geometry from the layout engine versus geometry of the
rendered SVG, which can differ for text.

### Native object metadata

The compiler maps content to native PowerPoint objects (charts, tables, shapes, equations). The
preview is an SVG approximation. Exposing which nodes become which native object, and what the
fallbacks are, would let the UI show "this becomes a native chart" and warn where PowerPoint output
will differ from the preview. This needs a stable, versioned metadata schema from the compiler, not
screen scraping of the SVG.

### Source and element correspondence

Click an element in the preview and jump to its source, and the reverse. The pieces exist in the
contract: diagnostics carry file, line, column, slide and node id, and `inspect()` returns `line`,
`column` and geometry per node. Missing are stable node ids across recompiles (so a selection
survives an edit) and a mapping for elements produced by components or loops, which have no single
source position.

### Editor integrations

Beyond CodeMirror in the page, the language metadata that drives completion is generated from compiler
sources and could serve other editors. Candidates: a Language Server (diagnostics, completion, hover)
reusing `lint_html` and the metadata, a VS Code extension with the same preview, and embedding the
SDK in other web applications (its API has no DOM dependency for this reason). Each should reuse the
generated metadata rather than fork it.

### Scripting plan

Scripts and templates (`<script>`, `<component>`, `p-for`, `p-if`, `{{ }}`) are the biggest missing
feature of the playground. Today they run in `presentlib-script`, which embeds QuickJS through the
`rquickjs` crate (a binding to a C library), and the WebAssembly build turns the feature off. There
are two realistic ways to bring scripting to the browser. Both need a decision about data files, which
depends on the virtual file system above.

**Option A: pre-expansion in a sandboxed worker.** Keep the compiler as it is. Before compiling, a
separate worker runs the deck's scripts in a JavaScript engine and produces the expanded, script-free
HTML that the existing WebAssembly compiler already accepts. The engine could be the browser's own
JavaScript (in a worker with no DOM, a strict CSP and no network) or QuickJS compiled to WebAssembly
and run inside that worker.

**Option B: a WebAssembly-friendly engine inside the compiler.** Replace or supplement `rquickjs`
with a pure-Rust engine such as [boa](https://boajs.dev/), which targets `wasm32-unknown-unknown`,
so `presentlib-script` can run inside the same module as everything else. (Whether the current boa
release meets the project's needs, size and compatibility would be verified in a prototype; this page
does not claim it.)

| Criterion | A: sandboxed worker, pre-expansion | B: pure-Rust engine in the module (e.g. boa) |
| --- | --- | --- |
| Behaviour parity with CLI and Python | **Risk.** The CLI runs QuickJS; a different engine can differ in edge cases. QuickJS-in-WebAssembly in the worker keeps parity; the browser's native engine does not | **Risk.** A different engine than the CLI, with its own conformance gaps, unless the CLI moves to it too |
| Security isolation | Strong. A separate worker with no DOM and no network and its own timeout; the script can never touch compiler memory. A runaway script is killed by terminating that worker | Weaker. Scripts run in the compiler's own memory and worker; a runaway script blocks the compile and is stopped only by terminating the whole worker |
| Resource control | Timeout and memory limits per script run, independent of the compile | Needs the engine to support limits and interruption; engines differ |
| Module size and load time | The compiler module is unchanged. An extra engine is loaded only when a deck uses scripts, which can be lazy | The engine ships inside the module for everyone, which increases download and compile time for decks that never use scripts |
| Performance | An extra hop and a second serialisation of the expanded DOM. Native browser JS would be fastest; QuickJS-in-WebAssembly is slower than native QuickJS | One module, no hop. A pure-Rust interpreter is typically slower than QuickJS |
| Diagnostics and source mapping | Errors come from outside the compiler and must be mapped back to the source. Expansion hides which template produced which node, unless the expander records origins | Errors originate in the same process and can carry source positions end to end |
| Engineering effort | A new worker, a new protocol message, an expansion contract. The Rust core stays untouched except for exposing the expander's pure part | Port `presentlib-script`'s standard library and host functions to a new engine API; keep it building for native targets too |
| Maintenance | Two ways of running scripts (native QuickJS and the worker) must be kept equivalent | One engine if the CLI adopts it; otherwise two engines with the same problem |
| Data files | Needs the virtual file system either way | Same |

**Recommendation, as a plan and not a decision:** start with Option A using QuickJS compiled to
WebAssembly, because it keeps parity with the engine the CLI already ships, isolates untrusted scripts
from the compiler, and does not make everyone pay for scripting. Choose Option B only if a prototype
shows that parity and size are acceptable, or if the project decides to adopt the pure-Rust engine for
all targets. Either way, scripts stay a build-time feature: the exported `.pptx` never contains
JavaScript, and the page's Content Security Policy should not be loosened for the main page; only an
isolated script worker would need `wasm-unsafe-eval` for its engine.
