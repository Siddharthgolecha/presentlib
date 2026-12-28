import { expect, test } from "@playwright/test";
import type { PresentlibClient } from "../src/sdk/client";
import { EXAMPLE_IDS, editorText, exampleSlideCount, exportVia, inspectPptx, loadExample, openApp, readDownload, slideCount, waitReady } from "./helpers";

test.describe("examples", () => {
  for (const id of EXAMPLE_IDS) {
    test(`example "${id}" compiles in the browser and exports a valid pptx`, async ({ page }) => {
      const errors: string[] = [];
      page.on("pageerror", (e) => errors.push(String(e)));
      await openApp(page);

      await loadExample(page, id);

      // The preview is only fresh once the slide count matches the example's own source; the
      // previous deck's SVG would otherwise satisfy a plain "an SVG is visible" check.
      const expected = exampleSlideCount(id);
      expect(expected).toBeGreaterThan(0);
      await expect.poll(() => slideCount(page), { timeout: 20_000 }).toBe(expected);
      await expect(page.getByTestId("compiler-status")).toContainText("Ready");
      await expect(page.getByTestId("preview-stale")).toBeHidden();
      // Info notes (for example a substituted font) are fine; errors and warnings are not.
      await expect(page.getByTestId("problems-count")).not.toContainText(/error|warning/i);

      const n = expected;
      const pptx = inspectPptx(await readDownload(await exportVia(page, "export-pptx")));
      expect(pptx.slideCount).toBe(n);
      expect(pptx.texts.length).toBeGreaterThan(0);
      expect(errors).toEqual([]);
    });
  }

  test("the examples dialog lists every shipped example", async ({ page }) => {
    await openApp(page);
    await page.getByTestId("examples-button").click();
    for (const id of EXAMPLE_IDS) await expect(page.getByTestId(`example-${id}`)).toBeVisible();
  });

  test("the filter narrows the list, and Enter loads the first match", async ({ page }) => {
    await openApp(page);
    await page.getByTestId("examples-button").click();
    const filter = page.getByTestId("examples-filter");
    await expect(filter).toBeFocused();
    await expect(page.getByTestId("example-welcome")).toHaveAttribute("aria-current", "true");

    await filter.fill("title slide");
    await expect(page.getByTestId("example-title-slide")).toBeVisible();
    await expect(page.getByTestId("example-charts")).toBeHidden();

    await filter.fill("no such example");
    await expect(page.locator(".examples-empty")).toBeVisible();

    await filter.fill("title slide");
    await filter.press("Enter");
    // Switching examples asks before replacing the current project.
    await page.getByRole("button", { name: "Load example", exact: true }).click();
    await expect(page.locator(".modal-backdrop")).toHaveCount(0);
    await expect.poll(() => editorText(page)).toContain("A title slide in a dozen lines");
  });

  test("Escape closes a dialog and returns focus to the button that opened it", async ({ page }) => {
    await openApp(page);
    // Opened from the keyboard: WebKit does not focus a button on click, so there is nothing to return to.
    const opener = page.getByTestId("examples-button");
    await opener.focus();
    await page.keyboard.press("Enter");
    await expect(page.getByTestId("examples-filter")).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(page.locator(".modal-backdrop")).toHaveCount(0);
    await expect(opener).toBeFocused();
  });

  test("loading an example replaces the editor source", async ({ page }) => {
    await openApp(page);
    await loadExample(page, "title-slide");
    await expect.poll(() => editorText(page)).toContain("A title slide in a dozen lines");
  });

  test("loading an example compiles once", async ({ page }) => {
    await openApp(page);
    await page.clock.install();
    const requests = await page.evaluateHandle(() => {
      const { client } = (window as unknown as { __presentlib: { client: PresentlibClient } }).__presentlib;
      const compile = client.compile.bind(client);
      let count = 0;
      client.compile = (request) => {
        count++;
        return compile(request);
      };
      return { count: () => count };
    });

    await loadExample(page, "title-slide");
    await expect.poll(() => requests.evaluate((probe) => probe.count())).toBe(1);
    await page.clock.runFor(500);
    expect(await requests.evaluate((probe) => probe.count())).toBe(1);
  });
});
