import { pathToFileURL } from "node:url";
import { readFile, readdir } from "node:fs/promises";
import { join, resolve } from "node:path";
import { createRequire } from "node:module";
import { performance } from "node:perf_hooks";
import assert from "node:assert/strict";
const local = createRequire(import.meta.url);
const tools = process.env.PRESENTLIB_PLAYGROUND_TOOLS
  ? createRequire(new URL("../../../playground/package.json", import.meta.url))
  : local;
const { chromium } = tools("@playwright/test");
const { unzipSync, strFromU8 } = tools("fflate");
const { preview } = await import(pathToFileURL(tools.resolve("vite/package.json").replace("package.json", "dist/node/index.js")));
const server = await preview({ preview: { host: "127.0.0.1", port: 4187, strictPort: true } });
let browser;
try {
  browser = await chromium.launch({ channel: process.env.CHROME_CHANNEL });
  const page = await browser.newPage();
  page.setDefaultTimeout(30000);
  const uncaught = [];
  page.on("pageerror", error => uncaught.push(error.message));
  page.on("console", message => console.log(message.text().slice(0, 250)));

  await page.route("**/*", route => route.request().url().startsWith("http://127.0.0.1:4187/") || route.request().url().startsWith("blob:")
    ? route.continue() : route.abort());
  const start = performance.now();
  await page.goto("http://127.0.0.1:4187/reports/");
  const status = page.locator("output");
  await page.waitForFunction(() => !document.querySelector("output").textContent.includes("..."));
  assert.equal(await status.textContent(), "Ready");
  console.log("Cold page + compiler (ms)", performance.now() - start);
  await page.locator('input[type="file"]').setInputFiles({
    name: "logo.png", mimeType: "image/png",
    buffer: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=", "base64"),
  });
  const warm = performance.now();
  await page.locator("button").evaluate(el => el.click());
  await page.waitForFunction(() => !document.querySelector("button").disabled);
  assert.equal(await page.locator("img").isVisible(), true, await status.textContent());
  await page.locator("img").evaluate(image => image.decode());
  const bytes = Buffer.from(await page.locator("a").evaluate(async a => {
    const blob = await (await fetch(a.href)).blob();
    if (!blob.type.endsWith("presentationml.presentation")) throw new Error("Invalid download type");
    return Array.from(new Uint8Array(await blob.arrayBuffer()));
  }));
  const zip = unzipSync(bytes);
  assert(Object.keys(zip).some(path => path.startsWith("ppt/media/")));
  assert.match(strFromU8(zip["ppt/slides/slide1.xml"]), /<a:tbl>/);
  assert.match(strFromU8(zip["ppt/slides/slide1.xml"]), /Regional sales/);
  assert.match(strFromU8(zip["ppt/charts/chart1.xml"]), /Paris, France/);
  assert(Object.keys(zip).some(path => path.endsWith(".xlsx")));
  console.log("Warm generation + download (ms)", performance.now() - warm, "bytes", bytes.length);
  // A second consumer imports the installed, unbundled ESM directly. Use the package's
  // default module-relative worker locator here, independent of the Vite adapter.
  if (process.env.PRESENTLIB_PLAIN_TEST) {
    await page.evaluate(async () => {
      const { BrowserCompiler, Deck, text } = await import("./sdk/index.js");
      const compiler = new BrowserCompiler();
      const deck = new Deck("Concurrent");
      deck.addSlide("one").add(text("Offline worker"));
      const check = (value, message) => { if (!value) throw new Error(message); };
      try {
        await compiler.ready();
        const [one, two] = await Promise.all([
          deck.compile({ compiler, outputs: ["layout"] }),
          deck.compile({ compiler, outputs: ["pptx"] }),
        ]);
        check(one.layout.slides.length === 1 && two.pptx[0] === 80, "Concurrent output mixup");
        const signal = AbortSignal.abort();
        const aborted = await deck.compile({ compiler, signal }).catch(error => error);
        check(aborted.name === "AbortError", "Aborted job completed");
        const request = deck.toRequest();
        request.require = ["filesystem"];
        const rejected = await compiler.compile(request).catch(error => error);
        check(rejected.name === "CompileError", "Unexpected host capability");
        const invalidPaths = ["../logo.png", "https://example.org/logo.png", "C:/private/logo.png"];
        for (const path of invalidPaths) {
          const rejectedAsset = await compiler.addAsset(path, new Uint8Array([0])).catch(error => error);
          check(rejectedAsset instanceof Error, "Non-virtual asset accepted: " + path);
        }
        const source = { entry: "deck.html", files: { "deck.html": "<deck><slide><h1>Offline</h1></slide></deck>" } };
        const [older, newer] = await Promise.all([compiler.preview(source), compiler.preview(source)]);
        check(older.kind === "stale" && newer.kind === "ok", "Preview ordering failed");
        check((await compiler.exportPptx(source))[0] === 80, "Source export failed");
        const template = {
          entry: "deck.html",
          files: { "deck.html": "<deck><script>const title = 'Worker-only';</script><slide><h1>{{ title }}</h1></slide></deck>" },
        };
        const expansion = await compiler.preview({ ...template, scriptMode: "isolated" });
        check(expansion.response?.svgs[0]?.includes("Worker-only"), JSON.stringify(expansion.diagnostics));
        const staticPreview = await compiler.preview(template);
        check(!staticPreview.response?.svgs[0]?.includes("Worker-only"), "Script executed under static policy");
        const hostile = { ...template, files: { "deck.html": "<deck><script>document.title = 'No';</script><slide/></deck>" } };
        const policy = await compiler.preview({ ...hostile, scriptMode: "isolated" });
        check(policy.kind === "error" || policy.response?.ok === false, "Unexpected DOM access");
      } finally {
        compiler.dispose();
      }
      // Instrument only the worker name to enable the real worker's deadline test hook.
      // All requests still use the production compiler, protocol and session registry.
      const WorkerClass = window.Worker;
      let worker;
      window.Worker = class extends WorkerClass {
        constructor(url, options) {
          super(url, { ...options, name: "presentlib-debug" });
          worker = this;
        }
      };
      const recovering = new BrowserCompiler({ timeoutMs: 5000 });
      try {
        await recovering.ready();
        const bytes = await (await fetch(document.querySelector("a").href)).blob();
        await recovering.addAsset("template.pptx", bytes);
        const assetSource = { entry: "deck.html", files: {
          "deck.html": '<deck template="template.pptx"><slide><h1>Replay</h1></slide></deck>',
        } };
        check((await recovering.exportPptx(assetSource))[0] === 80, "Template registration failed");
        worker.postMessage({ type: "debugHang", id: -1 });
        const expired = await deck.compile({ compiler: recovering }).catch(error => error);
        check(expired instanceof Error && expired.message.includes("timed out"), "Deadline missed");
        await recovering.ready();
        check((await recovering.exportPptx(assetSource))[0] === 80, "Asset replay failed");
      } finally {
        window.Worker = WorkerClass;
        recovering.dispose();
      }
      const failure = await compiler.ready().catch(error => error);
      check(failure instanceof Error, "Use after disposal");
      for (const options of [{ workerUrl: "https://example.org/sdk.js" }, { wasmUrl: "file:///tmp/compiler.wasm" }]) {
        let blocked = false;
        try { new BrowserCompiler(options).dispose(); } catch (error) { blocked = error instanceof TypeError; }
        check(blocked, "Unsafe deployment URL accepted");
      }
      const skewed = new BrowserCompiler({ workerUrl: "./sdk/runtime/skewed.js" });
      const skew = await skewed.ready().catch(error => error);
      check(skew.message?.includes("Incompatible"), "Worker version skew accepted");
      for (const options of [{ workerUrl: "./missing.js" }, { wasmUrl: "./missing.wasm" }, { timeoutMs: 1 }]) {
        const invalid = new BrowserCompiler(options);
        try {
          check(await invalid.ready().catch(error => error) instanceof Error, "Missing asset accepted");
        } finally {
          invalid.dispose();
        }
      }
    });
    console.log("Standalone module and lifecycle checks passed");
  }
  if (process.env.PRESENTLIB_COMPARE) {
    const { readFileSync } = local("node:fs");
    const { gzipSync } = local("node:zlib");
    for (const name of ["presentlib", "pptxgenjs"]) {
      const tab = await browser.newPage();
      tab.on("pageerror", e => console.error(e.message));
      const files = new Set();
      tab.on("response", response => files.add(response.url()));
      await tab.route("**/*", route => route.request().url().startsWith("http://127.0.0.1:4187/")
        ? route.continue() : route.abort());
      const start = performance.now();
      await tab.goto("http://127.0.0.1:4187/reports/compare.html?" + name);
      await tab.waitForFunction(() => !document.querySelector("button").disabled);
      const coldMs = performance.now() - start;
      const warmMs = [];
      let size;
      for (let i = 0; i < 3; i++) {
        const tick = performance.now();
        const event = tab.waitForEvent("download");
        await tab.locator("button").evaluate(button => button.click());
        const data = readFileSync(await (await event).path());
        warmMs.push(performance.now() - tick);
        size = data.length;
        const parts = unzipSync(data);
        assert.match(strFromU8(parts["ppt/slides/slide1.xml"]), /Regional sales/);
        assert.match(Object.keys(parts).filter(p=>p.startsWith("ppt/charts/chart") && p.endsWith(".xml")).map(p=>strFromU8(parts[p])).join(""), /Paris, France/);
        assert(Object.keys(parts).some(path => path.endsWith(".xlsx")));
      }
      const payload = [...files].filter(url => /[.](js|wasm)$/.test(url))
        .map(url => readFileSync("dist/" + url.split("/reports/")[1]));
      console.log(JSON.stringify({ name, coldMs, warmMs, size,
        raw: payload.reduce((total, file) => total + file.length, 0),
        gzip: payload.reduce((total, file) => total + gzipSync(file).length, 0) }));
      await tab.close();
    }
  }
  assert.deepEqual(uncaught, []);
  if (process.env.PRESENTLIB_CORPUS) {
    const directory = resolve(process.env.PRESENTLIB_CORPUS);
    const reports = resolve(process.env.PRESENTLIB_REPORTS);
    const names = (await readdir(directory)).filter(file => file.endsWith(".json")).sort();
    await page.evaluate(async () => {
      const { BrowserCompiler } = await import("./sdk/index.js");
      window.corpusCompiler = new BrowserCompiler();
      await window.corpusCompiler.ready();
    });
    for (const file of names) {
      const request = JSON.parse(await readFile(join(directory, file), "utf8"));
      const expected = JSON.parse(await readFile(join(reports, file), "utf8"));
      const actual = await page.evaluate(async input => {
        try {
          const result = await window.corpusCompiler.compile(input);
          return {
            ok: true, diagnostics: result.diagnostics, slideCount: result.slideCount,
            layout: result.layout, svgs: result.svgs,
            pptx: result.pptx && Array.from(result.pptx),
          };
        } catch (error) {
          if (error.name !== "CompileError") throw error;
          return { ok: false, diagnostics: error.diagnostics };
        }
      }, request);
      assert.equal(actual.ok, expected.ok, file);
      assert.deepEqual(actual.diagnostics, expected.diagnostics, file);
      if (expected.ok) {
        assert.equal(actual.slideCount, expected.slideCount, file);
        assert.deepEqual(actual.layout ?? null, expected.layout ?? null, file);
        assert.deepEqual(actual.svgs ?? null, expected.svgs ?? null, file);
        if (expected.pptxBase64) {
          const expectedParts = unzipSync(Buffer.from(expected.pptxBase64, "base64"));
          const parts = unzipSync(Uint8Array.from(actual.pptx));
          assert.deepEqual(Object.keys(parts).sort(), Object.keys(expectedParts).sort(), file);
          for (const path of Object.keys(expectedParts)) {
            if (path !== "docProps/core.xml") assert.deepEqual(parts[path], expectedParts[path], file + " " + path);
          }
        }
      }
    }
    await page.evaluate(() => window.corpusCompiler.dispose());
    console.log(names.length, "installed browser requests matched Playground worker");
  }
} finally {
  await browser?.close();
  await server.close();
}
