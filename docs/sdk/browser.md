# PresentLib in browsers

The ESM package includes the portable Deck factories and builds the same compiler client, module worker and isolated template worker as the Playground. The WASM engine embeds its default fonts. It needs no CDN. Importing the module or building a Deck during SSR does not construct a worker.

```ts
import { BrowserCompiler, Deck, h1 } from "@presentlib/browser";

const deck = new Deck("Report");
deck.addSlide("report").add(h1("Regional sales", { id: "heading" }));
const compiler = new BrowserCompiler();
try {
  const { sdk, initMs } = await compiler.ready();
  console.log(sdk.capabilities, initMs);
  const report = await deck.compile({ compiler, outputs: ["svg", "layout", "pptx"] });
  console.log(report.boxOf("heading"));
  const link = document.createElement("a");
  link.href = URL.createObjectURL(report.pptxBlob());
  link.download = "report.pptx";
  link.textContent = "Save report";
  document.body.append(link);
  // Revoke the Blob URL when removing the link.
} finally {
  compiler.dispose();
}
```

## Deployment

Serve the package as one directory on the application origin, over HTTP on localhost or HTTPS. A plain module can import the deployed index.js directly. The default compiler worker uses a URL relative to index.js. For a bundler, copy the installed runtime/ and assets/ directories together under a public SDK directory. Pass an explicit workerUrl such as new URL("sdk/runtime/worker.js", document.baseURI) so the compiler resolves the glue, isolated worker and both WASM modules under the same subpath. Pass an absolute wasmUrl to override the main compiler binary. Worker and WASM overrides must be same-origin HTTP(S) URLs without credentials. Keep deployment configuration under application control. Serving WASM as application/wasm enables streaming. Deploy SDK and worker resources together. A successful ready() checks the SDK version, schema and required feature set.

Allow same-origin module scripts, workers and fetches, WebAssembly compilation via script-src 'wasm-unsafe-eval', and img-src blob: for previews. Do not inline untrusted SVG into the DOM. Use an image URL and revoke it when replacing the preview. The example copies the SDK ESM alongside the runtime and resolves its bare import with an import map. This avoids Vite emitting an extra worker entry in production. Both consumers share one compiler WASM per package. Current Chromium with import maps, module workers, structuredClone, WebAssembly and AbortSignal.throwIfAborted is the tested target. Cross-origin resources and file:// deployments are outside this configuration.

## Ownership and limits

Deck.compile creates and disposes one compiler by default. Supply a long-lived compiler to reuse WASM initialization. Calling dispose() terminates the worker and rejects pending jobs. Jobs use snapshots. Aborting a signal abandons the result while the running compiler remains busy. The default 10-second timeout restarts a stalled compiler and invalidates other queued jobs. The shared client replays registered assets and fonts during recovery. Initialization failure requires a new compiler. Explicitly limit pending submissions in your application. The worker transfers owned PPTX bytes after decoding the WASM JSON result. pptxBytes() returns a copy. pptxBlob() supports local downloads. CompileError carries structured diagnostics on validation failures.

For Deck.compile, provide a virtual asset map such as { assets: { "logo.png": new Uint8Array(await file.arrayBuffer()) } }. Versioned requests use a fresh context with bundled fonts and per-request assets. Use compiler.compile(request) for static source or document JSON. Requests cannot read local paths or execute scripts. The separate source session methods addAsset(path, file), addFont(blob), preview({ entry, files }) and exportPptx({ entry, files }) share the worker registry. New previews supersede older ones with kind "stale". Source session scriptMode defaults to "disabled". Explicit "isolated" runs template code in a nested QuickJS WASI worker with memory-backed files and a deadline. This requires the packaged second worker and its WASM module.

## Build and test from the checkout

Build the release WASM and script assets with scripts/build-wasm.sh and install pinned Playground dependencies with npm ci --prefix playground. Then run:

```sh
node crates/presentlib-browser/stage.mjs
cd examples/typescript/browser-app
npm install --ignore-scripts
npx playwright install chromium
PRESENTLIB_PLAIN_TEST=1 npm run build
PRESENTLIB_PLAIN_TEST=1 npm test
```

The stage command produces the browser tarball under crates/presentlib-browser/dist. The example imports only that local tarball at runtime. A Vite production build under /reports/ exercises file upload, native chart generation, diagnostics, SVG image preview and download. The plain test additionally serves the original ESM from the same archive. Set CHROME_CHANNEL=chrome to run against installed Chrome. PRESENTLIB_PLAYGROUND_TOOLS=1 reuses Playwright, Vite preview and fflate from an existing Playground install when testing the app without dev dependencies. For a clean run with only the browser package installed offline, run node offline.mjs from the example directory after staging the SDK and installing the Playground dependencies and Chromium. Keep the generated public/sdk and dist directories out of source control.

## Browser qualification and measurements

The production example and Node consumer share the regionalSales component in sales.js. It takes the SDK factories and a set of revenue records and produces a native chart and table. The Node example requires the matching staged native package. Run node node-report.mjs with sales.js beside it in a clean Node consumer to write sales-report.pptx. The Vite app also accepts a user-selected logo and checks the downloaded presentation for the logo, native table, heading, chart and workbook. The optional comparison page requests only PPTX for both libraries and omits the extra table, upload, preview and layout on both sides.

One Windows x64 Chrome run on the local preview server produced the following raw observations. These figures include browser automation overhead and machine load. They measure a single one-slide task, with a fresh browser context per tool and three consecutive exports within that context. Startup includes navigation to a ready button. Export time includes file download and reading the local bytes. Payload counts loaded JS and WASM files once, gzip-compressed separately from disk. It excludes HTML, ZIP output, test-only skew fixtures and lazy script resources.

| Library | Start ms | Three exports ms | PPTX bytes | JS + WASM bytes | gzip bytes |
| --- | ---: | --- | ---: | ---: | ---: |
| PresentLib 0.12.0 | 112.04 | 177.35, 72.26, 68.45 | 9,512 | 11,348,688 | 4,248,145 |
| PptxGenJS 4.0.1 | 74.01 | 97.76, 73.68, 72.87 | 67,617 | 461,471 | 158,541 |

The compiler WASM dominates the initial payload. No second compiler or Node binary is required. The additional isolated template WASM costs 1,089,890 bytes before compression and loads on demand. PptxGenJS has the smaller download and faster startup in this run. Reuse a compiler across interactive exports. These few samples cannot establish a general latency ranking.

To repeat, pass PRESENTLIB_COMPARE as the absolute installed pptxgenjs 4.0.1 directory when running offline.mjs. With the staged archive, set PRESENTLIB_CORPUS to the generated request directory and PRESENTLIB_REPORTS to the Playground browser JSON output directory. Playwright compares success, diagnostics, layout, SVG, PPTX entry names and every decompressed entry except timestamp-bearing docProps/core.xml. The installed worker passed 65 comparisons locally. The smoke test also requests intentionally absent assets, tests a version-skewed worker handshake, validates invalid asset paths and capability restrictions, checks isolated script execution and DOM denial, and stalls an actual worker to exercise timeout, restart and asset replay. The MIME fallback warning in the missing-WASM test comes from intentionally requesting a missing binary. Browser comparisons use the available local WASM assets. Rebuild from the release source before qualifying a staged release.
