# Playground interface contract

This is the single source of truth that the Rust/WASM, SDK, UI and infrastructure work all build
against. Change it first, then change the code.

## Layers

```text
crates/presentlib-wasm      Rust: Compiler session over the real compiler. JSON in, JSON/bytes out.
playground/src/sdk          TypeScript: worker client, protocol, request ids, timeouts, recovery.
playground/src/worker       Web Worker entry: loads WASM, owns one Compiler, answers protocol messages.
playground/src/ui           Editor, preview, panels, examples, persistence, export. Imports ONLY src/sdk.
playground/src/examples     Verified example projects (data, no UI).
```

The UI never imports `src/wasm/pkg` or touches the worker directly. The SDK never imports UI code.

## Rust API (`presentlib-wasm`)

Existing exports stay: `compile_to_svgs(html, show_boxes) -> JSON string`, `compile_to_pptx(html) -> bytes`,
`lint_html(html) -> JSON string`. They now run on a lazily created shared bundled-font compiler
instead of trapping.

New stateful export:

```ts
class Compiler {
  constructor();                                  // builds the in-memory font database once
  static version(): string;                       // crate version
  static buildInfo(): string;                     // JSON: {version, commit, profile, target}
  setFiles(filesJson: string): string;            // JSON ProjectResult-style ack, see below
  addAsset(path: string, bytes: Uint8Array): void;// throws string on limit/invalid path
  removeAsset(path: string): boolean;
  clearAssets(): void;
  addFont(bytes: Uint8Array): string;             // returns JSON FontInfo[]; throws if not a font
  fonts(): string;                                // JSON FontInfo[]
  compile(requestJson: string): string;           // JSON CompileResponse (never throws)
  preparePlayback(revision: number, index: number, modeJson: string): string; // JSON PlaybackArtwork
  compilePptx(requestJson: string): Uint8Array;   // throws string(JSON Diagnostic[]) on failure
  inspect(requestJson: string): string;           // JSON Inspection (slide geometry), see below
}
```

`requestJson` is `CompileRequest`:

```ts
interface CompileRequest {
  entry: string;                // project path of the main HTML file, default "deck.html"
  files: Record<string,string>; // UTF-8 text files by project path ("deck.html", "styles.css", ...)
  showBoxes?: boolean;
}
```

Text files travel in each request. Binary assets and fonts are registered once via `addAsset`/`addFont`
(they persist across compiles; `files` entries shadow assets of the same path).

Browser SDK requests additionally accept `scriptMode: "isolated" | "disabled"`.
The default is `"isolated"`; `"disabled"` bypasses the script expansion worker.
This option is not part of the direct WebAssembly API.

`CompileResponse` (always valid JSON, never a trap):

```ts
interface CompileResponse {
  ok: boolean;                  // true when `svgs` is complete and no error diagnostics
  svgs: string[];
  modelPreviews: Array<{
    slideIndex: number;         // zero-based; matches `svgs`
    src: string;                // project-relative, self-contained GLB path
    poster: string;             // project-relative PNG fallback path
    x: number; y: number; width: number; height: number; // point geometry
    rotation: { pitch: number; yaw: number; roll: number }; // DrawingML angle units
    nativeView: boolean;       // true models keep their poster until browser camera mapping is supported
  }>;
  playback?: PlaybackSettings[]; // Same order as svgs
  slideLinks?: Array<Array<{ target: number; bounds: { x: number; y: number; width: number; height: number } }>>;
  revision?: number;             // Identifies the successful compile for artwork preparation               // one per slide; [] when ok=false
  diagnostics: Diagnostic[];    // errors, warnings, info; sorted by severity then position
  slideCount: number;
  width: number; height: number;// slide size in pt
  title: string | null;
  timings: { parseMs: number|null; styleMs: number|null; layoutMs: number|null; svgMs: number|null; totalMs: number|null };
  fonts: { used: string[]; substituted: {requested: string; actual: string}[] };
}

interface Diagnostic {
  severity: "error" | "warning" | "info";
  code: string;                 // stable kebab-case id, e.g. "html-parse", "css-parse", "unsupported-script",
                                //   "layout-overflow", "missing-asset", "missing-font", "limit-exceeded",
                                //   "internal-panic", "invalid-dimension"
  message: string;
  file: string | null;          // project path
  line: number | null;          // 1-based
  column: number | null;        // 1-based
  slide: number | null;         // 1-based
  nodeId: string | null;
}
```

Timings use `performance.now()` through a `js_sys`-free binding supplied by the SDK (`null` when unavailable).

### Presentation playback

Each `PlaybackSettings` record carries an optional effect (`kind`, `option`, `direction`,
`durationMs`) and advance settings (`onClick`, `afterMs`). Pass the compile revision and
zero-based slide index to `preparePlayback` with a JSON mode of `"slide"`, `"morph"`,
or `"foreground"`. The returned record includes a font-outlined SVG and any required
foreground, background, or Morph object layers. Morph objects carry slide-point bounds
and shaped text cluster positions. Stale revisions are rejected. The player prepares
artwork as needed and starts the transition after the relevant images decode.

`slideLinks` lists block-level slide links by source slide. Targets are zero-based
slide indices and bounds are fractions of the slide width and height. Fullscreen
uses them as clickable areas over settled slides without object animations.

`hasAnimations` marks a slide with an object timeline. The `"animation"` preparation
mode returns addressable SVG, an ordered timeline of entry, slide-click and object-click
effects, and the preset behavior data used to play those effects. Motion paths are
authored in CSS pixels and rendered in slide points. The player uses the SVG only
in presentation mode.

### Limits (all enforced in Rust, all reported as `limit-exceeded`)

| Limit | Default |
| --- | --- |
| source bytes per request (all text files) | 2 MiB |
| slides | 200 |
| asset bytes (per asset / total / count) | 16 MiB / 64 MiB / 512 |
| layout nodes | 100 000 |

### Inspection (`inspect`)

Reserved for source-to-rendered correspondence. Returns
`{ slides: [{ index, width, height, nodes: [{ id, tag, line, column, x, y, width, height, kind }] }] }`.
Geometry is in slide points.

## Worker protocol (`src/sdk/protocol.ts`)

Every message has `id: number`. The client owns request ids; the worker echoes them.

```ts
type WorkerRequest =
  | { type: "init"; id; wasmUrl?: string; debug?: boolean }
  | { type: "compile"; id; request: CompileRequest }
  | { type: "pptx"; id; request: CompileRequest }
  | { type: "preparePlayback"; id; revision: number; index: number; mode: LayerMode }
  | { type: "addAsset"; id; path: string; bytes: ArrayBuffer }   // transferred
  | { type: "removeAsset"; id; path: string }
  | { type: "clearAssets"; id }
  | { type: "addFont"; id; bytes: ArrayBuffer }                  // transferred
  | { type: "inspect"; id; request: CompileRequest }
  | { type: "debugTrap"; id }
  | { type: "debugHang"; id };

type WorkerResponse =
  | { type: "ready"; id; info: BuildInfo; fonts: FontInfo[]; initMs: number }
  | { type: "compiled"; id; response: CompileResponse; elapsedMs: number }
  | { type: "pptx"; id; bytes: ArrayBuffer; diagnostics: Diagnostic[] }   // transferred
  | { type: "inspected"; id; inspection: Inspection }
  | { type: "ok"; id; data?: unknown }
  | { type: "failure"; id; kind: "load" | "trap" | "rejected"; message: string; diagnostics?: Diagnostic[] };
```

## SDK (`src/sdk/client.ts`)

```ts
class PresentlibClient {
  constructor(opts?: { timeoutMs?: number; workerFactory?: () => Worker });
  ready(): Promise<{ info: BuildInfo; fonts: FontInfo[]; initMs: number }>;
  compile(req: CompileRequest): Promise<CompileOutcome>; // supersedes older in-flight compiles
  preparePlayback(revision: number, index: number, mode: LayerMode): Promise<PlaybackArtwork>;
  exportPptx(req: CompileRequest): Promise<{ bytes: Uint8Array; diagnostics: Diagnostic[] }>;
  addAsset(path: string, bytes: Uint8Array): Promise<void>;
  addFont(bytes: Uint8Array): Promise<FontInfo[]>;
  status: "loading" | "idle" | "compiling" | "recovering" | "failed";
  on(event: "status" | "crash", cb): () => void;
  dispose(): void;
}
type CompileOutcome =
  | { kind: "ok"; response: CompileResponse; elapsedMs: number; requestId: number }
  | { kind: "stale"; requestId: number }                    // a newer request replaced this one
  | { kind: "error"; response?: CompileResponse; diagnostics: Diagnostic[]; requestId: number };
```

Behaviour: terminate and recreate the worker on trap or timeout (default 10 s), replay registered
assets and fonts into the new worker, surface a synthetic `internal-panic` or `compile-timeout`
diagnostic. Initialisation failure leaves `status: "failed"` and every call rejects with a
`load`-kind error until `retry()` succeeds.

## Examples (`src/examples`)

```ts
interface ExampleProject { id: string; title: string; summary: string; category: string;
  entry: string; files: Record<string,string>; }
```

Every example compiles with `ok: true`, no error diagnostics, in WASM (verified by the Node WASM test).

## Fonts

Bundled, OFL/SIL-licensed, embedded in the WASM binary (no network fetch, no OS database).
Layout and SVG use the same `FontSystem`, so a family name always means the same face.

| CSS family request | Resolved to | PowerPoint substitute named in the file |
| --- | --- | --- |
| `Helvetica Neue`, `Helvetica`, `Arial`, `sans-serif`, unknown | Liberation Sans | the *requested* name is kept |
| `Calibri` | Carlito | `Calibri` |
| `Cambria` | Caladea | `Cambria` |
| `Times New Roman`, `Georgia`, `serif` | Liberation Serif | requested |
| `Menlo`, `Consolas`, `Courier New`, `monospace` | Liberation Mono | requested |

Differences between browser preview and PowerPoint are documented in `docs/playground.md`.

## Ownership (disjoint files)

| Area | Owner files |
| --- | --- |
| Rust core + wasm | `crates/**`, `docs/api-reference.md` (wasm section), `scripts/build-wasm.sh` |
| Fonts | `crates/presentlib-fonts/**` (assets + catalog) |
| SDK + worker | `playground/src/sdk/**`, `playground/src/worker/**`, `playground/tests/sdk/**` |
| Editor + metadata | `playground/src/editor/**`, `playground/scripts/gen-language-metadata.*`, `playground/src/editor/language.generated.json` |
| UI shell, preview, export, persistence | `playground/src/ui/**`, `playground/src/main.ts`, `playground/index.html`, `playground/src/styles/**` |
| Examples | `playground/src/examples/**` |
| Pages / CI / docs integration | `scripts/publish-*.sh`, `scripts/update-versions.py`, `scripts/test_update_versions.py`, `.github/workflows/**`, `docs-assets/landing/**`, `docs/playground.md` |
| E2E + perf + security | `playground/e2e/**`, `playground/playwright.config.ts`, `playground/bench/**`, `docs/playground-security.md` |

## Editor module (`src/editor`, consumed by `src/ui`)

```ts
interface EditorOptions { parent: HTMLElement; doc: string; language: "html" | "css";
  onChange(doc: string): void; onSave?(): void; readOnly?: boolean; }
interface EditorHandle { view: EditorView; getDoc(): string; setDoc(doc: string): void;
  setDiagnostics(diags: Diagnostic[], file: string): void;   // maps line/column to CodeMirror lint
  revealLine(line: number, column?: number): void; focus(): void;
  setTheme(mode: "light" | "dark"): void; destroy(): void; }
function createEditor(opts: EditorOptions): EditorHandle;
```

## Sanitiser and preview rendering (`src/ui/lib/sanitize-svg.ts`)

`sanitizeSvg(svg: string): { svg: string; removed: string[] }` is applied to every compiler SVG before it
reaches the DOM (allow-list of elements/attributes; no `script`, `foreignObject`, event handlers, `style`
url()/@import, external `href`; only `#fragment` and `data:image/(png|jpeg|webp|gif|svg+xml)` hrefs).

Why inline and not `<img>`: an SVG inside `<img>` cannot use the page's `@font-face`, so the preview would
not use the bundled fonts the layout engine measured with. Inline SVG can. Defence in depth is therefore:
allow-list sanitiser + a strict CSP meta tag on the page (`default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline';
img-src 'self' data: blob:; media-src blob:; font-src 'self'; worker-src 'self' blob:; connect-src 'self'; base-uri 'none'; form-action 'none'`;
`wasm-unsafe-eval` for WebAssembly) + the compiler never emitting scripts. Downloaded SVG files are the
sanitised markup; fonts are not embedded in them (documented).

## Fonts in the page

`scripts/build-web-fonts.py` (Rust fonts agent) converts the vendored TTFs to WOFF2 into
`playground/public/fonts/` and writes `playground/src/styles/fonts.generated.css` (`@font-face` for every
bundled family/weight/style, relative URLs). The compiler's SVG `font-family` is a stack whose first entry is
the bundled family that layout actually used, followed by the requested family and a generic, so the
preview text matches the measured layout exactly.

## Build outputs consumed by the app

`scripts/build-wasm.sh` writes `playground/src/wasm/pkg/` (wasm-bindgen `--target web` output, optimised)
and `playground/public/build-info.json` (`{version, commit, dirty, builtAt, wasmBytes, wasmGzipBytes}`).

## UI library modules (`src/ui/lib`, pure TS, unit-tested, no DOM beyond what is stated)

```ts
// sanitize-svg.ts  (DOMParser-free allow-list sanitiser; works in worker, node and browser)
sanitizeSvg(svg: string): { svg: string; removed: string[] };
svgToObjectUrl(svg: string): string;           // Blob URL of sanitised markup, type image/svg+xml

// project.ts
interface Project { name: string; entry: string; files: Record<string,string>; assets: Record<string,Uint8Array>;
  exampleId: string | null; updatedAt: number; }
// persistence.ts (IndexedDB, falls back to localStorage, falls back to memory; never throws)
saveProject(p: Project): Promise<void>; loadProject(): Promise<Project | null>; clearProject(): Promise<void>;
// share.ts  (explicit only; URL fragment `#p=<base64url(deflate(json))>`, max 8 KiB fragment)
encodeShare(p: Pick<Project,"entry"|"files">): { url: string; bytes: number; fits: boolean };
decodeShare(hash: string): Pick<Project,"entry"|"files"> | { error: string } | null;  // enforces size caps after inflate
// archive.ts  (.zip via fflate; used for project export/import)
exportProjectZip(p: Project): Uint8Array; importProjectZip(bytes: Uint8Array): Project | { error: string };
// download.ts
downloadBlob(name: string, data: Uint8Array | string, mime: string): void;
```

## Stable test IDs (`data-testid`) — UI shell must provide, e2e relies on

`app`, `compiler-status` (text: `Loading compiler` / `Ready` / `Compiling` / `Recovering` / `Failed`),
`compiler-version`, `editor` (CodeMirror root), `file-tab-<path>`, `preview` (current slide container),
`preview-stale` (visible only when showing a stale preview), `slide-label` (`1 / 3`), `prev-slide`, `next-slide`,
`thumb-<n>` (1-based), `zoom-in`, `zoom-out`, `zoom-fit`, `fullscreen` (the toolbar's Present button),
`toggle-boxes`, `problems-count`, `problems-list`, `problem-item`, `examples-button` (the project title in the
top bar), `examples-filter` (the filter field in the Examples dialog), `example-<id>`, `export-menu` (opens the
menu that holds the next eight), `export-pptx`, `export-svg`, `export-svg-all`, `export-source`, `export-zip`,
`import-file` (file input), `share`, `reset`, `theme-toggle`, `tab-editor`, `tab-preview` (mobile),
`experimental-notice`.
The page exposes `window.__presentlib = { ready: Promise, client: PresentlibClient }` for tests only
(crash injection: `client.debugTrap()`; timeout injection: `client.debugHang()`).
