import { PresentlibClient } from "../../playground/src/sdk/client.ts";
import { DeckBase } from "../presentlib-node/author.cjs";
export * from "../presentlib-node/author.cjs";

export class CompileError extends Error {
  constructor(diagnostics) {
    super(diagnostics.map(entry => entry.message).join("\n") || "Compilation failed");
    this.name = "CompileError";
    this.diagnostics = diagnostics;
  }
}

export class CompiledDeck {
  constructor(result) {
    this.slideCount = result.slideCount;
    this.diagnostics = result.diagnostics;
    this.layout = result.layout;
    this.svgs = result.svgs;
    this.pptx = result.pptx;
  }
  pptxBytes() {
    if (!this.pptx) throw new Error("Request pptx output before accessing bytes");
    return this.pptx.slice();
  }
  pptxBlob() {
    return new Blob([this.pptxBytes()], {
      type: "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    });
  }
  boxOf(id) {
    if (!this.layout) throw new Error("Request layout output before looking up geometry");
    for (const slide of this.layout.slides) {
      const node = slide.nodes.find(node => node.id === id);
      if (node) return node;
    }
  }
}

function sourceSnapshot(request) {
  const source = structuredClone(request);
  source.scriptMode ??= "disabled";
  if (!["isolated", "disabled"].includes(source.scriptMode)) throw new TypeError("Invalid scriptMode");
  return source;
}

// Asset location is trusted deployment configuration. Reject cross-origin configuration
// before any Worker is constructed or browser fetch can take place.
function localUrl(value) {
  if (value === undefined) return undefined;
  const url = new URL(value, globalThis.location.href);
  if (url.origin !== globalThis.location.origin || !["http:", "https:"].includes(url.protocol) ||
      url.username || url.password) {
    throw new TypeError("Expected a same-origin SDK resource");
  }
  return url.href;
}

export class BrowserCompiler {
  #client;
  constructor({ workerUrl, wasmUrl, timeoutMs } = {}) {
    const moduleUrl = localUrl(workerUrl);
    const binaryUrl = localUrl(wasmUrl);
    this.#client = new PresentlibClient({
      timeoutMs,
      wasmUrl: binaryUrl,
      workerFactory: moduleUrl ? () => new Worker(moduleUrl, { type: "module" }) : undefined,
    });
  }

  async ready() {
    const payload = await this.#client.ready();
    const sdk = payload.sdk;
    if (sdk?.engine !== __SDK_VERSION__ || sdk.schemaVersion !== 1 ||
        !["rich-document", "structured-chart-data", "pptx", "svg", "layout"]
          .every(name => sdk.capabilities.includes(name))) {
      this.dispose();
      throw new Error("Incompatible PresentLib worker or WASM. Deploy matching SDK assets.");
    }
    return payload;
  }

  async compile(request, { signal } = {}) {
    signal?.throwIfAborted();
    const snapshot = structuredClone(request);
    await this.ready();
    signal?.throwIfAborted();
    // Abandon only this result. Other work in the same worker remains valid.
    const job = this.#client.compileBinary(snapshot);
    const result = await new Promise((resolve, reject) => {
      const cancel = () => reject(signal.reason);
      signal?.addEventListener("abort", cancel, { once: true });
      job.then(resolve, reject).finally(() => signal?.removeEventListener("abort", cancel));
    });
    if (!result.ok) throw new CompileError(result.diagnostics);
    return new CompiledDeck(result);
  }

  async preview(request) {
    const snapshot = sourceSnapshot(request);
    await this.ready();
    return this.#client.compile(snapshot);
  }

  async exportPptx(request) {
    const snapshot = sourceSnapshot(request);
    await this.ready();
    return (await this.#client.exportPptx(snapshot)).bytes;
  }

  async addAsset(path, data) {
    const bytes = data instanceof Blob ? new Uint8Array(await data.arrayBuffer()) : new Uint8Array(data);
    await this.ready();
    await this.#client.addAsset(path, bytes);
  }

  async addFont(data) {
    const bytes = data instanceof Blob ? new Uint8Array(await data.arrayBuffer()) : new Uint8Array(data);
    await this.ready();
    return this.#client.addFont(bytes);
  }

  dispose() { this.#client.dispose(); }
}

export class Deck extends DeckBase {
  async compile({ compiler, signal, ...options } = {}) {
    const request = this.toRequest(options);
    const runtime = compiler ?? new BrowserCompiler();
    try {
      return await runtime.compile(request, { signal });
    } finally {
      if (!compiler) runtime.dispose();
    }
  }
}
