import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { zipSync } from "fflate";
import { openApp } from "./helpers";

interface AudioTrace {
  cues: number[];
  attempts: number;
  musicStart: number;
  music: HTMLMediaElement | null;
}

declare global {
  interface Window {
    audioTrace: AudioTrace;
  }
}

const assets = ["deck.html", "styles.css", "gate.wav", "boarding.wav", "harbor-loop.mp3"];
const project = zipSync(Object.fromEntries(assets.map(name => [
  name, readFileSync(new URL(`../../examples/animations/audio/${name}`, import.meta.url)),
])));

async function openRehearsal(page: Page, blockMusic: boolean): Promise<void> {
  await page.addInitScript(({blockMusic}) => {
    const trace: AudioTrace = window.audioTrace = {cues: [], attempts: 0, musicStart: 0, music: null};
    const play = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      if (this.src.startsWith("blob:")) {
        if (this.loop) {
          trace.music = this;
          if (!trace.attempts) trace.musicStart = performance.now();
          trace.attempts++;
          if (blockMusic && trace.attempts === 1) {
            return Promise.reject(new DOMException("A gesture is required", "NotAllowedError"));
          }
        } else {
          trace.cues.push(performance.now());
        }
      }
      return play.call(this);
    };
  }, {blockMusic});
  await openApp(page);
  await page.getByTestId("import-file").setInputFiles({
    name: "west-pier-audio.zip", mimeType: "application/zip", buffer: Buffer.from(project),
  });
  const confirm = page.getByRole("button", {name:"Import", exact:true});
  if (await confirm.isVisible()) await confirm.click();
  await expect(page.getByTestId("preview")).toContainText("Evening departures");
  expect(await page.evaluate(() => window.audioTrace.attempts)).toBe(0);
  await page.getByTestId("fullscreen").click();
  if (!await page.evaluate(() => !!document.fullscreenElement)) {
    await page.evaluate(() => {
      const stage = document.querySelector(".preview-stage");
      Object.defineProperty(document, "fullscreenElement", {configurable:true, get:() => stage});
      document.dispatchEvent(new Event("fullscreenchange"));
    });
  }
  await expect(page.locator(".pl-object-scene")).toContainText("Evening departures");
}

// Windows Playwright WebKit advertises MP3 support even when it lacks a media backend.
// Probe the fixture independently of the player so application errors still fail the test.
async function musicUnsupported(page: Page): Promise<boolean> {
  if (process.platform !== "win32") return false;
  const data = readFileSync(new URL("../../examples/animations/audio/harbor-loop.mp3", import.meta.url));
  return page.evaluate(async base64 => {
    const bytes = Uint8Array.from(atob(base64), ch => ch.charCodeAt(0));
    const url = URL.createObjectURL(new Blob([bytes], {type:"audio/mpeg"}));
    const audio = new Audio();
    try {
      return await new Promise<boolean>(resolve => {
        audio.onloadedmetadata = () => resolve(false);
        audio.onerror = () => resolve(audio.error?.code === MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED);
        audio.src = url;
        audio.load();
      });
    } finally {
      URL.revokeObjectURL(url);
    }
  }, data.toString("base64"));
}

test("presentation audio follows effects and continues across the music range", async ({page}) => {
  const unsupported = await musicUnsupported(page);
  await openRehearsal(page, false);
  if (unsupported) {
    await expect(page.getByText("This browser could not play the presentation audio.").first()).toBeVisible();
    await expect.poll(() => page.evaluate(() => window.audioTrace.music?.getAttribute("src"))).toBeNull();
    await page.keyboard.press("ArrowRight");
    await expect(page.getByTestId("slide-label")).toHaveText("2 / 3");
    await expect(page.locator(".pl-finish")).toContainText("Now boarding");
    return;
  }
  // The track precedes the delayed gate sound, and actual media time advances.
  await expect.poll(() => page.evaluate(() => window.audioTrace.music?.currentTime ?? 0)).toBeGreaterThan(0.1);
  await expect.poll(() => page.evaluate(() => window.audioTrace.cues.length)).toBe(1);
  const before = await page.evaluate(() => {
    const {music, musicStart, cues} = window.audioTrace;
    return {position: music?.currentTime ?? 0, cueDelay: cues[0]! - musicStart};
  });
  expect(before.cueDelay).toBeGreaterThanOrEqual(600);
  await page.keyboard.press("ArrowRight");
  await expect(page.getByTestId("slide-label")).toHaveText("2 / 3");
  await expect.poll(() => page.evaluate(() => window.audioTrace.cues.length)).toBe(2);
  await expect(page.locator(".pl-finish")).toContainText("Now boarding");
  await expect.poll(() => page.evaluate(() => window.audioTrace.music?.currentTime ?? 0)).toBeGreaterThan(before.position);
  expect(await page.evaluate(() => window.audioTrace.attempts)).toBe(1);
  await page.keyboard.press("ArrowRight");
  await expect(page.getByTestId("slide-label")).toHaveText("3 / 3");
  await expect.poll(() => page.evaluate(() => window.audioTrace.music?.getAttribute("src"))).toBeNull();
});

test("enable audio retries a blocked track and presenter exit releases it", async ({page}) => {
  const unsupported = await musicUnsupported(page);
  await page.emulateMedia({reducedMotion:"reduce"});
  await openRehearsal(page, true);
  const enable = page.getByRole("button", {name:"Enable audio"});
  if (unsupported) {
    await expect(page.getByText("This browser could not play the presentation audio.").first()).toBeVisible();
    await expect(enable).toBeHidden();
    await expect.poll(() => page.evaluate(() => window.audioTrace.music?.getAttribute("src"))).toBeNull();
    return;
  }
  await expect(enable).toBeVisible();
  await enable.click();
  await expect(enable).toBeHidden();
  expect(await page.evaluate(() => window.audioTrace.attempts)).toBe(2);
  await expect.poll(() => page.evaluate(() => window.audioTrace.music?.currentTime ?? 0)).toBeGreaterThan(0);
  await page.evaluate(async () => {
    await document.exitFullscreen?.().catch(() => {});
    Object.defineProperty(document, "fullscreenElement", {configurable:true, value:null});
    document.dispatchEvent(new Event("fullscreenchange"));
  });
  await expect.poll(() => page.evaluate(() => window.audioTrace.music?.getAttribute("src"))).toBeNull();
});
