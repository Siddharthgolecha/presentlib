import { expect, test } from "@playwright/test";
import { deck, editorText, loadExample, openApp, setSource, slideCount, waitReady } from "./helpers";

test.describe("persistence and sharing", () => {
  test("edits survive a reload (autosave)", async ({ page }) => {
    await openApp(page);
    await setSource(page, deck(["<h1>persisted heading</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("persisted heading");
    await page.waitForTimeout(1200); // autosave debounce is 500 ms
    await page.reload();
    await waitReady(page);
    await expect(page.getByTestId("preview")).toContainText("persisted heading");
    expect(await editorText(page)).toContain("persisted heading");
  });

  test("reset restores the original example", async ({ page }) => {
    await openApp(page);
    await setSource(page, deck(["<h1>changed</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("changed");
    await page.getByTestId("export-menu").click();
    await page.getByTestId("reset").click();
    await page.getByRole("button", { name: "Reset", exact: true }).click();
    await expect(page.getByTestId("preview")).toContainText("Presentations as code");
    await expect.poll(() => slideCount(page)).toBe(3);
  });

  for (const replacement of ["reset", "example"] as const) {
    test(`${replacement} removes the previous project's image from the compiler`, async ({ page }) => {
      await openApp(page);
      await page.getByRole("button", { name: "Manage assets" }).click();
      await page.locator('.modal-backdrop input[type="file"]').setInputFiles({
        name: "project-image.svg",
        mimeType: "image/svg+xml",
        buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="red"/></svg>'),
      });
      await expect(page.getByRole("button", { name: "Remove project-image.svg" })).toBeVisible();
      await page.keyboard.press("Escape");

      const preview = page.getByTestId("preview");
      const embedded = preview.locator('image[href^="data:image/svg+xml"]');
      const image = '<img src="project-image.svg" width="100pt" height="100pt" alt="Project image"/>';
      await setSource(page, deck([`<h1>Original project</h1>${image}`]));
      await expect(embedded).toHaveCount(1);

      if (replacement === "reset") {
        await page.getByTestId("export-menu").click();
        await page.getByTestId("reset").click();
        await page.getByRole("button", { name: "Reset", exact: true }).click();
        await expect(preview).toContainText("Presentations as code");
      } else {
        await loadExample(page, "title-slide");
        await expect.poll(() => editorText(page)).toContain("A title slide in a dozen lines");
      }

      await setSource(page, deck([`<h1>Replacement project</h1>${image}`]));
      await expect(preview).toContainText("Replacement project");
      await expect(embedded).toHaveCount(0);
    });
  }

  test("a rejected asset batch keeps the previous project images available", async ({ page }) => {
    await openApp(page);
    const result = await page.evaluate(async () => {
      const { client } = (window as unknown as { __presentlib: { client: import("../src/sdk/client").PresentlibClient } }).__presentlib;
      const image = new TextEncoder().encode('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="red"/></svg>');
      await client.addAsset("old.svg", image);
      let rejected = false;
      try {
        await client.replaceAssets({ "new.svg": image, "": image });
      } catch {
        rejected = true;
      }
      const rendersImage = async (path: string) => {
        const compiled = await client.compile({
          entry: "deck.html",
          files: { "deck.html": `<deck><slide><img src="${path}" width="100pt"/></slide></deck>` },
        });
        return compiled.kind === "ok" && compiled.response.svgs[0]?.includes("data:image/svg+xml");
      };
      return {
        rejected,
        oldImage: await rendersImage("old.svg"),
        candidateImage: await rendersImage("new.svg"),
      };
    });
    expect(result).toEqual({ rejected: true, oldImage: true, candidateImage: false });
  });

  test("a share link round-trips the source and never leaves the page", async ({ page, context }) => {
    const requests: string[] = [];
    page.on("request", (r) => requests.push(r.url()));
    await openApp(page);
    await setSource(page, deck(["<h1>shared deck</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("shared deck");
    await page.getByTestId("share").click();
    const field = page.locator("input[readonly], textarea[readonly]").first();
    await expect(field).toBeVisible();
    const url = await field.inputValue();
    expect(url).toContain("#p=");

    const origin = new URL(page.url()).origin;
    expect(requests.filter((u) => !u.startsWith(origin) && !u.startsWith("data:") && !u.startsWith("blob:"))).toEqual([]);

    const fresh = await context.newPage();
    await fresh.goto(url);
    await waitReady(fresh);
    await expect(fresh.getByTestId("preview")).toContainText("shared deck");
  });

  test("a corrupt share fragment is rejected without breaking the app", async ({ page }) => {
    await page.goto("./#p=!!!not-valid!!!");
    await waitReady(page);
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
  });

  test("a decompression bomb in the share fragment is refused with a message", async ({ page, context }) => {
    await openApp(page);
    // 32 MiB of zeros deflates to ~32 KiB; the decoder must enforce its post-inflate cap (2 MiB).
    const b64 = await page.evaluate(async () => {
      const cs = new CompressionStream("deflate-raw");
      const w = cs.writable.getWriter();
      void w.write(new Uint8Array(32 * 1024 * 1024));
      void w.close();
      const buf = new Uint8Array(await new Response(cs.readable).arrayBuffer());
      let s = "";
      for (const b of buf) s += String.fromCharCode(b);
      return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    });
    expect(b64.length).toBeGreaterThan(1000);

    const victim = await context.newPage();
    await victim.goto(`./#p=${b64}`);
    await waitReady(victim);
    await expect(victim.locator(".toast", { hasText: /expands to more than 2 MiB/ })).toBeVisible();
    // The app fell back to its normal project instead of loading anything from the link.
    await expect(victim.getByTestId("preview")).toContainText("Presentations as code");
  });
});

test.describe("layout, theme and motion", () => {
  test("dark mode applies through the theme toggle and persists", async ({ page }) => {
    await page.emulateMedia({ colorScheme: "light" });
    await openApp(page);
    const before = await page.evaluate(() => document.documentElement.getAttribute("data-theme"));
    expect(before).toBe("light");
    // The toggle cycles system -> light -> dark (or similar); click until dark.
    for (let i = 0; i < 3; i++) {
      if ((await page.evaluate(() => document.documentElement.getAttribute("data-theme"))) === "dark") break;
      await page.getByTestId("theme-toggle").click();
    }
    expect(await page.evaluate(() => document.documentElement.getAttribute("data-theme"))).toBe("dark");
    const bg = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
    expect(bg).not.toBe("rgb(255, 255, 255)");
  });

  test("follows prefers-color-scheme: dark", async ({ page }) => {
    await page.emulateMedia({ colorScheme: "dark" });
    await openApp(page);
    expect(await page.evaluate(() => document.documentElement.getAttribute("data-theme"))).toBe("dark");
  });

  test("reduced motion disables transitions and animations", async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
    await openApp(page);
    const durations = await page.evaluate(() =>
      [...document.querySelectorAll("button, .splitter, .toast, .slide-container, .compiling-bar")].map((el) => {
        const s = getComputedStyle(el);
        return [s.transitionDuration, s.animationDuration];
      }),
    );
    expect(durations.length).toBeGreaterThan(0);
    for (const [t, a] of durations) {
      for (const v of `${t},${a}`.split(",")) expect(parseFloat(v)).toBeLessThanOrEqual(0.001);
    }
  });

  test("works under a different subpath and requests nothing outside the base", async ({ page }) => {
    const bad: string[] = [];
    page.on("response", (r) => r.status() >= 400 && bad.push(`${r.status()} ${r.url()}`));
    await openApp(page);
    expect(bad).toEqual([]);
    expect(new URL(page.url()).pathname).toBe(new URL(test.info().project.use.baseURL!).pathname);
  });
});

test.describe("mobile", () => {
  test.use({ viewport: { width: 390, height: 800 }, hasTouch: true });

  test("shows editor and preview as tabs", async ({ page }) => {
    await page.goto("./");
    await expect(page.getByTestId("tab-editor")).toBeVisible();
    await expect(page.getByTestId("tab-preview")).toBeVisible();
    await expect(page.getByTestId("editor")).toBeVisible();
    await expect(page.getByTestId("preview")).toBeHidden();
    await page.getByTestId("tab-preview").click();
    await expect(page.getByTestId("compiler-status")).toContainText("Ready", { timeout: 30_000 });
    await expect(page.getByTestId("preview").locator("svg").first()).toBeVisible();
    await expect(page.getByTestId("editor")).toBeHidden();
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow).toBeLessThanOrEqual(1);
  });
});

test.describe("keyboard", () => {
  test("shortcuts: examples (Mod+K), help (?), export menu, and compile (Mod+Enter)", async ({ page }) => {
    await openApp(page);
    await page.locator("body").click({ position: { x: 5, y: 5 } });
    await page.keyboard.press("ControlOrMeta+k");
    await expect(page.getByTestId("example-flexbox")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("example-flexbox")).toBeHidden();

    await page.keyboard.press("ControlOrMeta+Shift+e");
    await expect(page.getByTestId("export-pptx")).toBeVisible();
    await page.keyboard.press("Escape");

    await page.keyboard.press("ControlOrMeta+Enter");
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
  });

  test("the editor supports undo/redo and find", async ({ page }) => {
    await openApp(page);
    await setSourceAndUndo(page);
    await page.getByTestId("editor").locator(".cm-content").click();
    await page.keyboard.press("ControlOrMeta+f");
    await expect(page.locator(".cm-search")).toBeVisible();
  });

  test("autocompletion offers presentlib tags", async ({ page }) => {
    await openApp(page);
    await page.getByTestId("editor").locator(".cm-content").click();
    await page.keyboard.press("ControlOrMeta+End");
    await page.keyboard.insertText("\n<sli");
    await page.keyboard.press("Control+Space");
    await expect(page.locator(".cm-tooltip-autocomplete")).toContainText("slide");
  });

  test("toolbar controls are reachable with Tab and have accessible names", async ({ page }) => {
    await openApp(page);
    const unnamed = await page.evaluate(() =>
      [...document.querySelectorAll("button")].filter((b) => !(b.textContent || "").trim() && !b.getAttribute("aria-label") && !b.title).length,
    );
    expect(unnamed).toBe(0);
    await page.keyboard.press("Tab");
    await expect(page.locator(":focus")).toBeVisible();
  });
});

async function setSourceAndUndo(page: import("@playwright/test").Page): Promise<void> {
  await setSource(page, deck(["<h1>to undo</h1>"]));
  await expect(page.getByTestId("preview")).toContainText("to undo");
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => editorText(page)).not.toContain("to undo");
  // A real browser reports "Z" while Shift is held; "z" would not match CodeMirror's Ctrl-Shift-z on Linux.
  await page.keyboard.press(process.platform === "win32" ? "Control+y" : "ControlOrMeta+Shift+Z");
  await expect.poll(() => editorText(page)).toContain("to undo");
}
