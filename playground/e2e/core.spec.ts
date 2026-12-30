import { expect, test } from "@playwright/test";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { strFromU8, unzipSync } from "fflate";
import type { PresentlibClient } from "../src/sdk/client";
import { deck, editorText, exportVia, inspectPptx, isZip, loadExample, openApp, readDownload, setSource, slideCount, waitReady } from "./helpers";

test.describe("loading", () => {
  test("loads the real WASM compiler and renders the welcome deck", async ({ page }) => {
    const consoleErrors: string[] = [];
    page.on("console", (m) => m.type() === "error" && consoleErrors.push(m.text()));
    page.on("pageerror", (e) => consoleErrors.push(String(e)));

    await openApp(page);
    await expect(page.getByTestId("compiler-version")).toContainText(/presentlib \d+\.\d+\.\d+/);
    expect(await slideCount(page)).toBe(3);
    await expect(page.getByTestId("thumb-3")).toBeVisible();
    await expect(page.getByTestId("experimental-notice")).toBeVisible();
    expect(consoleErrors).toEqual([]);
  });

  test("exposes the compiler through the test hook only with a worker that answers", async ({ page }) => {
    await openApp(page);
    const info = await page.evaluate(async () => {
      const hook = (window as unknown as { __presentlib: { ready: Promise<{ info: { version: string } }> } }).__presentlib;
      return (await hook.ready).info.version;
    });
    expect(info).toMatch(/^\d+\.\d+\.\d+/);
  });

  test("compiler-status reports Ready, never Failed, on a healthy load", async ({ page }) => {
    await openApp(page);
    await expect(page.getByTestId("compiler-status")).not.toContainText("Failed");
  });
});

test.describe("editing", () => {
  test("editing source updates the preview from the real compiler", async ({ page }) => {
    await openApp(page);
    await setSource(page, deck(["<h1>Alpha</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("Alpha");
    await expect.poll(() => slideCount(page)).toBe(1);

    await setSource(page, deck(["<h1>Alpha</h1>", "<h1>Bravo</h1>", "<h1>Charlie</h1>", "<h1>Delta</h1>"]));
    await expect.poll(() => slideCount(page)).toBe(4);
  });

  test("bold text renders with a bold weight in the preview SVG", async ({ page }) => {
    await openApp(page);
    await setSource(page, deck(["<p>plain words</p><p><b>bold words</b></p>"]));
    const runs = page.getByTestId("preview").locator("text:not(:has(*)), tspan:not(:has(*))");
    await expect(runs.filter({ hasText: /\bbold\b/ })).toHaveCSS("font-weight", "700");
    await expect(runs.filter({ hasText: /\bplain\b/ })).toHaveCSS("font-weight", "400");
  });

  test("slide navigation by buttons, thumbnails and keyboard", async ({ page }) => {
    await openApp(page);
    expect((await page.getByTestId("slide-label").innerText()).trim()).toBe("1 / 3");
    await page.getByTestId("next-slide").click();
    await expect(page.getByTestId("slide-label")).toHaveText("2 / 3");
    await page.getByTestId("thumb-3").click();
    await expect(page.getByTestId("slide-label")).toHaveText("3 / 3");
    await page.getByTestId("prev-slide").click();
    await expect(page.getByTestId("slide-label")).toHaveText("2 / 3");
    await page.keyboard.press("Alt+ArrowRight");
    await expect(page.getByTestId("slide-label")).toHaveText("3 / 3");
    await page.keyboard.press("Alt+ArrowLeft");
    await expect(page.getByTestId("slide-label")).toHaveText("2 / 3");
  });

  test("rapid edits settle on the final source with no stale overwrite", async ({ page }) => {
    await openApp(page);
    await setSource(page, deck(["<h1>start</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("start");
    await page.keyboard.press("ControlOrMeta+A");
    for (let i = 1; i <= 25; i++) {
      await page.keyboard.insertText(deck([`<h1>edit ${i}</h1>`]));
      await page.keyboard.press("ControlOrMeta+A");
    }
    await expect(page.getByTestId("preview")).toContainText("edit 25");
    await page.waitForTimeout(800);
    await expect(page.getByTestId("preview")).toContainText("edit 25");
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
  });

  test("zoom controls and bounding-box overlay do not break the preview", async ({ page }) => {
    await openApp(page);
    await page.getByTestId("zoom-in").click();
    await page.getByTestId("zoom-out").click();
    await page.getByTestId("zoom-fit").click();
    await page.getByTestId("toggle-boxes").click();
    await expect(page.getByTestId("preview").locator("svg").first()).toBeVisible();
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
  });

  test("zooming keeps the current slide SVG mounted", async ({ page }) => {
    await openApp(page);
    const preview = page.getByTestId("preview");
    const svg = await preview.locator(".slide-svg-wrapper > svg").elementHandle();
    await page.getByTestId("zoom-in").click();
    expect(await svg.evaluate(node => node.isConnected)).toBe(true);
    await page.getByTestId("next-slide").click();
    await expect(page.getByTestId("slide-label")).toHaveText("2 / 3");
    expect(await svg.evaluate(node => node.isConnected)).toBe(false);
  });

  test("fit zoom preserves a square slide after a resize", async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 850 });
    await openApp(page);
    await setSource(page, '<deck size="400x400"><slide><p>Square preview</p></slide></deck>');
    const preview = page.getByTestId("preview");
    await expect(preview).toContainText("Square preview");
    await page.getByTestId("zoom-fit").click();
    const widthBefore = await preview.evaluate(node => parseFloat(node.style.width));

    await page.setViewportSize({ width: 1000, height: 650 });
    await expect.poll(() => preview.evaluate((node, initialWidth) => {
      const width = parseFloat(node.style.width);
      return width > 0 && width < initialWidth && width === parseFloat(node.style.height);
    }, widthBefore)).toBe(true);
  });
});

test.describe("diagnostics and recovery", () => {
  test("invalid source shows a located problem, keeps the last good preview, then recovers", async ({ page }) => {
    await openApp(page);
    await setSource(page, deck(["<h1>good deck</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("good deck");

    await setSource(page, "<deck><slide><  h1>broken</h1></slide></deck>");
    await expect(page.getByTestId("preview-stale")).toBeVisible();
    await expect(page.getByTestId("preview")).toContainText("good deck");
    await expect(page.getByTestId("problems-count")).toContainText(/[1-9]/);
    await page.getByTestId("problems-count").click();
    await expect(page.getByTestId("problem-item").first()).toBeVisible();
    await expect(page.getByTestId("problem-item").first()).toContainText(/expected tag name/i);

    await setSource(page, deck(["<h1>recovered</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("recovered");
    await expect(page.getByTestId("preview-stale")).toBeHidden();
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
  });

  test("deck scripts have no browser document", async ({ page }) => {
    await openApp(page);
    await setSource(page, deck(["<h1>scripted</h1><script>document.title = 'x'</script>"]));
    await page.getByTestId("problems-count").click();
    await expect(page.getByTestId("problem-item").first()).toContainText(/script/i);
  });

  test("runs project modules and uploaded CSV and JSON in the script worker", async ({ page }) => {
    await openApp(page);
    const folder = new URL("../../examples/guide/05-data-driven-decks/modules/", import.meta.url);
    const read = (path: string) => readFileSync(new URL(path, folder), "utf8");
    const request = {
      entry: "deck.html",
      scriptMode: "isolated" as const,
      files: {
        "deck.html": read("deck.html"),
        "scripts/summary.js": read("scripts/summary.js"),
        "scripts/visits.js": read("scripts/visits.js"),
      },
    };
    const result = await page.evaluate(async ({ request, csv, metadata }) => {
      const { client } = (window as unknown as { __presentlib: { client: PresentlibClient } }).__presentlib;
      await client.addAsset("data/visits.csv", new TextEncoder().encode(csv));
      await client.addAsset("data/metadata.json", new TextEncoder().encode(metadata));
      const outcome = await client.compile(request);
      const pptx = outcome.kind === "ok" ? (await client.exportPptx(request)).bytes : [];
      const disabled = await client.compile({ ...request, scriptMode: "disabled" });
      return { outcome, disabled, pptx: Array.from(pptx) };
    }, { request, csv: read("data/visits.csv"), metadata: read("data/metadata.json") });
    expect(result.outcome.kind).toBe("ok");
    if (result.outcome.kind === "ok") {
      expect(result.outcome.response.svgs[0]).toContain("2180");
    }
    expect(inspectPptx(Uint8Array.from(result.pptx)).texts.join(" ")).toContain("2180");
    expect(result.disabled.kind).toBe("ok");
    if (result.disabled.kind === "ok") {
      expect(result.disabled.response.ok).toBe(false);
      expect(result.disabled.response.diagnostics.some(diagnostic => diagnostic.code === "unsupported-script")).toBe(true);
    }
  });

  test("matches the native CLI for a scripted project", async ({ page }) => {
    const cli = process.env.PRESENTLIB_PARITY_CLI;
    test.skip(!cli, "Set PRESENTLIB_PARITY_CLI to the native CLI built from this revision");
    const source = `<deck>
      <style>.branch { background: var(--branch-fill); }</style>
      <script type="module" namespace="library" src="scripts/summary.js"></script>
      <script>const branches = () => Object.fromEntries(moduleExports.library.visits.map(row => [row.branch, row.visits]));</script>
      <component name="branch-card"><shape class="branch" type="rect" width="240pt" height="42pt"
        p-style-vars="{{ { '--branch-fill': active ? '#186C83' : '#9C4422' } }}">{{ label }}</shape></component>
      <slide name="Overview"><h1>{{ moduleExports.library.default }}</h1></slide>
      <slide name="Detail" p-if="moduleExports.library.total > 2000">
        <h1>Branch details</h1>
        <column><branch-card p-for="(visits, branch) in branches()" label="{{ branch }}"
          bind:active="{{ visits > 1000 }}" /></column>
      </slide>
      <slide name="Skipped" p-if="moduleExports.library.total &lt; 1"><h1>Skipped</h1></slide>
    </deck>`;
    const folder = new URL("../../examples/guide/05-data-driven-decks/modules/", import.meta.url);
    const scripts = Object.fromEntries(["scripts/summary.js", "scripts/visits.js"].map(path =>
      [path, readFileSync(new URL(path, folder), "utf8")]));
    const assets = Object.fromEntries(["data/visits.csv", "data/metadata.json"].map(path =>
      [path, readFileSync(new URL(path, folder), "utf8")]));
    const request = { entry: "deck.html", scriptMode: "isolated" as const, files: { "deck.html": source, ...scripts } };
    const root = mkdtempSync(join(tmpdir(), "presentlib-parity-"));
    const pptxStructure = (bytes: Uint8Array) => {
      const zip = unzipSync(bytes);
      return Object.keys(zip).filter(path => /^ppt\/slides\/slide\d+\.xml$/.test(path)).sort().map(path => {
        const xml = strFromU8(zip[path]!);
        return {
          texts: [...xml.matchAll(/<a:t>([^<]*)<\/a:t>/g)].map(match => match[1]),
          shapes: [...xml.matchAll(/<p:sp>/g)].length,
          fills: [...xml.matchAll(/<a:solidFill><a:srgbClr val="([A-Fa-f0-9]{6})"/g)].map(match => match[1]?.toUpperCase()),
        };
      });
    };
    try {
      for (const [path, text] of Object.entries({ ...request.files, ...assets })) {
        const dest = join(root, path);
        const parent = dirname(dest);
        mkdirSync(parent, { recursive: true });
        writeFileSync(dest, text);
      }
      const output = join(root, "deck.pptx");
      execFileSync(cli!, ["build", join(root, request.entry), "-o", output], { cwd: root, timeout: 20_000 });
      const native = pptxStructure(readFileSync(output));
      expect(native).toHaveLength(2);
      expect(native[0]!.texts).toContain("Library visits by branch");
      expect(native[1]!.texts).toContain("Branch details");
      expect(native[1]!.texts).toEqual(expect.arrayContaining(["Central", "Riverside"]));
      expect(native[1]!.fills).toEqual(expect.arrayContaining(["186C83", "9C4422"]));

      await openApp(page);
      const browser = await page.evaluate(async ({ request, assets }) => {
        const { client } = (window as unknown as { __presentlib: { client: PresentlibClient } }).__presentlib;
        for (const [path, text] of Object.entries(assets)) {
          await client.addAsset(path, new TextEncoder().encode(text));
        }
        const compiled = await client.compile(request);
        if (compiled.kind !== "ok" || !compiled.response.ok) throw new Error(JSON.stringify(compiled));
        return Array.from((await client.exportPptx(request)).bytes);
      }, { request, assets });
      expect(pptxStructure(Uint8Array.from(browser))).toEqual(native);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  test("recovers after a deck script exceeds its time limit", async ({ page }) => {
    await openApp(page);
    await setSource(page, "<deck><script>while (true) {}</script><slide><h1>Busy</h1></slide></deck>");
    await expect(page.getByTestId("preview-stale")).toBeVisible();
    await page.getByTestId("problems-count").click();
    await expect(page.getByTestId("problem-item").first()).toContainText(/time budget/);
    await setSource(page, "<deck><script>const label = 'Worker recovered';</script><slide><h1>{{ label }}</h1></slide></deck>");
    await expect(page.getByTestId("preview")).toContainText("Worker recovered");
  });

  test("a deck that produces an SVG never injects a script into the page", async ({ page }) => {
    await openApp(page);
    await page.evaluate(() => {
      (window as unknown as { __pwned?: boolean }).__pwned = false;
    });
    await setSource(
      page,
      deck([`<h1>x</h1><svg onload="window.__pwned=true"><script>window.__pwned=true</script></svg><img src="https://example.invalid/x.png" onerror="window.__pwned=true">`]),
    );
    await page.waitForTimeout(1200);
    expect(await page.evaluate(() => (window as unknown as { __pwned?: boolean }).__pwned)).toBe(false);
    expect(await page.getByTestId("preview").locator("script, foreignObject, [onload], [onerror]").count()).toBe(0);
  });
});

test.describe("worker crash and timeout", () => {
  // CI builds two compiler variants. `debug` has Compiler.debugTrap() (feature `debug-hooks`) and is
  // used to crash the real module; `release` is what gets published and must not have it.
  const releaseVariant = process.env.PLAYGROUND_VARIANT === "release";

  test("the release build has no way to trap the compiler, even with ?debug", async ({ page }) => {
    test.skip(!releaseVariant, "only meaningful for the release variant");
    await openApp(page, "?debug");
    const info = await (await page.request.get("./build-info.json")).json();
    expect(info.features).toEqual([]);
    await page.evaluate(() => (window as unknown as { __presentlib: { client: { debugTrap(): Promise<void> } } }).__presentlib.client.debugTrap());
    await page.waitForTimeout(800);
    await expect(page.locator(".toast", { hasText: "Compiler restarted" })).toHaveCount(0);
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
    await setSource(page, deck(["<h1>still alive</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("still alive");
  });

  test("a real wasm trap restarts the worker and the next compile succeeds", async ({ page }) => {
    test.skip(releaseVariant, "needs the debug-hooks build");
    await openApp(page, "?debug");
    await page.evaluate(() => (window as unknown as { __presentlib: { client: { debugTrap(): Promise<void> } } }).__presentlib.client.debugTrap());
    await expect(page.locator(".toast", { hasText: "Compiler restarted" })).toBeVisible({ timeout: 30_000 });
    await expect(page.getByTestId("compiler-status")).toContainText("Ready", { timeout: 30_000 });
    await setSource(page, deck(["<h1>after trap</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("after trap");
  });

  test("a hung worker is terminated after the timeout and compilation resumes", async ({ page }) => {
    test.setTimeout(90_000);
    await openApp(page, "?debug");
    await page.evaluate(() => (window as unknown as { __presentlib: { client: { debugHang(): Promise<void> } } }).__presentlib.client.debugHang());
    await setSource(page, deck(["<h1>after hang</h1>"]));
    await expect(page.locator(".toast", { hasText: "Compiler restarted" })).toBeVisible({ timeout: 40_000 });
    await expect(page.getByTestId("compiler-status")).toContainText("Ready", { timeout: 30_000 });
    await expect(page.getByTestId("preview")).toContainText("after hang", { timeout: 30_000 });
  });

  test("debug hooks are rejected without ?debug", async ({ page }) => {
    await openApp(page);
    await page.evaluate(() => (window as unknown as { __presentlib: { client: { debugTrap(): Promise<void> } } }).__presentlib.client.debugTrap());
    await page.waitForTimeout(500);
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
    await expect(page.locator(".toast", { hasText: "Compiler restarted" })).toHaveCount(0);
  });
});

test.describe("export", () => {
  test("downloads a native, editable .pptx with the right slide count and text", async ({ page }) => {
    await openApp(page);
    await setSource(page, deck(["<h1>Export Alpha</h1><p>native text run</p>", "<h1>Export Bravo</h1>"]));
    await expect.poll(() => slideCount(page)).toBe(2);
    const download = await exportVia(page, "export-pptx");
    expect(download.suggestedFilename()).toMatch(/\.pptx$/);
    const bytes = await readDownload(download);
    expect(isZip(bytes)).toBe(true);
    const s = inspectPptx(bytes);
    expect(s.slideCount).toBe(2);
    expect(s.texts.join(" ")).toContain("Export Alpha");
    expect(s.texts.join(" ")).toContain("native text run");
    expect(s.pictures).toBe(0);
    expect(s.contentTypes).toContain("presentationml.presentation.main+xml");
  });

  test("a chart example exports native chart parts, not pictures", async ({ page }) => {
    await openApp(page);
    await loadExample(page, "charts");
    await expect.poll(() => editorText(page)).toContain("chart");
    await waitReady(page);
    const bytes = await readDownload(await exportVia(page, "export-pptx"));
    const s = inspectPptx(bytes);
    expect(s.nativeCharts).toBeGreaterThan(0);
  });

  test("a table example exports native a:tbl objects", async ({ page }) => {
    await openApp(page);
    await loadExample(page, "tables");
    await waitReady(page);
    const s = inspectPptx(await readDownload(await exportVia(page, "export-pptx")));
    expect(s.nativeTables).toBeGreaterThan(0);
  });

  test("downloads the current slide as SVG and the source as HTML", async ({ page }) => {
    await openApp(page);
    const svg = await exportVia(page, "export-svg");
    expect(svg.suggestedFilename()).toMatch(/\.svg$/);
    const svgText = new TextDecoder().decode(await readDownload(svg));
    expect(svgText).toContain("<svg");
    expect(svgText).not.toMatch(/<script|onload=|foreignObject/i);

    const src = await exportVia(page, "export-source");
    expect(new TextDecoder().decode(await readDownload(src))).toContain("<deck");
  });

  test("all slides export as a zip of SVGs, project as a zip", async ({ page }) => {
    await openApp(page);
    const all = await readDownload(await exportVia(page, "export-svg-all"));
    expect(isZip(all)).toBe(true);
    const proj = await readDownload(await exportVia(page, "export-zip"));
    expect(isZip(proj)).toBe(true);
  });
});
