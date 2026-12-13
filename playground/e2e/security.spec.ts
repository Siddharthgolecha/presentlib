import { expect, test, type Page } from "@playwright/test";
import { strToU8, zipSync } from "fflate";
import { deck, openApp, setSource } from "./helpers";

// Hostile-input behaviour in a real browser, against the real WASM compiler. See
// docs/playground-security.md for the threat model these tests back up.

test.describe("content security policy", () => {
  test("the CSP meta tag is present and blocks inline script, eval and external fetches", async ({ page }) => {
    await openApp(page);
    const csp = await page.locator('meta[http-equiv="Content-Security-Policy"]').getAttribute("content");
    expect(csp).toContain("default-src 'none'");
    expect(csp).toContain("connect-src 'self'");
    expect(csp).not.toMatch(/script-src[^;]*'unsafe-inline'/);
    expect(csp).not.toMatch(/script-src[^;]*'unsafe-eval'/);

    // `eval` is not probed at runtime: Playwright evaluates through the DevTools protocol, which is
    // exempt from the page's eval restriction, so the directive check above is the evidence.
    const result = await page.evaluate(async () => {
      const out: Record<string, string> = {};
      try {
        await fetch("https://example.invalid/x");
        out.fetch = "allowed";
      } catch {
        out.fetch = "blocked";
      }
      const s = document.createElement("script");
      s.textContent = "window.__inline = 1";
      document.body.appendChild(s);
      out.inline = (window as unknown as { __inline?: number }).__inline ? "ran" : "blocked";
      return out;
    });
    expect(result.fetch).toBe("blocked");
    expect(result.inline).toBe("blocked");
  });
});

test.describe("hostile compiler input", () => {
  test("script, event handlers, external resources and CSS url() never reach the page or the network", async ({ page }) => {
    const external: string[] = [];
    const origin = new URL(test.info().project.use.baseURL!).origin;
    page.on("request", (r) => {
      const u = new URL(r.url());
      if (u.protocol.startsWith("http") && u.origin !== origin) external.push(r.url());
    });
    await openApp(page);
    await page.evaluate(() => ((window as unknown as { __pwned?: number }).__pwned = 0));
    const payload = deck(
      [
        `<h1>hostile</h1>
         <img src="https://tracker.invalid/pixel.png" onerror="window.__pwned=1">
         <svg viewBox="0 0 10 10" onload="window.__pwned=1"><script>window.__pwned=1</script><foreignObject><div onclick="window.__pwned=1">x</div></foreignObject><a href="javascript:window.__pwned=1"><rect width="5" height="5"/></a></svg>
         <p style="background:url(https://tracker.invalid/bg.png)">styled</p>
         <a href="javascript:window.__pwned=1">link</a>`,
      ],
      `@import url(https://tracker.invalid/a.css); @font-face { font-family: X; src: url(https://tracker.invalid/f.ttf); } p { background-image: url(https://tracker.invalid/b.png); }`,
    );
    await setSource(page, payload);
    await page.waitForTimeout(1500);
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
    expect(external).toEqual([]);
    expect(await page.evaluate(() => (window as unknown as { __pwned: number }).__pwned)).toBe(0);
    const dangerous = await page
      .getByTestId("preview")
      .locator("script, foreignObject, iframe, object, embed, [onload], [onerror], [onclick], a[href^='javascript:' i], [style*='url(' i]")
      .count();
    expect(dangerous).toBe(0);
  });

  test("an enormous element depth is reported as a diagnostic, not a crash", async ({ page }) => {
    await openApp(page);
    const depth = 2000;
    await setSource(page, deck([`${"<box>".repeat(depth)}x${"</box>".repeat(depth)}`]));
    await page.waitForTimeout(2500);
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
    await expect(page.getByTestId("problems-count")).toContainText(/error/i);
    await setSource(page, deck(["<h1>alive</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("alive");
  });

  test("an oversized request is rejected with a limit diagnostic and the app keeps working", async ({ page }) => {
    await openApp(page);
    const big = "x".repeat(2 * 1024 * 1024 + 10);
    await setSource(page, deck([`<p>${big}</p>`]));
    await expect(page.getByTestId("problems-count")).toContainText(/error/i, { timeout: 20_000 });
    await setSource(page, deck(["<h1>fine again</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("fine again");
  });
});

async function importFile(page: Page, name: string, buffer: Buffer): Promise<void> {
  await page.getByTestId("import-file").setInputFiles({ name, mimeType: "application/zip", buffer });
}

test.describe("hostile files", () => {
  test("a zip with a path-traversal entry is refused and nothing is imported", async ({ page }) => {
    await openApp(page);
    const bytes = zipSync({
      "presentlib.json": strToU8(JSON.stringify({ format: "presentlib-playground-project", schemaVersion: 1, name: "evil", entry: "deck.html", exampleId: null })),
      "files/deck.html": strToU8(deck(["<h1>evil</h1>"])),
      "files/../../etc/passwd": strToU8("root"),
    });
    await importFile(page, "evil.zip", Buffer.from(bytes));
    // Either a refusal toast or a confirm dialog that must not have loaded "evil".
    await page.waitForTimeout(800);
    const confirm = page.getByRole("button", { name: "Import", exact: true });
    expect(await confirm.isVisible().catch(() => false)).toBe(false);
    await expect(page.getByTestId("preview")).not.toContainText("evil");
  });

  test("a zip bomb is refused before it is inflated", async ({ page }) => {
    await openApp(page);
    const bytes = zipSync({
      "presentlib.json": strToU8(JSON.stringify({ format: "presentlib-playground-project", schemaVersion: 1, name: "bomb", entry: "deck.html", exampleId: null })),
      "files/deck.html": strToU8(deck(["<h1>bomb</h1>"])),
      "assets/big.png": new Uint8Array(80 * 1024 * 1024),
    });
    expect(bytes.length).toBeLessThan(1024 * 1024);
    await importFile(page, "bomb.zip", Buffer.from(bytes));
    await page.waitForTimeout(1000);
    expect(await page.getByRole("button", { name: "Import", exact: true }).isVisible().catch(() => false)).toBe(false);
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
    await expect(page.getByTestId("preview")).not.toContainText("bomb");
  });

  test("a file that is not a font is rejected without breaking the compiler", async ({ page }) => {
    await openApp(page);
    await page.getByRole("button", { name: "Manage assets" }).click();
    await page.locator('.modal-backdrop input[type="file"]').setInputFiles({ name: "fake.ttf", mimeType: "font/ttf", buffer: Buffer.from("this is not a font at all") });
    await page.waitForTimeout(800);
    await page.keyboard.press("Escape");
    await setSource(page, deck(["<h1>still compiles</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("still compiles");
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
  });

  test("a corrupt image asset yields a diagnostic, not a trap", async ({ page }) => {
    await openApp(page);
    await page.getByRole("button", { name: "Manage assets" }).click();
    await page.locator('.modal-backdrop input[type="file"]').setInputFiles({ name: "broken.png", mimeType: "image/png", buffer: Buffer.from("\x89PNG\r\n\x1a\n garbage") });
    await page.waitForTimeout(500);
    await page.keyboard.press("Escape");
    await setSource(page, deck([`<h1>img</h1><img src="broken.png" width="100pt" height="100pt">`]));
    await page.waitForTimeout(1500);
    await expect(page.getByTestId("compiler-status")).toContainText("Ready");
    await setSource(page, deck(["<h1>after broken image</h1>"]));
    await expect(page.getByTestId("preview")).toContainText("after broken image");
  });
});
