# Presentlib Browser SDK & Worker

This directory contains the browser SDK and Web Worker client for compiling HTML and CSS slide decks into rendered SVGs and PowerPoint (`.pptx`) presentations via WebAssembly.

The SDK is designed to be **pure TypeScript without DOM dependencies**, enabling clean reuse in web applications, automated preview pipelines, and test environments.

---

## Architecture

```text
┌──────────────────────────────────────────────┐
│           Application / UI Shell             │
│    (Editor, Preview, Exporters, Panels)      │
└──────────────────────┬───────────────────────┘
                       │ (Imports from src/sdk)
┌──────────────────────▼───────────────────────┐
│              PresentlibClient                │
│  - Monotonic request IDs                     │
│  - Supersedes stale in-flight compiles       │
│  - Configurable timeouts (default 10s)       │
│  - Self-healing crash & trap recovery        │
│  - In-memory registry for asset/font replay  │
└──────────────────────┬───────────────────────┘
                       │ postMessage (Transferable ArrayBuffers)
┌──────────────────────▼───────────────────────┐
│               Web Worker                     │
│  - Loads presentlib_wasm.js + .wasm binary   │
│  - Owns single stateful Compiler instance    │
│  - Reuses bundled fonts across compiles      │
│  - Measures init and compilation timings     │
│  - Traps mapped to typed failure diagnostics │
└──────────────────────────────────────────────┘
```

---

## Public API

The only public entry point for consumers is `src/sdk/index.ts`.

### Exports

- **Client**: `PresentlibClient`, `PresentlibClientOptions`, `StatusListener`, `CrashListener`
- **Utility**: `debounce`, `DebouncedFunction`
- **Diagnostics**: `fileDiagnostics`, `sortDiagnostics`
- **Types**: `CompileRequest`, `CompileResponse`, `CompileOutcome`, `Diagnostic`, `Severity`, `BuildInfo`, `FontInfo`, `Inspection`, `CompilerStatus`, `WorkerRequest`, `WorkerResponse`

---

## Quick Start

```ts
import { PresentlibClient, debounce, sortDiagnostics } from "./sdk/index.js";

// 1. Instantiate the client
const client = new PresentlibClient({
  timeoutMs: 10_000, // 10s timeout per compile
});

// 2. Monitor status & crash events
client.on("status", (status) => {
  console.log("Compiler status:", status); // "loading" | "idle" | "compiling" | "recovering" | "failed"
});

client.on("crash", ({ reason, count }) => {
  console.warn(`Worker crashed (${reason}), recovery count: ${count}`);
});

// 3. Wait for compiler and bundled fonts to load
const { info, fonts } = await client.ready();
console.log(`Ready: presentlib v${info.version}, bundled fonts: ${fonts.length}`);

// 4. Compile a slide deck
const outcome = await client.compile({
  entry: "deck.html",
  files: {
    "deck.html": `
      <div class="slide">
        <h1>Hello World</h1>
        <p>Compiled entirely in WebAssembly</p>
      </div>
    `,
  },
});

if (outcome.kind === "ok") {
  console.log(`Compiled ${outcome.response.slideCount} slides in ${outcome.elapsedMs}ms`);
  const svgs = outcome.response.svgs; // array of slide SVG strings
} else if (outcome.kind === "error") {
  console.error("Compilation error:", outcome.diagnostics);
}
```

---

## Key Features & Behaviors

Set `scriptMode: "isolated"` on a compile, inspect, or export request to use
the sandboxed QuickJS worker. This is also the default for existing requests.
Use `scriptMode: "disabled"` to skip script expansion and get the static
compiler's diagnostics for scripted input. Neither mode changes the direct
WebAssembly API.

### 1. In-Flight Compile Superseding (`kind: "stale"`)
When `compile()` is called while a previous compile request is still running in the worker, the earlier request is superseded immediately and its promise resolves with `{ kind: "stale", requestId: id }`. Only the latest compilation result resolves with `{ kind: "ok" }`.

### 2. Timeouts & WebAssembly Trap Recovery
- **Timeout**: If compilation takes longer than `timeoutMs` (default 10 seconds), the client terminates the worker, increments its crash count, and resolves the compile promise with a synthetic `{ severity: "error", code: "compile-timeout" }` diagnostic.
- **Trap**: If the WebAssembly runtime traps (e.g. unreachable, memory out of bounds), the worker reports `{ kind: "trap" }`, is terminated, and the compile promise resolves with `{ severity: "error", code: "internal-panic" }`.
- **Automatic Self-Healing**: After a timeout or trap, the client transitions status to `"recovering"`, spawns a fresh worker, initializes WebAssembly, and replays all registered binary assets and custom fonts before returning to `"idle"`.

### 3. Binary Asset & Font Registry
Images and fonts can be registered dynamically. The SDK makes an internal copy before transferring buffers to the worker, ensuring they can be replayed automatically if the worker crashes and restarts:

```ts
// Register an image asset
const imageBytes = new Uint8Array([...]);
await client.addAsset("images/logo.png", imageBytes);

// Register a custom user font
const fontBytes = new Uint8Array([...]);
const fontInfos = await client.addFont(fontBytes);
```

Custom font recovery retains at most 64 registrations and 64 MiB of font bytes per client. Consecutive registrations of identical bytes reuse the previous result.

### 4. PowerPoint (.pptx) Export
```ts
const { bytes, diagnostics } = await client.exportPptx({
  entry: "deck.html",
  files: { "deck.html": "..." },
});
// `bytes` is a Uint8Array containing the binary PowerPoint file
```

### 5. Layout Inspection
Inspect source-to-rendered correspondence and slide point geometry:
```ts
const inspection = await client.inspect({
  entry: "deck.html",
  files: { "deck.html": "..." },
});
for (const slide of inspection.slides) {
  console.log(`Slide ${slide.index} size: ${slide.width}x${slide.height}`);
}
```

### 6. Debounced Compilation Helper
`src/sdk/debounce.ts` provides a trailing debounce with `.cancel()` and `.flush()` methods:
```ts
import { debounce } from "./sdk/index.js";

const triggerCompile = debounce(async (code: string) => {
  const outcome = await client.compile({
    entry: "deck.html",
    files: { "deck.html": code },
  });
  if (outcome.kind === "ok") {
    renderPreview(outcome.response.svgs);
  }
}, 250);

// Call on editor input
editor.onDidChange((text) => triggerCompile(text));

// Flush on save (Ctrl+S) or cancel on unmount
triggerCompile.flush();
```

---

## Embedding in Another Application

To use this SDK in another application or bundler setup:

1. Provide an injectable `workerFactory` if custom worker instantiation or bundling is required:
   ```ts
   const client = new PresentlibClient({
     workerFactory: () => new Worker(
       new URL("./worker/worker.ts", import.meta.url),
       { type: "module" }
     ),
     wasmUrl: "/wasm/presentlib_wasm_bg.wasm",
   });
   ```
2. The SDK has **zero DOM references** and can run in any modern JavaScript / TypeScript environment supporting Web Workers and WebAssembly.
