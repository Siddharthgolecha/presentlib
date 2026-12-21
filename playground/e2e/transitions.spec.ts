import { expect, test, type Locator, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { loadExample, openApp, setSource } from "./helpers";

const source = `<deck>
  <slide background="#153f53" advance-on-click="false"><h1 morph-id="route">Market route</h1></slide>
  <slide background="#ae6944" transition="push" transition-dir="up" transition-duration="0.75s"><h1 morph-id="route">Market and pier</h1></slide>
  <slide background="#246059" transition="morph" transition-option="words" transition-duration="0.75s"><h1 morph-id="route" margin-top="45pt">Library and market</h1></slide>
  <slide background="#172a48" transition="page-curl" transition-option="double" transition-duration="0.75s"><h1>Dispatch handoff</h1></slide>
</deck>`;

async function fullscreen(page: Page) {
  // Wait for the native request to settle before emulating headless fullscreen.
  await page.evaluate(() => {
    const stage = document.querySelector<HTMLElement>(".preview-stage")!;
    const request = stage.requestFullscreen?.bind(stage);
    stage.requestFullscreen = async (options) => {
      try {
        await request?.(options);
      } catch {
        // Some headless browsers reject the native request.
      }
      if (document.fullscreenElement !== stage) {
        Object.defineProperty(document, "fullscreenElement", {configurable: true, get: () => stage});
        document.dispatchEvent(new Event("fullscreenchange"));
      }
    };
  });
  await page.getByTestId("fullscreen").click();
  await expect.poll(() => page.evaluate(
    () => document.fullscreenElement === document.querySelector(".preview-stage"),
  )).toBe(true);
}

async function recordMotionTransitions(preview: Locator) {
  await preview.evaluate((stage) => {
    let frames = 0;
    const observer = new MutationObserver((changes) => {
      for (const change of changes) {
        for (const added of change.addedNodes) {
          if (added instanceof Element && added.matches(".pl-canvas, .pl-morph")) {
            stage.setAttribute("data-transition-scenes",String(++frames));
          }
        }
      }
    });
    observer.observe(stage,{subtree:true,childList:true});
  });
}

test("fullscreen presents CSS, Morph, and Page Curl via the real compiler", async ({page}) => {
  await openApp(page);
  await setSource(page, source);
  const preview = page.getByTestId("preview");
  await expect(preview).toContainText("Market route");
  await fullscreen(page);
  await expect(preview.locator(".pl-finish")).toContainText("Market route");
  await recordMotionTransitions(preview);
  await preview.click();
  await expect(page.getByTestId("slide-label")).toHaveText("1 / 4");
  await page.keyboard.press("ArrowRight");
  await expect(preview.locator(".pl-slide-in")).toBeVisible();
  await expect(preview.locator(".pl-finish")).toContainText("Market and pier");
  await page.keyboard.press("ArrowRight");
  await expect(preview).toHaveAttribute("data-transition-scenes","1");
  await expect(preview.locator(".pl-finish")).toContainText("Library and market");
  await page.keyboard.press("ArrowRight");
  await expect(page.getByTestId("slide-label")).toHaveText("4 / 4");
  await expect(preview).toHaveAttribute("data-transition-scenes","2");
  await expect(preview.locator(".pl-finish")).toContainText("Dispatch handoff");
  const svg = await preview.locator("img.pl-poster").getAttribute("src");
  expect(decodeURIComponent(svg ?? "")).toMatch(/<path[\s>]/);
  expect(decodeURIComponent(svg ?? "")).not.toMatch(/<text[\s>]/);
});

test("skip motion and keep timed advance with reduced motion", async ({page}) => {
  await page.emulateMedia({reducedMotion:"reduce"});
  await openApp(page);
  await setSource(page, `<deck advance-after="0.1s" advance-on-click="false">
    <slide transition="none"><h1>Start reduced motion</h1></slide>
    <slide transition="page-curl" transition-duration="2s" advance-after="none"><h1>Timer advanced</h1></slide>
  </deck>`);
  const preview = page.getByTestId("preview");
  await expect(preview).toContainText("Start reduced motion");
  await fullscreen(page);
  await expect(preview.locator(".pl-finish")).toContainText("Timer advanced");
  await expect(preview.locator("canvas, .pl-running")).toHaveCount(0);
});

test("fullscreen tabs jump to named slides and play the destination transition", async ({page}) => {
  await openApp(page);
  await loadExample(page, "morph-tabs");
  const preview = page.getByTestId("preview");
  const label = page.getByTestId("slide-label");
  await expect(label).toHaveText("1 / 5");
  await fullscreen(page);
  await expect(preview.locator(".pl-finish")).toContainText("Give the deck a spine");
  await recordMotionTransitions(preview);
  const tab = (slide: number) => preview.getByRole("button", {name: `Go to slide ${slide}`});
  await tab(4).click();
  await expect(preview).toHaveAttribute("data-transition-scenes","1");
  await expect(preview.locator(".pl-finish")).toContainText("Generate from one file");
  await tab(2).click();
  await expect(preview).toHaveAttribute("data-transition-scenes","2");
  await expect(preview.locator(".pl-finish")).toContainText("Let the canvas breathe");
  await tab(1).press("Enter");
  await expect(label).toHaveText("1 / 5");
  await expect(preview).toHaveAttribute("data-transition-scenes","3");
  await expect(preview.locator(".pl-finish")).toContainText("Give the deck a spine");
});

test("the browser plays each PowerPoint gallery option deterministically", async ({page}) => {
  const playerSource = new URL("../../crates/presentlib-cli/src/player/", import.meta.url);
  const readPlayer = (file: string) => readFileSync(new URL(file, playerSource), "utf8");
  const catalog = readFileSync(new URL("../../crates/presentlib-ir/src/transition.rs", import.meta.url), "utf8")
    .split(/named_enum!\(\s*TransitionKind,/)[1]!.split(");")[0]!.matchAll(/=> "([^"]+)"/g);
  const kinds = [...catalog].map((m) => m[1]!).sort();
  const fixturePath = new URL("../../crates/presentlib-cli/tests/fixtures/powerpoint-mac-gallery.json", import.meta.url);
  const {effects} = JSON.parse(readFileSync(fixturePath, "utf8")) as {
    effects: {author: string; duration_ms: number}[];
  };
  const matrix = new Map(effects.map(({author, duration_ms}) => [author, duration_ms]));
  const cases = [...matrix].map(([setting, durationMs]) => {
    const [kind, option, direction] = setting.split("/");
    return {setting, kind:kind!, option:option || null, direction:direction || null, durationMs};
  });
  for (const kind of kinds) {
    if (!cases.some((effect) => effect.kind === kind)) {
      cases.push({setting:kind,kind,option:null,direction:"left",durationMs:857});
    }
  }
  const html = '<!doctype html><title>Transition frames</title><link rel="stylesheet" href="./transition-assets/transitions.css">';
  await page.route("**/transition-harness.html", (route) => route.fulfill({contentType:"text/html",body:html}));
  for (const file of ["audio.mjs","effects.mjs","object-effects.mjs","object-player.mjs","object-scene.mjs","player.mjs","transitions.css"]) {
    const contentType = file.endsWith(".css") ? "text/css" : "text/javascript";
    await page.route(`**/transition-assets/${file}`, (route) => route.fulfill({contentType,body:readPlayer(file)}));
  }
  await page.goto("./transition-harness.html");
  const outcomes = await page.evaluate(async (settings) => {
    const script = (name: string) => new URL(`./transition-assets/${name}`, location.href).href;
    const {artworkMode, canvasFrame, cssEffects, directionVector, effectKinds, svgMorphFrame} = await import(script("effects.mjs"));
    const {SlidePlayer} = await import(script("player.mjs"));
    const sourceSvg = (content: string) => `<svg xmlns="http://www.w3.org/2000/svg" width="128" height="72">${content}</svg>`;
    async function decode(content: string) {
      const image = new Image();
      const svg = sourceSvg(content);
      image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
      await image.decode();
      return image;
    }
    async function artwork(fill: string, mark: string, x: number) {
      const ground = `<rect width="128" height="72" fill="${fill}"/>`;
      const shape = `<circle cx="${x}" cy="32" r="24" fill="${mark}"/>`;
      const [image, background, foreground] = await Promise.all([
        decode(ground + shape), decode(ground), decode(shape),
      ]);
      const object = {id:"marker", image:foreground, svg:sourceSvg(shape), bounds:{x:x-24,y:8,width:48,height:48}, clusters:[]};
      return {image, background, foreground, objects:[object]};
    }
    const [outgoing,incoming] = await Promise.all([artwork("#145473","#e8ebee",40),artwork("#a15239","#fff09a",86)]);
    const stage = document.createElement("div");
    Object.assign(stage.style,{width:"128px",height:"72px"});
    document.body.append(stage);
    const unstable: string[] = [];
    const stationary: string[] = [];
    const wrongGeometry: string[] = [];
    const samples = [.25,.5,.75];
    // WebKit can round a blended edge by one level on a repeated draw.
    const sameFrame = (a: Uint8ClampedArray, b: Uint8ClampedArray) =>
      a.every((value,i) => Math.abs(value-b[i]!) <= 1);
    for (const effect of settings) {
      if (cssEffects.has(effect.kind)) {
        const player = new SlidePlayer(stage,{
          settings: (index: number) => ({effect:index === 1 ? effect : null,advance:{onClick:true,afterMs:null}}),
          layer: (index: number) => (index ? incoming.image : outgoing.image).cloneNode(),
          advance: () => {},
          prepare: () => { throw new Error("CSS test slides use ordinary stage layers"); },
        });
        player.setDeck(1,2);
        await player.show(0);
        const finished = player.show(1,true);
        await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
        const animations = stage.getAnimations({subtree:true});
        if (!(effect.kind === "cut" && effect.option !== "through-black")) {
          for (const animation of animations) animation.pause();
          const sample = (t: number) => {
            for (const animation of animations) animation.currentTime = effect.durationMs * t;
            return Array.from(stage.children, (layer) => {
              const style = getComputedStyle(layer);
              return [style.opacity,style.transform,style.maskPosition].join("|");
            }).join(" / ");
          };
          const motions = samples.map(sample);
          if (motions.some((motion,i) => motion !== sample(samples[i]!))) unstable.push(effect.setting);
          if (!animations.length || new Set(motions).size < 2 && effect.kind !== "cut") stationary.push(effect.setting);
        }
        player.stop();
        await finished;
        continue;
      }
      if (effect.kind === "morph") {
        const root = document.createElementNS("http://www.w3.org/2000/svg","svg");
        stage.replaceChildren(root);
        const draw = svgMorphFrame(root,outgoing,incoming,effect.option);
        const sample = (t: number) => {
          draw(t);
          return root.querySelector("[data-pl-morph-object]")?.outerHTML;
        };
        const motions = samples.map(sample);
        if (motions.some((motion,i) => motion !== sample(samples[i]!))) unstable.push(effect.setting);
        if (new Set(motions).size < 2) stationary.push(effect.setting);
        root.remove();
        continue;
      }
      const canvas = document.createElement("canvas");
      const mode = artworkMode(effect);
      const layers = (art: typeof outgoing) => ({
        image:art.image,
        background:mode === "slide" ? null : art.background,
        foreground:mode === "foreground" ? art.foreground : null,
        objects:[],
      });
      const draw = canvasFrame(canvas,layers(outgoing),layers(incoming),effect,19);
      const ctx = canvas.getContext("2d")!;
      const pixels = (time: number, x = 0, y = 0, w = canvas.width, h = canvas.height) => {
        draw(time);
        return ctx.getImageData(x,y,w,h).data;
      };
      const first = pixels(0);
      const end = pixels(1);
      const middle = samples.map((time) => pixels(time));
      for (const [i,frame] of middle.entries()) {
        const repeated = pixels(samples[i]!);
        if (sameFrame(frame,repeated)) continue;
        const differences = frame.reduce((count,value,j) => count + Number(value !== repeated[j]),0);
        const largest = frame.reduce((max,value,j) => Math.max(max,Math.abs(value-repeated[j]!)),0);
        unstable.push(`${effect.setting} at ${samples[i]} differed by up to ${largest} in ${differences} channels`);
      }
      if (sameFrame(first,end) || middle.every((frame) => sameFrame(first,frame) || sameFrame(end,frame))) {
        stationary.push(effect.setting);
      }
      if (effect.kind === "split" || effect.kind === "ripple" && effect.direction !== "center") {
        const distance = (a: Uint8ClampedArray, b: Uint8ClampedArray) =>
          a.reduce((sum,value,i) => sum + Math.abs(value-b[i]!),0);
        if (effect.kind === "split") {
          const destination = pixels(1);
          if (distance(pixels(.25),destination) <= distance(pixels(.75),destination)) {
            wrongGeometry.push(effect.setting);
          }
        } else {
          const [dx,dy] = directionVector(effect.direction);
          const x = Math.round(canvas.width*(dx > 0 ? .06 : .94));
          const y = Math.round(canvas.height*(dy > 0 ? .06 : .94));
          const atOrigin = distance(pixels(.34,x,y,1,1),pixels(1,x,y,1,1));
          const atOpposite = distance(
            pixels(.34,canvas.width-x,canvas.height-y,1,1),
            pixels(1,canvas.width-x,canvas.height-y,1,1),
          );
          if (atOrigin >= atOpposite) wrongGeometry.push(effect.setting);
        }
      }
    }
    return {kinds:[...effectKinds].sort(),unstable,stationary,wrongGeometry};
  }, cases);
  expect(outcomes.kinds).toEqual(kinds);
  expect(outcomes.unstable).toEqual([]);
  expect(outcomes.stationary).toEqual([]);
  expect(outcomes.wrongGeometry).toEqual([]);
});
