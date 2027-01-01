import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { setSource, openApp } from "./helpers";

const posterDataUrl = `data:image/png;base64,${readFileSync(new URL("../../examples/model3d/cube.png", import.meta.url)).toString("base64")}`;
const alternatePosterDataUrl = `data:image/png;base64,${readFileSync(new URL("../../examples/assets/sample.png", import.meta.url)).toString("base64")}`;
const modelMarkup = `<model3d src="cube.glb" poster="cube.png" pitch="-25" yaw="35" x="80pt" y="50pt" width="240pt" height="240pt" alt="Blue cube"/>`;
const neighborMarkup = `<img src="cube.png" x="400pt" y="50pt" width="80pt" height="80pt" alt="Neighbor poster"/>`;

async function openCubePreview(
  page: Page,
  { source = `<deck><slide>${modelMarkup}${neighborMarkup}</slide></deck>`, hidePreview = false } = {},
): Promise<{ externalRequests: string[]; hiddenStyle: Awaited<ReturnType<Page["addStyleTag"]>> | null }> {
  const externalRequests: string[] = [];
  const appOrigin = new URL(`http://127.0.0.1:${process.env.PORT || 4173}`).origin;
  const configuredBase = new URL(process.env.PLAYGROUND_BASE || "/", appOrigin).pathname;
  const appBase = configuredBase.endsWith("/") ? configuredBase : `${configuredBase}/`;
  page.on("request", (request) => {
    const url = new URL(request.url());
    const path = url.pathname;
    const appAsset = path === appBase
      || path === `${appBase}index.html`
      || path === `${appBase}build-info.json`
      || path === `${appBase}favicon.ico`
      || path === `${appBase}favicon.svg`
      || path === `${appBase}logo.svg`
      || path === `${appBase}logo-dark.svg`
      || path.startsWith(`${appBase}assets/`) && /\.(?:js|css|wasm)$/i.test(path)
      || path.startsWith(`${appBase}fonts/`) && /\.(?:woff2?|ttf|otf)$/i.test(path);
    if (url.origin !== appOrigin || !appAsset) {
      externalRequests.push(request.url());
    }
  });
  await openApp(page, "?debug");
  const hiddenStyle = hidePreview
    ? await page.addStyleTag({ content: ".pane-preview { display: none !important; }" })
    : null;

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
    {
      name: "alternate.png",
      mimeType: "image/png",
      buffer: readFileSync(new URL("../../examples/assets/sample.png", import.meta.url)),
    },
  ]);
  await page.getByRole("button", { name: "Done" }).click();

  await setSource(page, source);
  await expect(page.getByTestId("preview-stale")).toBeHidden();
  if (!hidePreview) await expect(page.getByTestId("preview").locator("svg image").nth(0)).toBeVisible();
  return { externalRequests, hiddenStyle };
}

test("replaces only the local GLB poster in the live SVG preview", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "The GLB canvas integration is exercised in Chromium");
  const { externalRequests } = await openCubePreview(page);
  const webgl = await page.evaluate(() => Boolean(document.createElement("canvas").getContext("webgl2")));
  const images = page.getByTestId("preview").locator("svg image");
  const image = images.nth(0);
  const initialGeometry = await image.evaluate((element) => [
    element.getAttribute("x"), element.getAttribute("y"),
    element.getAttribute("width"), element.getAttribute("height"),
  ]);

  if (webgl) {
    await expect.poll(() => image.getAttribute("href")).not.toBe(posterDataUrl);
    await expect(image).toHaveAttribute("href", /^data:image\/png;base64,/);
  } else {
    await expect(image).toHaveAttribute("href", posterDataUrl);
  }
  expect(await images.count()).toBe(2);
  await expect(images.nth(1)).toHaveAttribute("href", posterDataUrl);
  expect(await image.evaluate((element) => [
    element.getAttribute("x"), element.getAttribute("y"),
    element.getAttribute("width"), element.getAttribute("height"),
  ])).toEqual(initialGeometry);
  expect(await page.locator(".model3d-preview-overlay").count()).toBe(0);
  expect(externalRequests).toEqual([]);
});

test("keeps the poster when the browser cannot create a WebGL context", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "The GLB canvas integration is exercised in Chromium");
  await page.addInitScript(() => {
    const getContext = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, type: string, ...args: unknown[]) {
      if (type === "webgl" || type === "webgl2" || type === "experimental-webgl") return null;
      return Reflect.apply(getContext, this, [type, ...args]) as RenderingContext | null;
    } as typeof HTMLCanvasElement.prototype.getContext;
  });
  const { externalRequests } = await openCubePreview(page);
  const images = page.getByTestId("preview").locator("svg image");
  await expect(images.nth(0)).toHaveAttribute("href", posterDataUrl);
  await expect(images.nth(1)).toHaveAttribute("href", posterDataUrl);
  expect(externalRequests).toEqual([]);
});

test("renders the model after the fullscreen slide becomes ready", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "The GLB canvas integration is exercised in Chromium");
  const transitionDeck = `<deck><slide>${modelMarkup}${neighborMarkup}</slide><slide transition="morph" transition-duration="0.2s"><h1>Slide two text</h1>${modelMarkup}${neighborMarkup}</slide></deck>`;
  await openCubePreview(page, { source: transitionDeck });
  await page.getByRole("button", { name: "Present fullscreen" }).click();
  await expect.poll(() => page.evaluate(() => document.fullscreenElement !== null)).toBe(true);
  await expect(page.locator(".fullscreen-slide-counter")).toHaveText("1 / 2");
  // The counter updates before the player has mounted the first slide.
  await expect(page.locator(".pl-finish")).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect(page.locator(".fullscreen-slide-counter")).toHaveText("2 / 2");
  const image = page.getByTestId("preview").locator("svg image").nth(0);
  const webgl = await page.evaluate(() => Boolean(document.createElement("canvas").getContext("webgl2")));
  if (webgl) {
    await expect.poll(() => image.getAttribute("href")).not.toBe(posterDataUrl);
    await expect(image).toHaveAttribute("href", /^data:image\/png;base64,/);
    const livePoster = page.locator(".pl-finish img.pl-poster");
    await expect.poll(() => livePoster.getAttribute("src")).toMatch(/^data:image\/png;base64,/);
  } else {
    await expect(image).toHaveAttribute("href", posterDataUrl);
  }
  await page.keyboard.press("Escape");
});

test("does not capture while the mobile preview is hidden and renders when shown", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "The GLB canvas integration is exercised in Chromium");
  const { externalRequests, hiddenStyle } = await openCubePreview(page, { hidePreview: true });
  const image = page.getByTestId("preview").locator("svg image").nth(0);
  await expect(image).toHaveAttribute("href", posterDataUrl);
  await hiddenStyle!.evaluate((style) => (style as HTMLStyleElement).remove());
  await expect(image).toBeVisible();
  const webgl = await page.evaluate(() => Boolean(document.createElement("canvas").getContext("webgl2")));
  if (webgl) await expect.poll(() => image.getAttribute("href")).not.toBe(posterDataUrl);
  else await expect(image).toHaveAttribute("href", posterDataUrl);
  expect(externalRequests).toEqual([]);
});

test("leaves ambiguous overlapping posters unchanged", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "The GLB canvas integration is exercised in Chromium");
  const overlappingImage = `<img src="cube.png" x="80pt" y="50pt" width="240pt" height="240pt" alt="Overlapping poster"/>`;
  const source = `<deck><slide>${modelMarkup}${overlappingImage}</slide></deck>`;
  const { externalRequests } = await openCubePreview(page, { source });
  const images = page.getByTestId("preview").locator("svg image");
  await expect(images.nth(0)).toHaveAttribute("href", posterDataUrl);
  await expect(images.nth(1)).toHaveAttribute("href", posterDataUrl);
  expect(externalRequests).toEqual([]);
});

test("replaces distinct overlapping model posters by their image content", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "The GLB canvas integration is exercised in Chromium");
  const secondModel = `<model3d src="cube.glb" poster="alternate.png" pitch="-25" yaw="35" x="80pt" y="50pt" width="240pt" height="240pt" alt="Second cube"/>`;
  const source = `<deck><slide>${modelMarkup}${secondModel}</slide></deck>`;
  const { externalRequests } = await openCubePreview(page, { source });
  const images = page.getByTestId("preview").locator("svg image");
  const webgl = await page.evaluate(() => Boolean(document.createElement("canvas").getContext("webgl2")));
  if (webgl) {
    await expect.poll(() => images.nth(0).getAttribute("href")).not.toBe(posterDataUrl);
    await expect.poll(() => images.nth(1).getAttribute("href")).not.toBe(alternatePosterDataUrl);
  } else {
    await expect(images.nth(0)).toHaveAttribute("href", posterDataUrl);
    await expect(images.nth(1)).toHaveAttribute("href", alternatePosterDataUrl);
  }
  expect(externalRequests).toEqual([]);
});
