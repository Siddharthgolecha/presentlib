import { test, expect } from "@playwright/test";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { exportVia, openApp, readDownload, setSource } from "./helpers";

test("uploads a PowerPoint template and exports native placeholders", async ({ page }) => {
  await openApp(page);
  await page.getByRole("button", { name: "Manage assets" }).click();
  const dialog = page.locator(".modal-backdrop");
  await dialog.locator('input[type="file"]').setInputFiles(
    fileURLToPath(new URL("../../test-support/templates/fixture-rev1.potx", import.meta.url)),
  );
  await expect(dialog.getByText("fixture-rev1.potx", { exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "Done" }).click();
  await setSource(page, `<deck template="fixture-rev1.potx" bind="auto" footers="template">
    <script>const reviewTitle = "Templated review";</script>
    <slide layout="Light/Title and Content"><h1>{{ reviewTitle }}</h1><p>Editable content</p></slide>
    <slide layout="Dark/Title and Content"><h1 placeholder="title">Dark-master title</h1></slide>
  </deck>`);
  await expect(page.getByTestId("preview")).toContainText("Templated review");
  await expect(page.getByTestId("preview")).toContainText("Fixture Co. internal");

  const pptx = unzipSync(await readDownload(await exportVia(page, "export-pptx")));
  expect(pptx["ppt/slideMasters/slideMaster1.xml"]).toBeDefined();
  expect(pptx["ppt/slideMasters/slideMaster2.xml"]).toBeDefined();
  expect(pptx["ppt/theme/theme2.xml"]).toBeDefined();
  const slide = strFromU8(pptx["ppt/slides/slide1.xml"]!);
  expect(slide).toContain('<p:ph type="title"');
  expect(slide).toContain('<p:ph type="ftr" idx="11"');
  expect(slide).toContain('<a:t>Templated review</a:t>');

  const secondSlideRels = strFromU8(pptx["ppt/slides/_rels/slide2.xml.rels"]!);
  expect(secondSlideRels).toContain("../slideLayouts/slideLayout8.xml");
  const secondSlide = strFromU8(pptx["ppt/slides/slide2.xml"]!);
  expect(secondSlide).toContain('<p:ph type="title"');
  expect(secondSlide).toContain('<a:t>Dark-master title</a:t>');
});
