// Shared helpers for the Node WASM tests. They load the real wasm-bindgen package that
// scripts/build-wasm.sh writes to src/wasm/pkg and expose a small typed surface over it.
//
// The package is imported through a computed file URL so these tests type-check (and the suite
// skips cleanly) when the package has not been built yet.

// @ts-ignore (no @types/node in this project)
import { existsSync, readFileSync } from "node:fs";
// @ts-ignore (no @types/node in this project)
import { dirname, resolve } from "node:path";
// @ts-ignore (no @types/node in this project)
import { fileURLToPath, pathToFileURL } from "node:url";
import { describe, it } from "vitest";
import { unzipSync } from "fflate";
import type { CompileResponse, Diagnostic } from "../../src/sdk/types";

/** `process.env` without @types/node. */
export const env: Record<string, string | undefined> = (
  globalThis as unknown as { process: { env: Record<string, string | undefined> } }
).process.env;

const HERE = dirname(fileURLToPath(import.meta.url));
export const PLAYGROUND_DIR = resolve(HERE, "../..");
export const PKG_DIR = resolve(PLAYGROUND_DIR, "src/wasm/pkg");
const GLUE_JS = resolve(PKG_DIR, "presentlib_wasm.js");
const WASM_BG = resolve(PKG_DIR, "presentlib_wasm_bg.wasm");

export const pkgExists = existsSync(GLUE_JS) && existsSync(WASM_BG);
export const isCi = Boolean(env.CI) && env.CI !== "0" && env.CI !== "false";
export const SKIP_REASON = "playground/src/wasm/pkg is missing; run scripts/build-wasm.sh to build it";

export const BUNDLED_FAMILIES = [
  "Liberation Sans",
  "Liberation Serif",
  "Liberation Mono",
  "Carlito",
  "Caladea",
] as const;

/** Minimal typing of the generated package; only what the tests use. */
export interface WasmCompiler {
  setFiles(filesJson: string): string;
  addAsset(path: string, bytes: Uint8Array): void;
  removeAsset(path: string): boolean;
  clearAssets(): void;
  addFont(bytes: Uint8Array): string;
  fonts(): string;
  compile(requestJson: string): string;
  compilePptx(requestJson: string): Uint8Array;
  inspect(requestJson: string): string;
  free?(): void;
}

export interface WasmModule {
  Compiler: {
    new (): WasmCompiler;
    version(): string;
    buildInfo(): string;
  };
  compile_to_svgs(html: string, showBoxes: boolean): string;
  compile_to_pptx(html: string): Uint8Array;
  lint_html(html: string): string;
  initSync(input: { module: BufferSource }): { memory?: WebAssembly.Memory } & Record<string, unknown>;
}

export interface LoadedWasm {
  mod: WasmModule;
  /** The raw wasm exports returned by initSync (has `memory` when wasm-bindgen exposes it). */
  exports: { memory?: WebAssembly.Memory } & Record<string, unknown>;
  compiler: WasmCompiler;
  /** Milliseconds spent in initSync plus constructing the first Compiler. */
  initMs: number;
}

let cached: Promise<LoadedWasm> | null = null;

/** Loads and initialises the package once per test file and returns a fresh `Compiler`. */
export async function loadCompiler(): Promise<LoadedWasm> {
  if (!pkgExists) throw new Error(`${SKIP_REASON} (looked in ${PKG_DIR})`);
  cached ??= (async () => {
    const mod = (await import(/* @vite-ignore */ pathToFileURL(GLUE_JS).href)) as WasmModule;
    const start = performance.now();
    const exports = mod.initSync({ module: readFileSync(WASM_BG) });
    const compiler = new mod.Compiler();
    return { mod, exports, compiler, initMs: performance.now() - start };
  })();
  const loaded = await cached;
  return loaded;
}

/** A new Compiler on the already initialised module (isolated asset store). */
export async function newCompiler(): Promise<WasmCompiler> {
  const { mod } = await loadCompiler();
  return new mod.Compiler();
}

export function request(files: Record<string, string>, entry = "deck.html", showBoxes = false): string {
  return JSON.stringify({ entry, files, showBoxes });
}

export function compile(
  compiler: WasmCompiler,
  files: Record<string, string>,
  entry = "deck.html",
): CompileResponse {
  return JSON.parse(compiler.compile(request(files, entry))) as CompileResponse;
}

/** Wraps slide bodies in a minimal deck. */
export function deck(...slides: string[]): string {
  const body = slides.map((s) => `<slide>${s}</slide>`).join("\n");
  return `<!doctype html>\n<deck title="t" size="16:9">\n${body}\n</deck>\n`;
}

export function errors(response: CompileResponse): Diagnostic[] {
  return response.diagnostics.filter((d) => d.severity === "error");
}

export function describeDiagnostics(diagnostics: Diagnostic[]): string {
  return diagnostics
    .map((d) => `${d.severity} ${d.code} ${d.file ?? "?"}:${d.line ?? "?"}:${d.column ?? "?"} ${d.message}`)
    .join("\n");
}

/** Error thrown by `compilePptx`: the contract says a string holding a JSON Diagnostic[]. */
export function thrownMessage(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}

export function pptxBytes(compiler: WasmCompiler, files: Record<string, string>, entry = "deck.html"): Uint8Array {
  try {
    return compiler.compilePptx(request(files, entry));
  } catch (e) {
    throw new Error(`compilePptx failed: ${thrownMessage(e)}`, { cause: e });
  }
}

// --- zip helpers ------------------------------------------------------------------------------

export type Unzipped = Record<string, Uint8Array>;

export function unzip(bytes: Uint8Array): Unzipped {
  return unzipSync(bytes);
}

export function entryText(zip: Unzipped, name: string): string {
  const data = zip[name];
  if (!data) throw new Error(`zip has no entry ${name}`);
  return new TextDecoder().decode(data);
}

const SLIDE_PATH = /^ppt\/slides\/slide(\d+)\.xml$/;

/** Slide part names ordered by slide number. */
export function slidePaths(zip: Unzipped): string[] {
  return Object.keys(zip)
    .filter((name) => SLIDE_PATH.test(name))
    .sort((a, b) => Number(SLIDE_PATH.exec(a)![1]) - Number(SLIDE_PATH.exec(b)![1]));
}

/** Raw `<a:t>` run contents of a slide part, in document order, entities decoded. */
export function textRuns(xml: string): string[] {
  const runs: string[] = [];
  for (const m of xml.matchAll(/<a:t(?:\s[^>]*)?>([\s\S]*?)<\/a:t>/g)) runs.push(decodeXml(m[1] ?? ""));
  return runs;
}

export function decodeXml(text: string): string {
  return text
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&#x([0-9a-fA-F]+);/g, (_, h: string) => String.fromCodePoint(parseInt(h, 16)))
    .replace(/&#(\d+);/g, (_, d: string) => String.fromCodePoint(parseInt(d, 10)))
    .replace(/&amp;/g, "&");
}

export function isZip(bytes: Uint8Array): boolean {
  return bytes.length > 4 && bytes[0] === 0x50 && bytes[1] === 0x4b;
}

// --- SVG helpers ------------------------------------------------------------------------------

/** First family of the first `font-family` that applies at or before the first text element. */
export function firstFontFamily(svg: string): string | null {
  const textAt = svg.search(/<text[\s>]/);
  if (textAt < 0) return null;
  const tag = /^<text[^>]*>/.exec(svg.slice(textAt))?.[0] ?? "";
  const scoped = /font-family\s*[=:]\s*(?:"([^"]*)"|'([^']*)'|([^;>"]+))/.exec(tag);
  const anywhere = scoped ?? /font-family\s*[=:]\s*(?:"([^"]*)"|'([^']*)'|([^;>"]+))/.exec(svg);
  const raw = anywhere?.[1] ?? anywhere?.[2] ?? anywhere?.[3];
  if (!raw) return null;
  const first = raw.split(",")[0] ?? "";
  return first.replace(/&quot;|&apos;|["']/g, "").trim();
}

export function hasText(svg: string): boolean {
  return /<text[\s>]/.test(svg) || /<tspan[\s>]/.test(svg);
}

// --- suite wrapper ----------------------------------------------------------------------------

/**
 * `describe` that skips with a visible reason when the package (or an extra prerequisite) is
 * missing, and FAILS when CI is set and the package is missing. `extraSkipReason` is for optional
 * prerequisites (the native baseline binary) which only ever skip.
 */
export function describeWithWasm(name: string, fn: () => void, extraSkipReason: string | null = null): void {
  if (!pkgExists && isCi) {
    describe(name, () => {
      it("wasm package is present (required because CI is set)", () => {
        throw new Error(`${SKIP_REASON}. CI=${String(env.CI)} forbids skipping the WASM tests.`);
      });
    });
    return;
  }
  const reason = !pkgExists ? SKIP_REASON : extraSkipReason;
  if (reason) console.warn(`[wasm tests] skipping "${name}": ${reason}`);
  describe.skipIf(Boolean(reason))(reason ? `${name} [SKIPPED: ${reason}]` : name, fn);
}
