const { sdkInfo, compileAsync, compileRequest, buildDocument, exportProject, previewProject } = require("./loader.cjs");

class Container {
  constructor(children = []) {
    this.children = children;
  }

  add(element) {
    this.children.push(element);
    return element;
  }

  addTitle(id, text) {
    return this.add({kind: "h1", id, text});
  }

  addText(id, text, attrs = {}) {
    return this.add({kind: "p", id, text, attrs});
  }

  group(kind, id, attrs) {
    const group = this.add({kind, id, attrs, children: []});
    return new Container(group.children);
  }

  row(id, attrs = {}) { return this.group("row", id, attrs); }
  column(id, attrs = {}) { return this.group("column", id, attrs); }
  grid(id, attrs = {}) { return this.group("grid", id, attrs); }
}

class Slide extends Container {
  constructor(slide) {
    super(slide.children);
    this.spec = slide;
  }
}

class Presentation {
  constructor(title) {
    this.document = { version: 1, title, slides: [] };
  }

  addSlide(slide) {
    if (typeof slide === "string") {
      const authored = {id:slide, children:[]};
      this.document.slides.push(authored);
      return new Slide(authored);
    }
    this.document.slides.push(slide);
    return slide;
  }

  compile(options = {}) {
    return compile({ ...options, version: 1, input: {type:"document", document:this.document} });
  }

  pptxBytes() {
    return buildDocument(JSON.stringify(this.document));
  }
}

/** Serialize transport only. Rust owns validation and all diagnostics. */
async function compile(request) {
  return JSON.parse(await compileAsync(JSON.stringify(request)));
}

module.exports = { Container, Slide, capabilities: () => JSON.parse(sdkInfo()), compile, compileRequest, Presentation, buildDocument, exportProject, previewProject };

const { compileBinary } = require("./loader.cjs");
const author = require("./author.cjs");
const { writeFile, rename, unlink } = require("node:fs/promises");
const { pipeline } = require("node:stream/promises");
const { randomUUID } = require("node:crypto");

class CompileError extends Error {
  constructor(code, message, diagnostics = [], cause) {
    super(message, { cause });
    this.name = "CompileError";
    this.code = code;
    this.diagnostics = diagnostics;
  }
}

class CompiledDeck {
  constructor(metadata, pptx) {
    this.slideCount = metadata.slideCount;
    this.diagnostics = metadata.diagnostics;
    this.layout = metadata.layout;
    this.svgs = metadata.svgs;
    this.pptx = pptx ?? undefined;
  }

  boxOf(id) {
    if (!this.layout) throw new CompileError("missing-output", "Request layout output");
    for (const slide of this.layout.slides) {
      const box = slide.nodes.find(node => node.id === id);
      if (box) return box;
    }
    return undefined;
  }

  pptxBytes() {
    if (!this.pptx) throw new CompileError("missing-output", "Request pptx output");
    return this.pptx;
  }

  async savePptx(path) {
    const bytes = this.pptxBytes();
    if (typeof path !== "string" || !path) throw new TypeError("Expected a file path");
    const temp = path + "." + randomUUID() + ".tmp";
    try {
      await writeFile(temp, bytes, { flag: "wx" });
      await rename(temp, path);
    } catch (error) {
      if (error.code !== "EEXIST") await unlink(temp).catch(() => {});
      throw error;
    }
  }

  async writePptx(stream) {
    await pipeline([this.pptxBytes()], stream);
  }
}

const { types } = require("node:util");

// Check counts and asset types before portable conversion allocates copies.
function checkAssets(input) {
  if (types.isProxy(input)) throw new TypeError("Expected plain data");
  const property = Object.getOwnPropertyDescriptor(input, "assets");
  if (!property) return;
  if (!("value" in property)) throw new TypeError("Expected asset data");
  const assets = property.value;
  if (assets === undefined) return;
  if (types.isProxy(assets)) throw new TypeError("Expected a plain asset map");
  const keys = Reflect.ownKeys(assets);
  if (keys.length > 64) throw new CompileError("limit-exceeded", "Too many assets");
  let pathBytes = 0;
  for (const key of keys) {
    if (typeof key !== "string" || (pathBytes += Buffer.byteLength(key)) > 2097152) {
      throw new CompileError("limit-exceeded", "Invalid asset path budget");
    }
    const bytes = Object.getOwnPropertyDescriptor(assets, key).value;
    if (types.isProxy(bytes) ||
        !(types.isUint8Array(bytes) || types.isArrayBuffer(bytes)) ||
        ![ArrayBuffer.prototype, Uint8Array.prototype, Buffer.prototype].includes(Object.getPrototypeOf(bytes)) ||
        ["byteLength", "buffer", "byteOffset", "constructor"].some(name => Object.hasOwn(bytes, name))) {
      throw new TypeError("Expected unmodified binary data");
    }
    if (types.isUint8Array(bytes) && types.isSharedArrayBuffer(bytes.buffer)) {
      throw new TypeError("Shared memory is unsupported");
    }
  }
}

function snapshot({ request, assets }) {
  const json = JSON.stringify(request);
  const paths = Object.keys(assets);
  if (Buffer.byteLength(json) > 12 * 1024 * 1024 || paths.length > 64) {
    throw new CompileError("limit-exceeded", "Request exceeds transport limit");
  }
  let total = 0;
  const buffers = paths.map(path => {
    const bytes = assets[path];
    total += bytes.byteLength;
    if (total > 64 * 1024 * 1024) throw new CompileError("limit-exceeded", "Asset limit exceeded");
    return Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  });
  const size = total + Buffer.byteLength(json) + paths.reduce((sum, path) => sum + Buffer.byteLength(path), 0);
  return { json, paths, buffers, size };
}

async function run({ json, paths, buffers }) {
  let report;
  let metadata;
  try {
    report = await compileBinary(json, paths, buffers);
    metadata = JSON.parse(report.metadata);
  } catch (cause) {
    throw new CompileError("infrastructure", cause.message, [], cause);
  }
  if (!metadata.ok) {
    const diagnostics = metadata.diagnostics;
    const code = diagnostics.some(d => d.code === "unsupported-capability")
      ? "unsupported-capability" : "validation";
    throw new CompileError(code, diagnostics.map(d => d.message).join("\n"), diagnostics);
  }
  return new CompiledDeck(metadata, report.pptx);
}

function signalOf(options) {
  if (types.isProxy(options)) throw new TypeError("Expected plain options");
  const descriptor = Object.getOwnPropertyDescriptor(options, "signal");
  if (descriptor && (!("value" in descriptor) ||
      (descriptor.value !== undefined && !(descriptor.value instanceof AbortSignal)))) {
    throw new TypeError("Expected AbortSignal");
  }
  return descriptor?.value;
}

// Per-instance admission. Running libuv jobs retain their slot after abandonment.
class Compiler {
  #queue = [];
  #running = 0;
  #closed = false;
  #concurrency;
  #capacity;
  #bytes = 0;

  constructor({ concurrency = 2, maxQueued = 4 } = {}) {
    if (!Number.isInteger(concurrency) || concurrency < 1 || concurrency > 4 ||
        !Number.isInteger(maxQueued) || maxQueued < 0 || maxQueued > 16) {
      throw new RangeError("Expected concurrency 1..4 and maxQueued 0..16");
    }
    this.#concurrency = concurrency;
    this.#capacity = concurrency + maxQueued;
  }

  async compile(deck, options = {}) {
    return this.#submit(() => {
      checkAssets(options);
      const authorOptions = {};
      for (const key of Reflect.ownKeys(options)) {
        if (key === "signal") continue;
        if (!["assets", "outputs", "require", "strict"].includes(key)) {
          throw new TypeError("Unknown compile option");
        }
        const property = Object.getOwnPropertyDescriptor(options, key);
        if (!("value" in property)) throw new TypeError("Expected plain options");
        authorOptions[key] = property.value;
      }
      return author.DeckBase.prototype.toBinaryRequest.call(deck, authorOptions);
    }, signalOf(options));
  }

  async compileRequest(request, options = {}) {
    return this.#submit(() => {
      checkAssets(request);
      return author.binaryRequest(request);
    }, signalOf(options));
  }

  async #submit(prepare, signal) {
    if (this.#closed) throw new CompileError("closed", "Compiler closed");
    if (signal?.aborted) throw new CompileError("aborted", "Cancelled before admission");
    if (this.#running + this.#queue.length >= this.#capacity) {
      throw new CompileError("busy", "Compile queue full");
    }
    const input = snapshot(prepare());
    if (this.#closed) throw new CompileError("closed", "Compiler closed");
    if (signal?.aborted) throw new CompileError("aborted", "Cancelled during snapshot");
    if (this.#bytes + input.size > 64 * 1024 * 1024 ||
        this.#running + this.#queue.length >= this.#capacity) {
      throw new CompileError("busy", "Compiler capacity exhausted");
    }
    return new Promise((resolve, reject) => {
      const job = { input, resolve, reject, signal };
      job.abort = () => {
        const index = this.#queue.indexOf(job);
        if (index >= 0) {
          this.#queue.splice(index, 1);
          this.#bytes -= input.size;
        }
        reject(new CompileError("aborted", index >= 0 ? "Queued job cancelled" : "Native result abandoned"));
      };
      signal?.addEventListener("abort", job.abort, { once: true });
      this.#bytes += input.size;
      this.#queue.push(job);
      this.#drain();
    });
  }

  #drain() {
    while (this.#running < this.#concurrency && this.#queue.length) {
      const job = this.#queue.shift();
      this.#running++;
      const complete = (settle, value) => {
        job.signal?.removeEventListener("abort", job.abort);
        this.#running--;
        this.#bytes -= job.input.size;
        this.#drain();
        settle(value);
      };
      run(job.input).then(
        result => complete(job.resolve, result),
        error => complete(job.reject, error),
      );
    }
  }

  close() {
    this.#closed = true;
    for (const job of this.#queue.splice(0)) {
      this.#bytes -= job.input.size;
      job.signal?.removeEventListener("abort", job.abort);
      job.reject(new CompileError("closed", "Compiler closed"));
    }
  }
}

const compiler = new Compiler();
class Deck extends author.DeckBase {
  compile(options) { return compiler.compile(this, options); }
}

function compileDeck(request, options) {
  return compiler.compileRequest(request, options);
}

Object.assign(module.exports, author, { Deck, Compiler, CompileError, CompiledDeck, compileDeck });
