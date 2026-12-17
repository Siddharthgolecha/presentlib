import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { openApp, setSource } from "./helpers";

async function fullscreen(page: Page) {
  await page.getByTestId("fullscreen").click();
  if (!await page.evaluate(() => !!document.fullscreenElement)) {
    await page.evaluate(() => {
      const stage = document.querySelector(".preview-stage");
      Object.defineProperty(document, "fullscreenElement", {configurable: true, get: () => stage});
      document.dispatchEvent(new Event("fullscreenchange"));
    });
  }
}

test("cascaded effects consume clicks, interleave, rewind and use a shape trigger", async ({page}) => {
  await page.emulateMedia({reducedMotion:"reduce"});
  await openApp(page);
  await setSource(page, `<deck>
    <style>
      #route { animation: pptx-entrance-fade 120ms, pptx-emphasis-spin 120ms; animation-order: 10, 30 }
      #station { animation: pptx-entrance-appear; animation-order: 20 }
      #boat { animation: pptx-motion-path-custom 200ms; animation-path: path("M 0 0 L 100 100"); animation-trigger: click(#dispatch) }
    </style>
    <slide><p id="route">Route</p><p id="station">Station</p></slide>
    <slide><shape id="dispatch" type="rect" width="150pt" height="40pt" fill="#377ea2">Dispatch</shape>
      <shape id="boat" type="rect" width="80pt" height="40pt" fill="#eaaf50">Boat</shape>
    </slide>
  </deck>`);
  const scene = page.locator(".pl-object-scene");
  await expect(page.getByTestId("preview")).toContainText("Station");
  await fullscreen(page);
  await expect(scene).toBeVisible();
  const route = scene.locator("[data-pl-target='1']");
  const station = scene.locator("[data-pl-target='2']");
  await expect(route).toHaveAttribute("visibility","hidden");
  await expect(station).toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowRight");
  await expect(route).not.toHaveAttribute("visibility","hidden");
  await expect(station).toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowRight");
  await expect(station).not.toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowLeft");
  await expect(station).toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(page.getByTestId("slide-label")).toHaveText("2 / 2");
  await expect(scene).toContainText("Boat");
  await scene.getByText("Dispatch").click();
  const boat = scene.locator("[data-pl-target='2']");
  await expect.poll(async () => {
    const transform = await boat.getAttribute("transform");
    return transform?.slice(7,-1).split(" ").slice(-2).map(Number).map(Math.round);
  }).toEqual([75,75]);
  await page.keyboard.press("ArrowLeft");
  await expect(scene).toContainText("Station");
  await expect(station).not.toHaveAttribute("visibility","hidden");
});

test("native-style emphasis changes SVG paint and text builds have separate targets", async ({page}) => {
  await page.emulateMedia({reducedMotion:"reduce"});
  await openApp(page);
  await setSource(page,`<deck><slide>
    <shape width="200pt" height="70pt" fill="#111111" animate-sequence='[{"effect":"emphasis-change-fill-color","order":1,"options":{"color":"#e07030"}}]'>Colour</shape>
    <ol style="animation: pptx-entrance-appear; animation-order: 2; animation-build: paragraph"><li>Board</li><li>Depart</li></ol>
  </slide></deck>`);
  await expect(page.getByTestId("preview")).toContainText("Depart");
  await fullscreen(page);
  const scene = page.locator(".pl-object-scene");
  const paragraphs = scene.locator("[data-pl-paragraph]");
  await expect(paragraphs.filter({hasText:"Depart"})).toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowRight");
  await expect(scene.locator("[data-pl-target='1'] rect").first()).toHaveCSS("fill","rgb(224, 112, 48)");
  await page.keyboard.press("ArrowRight");
  await expect(paragraphs.filter({hasText:"Board"})).not.toHaveAttribute("visibility","hidden");
  await expect(paragraphs.filter({hasText:"Depart"})).toHaveAttribute("visibility","hidden");
});

test("chart marks and text clusters remain independently addressable", async ({page}) => {
  await page.emulateMedia({reducedMotion:"reduce"});
  await openApp(page);
  await setSource(page,`<deck><slide>
    <chart type="column" width="360pt" height="220pt" categories="Mon,Tue"
        style="animation:pptx-entrance-fade; animation-build:series">
      <series name="West" values="3,5"/><series name="East" values="4,6"/>
    </chart>
    <p style="animation:pptx-entrance-appear; animation-build:word">At the pier</p>
  </slide></deck>`);
  await expect(page.getByTestId("preview")).toContainText("At the pier");
  await fullscreen(page);
  const scene = page.locator(".pl-object-scene");
  const series = scene.locator("[data-pl-series]");
  await expect(series).toHaveCount(4);
  for (const item of await series.all()) await expect(item).toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowRight");
  for (const item of await series.all()) await expect(item).not.toHaveAttribute("visibility","hidden");
  const words = scene.locator("[data-pl-word]");
  await expect(words).toHaveCount(9);
  await expect(words.first()).toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowRight");
  await expect(words.last()).not.toHaveAttribute("visibility","hidden");
});

test("Morph uses the outgoing motion path and the incoming reveal state", async ({page}) => {
  await openApp(page);
  await setSource(page,`<deck>
    <slide background="#fff">
      <shape morph-id="marker" type="rect" width="36pt" height="36pt" fill="#ff0000"
        style='position:absolute; left:30pt; top:50pt; animation:pptx-motion-path-custom 50ms; animation-path:path("M 0 0 L 240 0")'/>
    </slide>
    <slide background="#fff" transition="morph" transition-option="objects" transition-duration="1.6s">
      <shape morph-id="marker" kind="ellipse" width="56pt" height="46pt" fill="#2859c8"
        style="position:absolute; left:410pt; top:50pt; transform: rotate(38deg)"/>
      <shape type="rect" width="70pt" height="70pt" fill="#00ff00" style="animation:pptx-entrance-fade"/>
    </slide>
  </deck>`);
  const scene = page.locator(".pl-object-scene");
  await fullscreen(page);
  await expect(scene.locator("[data-pl-target][data-pl-morph]")).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => {
    const matrix = await scene.locator("[data-pl-target]").getAttribute("transform");
    return Math.round(Number(matrix?.slice(7,-1).split(" ").at(-2)));
  }).toBe(180);
  const preview = page.getByTestId("preview");
  await preview.evaluate((stage) => {
    const observe = new MutationObserver(() => {
      const morph = stage.querySelector("svg.pl-morph");
      const marker = morph?.querySelector("[data-pl-morph-object='marker']");
      if (!marker) return;
      observe.disconnect();
      stage.setAttribute("data-morph-first-marker",marker.getAttribute("transform")!);
      const incoming = morph?.lastElementChild?.getAttribute("href")?.split(",").slice(1).join(",") ?? "";
      const entry = new DOMParser().parseFromString(decodeURIComponent(incoming),"image/svg+xml");
      const caption = entry.querySelector('[fill="#00ff00"]');
      stage.setAttribute("data-morph-reveals-caption",String(!!caption && !caption.closest('[visibility="hidden"]')));
    });
    observe.observe(stage,{subtree:true,childList:true});
  });
  await page.keyboard.press("ArrowRight");
  await expect(preview).toHaveAttribute("data-morph-first-marker",/^translate\(22[78]/);
  await expect(preview).toHaveAttribute("data-morph-reveals-caption","false");
  const marker = preview.locator("svg.pl-morph path[data-pl-morph-object='marker']");
  await expect(marker).toHaveAttribute("transform",/rotate\([1-9]/);
  await expect(marker).toHaveCSS("fill",/color\(srgb|rgb\(/);
  await expect(scene.locator("[data-pl-target]")).toHaveAttribute("visibility","hidden");
});

test("a simultaneous fade and zoom reveal an image before timed advance", async ({page}) => {
  await openApp(page);
  await setSource(page,`<deck>
    <slide advance-after="1.8s"><svg decorative x="30pt" y="50pt" width="48pt" height="48pt" viewBox="0 0 8 8"
      animate-sequence='[
        {"effect":"entrance-fade","trigger":"with-previous","durationMs":300},
        {"effect":"emphasis-grow-shrink","trigger":"with-previous","durationMs":10000,"options":{"amount":200}}
      ]'><rect width="8" height="8" fill="#ff3010"/></svg></slide>
    <slide><p>Next timed slide</p></slide>
  </deck>`);
  await expect(page.getByTestId("slide-label")).toHaveText("1 / 2");
  await fullscreen(page);
  const target = page.locator(".pl-object-scene [data-pl-target]");
  await expect(target).toBeVisible();
  await expect(target).toHaveAttribute("transform",/^matrix\(/);
  await expect.poll(async () => Number(await target.getAttribute("opacity") ?? 1)).toBeGreaterThan(0);
  await expect(page.locator(".pl-finish")).toContainText("Next timed slide", {timeout:4000});
});

test("SmartArt builds group connectors, shapes, and labels by level", async ({page}) => {
  await page.emulateMedia({reducedMotion:"reduce"});
  await openApp(page);
  await setSource(page,`<deck><slide>
    <smartart type="org-chart" width="420pt" height="220pt"
      style="animation:pptx-entrance-appear; animation-build:level">
      <item title="Dispatch">
        <item title="West"><item title="West Pier"/></item>
        <item title="East"><item title="East Pier"/></item>
      </item>
    </smartart>
  </slide></deck>`);
  await expect(page.getByTestId("preview")).toContainText("West Pier");
  await fullscreen(page);
  const scene = page.locator(".pl-object-scene");
  const levels = scene.locator("[data-pl-diagram-level]");
  await expect(levels.locator("text").filter({hasText:"West Pier"})).toHaveCount(1);
  expect(await levels.count()).toBeGreaterThan(5);
  for (const item of await levels.all()) await expect(item).toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowRight");
  await expect(scene.locator("[data-pl-diagram-level][visibility=hidden]")).toHaveCount(0);
});

test("object animation targets are independent of the Morph object limit", async ({page}) => {
  await page.emulateMedia({reducedMotion:"reduce"});
  await openApp(page);
  const objects = Array.from({length:70}, (_,i) =>
    `<shape morph-id="stop-${i}" type="rect" width="4pt" height="4pt" fill="#1786a9"/>`
  ).join("");
  await setSource(page,`<deck><style>shape {
    animation:pptx-entrance-appear; animation-trigger:with-previous
  }</style><slide>${objects}</slide></deck>`);
  await fullscreen(page);
  const scene = page.locator(".pl-object-scene");
  await expect(scene.locator("[data-pl-target]")).toHaveCount(70);
  await expect(scene.locator("[data-pl-target][visibility=hidden]")).toHaveCount(0);
});

test("a captured Effect Options choice reaches the fullscreen player", async ({page}) => {
  await page.emulateMedia({reducedMotion:"reduce"});
  await openApp(page);
  await setSource(page,`<deck><slide>
    <shape type="rect" width="330pt" height="110pt" style="
      animation:pptx-entrance-wheel;
      animation-effect-option:8-spokes">Harbor dispatch</shape>
  </slide></deck>`);
  await expect(page.getByTestId("preview")).toContainText("Harbor dispatch");
  await fullscreen(page);
  const target = page.locator(".pl-object-scene [data-pl-target]");
  await expect(target).toHaveAttribute("visibility","hidden");
  await page.keyboard.press("ArrowRight");
  await expect(target).not.toHaveAttribute("visibility","hidden");
});

test("an all-at-once text build reveals the background and paragraphs on one click", async ({page}) => {
  await page.emulateMedia({reducedMotion:"reduce"});
  await openApp(page);
  await setSource(page,`<deck><slide>
    <ol style="background: #cee8ef; animation:pptx-entrance-fade; animation-build:all-at-once">
      <li>Board</li><li>Depart</li>
    </ol>
  </slide></deck>`);
  await expect(page.getByTestId("preview")).toContainText("Depart");
  await fullscreen(page);
  const parts = page.locator(".pl-object-scene :is([data-pl-paragraph], [data-pl-text-background])");
  await expect(parts).toHaveCount(3);
  await expect(parts.and(page.locator("[visibility=hidden]"))).toHaveCount(3);
  await page.keyboard.press("ArrowRight");
  await expect(parts.and(page.locator("[visibility=hidden]"))).toHaveCount(0);
  await page.keyboard.press("ArrowLeft");
  await expect(parts.and(page.locator("[visibility=hidden]"))).toHaveCount(3);
});

test("captured effects and options produce finite intermediate and final browser states", async ({page}) => {
  const module = new URL("../../crates/presentlib-cli/src/player/object-effects.mjs", import.meta.url);
  const catalog = new URL("../../crates/presentlib-ir/src/animation/catalog.json", import.meta.url);
  const presets = JSON.parse(readFileSync(catalog, "utf8")).presets as Array<{
    name: string;
    class: string;
    durationMs: number;
    direction?: string;
    option?: string;
  }>;
  await page.route("**/object-catalog-check.html", route => route.fulfill({
    contentType:"text/html", body:"<!doctype html><title>Animation catalog</title>",
  }));
  await page.route("**/object-effects.mjs", route => route.fulfill({
    contentType:"text/javascript", body:readFileSync(module,"utf8"),
  }));
  await page.goto("./object-catalog-check.html");
  const checked = await page.evaluate(async (entries) => {
    const {sampler,neutral} = await import(new URL("./object-effects.mjs",location.href).href);
    const problems: string[] = [];
    for (const preset of entries) {
      const authored = {
        effect:preset.name, direction:preset.direction, option:preset.option,
        ...(preset.class === "path" ? {path:"M 0 0 L 40 60"} : {}),
      };
      const bounds = {x:80,y:70,width:180,height:90};
      const effect = sampler(preset,authored,bounds,{width:960,height:540,paths:{}},1);
      const intermediate = effect.sample(effect.duration * .43,neutral(),false);
      const complete = effect.sample(effect.duration,neutral(),true);
      const numeric = [...Object.values(intermediate),...Object.values(complete)]
        .filter(value => typeof value === "number");
      if (!numeric.every(Number.isFinite) || complete.hidden !== (preset.class === "exit")) {
        problems.push(preset.name);
      }
      if (preset.name === "emphasis-blink" && !intermediate.hidden) problems.push("Blink visibility");
    }
    return problems;
  },presets.filter(preset => preset.class !== "mediacall"));
  expect(checked).toEqual([]);
});
