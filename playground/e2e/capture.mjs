// Captures the screenshots and the short screen recording used in the pull request.
//
//   npm run build && node e2e/capture.mjs [outDir]
//
// It serves dist/ under the GitHub Pages sub-path, drives the real app in Chromium and writes PNGs
// plus one WebM. Nothing here is mocked: every image is the real compiler's output.
import { chromium } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdirSync, readdirSync, renameSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const out = resolve(process.argv[2] ?? join(here, "../../docs/images/playground"));
mkdirSync(out, { recursive: true });

const port = 4190;
const base = "/presentlib/playground/";
const server = spawn("node", [join(here, "serve.mjs")], {
  env: { ...process.env, PORT: String(port), PLAYGROUND_BASE: base },
  stdio: "ignore",
});
const origin = `http://127.0.0.1:${port}${base}`;
for (let i = 0; i < 50; i++) {
  try {
    if ((await fetch(origin)).ok) break;
  } catch {
    /* not up yet */
  }
  await new Promise((r) => setTimeout(r, 200));
}

const browser = await chromium.launch();
const ready = async (page, mobile = false) => {
  await page.getByTestId("compiler-status").getByText("Ready").waitFor({ timeout: 30_000 });
  // On a phone the preview lives behind a tab, so its SVG is attached but hidden until selected.
  await page
    .getByTestId("preview")
    .locator("svg")
    .first()
    .waitFor({ state: mobile ? "attached" : "visible", timeout: 30_000 });
  await page.waitForTimeout(500);
};

try {
  const open = async (opts = {}) => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, ...opts });
    const page = await context.newPage();
    await page.goto(origin);
    await ready(page, Boolean(opts.isMobile));
    return { context, page };
  };

  // Desktop, light and dark.
  for (const scheme of ["light", "dark"]) {
    const { context, page } = await open({ colorScheme: scheme });
    await page.screenshot({ path: join(out, `desktop-${scheme}.png`) });
    if (scheme === "light") {
      await page.getByTestId("toggle-boxes").click();
      await page.waitForTimeout(600);
      await page.screenshot({ path: join(out, "layout-boxes.png") });
    }
    await context.close();
  }

  // One screenshot per example, via the examples dialog.
  {
    const { context, page } = await open({ colorScheme: "light" });
    const ids = ["charts", "grid", "tables", "shapes-diagrams", "math", "research"];
    for (const id of ids) {
      await page.getByTestId("examples-button").click();
      await page.getByTestId(`example-${id}`).click();
      const confirm = page.getByRole("button", { name: /replace|load|ok|confirm/i });
      if (await confirm.first().isVisible().catch(() => false)) await confirm.first().click();
      await page.waitForTimeout(1500);
      await page.screenshot({ path: join(out, `example-${id}.png`) });
    }
    await context.close();
  }

  // Compile error: the problems panel is open and the last good preview is kept, marked stale.
  {
    const { context, page } = await open({ colorScheme: "light" });
    const content = page.getByTestId("editor").locator(".cm-content");
    await content.click();
    await page.keyboard.press("ControlOrMeta+End");
    await page.keyboard.insertText("\n<script>alert(1)</script>\n");
    await page.getByTestId("problems-count").getByText(/[1-9]/).waitFor({ timeout: 10_000 });
    await page.getByTestId("problems-count").click();
    await page.waitForTimeout(600);
    await page.screenshot({ path: join(out, "error-stale.png") });
    await context.close();
  }

  // Mobile, editor and preview tabs.
  {
    const { context, page } = await open({
      viewport: { width: 390, height: 844 },
      isMobile: true,
      hasTouch: true,
      deviceScaleFactor: 2,
    });
    await page.getByTestId("tab-preview").click();
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(out, "mobile-preview.png") });
    await page.getByTestId("tab-editor").click();
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(out, "mobile-editor.png") });
    await context.close();
  }

  // Screen recording: edit, see an error, recover, switch slide, load an example.
  {
    const videoDir = join(out, ".video");
    const { context, page } = await open({
      colorScheme: "light",
      viewport: { width: 1280, height: 800 },
      recordVideo: { dir: videoDir, size: { width: 1280, height: 800 } },
    });
    const content = page.getByTestId("editor").locator(".cm-content");
    await page.waitForTimeout(1200);
    await content.click();
    await page.keyboard.press("ControlOrMeta+End");
    await page.keyboard.insertText("\n<script>x</script>\n");
    await page.waitForTimeout(1800);
    await page.keyboard.press("ControlOrMeta+z");
    await page.waitForTimeout(1500);
    await page.getByTestId("next-slide").click();
    await page.waitForTimeout(900);
    await page.getByTestId("next-slide").click();
    await page.waitForTimeout(900);
    await page.getByTestId("examples-button").click();
    await page.waitForTimeout(800);
    await page.getByTestId("example-charts").click();
    await page.waitForTimeout(2500);
    await context.close();
    const file = readdirSync(videoDir).find((f) => f.endsWith(".webm"));
    if (file) renameSync(join(videoDir, file), join(out, "playground-demo.webm"));
  }
  console.log(`wrote ${out}`);
} finally {
  await browser.close();
  server.kill();
}
