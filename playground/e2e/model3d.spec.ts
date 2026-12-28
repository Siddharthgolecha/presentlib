import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { setSource, openApp } from "./helpers";

test("shows a local GLB in the Playground with poster fallback", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "The GLB canvas integration is exercised in Chromium");
  const externalRequests: string[] = [];
  page.on("request", (request) => {
    if (!request.url().startsWith("http://127.0.0.1")) externalRequests.push(request.url());
  });
  await openApp(page, "?debug");

  await page.getByRole("button", { name: "Manage assets" }).click();
  await page.locator(".modal-backdrop input[type=file]").setInputFiles([
    {
      name: "cube.glb",
      mimeType: "model/gltf-binary",
      buffer: readFileSync(new URL("../../examples/model3d/cube.glb", import.meta.url)),
    },
    {
      name: "cube.png",
      mimeType: "image/png",
      buffer: readFileSync(new URL("../../examples/model3d/cube.png", import.meta.url)),
    },
  ]);
  await page.getByRole("button", { name: "Done" }).click();

  await setSource(page, `<deck><slide><model3d src="cube.glb" poster="cube.png" pitch="-25" yaw="35" x="80pt" y="50pt" width="240pt" height="240pt" alt="Blue cube"/></slide></deck>`);
  await expect(page.getByTestId("preview-stale")).toBeHidden();
  await expect(page.getByTestId("preview").locator("svg image")).toBeVisible();

  const webgl = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    return Boolean(canvas.getContext("webgl2"));
  });
  if (webgl) {
    const overlay = page.locator(".model3d-preview-overlay");
    await expect(overlay).toBeVisible();
    const renderCheck = await page.locator(".model3d-preview-canvas").evaluate((element) => {
      const canvas = element as HTMLCanvasElement;
      const context = canvas.getContext("webgl2");
      if (!context) return { drawn: false, size: [canvas.width, canvas.height] };
      const svg = document.querySelector(".slide-container svg");
      const image = svg?.querySelector("image");
      const viewBox = svg?.getAttribute("viewBox")?.split(/[ ,]+/).map(Number);
      if (!image || !viewBox || viewBox.length !== 4) return { drawn: false, size: [canvas.width, canvas.height] };
      const x = (Number(image.getAttribute("x")) - viewBox[0]!) / viewBox[2]! * canvas.width;
      const y = (Number(image.getAttribute("y")) - viewBox[1]!) / viewBox[3]! * canvas.height;
      const width = Number(image.getAttribute("width")) / viewBox[2]! * canvas.width;
      const height = Number(image.getAttribute("height")) / viewBox[3]! * canvas.height;
      const pixel = new Uint8Array(4);
      for (let row = 2; row < 9; row++) {
        for (let column = 2; column < 9; column++) {
          context.readPixels(
            Math.floor(x + width * column / 10),
            Math.floor(canvas.height - y - height * row / 10),
            1,
            1,
            context.RGBA,
            context.UNSIGNED_BYTE,
            pixel,
          );
          if (pixel[3]! > 0) return { drawn: true, size: [canvas.width, canvas.height], box: [x, y, width, height] };
        }
      }
      return { drawn: false, size: [canvas.width, canvas.height], box: [x, y, width, height], error: context.getError() };
    });
    expect(renderCheck.drawn, JSON.stringify(renderCheck)).toBe(true);
  } else {
    await expect(page.locator(".model3d-preview-overlay")).toBeHidden();
    await expect(page.getByTestId("preview").locator("svg image")).toBeVisible();
  }
  expect(externalRequests).toEqual([]);
});
