// Parity between the WASM compiler and the native `presentlib` CLI baseline.
//
// For every example project: build the PPTX natively (`presentlib build deck.html -o out.pptx`) and
// through the WASM `Compiler.compilePptx`, then compare the two packages.
//
// ASSERTED:  slide count and the per-slide text content (all whitespace removed).
// REPORTED:  counts of <p:sp>, <p:pic>, <p:graphicFrame>, <p:cxnSp> per slide and the set of
//            <a:latin typeface> names. These are printed as a table but never fail the test: the
//            native binary measures text with the system's fonts while WASM uses the bundled ones, so
//            line wraps differ and a paragraph may be split into a different number of <a:t> runs or
//            shapes. Text is therefore compared as one whitespace-free string per slide, in order.
//
// Skipped (with a visible reason) when the WASM package or the baseline binary is missing; it fails
// when CI is set and the WASM package is missing. The baseline binary is the file named by the
// PL_BASELINE_BIN environment variable (for example PL_BASELINE_BIN=/tmp/pl-baseline/presentlib).

// @ts-ignore (no @types/node in this project)
import { spawnSync } from "node:child_process";
// @ts-ignore (no @types/node in this project)
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
// @ts-ignore (no @types/node in this project)
import { tmpdir } from "node:os";
// @ts-ignore (no @types/node in this project)
import { dirname, join } from "node:path";
import { afterAll, beforeAll, expect, it } from "vitest";
import { examples } from "../../src/examples";
import {
  type WasmCompiler,
  describeWithWasm,
  entryText,
  env,
  loadCompiler,
  pptxBytes,
  slidePaths,
  textRuns,
  unzip,
} from "./helpers";

const baseline = env.PL_BASELINE_BIN?.trim() ?? "";
const baselineMissing = !baseline
  ? "PL_BASELINE_BIN is not set (point it at a native presentlib binary, e.g. /tmp/pl-baseline/presentlib)"
  : existsSync(baseline)
    ? null
    : `native baseline binary not found at ${baseline}`;

const METRICS = [
  ["p:sp", /<p:sp[\s>]/g],
  ["p:pic", /<p:pic[\s>]/g],
  ["p:graphicFrame", /<p:graphicFrame[\s>]/g],
  ["p:cxnSp", /<p:cxnSp[\s>]/g],
] as const;

interface Row {
  example: string;
  slide: number | "all";
  metric: string;
  native: string | number;
  wasm: string | number;
}

const squash = (text: string): string => text.replace(/\s+/g, "");
const slideText = (xml: string): string => squash(textRuns(xml).join(""));
const count = (xml: string, re: RegExp): number => xml.match(re)?.length ?? 0;
const typefaces = (xml: string): string =>
  [...new Set([...xml.matchAll(/<a:latin\s[^>]*typeface="([^"]*)"/g)].map((m) => m[1] ?? ""))].sort().join(", ");

function nativePptx(id: string, files: Record<string, string>): Uint8Array {
  const dir = mkdtempSync(join(tmpdir(), `pl-parity-${id}-`));
  try {
    for (const [name, content] of Object.entries(files)) {
      const target = join(dir, name);
      mkdirSync(dirname(target), { recursive: true });
      writeFileSync(target, content, "utf8");
    }
    const run = spawnSync(baseline, ["build", "deck.html", "-o", "out.pptx"], { cwd: dir, encoding: "utf8" });
    if (run.status !== 0) {
      throw new Error(`native build of ${id} failed (status ${String(run.status)}): ${run.stderr || run.stdout}`);
    }
    return new Uint8Array(readFileSync(join(dir, "out.pptx")));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

describeWithWasm(
  "native vs WASM PPTX parity",
  () => {
    const rows: Row[] = [];
    let compiler: WasmCompiler;

    beforeAll(async () => {
      compiler = (await loadCompiler()).compiler;
    }, 120_000);

    afterAll(() => {
      if (rows.length === 0) {
        console.info("[parity] no differences between native and WASM output");
        return;
      }
      const header = ["example", "slide", "metric", "native", "wasm"];
      const body = rows.map((r) => [r.example, String(r.slide), r.metric, String(r.native), String(r.wasm)]);
      const widths = header.map((h, i) => Math.max(h.length, ...body.map((b) => (b[i] ?? "").length)));
      const line = (cells: string[]) => cells.map((c, i) => c.padEnd(widths[i] ?? 0)).join("  ");
      console.info(
        `[parity] differences (reported; only slide count and text fail the test)\n${[line(header), ...body.map(line)].join("\n")}`,
      );
    });

    for (const ex of examples) {
      it(`${ex.id}: same slides and text as the native compiler`, () => {
        const native = unzip(nativePptx(ex.id, ex.files));
        const wasm = unzip(pptxBytes(compiler, ex.files, ex.entry));
        const nativeSlides = slidePaths(native);
        const wasmSlides = slidePaths(wasm);

        if (nativeSlides.length !== wasmSlides.length) {
          rows.push({ example: ex.id, slide: "all", metric: "slide count", native: nativeSlides.length, wasm: wasmSlides.length });
        }
        const textMismatches: string[] = [];
        const shared = Math.min(nativeSlides.length, wasmSlides.length);
        for (let i = 0; i < shared; i += 1) {
          const nativeXml = entryText(native, nativeSlides[i]!);
          const wasmXml = entryText(wasm, wasmSlides[i]!);
          const nativeText = slideText(nativeXml);
          const wasmText = slideText(wasmXml);
          if (nativeText !== wasmText) {
            textMismatches.push(`slide ${i + 1}:\n  native: ${nativeText}\n  wasm:   ${wasmText}`);
            rows.push({ example: ex.id, slide: i + 1, metric: "text", native: `${nativeText.length} chars`, wasm: `${wasmText.length} chars` });
          }
          for (const [name, re] of METRICS) {
            const n = count(nativeXml, re);
            const w = count(wasmXml, re);
            if (n !== w) rows.push({ example: ex.id, slide: i + 1, metric: name, native: n, wasm: w });
          }
          const nativeFaces = typefaces(nativeXml);
          const wasmFaces = typefaces(wasmXml);
          if (nativeFaces !== wasmFaces) {
            rows.push({ example: ex.id, slide: i + 1, metric: "a:latin typeface", native: nativeFaces || "-", wasm: wasmFaces || "-" });
          }
        }

        expect(wasmSlides.length, "slide count").toBe(nativeSlides.length);
        expect(textMismatches.join("\n"), "per-slide text content").toBe("");
      }, 120_000);
    }
  },
  baselineMissing,
);
