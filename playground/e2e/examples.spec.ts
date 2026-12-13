import { expect, test } from "@playwright/test";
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

  test("loading an example replaces the editor source", async ({ page }) => {
    await openApp(page);
    await loadExample(page, "title-slide");
    await expect.poll(() => editorText(page)).toContain("A title slide in a dozen lines");
  });
});
