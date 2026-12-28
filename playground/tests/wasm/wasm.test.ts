// End-to-end tests of the real WebAssembly package in Node (no browser, no worker).
//
// Needs playground/src/wasm/pkg, produced by scripts/build-wasm.sh. Without it the suite is skipped
// with a visible reason, and FAILS when CI is set. Run: `npx vitest run tests/wasm`.

import { beforeAll, describe, expect, it } from "vitest";
// @ts-ignore (the Playground keeps Node types out of its application surface)
import { readFileSync } from "node:fs";
// @ts-ignore (the Playground keeps Node types out of its application surface)
import { fileURLToPath } from "node:url";
import { defaultExampleId, examples } from "../../src/examples";
import type { CompileResponse, Diagnostic } from "../../src/sdk/types";
import {
  BUNDLED_FAMILIES,
  type LoadedWasm,
  type WasmCompiler,
  compile,
  deck,
  describeDiagnostics,
  describeWithWasm,
  entryText,
  errors,
  firstFontFamily,
  hasText,
  isZip,
  loadCompiler,
  newCompiler,
  pptxBytes,
  request,
  slidePaths,
  textRuns,
  thrownMessage,
  unzip,
} from "./helpers";

const MiB = 1024 * 1024;
const LONG = 120_000;

function example(id: string) {
  const found = examples.find((e) => e.id === id);
  if (!found) throw new Error(`example ${id} not found`);
  return found;
}

/** 1x1 opaque PNG. */
const TINY_PNG = Uint8Array.from(
  atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="),
  (c) => c.charCodeAt(0),
);

const SIMPLE_DECK = deck("<h1>Hello</h1><p>World of slides</p>");

describeWithWasm("presentlib-wasm (Node)", () => {
  let wasm: LoadedWasm;
  let compiler: WasmCompiler;

  beforeAll(async () => {
    wasm = await loadCompiler();
    compiler = wasm.compiler;
    console.info(`[wasm] init + first Compiler: ${wasm.initMs.toFixed(1)} ms`);
  }, LONG);

  it("preserves non-breaking spaces and decodes numeric references in SVG and PPTX", () => {
    const files = { "deck.html": deck("<p>&nbsp;2.4&#160;m &#169; &#xA9;&nbsp;</p>") };
    const response = compile(compiler, files, "deck.html");
    const expected = "\u00a02.4\u00a0m © ©\u00a0";
    expect(response.ok, describeDiagnostics(response.diagnostics)).toBe(true);
    expect(response.svgs[0]).toContain(expected);
    const zip = unzip(pptxBytes(compiler, files, "deck.html"));
    expect(textRuns(entryText(zip, slidePaths(zip)[0]!))).toContain(expected);
  });

  describe("(a) every example compiles", () => {
    for (const ex of examples) {
      it(`${ex.id}: ok, no errors, SVG with bundled fonts`, () => {
        const response = compile(compiler, ex.files, ex.entry);
        const detail = describeDiagnostics(response.diagnostics);
        expect(response.ok, detail).toBe(true);
        expect(errors(response), detail).toEqual([]);
        expect(response.svgs.length).toBeGreaterThanOrEqual(1);
        expect(response.slideCount).toBe(response.svgs.length);
        const withText = response.svgs.filter(hasText);
        expect(withText.length, "at least one slide has <text>/<tspan>").toBeGreaterThanOrEqual(1);
        for (const svg of withText) {
          const family = firstFontFamily(svg);
          expect(family, "text elements declare a font-family").not.toBeNull();
          expect(BUNDLED_FAMILIES as readonly string[], `first family ${family}`).toContain(family);
        }
      }, LONG);
    }
  });

  describe("(b) PPTX for every example", () => {
    for (const ex of examples) {
      it(`${ex.id}: valid package`, () => {
        const svgCount = compile(compiler, ex.files, ex.entry).svgs.length;
        const bytes = pptxBytes(compiler, ex.files, ex.entry);
        expect(isZip(bytes), "starts with PK").toBe(true);
        const zip = unzip(bytes);
        expect(zip["[Content_Types].xml"]).toBeDefined();
        expect(zip["ppt/presentation.xml"]).toBeDefined();
        const slides = slidePaths(zip);
        expect(slides.length).toBe(svgCount);
        const runs = slides.flatMap((s) => textRuns(entryText(zip, s)));
        expect(runs.length, "has <a:t> runs").toBeGreaterThan(0);
        if (ex.id === "charts") {
          expect(Object.keys(zip).some((n) => /^ppt\/charts\/chart\d+\.xml$/.test(n))).toBe(true);
          expect(slides.some((s) => entryText(zip, s).includes("graphicFrame"))).toBe(true);
        }
        if (ex.id === "tables") {
          expect(slides.some((s) => entryText(zip, s).includes("<a:tbl>"))).toBe(true);
        }
      }, LONG);
    }
  });

  describe("(c) legacy exports", () => {
    it("compile_to_svgs returns a JSON array of SVG strings", () => {
      const svgs = JSON.parse(wasm.mod.compile_to_svgs(SIMPLE_DECK, false)) as string[];
      expect(svgs.length).toBe(1);
      expect(svgs[0]).toContain("<svg");
      expect(hasText(svgs[0]!)).toBe(true);
    });

    it("compile_to_pptx returns a zip", () => {
      const bytes = wasm.mod.compile_to_pptx(SIMPLE_DECK);
      expect(isZip(bytes)).toBe(true);
      expect(unzip(bytes)["ppt/presentation.xml"]).toBeDefined();
    });

    it("lint_html returns JSON", () => {
      expect(Array.isArray(JSON.parse(wasm.mod.lint_html(SIMPLE_DECK)))).toBe(true);
    });
  });

  describe("(d) invalid HTML and recovery", () => {
    const BROKEN = "<!doctype html>\n<deck>\n<slide>\n<  oops\n</slide>\n</deck>\n";

    it("reports html-parse with a position, then recovers", () => {
      const bad = compile(compiler, { "deck.html": BROKEN });
      expect(bad.ok).toBe(false);
      expect(bad.svgs).toEqual([]);
      const parse = bad.diagnostics.find((d) => d.code === "html-parse");
      expect(parse, describeDiagnostics(bad.diagnostics)).toBeDefined();
      expect(parse!.severity).toBe("error");
      expect(parse!.line).toEqual(expect.any(Number));
      expect(parse!.column).toEqual(expect.any(Number));
      expect(parse!.line!).toBeGreaterThanOrEqual(1);
      expect(parse!.column!).toBeGreaterThanOrEqual(1);

      const good = compile(compiler, { "deck.html": SIMPLE_DECK });
      expect(good.ok, describeDiagnostics(good.diagnostics)).toBe(true);
    });

    it("stays ok across 30 repeated compiles, also when interleaved with failures", () => {
      for (let i = 0; i < 30; i += 1) {
        const r = compile(compiler, { "deck.html": deck(`<p>run ${i}</p>`) });
        expect(r.ok, `compile ${i}: ${describeDiagnostics(r.diagnostics)}`).toBe(true);
        if (i % 5 === 0) expect(compile(compiler, { "deck.html": BROKEN }).ok).toBe(false);
      }
    });
  });

  describe("(e) unsupported features", () => {
    const cases: [string, string][] = [
      ["<script>", deck("<p>x</p>") + "<script>var a = 1;</script>"],
      ["p-for", deck('<p p-for="i in [1,2,3]">item</p>')],
      ["{{x}}", deck("<p>value {{x}}</p>")],
    ];
    for (const [name, html] of cases) {
      it(`${name} yields an unsupported-* diagnostic`, () => {
        const r = compile(compiler, { "deck.html": html });
        const codes = r.diagnostics.map((d) => d.code);
        expect(
          codes.some((c) => c.startsWith("unsupported-")),
          describeDiagnostics(r.diagnostics),
        ).toBe(true);
      });
    }
  });

  describe("(f) missing files", () => {
    it("missing stylesheet reports missing-asset", () => {
      const html = `<!doctype html>\n<deck title="t">\n<link rel="stylesheet" href="nope.css" />\n<slide><p>x</p></slide>\n</deck>\n`;
      const r = compile(compiler, { "deck.html": html });
      expect(r.diagnostics.map((d) => d.code), describeDiagnostics(r.diagnostics)).toContain("missing-asset");
    });

    it("missing image reports missing-asset", () => {
      const r = compile(compiler, { "deck.html": deck('<img src="absent.png" width="40pt" height="40pt" />') });
      expect(r.diagnostics.map((d) => d.code), describeDiagnostics(r.diagnostics)).toContain("missing-asset");
    });
  });

  describe("(g) limits", () => {
    it("more than 2 MiB of source is limit-exceeded, not a trap", () => {
      const filler = "a".repeat(2 * MiB + 16);
      const r = compile(compiler, { "deck.html": `${deck("<p>x</p>")}<!-- ${filler} -->` });
      expect(r.ok).toBe(false);
      expect(r.diagnostics.map((d) => d.code)).toContain("limit-exceeded");
      expect(compile(compiler, { "deck.html": SIMPLE_DECK }).ok).toBe(true);
    }, LONG);
  });

  describe("(h) uploaded assets", () => {
    it("addAsset image is embedded as a data: URI", async () => {
      const c = await newCompiler();
      c.addAsset("logo.png", TINY_PNG);
      const r = compile(c, { "deck.html": deck('<img src="logo.png" width="48pt" height="48pt" />') });
      expect(r.ok, describeDiagnostics(r.diagnostics)).toBe(true);
      expect(r.svgs.join("\n")).toContain("data:image");
      expect(r.diagnostics.map((d) => d.code)).not.toContain("missing-asset");
      expect(c.removeAsset("logo.png")).toBe(true);
      c.clearAssets();
    });
  });

  it("keeps both corporate-template masters and their selected layouts in real WASM export", async () => {
    const compiler = await newCompiler();
    const template = new Uint8Array(readFileSync(fileURLToPath(
      new URL("../../../test-support/templates/fixture-rev1.potx", import.meta.url),
    )));
    compiler.addAsset("brand/fixture.potx", template);
    const files = {
      "sources/deck.html": `<deck template="../brand/fixture.potx" bind="auto" footers="template">
        <slide layout="Light/Title and Content"><h1>Light title</h1><p>Light content</p></slide>
        <slide layout="Dark/Title and Content"><h1 placeholder="title">Dark title</h1></slide>
      </deck>`,
    };

    const response = compile(compiler, files, "sources/deck.html");
    expect(response.ok, describeDiagnostics(response.diagnostics)).toBe(true);
    expect(response.svgs).toHaveLength(2);
    expect(response.svgs.join("\n")).toContain("Dark title");

    const zip = unzip(pptxBytes(compiler, files, "sources/deck.html"));
    expect(zip["ppt/slideMasters/slideMaster1.xml"]).toBeDefined();
    expect(zip["ppt/slideMasters/slideMaster2.xml"]).toBeDefined();
    expect(zip["ppt/theme/theme2.xml"]).toBeDefined();
    expect(entryText(zip, "ppt/slides/_rels/slide1.xml.rels")).toContain(
      "../slideLayouts/slideLayout2.xml",
    );
    expect(entryText(zip, "ppt/slides/_rels/slide2.xml.rels")).toContain(
      "../slideLayouts/slideLayout8.xml",
    );
    const darkSlide = entryText(zip, "ppt/slides/slide2.xml");
    expect(darkSlide).toContain('<p:ph type="title"');
    expect(darkSlide).toContain('<p:ph type="ftr" idx="11"');
    expect(darkSlide).toContain("<a:t>Dark title</a:t>");
  });

  describe("(i) fuzz corpus", () => {
    const style = (css: string, body = "<p>fuzz</p>") => deck(`<style>${css}</style>${body}`);
    const corpus: [string, string][] = [
      ["empty string", ""],
      ["only whitespace", " \n\t \r\n "],
      ["only text", "just some text, no markup"],
      ["1000-level nested divs", deck("<div>".repeat(1000) + "deep" + "</div>".repeat(1000))],
      ["1e9pt font-size", style("p { font-size: 1000000000pt; }")],
      ["negative width", style("p { width: -5pt; }")],
      ["calc(0/0)", style("p { width: calc(0/0); font-size: calc(0pt / 0); }")],
      ["emoji, RTL and CJK text", deck("<p>😀🎉 שלום עולם مرحبا بالعالم 你好，世界 こんにちは 안녕하세요</p>")],
      ["5000-char single word", deck(`<p>${"w".repeat(5000)}</p>`)],
      ["invalid data URI image", deck('<img src="data:image/png;base64,@@@not-base64@@@" />')],
      ["malformed svg", deck('<svg width="50pt" height="50pt"><circle cx="1" cy="1" r=></svg>')],
      ["empty chart", deck('<chart kind="column"></chart>')],
      ["ragged table", deck("<table><tr><td>1</td><td>2</td><td>3</td></tr><tr><td>1</td></tr><tr></tr></table>")],
      ["grid with 0 columns", deck('<grid columns="0"><p>a</p><p>b</p></grid>')],
      ["3000 sibling elements", deck("<p>x</p>".repeat(3000))],
    ];

    for (const [name, html] of corpus) {
      it(`${name}: returns parseable JSON and the compiler stays usable`, () => {
        let json = "";
        expect(() => {
          json = compiler.compile(request({ "deck.html": html }));
        }, "compile() must never throw").not.toThrow();
        const parsed = JSON.parse(json) as CompileResponse;
        expect(typeof parsed.ok).toBe("boolean");
        expect(Array.isArray(parsed.svgs)).toBe(true);
        expect(Array.isArray(parsed.diagnostics)).toBe(true);
        if (!parsed.ok) {
          expect(
            parsed.diagnostics.some((d: Diagnostic) => d.severity === "error"),
            "ok=false carries an error diagnostic",
          ).toBe(true);
        }
        const after = compile(compiler, { "deck.html": SIMPLE_DECK });
        expect(after.ok, describeDiagnostics(after.diagnostics)).toBe(true);
      }, LONG);
    }
  });

  describe("(j) memory", () => {
    it("100 welcome compiles grow linear memory by less than 64 MiB after warm-up", async () => {
      const welcome = example(defaultExampleId);
      const memory = wasm.exports.memory;
      if (!memory) {
        console.warn("[wasm] initSync did not return `memory`; skipping the growth assertion");
        return;
      }
      const c = await newCompiler();
      for (let i = 0; i < 10; i += 1) compile(c, welcome.files);
      const warm = memory.buffer.byteLength;
      for (let i = 0; i < 100; i += 1) {
        expect(compile(c, welcome.files).ok).toBe(true);
      }
      const end = memory.buffer.byteLength;
      console.info(
        `[wasm] memory after warm-up ${(warm / MiB).toFixed(1)} MiB, after 100 compiles ${(end / MiB).toFixed(1)} MiB, growth ${((end - warm) / MiB).toFixed(1)} MiB`,
      );
      expect(end - warm).toBeLessThan(64 * MiB);
    }, 300_000);
  });

  describe("(k) timings", () => {
    it("logs init and cold/warm compile times", async () => {
      console.info(`[wasm] init: ${wasm.initMs.toFixed(1)} ms`);
      for (const id of [defaultExampleId, "multi-slide-deck"]) {
        const ex = example(id);
        const c = await newCompiler();
        const t0 = performance.now();
        const cold = compile(c, ex.files, ex.entry);
        const coldMs = performance.now() - t0;
        const runs: number[] = [];
        for (let i = 0; i < 10; i += 1) {
          const s = performance.now();
          compile(c, ex.files, ex.entry);
          runs.push(performance.now() - s);
        }
        runs.sort((a, b) => a - b);
        console.info(
          `[wasm] ${id}: ${cold.slideCount} slides, cold ${coldMs.toFixed(1)} ms, warm median ${runs[5]!.toFixed(1)} ms, min ${runs[0]!.toFixed(1)} ms, reported total ${String(cold.timings.totalMs)} ms`,
        );
        expect(cold.ok).toBe(true);
      }
    }, LONG);
  });

  it("Compiler.version() and buildInfo() are consistent", () => {
    expect(typeof wasm.mod.Compiler.version()).toBe("string");
    const info = JSON.parse(wasm.mod.Compiler.buildInfo()) as Record<string, unknown>;
    expect(info.version).toBe(wasm.mod.Compiler.version());
  });

  it("compilePptx failure throws a string holding a JSON Diagnostic[]", () => {
    let thrown: unknown;
    try {
      compiler.compilePptx(request({ "deck.html": "<!doctype html>\n<deck>\n<slide>\n<  oops\n</slide></deck>" }));
    } catch (e) {
      thrown = e;
    }
    expect(thrown, "compilePptx should throw on invalid HTML").toBeDefined();
    const parsed = JSON.parse(thrownMessage(thrown)) as Diagnostic[];
    expect(Array.isArray(parsed)).toBe(true);
    expect(parsed.some((d) => d.code === "html-parse")).toBe(true);
  });
});
